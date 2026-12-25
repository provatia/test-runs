//! Connections and transactions on a server that may vanish. The connection
//! of one that is gone, its host or its network failed, may never close, and
//! the driver waits on it for ever: no option of a connection bounds that wait. A server
//! that is there ends every statement within the limits of
//! [`connect_options`](crate::connect_options), so a request that holds a
//! connection and hears nothing for longer has lost its server.

use std::future::poll_fn;
use std::ops::{Deref, DerefMut};
use std::pin::pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::task::Poll;
use std::time::Duration;

use axum::extract::Request;
use axum::middleware::Next;
use axum::response::Response;
use sqlx::pool::PoolConnection;
use sqlx::{PgConnection, PgPool, Postgres, SqlSafeStr};
use tokio::time::{Instant, sleep, timeout};

use crate::database::IDLE_ANSWER;
use crate::{DATABASE_CONNECT_TIMEOUT, log, within};

/// How long a request that holds a connection may hear nothing before its
/// server is taken to be gone: longer than a statement may run, and than the
/// wait for a lock and the statement that follows it.
pub const LONGEST_SILENCE: Duration = Duration::from_secs(50);

tokio::task_local! {
    /// The connections of the request of [`unless_silent`].
    static CONNECTIONS: Arc<Connections>;
}

/// The connections of one request.
#[derive(Debug, Default)]
struct Connections {
    /// How many it holds.
    held: AtomicUsize,
    /// Whether it was cut off for its silence, its server gone.
    lost: AtomicBool,
}

/// A connection counted among those its request holds from before it is taken
/// until this is dropped.
#[derive(Debug)]
pub struct Held(Option<Arc<Connections>>);

impl Held {
    /// Counts a connection that is about to be taken; outside of
    /// [`unless_silent`], nothing counts.
    #[must_use]
    pub fn count() -> Self {
        let connections = CONNECTIONS.try_with(Arc::clone).ok();
        if let Some(connections) = &connections {
            connections.held.fetch_add(1, Ordering::Relaxed);
        }
        Self(connections)
    }

    /// Whether the server of the connection is gone, its request cut off for
    /// its silence: a statement sent on it would wait for nothing.
    fn lost(&self) -> bool {
        self.0
            .as_ref()
            .is_some_and(|connections| connections.lost.load(Ordering::Relaxed))
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        if let Some(connections) = &self.0 {
            connections.held.fetch_sub(1, Ordering::Relaxed);
        }
    }
}

/// A connection of a pool that its request is known to hold, for a statement
/// outside a transaction.
///
/// The pool counts a connection given back as one of its own until it has
/// answered, and one whose server is gone never does, so that each would
/// leave the pool smaller. This one is given back within a limit.
#[derive(Debug)]
pub struct Connection {
    /// The pool's connection, until it is given back.
    pooled: Option<PoolConnection<Postgres>>,
    held: Held,
}

impl Connection {
    /// Takes a connection of `pool`.
    ///
    /// # Errors
    ///
    /// Returns the database's error when none can be had.
    pub async fn take(pool: &PgPool) -> Result<Self, sqlx::Error> {
        let held = Held::count();
        Ok(Self {
            pooled: Some(pool.acquire().await?),
            held,
        })
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        if let Some(connection) = self.pooled.take() {
            let lost = self.held.lost();
            tokio::spawn(async move {
                if lost {
                    leave(connection);
                } else {
                    give_back(connection).await;
                }
            });
        }
    }
}

/// Gives `connection` back to its pool, or drops it, for the pool to open
/// another in its place, when it does not answer.
async fn give_back(mut connection: PoolConnection<Postgres>) {
    let _ = timeout(IDLE_ANSWER, connection.return_to_pool()).await;
}

/// Drops `connection`, for its pool to open another in its place.
fn leave(connection: PoolConnection<Postgres>) {
    drop(connection.detach());
}

impl Deref for Connection {
    type Target = PgConnection;

    fn deref(&self) -> &PgConnection {
        self.pooled.as_ref().expect(CONNECTED)
    }
}

impl DerefMut for Connection {
    fn deref_mut(&mut self) -> &mut PgConnection {
        self.pooled.as_mut().expect(CONNECTED)
    }
}

/// Why a connection or a transaction is connected: only its drop gives the
/// connection back.
const CONNECTED: &str = "a connection is held until it is dropped";

/// A transaction on a [`Connection`]. It is rolled back when it is dropped
/// without [`Transaction::commit`].
///
/// It takes the place of the driver's, whose rollback has no limit. The
/// driver does not know that a transaction is open, so none opens another
/// within this one.
#[derive(Debug)]
pub struct Transaction {
    connection: Connection,
    /// Whether a transaction is left to be rolled back.
    open: bool,
}

impl Transaction {
    /// Opens a transaction on a connection of `pool` with `statement`, which
    /// begins it.
    ///
    /// # Errors
    ///
    /// Returns the database's error when it cannot be opened.
    pub async fn begin(pool: &PgPool, statement: impl SqlSafeStr) -> Result<Self, sqlx::Error> {
        let mut transaction = Self {
            connection: Connection::take(pool).await?,
            // One cut off as it opens may be open on the server.
            open: true,
        };
        sqlx::raw_sql(statement).execute(&mut *transaction).await?;
        Ok(transaction)
    }

    /// Commits the transaction.
    ///
    /// # Errors
    ///
    /// Returns the database's error when it cannot be committed.
    pub async fn commit(mut self) -> Result<(), sqlx::Error> {
        sqlx::raw_sql("COMMIT").execute(&mut *self).await?;
        self.open = false;
        Ok(())
    }

    /// Rolls the transaction back, and waits until it is.
    ///
    /// # Errors
    ///
    /// Returns the database's error when it cannot be rolled back.
    pub async fn rollback(mut self) -> Result<(), sqlx::Error> {
        sqlx::raw_sql("ROLLBACK").execute(&mut *self).await?;
        self.open = false;
        Ok(())
    }
}

impl Drop for Transaction {
    fn drop(&mut self) {
        if !self.open {
            return;
        }
        let Some(mut connection) = self.connection.pooled.take() else {
            return;
        };
        // A server that is gone rolls back what it holds once it takes the
        // connection to be closed, or once the transaction has sent nothing
        // for `idle_in_transaction_session_timeout`.
        let lost = self.connection.held.lost();
        tokio::spawn(async move {
            if lost {
                return leave(connection);
            }
            let rollback = sqlx::raw_sql("ROLLBACK").execute(&mut *connection);
            if within(DATABASE_CONNECT_TIMEOUT, rollback).await.is_ok() {
                give_back(connection).await;
            } else {
                leave(connection);
            }
        });
    }
}

impl Deref for Transaction {
    type Target = PgConnection;

    fn deref(&self) -> &PgConnection {
        &self.connection
    }
}

impl DerefMut for Transaction {
    fn deref_mut(&mut self) -> &mut PgConnection {
        &mut self.connection
    }
}

/// The middleware that handles `request` with `next`, and answers 503 with
/// `answer` in its place once it has held a connection for
/// [`LONGEST_SILENCE`] and heard nothing. What it had changed in an open
/// transaction is rolled back.
///
/// # Examples
///
/// ```
/// use axum::http::StatusCode;
/// use axum::response::IntoResponse;
/// use axum::{Router, middleware, routing::get};
/// use provatia_service::transactions::end_silent;
///
/// let unavailable = || StatusCode::SERVICE_UNAVAILABLE.into_response();
/// let router: Router = Router::new()
///     .route("/groups", get(async || "the groups"))
///     .layer(middleware::from_fn(move |request, next| end_silent(request, next, unavailable)));
/// ```
pub async fn end_silent(
    request: Request,
    next: Next,
    answer: impl FnOnce() -> Response,
) -> Response {
    let answered = unless_silent(LONGEST_SILENCE, next.run(request)).await;
    answered.unwrap_or_else(|| {
        log::warning(
            "the database server does not answer, and a request was given up",
            [],
        );
        answer()
    })
}

/// What `request` returns, or `None`, the request cut off, once it has held a
/// connection for `limit` and nothing has woken it: no answer of its server,
/// nor anything else. A request that waits without a connection, as for a
/// change or for another service, waits as long as it does. Work that goes on
/// beside the silent part of one request puts the end of the silence off, so
/// what never ends runs each part in a task of its own.
pub async fn unless_silent<T>(limit: Duration, request: impl Future<Output = T>) -> Option<T> {
    let connections = Arc::new(Connections::default());
    let mut request = pin!(CONNECTIONS.scope(Arc::clone(&connections), request));
    let mut silence = pin!(sleep(limit));
    // Whether the request held a connection when it was polled last, from
    // when the silence is counted.
    let mut held = false;
    poll_fn(|context| {
        if let Poll::Ready(returned) = request.as_mut().poll(context) {
            return Poll::Ready(Some(returned));
        }
        let holds = connections.held.load(Ordering::Relaxed) > 0;
        if holds && held && silence.is_elapsed() {
            // The request's connections, dropped with it, are not rolled
            // back on a server that would never answer.
            connections.lost.store(true, Ordering::Relaxed);
            return Poll::Ready(None);
        }
        held = holds;
        if holds {
            silence.as_mut().reset(Instant::now() + limit);
            // It wakes the request at the end of the silence.
            let _ = silence.as_mut().poll(context);
        }
        Poll::Pending
    })
    .await
}

#[cfg(test)]
mod tests {
    use provatia_service_testing::FreezingProxy;

    use super::*;
    use crate::{connect_options, pool_options};

    /// The limit of these tests, whose time is the runtime's and not a
    /// clock's.
    const LIMIT: Duration = Duration::from_secs(50);

    #[tokio::test(start_paused = true)]
    async fn a_request_that_holds_a_transaction_in_silence_is_cut_off_at_the_limit() {
        let started = Instant::now();
        let request = async {
            sleep(Duration::from_secs(20)).await;
            let _held = Held::count();
            std::future::pending::<()>().await;
        };
        assert_eq!(unless_silent(LIMIT, request).await, None);
        assert_eq!(started.elapsed().as_secs(), 70);
    }

    #[tokio::test(start_paused = true)]
    async fn a_request_whose_server_answers_each_statement_holds_its_transaction_for_longer() {
        let request = async {
            let _held = Held::count();
            for _ in 0..5 {
                sleep(Duration::from_secs(30)).await;
            }
        };
        assert_eq!(unless_silent(LIMIT, request).await, Some(()));
    }

    #[tokio::test(start_paused = true)]
    async fn a_request_that_waits_between_its_transactions_is_not_cut_off() {
        let request = async {
            for _ in 0..3 {
                drop(Held::count());
                sleep(LIMIT * 2).await;
                let _held = Held::count();
                sleep(Duration::from_secs(1)).await;
            }
        };
        assert_eq!(unless_silent(LIMIT, request).await, Some(()));
    }

    /// The server goes between the commit and the test of the connection on
    /// its way back, which begins once this test waits: both run on one
    /// thread.
    #[tokio::test]
    async fn a_connection_whose_server_goes_as_it_is_given_back_leaves_its_place() {
        let url = std::env::var("PROVATIA_TEST_DATABASE_URL")
            .expect("PROVATIA_TEST_DATABASE_URL names the tests' database server");
        let options = connect_options(&url).expect("a URL");
        let server = (options.get_host().to_owned(), options.get_port());
        let proxy = FreezingProxy::start(server).await;
        let through = options.host("127.0.0.1").port(proxy.address().port());
        let pool = pool_options().max_connections(1).connect_lazy_with(through);
        let transaction = Transaction::begin(&pool, "BEGIN").await;
        let committed = transaction.expect("a transaction opens").commit().await;
        committed.expect("the transaction commits");
        proxy.freeze();
        proxy.thaw();

        let next = Transaction::begin(&pool, "BEGIN").await;
        next.expect("a transaction opens in its place");
    }
}
