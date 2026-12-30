//! The outages of the kernel: the times in which no instance of it served a
//! database (`specs/kernel/outages`), of which [`provatia_service::outages`]
//! tells.
//!
//! The note that ends one records it, moves the ends of deliveries that are
//! near, and tells of it, in one transaction. An attempt stands still through
//! it once it is next locked (`attempts::session`): nobody waits for a
//! statement over every attempt.

use provatia_service::outages::{self, Outage};
use provatia_service::{Background, log};
use serde_json::json;
use thiserror::Error;
use uuid::Uuid;

use crate::configuration::DatabaseName;
use crate::database::{Database, Databases, Transaction, directory_transaction};
use crate::deliveries::ends;
use crate::events::{self, EventActor, EventType, NewEvent, Resource};
use crate::id::TenantId;

/// Notes on each of `databases` that this instance serves it, and goes on
/// noting so for as long as the tasks returned are kept. It returns once each
/// holds the first note, so that whatever starts after it finds the kernel's
/// time.
///
/// # Errors
///
/// Returns which database did not take its first note, and why.
pub(crate) async fn keep_noting(databases: &Databases) -> Result<Vec<Background>, NoteError> {
    let mut noting = Vec::new();
    for (name, database) in databases.with_names() {
        let noted = (name.clone(), database.clone());
        let note_once = move || {
            let (name, database) = noted.clone();
            async move { note(&name, &database).await }
        };
        let kept = outages::keep_noting(name.as_str().to_owned(), note_once);
        noting.push(kept.await.map_err(|error| NoteError {
            database: name.clone(),
            error,
        })?);
    }
    Ok(noting)
}

/// Notes on `database`, configured as `name`, that an instance serves it, and
/// records the outage that this ends, if one does.
async fn note(name: &DatabaseName, database: &Database) -> Result<(), sqlx::Error> {
    let mut transaction = directory_transaction(database).await?;
    let Some(outage) = outages::note(&mut transaction).await? else {
        return transaction.commit().await;
    };
    let attempts = record(&mut transaction, outage).await?;
    transaction.commit().await?;
    let told = json!(outage);
    log::warning(
        "no instance served, and the time of attempts in progress stood still; the end of a delivery a day or more \
         after that stays, for staff to move",
        [
            ("database", json!(name.as_str())),
            ("began_at", told["began_at"].clone()),
            ("ended_at", told["ended_at"].clone()),
            ("attempts_in_progress", json!(attempts)),
        ],
    );
    Ok(())
}

/// Records `outage` in `transaction`, which has noted its end; moves the end
/// of each delivery with an open attempt that is near it, by as long as it
/// lasted; and records its end in the event log of every tenant. Returns how many attempts it met in progress.
async fn record(transaction: &mut Transaction, outage: Outage) -> Result<i64, sqlx::Error> {
    sqlx::query("INSERT INTO outages (began_at, ended_at) VALUES ($1, $2)")
        .bind(outage.began_at)
        .bind(outage.ended_at)
        .execute(&mut **transaction)
        .await?;
    let attempts = sqlx::query_scalar("SELECT provatia_attempts_in_progress()")
        .fetch_one(&mut **transaction)
        .await?;
    let tenants: Vec<(Uuid, Vec<Uuid>)> =
        sqlx::query_as("SELECT * FROM provatia_deliveries_ending($1, $2)")
            .bind(outage.began_at)
            .bind(outage.moves_before())
            .fetch_all(&mut **transaction)
            .await?;
    for (tenant, ending) in tenants {
        let tenant = TenantId::from(tenant);
        transaction.act_for(tenant).await?;
        if !ending.is_empty() {
            ends::postpone(transaction, (tenant, &ending), outage.lasted()).await?;
        }
        let ended = NewEvent {
            kind: EventType::OutageEnded,
            actor: EventActor::Kernel,
            resource: Resource::Outage,
            state: json!(outage),
            preview: false,
        };
        events::insert(transaction, tenant, ended).await?;
    }
    Ok(attempts)
}

/// A configured database that does not take the note that an instance serves
/// it, which stops the kernel from serving.
#[derive(Debug, Error)]
#[error("database {database}: cannot note that the instance serves")]
pub struct NoteError {
    /// The configured name of the database.
    pub database: DatabaseName,
    /// The database's error.
    #[source]
    pub error: sqlx::Error,
}
