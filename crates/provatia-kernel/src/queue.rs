//! The queues of background work, and the worker that processes the rows of
//! one queue on one database.
//!
//! A worker claims rows for a lease, through a function that returns only
//! the tenant, the identifier, and the key of each, and then processes each
//! in transactions of its tenant. A lease that ends before its row is
//! processed, as when the worker's instance is lost, lets a worker of any
//! instance claim the row again, so every row is processed at least once and
//! each step of its processing is written to be repeated. A lease is measured
//! by PostgreSQL's clock, as every time of the kernel is, so that all
//! instances agree when it ends. A worker of an instance that stops claims no
//! more rows, and releases each row it holds when the instance cannot wait
//! for it any longer, so that another instance claims it at once. A row whose
//! processing fails is held back for a wait that doubles with each failure in
//! a row, from [`FIRST_WAIT`] up to [`MAX_WAIT`], and then processed beside
//! the rows that did not fail, so that it holds up none of them.

use std::collections::HashMap;
use std::panic::AssertUnwindSafe;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::time::Duration;

use futures_util::FutureExt;
use opentelemetry::metrics::Counter;
use opentelemetry::{KeyValue, global};
use provatia_service::log;
use provatia_service::telemetry::SCOPE;
use provatia_service::transactions::unless_server_gone;
use serde_json::{Value, json};
use sqlx::postgres::PgArguments;
use sqlx::query::QueryAs;
use sqlx::{AssertSqlSafe, Postgres};
use time::OffsetDateTime;
use tokio::sync::watch;
use tokio::task::{Id, JoinHandle, JoinSet};
use tokio::time::Instant;
use uuid::Uuid;

use crate::database::{Database, Transaction, directory_transaction, tenant_transaction};
use crate::id::TenantId;

/// How often a worker looks for a row to claim when it found none: work
/// starts at most this long after it is due.
const POLL_INTERVAL: Duration = Duration::from_secs(1);

/// How long a claim, or its last extension, holds a row: past it, a worker
/// of another instance claims the row again, as when the first stopped.
pub(crate) const LEASE: time::Duration = time::Duration::seconds(60);

/// The wait before a row whose processing failed once is claimed again.
const FIRST_WAIT: time::Duration = time::Duration::seconds(1);

/// The longest wait before a row whose processing keeps failing is claimed
/// again, as long as that of the assessment platform's queue, so that one
/// alarm serves both. Work goes on at most this long after the cause of its
/// failures ends, and at most as long as it lasted, while a row that always
/// fails is processed 15 times an hour.
const MAX_WAIT: time::Duration = time::Duration::minutes(4);

/// The failures of background work, by queue: of the processing of a row, and
/// of a claim, without which no row is processed.
static FAILURES: LazyLock<Counter<u64>> = LazyLock::new(|| {
    global::meter(SCOPE)
        .u64_counter("provatia.queue.failures")
        .with_unit("{failure}")
        .with_description("Queued rows whose processing failed, and claims of rows that failed")
        .build()
});

/// The table of a queue. Whatever the work of a row is, its `claimed_until`
/// says until when no worker claims it, and its `processing_failures` how
/// many times in a row its processing failed.
#[derive(Debug, Clone, Copy)]
pub(crate) struct QueueTable {
    /// The table's name, by which logs and metrics name the queue.
    pub(crate) name: &'static str,
    /// The column that identifies a row.
    pub(crate) id: &'static str,
}

impl QueueTable {
    /// Counts a failure of the queue.
    fn count_failure(self) {
        FAILURES.add(1, &[KeyValue::new("provatia.queue", self.name)]);
    }
}

/// A queue of background work, whose rows a [`Worker`] claims and processes.
pub(crate) trait Queue: Send + Sync + 'static {
    /// The table that holds the rows.
    const TABLE: QueueTable;

    /// Whether [`Database::queued`] wakes the queue's worker before its next
    /// look, as for the calls to CAT engines, which candidates wait for.
    const WOKEN: bool = false;

    /// Processes the row `lease` holds, on `database`.
    fn process(
        &self,
        database: &Database,
        lease: &mut Lease,
    ) -> impl Future<Output = Result<(), ProcessingFailure>> + Send;
}

/// A claim on a row of a queue, which its worker extends while it
/// processes the row.
#[derive(Debug)]
pub(crate) struct Lease {
    /// The tenant the row belongs to.
    pub(crate) tenant: TenantId,
    /// The row's identifier: that of an attempt, a delivery, a bulk job, or
    /// a call to a CAT engine.
    pub(crate) row: Uuid,
    /// The table that holds the row.
    table: QueueTable,
    /// When the lease ends, as stored.
    held: OffsetDateTime,
}

/// A statement that changes a row and returns its `claimed_until` and
/// `processing_failures`.
type Change = QueryAs<'static, Postgres, (Option<OffsetDateTime>, i32), PgArguments>;

impl Lease {
    /// The lease on the row `row` of `tenant` in `table`, claimed until
    /// `held`, as stored.
    pub(crate) fn of(
        table: QueueTable,
        (tenant, row): (TenantId, Uuid),
        held: OffsetDateTime,
    ) -> Self {
        Self {
            tenant,
            row,
            table,
            held,
        }
    }

    /// Extends the lease by [`LEASE`] from now, in a transaction of its
    /// tenant on `database`; whether it still held the row. The new end is
    /// kept once the transaction commits, as it is stored then.
    pub(crate) async fn extend(&mut self, database: &Database) -> Result<bool, sqlx::Error> {
        let mut transaction = tenant_transaction(database, self.tenant).await?;
        let extended = self
            .update("claimed_until = now() + $3")
            .bind(LEASE)
            .fetch_optional(&mut *transaction)
            .await?;
        transaction.commit().await?;
        if let Some((Some(held), _)) = extended {
            self.held = held;
        }
        Ok(extended.is_some())
    }

    /// Lets go of the row in `transaction`, so that a worker of any instance
    /// claims it at once.
    pub(crate) async fn release(&self, transaction: &mut Transaction) -> Result<(), sqlx::Error> {
        let release = self.update("claimed_until = NULL");
        release.fetch_optional(&mut **transaction).await.map(drop)
    }

    /// Deletes the row, whose work is done, in `transaction`; whether the
    /// lease still held it.
    pub(crate) async fn delete(&self, transaction: &mut Transaction) -> Result<bool, sqlx::Error> {
        let delete = self.while_held(&format!("DELETE FROM {}", self.table.name));
        Ok(delete.fetch_optional(&mut **transaction).await?.is_some())
    }

    /// Holds back the row, whose processing failed, for [`FIRST_WAIT`]
    /// doubled for each earlier failure in a row, at most [`MAX_WAIT`], in a
    /// transaction of its tenant on `database`; returns its failures in a
    /// row, or `None` when another claim holds it.
    async fn hold_back(&self, database: &Database) -> Result<Option<i32>, sqlx::Error> {
        let mut transaction = tenant_transaction(database, self.tenant).await?;
        let held_back = self
            .update(
                "processing_failures = processing_failures + 1,
                 claimed_until = now() + least($3 * power(2, least(processing_failures, 30)), $4)",
            )
            .bind(FIRST_WAIT)
            .bind(MAX_WAIT)
            .fetch_optional(&mut *transaction)
            .await?;
        transaction.commit().await?;
        Ok(held_back.map(|(_, failures)| failures))
    }

    /// An update of the row that sets `set`, whose parameters begin with
    /// `$3`, while the lease holds it.
    pub(crate) fn update(&self, set: &'static str) -> Change {
        self.while_held(&format!("UPDATE {} SET {set}", self.table.name))
    }

    /// `change` of the row, which changes and returns nothing once another
    /// claim, or none, holds it.
    fn while_held(&self, change: &str) -> Change {
        // Every part is a text of the kernel's own code.
        sqlx::query_as(AssertSqlSafe(format!(
            "{change} WHERE {} = $1 AND claimed_until = $2
             RETURNING claimed_until, processing_failures",
            self.table.id
        )))
        .bind(self.row)
        .bind(self.held)
    }

    /// Logs the warning `message` about the row, which is claimed again
    /// whatever failed, with what names the row and `more`.
    fn log(&self, message: &str, more: impl IntoIterator<Item = (&'static str, Value)>) {
        let fields = [
            ("queue", json!(self.table.name)),
            ("tenant", json!(self.tenant)),
            ("row", json!(self.row)),
        ];
        log::warning(message, fields.into_iter().chain(more));
    }
}

/// What the workers of an instance do: process rows while it serves, claim
/// no more once it stops, and give up the rows they hold once it can no
/// longer wait for them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Work {
    /// Rows are claimed and processed.
    Claim,
    /// The rows held are processed, and no other is claimed.
    Finish,
    /// The rows held are released unprocessed.
    Abandon,
}

/// The worker that processes the rows of one queue on one database. It
/// stops when dropped, or as [`Work`] tells it.
#[derive(Debug)]
pub(crate) struct Worker(Mutex<Option<JoinHandle<()>>>);

impl Worker {
    /// Starts processing the rows of `queue` on `database`, as `work` says.
    /// The tasks that process them stop with the worker.
    pub(crate) fn start<Q: Queue>(
        database: Database,
        queue: Q,
        mut work: watch::Receiver<Work>,
    ) -> Self {
        let queue = Arc::new(queue);
        #[expect(
            clippy::disallowed_methods,
            reason = "a worker that stops waits for its rows"
        )]
        let task = tokio::spawn(async move {
            let mut running = Running::default();
            while *work.borrow() == Work::Claim {
                // Taken before the claim, so that a row the claim is too
                // early for ends the wait.
                let queued = database.queued();
                let keys: Vec<&str> = running.keys.values().map(String::as_str).collect();
                match claim::<Q>(&database, &keys).await {
                    Ok(claimed) => {
                        for (mut lease, key) in claimed {
                            let (queue, database) = (Arc::clone(&queue), database.clone());
                            let mut work = work.clone();
                            let task = running.tasks.spawn(async move {
                                process(&*queue, &database, &mut lease, &mut work).await;
                            });
                            running.keys.insert(task.id(), key);
                        }
                    }
                    Err(error) => {
                        Q::TABLE.count_failure();
                        log::warning(
                            "a queue's rows were not claimed",
                            [
                                ("queue", json!(Q::TABLE.name)),
                                ("error", json!(log::chain(&error))),
                            ],
                        );
                    }
                }
                // A row that ends lets the next of its key be claimed at once.
                tokio::select! {
                    () = idle(&mut work) => {}
                    () = queued, if Q::WOKEN => {}
                    () = running.join_next(), if !running.tasks.is_empty() => {}
                }
            }
            // Each row held is processed, or released once abandoned.
            while !running.tasks.is_empty() {
                running.join_next().await;
            }
        });
        Self(Mutex::new(Some(task)))
    }

    /// Waits until the worker has stopped, once [`Work`] no longer lets it
    /// claim, or until `deadline`, after which it runs on until it is
    /// dropped.
    pub(crate) async fn stopped(&self, deadline: Instant) {
        let task = self.0.lock().unwrap_or_else(PoisonError::into_inner).take();
        if let Some(mut task) = task
            && tokio::time::timeout_at(deadline, &mut task).await.is_err()
        {
            *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(task);
        }
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        if let Some(task) = self.0.lock().unwrap_or_else(PoisonError::into_inner).take() {
            task.abort();
        }
    }
}

/// The rows a worker processes, each in a task of its own.
#[derive(Default)]
struct Running {
    tasks: JoinSet<()>,
    /// The key of each task's row.
    keys: HashMap<Id, String>,
}

impl Running {
    /// Waits until a task ends, and lets go of its key.
    async fn join_next(&mut self) {
        if let Some(joined) = self.tasks.join_next_with_id().await {
            self.keys
                .remove(&joined.map_or_else(|error| error.id(), |(id, ())| id));
        }
    }
}

/// Why processing a queued row failed.
#[derive(Debug)]
pub(crate) enum ProcessingFailure {
    /// The database failed.
    Database(sqlx::Error),
    /// The object store failed.
    ObjectStore(object_store::Error),
    /// Restoring or changing an attempt failed; its problem was logged,
    /// with its cause, when it was made.
    Attempt,
    /// What the row asks for cannot be prepared, which the kernel's
    /// configuration or its stored data causes.
    Preparation(Box<dyn std::error::Error + Send + Sync>),
    /// The processing panicked, which printed why.
    Panicked,
}

impl ProcessingFailure {
    /// What made it fail, unless that was logged when it happened.
    fn cause(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Database(error) => Some(error),
            Self::ObjectStore(error) => Some(error),
            Self::Preparation(error) => Some(error.as_ref()),
            Self::Attempt | Self::Panicked => None,
        }
    }
}

impl From<sqlx::Error> for ProcessingFailure {
    fn from(error: sqlx::Error) -> Self {
        ProcessingFailure::Database(error)
    }
}

impl From<object_store::Error> for ProcessingFailure {
    fn from(error: object_store::Error) -> Self {
        ProcessingFailure::ObjectStore(error)
    }
}

/// Claims for [`LEASE`] the rows of `Q` due on `database` that a worker may
/// process beside those of the keys `running`: a bounded number of each key,
/// such as those that failed, or those of one CAT engine. The function of the
/// queue's table returns the tenant, the identifier, the end of the claim,
/// and the key of each row; this returns the lease and the key of each.
async fn claim<Q: Queue>(
    database: &Database,
    running: &[&str],
) -> Result<Vec<(Lease, String)>, sqlx::Error> {
    let name = Q::TABLE.name;
    let claiming = async {
        let mut transaction = directory_transaction(database).await?;
        let claimed: Vec<(Uuid, Uuid, OffsetDateTime, String)> = sqlx::query_as(AssertSqlSafe(
            format!("SELECT * FROM provatia_claim_{name}(now(), $1, $2)"),
        ))
        .bind(LEASE)
        .bind(running)
        .fetch_all(&mut *transaction)
        .await?;
        transaction.commit().await?;
        Ok::<_, sqlx::Error>(claimed)
    };
    Ok(unless_server_gone(claiming)
        .await?
        .into_iter()
        .map(|(tenant, row, held, key)| {
            let lease = Lease::of(Q::TABLE, (TenantId::from(tenant), row), held);
            (lease, key)
        })
        .collect())
}

/// Processes the row of `Q` that `lease` holds on `database`, reporting a
/// failure, or releases it unprocessed once `work` says to abandon it.
async fn process<Q: Queue>(
    queue: &Q,
    database: &Database,
    lease: &mut Lease,
    work: &mut watch::Receiver<Work>,
) {
    tokio::select! {
        processed = caught(unless_server_gone(queue.process(database, lease))) => {
            if let Err(failure) = processed {
                let failures = hold_back(database, lease).await;
                report(lease, &failure, failures);
            }
        }
        () = until(work, Work::Abandon) => release(database, lease).await,
    }
}

/// What `processing` comes to, a panic taken as a failure: the worker of an
/// instance runs on, whatever a row holds.
async fn caught(
    processing: impl Future<Output = Result<(), ProcessingFailure>>,
) -> Result<(), ProcessingFailure> {
    // A panic leaves no transaction committed, and nothing else of the
    // processing is used after it.
    AssertUnwindSafe(processing)
        .catch_unwind()
        .await
        .unwrap_or(Err(ProcessingFailure::Panicked))
}

/// Logs `failure`, that of the row `lease` holds, with the row's failures in
/// a row when they were counted, and counts it.
fn report(lease: &Lease, failure: &ProcessingFailure, failures: Option<i32>) {
    let cause = failure
        .cause()
        .map(|cause| ("error", json!(log::chain(cause))));
    lease.log(
        "a queued row was not processed",
        [("failures", json!(failures))].into_iter().chain(cause),
    );
    lease.table.count_failure();
}

/// Holds back the row `lease` holds on `database`, and returns its failures
/// in a row; none when another claim holds the row or the database failed,
/// which is logged, and after which the row is claimed again once the lease
/// ends.
async fn hold_back(database: &Database, lease: &Lease) -> Option<i32> {
    match unless_server_gone(lease.hold_back(database)).await {
        Ok(failures) => failures,
        Err(error) => {
            lease.log(
                "a queued row whose processing failed was not held back",
                [("error", json!(log::chain(&error)))],
            );
            None
        }
    }
}

/// Waits until `work` is `expected`, or forever once its sender is gone,
/// whose instance then aborts the worker.
async fn until(work: &mut watch::Receiver<Work>, expected: Work) {
    if work.wait_for(|work| *work == expected).await.is_err() {
        std::future::pending::<()>().await;
    }
}

/// Waits [`POLL_INTERVAL`], or until `work` no longer lets the worker claim.
async fn idle(work: &mut watch::Receiver<Work>) {
    // Either way, the worker then reads what to do next.
    let _ = tokio::time::timeout(POLL_INTERVAL, work.wait_for(|work| *work != Work::Claim)).await;
}

/// Releases the row `lease` holds on `database`. A failure is logged, and
/// the row is claimed again once the lease ends.
async fn release(database: &Database, lease: &Lease) {
    let released = async {
        let mut transaction = tenant_transaction(database, lease.tenant).await?;
        lease.release(&mut transaction).await?;
        transaction.commit().await
    };
    if let Err(error) = unless_server_gone(released).await {
        lease.log(
            "a queued row was not released",
            [("error", json!(log::chain(&error)))],
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_processing_that_panics_fails_and_ends_no_worker() {
        assert!(matches!(
            caught(async { panic!("the row is one the kernel cannot process") }).await,
            Err(ProcessingFailure::Panicked)
        ));
        assert!(caught(async { Ok(()) }).await.is_ok());
    }
}
