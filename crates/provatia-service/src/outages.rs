//! The outages of a service: the times in which no instance of it served
//! (`specs/kernel/outages`, `specs/platform/outages`).
//!
//! Each instance notes in the database every 5 seconds that it serves,
//! through the pool of its requests, so that one that can serve nobody notes
//! nothing, nor does any while the disk of the database is full. The first
//! note after more than 15 seconds without one ends an outage, which the
//! service records in the transaction of the note. The service's time, the
//! function `provatia_time` of its schema, is refused until that commits, so
//! nothing is decided before. Where instances end soon after they start, one
//! after the other, a gap of more than 6 seconds is an outage too, since each
//! of them would otherwise cost up to 15.

use std::panic::AssertUnwindSafe;
use std::time::Duration;

use futures_util::FutureExt;
use serde::Serialize;
use serde_json::json;
use sqlx::PgConnection;
use time::OffsetDateTime;
use tokio::sync::watch;
use tokio::time::Instant;

use crate::transactions::unless_server_gone;
use crate::{Background, log};

/// How long after a note an instance makes the next: a third of
/// [`LONGEST_GAP`], so that no outage comes of one that fails.
pub(crate) const NOTE_INTERVAL: Duration = Duration::from_secs(5);

/// How long after a note that failed an instance tries again: soon, since
/// nobody is served until an outage is recorded.
const RETRY_INTERVAL: Duration = Duration::from_secs(1);

/// The longest time between two notes that is no outage, which leaves room for
/// a restart. Chosen, not measured.
pub(crate) const LONGEST_GAP: Duration = Duration::from_secs(15);

/// The longest time that an instance which serves leaves between two notes, one
/// that failed among them: after more, no instance served as another starts.
const LONGEST_SERVED: Duration = NOTE_INTERVAL.saturating_add(RETRY_INTERVAL);

/// How long after an instance started with no other serving the next that does
/// ends an outage, though the gap is no longer than [`LONGEST_GAP`]. Chosen, not
/// measured.
const RESTARTING: Duration = Duration::from_mins(5);

/// How long after an outage an hour is one that whoever was interrupted runs
/// into: a day, which leaves the end of an examination that is taken over
/// weeks. Chosen, not measured.
const NEAR: Duration = Duration::from_hours(24);

/// SQLSTATE `PV001`, which the service's time fails with while an outage is
/// not recorded.
pub(crate) const NOT_RECORDED: &str = "PV001";

/// Has PostgreSQL write a file of 700 kB beside the tables, which it does for a
/// result that outgrows `work_mem`, and remove it. On a full disk this fails,
/// as a save does that needs a new page, while the note, which finds room in the
/// page it is in, would go through. The file is larger than the 64 pages by
/// which PostgreSQL lets a table grow at once at most
/// (`MAX_BUFFERS_TO_EXTEND_BY`, `src/backend/access/heap/hio.c`). The savepoint
/// takes the settings back.
const TAKE_ROOM: &str = "SAVEPOINT room;
     SET LOCAL work_mem = '64kB';
     SET LOCAL temp_tablespaces = '';
     SELECT count(*) FROM generate_series(1, 50000);
     ROLLBACK TO SAVEPOINT room;
     RELEASE SAVEPOINT room";

/// A time in which no instance of a service served, from the last note before it
/// to the first after it.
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

/// Notes in `transaction` that an instance serves, and returns the outage that
/// this ends, if one does, for the transaction to record. A database's clock
/// that was set forward since the last note looks the same, and is one too.
/// `starts` says that it is the instance's first.
///
/// # Errors
///
/// Returns the database's error, that its disk is full among them.
pub async fn note(
    transaction: &mut PgConnection,
    starts: bool,
) -> Result<Option<Outage>, sqlx::Error> {
    sqlx::raw_sql(TAKE_ROOM).execute(&mut *transaction).await?;
    // The server ends a transaction that sends nothing for as long, so that an
    // instance that stands still in the midst of its note, the row locked,
    // keeps the others from theirs for no longer.
    let (served_until, restarted_at): (Option<OffsetDateTime>, Option<OffsetDateTime>) =
        sqlx::query_as(
            "SELECT serves_until, restarted_at
             FROM serving, set_config('idle_in_transaction_session_timeout', $1, true)
             FOR UPDATE OF serving",
        )
        .bind(format!("{}ms", NOTE_INTERVAL.as_millis()))
        .fetch_one(&mut *transaction)
        .await?;
    // Read once the row is locked, so that each note is later than the last.
    let (now, restarts_at): (OffsetDateTime, Option<OffsetDateTime>) = sqlx::query_as(
        "UPDATE serving SET serves_until = clock_timestamp() + $1,
                            restarted_at = CASE
                                WHEN $2 AND clock_timestamp() + $1 - serves_until > $3
                                THEN clock_timestamp() ELSE restarted_at END
         RETURNING serves_until - $1, restarted_at",
    )
    .bind(LONGEST_GAP)
    .bind(starts)
    .bind(LONGEST_SERVED)
    .fetch_one(transaction)
    .await?;
    let restarts_again =
        restarts_at != restarted_at && restarted_at.is_some_and(|last| now < last + RESTARTING);
    Ok(served_until
        .filter(|until| *until < now || restarts_again)
        .map(|until| Outage {
            began_at: until - LONGEST_GAP,
            ended_at: now,
        }))
}

/// The notes of an instance that it serves, which go on for as long as this is
/// kept.
#[derive(Debug)]
#[must_use = "the notes stop when this is dropped"]
pub struct Noting {
    last: watch::Receiver<Instant>,
    _task: Background,
}

impl Noting {
    /// Whether the last note still holds. Once it does not, the service's time
    /// is refused, unless another instance goes on noting.
    #[must_use]
    pub fn holds(&self) -> bool {
        self.last.borrow().elapsed() <= LONGEST_GAP
    }
}

/// Has `note_once` note that this instance serves, given whether it starts, and
/// goes on for as long as what it returns is kept. It returns once the
/// database holds the first note, so that whatever starts after it finds the
/// service's time.
///
/// # Errors
///
/// Returns the database's error of the first note.
pub async fn keep_noting<F>(
    note_once: impl Fn(bool) -> F + Send + 'static,
) -> Result<Noting, sqlx::Error>
where
    F: Future<Output = Result<(), sqlx::Error>> + Send + 'static,
{
    unless_server_gone(note_once(true)).await?;
    let (noted_at, last) = watch::channel(Instant::now());
    let task = Background::start(async move {
        let mut wait = NOTE_INTERVAL;
        loop {
            tokio::time::sleep(wait).await;
            // A panic, which printed why, ends the note and not those after it.
            let noted = AssertUnwindSafe(unless_server_gone(note_once(false)));
            wait = match noted.catch_unwind().await {
                Ok(Ok(())) => {
                    noted_at.send_replace(Instant::now());
                    NOTE_INTERVAL
                }
                Ok(Err(error)) => {
                    log::warning(
                        "the instance did not note that it serves",
                        [("error", json!(log::chain(&error)))],
                    );
                    RETRY_INTERVAL
                }
                Err(_) => RETRY_INTERVAL,
            };
        }
    });
    Ok(Noting { last, _task: task })
}
