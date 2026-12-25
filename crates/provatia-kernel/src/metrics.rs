//! The gauges of the operational metrics: the attempts in progress, the
//! attempts overdue, the calls to CAT engines pending and the failures in a
//! row they met, and the largest lag of each tenant's clients following the
//! event log, which count rows across every tenant of a database, and the
//! share of each database's pool of connections in use, which is the
//! instance's own.
//!
//! The counts are read by the instance that holds the lease on them, every
//! [`GAUGES_READ_INTERVAL`], so that each is reported once for the
//! installation, through functions that return counts and identifiers
//! alone, which a transaction on the tenant directory calls. They are read
//! through connections apart from the pool of requests, so that a pool that
//! requests exhaust leaves them readable. Each gauge is observable: an
//! export carries the values last read, and no series of a database whose
//! counts were not read, of a tenant no longer lagging, or of an instance
//! that no longer holds the lease.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use opentelemetry::{KeyValue, global};
use provatia_service::telemetry::SCOPE;
use provatia_service::{log, pool_attributes, report_pool_use};
use serde_json::json;
use tokio::task::AbortHandle;
use uuid::Uuid;

use crate::configuration::DatabaseName;
use crate::database::{Database, directory_transaction, unless_server_gone};
use crate::id::TenantId;
use crate::leases::{InstallationLease, LeasedWork};
use crate::tenancy::Directory;

/// How often the instance holding the lease reads the counts, so that an
/// export carries values at most this old.
const GAUGES_READ_INTERVAL: Duration = Duration::from_secs(5);

/// The most events counted as a tenant's lag: a count reads one index entry
/// per event, so that a client that stopped following costs no more than
/// this, about 11 ms of a database seeded with 1,000,000 events behind such
/// a client (`EXPLAIN ANALYZE` on the local services).
const MAX_COUNTED_LAG: i64 = 100_000;

/// The connections of the pool apart from requests' through which the
/// counts of a database other than `main` are read; those of `main` are
/// read through the pool of the tenant directory.
const COUNTS_POOL_SIZE: u32 = 1;

/// The task that reads the counts the gauges report, which stops when this
/// is dropped.
#[derive(Debug)]
pub(crate) struct Gauges {
    task: AbortHandle,
}

impl Gauges {
    /// Registers the gauges of the databases of `directory`, and starts
    /// reading their counts whenever this instance holds the lease on them.
    pub(crate) fn start(directory: Arc<Directory>) -> Self {
        let read = Arc::new(Mutex::new(Counts::default()));
        let meter = global::meter(SCOPE);
        let counted = |name: &'static str,
                       unit: &'static str,
                       description: &'static str,
                       value: fn(&DatabaseCounts) -> i64| {
            let read = Arc::clone(&read);
            meter
                .i64_observable_gauge(name)
                .with_unit(unit)
                .with_description(description)
                .with_callback(move |observer| {
                    for counts in &read
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .databases
                    {
                        observer.observe(value(counts), &counts.attributes);
                    }
                })
                .build();
        };
        counted(
            "provatia.attempts.in_progress",
            "{attempt}",
            "Attempts in progress",
            |counts| counts.in_progress,
        );
        counted(
            "provatia.attempts.overdue",
            "{attempt}",
            "Attempts with an elapsed time limit that no worker has applied",
            |counts| counts.overdue,
        );
        counted(
            "provatia.cat_engine.calls.pending",
            "{call}",
            "Calls to CAT engines queued and not yet answered",
            |counts| counts.pending,
        );
        counted(
            "provatia.cat_engine.calls.failed",
            "{failure}",
            "Failed sendings, in a row, of the calls to CAT engines pending",
            |counts| counts.failed,
        );
        let lags = Arc::clone(&read);
        meter
            .i64_observable_gauge("provatia.events.lag")
            .with_unit("{event}")
            .with_description(
                "Events recorded after the oldest position a client of the tenant read",
            )
            .with_callback(move |observer| {
                let read = lags.lock().unwrap_or_else(PoisonError::into_inner);
                for (tenant, lag) in &read.lags {
                    observer.observe(
                        *lag,
                        &[KeyValue::new("provatia.tenant", tenant.to_string())],
                    );
                }
            })
            .build();
        report_pool_use(
            directory
                .databases()
                .by_name()
                .map(|(name, database)| (name.as_str().to_owned(), database.pool().clone()))
                .collect(),
        );
        Self {
            task: tokio::spawn(keep_reading(directory, read)).abort_handle(),
        }
    }
}

impl Drop for Gauges {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// The counts last read, which the gauges report.
#[derive(Debug, Default)]
struct Counts {
    /// Those of each database read.
    databases: Vec<DatabaseCounts>,
    /// The largest lag of each tenant's clients following the event log.
    lags: HashMap<TenantId, i64>,
}

/// The counts of one database.
#[derive(Debug)]
struct DatabaseCounts {
    /// The attributes that name the database.
    attributes: [KeyValue; 2],
    in_progress: i64,
    overdue: i64,
    pending: i64,
    failed: i64,
}

/// Reads the counts of every database of `directory` into `read` until
/// aborted, every [`GAUGES_READ_INTERVAL`] while this instance holds the
/// lease on them, and empties `read` while it does not. A failed read is
/// logged, and the database's counts are left out until the next one.
async fn keep_reading(directory: Arc<Directory>, read: Arc<Mutex<Counts>>) {
    let lease = InstallationLease::new(LeasedWork::Gauges);
    let databases = directory.databases();
    // Pools apart from the pool of requests, connected when first read.
    let sources: Vec<(&DatabaseName, Database)> = databases
        .by_name()
        .map(|(name, database)| {
            let source = if *name == DatabaseName::main() {
                databases.directory().clone()
            } else {
                database.alone(COUNTS_POOL_SIZE)
            };
            (name, source)
        })
        .collect();
    loop {
        let mut counts = Counts::default();
        match unless_server_gone(lease.hold(databases.directory())).await {
            Ok(true) => {
                for (name, source) in &sources {
                    let reading = read_counts(name, source, &mut counts.lags);
                    match unless_server_gone(reading).await {
                        Ok(read) => counts.databases.push(read),
                        Err(error) => log::error(
                            "the gauges were not read",
                            [
                                ("database", json!(name.as_str())),
                                ("error", json!(log::chain(&error))),
                            ],
                        ),
                    }
                }
            }
            Ok(false) => {}
            Err(error) => log::error(
                "the lease on the gauges was not taken",
                [("error", json!(log::chain(&error)))],
            ),
        }
        *read.lock().unwrap_or_else(PoisonError::into_inner) = counts;
        tokio::time::sleep(GAUGES_READ_INTERVAL).await;
    }
}

/// Reads the counts of the database `name` through `source`, adding the
/// lags of its tenants to `lags`.
async fn read_counts(
    name: &DatabaseName,
    source: &Database,
    lags: &mut HashMap<TenantId, i64>,
) -> Result<DatabaseCounts, sqlx::Error> {
    let mut transaction = directory_transaction(source).await?;
    let (in_progress, overdue): (i64, i64) =
        sqlx::query_as("SELECT provatia_attempts_in_progress(), provatia_attempts_overdue(now())")
            .fetch_one(&mut *transaction)
            .await?;
    let (pending, failed): (i64, i64) =
        sqlx::query_as("SELECT pending, failed FROM provatia_cat_engine_calls()")
            .fetch_one(&mut *transaction)
            .await?;
    let read: Vec<(Uuid, i64)> =
        sqlx::query_as("SELECT tenant_id, lag FROM provatia_event_lags(now(), $1)")
            .bind(MAX_COUNTED_LAG)
            .fetch_all(&mut *transaction)
            .await?;
    transaction.commit().await?;
    lags.extend(
        read.into_iter()
            .map(|(tenant, lag)| (TenantId::from(tenant), lag)),
    );
    Ok(DatabaseCounts {
        attributes: pool_attributes(name.as_str(), source.pool()),
        in_progress,
        overdue,
        pending,
        failed,
    })
}
