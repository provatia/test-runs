//! The assessment platform's metrics: its sign-ins by outcome; the failures
//! of queued rows by kind of work; the entries waiting, which every instance
//! reads from its database every `GAUGES_READ_INTERVAL` and reports as last
//! read; the share of its pool of connections in use; and how far behind
//! each organisation's event log the follower is, from when its last
//! successful read found the log read up to. Its requests to the kernel are
//! counted by `provatia-kernel-client`.

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::time::Duration;

use opentelemetry::metrics::Counter;
use opentelemetry::{KeyValue, global};
use provatia_service::telemetry::SCOPE;
use provatia_service::{log, report_pool_use};
use serde_json::json;
use sqlx::PgPool;
use time::OffsetDateTime;
use tokio::task::AbortHandle;

use crate::database::{directory_transaction, in_background};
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

/// The rows of the queue whose processing failed, by kind of work.
static QUEUE_FAILURES: LazyLock<Counter<u64>> = LazyLock::new(|| {
    global::meter(SCOPE)
        .u64_counter("provatia.queue.failures")
        .with_description("Queued rows whose processing failed")
        .build()
});

/// What became of a sign-in.
#[derive(Debug, Clone, Copy)]
pub enum Outcome {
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
pub fn record_sign_in(outcome: Outcome) {
    SIGN_INS.add(1, &[outcome.attribute()]);
}

/// Counts a failure of a queued row of the kind of work named `kind`.
pub fn record_queue_failure(kind: &'static str) {
    QUEUE_FAILURES.add(1, &[KeyValue::new("provatia.queue", kind)]);
}

/// Up to when each organisation's event log is known to be read: the time
/// its last successful read returned an empty page, or the time of the
/// first event that read returned. Copies share the readings.
#[derive(Debug, Clone, Default)]
pub struct Lags(Arc<Mutex<HashMap<OrganizationId, OffsetDateTime>>>);

impl Lags {
    /// Records that the event log of `organization` is read up to `read_up_to`.
    pub fn record(&self, organization: OrganizationId, read_up_to: OffsetDateTime) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(organization, read_up_to);
    }

    /// Forgets `organization`, no longer followed.
    pub fn forget(&self, organization: OrganizationId) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&organization);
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

/// The task that reads the entries waiting that a gauge reports, which stops
/// when this is dropped.
#[derive(Debug)]
pub struct Gauges {
    task: AbortHandle,
}

impl Gauges {
    /// Registers the gauges, reading the entries waiting from `pool`, and
    /// the follower's lags from `lags`, and that of the use of `pool`.
    #[must_use]
    pub fn start(pool: PgPool, lags: Lags) -> Self {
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
                for (organization, seconds) in lags.readings(OffsetDateTime::now_utc()) {
                    observer.observe(
                        seconds,
                        &[KeyValue::new("organization", organization.to_string())],
                    );
                }
            })
            .build();
        report_pool_use(vec![("main".to_owned(), pool.clone())]);
        Self {
            task: tokio::spawn(keep_reading(pool, waiting)).abort_handle(),
        }
    }
}

impl Drop for Gauges {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// Reads the entries waiting from `pool` into `waiting` every
/// [`GAUGES_READ_INTERVAL`], logging a read that fails.
async fn keep_reading(pool: PgPool, waiting: Arc<Mutex<Option<i64>>>) {
    loop {
        let read = match in_background(count_waiting(&pool)).await {
            Ok(count) => Some(count),
            Err(error) => {
                log::warning(
                    "the entries waiting cannot be read",
                    [("error", json!(log::chain(&error)))],
                );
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
