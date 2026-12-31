//! The outages of the kernel: the times in which no instance of it served its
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
use uuid::Uuid;

use crate::database::{Database, Transaction, directory_transaction};
use crate::deliveries::ends;
use crate::events::{self, EventActor, EventType, NewEvent, Resource};
use crate::id::TenantId;

/// Notes on `database` that this instance serves it, and goes on noting so for
/// as long as the task returned is kept. It returns once the database holds the
/// first note, so that whatever starts after it finds the kernel's time.
///
/// # Errors
///
/// Returns the database's error of the first note.
pub(crate) async fn keep_noting(database: &Database) -> Result<Background, sqlx::Error> {
    let database = database.clone();
    let note_once = move |starts| {
        let database = database.clone();
        async move { note(&database, starts).await }
    };
    outages::keep_noting(note_once).await
}

/// Notes on `database` that an instance serves it, or `starts` to, and records
/// the outage that this ends, if one does.
async fn note(database: &Database, starts: bool) -> Result<(), sqlx::Error> {
    let mut transaction = directory_transaction(database).await?;
    let Some(outage) = outages::note(&mut transaction, starts).await? else {
        return transaction.commit().await;
    };
    let attempts = record(&mut transaction, outage).await?;
    transaction.commit().await?;
    let told = json!(outage);
    log::warning(
        "no instance served, or the database's clock was set forward; the time of attempts in progress stood still, \
         and the ends of their deliveries within the next day moved by as much: after a clock set forward, staff set \
         these back, and after an outage, they move the later ones",
        [
            ("began_at", told["began_at"].clone()),
            ("ended_at", told["ended_at"].clone()),
            ("attempts_in_progress", json!(attempts)),
        ],
    );
    Ok(())
}

/// Records `outage` in `transaction`, which has noted its end; moves the end
/// of each delivery with an open attempt that is near it, by as long as it
/// lasted; and records its end in the event log of every tenant. Returns how
/// many attempts it met in progress.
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
