//! Serving an HTTP router until the process is interrupted or terminated.

use std::io;
use std::net::SocketAddr;
use std::time::Duration;

use axum::Router;
use axum::http::HeaderValue;
use axum::http::header::CONNECTION;
use axum::response::Response;
use hyper::server::conn::http1;
use hyper_util::rt::{TokioIo, TokioTimer};
use hyper_util::service::TowerToHyperService;
use serde_json::json;
use thiserror::Error;
use tokio::net::{TcpListener, TcpSocket, TcpStream};
use tokio::signal::unix::{Signal, SignalKind, signal};
use tokio::sync::watch;
use tokio::time::{Instant, timeout};
use tower_http::set_header::SetResponseHeaderLayer;

use crate::log;

/// The connections the operating system queues for a [`Listener`] until it
/// accepts them, which Linux caps at `net.core.somaxconn`, 4096 in each
/// container and on each host that sets no other (Linux,
/// `Documentation/networking/ip-sysctl.rst`).
/// mio's default, 128, which `TcpListener::bind` uses, overflowed when
/// 10,000 waiting requests connected at once: up to 1,471 of them failed in
/// 6 of 8 runs, since the system dropped the connections it could not queue,
/// which reached the instance only when their clients sent them again. In 4
/// runs with 4096, none failed.
const LISTEN_BACKLOG: u32 = 4096;

/// How long a connection may take to send a request's head, from when the
/// server starts reading it, an idle connection's wait for its next request
/// included; past it the connection is closed, so that a client sending its
/// head byte by byte holds no connection for long. 30 s, `hyper`'s default,
/// which takes effect only with a timer (`hyper`,
/// `server::conn::http1::Builder::header_read_timeout`).
const HEADER_READ_TIMEOUT: Duration = Duration::from_secs(30);

/// How long Kubernetes lets a pod terminate before it kills its processes:
/// 30 s, the default `terminationGracePeriodSeconds` (Kubernetes
/// documentation, "Termination of Pods").
pub const TERMINATION_PERIOD: Duration = Duration::from_secs(30);

/// How long before the end of [`TERMINATION_PERIOD`] after the signal a
/// binary gives up what it does once it stops serving, such as exporting
/// the remaining telemetry, so that it exits before Kubernetes kills it.
/// Chosen, not measured.
pub(crate) const EXIT_MARGIN: Duration = Duration::from_secs(1);

/// How long the connections open once no other is accepted wait for a request
/// that a proxy was sending on one at that moment, and which would be lost if
/// the connection closed under it. Part of the grace. Chosen, not measured.
const LAST_REQUESTS: Duration = Duration::from_secs(1);

/// How a binary stops serving once signalled: it keeps accepting
/// connections for `delay`, each closed with its next answer, then accepts
/// none and lets the requests in progress finish for at most `grace`.
#[derive(Debug, Clone, Copy)]
pub struct Shutdown {
    /// How long connections are still accepted after the signal.
    pub delay: Duration,
    /// How long the requests in progress have to finish once no connection
    /// is accepted.
    pub grace: Duration,
}

/// How every binary stops serving.
///
/// Kubernetes removes a terminating pod from the endpoints of its services
/// at the same time as it signals the pod (Kubernetes documentation,
/// "Termination of Pods"), and the change reaches each proxy some time
/// later, so connections are accepted for 5 s more, a time chosen and not
/// measured, during which a binary that answers readiness reports itself
/// unready. The 20 s of grace then leave 5 of [`TERMINATION_PERIOD`] for
/// what a binary does once it stops serving, such as exporting the
/// remaining telemetry.
pub const SHUTDOWN: Shutdown = Shutdown {
    delay: Duration::from_secs(5),
    grace: Duration::from_secs(20),
};

/// `SIGINT` and `SIGTERM`, awaited from when this is made on. Linux sends
/// neither to the first process of a container before it awaits them
/// (`pid_namespaces(7)`), so that one that comes earlier stops nothing.
#[derive(Debug)]
pub(crate) struct Signals {
    interrupt: Signal,
    terminate: Signal,
}

impl Signals {
    /// Awaits both, on the Tokio runtime the caller runs on.
    ///
    /// # Errors
    ///
    /// Returns why one of them cannot be awaited.
    pub(crate) fn new() -> io::Result<Self> {
        Ok(Self {
            interrupt: signal(SignalKind::interrupt())?,
            terminate: signal(SignalKind::terminate())?,
        })
    }

    /// Returns once either arrives, or has arrived since this was made.
    pub(crate) async fn arrived(&mut self) {
        tokio::select! {
            _ = self.interrupt.recv() => {}
            _ = self.terminate.recv() => {}
        }
    }
}

/// An address listened on, before it is served.
#[derive(Debug)]
pub(crate) struct Listener {
    socket: TcpListener,
    address: SocketAddr,
    /// Set to `true` once a signal stops serving.
    stopping: watch::Sender<bool>,
}

impl Listener {
    /// Listens on `address`, on the Tokio runtime the caller runs on.
    ///
    /// # Errors
    ///
    /// Returns why the address cannot be listened on, or the address listened
    /// on cannot be read.
    pub(crate) fn bind(address: SocketAddr) -> Result<Self, ListenError> {
        let socket = listen(address).map_err(|error| ListenError::Listen { address, error })?;
        let address = socket.local_addr().map_err(ListenError::ListenedAddress)?;
        Ok(Self {
            socket,
            address,
            stopping: watch::Sender::new(false),
        })
    }

    /// The address listened on, with the port the system chose when the
    /// address given to [`Listener::bind`] had port 0.
    pub(crate) fn address(&self) -> SocketAddr {
        self.address
    }

    /// Whether a signal has begun to stop the process, which is `true` from
    /// then on.
    pub(crate) fn stopping(&self) -> watch::Receiver<bool> {
        self.stopping.subscribe()
    }

    /// Serves `router` until one of `signals` arrives, then calls `signaled`,
    /// stops as `shutdown` says, calling `closed` once no connection is
    /// accepted, logs `stopped`, and returns when the signal arrived. A
    /// connection that sends no request head within 30 s of the server
    /// starting to read one is closed. A request still in progress once the
    /// grace ends is dropped, which is logged.
    pub(crate) async fn serve(
        self,
        mut signals: Signals,
        router: Router,
        shutdown: Shutdown,
        signaled: impl FnOnce(),
        closed: impl FnOnce(),
    ) -> Instant {
        let Self {
            socket,
            stopping: stops,
            ..
        } = self;
        // A proxy sends nothing more on a connection whose answer closes it.
        let stopped = stops.subscribe();
        let router = router.layer(SetResponseHeaderLayer::overriding(
            CONNECTION,
            move |_: &Response| {
                stopped
                    .borrow()
                    .then_some(HeaderValue::from_static("close"))
            },
        ));
        let accepting_ends = async {
            signals.arrived().await;
            let arrived = Instant::now();
            stops.send_replace(true);
            signaled();
            tokio::time::sleep(shutdown.delay).await;
            arrived
        };
        // Each connection holds a receiver of `open` until it ends, and
        // watches `stopping` to finish its request in progress and close.
        let (open, open_held) = watch::channel(());
        let (stopping, _) = watch::channel(());
        let connected = |stream| {
            connect(
                stream,
                router.clone(),
                stopping.subscribe(),
                open_held.clone(),
            );
        };
        tokio::pin!(accepting_ends);
        let arrived = loop {
            tokio::select! {
                arrived = &mut accepting_ends => break arrived,
                accepted = socket.accept() => match accepted {
                    Ok((stream, _)) => connected(stream),
                    Err(error) => accept_failed(&error).await,
                },
            }
        };
        // Closing the socket resets the connections that the system has queued.
        if let Ok(queue) = socket.into_std() {
            while let Ok((stream, _)) = queue.accept() {
                let stream = stream
                    .set_nonblocking(true)
                    .and_then(|()| TcpStream::from_std(stream));
                if let Ok(stream) = stream {
                    connected(stream);
                }
            }
        }
        closed();
        drop(open_held);
        let grace_ends = Instant::now() + shutdown.grace;
        // An error means that a connection is still open.
        let _ = timeout(LAST_REQUESTS, open.closed()).await;
        stopping.send_replace(());
        tokio::select! {
            () = open.closed() => {}
            () = tokio::time::sleep_until(grace_ends) => log::warning(
                "requests in progress were dropped once the grace period ended",
                [("grace_milliseconds", json!(shutdown.grace.as_secs_f64() * 1000.0))],
            ),
        }
        drop(stopping);
        log::info("stopped", []);
        arrived
    }
}

/// An address that cannot be listened on.
#[derive(Debug, Error)]
pub enum ListenError {
    /// The address cannot be listened on.
    #[error("cannot listen on {address}")]
    Listen {
        /// The address that was to be listened on.
        address: SocketAddr,
        /// The operating system's refusal, such as the address in use.
        #[source]
        error: io::Error,
    },
    /// The address listened on cannot be read.
    #[error("cannot read the address listened on")]
    ListenedAddress(#[source] io::Error),
}

/// A socket listening on `address` with [`LISTEN_BACKLOG`], which another
/// process may bind again as soon as this one stops, as mio's
/// `TcpListener::bind` allows by setting `SO_REUSEADDR`.
fn listen(address: SocketAddr) -> io::Result<TcpListener> {
    let socket = if address.is_ipv4() {
        TcpSocket::new_v4()?
    } else {
        TcpSocket::new_v6()?
    };
    socket.set_reuseaddr(true)?;
    socket.bind(address)?;
    socket.listen(LISTEN_BACKLOG)
}

/// Serves the requests `stream` carries with `router` on a task of its own,
/// until the client closes it, it fails, or `stopping` changes, after which
/// it finishes the request in progress and closes, or drops it once
/// `stopping` is dropped. It holds `open` until it ends.
fn connect(
    stream: TcpStream,
    router: Router,
    mut stopping: watch::Receiver<()>,
    open: watch::Receiver<()>,
) {
    // Else the system holds a short part of an answer, as a file read after
    // its head is sent, until the client acknowledges the part before, some
    // 40 ms later. A connection that refuses this has ended.
    let _ = stream.set_nodelay(true);
    tokio::spawn(async move {
        let mut builder = http1::Builder::new();
        builder
            .timer(TokioTimer::new())
            .header_read_timeout(HEADER_READ_TIMEOUT);
        let connection =
            builder.serve_connection(TokioIo::new(stream), TowerToHyperService::new(router));
        tokio::pin!(connection);
        // A connection's failure, such as a head sent too slowly or a client
        // gone, concerns that connection alone, whose requests are logged.
        tokio::select! {
            _ = connection.as_mut() => {}
            _ = stopping.changed() => {
                connection.as_mut().graceful_shutdown();
                tokio::select! {
                    _ = connection => {}
                    _ = stopping.changed() => {}
                }
            }
        }
        drop(open);
    });
}

/// Waits after a connection that cannot be accepted. A connection the client
/// gave up is passed over at once; any other failure, such as the process
/// having as many files open as it may (`EMFILE`), is logged and waited on
/// for 1 s before the next accept, as `hyper` 0.14's server did and
/// `axum::serve` 0.8 does, so that connections ending meanwhile free what
/// the next one needs.
async fn accept_failed(error: &io::Error) {
    if matches!(
        error.kind(),
        io::ErrorKind::ConnectionRefused
            | io::ErrorKind::ConnectionAborted
            | io::ErrorKind::ConnectionReset
    ) {
        return;
    }
    log::error(
        "a connection cannot be accepted",
        [("error", json!(log::chain(error)))],
    );
    tokio::time::sleep(Duration::from_secs(1)).await;
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    use std::io::ErrorKind;
    use std::net::{IpAddr, Ipv4Addr};

    use axum::routing::get;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::process::Command;
    use tokio::sync::{Mutex, mpsc, oneshot};
    use tokio::task::JoinHandle;
    use tower_http::services::ServeFile;

    /// An address of the loopback interface, on a port the system chooses.
    const ANY_LOCAL_PORT: SocketAddr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0);

    /// The longest a test waits for anything, before it fails.
    const DEADLINE: Duration = Duration::from_secs(30);

    /// A request on a connection that stays open.
    const REQUEST: &[u8] = b"GET / HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n";

    /// Held by a test that terminates the process, so that its signal
    /// stops no other test's server.
    pub(crate) static TERMINATION: Mutex<()> = Mutex::const_new(());

    /// A router being served, and what tells its binary of the stop.
    struct Serving {
        signaled: oneshot::Receiver<()>,
        closed: oneshot::Receiver<()>,
        ended: JoinHandle<Instant>,
    }

    impl Serving {
        /// Serves `router` on `listener`, which stops as `shutdown` says.
        fn start(listener: Listener, router: Router, shutdown: Shutdown) -> Self {
            let signals = Signals::new().expect("the signals");
            let (signal, signaled) = oneshot::channel();
            let (close, closed) = oneshot::channel();
            // Sending fails once a test has dropped the receiver, waiting
            // for neither.
            let ended = tokio::spawn(listener.serve(
                signals,
                router,
                shutdown,
                move || {
                    let _ = signal.send(());
                },
                move || {
                    let _ = close.send(());
                },
            ));
            Self {
                signaled,
                closed,
                ended,
            }
        }
    }

    /// What `awaited` gives, which it must within [`DEADLINE`].
    async fn soon<T, E: std::fmt::Debug>(awaited: impl Future<Output = Result<T, E>>) -> T {
        timeout(DEADLINE, awaited)
            .await
            .expect("it comes within the deadline")
            .expect("it comes")
    }

    /// Sends `SIGTERM` to the process, which runs every test.
    pub(crate) async fn terminate() {
        let kill = Command::new("kill")
            .args(["-TERM", &std::process::id().to_string()])
            .kill_on_drop(true)
            .status();
        assert!(soon(kill).await.success(), "the process is sent SIGTERM");
    }

    /// A router that answers `GET /` with 200.
    fn answering() -> Router {
        Router::new().route("/", get(|| async {}))
    }

    #[tokio::test]
    async fn the_address_has_the_port_the_system_chose() {
        let listener = Listener::bind(ANY_LOCAL_PORT).expect("a local port");
        assert_eq!(listener.address().ip(), ANY_LOCAL_PORT.ip());
        assert_ne!(listener.address().port(), 0);
    }

    #[tokio::test]
    async fn an_address_in_use_is_refused_with_the_address() {
        let first = Listener::bind(ANY_LOCAL_PORT).expect("a local port");
        let Err(ListenError::Listen { address, error }) = Listener::bind(first.address()) else {
            panic!("the address is in use");
        };
        assert_eq!(address, first.address());
        assert_eq!(error.kind(), ErrorKind::AddrInUse);
    }

    #[tokio::test]
    async fn a_termination_stops_serving_and_not_the_process() {
        let _alone = TERMINATION.lock().await;
        let listener = Listener::bind(ANY_LOCAL_PORT).expect("a local port");
        let (stopping, before) = (listener.stopping(), Instant::now());
        assert!(!*stopping.borrow());
        let shutdown = Shutdown {
            delay: Duration::ZERO,
            grace: Duration::ZERO,
        };
        let serving = Serving::start(listener, Router::new(), shutdown);
        terminate().await;
        soon(serving.signaled).await;
        assert!(*stopping.borrow(), "the signal is told");
        soon(serving.closed).await;
        assert!(
            soon(serving.ended).await >= before,
            "when it arrived is told"
        );
    }

    /// The seconds that the requirement of a stop states, the last of which
    /// Kubernetes grants.
    #[test]
    fn a_stop_has_5_seconds_and_20_of_the_30_that_a_pod_is_granted() {
        let times = [SHUTDOWN.delay, SHUTDOWN.grace, TERMINATION_PERIOD];
        assert_eq!(times.map(|time| time.as_secs()), [5, 20, 30]);
    }

    /// services/operations#Request head sent slowly
    #[tokio::test(start_paused = true)]
    async fn a_connection_that_sends_no_whole_head_within_30_seconds_is_closed() {
        // A termination another test sends would close the connection early.
        let _alone = TERMINATION.lock().await;
        let listener = Listener::bind(ANY_LOCAL_PORT).expect("a local port");
        let address = listener.address();
        let serving = Serving::start(listener, Router::new(), SHUTDOWN);
        let mut connection = TcpStream::connect(address)
            .await
            .expect("the server accepts");
        connection
            .write_all(b"GET / HTTP/1.1\r\nHost: 127.0.0.1\r\n")
            .await
            .expect("part of the head is written");
        let sent = Instant::now();
        let mut answer = Vec::new();
        timeout(Duration::from_secs(60), connection.read_to_end(&mut answer))
            .await
            .expect("the server closes the connection")
            .expect("the connection is read to its end");
        assert_eq!(sent.elapsed().as_secs(), 30);
        assert!(
            !answer.starts_with(b"HTTP/1.1 200"),
            "{}",
            String::from_utf8_lossy(&answer)
        );
        serving.ended.abort();
    }

    #[tokio::test]
    async fn connections_are_accepted_for_the_delay_after_a_signal_and_refused_after() {
        let _alone = TERMINATION.lock().await;
        let listener = Listener::bind(ANY_LOCAL_PORT).expect("a local port");
        let address = listener.address();
        let shutdown = Shutdown {
            delay: Duration::from_secs(2),
            grace: Duration::from_secs(1),
        };
        let serving = Serving::start(listener, answering(), shutdown);
        terminate().await;
        soon(serving.signaled).await;
        let mut connection = soon(TcpStream::connect(address)).await;
        soon(connection.write_all(REQUEST)).await;
        let mut answer = String::new();
        soon(connection.read_to_string(&mut answer)).await;
        assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
        soon(serving.closed).await;
        let refused = TcpStream::connect(address)
            .await
            .expect_err("no connection is accepted once the delay ends");
        assert_eq!(refused.kind(), ErrorKind::ConnectionRefused);
        soon(serving.ended).await;
    }

    /// services/operations#Request as the instance stops accepting
    #[tokio::test]
    async fn a_request_on_an_open_connection_as_accepting_ends_is_answered() {
        let _alone = TERMINATION.lock().await;
        let listener = Listener::bind(ANY_LOCAL_PORT).expect("a local port");
        let address = listener.address();
        let shutdown = Shutdown {
            delay: Duration::from_secs(1),
            grace: DEADLINE,
        };
        let serving = Serving::start(listener, answering(), shutdown);
        let mut idle = soon(TcpStream::connect(address)).await;
        soon(idle.write_all(REQUEST)).await;
        let mut answer = [0; 1024];
        let read = soon(idle.read(&mut answer)).await;
        assert!(answer[..read].starts_with(b"HTTP/1.1 200"));
        terminate().await;
        soon(serving.signaled).await;
        let unasked = soon(TcpStream::connect(address)).await;

        soon(serving.closed).await;
        for mut connection in [idle, unasked] {
            soon(connection.write_all(REQUEST)).await;
            let mut answer = String::new();
            soon(connection.read_to_string(&mut answer)).await;
            assert!(answer.starts_with("HTTP/1.1 200"), "{answer:?}");
            assert!(answer.contains("\r\nconnection: close\r\n"), "{answer}");
        }
        soon(serving.ended).await;
    }

    /// services/operations#Files asked for one after another
    #[tokio::test]
    async fn a_file_is_sent_without_waiting_for_its_head_to_be_acknowledged() {
        const REQUESTS: u32 = 20;
        const FILE: &str = include_str!("../Cargo.toml");
        let _alone = TERMINATION.lock().await;
        let listener = Listener::bind(ANY_LOCAL_PORT).expect("a local port");
        let address = listener.address();
        let file = ServeFile::new(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml"));
        let router = Router::new().route_service("/", file);
        let _serving = Serving::start(listener, router, SHUTDOWN);
        let mut connection = soon(TcpStream::connect(address)).await;

        let asked = Instant::now();
        for _ in 0..REQUESTS {
            soon(connection.write_all(REQUEST)).await;
            let mut answer = Vec::new();
            while !answer.ends_with(FILE.as_bytes()) {
                assert_ne!(soon(connection.read_buf(&mut answer)).await, 0);
            }
        }

        let each = asked.elapsed() / REQUESTS;
        assert!(each < Duration::from_millis(20), "{each:?} for each file");
    }

    /// services/operations#Request as the instance stops accepting
    #[tokio::test]
    async fn the_requests_queued_as_accepting_ends_are_answered() {
        let _alone = TERMINATION.lock().await;
        let listener = Listener::bind(ANY_LOCAL_PORT).expect("a local port");
        let address = listener.address();
        let shutdown = Shutdown {
            delay: Duration::from_millis(100),
            grace: DEADLINE,
        };
        let serving = Serving::start(listener, answering(), shutdown);
        terminate().await;
        soon(serving.signaled).await;

        // Holds the one thread of the test's runtime until the delay has
        // ended, so that the server accepts none of them before.
        let queued = [(); 10].map(|()| {
            let mut connection =
                std::net::TcpStream::connect(address).expect("the system queues a connection");
            io::Write::write_all(&mut connection, REQUEST).expect("a request is written");
            connection
        });
        std::thread::sleep(shutdown.delay);

        for connection in queued {
            connection
                .set_nonblocking(true)
                .expect("the connection is set");
            let mut connection = TcpStream::from_std(connection).expect("the runtime takes it");
            let mut answer = String::new();
            soon(connection.read_to_string(&mut answer)).await;
            assert!(answer.starts_with("HTTP/1.1 200"), "{answer:?}");
        }
        soon(serving.ended).await;
    }

    #[tokio::test]
    async fn a_request_in_progress_once_the_grace_period_ends_is_dropped() {
        let _alone = TERMINATION.lock().await;
        let listener = Listener::bind(ANY_LOCAL_PORT).expect("a local port");
        let address = listener.address();
        let (started, mut handled) = mpsc::channel(1);
        // Held by the handler, so that it closes once the request is dropped.
        let (in_progress, dropped) = oneshot::channel::<()>();
        let in_progress = std::sync::Arc::new(std::sync::Mutex::new(Some(in_progress)));
        let router = Router::new().route(
            "/",
            get(move || {
                let in_progress = in_progress.lock().expect("one request").take();
                async move {
                    let _in_progress = in_progress;
                    // The receiver waits for this one message.
                    let _ = started.send(()).await;
                    std::future::pending::<()>().await;
                }
            }),
        );
        let shutdown = Shutdown {
            delay: Duration::ZERO,
            grace: Duration::from_millis(100),
        };
        let serving = Serving::start(listener, router, shutdown);
        let mut connection = soon(TcpStream::connect(address)).await;
        soon(connection.write_all(REQUEST)).await;
        timeout(DEADLINE, handled.recv())
            .await
            .expect("the request is in progress within the deadline")
            .expect("the handler starts");
        terminate().await;
        soon(serving.ended).await;
        let request = timeout(DEADLINE, dropped).await;
        assert!(
            matches!(request, Ok(Err(_))),
            "the request is dropped once serving stops"
        );
    }
}
