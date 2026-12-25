//! The queues of background work, and the worker that processes the rows of
//! one queue on one database.
//!
//! A worker claims one row at a time, for a lease, through a function that
//! returns only the row's tenant and identifier, and then processes it in
//! transactions of that tenant; the worker of a [`PartitionedQueue`]
//! processes several rows at once, a bounded number of each key. A lease
//! that ends before its row is processed, as when the worker's instance
//! stops, lets a worker of any instance claim the row again, so every row is
//! processed at least once and each step of its processing is written to be
//! repeated. A lease is measured by PostgreSQL's clock, as every time of the
//! kernel is, so that all instances agree when it ends. A worker of an instance
//! that stops claims no more rows, and releases each row it holds when the
//! instance cannot wait for it any longer, so that another instance claims
//! it at once. A row whose processing fails is held back for a wait that
//! doubles with each failure in a row, from [`FIRST_WAIT`] up to
//! [`MAX_WAIT`].

use std::collections::HashMap;
use std::panic::AssertUnwindSafe;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::time::Duration;

use futures_util::FutureExt;
use opentelemetry::metrics::Counter;
use opentelemetry::{KeyValue, global};
use provatia_service::log;
use provatia_service::telemetry::SCOPE;
use serde_json::json;
use time::OffsetDateTime;
use tokio::sync::watch;
use tokio::task::{Id, JoinHandle, JoinSet};
use tokio::time::Instant;
use uuid::Uuid;

use crate::database::{Database, directory_transaction, tenant_transaction, unless_server_gone};
use crate::id::TenantId;

/// How often a worker looks for a row to claim when it found none: work
/// queued while it waits starts at most this long after it is queued.
const POLL_INTERVAL: Duration = Duration::from_secs(1);

/// How long a claim, or its last extension, holds a row: past it, a worker
/// of another instance claims the row again, as when the first stopped.
pub(crate) const LEASE: time::Duration = time::Duration::seconds(60);

/// The wait before a row whose processing failed once is claimed again.
const FIRST_WAIT: time::Duration = time::Duration::seconds(1);

/// The longest wait before a row whose processing keeps failing is claimed
/// again: a deadline whose processing failed is applied at most this long
/// after the failure's cause ends, which delays a candidate's completion
/// by little, while a row that always fails is processed 4 times a minute.
const MAX_WAIT: time::Duration = time::Duration::seconds(16);

/// The rows whose processing failed, by queue.
static FAILURES: LazyLock<Counter<u64>> = LazyLock::new(|| {
    global::meter(SCOPE)
        .u64_counter("provatia.queue.failures")
        .with_description("Queued rows whose processing failed")
        .build()
});

/// A queue of background work, whose rows a [`Worker`] claims and
/// processes.
pub(crate) trait Queue: Send + Sync + 'static {
    /// The queue's name, in logs and metrics.
    const NAME: &'static str;

    /// The statement that claims one row: it binds the lease as `$1`, and
    /// returns the row's tenant, its identifier, and the end of the claim, or
    /// no row when none is due.
    const CLAIM: &'static str;

    /// The statement that releases a row: it binds the row as `$1` and the
    /// end of the lease held as `$2`, and ends the claim only while the row
    /// is held until `$2`.
    const RELEASE: &'static str;

    /// The statement that holds back a row whose processing failed: it
    /// binds the row as `$1`, the end of the lease held as `$2`,
    /// [`FIRST_WAIT`] as `$3`, and [`MAX_WAIT`] as `$4`, and, only while the
    /// row is held until `$2`, counts the failure and holds the row for `$3`
    /// doubled for each earlier failure in a row, at most `$4`, returning the
    /// failures counted.
    const FAIL: &'static str;

    /// Processes the row `lease` holds, on `database`.
    fn process(
        &self,
        database: &Database,
        lease: &mut Lease,
    ) -> impl Future<Output = Result<(), ProcessingFailure>> + Send;
}

/// A queue whose rows each have a key, such as the CAT engine a call goes
/// to, and which a worker processes concurrently: at most
/// [`Self::AT_ONCE`] rows at once, of which at most [`Self::PER_KEY`] share
/// a key, so that rows of one key that take long hold no others. Its
/// [`Queue::CLAIM`] also binds as `$2` the keys at their bound, whose rows
/// it does not claim, and returns the row's key after the end of the claim.
pub(crate) trait PartitionedQueue: Queue {
    /// The rows a worker processes at once.
    const AT_ONCE: usize;
    /// The rows of one key a worker processes at once.
    const PER_KEY: usize;
}

/// A claim on a row of a queue, which its worker extends while it
/// processes the row.
#[derive(Debug)]
pub(crate) struct Lease {
    /// The tenant the row belongs to.
    pub(crate) tenant: TenantId,
    /// The row's identifier: an attempt, or a bulk job.
    pub(crate) row: Uuid,
    /// When the lease ends, as stored.
    held: OffsetDateTime,
}

impl Lease {
    /// The lease on the row `row` of `tenant` that a statement claimed
    /// until `held`, as the statement stored it.
    pub(crate) fn of(tenant: TenantId, row: Uuid, held: OffsetDateTime) -> Self {
        Self { tenant, row, held }
    }

    /// When the lease ends, as stored, which a statement that releases the
    /// row binds so that it releases only a row the lease still holds.
    pub(crate) fn held(&self) -> OffsetDateTime {
        self.held
    }

    /// Extends the lease by [`LEASE`] from now, in a transaction of its
    /// tenant on `database`, if it still holds the row; whether it did. The
    /// new end is kept once the transaction commits, so that a statement
    /// that releases the row binds the end stored. `statement` updates the
    /// row's queue: it binds the row as `$1`, the end of the lease held as
    /// `$2`, and [`LEASE`] as `$3`, changes the row only while it is held
    /// until `$2`, and returns the new end.
    pub(crate) async fn extend(
        &mut self,
        database: &Database,
        statement: &'static str,
    ) -> Result<bool, sqlx::Error> {
        let mut transaction = tenant_transaction(database, self.tenant).await?;
        let extended: Option<OffsetDateTime> = sqlx::query_scalar(statement)
            .bind(self.row)
            .bind(self.held)
            .bind(LEASE)
            .fetch_optional(&mut *transaction)
            .await?;
        transaction.commit().await?;
        if let Some(held) = extended {
            self.held = held;
        }
        Ok(extended.is_some())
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
    /// Starts processing the rows of `queue` on `database`, as `work`
    /// says.
    pub(crate) fn start<Q: Queue>(
        database: Database,
        queue: Q,
        mut work: watch::Receiver<Work>,
    ) -> Self {
        let task = tokio::spawn(async move {
            while *work.borrow() == Work::Claim {
                match claim::<Q>(&database).await {
                    Ok(Some(mut lease)) => {
                        if !process(&queue, &database, &mut lease, &mut work).await {
                            return;
                        }
                    }
                    Ok(None) => idle(&mut work).await,
                    Err(error) => {
                        log_unclaimed::<Q>(&error);
                        idle(&mut work).await;
                    }
                }
            }
        });
        Self(Mutex::new(Some(task)))
    }

    /// Starts processing the rows of `queue` on `database`, several at
    /// once, as [`PartitionedQueue`] bounds them, and as `work` says. The
    /// tasks that process them stop with the worker.
    pub(crate) fn start_partitioned<Q: PartitionedQueue>(
        database: Database,
        queue: Q,
        mut work: watch::Receiver<Work>,
    ) -> Self {
        let queue = Arc::new(queue);
        let task = tokio::spawn(async move {
            let mut running = Running::default();
            while *work.borrow() == Work::Claim {
                if running.tasks.len() >= Q::AT_ONCE {
                    running.join_next().await;
                    continue;
                }
                match claim_partitioned::<Q>(&database, &running.busy(Q::PER_KEY)).await {
                    Ok(Some((mut lease, key))) => {
                        let (queue, database) = (Arc::clone(&queue), database.clone());
                        let mut work = work.clone();
                        let task = running.tasks.spawn(async move {
                            process(&*queue, &database, &mut lease, &mut work).await;
                        });
                        *running.counts.entry(key.clone()).or_default() += 1;
                        running.keys.insert(task.id(), key);
                    }
                    Ok(None) => {
                        // A row's end may free its key, whose rows are then
                        // claimed at once.
                        tokio::select! {
                            () = idle(&mut work) => {}
                            () = running.join_next(), if !running.tasks.is_empty() => {}
                        }
                    }
                    Err(error) => {
                        log_unclaimed::<Q>(&error);
                        idle(&mut work).await;
                    }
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

/// The rows a worker of a [`PartitionedQueue`] processes, each in a task
/// of its own, by key.
#[derive(Default)]
struct Running {
    tasks: JoinSet<()>,
    /// The key of each task's row.
    keys: HashMap<Id, String>,
    /// The tasks of each key.
    counts: HashMap<String, usize>,
}

impl Running {
    /// The keys with `bound` rows processed.
    fn busy(&self, bound: usize) -> Vec<String> {
        self.counts
            .iter()
            .filter(|(_, count)| **count >= bound)
            .map(|(key, _)| key.clone())
            .collect()
    }

    /// Waits until a task ends, and lets go of its key.
    async fn join_next(&mut self) {
        let Some(joined) = self.tasks.join_next_with_id().await else {
            return;
        };
        let id = joined.map_or_else(|error| error.id(), |(id, ())| id);
        if let Some(key) = self.keys.remove(&id)
            && let Some(count) = self.counts.get_mut(&key)
        {
            *count -= 1;
            if *count == 0 {
                self.counts.remove(&key);
            }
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

/// Claims a row of `Q` on `database` for [`LEASE`], if one is due.
async fn claim<Q: Queue>(database: &Database) -> Result<Option<Lease>, sqlx::Error> {
    let claiming = async {
        let mut transaction = directory_transaction(database).await?;
        let claimed: Option<(Uuid, Uuid, OffsetDateTime)> = sqlx::query_as(Q::CLAIM)
            .bind(LEASE)
            .fetch_optional(&mut *transaction)
            .await?;
        transaction.commit().await?;
        Ok::<_, sqlx::Error>(claimed)
    };
    let claimed = unless_server_gone(claiming).await?;
    Ok(claimed.map(|(tenant, row, held)| Lease {
        tenant: TenantId::from(tenant),
        row,
        held,
    }))
}

/// Claims a row of `Q` on `database` for [`LEASE`], if one is due whose
/// key is none of `busy`; returns its lease and key.
async fn claim_partitioned<Q: PartitionedQueue>(
    database: &Database,
    busy: &[String],
) -> Result<Option<(Lease, String)>, sqlx::Error> {
    let claiming = async {
        let mut transaction = directory_transaction(database).await?;
        let claimed: Option<(Uuid, Uuid, OffsetDateTime, String)> = sqlx::query_as(Q::CLAIM)
            .bind(LEASE)
            .bind(busy)
            .fetch_optional(&mut *transaction)
            .await?;
        transaction.commit().await?;
        Ok::<_, sqlx::Error>(claimed)
    };
    let claimed = unless_server_gone(claiming).await?;
    Ok(claimed.map(|(tenant, row, held, key)| (Lease::of(TenantId::from(tenant), row, held), key)))
}

/// Processes the row of `Q` that `lease` holds on `database`, reporting a
/// failure, or releases it unprocessed once `work` says to abandon it;
/// whether it was processed.
async fn process<Q: Queue>(
    queue: &Q,
    database: &Database,
    lease: &mut Lease,
    work: &mut watch::Receiver<Work>,
) -> bool {
    tokio::select! {
        processed = caught(unless_server_gone(queue.process(database, lease))) => {
            if let Err(failure) = processed {
                let failures = back_off::<Q>(database, lease).await;
                report::<Q>(lease, &failure, failures);
            }
            true
        }
        () = until(work, Work::Abandon) => {
            release::<Q>(database, lease).await;
            false
        }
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

/// Logs `failure`, that of the row of `Q` that `lease` holds, with the row's
/// failures in a row when they were counted, and counts it.
fn report<Q: Queue>(lease: &Lease, failure: &ProcessingFailure, failures: Option<i32>) {
    let mut fields = vec![
        ("queue", json!(Q::NAME)),
        ("tenant", json!(lease.tenant)),
        ("row", json!(lease.row)),
        ("failures", json!(failures)),
    ];
    if let Some(cause) = failure.cause() {
        fields.push(("error", json!(log::chain(cause))));
    }
    log::error("a queued row was not processed", fields);
    FAILURES.add(1, &[KeyValue::new("provatia.queue", Q::NAME)]);
}

/// Holds back the row of `Q` that `lease` holds on `database`, as
/// [`Queue::FAIL`] states, and returns its failures in a row; none when
/// another claim holds the row or the database failed, which is logged,
/// and after which the row is claimed again once the lease ends.
async fn back_off<Q: Queue>(database: &Database, lease: &Lease) -> Option<i32> {
    let held = async {
        let mut transaction = tenant_transaction(database, lease.tenant).await?;
        let failures: Option<i32> = sqlx::query_scalar(Q::FAIL)
            .bind(lease.row)
            .bind(lease.held)
            .bind(FIRST_WAIT)
            .bind(MAX_WAIT)
            .fetch_optional(&mut *transaction)
            .await?;
        transaction.commit().await?;
        Ok::<_, sqlx::Error>(failures)
    };
    match unless_server_gone(held).await {
        Ok(failures) => failures,
        Err(error) => {
            log::error(
                "a queued row whose processing failed was not held back",
                [
                    ("queue", json!(Q::NAME)),
                    ("tenant", json!(lease.tenant)),
                    ("row", json!(lease.row)),
                    ("error", json!(log::chain(&error))),
                ],
            );
            None
        }
    }
}

/// Logs that the rows of `Q` were not claimed, for `error`.
fn log_unclaimed<Q: Queue>(error: &sqlx::Error) {
    log::error(
        "a queue's rows were not claimed",
        [
            ("queue", json!(Q::NAME)),
            ("error", json!(log::chain(error))),
        ],
    );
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

/// Releases the row of `Q` that `lease` holds on `database`, so that a
/// worker of any instance claims it again at once. A failure is logged, and
/// the row is claimed again once the lease ends.
async fn release<Q: Queue>(database: &Database, lease: &Lease) {
    let released = async {
        let mut transaction = tenant_transaction(database, lease.tenant).await?;
        sqlx::query(Q::RELEASE)
            .bind(lease.row)
            .bind(lease.held)
            .execute(&mut *transaction)
            .await?;
        transaction.commit().await
    };
    if let Err(error) = unless_server_gone(released).await {
        log::error(
            "a queued row was not released",
            [
                ("queue", json!(Q::NAME)),
                ("tenant", json!(lease.tenant)),
                ("row", json!(lease.row)),
                ("error", json!(log::chain(&error))),
            ],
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
