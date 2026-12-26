//! The outages of the kernel: the times in which no instance of it served a
//! database (`specs/kernel/outages`).
//!
//! Each instance notes on each database every [`NOTE_INTERVAL`] that it
//! serves it, through the pool of its requests, so that one that can serve
//! nobody notes nothing. The first note after more than [`LONGEST_GAP`]
//! without one records the outage between the two, moves the ends of
//! deliveries that it left too near, and tells of it, in one transaction. The
//! kernel's time is refused until that commits
//! (`migrations/0016_outages.sql`), so nothing is decided before. An attempt
//! stands still through the outage once it is next locked
//! (`attempts::session`): nobody waits for a statement over every attempt.

use std::panic::AssertUnwindSafe;
use std::time::Duration;

use futures_util::FutureExt;
use provatia_service::transactions::unless_server_gone;
use provatia_service::{Background, log};
use serde::Serialize;
use serde_json::json;
use thiserror::Error;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::configuration::DatabaseName;
use crate::database::{Database, Databases, Transaction, directory_transaction};
use crate::deliveries::ends;
use crate::events::{self, EventActor, EventType, NewEvent, Resource};
use crate::id::{DeliveryId, TenantId};

/// How long after a note an instance makes the next: a third of
/// [`LONGEST_GAP`], so that no outage comes of one that fails.
const NOTE_INTERVAL: Duration = Duration::from_secs(5);

/// How long after a note that failed an instance tries again: soon, since
/// nobody is served until an outage is recorded.
const RETRY_INTERVAL: Duration = Duration::from_secs(1);

/// The longest time between two notes that is no outage, which leaves room for
/// a restart. Chosen, not measured.
const LONGEST_GAP: Duration = Duration::from_secs(15);

/// How long after an outage the end of a delivery is one that staff have no
/// time left to move themselves, and the kernel moves.
const TOO_NEAR: Duration = Duration::from_hours(1);

/// SQLSTATE `PV001`, which the kernel's time fails with while an outage is
/// not recorded.
const NOT_RECORDED: &str = "PV001";

/// Whether `error` says that an outage has yet to be recorded, so that the
/// kernel tells no time.
pub(crate) fn is_not_recorded(error: &sqlx::Error) -> bool {
    error
        .as_database_error()
        .and_then(sqlx::error::DatabaseError::code)
        .is_some_and(|code| code == NOT_RECORDED)
}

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
        unless_server_gone(note(name, database))
            .await
            .map_err(|error| NoteError {
                database: name.clone(),
                error,
            })?;
        let (name, database) = (name.clone(), database.clone());
        noting.push(Background::start(async move {
            let mut wait = NOTE_INTERVAL;
            loop {
                tokio::time::sleep(wait).await;
                let noted = unless_server_gone(note(&name, &database));
                // A panic, which printed why, ends the note and not those
                // after it.
                wait = match AssertUnwindSafe(noted).catch_unwind().await {
                    Ok(Ok(())) => NOTE_INTERVAL,
                    Ok(Err(error)) => {
                        log::warning(
                            "the instance did not note that it serves",
                            [
                                ("database", json!(name.as_str())),
                                ("error", json!(log::chain(&error))),
                            ],
                        );
                        RETRY_INTERVAL
                    }
                    Err(_) => RETRY_INTERVAL,
                };
            }
        }));
    }
    Ok(noting)
}

/// Notes on `database`, configured as `name`, that an instance serves it, and
/// records the outage that this ends, if one does.
async fn note(name: &DatabaseName, database: &Database) -> Result<(), sqlx::Error> {
    let mut transaction = directory_transaction(database).await?;
    // The server ends a transaction that sends nothing for as long, so that an
    // instance that stands still in the midst of its note, the row locked,
    // keeps the others from theirs for no longer.
    let served_until: Option<OffsetDateTime> = sqlx::query_scalar(
        "SELECT serves_until
         FROM serving, set_config('idle_in_transaction_session_timeout', $1, true)
         FOR UPDATE OF serving",
    )
    .bind(format!("{}ms", NOTE_INTERVAL.as_millis()))
    .fetch_one(&mut *transaction)
    .await?;
    // Read once the row is locked, so that each note is later than the last.
    let now: OffsetDateTime = sqlx::query_scalar(
        "UPDATE serving SET serves_until = clock_timestamp() + $1 RETURNING serves_until - $1",
    )
    .bind(LONGEST_GAP)
    .fetch_one(&mut *transaction)
    .await?;
    let Some(served_until) = served_until.filter(|until| *until < now) else {
        return transaction.commit().await;
    };
    let outage = Outage {
        began_at: served_until - LONGEST_GAP,
        ended_at: now,
    };
    let attempts = record(&mut transaction, outage).await?;
    transaction.commit().await?;
    let told = json!(outage);
    log::warning(
        "no instance served, and the time of attempts in progress stood still; the end of a delivery an hour or more \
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
/// of each delivery with an open attempt that falls within it, or less than
/// [`TOO_NEAR`] after it, by as long as it lasted; and records its end in the
/// event log of each tenant with an open attempt. Returns how many attempts
/// it met in progress.
async fn record(transaction: &mut Transaction, outage: Outage) -> Result<i64, sqlx::Error> {
    sqlx::query("INSERT INTO outages (began_at, ended_at) VALUES ($1, $2)")
        .bind(outage.began_at)
        .bind(outage.ended_at)
        .execute(&mut **transaction)
        .await?;
    let met: Vec<Met> = sqlx::query_as("SELECT * FROM provatia_met_by_outage($1, $2)")
        .bind(outage.began_at)
        .bind(outage.ended_at + TOO_NEAR)
        .fetch_all(&mut **transaction)
        .await?;
    for Met {
        tenant,
        ending_deliveries,
        ..
    } in &met
    {
        transaction.act_for(*tenant).await?;
        for delivery in ending_deliveries {
            let ending = (*tenant, DeliveryId::from(*delivery));
            ends::postpone(transaction, ending, outage.ended_at - outage.began_at).await?;
        }
        let ended = NewEvent {
            kind: EventType::OutageEnded,
            actor: EventActor::Kernel,
            resource: Resource::Outage,
            state: json!(outage),
            preview: false,
        };
        events::insert(transaction, *tenant, ended).await?;
    }
    Ok(met.iter().map(|met| met.attempts_in_progress).sum())
}

/// A time in which no instance served a database, from the last note before
/// it to the first after it, as the event log gives it.
#[derive(Debug, Clone, Copy, Serialize)]
struct Outage {
    #[serde(with = "time::serde::rfc3339")]
    began_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    ended_at: OffsetDateTime,
}

/// What an outage met of a tenant with an open attempt.
#[derive(Debug, sqlx::FromRow)]
struct Met {
    #[sqlx(rename = "tenant_id", try_from = "Uuid")]
    tenant: TenantId,
    attempts_in_progress: i64,
    /// The deliveries of its open attempts whose end it left too near.
    ending_deliveries: Vec<Uuid>,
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
