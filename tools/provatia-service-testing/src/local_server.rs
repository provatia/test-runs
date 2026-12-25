//! A server on a local port, in a test's own process, on a runtime and a
//! thread of its own.

use std::convert::Infallible;
use std::io;
use std::panic;
use std::sync::mpsc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use axum::Router;
use reqwest::Url;
use tokio::net::TcpListener;
use tokio::runtime::Builder;
use tokio::sync::{mpsc as channel, oneshot};

use crate::TOTAL_TIMEOUT;

/// A server on a local port, which stops serving when dropped.
///
/// It runs on a runtime and a thread of its own, so a test that blocks its
/// own thread, as a child process or a dropped [`crate::TestDatabase`]
/// does, stalls none of the server's connections. Dropping it shuts its
/// runtime down, which closes every connection the router and its tasks
/// hold before anything dropped after it, such as the databases they
/// connect to. A connection left half open would hold up every
/// `DROP DATABASE` on the PostgreSQL server: `dropdb`, in PostgreSQL's
/// `src/backend/commands/dbcommands.c`, waits for every backend to accept a
/// signal barrier, and a backend authenticating a connection accepts it
/// only once its client answers or `authentication_timeout` passes.
#[derive(Debug)]
pub struct LocalServer {
    url: Url,
    /// Never sent: dropping it stops the server.
    stop: Option<oneshot::Sender<Infallible>>,
    serving: Option<JoinHandle<()>>,
    /// The way to move the clock of a server served by
    /// [`LocalServer::serve_with_test_clock`]: each duration, and the sender
    /// of the answer once the clock has moved by it.
    clock: Option<channel::UnboundedSender<(Duration, oneshot::Sender<()>)>>,
}

impl LocalServer {
    /// Serves the router `app` builds on a port of `127.0.0.1` that the
    /// system chooses, once it is built. `app` runs on the server's
    /// runtime, so the connections it opens belong to that runtime.
    ///
    /// # Panics
    ///
    /// Panics if no local port can be bound or the server cannot start, as
    /// when `app` takes longer than [`TOTAL_TIMEOUT`], and with `app`'s
    /// panic.
    pub async fn start(app: impl Future<Output = Router> + Send + 'static) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("a local port");
        Self::serve(listener, app).await.expect("the server starts")
    }

    /// [`LocalServer::start`] on `listener`, which a caller binds itself
    /// when it needs the address before it builds `app`.
    ///
    /// # Errors
    ///
    /// Returns an error when the listener's address cannot be read, does
    /// not form a URL, or cannot be moved to the server's runtime, when
    /// that runtime or its thread cannot be started, or when `app` takes
    /// longer than [`TOTAL_TIMEOUT`].
    ///
    /// # Panics
    ///
    /// Panics with `app`'s panic.
    pub async fn serve(
        listener: TcpListener,
        app: impl Future<Output = Router> + Send + 'static,
    ) -> io::Result<Self> {
        Box::pin(Self::serve_on(listener, app, false)).await
    }

    /// [`LocalServer::serve`] on a runtime whose clock moves only by
    /// [`LocalServer::advance`], so that a test sees what the server does
    /// once a time has passed without waiting for it: every timer of the
    /// server, its timeouts included, counts that clock.
    ///
    /// # Errors
    ///
    /// As [`LocalServer::serve`].
    ///
    /// # Panics
    ///
    /// As [`LocalServer::serve`].
    pub async fn serve_with_test_clock(
        listener: TcpListener,
        app: impl Future<Output = Router> + Send + 'static,
    ) -> io::Result<Self> {
        Box::pin(Self::serve_on(listener, app, true)).await
    }

    /// Moves the clock of a server served by
    /// [`LocalServer::serve_with_test_clock`] on by `duration`, and returns
    /// once each timer due by then has fired.
    ///
    /// # Panics
    ///
    /// Panics if the server has another clock, or has stopped.
    pub async fn advance(&self, duration: Duration) {
        let (moved, answer) = oneshot::channel();
        self.clock
            .as_ref()
            .expect("the server has a test clock")
            .send((duration, moved))
            .expect("the server runs");
        answer.await.expect("the server moves its clock");
    }

    /// [`LocalServer::serve`], with a test clock when `test_clock`.
    async fn serve_on(
        listener: TcpListener,
        app: impl Future<Output = Router> + Send + 'static,
        test_clock: bool,
    ) -> io::Result<Self> {
        let address = listener.local_addr()?;
        let url = Url::parse(&format!("http://{address}/")).map_err(io::Error::other)?;
        let listener = listener.into_std()?;
        let runtime = Builder::new_current_thread()
            .enable_all()
            .start_paused(test_clock)
            .build()?;
        let (stop, stopped) = oneshot::channel();
        let (ready, built) = oneshot::channel();
        let (clock, mut moves) = channel::unbounded_channel::<(Duration, oneshot::Sender<()>)>();
        let serving = thread::Builder::new().spawn(move || {
            runtime.block_on(async move {
                // A paused clock moves to the next timer whenever the runtime
                // waits, as for a database, unless a blocking task runs; this
                // one runs until the server stops.
                let (_unblock, blocked) = mpsc::channel::<Infallible>();
                if test_clock {
                    tokio::task::spawn_blocking(move || blocked.recv());
                    tokio::spawn(async move {
                        while let Some((duration, moved)) = moves.recv().await {
                            tokio::time::advance(duration).await;
                            // The test stopped waiting only when it panicked.
                            let _ = moved.send(());
                        }
                    });
                }
                let mut stopped = stopped;
                let app = tokio::select! {
                    app = app => app,
                    // `serve` stopped waiting for the router.
                    _ = &mut stopped => return,
                };
                let listener = match TcpListener::from_std(listener) {
                    Ok(listener) => listener,
                    Err(error) => {
                        // The receiver is gone only when the caller stopped
                        // waiting, and the error with it.
                        let _ = ready.send(Err(error));
                        return;
                    }
                };
                tokio::spawn(async move {
                    if let Err(error) = axum::serve(listener, app).await {
                        eprintln!("a local server stopped: {error}");
                    }
                });
                if ready.send(Ok(())).is_ok() {
                    // `stopped` receives no value: it ends, with an error,
                    // when the server drops its sender.
                    let _ = stopped.await;
                }
            });
        })?;
        let Ok(built) = tokio::time::timeout(TOTAL_TIMEOUT, built).await else {
            drop(stop);
            // The thread panics only while it builds the router, and the
            // panic hook has printed.
            let _ = serving.join();
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                format!(
                    "the router of the local server at {url} was not built within {} s",
                    TOTAL_TIMEOUT.as_secs()
                ),
            ));
        };
        let Ok(started) = built else {
            // The thread drops the sender without a value only when `app`
            // panics.
            let panicked = serving.join().expect_err("a panic of app ended the thread");
            panic::resume_unwind(panicked);
        };
        let server = Self {
            url,
            stop: Some(stop),
            serving: Some(serving),
            clock: test_clock.then_some(clock),
        };
        started.map(|()| server)
    }

    /// The server's base URL: `http://`, its address, and the path `/`.
    #[must_use]
    pub fn url(&self) -> &Url {
        &self.url
    }
}

impl Drop for LocalServer {
    fn drop(&mut self) {
        drop(self.stop.take());
        if let Some(serving) = self.serving.take() {
            // The thread panics only while it builds the router, which
            // `serve` resumes in the test, and the panic hook has printed.
            let _ = serving.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::future;
    use std::io::Read;

    use tokio::net::TcpStream;

    use crate::CONNECT_TIMEOUT;

    /// The test's own runtime runs only within `block_on`: outside it, the
    /// test's thread stands blocked, as it does while a child process runs
    /// or a test database is dropped.
    #[test]
    fn a_server_runs_while_the_test_blocks_and_closes_its_connections_when_dropped() {
        let runtime = Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("the test's runtime");
        let peer = std::net::TcpListener::bind("127.0.0.1:0").expect("a local port");
        let address = peer.local_addr().expect("the peer's address");
        let server = runtime.block_on(LocalServer::start(async move {
            let connection = TcpStream::connect(address).await.expect("the peer accepts");
            // Holds its connection open, as a task that listens for database
            // notifications does.
            tokio::spawn(async move {
                connection.writable().await.expect("the connection is open");
                connection.try_write(b"x").expect("the byte is written");
                future::pending::<()>().await;
            });
            Router::new()
        }));
        let (mut accepted, _) = peer.accept().expect("the server's task connects");
        accepted
            .set_read_timeout(Some(CONNECT_TIMEOUT))
            .expect("a read timeout");
        let mut byte = [0; 1];
        accepted
            .read_exact(&mut byte)
            .expect("the task writes while the test blocks");
        drop(server);
        assert_eq!(
            accepted.read(&mut byte).expect("the connection ends"),
            0,
            "the server's task closed its connection"
        );
    }

    /// The test's runtime has a paused clock, which advances to the deadline
    /// as soon as the runtime has nothing else to do.
    #[test]
    fn a_router_that_is_never_built_fails_the_server_naming_it() {
        let runtime = Builder::new_current_thread()
            .enable_all()
            .start_paused(true)
            .build()
            .expect("the test's runtime");

        let (error, address) = runtime.block_on(async {
            let listener = TcpListener::bind("127.0.0.1:0")
                .await
                .expect("a local port");
            let address = listener.local_addr().expect("the listener's address");
            let error = LocalServer::serve(listener, future::pending())
                .await
                .expect_err("the router is never built");
            (error, address)
        });
        assert_eq!(error.kind(), io::ErrorKind::TimedOut);
        assert_eq!(
            error.to_string(),
            format!(
                "the router of the local server at http://{address}/ was not built within 60 s"
            )
        );
    }
}
