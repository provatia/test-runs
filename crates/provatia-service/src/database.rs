//! The limits on a binary's connections to PostgreSQL. Past each, the
//! operation fails instead of waiting, so a database that stops answering
//! fails requests within a known time. The share of a pool in use tells how
//! near its requests are to waiting for a connection.

use std::io;
use std::str::FromStr;
use std::time::Duration;

use opentelemetry::global;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use sqlx::{ConnectOptions, Connection, PgConnection, PgPool};

use crate::outages::NOT_RECORDED;
use crate::telemetry::SCOPE;
use crate::transactions::LONGEST_SILENCE;

/// The timeout of opening a connection, or of taking one from a pool: past
/// it the request fails, and may be repeated.
pub(crate) const DATABASE_CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// The statement timeout. A request's statements touch the rows of that
/// request, so one running longer is a fault to report, not to wait for; a
/// migration that needs longer sets `statement_timeout` itself, and a removal
/// has none ([`lift_statement_timeout`]).
const STATEMENT_TIMEOUT: Duration = Duration::from_secs(30);
/// The timeout of a statement's wait for a lock, which another request
/// holds for one transaction.
const LOCK_TIMEOUT: Duration = Duration::from_secs(10);

/// The options of connections to the database at `url`, whose sessions
/// start with the statement and lock timeouts of this module, and which the
/// server ends once a transaction of theirs has sent nothing for
/// [`LONGEST_SILENCE`]: the client is gone or has given the transaction up, and
/// its locks would hold up the others for as long as the server takes its
/// connection to be alive.
///
/// # Errors
///
/// Returns why `url` is not a PostgreSQL URL.
pub fn connect_options(url: &str) -> Result<PgConnectOptions, sqlx::Error> {
    Ok(PgConnectOptions::from_str(url)?.options([
        ("statement_timeout", milliseconds(STATEMENT_TIMEOUT)),
        ("lock_timeout", milliseconds(LOCK_TIMEOUT)),
        (
            "idle_in_transaction_session_timeout",
            milliseconds(LONGEST_SILENCE),
        ),
    ]))
}

/// Lets each statement of `transaction` run for as long as it takes: that of
/// a removal, which an operator's command waits for and no request, deletes
/// every row of its owner, however many there are.
///
/// # Errors
///
/// Returns the database's error when the setting cannot be changed.
pub async fn lift_statement_timeout(transaction: &mut PgConnection) -> Result<(), sqlx::Error> {
    sqlx::raw_sql("SET LOCAL statement_timeout = 0")
        .execute(transaction)
        .await?;
    Ok(())
}

/// How long a connection with nothing to do may take to answer, as a pool
/// takes it back or hands it out, before another is opened in its place.
/// Chosen, not measured: a server too slow for it costs a new connection.
pub(crate) const IDLE_ANSWER: Duration = Duration::from_millis(500);

/// SQLSTATE `lock_not_available`, which a statement waiting for a lock past
/// `lock_timeout` fails with.
const LOCK_NOT_AVAILABLE: &str = "55P03";
/// SQLSTATE `query_canceled`, which a statement running past
/// `statement_timeout` fails with.
const QUERY_CANCELED: &str = "57014";
/// SQLSTATE `deadlock_detected`, which PostgreSQL fails one of the
/// transactions with that wait for one another's locks.
const DEADLOCK_DETECTED: &str = "40P01";
/// SQLSTATE `admin_shutdown`, with which a server that stops, or an operator,
/// ends a connection. A server that crashes tells it in a warning, which sqlx
/// passes over, and closes the connection; one that takes no connections yet
/// is asked again by the pool until its acquire timeout.
const ADMIN_SHUTDOWN: &str = "57P01";
/// SQLSTATE `idle_in_transaction_session_timeout`, with which the server ends
/// a connection whose transaction has sent nothing for [`LONGEST_SILENCE`], as
/// one of an instance that stood still.
const SILENT_IN_TRANSACTION: &str = "25P03";
/// The class of SQLSTATE for insufficient resources, such as `disk_full`,
/// which a statement fails with that needs more room on the server's disk, or
/// more memory, than is left, while the server answers others.
const INSUFFICIENT_RESOURCES: &str = "53";

/// Whether `error` says that the database was out of reach, too busy, or out
/// of room: no connection of the pool freed within its acquire timeout, a
/// connection failed or the server ended it, a statement waited for a lock, or
/// ran, past the timeout [`connect_options`] sets for it, its wait for a lock
/// would not have ended, the lock's holder waiting for it in turn, the server
/// lacked disk or memory for it, the operation did not complete [`within`] its
/// limit, or the service has yet to record an outage ([`crate::outages`]). A
/// request it failed may succeed when repeated, unlike one any other database
/// error failed. A commit it failed may have taken effect.
#[must_use]
pub fn is_database_unavailable(error: &sqlx::Error) -> bool {
    match error {
        sqlx::Error::PoolTimedOut | sqlx::Error::Io(_) => true,
        sqlx::Error::Database(database) => database.code().is_some_and(|code| {
            code.starts_with(INSUFFICIENT_RESOURCES)
                || matches!(
                    &*code,
                    LOCK_NOT_AVAILABLE
                        | QUERY_CANCELED
                        | DEADLOCK_DETECTED
                        | ADMIN_SHUTDOWN
                        | SILENT_IN_TRANSACTION
                        | NOT_RECORDED
                )
        }),
        _ => false,
    }
}

/// The options of a pool that takes at most `DATABASE_CONNECT_TIMEOUT` to hand
/// out a connection, of which `IDLE_ANSWER` for one it kept, so that time is
/// left to open another in the place of one whose server is gone.
#[must_use]
pub fn pool_options() -> PgPoolOptions {
    PgPoolOptions::new()
        .acquire_timeout(DATABASE_CONNECT_TIMEOUT)
        // In the place of the pool's own test, which has no limit of its own.
        .test_before_acquire(false)
        .before_acquire(|connection, _| {
            Box::pin(async move {
                within(IDLE_ANSWER, connection.ping()).await?;
                Ok(true)
            })
        })
}

/// A pool of at most `size` connections to the database at `url`, one of them
/// opened, with the bounds of [`connect_options`] and [`pool_options`].
///
/// # Errors
///
/// Returns why `url` is not a PostgreSQL URL, or why the server gives no
/// connection.
pub async fn open_pool(url: &str, size: u32) -> Result<PgPool, sqlx::Error> {
    open(pool_options().max_connections(size), connect_options(url)?).await
}

/// The pool of `limits` and `options`, one connection opened.
async fn open(limits: PgPoolOptions, options: PgConnectOptions) -> Result<PgPool, sqlx::Error> {
    let pool = limits.connect_lazy_with(options);
    match pool.acquire().await {
        Err(sqlx::Error::PoolTimedOut) => connect_beside(&pool).await?,
        acquired => drop(acquired?),
    }
    Ok(pool)
}

/// Opens and closes a connection beside `pool`, which timed out, to learn
/// whether the server refuses it, and why. A pool asks a server that is down,
/// is starting, or has no connection left again until its timeout, and then
/// says only that this has passed.
///
/// # Errors
///
/// Returns why the server gives no connection.
pub(crate) async fn connect_beside(pool: &PgPool) -> Result<(), sqlx::Error> {
    within(DATABASE_CONNECT_TIMEOUT, async {
        pool.connect_options().connect().await?.close().await
    })
    .await
}

/// Registers the gauge of the share of `pool` in use, the instance's own.
pub(crate) fn report_pool_use(pool: PgPool) {
    global::meter(SCOPE)
        .f64_observable_gauge("provatia.db.client.connection.utilization")
        .with_unit("1")
        .with_description("Share of the instance's pool of connections to its database in use")
        .with_callback(move |observer| {
            // A pool holds no more idle connections than its size, a u32.
            let idle = u32::try_from(pool.num_idle()).unwrap_or(u32::MAX);
            let utilization = f64::from(pool.size().saturating_sub(idle))
                / f64::from(pool.options().get_max_connections());
            observer.observe(utilization, &[]);
        })
        .build();
}

/// The result of `operation`, or a timeout as an I/O error unless it
/// completes within `limit`.
///
/// # Errors
///
/// Returns the operation's error, or the timeout.
pub async fn within<T>(
    limit: Duration,
    operation: impl Future<Output = Result<T, sqlx::Error>>,
) -> Result<T, sqlx::Error> {
    tokio::time::timeout(limit, operation)
        .await
        .map_err(|elapsed| sqlx::Error::Io(io::Error::new(io::ErrorKind::TimedOut, elapsed)))?
}

/// `duration` as a PostgreSQL setting in milliseconds.
fn milliseconds(duration: Duration) -> String {
    format!("{}ms", duration.as_millis())
}

#[cfg(test)]
mod tests {
    use super::*;

    use provatia_service_testing::{Cut, CuttingProxy, free_address, server_url};
    use sqlx::error::DatabaseError;
    use uuid::Uuid;

    #[tokio::test]
    async fn a_pool_that_a_server_refuses_until_its_timeout_says_why() {
        let nobody = format!("postgres://a:b@{}/c", free_address());
        let options = connect_options(&nobody).expect("a URL");
        let impatient = pool_options().acquire_timeout(Duration::from_millis(100));

        let refused = open(impatient, options).await.expect_err("nothing listens");

        assert!(
            matches!(&refused, sqlx::Error::Io(io) if io.kind() == io::ErrorKind::ConnectionRefused),
            "{refused}"
        );
    }

    /// Readiness waits for a database as long, which its requirement states.
    #[test]
    fn a_connection_is_waited_for_10_seconds() {
        assert_eq!(pool_options().get_acquire_timeout().as_secs(), 10);
    }

    #[tokio::test]
    async fn a_session_starts_with_its_timeouts() {
        let mut session = connect_options(&server_url())
            .expect("a URL")
            .connect()
            .await
            .expect("the server is there");

        let timeouts: Vec<String> = sqlx::query_scalar(
            "SELECT current_setting(name) FROM unnest(ARRAY[
                 'statement_timeout', 'lock_timeout', 'idle_in_transaction_session_timeout'
             ]) AS name",
        )
        .fetch_all(&mut session)
        .await
        .expect("the settings are read");

        assert_eq!(timeouts, ["30s", "10s", "50s"]);
    }

    #[tokio::test]
    async fn a_statement_failed_for_a_deadlock_says_the_database_was_unavailable() {
        let pool = pool_options().connect_lazy_with(connect_options(&server_url()).expect("a URL"));
        // The tests share the server's database, so the keys are random.
        let (one, other) = Uuid::new_v4().as_u64_pair();
        let lock = async |transaction: &mut PgConnection, key: u64| {
            sqlx::query("SELECT pg_advisory_xact_lock($1)")
                .bind(key.cast_signed())
                .execute(transaction)
                .await
        };
        let mut first = pool.begin().await.expect("a transaction opens");
        let mut second = pool.begin().await.expect("a transaction opens");
        lock(&mut first, one).await.expect("the lock is free");
        lock(&mut second, other).await.expect("the lock is free");

        let (first, second) = tokio::join!(lock(&mut first, other), lock(&mut second, one));

        let error = match (first, second) {
            (Err(error), Ok(_)) | (Ok(_), Err(error)) => error,
            both => panic!("one of the two fails: {both:?}"),
        };
        assert_eq!(
            error.as_database_error().and_then(DatabaseError::code),
            Some(DEADLOCK_DETECTED.into())
        );
        assert!(is_database_unavailable(&error));
    }

    #[tokio::test]
    async fn a_statement_whose_connection_the_server_ends_says_the_database_was_unavailable() {
        let pool = pool_options().connect_lazy_with(connect_options(&server_url()).expect("a URL"));

        let error = sqlx::query("SELECT pg_terminate_backend(pg_backend_pid())")
            .execute(&pool)
            .await
            .expect_err("the connection ends");

        assert_eq!(
            error.as_database_error().and_then(DatabaseError::code),
            Some(ADMIN_SHUTDOWN.into())
        );
        assert!(is_database_unavailable(&error));
    }

    /// services/operations#Instance that stood still within a transaction
    #[tokio::test]
    async fn a_transaction_that_the_server_ends_for_its_silence_says_the_database_was_unavailable()
    {
        let pool = pool_options().connect_lazy_with(connect_options(&server_url()).expect("a URL"));
        // The tests share the server's database, so the key is random.
        let key = Uuid::new_v4().as_u64_pair().0.cast_signed();
        let mut silent = pool.begin().await.expect("a transaction opens");
        sqlx::query(
            "SELECT pg_advisory_xact_lock($1),
                 set_config('idle_in_transaction_session_timeout', '1ms', true)",
        )
        .bind(key)
        .execute(&mut *silent)
        .await
        .expect("the lock is free");
        let mut other = pool.begin().await.expect("a transaction opens");
        sqlx::query("SELECT pg_advisory_xact_lock($1)")
            .bind(key)
            .execute(&mut *other)
            .await
            .expect("the lock is free once the silent transaction has ended");

        let error = sqlx::query("SELECT 1")
            .execute(&mut *silent)
            .await
            .expect_err("the connection has ended");

        assert_eq!(
            error.as_database_error().and_then(DatabaseError::code),
            Some(SILENT_IN_TRANSACTION.into())
        );
        assert!(is_database_unavailable(&error));
    }

    /// services/operations#Full disk of the database server
    #[tokio::test]
    async fn a_statement_the_server_lacks_disk_or_memory_for_says_the_database_was_unavailable() {
        let pool = pool_options().connect_lazy_with(connect_options(&server_url()).expect("a URL"));

        for lacking in [
            "DO $$ BEGIN RAISE disk_full; END $$",
            "DO $$ BEGIN RAISE out_of_memory; END $$",
        ] {
            let error = sqlx::raw_sql(lacking)
                .execute(&pool)
                .await
                .expect_err("the block raises it");

            assert!(is_database_unavailable(&error), "{lacking}: {error}");
        }
    }

    #[tokio::test]
    async fn a_commit_whose_connection_closes_says_the_database_was_unavailable() {
        let (proxy, through) = CuttingProxy::before(&server_url(), "BEGIN", None).await;
        let pool = pool_options().connect_lazy_with(connect_options(&through).expect("a URL"));
        proxy.cut(Cut::AfterCommit);
        let transaction = pool.begin().await.expect("a transaction opens");

        let error = transaction.commit().await.expect_err("no answer comes");

        assert!(proxy.stop(), "the server has committed");
        assert!(is_database_unavailable(&error), "{error:?}");
    }

    #[tokio::test(start_paused = true)]
    async fn an_operation_past_its_limit_says_the_database_was_unavailable() {
        let late = within(IDLE_ANSWER, std::future::pending::<Result<(), _>>()).await;
        assert!(is_database_unavailable(&late.expect_err("nothing answers")));
    }
}
