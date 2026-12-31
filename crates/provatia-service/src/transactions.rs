//! Connections and transactions on a server that may vanish. The connection
//! of one that is gone, its host or its network failed, may never close, and
//! the driver waits on it for ever: no option of a connection bounds that
//! wait. A server that is there ends every statement within the limits of
//! [`connect_options`](crate::connect_options), so a request that holds a
//! connection and hears nothing for longer has lost its server.
//!
//! The connections are counted in the task that takes them, so what bounds a
//! request, [`end_silent`], does not reach a task that it starts, nor the body
//! of its answer, which is sent once it has returned: the one is started with
//! [`uninterrupted`], and each part of the other read with
//! [`unless_server_gone`].

use std::future::poll_fn;
use std::io;
use std::ops::{Deref, DerefMut};
use std::pin::pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::task::Poll;
use std::time::Duration;

use axum::extract::Request;
use axum::middleware::Next;
use axum::response::Response;
use futures_util::StreamExt;
use futures_util::stream::FuturesUnordered;
use opentelemetry::context::FutureExt;
use sqlx::pool::PoolConnection;
use sqlx::{PgConnection, PgPool, Postgres, SqlSafeStr};
use tokio::time::{Instant, sleep, timeout};

use crate::database::IDLE_ANSWER;
pub use crate::turns::{LEAST_LATER, spread_repeats};
use crate::turns::{Turn, Turns};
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
    /// Whether it is a client's that has asked for none yet, so that nothing
    /// is lost with it.
    begins: AtomicBool,
}

/// A connection counted among those its request holds from before it is taken
/// until this is dropped.
#[derive(Debug)]
pub struct Held(Option<Arc<Connections>>);

impl Held {
    /// Counts a connection that is about to be taken; outside of
    /// `unless_silent`, nothing counts.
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

    /// Whether the connection is the first of a client's request, as the one
    /// who takes it asks once.
    fn is_first(&self) -> bool {
        self.0
            .as_ref()
            .is_some_and(|connections| connections.begins.swap(false, Ordering::Relaxed))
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
    pooled: Option<Pooled>,
    held: Held,
}

/// A connection of a pool, and the turn it was waited for in, which ends once
/// the pool has it back.
type Pooled = (PoolConnection<Postgres>, Turn);

impl Connection {
    /// Takes a connection of `pool`, in turn. A client's request waits for its
    /// first only a moment where the line stands.
    ///
    /// # Errors
    ///
    /// Returns the database's error when none can be had.
    pub async fn take(pool: &PgPool) -> Result<Self, sqlx::Error> {
        let held = Held::count();
        let turn = Turns::of(pool).take(held.is_first()).await?;
        Ok(Self {
            pooled: Some((pool.acquire().await?, turn)),
            held,
        })
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        if let Some(pooled) = self.pooled.take() {
            let lost = self.held.lost();
            tokio::spawn(async move {
                if lost {
                    leave(pooled);
                } else {
                    give_back(pooled).await;
                }
            });
        }
    }
}

/// Gives a connection back to its pool, or drops it, for the pool to open
/// another in its place, when it does not answer.
async fn give_back((mut connection, _turn): Pooled) {
    let _ = timeout(IDLE_ANSWER, connection.return_to_pool()).await;
}

/// Drops a connection, for its pool to open another in its place.
fn leave((connection, _turn): Pooled) {
    drop(connection.detach());
}

impl Deref for Connection {
    type Target = PgConnection;

    fn deref(&self) -> &PgConnection {
        &self.pooled.as_ref().expect(CONNECTED).0
    }
}

impl DerefMut for Connection {
    fn deref_mut(&mut self) -> &mut PgConnection {
        &mut self.pooled.as_mut().expect(CONNECTED).0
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
        let Some(mut pooled) = self.connection.pooled.take() else {
            return;
        };
        // A server that is gone rolls back what it holds once it takes the
        // connection to be closed, or once the transaction has sent nothing
        // for `idle_in_transaction_session_timeout`.
        let lost = self.connection.held.lost();
        tokio::spawn(async move {
            if lost {
                return leave(pooled);
            }
            tokio::time::sleep(std::time::Duration::from_millis(200)).await;
            let rollback = sqlx::raw_sql("ROLLBACK").execute(&mut *pooled.0);
            if within(DATABASE_CONNECT_TIMEOUT, rollback).await.is_ok() {
                give_back(pooled).await;
            } else {
                leave(pooled);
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
pub async fn end_silent(
    request: Request,
    next: Next,
    answer: impl FnOnce() -> Response,
) -> Response {
    let connections = Connections {
        begins: AtomicBool::new(true),
        ..Connections::default()
    };
    let answered = unless_silent(connections, next.run(request)).await;
    answered.unwrap_or_else(|| {
        log::warning(
            "the database server does not answer, and a request was given up",
            [],
        );
        answer()
    })
}

/// What `work` comes to, or a failure of the database once it has held a
/// connection for [`LONGEST_SILENCE`] and heard nothing, as [`end_silent`]
/// gives up a request. A loop that never ends gives each round to it, so that
/// the next one begins anew. What runs beside it, as a timer that renews its
/// claim, puts the end of the silence off only from within `work`.
///
/// # Errors
///
/// Returns the error of `work`, or that the server does not answer.
pub async fn unless_server_gone<T, E: From<sqlx::Error>>(
    work: impl Future<Output = Result<T, E>>,
) -> Result<T, E> {
    // Boxed, so that a task that gives its work up holds it once, and polled
    // only when it is woken itself, as each poll counts as something heard.
    let work = unless_silent(Connections::default(), Box::pin(work));
    let done = FuturesUnordered::from_iter([work]).select_next_some().await;
    done.unwrap_or_else(|| {
        let silence = io::Error::new(
            io::ErrorKind::TimedOut,
            "the database server does not answer",
        );
        Err(sqlx::Error::Io(silence).into())
    })
}

/// What `work`, which a request begins, comes to, as [`unless_server_gone`]
/// gives it. It runs to its end, in the trace of the request, though the
/// request is dropped, as when its client leaves.
///
/// # Errors
///
/// Returns the error of `work`, or that the server does not answer.
///
/// # Panics
///
/// Panics as `work` does.
pub async fn uninterrupted<T, E>(
    work: impl Future<Output = Result<T, E>> + Send + 'static,
) -> Result<T, E>
where
    T: Send + 'static,
    E: From<sqlx::Error> + Send + 'static,
{
    match tokio::spawn(unless_server_gone(work).with_current_context()).await {
        Ok(done) => done,
        Err(error) => match error.try_into_panic() {
            Ok(panic) => std::panic::resume_unwind(panic),
            // The runtime ends, and every request with it.
            Err(_) => std::future::pending().await,
        },
    }
}

/// What `request` returns, or `None`, the request cut off, once it has held
/// one of its `connections` for [`LONGEST_SILENCE`] and nothing has woken it:
/// no answer of its server, nor anything else. A request that waits without a
/// connection, as for a change or for another service, waits as long as it
/// does.
async fn unless_silent<T>(connections: Connections, request: impl Future<Output = T>) -> Option<T> {
    let connections = Arc::new(connections);
    let mut request = pin!(CONNECTIONS.scope(Arc::clone(&connections), request));
    let mut silence = pin!(sleep(LONGEST_SILENCE));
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
            silence.as_mut().reset(Instant::now() + LONGEST_SILENCE);
            // It wakes the request at the end of the silence.
            let _ = silence.as_mut().poll(context);
        }
        Poll::Pending
    })
    .await
}

#[cfg(test)]
mod tests {
    use std::future::pending;

    use axum::body::Body;
    use axum::routing::get;
    use axum::{Router, middleware};
    use opentelemetry::Context;
    use opentelemetry::trace::{
        SpanContext, SpanId, TraceContextExt, TraceFlags, TraceId, TraceState,
    };
    use provatia_service_testing::{FreezingProxy, server_url};
    use tokio::sync::oneshot;
    use tokio::task::JoinSet;
    use tower::ServiceExt;

    use super::*;
    use crate::{connect_options, is_database_unavailable, pool_options};

    /// services/operations#Database server gone during requests
    #[tokio::test(start_paused = true)]
    async fn work_that_holds_a_connection_in_silence_fails_at_the_limit_in_a_task_of_its_own_too() {
        for its_own in [false, true] {
            let started = Instant::now();
            let work = async {
                sleep(Duration::from_secs(20)).await;
                let _held = Held::count();
                pending::<Result<(), sqlx::Error>>().await
            };
            let done = if its_own {
                timeout(2 * LONGEST_SILENCE, uninterrupted(work)).await
            } else {
                timeout(2 * LONGEST_SILENCE, unless_server_gone(work)).await
            };
            let error = done.expect("it ends").expect_err("its server is silent");
            assert!(is_database_unavailable(&error), "{error:?}");
            let limit = Duration::from_secs(20) + LONGEST_SILENCE;
            assert_eq!(started.elapsed().as_secs(), limit.as_secs());
        }
    }

    #[tokio::test(start_paused = true)]
    async fn work_in_silence_fails_at_the_limit_though_a_timer_runs_beside_it() {
        let started = Instant::now();
        let work = async {
            let _held = Held::count();
            pending::<Result<(), sqlx::Error>>().await
        };
        let timer = async {
            for _ in 0..20 {
                sleep(Duration::from_secs(5)).await;
            }
        };
        tokio::select! {
            done = unless_server_gone(work) => drop(done.expect_err("its server is silent")),
            () = timer => panic!("the timer puts the end of the silence off"),
        }
        assert_eq!(started.elapsed().as_secs(), LONGEST_SILENCE.as_secs());
    }

    #[tokio::test(start_paused = true)]
    async fn work_whose_server_answers_each_statement_holds_its_connection_for_longer() {
        let work = async {
            let _held = Held::count();
            for _ in 0..5 {
                sleep(Duration::from_secs(30)).await;
            }
            Ok::<_, sqlx::Error>(())
        };
        unless_server_gone(work).await.expect("it is not cut off");
    }

    #[tokio::test(start_paused = true)]
    async fn work_that_waits_between_its_connections_is_not_cut_off() {
        let work = async {
            for _ in 0..3 {
                drop(Held::count());
                sleep(LONGEST_SILENCE * 2).await;
                let _held = Held::count();
                sleep(Duration::from_secs(1)).await;
            }
            Ok::<_, sqlx::Error>(())
        };
        unless_server_gone(work).await.expect("it is not cut off");
    }

    #[tokio::test(start_paused = true)]
    async fn uninterrupted_work_ends_though_the_request_that_began_it_is_dropped() {
        let (end, ended) = oneshot::channel();
        let work = async {
            sleep(Duration::from_secs(2)).await;
            end.send(()).expect("the test waits");
            Ok::<_, sqlx::Error>(())
        };
        let dropped = timeout(Duration::from_secs(1), uninterrupted(work)).await;
        assert!(dropped.is_err(), "the request is dropped first");
        ended.await.expect("the work ends");
    }

    /// What it logs then names the request's trace.
    #[tokio::test]
    async fn work_that_outlives_its_request_stays_in_its_trace() {
        let trace = TraceId::from(1);
        let request = SpanContext::new(
            trace,
            SpanId::from(1),
            TraceFlags::SAMPLED,
            true,
            TraceState::default(),
        );
        let seen = uninterrupted(async {
            Ok::<_, sqlx::Error>(Context::current().span().span_context().trace_id())
        })
        .with_context(Context::new().with_remote_span_context(request))
        .await;
        assert_eq!(seen.expect("the work is done"), trace);
    }

    /// The server goes between the commit and the test of the connection on
    /// its way back, which begins once this test waits: both run on one
    /// thread.
    #[tokio::test]
    async fn a_connection_whose_server_goes_as_it_is_given_back_leaves_its_place() {
        let (proxy, url) = FreezingProxy::before(&server_url()).await;
        let options = connect_options(&url).expect("a URL");
        let pool = pool_options().max_connections(1).connect_lazy_with(options);
        let transaction = Transaction::begin(&pool, "BEGIN").await;
        let committed = transaction.expect("a transaction opens").commit().await;
        committed.expect("the transaction commits");
        proxy.freeze();
        proxy.thaw();

        let next = Transaction::begin(&pool, "BEGIN").await;
        next.expect("a transaction opens in its place");
    }

    /// Each of a hundred clients asks again once it is answered, so that the
    /// turn of many comes as their wait ends.
    ///
    /// services/operations#Requests refused as their turn comes
    #[tokio::test]
    async fn a_connection_outlives_the_requests_that_are_refused_while_they_wait_for_it() {
        let (proxy, url) = FreezingProxy::before(&server_url()).await;
        let pool = pool_options()
            .max_connections(1)
            .acquire_timeout(Duration::from_millis(500))
            .connect_lazy_with(connect_options(&url).expect("a URL"));
        let ask = async |pool: &PgPool| -> Result<i32, sqlx::Error> {
            let mut connection = Connection::take(pool).await?;
            let process = sqlx::query_scalar("SELECT pg_backend_pid()");
            process.fetch_one(&mut *connection).await
        };
        let process = ask(&pool).await.expect("the server answers");
        proxy.slow_down(Duration::from_millis(2));

        let clients: JoinSet<usize> = (0..100)
            .map(|number| {
                let pool = pool.clone();
                async move {
                    sleep(Duration::from_millis(5) * number).await;
                    let mut refused = 0;
                    for _ in 0..3 {
                        refused += usize::from(ask(&pool).await.is_err());
                    }
                    refused
                }
            })
            .collect();

        let refused: usize = clients.join_all().await.into_iter().sum();
        assert!(refused > 0, "more is asked than one connection gives");
        assert_eq!(ask(&pool).await.expect("the server answers"), process);
    }

    /// services/operations#Request that has begun its work
    #[tokio::test(start_paused = true)]
    async fn a_request_waits_a_moment_for_its_first_connection_in_a_standing_line_alone() {
        let options = connect_options("postgres://nobody@localhost/nothing").expect("a URL");
        let pool = pool_options().max_connections(1).connect_lazy_with(options);
        let _held = Turns::of(&pool).take(false).await.expect("a turn is free");
        let wait = async |pool: &PgPool| {
            let asked = Instant::now();
            Connection::take(pool).await.expect_err("the turn is held");
            asked.elapsed().as_millis()
        };
        let asking = pool.clone();
        let app = Router::new()
            .route(
                "/",
                get(async move || format!("{} {}", wait(&asking).await, wait(&asking).await)),
            )
            .layer(middleware::from_fn(|request, next| {
                end_silent(request, next, || unreachable!("the server is not asked"))
            }));
        let others = [0, 5, 10, 15].map(|second| {
            let pool = pool.clone();
            tokio::spawn(async move {
                sleep(Duration::from_secs(second)).await;
                Connection::take(&pool).await.map(drop)
            })
        });
        sleep(DATABASE_CONNECT_TIMEOUT).await;

        let answer = app.oneshot(Request::new(Body::empty())).await;

        let waits = axum::body::to_bytes(answer.expect("it answers").into_body(), 64).await;
        assert_eq!(waits.expect("the waits are read"), "250 10000");
        drop(others);
    }
}
