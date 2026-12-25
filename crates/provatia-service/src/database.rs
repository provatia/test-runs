//! The limits on a binary's connections to PostgreSQL. Past each, the
//! operation fails instead of waiting, so a database that stops answering
//! fails requests within a known time. The share of a pool in use tells how
//! near its requests are to waiting for a connection.

use std::io;
use std::str::FromStr;
use std::time::Duration;

use opentelemetry::{KeyValue, global};
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use sqlx::{Connection, PgPool};

use crate::telemetry::SCOPE;
use crate::transactions::LONGEST_SILENCE;

/// The timeout of opening a connection, or of taking one from a pool: past
/// it the request fails, and may be repeated.
pub const DATABASE_CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// The statement timeout. A request's statements touch the rows of that
/// request, so one running longer is a fault to report, not to wait for; a
/// migration that needs longer sets `statement_timeout` itself.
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

/// Whether `error` says that the database was out of reach or too busy: no
/// connection of the pool freed within its acquire timeout, a connection
/// failed or the server ended it, a statement waited for a lock, or ran, past
/// the timeout [`connect_options`] sets for it, its wait for a lock would not
/// have ended, the lock's holder waiting for it in turn, or the operation did
/// not complete [`within`] its limit. A request it failed may succeed when
/// repeated, unlike one any other database error failed. A commit it failed
/// may have taken effect.
#[must_use]
pub fn is_database_unavailable(error: &sqlx::Error) -> bool {
    match error {
        sqlx::Error::PoolTimedOut | sqlx::Error::Io(_) => true,
        sqlx::Error::Database(database) => matches!(
            database.code().as_deref(),
            Some(LOCK_NOT_AVAILABLE | QUERY_CANCELED | DEADLOCK_DETECTED | ADMIN_SHUTDOWN)
        ),
        _ => false,
    }
}

/// The options of a pool that waits at most [`DATABASE_CONNECT_TIMEOUT`] for a
/// connection, of which `IDLE_ANSWER` for one it kept, so that time is left
/// to open another in the place of one whose server is gone.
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

/// Registers the gauge of the share of each of `pools` in use, the
/// instance's own, by the name that each comes with.
pub(crate) fn report_pool_use(pools: Vec<(String, PgPool)>) {
    global::meter(SCOPE)
        .f64_observable_gauge("provatia.db.client.connection.utilization")
        .with_unit("1")
        .with_description("Share of the instance's pool of connections to a database in use")
        .with_callback(move |observer| {
            for (name, pool) in &pools {
                // A pool holds no more idle connections than its size, a u32.
                let idle = u32::try_from(pool.num_idle()).unwrap_or(u32::MAX);
                let utilization = f64::from(pool.size().saturating_sub(idle))
                    / f64::from(pool.options().get_max_connections());
                observer.observe(utilization, &pool_attributes(name, pool));
            }
        })
        .build();
}

/// The attributes that name `pool` in a metric: `name`
/// (`db.client.connection.pool.name`), and the database's name on its server
/// (`db.namespace`), which the databases of two pools on two servers may
/// share.
#[must_use]
pub fn pool_attributes(name: &str, pool: &PgPool) -> [KeyValue; 2] {
    [
        KeyValue::new("db.client.connection.pool.name", name.to_owned()),
        KeyValue::new(
            "db.namespace",
            pool.connect_options()
                .get_database()
                .unwrap_or_default()
                .to_owned(),
        ),
    ]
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

    use provatia_service_testing::{Cut, CuttingProxy, FreezingProxy};
    use sqlx::PgConnection;
    use sqlx::error::DatabaseError;
    use uuid::Uuid;

    #[test]
    fn a_session_starts_with_its_timeouts() {
        let options = connect_options("postgres://provatia@127.0.0.1/provatia").expect("a URL");
        assert_eq!(
            options.get_options(),
            Some(
                "-c statement_timeout=30000ms -c lock_timeout=10000ms \
                 -c idle_in_transaction_session_timeout=50000ms"
            )
        );
    }

    #[tokio::test]
    async fn a_statement_failed_for_a_deadlock_says_the_database_was_unavailable() {
        let url = std::env::var("PROVATIA_TEST_DATABASE_URL")
            .expect("PROVATIA_TEST_DATABASE_URL names the tests' database server");
        let pool = pool_options().connect_lazy_with(connect_options(&url).expect("a URL"));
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
        let url = std::env::var("PROVATIA_TEST_DATABASE_URL")
            .expect("PROVATIA_TEST_DATABASE_URL names the tests' database server");
        let pool = pool_options().connect_lazy_with(connect_options(&url).expect("a URL"));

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

    #[tokio::test]
    async fn a_commit_whose_connection_closes_says_the_database_was_unavailable() {
        let url = std::env::var("PROVATIA_TEST_DATABASE_URL")
            .expect("PROVATIA_TEST_DATABASE_URL names the tests' database server");
        let (proxy, through) = CuttingProxy::before(&url, "BEGIN").await;
        let pool = pool_options().connect_lazy_with(connect_options(&through).expect("a URL"));
        proxy.cut(Cut::AfterCommit);
        let transaction = pool.begin().await.expect("a transaction opens");

        let error = transaction.commit().await.expect_err("no answer comes");

        assert!(proxy.stop(), "the server has committed");
        assert!(is_database_unavailable(&error), "{error:?}");
    }

    /// The network fails between a client and a server that goes on, which
    /// hears nothing more of the transaction and is told nothing of its end.
    #[tokio::test]
    async fn the_lock_of_a_transaction_whose_client_vanished_is_released_within_a_minute() {
        let url = std::env::var("PROVATIA_TEST_DATABASE_URL")
            .expect("PROVATIA_TEST_DATABASE_URL names the tests' database server");
        let options = connect_options(&url).expect("a URL");
        let proxy = FreezingProxy::start((options.get_host().to_owned(), options.get_port())).await;
        let through = options
            .clone()
            .host("127.0.0.1")
            .port(proxy.address().port());
        let key = Uuid::new_v4().as_u64_pair().0.cast_signed();
        let mut vanishing = pool_options()
            .connect_lazy_with(through)
            .begin()
            .await
            .expect("a transaction opens");
        sqlx::query("SELECT pg_advisory_xact_lock($1)")
            .bind(key)
            .execute(&mut *vanishing)
            .await
            .expect("the lock is free");
        proxy.freeze();

        let mut waiting = pool_options()
            .connect_lazy_with(options)
            .begin()
            .await
            .expect("a transaction opens");
        // It waits for the lock past the timeouts of a request's statement.
        sqlx::raw_sql("SET LOCAL lock_timeout = 0; SET LOCAL statement_timeout = 0")
            .execute(&mut *waiting)
            .await
            .expect("the timeouts are lifted");
        let released = sqlx::query("SELECT pg_advisory_xact_lock($1)")
            .bind(key)
            .execute(&mut *waiting);
        tokio::time::timeout(Duration::from_secs(60), released)
            .await
            .expect("the lock is released within a minute")
            .expect("the lock is taken");
    }

    #[tokio::test(start_paused = true)]
    async fn an_operation_past_its_limit_says_the_database_was_unavailable() {
        let late = within(IDLE_ANSWER, std::future::pending::<Result<(), _>>()).await;
        assert!(is_database_unavailable(&late.expect_err("nothing answers")));
    }

    #[test]
    fn text_that_is_no_url_is_rejected() {
        let error = connect_options("provatia@127.0.0.1").expect_err("not a URL");
        assert!(matches!(error, sqlx::Error::Configuration(_)), "{error:?}");
    }
}
