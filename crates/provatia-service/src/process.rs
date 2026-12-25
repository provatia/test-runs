//! A service as a process: its telemetry, what it serves, and its end.

use std::net::SocketAddr;

use axum::{Router, middleware};
use serde_json::{Value, json};
use sqlx::PgPool;
use tokio::sync::watch;
use tokio::time::Instant;

use crate::database::report_pool_use;
use crate::serve::{EXIT_MARGIN, ListenError, Listener, SHUTDOWN, TERMINATION_PERIOD};
use crate::telemetry::{self, Telemetry, TelemetryStartError};
use crate::{VERSION, headers, health, log};

/// An instance of a service, as its process serves and stops it. Clones
/// share the instance.
pub trait Service: Clone + Send + Sync + 'static {
    /// The service's endpoints, without those of its health.
    fn router(&self) -> Router;

    /// The pool of connections to each database the instance is configured
    /// with, by the database's name.
    fn pools(&self) -> Vec<(String, PgPool)>;

    /// Whether what the instance depends on besides its databases answers
    /// it, asked as [`health::reachable`] does.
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
/// record, and each answer with the headers of
/// `headers::with_security_headers`.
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
}

/// The process of a service, from the start of its telemetry on.
#[derive(Debug)]
pub struct Process {
    otlp_endpoint: Option<String>,
    telemetry: Option<Telemetry>,
}

impl Process {
    /// Reads and sends trace contexts, and exports traces and metrics as the
    /// service `name` to the collector at `otlp_endpoint`, if one is given.
    /// What is measured before is not exported, so the process starts before
    /// its service does.
    ///
    /// # Errors
    ///
    /// Returns why an exporter cannot be built.
    pub fn start(
        name: &'static str,
        otlp_endpoint: Option<&str>,
    ) -> Result<Self, TelemetryStartError> {
        let telemetry = otlp_endpoint
            .map(|endpoint| Telemetry::start(endpoint, name))
            .transpose()?;
        telemetry::propagate_trace_context();
        Ok(Self {
            otlp_endpoint: otlp_endpoint.map(str::to_owned),
            telemetry,
        })
    }

    /// Serves [`app`] of `service` on `address`, once it has logged
    /// `listening` with the release's version, the address, the collector,
    /// and `fields`, and reports the use of its pools, until the process is
    /// interrupted or terminated; then stops as [`SHUTDOWN`] says, unready
    /// from the signal on, and exports the telemetry left. It returns a
    /// second before the end of [`TERMINATION_PERIOD`] after the signal at
    /// the latest.
    ///
    /// # Errors
    ///
    /// Returns why the address cannot be listened on.
    pub async fn serve(
        self,
        service: impl Service,
        address: SocketAddr,
        fields: impl IntoIterator<Item = (&'static str, Value)>,
    ) -> Result<(), ListenError> {
        let listener = Listener::bind(address)?;
        let shared = [
            ("version", json!(VERSION)),
            ("address", json!(listener.address().to_string())),
            ("otlp_endpoint", json!(self.otlp_endpoint)),
        ];
        log::info("listening", shared.into_iter().chain(fields));
        report_pool_use(service.pools());
        let app = app_until(&service, listener.stopping());
        let signaled = listener
            .serve(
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

#[cfg(test)]
mod tests {
    use super::*;

    use std::sync::{Arc, Mutex, PoisonError};
    use std::time::Duration;

    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use axum::routing::get;
    use provatia_service_testing::{FreezingProxy, TestDatabase, free_address, http_client};
    use reqwest::Url;
    use tokio::time::timeout;
    use tower::ServiceExt as _;

    use crate::serve::tests::{TERMINATION, terminate};
    use crate::{connect_options, pool_options};

    /// A service with the endpoint `/work`, which keeps what it is told.
    #[derive(Clone)]
    struct Stand {
        pools: Vec<(String, PgPool)>,
        ready: bool,
        told: Arc<Mutex<Vec<&'static str>>>,
    }

    impl Stand {
        /// A service that depends on the databases at `urls`, and is `ready`
        /// besides.
        fn on(urls: &[&str], ready: bool) -> Self {
            let pool = |url: &&str| {
                let options = connect_options(url).expect("a URL");
                ((*url).to_owned(), pool_options().connect_lazy_with(options))
            };
            Self {
                pools: urls.iter().map(pool).collect(),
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

        fn pools(&self) -> Vec<(String, PgPool)> {
            self.pools.clone()
        }

        fn ready(&self) -> impl Future<Output = bool> + Send {
            std::future::ready(self.ready)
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
            std::future::ready(())
        }
    }

    /// The status of `path` of what a process serves of `service`.
    async fn status(service: &Stand, path: &str) -> StatusCode {
        let request = Request::get(path).body(Body::empty()).expect("a request");
        let answered = app(service).oneshot(request).await;
        answered.expect("the router answers").status()
    }

    /// A database whose host is gone refuses nothing: a request to it waits
    /// for 10 s, which readiness does not.
    ///
    /// services/operations#Database unreachable
    /// services/operations#One of two databases unreachable
    #[tokio::test]
    async fn an_instance_is_ready_while_a_database_and_the_service_say_so_and_live_throughout() {
        let (one, other) = (TestDatabase::create().await, TestDatabase::create().await);
        let (proxy, through) = FreezingProxy::before(other.url()).await;
        let databases = [one.url(), &through];
        let service = Stand::on(&databases, true);
        proxy.freeze();
        let one_left = timeout(Duration::from_secs(5), status(&service, "/health/ready"))
            .await
            .expect("readiness waits for no other database");
        proxy.thaw();
        for database in [&one, &other] {
            database.allow_connections(false).await;
        }
        let none_left = status(&service, "/health/ready").await;
        let live = status(&service, "/health/live").await;
        for database in [&one, &other] {
            database.allow_connections(true).await;
        }

        assert_eq!(one_left, StatusCode::OK);
        assert_eq!(none_left, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(live, StatusCode::OK);
        assert_eq!(status(&service, "/health/ready").await, StatusCode::OK);
        let unready = Stand::on(&databases, false);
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
        let service = Stand::on(&[database.url()], true);
        let process = Process::start("provatia-service", None).expect("no collector");
        let served = tokio::spawn(process.serve(service.clone(), address, []));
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
}
