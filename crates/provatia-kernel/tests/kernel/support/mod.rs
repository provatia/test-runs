//! Helpers of the kernel's tests: installations with a database of their
//! own, clients of their API, a candidate's attempt, the statements
//! PostgreSQL logs, the migration check, and a kernel process beside a
//! stand-in telemetry collector.

pub(crate) mod adaptive;
mod api;
mod candidate;
pub(crate) mod documents;
pub(crate) mod endpoints;
mod installation;
pub(crate) mod migrations;
mod object_requests;
mod observed;
pub(crate) mod operations;
pub(crate) mod scanned;
pub(crate) mod sensitive;
mod statements;
mod tenant;

pub(crate) use api::{Api, Checked, TenantClient};
pub(crate) use candidate::{
    CANDIDATE, CandidateAttempt, ORIGIN, SCOPES, choice, float, image_source, intervene,
    seconds_left, time_left, unanswered, without_grants, without_status,
};
pub(crate) use installation::{
    BACKENDS, Backend, Installation, KernelProcess, kernel_binary_command, test_s3_endpoint,
};
pub(crate) use observed::ObservedKernel;
pub(crate) use statements::{
    assert_acting_for, assert_constant, item_sessions_read, pages_read, reads_attempt_state,
    reads_item_sessions, reads_plan, rows_passed_over, values_bound,
};
pub(crate) use tenant::Tenant;

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use provatia_kernel::id::{AttemptId, DeliveryId};
use sqlx::{PgConnection, PgPool, Postgres, Transaction};
use time::OffsetDateTime;
use uuid::Uuid;

/// The longest a test waits for a change that notifies no one, such as a
/// line in PostgreSQL's log, before it reports what it last read. It
/// bounds a failure alone, so it is long enough for a machine under load.
pub(crate) const POLL_DEADLINE: Duration = Duration::from_secs(30);

/// The wait, in seconds, of a waiting request that a change is to end: one
/// that returns sooner was woken by the change. It is the API's maximum
/// wait, so that what a test does before the change, which may poll
/// PostgreSQL's log more than once, stays well within it.
pub(crate) const WAIT_SECONDS: u64 = 55;

/// Lets `by` pass at once by the clock of `database`, as
/// [`provatia_service_testing::pass_time`] does, with an instance serving all
/// along: its last note that it serves moves with the clock. Without that, the
/// time that passes is an outage.
pub(crate) async fn pass_time(database: &PgPool, by: Duration) {
    let mut passing = database.begin().await.expect("a transaction begins");
    sqlx::query("UPDATE serving SET serves_until = serves_until + $1")
        .bind(by)
        .execute(&mut *passing)
        .await
        .expect("the instance has noted that it serves");
    provatia_service_testing::pass_time(&mut *passing, by).await;
    passing.commit().await.expect("the time passes");
}

/// What `waiting` answers, one or more requests that wait for
/// [`WAIT_SECONDS`], which a change is to end sooner.
pub(crate) async fn woken<T>(waiting: impl Future<Output = T>) -> T {
    let started = Instant::now();
    let answer = waiting.await;
    assert!(
        started.elapsed() < Duration::from_secs(WAIT_SECONDS),
        "the change ends the wait"
    );
    answer
}

/// The value `read` returns once `ready` holds for it, reading every 100
/// ms; after [`POLL_DEADLINE`], the last value read.
pub(crate) async fn poll<T>(read: impl AsyncFnMut() -> T, ready: impl Fn(&T) -> bool) -> T {
    poll_within(POLL_DEADLINE, read, ready).await
}

/// [`poll`], with the last value read after `limit`, as when a spec bounds
/// the time a change takes.
pub(crate) async fn poll_within<T>(
    limit: Duration,
    mut read: impl AsyncFnMut() -> T,
    ready: impl Fn(&T) -> bool,
) -> T {
    let deadline = Instant::now() + limit;
    let mut value = read().await;
    while !ready(&value) && Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(100)).await;
        value = read().await;
    }
    value
}

/// The server process of the session of `connection`.
pub(crate) async fn server_process(connection: &mut PgConnection) -> i32 {
    sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(connection)
        .await
        .expect("the server process is read")
}

/// The server process of a session that waits for a lock the session of
/// the server process `holder` holds, read again until there is one or
/// `ended` holds or [`POLL_DEADLINE`] passes.
pub(crate) async fn waiting_for(database: &PgPool, holder: i32, ended: &AtomicBool) -> Option<i32> {
    poll(
        async || {
            sqlx::query_scalar(
                "SELECT pid FROM pg_stat_activity WHERE $1 = ANY(pg_blocking_pids(pid))",
            )
            .bind(holder)
            .fetch_optional(database)
            .await
            .expect("the sessions waiting for a lock are read")
        },
        |waiting: &Option<i32>| waiting.is_some() || ended.load(Ordering::SeqCst),
    )
    .await
}

/// Locks `table` of `database` in a transaction of the test server's user,
/// so that the kernel's statements that change or lock its rows wait for
/// the transaction, while those that only read them do not.
pub(crate) async fn lock_table(database: &PgPool, table: &str) -> Transaction<'static, Postgres> {
    lock_table_in(database, table, "EXCLUSIVE").await
}

/// Locks `table` of `database` as [`lock_table`] does, but for the statements
/// that lock its rows, which do not wait either.
pub(crate) async fn lock_table_against_changes(
    database: &PgPool,
    table: &str,
) -> Transaction<'static, Postgres> {
    lock_table_in(database, table, "SHARE").await
}

/// Locks `table` of `database` in `mode`, one of PostgreSQL's table-level
/// lock modes.
async fn lock_table_in(
    database: &PgPool,
    table: &str,
    mode: &str,
) -> Transaction<'static, Postgres> {
    let mut transaction = database.begin().await.expect("the transaction opens");
    // The table is one of the kernel's, which the test names.
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "LOCK TABLE {table} IN {mode} MODE"
    )))
    .execute(&mut *transaction)
    .await
    .expect("the table is locked");
    transaction
}

/// Has each insertion into `table` of `database`, one that finds its row in
/// place included, wait once it has run until the transaction returned ends.
pub(crate) async fn hold_after_insertion(
    database: &PgPool,
    table: &str,
) -> Transaction<'static, Postgres> {
    hold_statements(database, &format!("AFTER INSERT ON {table}")).await
}

/// Has each deletion from `table` of `database` wait before it runs, with
/// what its transaction did before done, until the transaction returned ends.
pub(crate) async fn hold_before_deletion(
    database: &PgPool,
    table: &str,
) -> Transaction<'static, Postgres> {
    hold_statements(database, &format!("BEFORE DELETE ON {table}")).await
}

/// Has each statement of `database` that is `at`, such as `AFTER INSERT ON
/// topics`, wait there until the transaction returned ends.
async fn hold_statements(database: &PgPool, at: &str) -> Transaction<'static, Postgres> {
    // The table is one of the kernel's, which the test names.
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
        "CREATE FUNCTION test_wait() RETURNS trigger LANGUAGE plpgsql AS $$
         BEGIN PERFORM pg_advisory_xact_lock_shared(1); RETURN NULL; END $$;
         CREATE TRIGGER test_wait {at}
             FOR EACH STATEMENT EXECUTE FUNCTION test_wait();"
    )))
    .execute(database)
    .await
    .expect("the trigger is created");
    let mut transaction = database.begin().await.expect("the transaction opens");
    sqlx::query("SELECT pg_advisory_xact_lock(1)")
        .execute(&mut *transaction)
        .await
        .expect("the lock is taken");
    transaction
}

/// Has each commit of `change` in `database`, such as `INSERT ON attempts`,
/// wait until the transaction returned ends.
pub(crate) async fn hold_commits(
    database: &PgPool,
    change: &str,
) -> Transaction<'static, Postgres> {
    // The change is one the test names.
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
        "CREATE FUNCTION test_commit_wait() RETURNS trigger LANGUAGE plpgsql AS $$
         BEGIN PERFORM pg_advisory_xact_lock_shared(1); RETURN NULL; END $$;
         CREATE CONSTRAINT TRIGGER test_commit_wait AFTER {change} DEFERRABLE INITIALLY DEFERRED
             FOR EACH ROW EXECUTE FUNCTION test_commit_wait();"
    )))
    .execute(database)
    .await
    .expect("the trigger is created");
    let mut transaction = database.begin().await.expect("the transaction opens");
    sqlx::query("SELECT pg_advisory_xact_lock(1)")
        .execute(&mut *transaction)
        .await
        .expect("the lock is taken");
    transaction
}

/// The kernel's time, which is that of its `database`.
pub(crate) async fn kernel_time(database: &PgPool) -> OffsetDateTime {
    sqlx::query_scalar("SELECT clock_timestamp()")
        .fetch_one(database)
        .await
        .expect("the time is read")
}

/// The month of [`kernel_time`], as the use of a tenant is read by it.
pub(crate) async fn kernel_month(database: &PgPool) -> String {
    kernel_time(database).await.date().to_string()[..7].to_owned()
}

/// Makes `delivery` of `database`, whose end lies ahead, end now, and
/// returns the end: a test makes its requests before the end however long
/// they take.
pub(crate) async fn end_now(database: &PgPool, delivery: &str) -> OffsetDateTime {
    let end = kernel_time(database).await;
    let mut transaction = database.begin().await.expect("the transaction opens");
    for statement in [
        "UPDATE deliveries SET ends_at = $2 WHERE delivery_id = $1",
        "UPDATE delivery_ends SET due_at = $2 WHERE delivery_id = $1",
    ] {
        sqlx::query(statement)
            .bind(delivery_uuid(delivery))
            .bind(end)
            .execute(&mut *transaction)
            .await
            .expect("the end is moved");
    }
    transaction.commit().await.expect("the end is moved");
    end
}

/// The UUID the database holds for the attempt whose identifier is `id`.
pub(crate) fn attempt_uuid(id: &str) -> Uuid {
    id.parse::<AttemptId>()
        .expect("the attempt has an identifier")
        .uuid()
}

/// The UUID the database holds for the delivery whose identifier is `id`.
pub(crate) fn delivery_uuid(id: &str) -> Uuid {
    id.parse::<DeliveryId>()
        .expect("the delivery has an identifier")
        .uuid()
}

/// The identifier of the tenant of the API credential `credential`, which
/// begins its secret.
pub(crate) fn tenant_of(credential: &str) -> &str {
    let tenant = credential
        .strip_prefix("pvk_")
        .expect("a credential begins with pvk_");
    &tenant[..tenant
        .rfind('_')
        .expect("a credential ends with its random part")]
}
