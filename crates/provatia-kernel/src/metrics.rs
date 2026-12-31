//! The gauges of the operational metrics: the attempts in progress, the
//! attempts overdue, the failures in a row of the calls that wait for a CAT
//! engine, and the largest lag of each tenant's clients following the event
//! log.
//!
//! The counts, which span every tenant, are read by the instance that holds
//! the lease on them, every [`GAUGES_READ_INTERVAL`], so that each is reported
//! once for the installation, through functions that return counts, lags, and
//! identifiers alone. They are read through connections apart from the pool of
//! requests, so that a pool that requests exhaust leaves them readable. Each
//! gauge is observable: an export carries the values last read, a lag of 0 for
//! a tenant whose clients have read all, and no series of counts that were not
//! read, of a tenant that is suspended or whose log nobody reads, or of an
//! instance that no longer holds the lease.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use opentelemetry::{KeyValue, global};
use provatia_service::log;
use provatia_service::telemetry::SCOPE;
use provatia_service::transactions::unless_server_gone;
use serde_json::json;
use uuid::Uuid;

use crate::database::{Database, directory_transaction};
use crate::id::TenantId;
use crate::leases::{InstallationLease, LeasedWork};

/// How often the instance holding the lease reads the counts, so that an
/// export carries values at most this old.
const GAUGES_READ_INTERVAL: Duration = Duration::from_secs(5);

/// Has the gauges report the counts of `database`, for as long as it is
/// polled, read every [`GAUGES_READ_INTERVAL`] while this instance holds the
/// lease on them, and none while it does not. A failed read is logged, and
/// the counts are left out until the next one.
pub(crate) async fn keep_reading(database: Database) {
    let read = register();
    let lease = InstallationLease::new(LeasedWork::Gauges);
    loop {
        let counts = match unless_server_gone(lease.hold(&database)).await {
            Ok(true) => unless_server_gone(read_counts(&database))
                .await
                .inspect_err(|error| {
                    log::error(
                        "the gauges were not read",
                        [("error", json!(log::chain(error)))],
                    );
                })
                .ok(),
            Ok(false) => None,
            Err(error) => {
                log::error(
                    "the lease on the gauges was not taken",
                    [("error", json!(log::chain(&error)))],
                );
                None
            }
        };
        *read.lock().unwrap_or_else(PoisonError::into_inner) = counts;
        tokio::time::sleep(GAUGES_READ_INTERVAL).await;
    }
}

/// Registers the gauges, which report what stands in the counts returned.
fn register() -> Arc<Mutex<Option<Counts>>> {
    let read = Arc::new(Mutex::new(None::<Counts>));
    let meter = global::meter(SCOPE);
    let counted = |name: &'static str,
                   unit: &'static str,
                   description: &'static str,
                   value: fn(&Counts) -> i64| {
        let read = Arc::clone(&read);
        meter
            .i64_observable_gauge(name)
            .with_unit(unit)
            .with_description(description)
            .with_callback(move |observer| {
                if let Some(counts) = &*read.lock().unwrap_or_else(PoisonError::into_inner) {
                    observer.observe(value(counts), &[]);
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
            for (tenant, lag) in read.iter().flat_map(|counts| &counts.lags) {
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
#[derive(Debug)]
struct Counts {
    in_progress: i64,
    overdue: i64,
    failed: i64,
    /// The largest lag of each tenant's clients following the event log, in
    /// seconds.
    lags: Vec<(TenantId, f64)>,
}

/// Reads the counts of `database`.
async fn read_counts(database: &Database) -> Result<Counts, sqlx::Error> {
    let mut transaction = directory_transaction(database).await?;
    let (in_progress, overdue, failed): (i64, i64, i64) = sqlx::query_as(
        "SELECT provatia_attempts_in_progress(), provatia_attempts_overdue(now()),
                provatia_cat_engine_failures()",
    )
    .fetch_one(&mut *transaction)
    .await?;
    let lags: Vec<(Uuid, f64)> =
        sqlx::query_as("SELECT tenant_id, seconds FROM provatia_event_lags(now())")
            .fetch_all(&mut *transaction)
            .await?;
    transaction.commit().await?;
    Ok(Counts {
        in_progress,
        overdue,
        failed,
        lags: lags
            .into_iter()
            .map(|(tenant, seconds)| (TenantId::from(tenant), seconds))
            .collect(),
    })
}
