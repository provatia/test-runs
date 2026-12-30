//! The outages of a service: the times in which no instance of it served a
//! database (`specs/kernel/outages`, `specs/platform/outages`).
//!
//! Each instance notes on each database every [`NOTE_INTERVAL`] that it
//! serves it, through the pool of its requests, so that one that can serve
//! nobody notes nothing. The first note after more than [`LONGEST_GAP`]
//! without one ends an outage, which the service records in the transaction
//! of the note. The service's time, the function `provatia_time` of its
//! schema, is refused until that commits, so nothing is decided before.

use std::panic::AssertUnwindSafe;
use std::time::Duration;

use futures_util::FutureExt;
use serde::Serialize;
use serde_json::json;
use sqlx::PgConnection;
use time::OffsetDateTime;

use crate::transactions::unless_server_gone;
use crate::{Background, log};

/// How long after a note an instance makes the next: a third of
/// [`LONGEST_GAP`], so that no outage comes of one that fails.
const NOTE_INTERVAL: Duration = Duration::from_secs(5);

/// How long after a note that failed an instance tries again: soon, since
/// nobody is served until an outage is recorded.
const RETRY_INTERVAL: Duration = Duration::from_secs(1);

/// The longest time between two notes that is no outage, which leaves room for
/// a restart. Chosen, not measured.
const LONGEST_GAP: Duration = Duration::from_secs(15);

/// How long after an outage an hour is one that whoever was interrupted runs
/// into: a day, which leaves the end of an examination that is taken over
/// weeks. Chosen, not measured.
const NEAR: Duration = Duration::from_hours(24);

/// SQLSTATE `PV001`, which the service's time fails with while an outage is
/// not recorded.
pub(crate) const NOT_RECORDED: &str = "PV001";

/// A time in which no instance of a service served a database, from the last
/// note before it to the first after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Outage {
    /// When it began.
    #[serde(with = "time::serde::rfc3339")]
    pub began_at: OffsetDateTime,
    /// When it ended.
    #[serde(with = "time::serde::rfc3339")]
    pub ended_at: OffsetDateTime,
}

impl Outage {
    /// How long it lasted.
    #[must_use]
    pub fn lasted(self) -> time::Duration {
        self.ended_at - self.began_at
    }

    /// Before when an hour from [`Outage::began_at`] on moves by as long as it
    /// lasted.
    #[must_use]
    pub fn moves_before(self) -> OffsetDateTime {
        self.ended_at + NEAR
    }
}

/// Notes in `transaction` that an instance serves its database, and returns the
/// outage that this ends, if one does, for the transaction to record.
///
/// # Errors
///
/// Returns the database's error.
pub async fn note(transaction: &mut PgConnection) -> Result<Option<Outage>, sqlx::Error> {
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
    .fetch_one(transaction)
    .await?;
    Ok(served_until
        .filter(|until| *until < now)
        .map(|until| Outage {
            began_at: until - LONGEST_GAP,
            ended_at: now,
        }))
}

/// Has `note_once` note on the database configured as `database` that this
/// instance serves it, and goes on for as long as the task returned is kept. It
/// returns once the database holds the first note, so that whatever starts
/// after it finds the service's time.
///
/// # Errors
///
/// Returns the database's error of the first note.
pub async fn keep_noting<F>(
    database: String,
    note_once: impl Fn() -> F + Send + 'static,
) -> Result<Background, sqlx::Error>
where
    F: Future<Output = Result<(), sqlx::Error>> + Send + 'static,
{
    unless_server_gone(note_once()).await?;
    Ok(Background::start(async move {
        let mut wait = NOTE_INTERVAL;
        loop {
            tokio::time::sleep(wait).await;
            // A panic, which printed why, ends the note and not those after it.
            let noted = AssertUnwindSafe(unless_server_gone(note_once()));
            wait = match noted.catch_unwind().await {
                Ok(Ok(())) => NOTE_INTERVAL,
                Ok(Err(error)) => {
                    log::warning(
                        "the instance did not note that it serves",
                        [
                            ("database", json!(database)),
                            ("error", json!(log::chain(&error))),
                        ],
                    );
                    RETRY_INTERVAL
                }
                Err(_) => RETRY_INTERVAL,
            };
        }
    }))
}
