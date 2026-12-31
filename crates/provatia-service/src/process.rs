//! A service as a process: its start, its telemetry, what it serves, and its
//! end.

use std::net::SocketAddr;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;
use std::{io, process, thread};

use axum::{Router, middleware};
use nix::sys::resource::{Resource, getrlimit, setrlimit};
use serde_json::{Value, json};
use sqlx::PgPool;
use thiserror::Error;
use tokio::runtime::Handle;
use tokio::sync::watch;
use tokio::time::Instant;

use crate::database::report_pool_use;
use crate::serve::{EXIT_MARGIN, ListenError, Listener, SHUTDOWN, Signals, TERMINATION_PERIOD};
use crate::telemetry::{self, Telemetry, TelemetryStartError};
use crate::transactions::unless_server_gone;
use crate::{VERSION, headers, health, log, unread_body};

/// An instance of a service, as its process serves and stops it. Clones
/// share the instance.
pub trait Service: Clone + Send + Sync + 'static {
    /// The service's endpoints, without those of its health.
    fn router(&self) -> Router;

    /// The pool of connections to the database, for the requests.
    fn pool(&self) -> PgPool;

    /// Whether the instance can serve, once its database answers it: what else
    /// it depends on answers too, asked as [`health::reachable`] does, and its
    /// last note [holds](crate::outages::Noting::holds), where it makes any.
    fn ready(&self) -> impl Future<Output = bool> + Send {
        async { true }
    }

    /// Takes up no more work that no request asks for, once a signal stops
    /// the process.
    fn stop_claiming(&self) {}

    /// Ends each request that waits for a change, once the process accepts
    /// no connection.
    fn stop_waiting(&self) {}

    /// Ends the work that no request asks for, once the process serves none:
    /// it may go on until `finish_by`, and has ended by `deadline`.
    fn stop_working(
        &self,
        _finish_by: Instant,
        _deadline: Instant,
    ) -> impl Future<Output = ()> + Send {
        async {}
    }
}

/// What a process serves of `service`: its endpoints and those of its
/// health, each request observed with a span, its duration, and a log
/// record, each answer with the headers of
/// `headers::with_security_headers`, and each body read out as
/// `unread_body::read_out` does.
pub fn app(service: &impl Service) -> Router {
    app_until(service, watch::Sender::new(false).subscribe())
}

/// [`app`], unready while `stopping` is `true`.
fn app_until(service: &impl Service, stopping: watch::Receiver<bool>) -> Router {
    headers::with_security_headers(
        service
            .router()
            .merge(health::router(service.clone(), stopping))
            .layer(middleware::from_fn(telemetry::observe)),
    )
    .layer(middleware::from_fn(unread_body::read_out))
}

/// The process of a service, which can be stopped from here on.
#[derive(Debug)]
pub struct Process {
    signals: Signals,
    otlp_endpoint: Option<String>,
    telemetry: Option<Telemetry>,
}

impl Process {
    /// Awaits `SIGINT` and `SIGTERM` from now on, takes as many open files
    /// as the host allows, reads and sends trace contexts, and exports traces
    /// and metrics as the service `name` to the collector at `otlp_endpoint`,
    /// if one is given. The first step of a service: what comes before can be
    /// neither stopped nor measured.
    ///
    /// # Errors
    ///
    /// Returns why a signal cannot be awaited, or an exporter not be built.
    pub fn start(
        name: &'static str,
        otlp_endpoint: Option<&str>,
    ) -> Result<Self, ProcessStartError> {
        let signals = Signals::new().map_err(ProcessStartError::Signals)?;
        if let Err(error) = raise_limit_of_open_files() {
            log::error(
                "the limit of open files cannot be raised",
                [("error", json!(log::chain(&error)))],
            );
        }
        let telemetry = otlp_endpoint
            .map(|endpoint| Telemetry::start(endpoint, name))
            .transpose()?;
        telemetry::propagate_trace_context();
        Ok(Self {
            signals,
            otlp_endpoint: otlp_endpoint.map(str::to_owned),
            telemetry,
        })
    }

    /// Serves [`app`] of the service that `starting` gives on `address`,
    /// once it has logged `listening` with the release's version, the
    /// address, the collector, and the fields that come with the service, and
    /// reports the use of its pool, until the process is interrupted or
    /// terminated; then stops as [`SHUTDOWN`] says, unready from the signal
    /// on, and exports the telemetry left. It returns a second before the end
    /// of [`TERMINATION_PERIOD`] after the signal at the latest, and at once,
    /// having logged `stopped`, when the signal comes before the service. A
    /// process that hangs meanwhile ends itself, with status 1.
    ///
    /// # Errors
    ///
    /// Returns why the service does not start, as when its database's server
    /// is gone meanwhile, or the address cannot be listened on.
    pub async fn serve<S, F, E>(
        mut self,
        starting: impl Future<Output = Result<(S, F), E>>,
        address: SocketAddr,
    ) -> Result<(), E>
    where
        S: Service,
        F: IntoIterator<Item = (&'static str, Value)>,
        E: From<ListenError> + From<sqlx::Error>,
    {
        let (service, fields) = tokio::select! {
            started = unless_server_gone(starting) => started?,
            () = self.signals.arrived() => {
                log::info("stopped", []);
                return Ok(());
            }
        };
        let listener = Listener::bind(address)?;
        let shared = [
            ("version", json!(VERSION)),
            ("address", json!(listener.address().to_string())),
            ("otlp_endpoint", json!(self.otlp_endpoint)),
        ];
        log::info("listening", shared.into_iter().chain(fields));
        watch_runtime(Handle::current(), Duration::from_secs(10), end_hung);
        report_pool_use(service.pool());
        let app = app_until(&service, listener.stopping());
        let signaled = listener
            .serve(
                self.signals,
                app,
                SHUTDOWN,
                || service.stop_claiming(),
                || service.stop_waiting(),
            )
            .await;
        let deadline = signaled + TERMINATION_PERIOD - EXIT_MARGIN;
        service
            .stop_working(signaled + SHUTDOWN.delay + SHUTDOWN.grace, deadline)
            .await;
        if let Some(telemetry) = self.telemetry {
            telemetry.shutdown(deadline).await;
        }
        Ok(())
    }
}

/// Calls `end` once `runtime` has run none of three tasks in a row, each
/// waited for as long as `limit`, as when its threads all wait for one
/// another. A process that was paused, or whose machine was, misses one of them
/// at most. The watch ends with the runtime.
fn watch_runtime(runtime: Handle, limit: Duration, end: impl FnOnce() + Send + 'static) {
    thread::spawn(move || {
        let mut missed = 0;
        while missed < 3 {
            let (run, ran) = mpsc::channel();
            runtime.spawn(async move { run.send(()) });
            match ran.recv_timeout(limit) {
                Ok(()) => {
                    missed = 0;
                    thread::sleep(limit);
                }
                Err(RecvTimeoutError::Timeout) => missed += 1,
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
        end();
    });
}

/// Ends a process that hangs, so that Docker starts it again, which it does
/// for a container that exits and for none that only answers no more ("Start
/// containers automatically").
fn end_hung() {
    // The process may hang for want of its log, which then takes no record.
    thread::spawn(|| log::error("the instance hangs, and ends to be started again", []));
    thread::sleep(Duration::from_secs(1));
    process::exit(1);
}

/// Raises the soft limit of open files to the hard one. Each connection is an
/// open file, and so is each candidate who waits for an event of their
/// attempt; Docker Engine 29 starts a container at a soft limit of 1,024 (its
/// release notes), and a pod has no field to set one.
fn raise_limit_of_open_files() -> nix::Result<()> {
    let (_, hard_limit) = getrlimit(Resource::RLIMIT_NOFILE)?;
    setrlimit(Resource::RLIMIT_NOFILE, hard_limit, hard_limit)
}

/// A process that cannot start.
#[derive(Debug, Error)]
pub enum ProcessStartError {
    /// `SIGINT` or `SIGTERM` cannot be awaited.
    #[error("cannot wait for SIGINT or SIGTERM")]
    Signals(#[source] io::Error),
    /// Its telemetry cannot be exported.
    #[error(transparent)]
    Telemetry(#[from] TelemetryStartError),
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    use std::future::{pending, ready};
    use std::sync::{Arc, Mutex, PoisonError};

    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use axum::routing::get;
    use provatia_service_testing::{TestDatabase, free_address, http_client};
    use reqwest::Url;
    use tokio::runtime::{Builder, Runtime};
    use tokio::time::timeout;
    use tower::ServiceExt as _;

    use crate::serve::tests::{TERMINATION, terminate};
    use crate::transactions::Held;
    use crate::{connect_options, pool_options};

    /// Why a service of these tests does not start.
    type Failure = Box<dyn std::error::Error + Send + Sync>;

    /// A service with the endpoint `/work`, which keeps what it is told.
    #[derive(Clone)]
    pub(crate) struct Stand {
        pool: PgPool,
        ready: bool,
        told: Arc<Mutex<Vec<&'static str>>>,
    }

    impl Stand {
        /// A service that depends on the database at `url`, and is `ready`
        /// besides.
        pub(crate) fn on(url: &str, ready: bool) -> Self {
            Self {
                pool: pool_options().connect_lazy_with(connect_options(url).expect("a URL")),
                ready,
                told: Arc::default(),
            }
        }

        fn tell(&self, what: &'static str) {
            self.told().push(what);
        }

        fn told(&self) -> std::sync::MutexGuard<'_, Vec<&'static str>> {
            self.told.lock().unwrap_or_else(PoisonError::into_inner)
        }
    }

    impl Service for Stand {
        fn router(&self) -> Router {
            Router::new().route("/work", get(async || "done"))
        }

        fn pool(&self) -> PgPool {
            self.pool.clone()
        }

        fn ready(&self) -> impl Future<Output = bool> + Send {
            ready(self.ready)
        }

        fn stop_claiming(&self) {
            self.tell("claim no more");
        }

        fn stop_waiting(&self) {
            self.tell("wait no more");
        }

        fn stop_working(
            &self,
            finish_by: Instant,
            deadline: Instant,
        ) -> impl Future<Output = ()> + Send {
            assert!(Instant::now() < finish_by && finish_by < deadline);
            self.tell("work no more");
            ready(())
        }
    }

    /// The status of `path` of what a process serves of `service`.
    async fn status(service: &Stand, path: &str) -> StatusCode {
        let request = Request::get(path).body(Body::empty()).expect("a request");
        let answered = app(service).oneshot(request).await;
        answered.expect("the router answers").status()
    }

    /// services/operations#Database unreachable
    #[tokio::test]
    async fn an_instance_is_ready_while_its_database_and_the_service_say_so_and_live_throughout() {
        let database = TestDatabase::create().await;
        let service = Stand::on(database.url(), true);
        database.allow_connections(false).await;
        let without = status(&service, "/health/ready").await;
        let live = status(&service, "/health/live").await;
        database.allow_connections(true).await;

        assert_eq!(without, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(live, StatusCode::OK);
        assert_eq!(status(&service, "/health/ready").await, StatusCode::OK);
        let unready = Stand::on(database.url(), false);
        let status = status(&unready, "/health/ready").await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    }

    /// services/operations#Termination while routed
    #[tokio::test]
    async fn a_terminated_process_is_unready_answers_what_reaches_it_and_tells_its_service() {
        let _alone = TERMINATION.lock().await;
        let address = free_address();
        let url = Url::parse(&format!("http://{address}")).expect("a URL");
        let ask = async |path: &str| {
            let answered = http_client()
                .get(url.join(path).expect("a path"))
                .send()
                .await;
            answered.map(|answer| answer.status())
        };
        let database = TestDatabase::create().await;
        let service = Stand::on(database.url(), true);
        let process = Process::start("provatia-service", None).expect("no collector");
        let starting = ready(Ok::<_, Failure>((service.clone(), [])));
        let served = tokio::spawn(process.serve(starting, address));
        while ask("health/ready").await.is_err() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert_eq!(
            ask("health/ready").await.expect("an answer"),
            StatusCode::OK
        );

        terminate().await;
        while ask("health/ready").await.expect("an answer") == StatusCode::OK {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let routed = ask("work").await.expect("an answer");
        let told = service.told().clone();

        assert_eq!(routed, StatusCode::OK);
        assert_eq!(told, ["claim no more"]);
        let ended = served.await.expect("the process serves");
        ended.expect("the address is listened on");
        assert!(ask("work").await.is_err(), "no connection is accepted");
        let all = ["claim no more", "wait no more", "work no more"];
        assert_eq!(*service.told(), all);
    }

    /// services/operations#Termination while it starts
    #[tokio::test]
    async fn a_process_terminated_before_its_service_has_started_ends_at_once() {
        let _alone = TERMINATION.lock().await;
        let process = Process::start("provatia-service", None).expect("no collector");
        terminate().await;
        let starting = pending::<Result<(Stand, [(&str, Value); 0]), Failure>>();
        timeout(
            Duration::from_secs(5),
            process.serve(starting, free_address()),
        )
        .await
        .expect("it waits for the service no longer")
        .expect("it ends as after any other stop");
    }

    /// services/operations#Database server gone as an instance starts
    #[tokio::test(start_paused = true)]
    async fn a_process_whose_database_server_goes_as_it_starts_ends_within_a_minute() {
        let _alone = TERMINATION.lock().await;
        let process = Process::start("provatia-service", None).expect("no collector");
        let starting = async {
            let _held = Held::count();
            pending::<Result<(Stand, [(&str, Value); 0]), Failure>>().await
        };
        let ended = timeout(
            Duration::from_mins(1),
            process.serve(starting, free_address()),
        )
        .await
        .expect("it waits for the server no longer");
        let failure = ended.expect_err("the server is gone").to_string();
        assert!(
            failure.contains("the database server does not answer"),
            "{failure}"
        );
    }

    /// services/operations#Instance that hangs
    #[test]
    fn a_runtime_that_runs_no_task_ends_the_process_and_one_that_has_ended_does_not() {
        let watched = |runtime: &Runtime, limit| {
            let (end, ended) = mpsc::channel();
            let told = move || end.send(()).expect("the test waits");
            watch_runtime(runtime.handle().clone(), limit, told);
            move || ended.recv_timeout(Duration::from_secs(30))
        };
        // Nobody drives it.
        let hung = Builder::new_current_thread().build().expect("a runtime");
        let running = Runtime::new().expect("a runtime");

        let hung_ended = watched(&hung, Duration::from_millis(10));
        let running_ended = watched(&running, Duration::from_secs(1));

        assert_eq!(hung_ended(), Ok(()));
        drop(running);
        assert_eq!(running_ended(), Err(RecvTimeoutError::Disconnected));
    }
}
