//! The assessment platform's metrics: its sign-ins by outcome; the failures
//! of queued rows by kind of work; the entries waiting, which every instance
//! reads from its database every `GAUGES_READ_INTERVAL` and reports as last
//! read; and how far behind each organisation's event log the follower is,
//! from when its last successful read found the log read up to. Its requests
//! to the kernel are counted by `provatia-kernel-client`, and the use of its
//! connections to the database by `provatia-service`.

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::time::Duration;

use opentelemetry::metrics::Counter;
use opentelemetry::{KeyValue, global};
use provatia_service::telemetry::SCOPE;
use provatia_service::transactions::unless_server_gone;
use provatia_service::{Background, is_database_unavailable, log};
use serde_json::json;
use sqlx::PgPool;
use time::OffsetDateTime;

use crate::database::directory_transaction;
use crate::id::OrganizationId;

/// How often each instance reads the entries waiting, so that an export
/// carries values at most this old, as the kernel reads its gauges.
const GAUGES_READ_INTERVAL: Duration = Duration::from_secs(5);

/// The sign-ins, by outcome.
static SIGN_INS: LazyLock<Counter<u64>> = LazyLock::new(|| {
    global::meter(SCOPE)
        .u64_counter("provatia.platform.sign_ins")
        .with_unit("{sign-in}")
        .with_description("Sign-ins, by outcome")
        .build()
});

/// The rows of the queue whose processing failed, by kind of work, and the
/// claims that failed.
static QUEUE_FAILURES: LazyLock<Counter<u64>> = LazyLock::new(|| {
    global::meter(SCOPE)
        .u64_counter("provatia.queue.failures")
        .with_unit("{failure}")
        .with_description("Queued rows whose processing or claim failed")
        .build()
});

/// What became of a sign-in.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Outcome {
    /// A staff session started.
    Accepted,
    /// The request was refused, as for a wrong password.
    Refused,
    /// The assessment platform failed.
    Failed,
}

impl Outcome {
    /// The outcome as an attribute.
    fn attribute(self) -> KeyValue {
        KeyValue::new(
            "outcome",
            match self {
                Self::Accepted => "accepted",
                Self::Refused => "refused",
                Self::Failed => "failed",
            },
        )
    }
}

/// Counts a sign-in that ended in `outcome`.
pub(crate) fn record_sign_in(outcome: Outcome) {
    SIGN_INS.add(1, &[outcome.attribute()]);
}

/// Counts a failure of a queued row of the kind of work named `queue`, or that
/// no row could be claimed, for which `queue` is `queued_work`, the table.
pub(crate) fn record_queue_failure(queue: &'static str) {
    QUEUE_FAILURES.add(1, &[KeyValue::new("provatia.queue", queue)]);
}

/// Logs, as `message`, a failure of the database in work that no request waits
/// for and no metric counts: as an error, which an operator has an alarm on,
/// but as a warning when the database is out of reach, which its health tells
/// and the next try may find over.
pub(crate) fn log_unmeasured(message: &str, error: &sqlx::Error) {
    let fields = [("error", json!(log::chain(error)))];
    if is_database_unavailable(error) {
        log::warning(message, fields);
    } else {
        log::error(message, fields);
    }
}

/// Up to when each organisation's event log is known to be read: the time
/// its last successful read returned an empty page, or the time of the
/// first event that read returned. Copies share the readings.
#[derive(Debug, Clone, Default)]
pub struct Lags(Arc<Mutex<HashMap<OrganizationId, OffsetDateTime>>>);

impl Lags {
    /// The lag of `organization`, which its follower records.
    pub(crate) fn of(&self, organization: OrganizationId) -> Lag {
        Lag {
            lags: self.clone(),
            organization,
        }
    }

    /// Each organisation's lag at `now`, in seconds: how long ago its log
    /// is known to be read up to, which grows while its reads fail.
    fn readings(&self, now: OffsetDateTime) -> Vec<(OrganizationId, f64)> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .map(|(organization, read_up_to)| (*organization, (now - *read_up_to).as_seconds_f64()))
            .collect()
    }
}

/// The lag of one organisation, reported while its follower holds this, from
/// the first reading on.
#[derive(Debug)]
pub(crate) struct Lag {
    lags: Lags,
    organization: OrganizationId,
}

impl Lag {
    /// Records that the event log is read up to `read_up_to`.
    pub(crate) fn record(&self, read_up_to: OffsetDateTime) {
        let mut lags = self.lags.0.lock().unwrap_or_else(PoisonError::into_inner);
        lags.insert(self.organization, read_up_to);
    }

    /// Reports none until the next reading.
    pub(crate) fn forget(&self) {
        let mut lags = self.lags.0.lock().unwrap_or_else(PoisonError::into_inner);
        lags.remove(&self.organization);
    }
}

impl Drop for Lag {
    fn drop(&mut self) {
        self.forget();
    }
}

/// Registers the gauges of the entries waiting, which it starts reading from
/// `pool`, and of the follower's `lags`.
pub(crate) fn start_gauges(pool: PgPool, lags: Lags) -> Background {
    // `None` before the first read, and after a read failed.
    let waiting: Arc<Mutex<Option<i64>>> = Arc::default();
    let meter = global::meter(SCOPE);
    let counted = Arc::clone(&waiting);
    meter
        .i64_observable_gauge("provatia.platform.entries.waiting")
        .with_unit("{entry}")
        .with_description("Entries waiting to be admitted")
        .with_callback(move |observer| {
            if let Some(count) = *counted.lock().unwrap_or_else(PoisonError::into_inner) {
                observer.observe(count, &[]);
            }
        })
        .build();
    meter
        .f64_observable_gauge("provatia.platform.event_log.lag")
        .with_unit("s")
        .with_description("How far behind each organisation's event log the last read was")
        .with_callback(move |observer| {
            #[expect(
                clippy::disallowed_methods,
                reason = "the lag is counted from the time the kernel gives an event, which this database does not keep"
            )]
            let now = OffsetDateTime::now_utc();
            for (organization, seconds) in lags.readings(now) {
                observer.observe(
                    seconds,
                    &[KeyValue::new("organization", organization.to_string())],
                );
            }
        })
        .build();
    Background::start(keep_reading(pool, waiting))
}

/// Reads the entries waiting from `pool` into `waiting` every
/// [`GAUGES_READ_INTERVAL`], logging a read that fails.
async fn keep_reading(pool: PgPool, waiting: Arc<Mutex<Option<i64>>>) {
    loop {
        let read = match unless_server_gone(count_waiting(&pool)).await {
            Ok(count) => Some(count),
            Err(error) => {
                log_unmeasured("the entries waiting cannot be read", &error);
                None
            }
        };
        *waiting.lock().unwrap_or_else(PoisonError::into_inner) = read;
        tokio::time::sleep(GAUGES_READ_INTERVAL).await;
    }
}

/// The entries waiting, over every organisation.
async fn count_waiting(pool: &PgPool) -> Result<i64, sqlx::Error> {
    let mut transaction = directory_transaction(pool).await?;
    let count = sqlx::query_scalar("SELECT provatia_platform_entries_waiting()")
        .fetch_one(&mut *transaction)
        .await?;
    transaction.commit().await?;
    Ok(count)
}

#[cfg(test)]
mod tests {
    use provatia_service_testing::LogCapture;

    use super::log_unmeasured;

    #[test]
    fn what_no_metric_tells_of_is_an_error_unless_the_database_is_out_of_reach() {
        let log = LogCapture::start();
        for (message, error, level) in [
            ("a table is gone", sqlx::Error::RowNotFound, "error"),
            ("a server is gone", sqlx::Error::PoolTimedOut, "warning"),
        ] {
            log_unmeasured(message, &error);
            let records = log.records(|record| record["message"] == message);
            assert_eq!(records[0]["level"], level, "{records:?}");
        }
    }
}
