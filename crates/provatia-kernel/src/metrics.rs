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

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use opentelemetry::{KeyValue, global};
use provatia_service::telemetry::SCOPE;
use provatia_service::transactions::unless_server_gone;
use provatia_service::{log, pool_attributes};
use serde_json::json;
use uuid::Uuid;

use crate::configuration::DatabaseName;
use crate::database::{Database, directory_transaction};
use crate::id::TenantId;
use crate::leases::{InstallationLease, LeasedWork};
use crate::tenancy::Directory;

/// How often the instance holding the lease reads the counts, so that an
/// export carries values at most this old.
const GAUGES_READ_INTERVAL: Duration = Duration::from_secs(5);

/// The connections of the pool apart from requests' through which the
/// counts of a database other than `main` are read; those of `main` are
/// read through the pool of the tenant directory.
const COUNTS_POOL_SIZE: u32 = 1;

/// Registers the gauges, which report what stands in the counts returned.
fn register() -> Arc<Mutex<Counts>> {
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
        "Attempts whose deadline has passed and is not yet applied",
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
        .f64_observable_gauge("provatia.events.lag")
        .with_unit("s")
        .with_description(
            "Time since the first event was recorded that a client of the tenant has not read",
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
    read
}

/// The counts last read, which the gauges report.
#[derive(Debug, Default)]
struct Counts {
    /// Those of each database read.
    databases: Vec<DatabaseCounts>,
    /// The largest lag of each tenant's clients following the event log, in
    /// seconds.
    lags: Vec<(TenantId, f64)>,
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

/// Has the gauges report the counts of every database of `directory`, for as
/// long as it is polled, read every [`GAUGES_READ_INTERVAL`] while this
/// instance holds the lease on them, and none while it does not. A failed
/// read is logged, and the database's counts are left out until the next one.
pub(crate) async fn keep_reading(directory: Arc<Directory>) {
    let read = register();
    let lease = InstallationLease::new(LeasedWork::Gauges);
    let databases = directory.databases();
    // Pools apart from the pool of requests, connected when first read.
    let sources: Vec<(&DatabaseName, Database)> = databases
        .with_names()
        .map(|(name, database)| {
            let source = if *name == DatabaseName::main() {
                databases.directory().clone()
            } else {
                database.with_own_pool(COUNTS_POOL_SIZE)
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
    lags: &mut Vec<(TenantId, f64)>,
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
    let read: Vec<(Uuid, f64)> =
        sqlx::query_as("SELECT tenant_id, seconds FROM provatia_event_lags(now())")
            .fetch_all(&mut *transaction)
            .await?;
    transaction.commit().await?;
    lags.extend(
        read.into_iter()
            .map(|(tenant, seconds)| (TenantId::from(tenant), seconds)),
    );
    Ok(DatabaseCounts {
        attributes: pool_attributes(name.as_str(), source.pool()),
        in_progress,
        overdue,
        pending,
        failed,
    })
}
