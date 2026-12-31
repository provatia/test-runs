//! OpenTelemetry metrics and traces, W3C Trace Context, and the observation
//! of each request.
//!
//! A binary exports only once its [`Process`](crate::Process) starts with a
//! collector and installs the providers. Until then the global ones of the
//! OpenTelemetry API are no-ops, so every span and measurement made through
//! them is discarded and nothing is sent; a span then carries the trace
//! context of its parent alone, so that a request's log records still name
//! the trace its client sent.

use std::fmt;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, OnceLock};
use std::time::{Duration, Instant};

use axum::extract::{MatchedPath, Request};
use axum::http::{HeaderMap, Method, StatusCode};
use axum::middleware::Next;
use axum::response::Response;
use opentelemetry::context::FutureExt;
use opentelemetry::metrics::Histogram;
use opentelemetry::trace::{SpanKind, Status, TraceContextExt, Tracer};
use opentelemetry::{Context, KeyValue, global};
use opentelemetry_http::{Bytes, HeaderExtractor, HeaderInjector, HttpClient, HttpError};
use opentelemetry_otlp::{
    ExporterBuildError, MetricExporter, SpanExporter, WithExportConfig, WithHttpConfig,
};
use opentelemetry_sdk::Resource;
use opentelemetry_sdk::error::OTelSdkResult;
use opentelemetry_sdk::metrics::SdkMeterProvider;
use opentelemetry_sdk::propagation::TraceContextPropagator;
use opentelemetry_sdk::trace::SdkTracerProvider;
use serde_json::json;
use thiserror::Error;
use tokio::sync::oneshot;

use crate::{VERSION, log};

/// The name of the tracer and meter of Provatia's instrumentation, in every
/// binary; the resource's `service.name` tells the binaries apart.
pub const SCOPE: &str = "provatia";

/// The error type of a request dropped before its response.
const ABORTED: &str = "aborted";

/// The name of a request's method that [`method_name`] does not know.
const OTHER_METHOD: &str = "_OTHER";

/// The connect timeout of an export to the collector, which runs beside the
/// binary, so that a collector that is not running fails the export rather
/// than holding it.
const EXPORT_CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// The timeout of one export request: as long as the OTLP exporter gives an
/// export with its retries where no standard timeout variable is set
/// (`OTEL_EXPORTER_OTLP_TIMEOUT_DEFAULT`).
const EXPORT_REQUEST_TIMEOUT: Duration = Duration::from_secs(10);

/// The duration of each request, which also counts requests by operation
/// and status, in the buckets that the OpenTelemetry semantic conventions
/// advise ("Metrics for HTTP"). Those of the SDK, made for milliseconds, hold
/// every request of up to 5 s in one.
static REQUEST_DURATION: LazyLock<Histogram<f64>> = LazyLock::new(|| {
    global::meter(SCOPE)
        .f64_histogram("http.server.request.duration")
        .with_unit("s")
        .with_description("Duration of HTTP requests")
        .with_boundaries(vec![
            0.005, 0.01, 0.025, 0.05, 0.075, 0.1, 0.25, 0.5, 0.75, 1.0, 2.5, 5.0, 7.5, 10.0,
        ])
        .build()
});

/// The installed providers, which export until [`Telemetry::shutdown`].
#[derive(Debug)]
pub(crate) struct Telemetry {
    tracer_provider: SdkTracerProvider,
    meter_provider: SdkMeterProvider,
}

impl Telemetry {
    /// Installs providers that export traces and metrics over OTLP/HTTP to
    /// the collector at `endpoint`, as the service `name` at [`VERSION`].
    ///
    /// # Errors
    ///
    /// Returns why an exporter cannot be built.
    pub(crate) fn start(endpoint: &str, name: &'static str) -> Result<Self, TelemetryStartError> {
        let resource = Resource::builder_empty()
            .with_service_name(name)
            .with_attribute(KeyValue::new("service.version", VERSION))
            // Each instance records the gauges of its own reads, so each
            // exports them as a series of its own.
            .with_attribute(KeyValue::new(
                "service.instance.id",
                uuid::Uuid::new_v4().to_string(),
            ))
            .build();
        let http = export_client()?;
        let failed = |signal| {
            move |error| TelemetryStartError::Exporter {
                signal,
                endpoint: endpoint.to_owned(),
                error,
            }
        };
        let spans = SpanExporter::builder()
            .with_http()
            .with_http_client(ExportClient::new(http.clone(), Signal::Traces))
            .with_endpoint(format!("{endpoint}{}", Signal::Traces.path()))
            .build()
            .map_err(failed(Signal::Traces))?;
        let metrics = MetricExporter::builder()
            .with_http()
            .with_http_client(ExportClient::new(http, Signal::Metrics))
            .with_endpoint(format!("{endpoint}{}", Signal::Metrics.path()))
            .build()
            .map_err(failed(Signal::Metrics))?;
        let tracer_provider = SdkTracerProvider::builder()
            .with_batch_exporter(spans)
            .with_resource(resource.clone())
            .build();
        let meter_provider = SdkMeterProvider::builder()
            .with_periodic_exporter(metrics)
            .with_resource(resource)
            .build();
        global::set_tracer_provider(tracer_provider.clone());
        global::set_meter_provider(meter_provider.clone());
        Ok(Self {
            tracer_provider,
            meter_provider,
        })
    }

    /// Exports what remains of both signals at once and stops exporting,
    /// giving up at `deadline`. A provider's shutdown blocks the thread
    /// that runs it until its exporter's timeout, which the meter
    /// provider's timeout does not bound (`SdkMeterProvider` 0.33), so each
    /// runs on a thread of its own, which the process leaves behind once the
    /// deadline passes.
    pub(crate) async fn shutdown(self, deadline: tokio::time::Instant) {
        let Self {
            tracer_provider,
            meter_provider,
        } = self;
        let shutdowns = [
            shut_down(Signal::Traces, move || tracer_provider.shutdown()),
            shut_down(Signal::Metrics, move || meter_provider.shutdown()),
        ];
        let ended = tokio::time::timeout_at(deadline, async {
            for (signal, shutdown) in shutdowns {
                // A closed channel is a thread that panicked, which printed
                // why.
                if let Ok(Err(error)) = shutdown.await {
                    log::error(
                        "telemetry shutdown failed",
                        [
                            ("signal", json!(signal.name())),
                            ("error", json!(log::chain(&error))),
                        ],
                    );
                }
            }
        })
        .await;
        if ended.is_err() {
            log::warning("telemetry was not all exported before the process ends", []);
        }
    }
}

/// What a request's handling learns about it: the route it matched, the
/// tenant it acts for, who makes it, and, for a candidate's request, the
/// attempt.
#[derive(Debug, Default)]
pub struct RequestContext {
    route: OnceLock<String>,
    tenant: OnceLock<String>,
    actor: OnceLock<String>,
    attempt: OnceLock<String>,
}

impl RequestContext {
    /// Records the tenant the request acts for.
    pub fn set_tenant(&self, tenant: impl fmt::Display) {
        // A request authenticates once, so the tenant is set at most once.
        let _ = self.tenant.set(tenant.to_string());
    }

    /// Records who makes the request, by the identifier of their credential
    /// or account.
    pub fn set_actor(&self, actor: impl fmt::Display) {
        // A request authenticates once, so the actor is set at most once.
        let _ = self.actor.set(actor.to_string());
    }

    /// Records the attempt a candidate's request acts on.
    pub fn set_attempt(&self, attempt: impl fmt::Display) {
        // A request authenticates once, so the attempt is set at most once.
        let _ = self.attempt.set(attempt.to_string());
    }
}

/// The code of the problem a response states, which a refusal carries among
/// its extensions for `observe` to log.
#[derive(Debug, Clone)]
pub struct RefusalCode(pub serde_json::Value);

/// A signal a binary exports.
#[derive(Debug, Clone, Copy)]
pub enum Signal {
    /// Spans of requests and transactions.
    Traces,
    /// Measurements.
    Metrics,
}

impl Signal {
    /// The signal's name in a log record.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Traces => "traces",
            Self::Metrics => "metrics",
        }
    }

    /// The path of its OTLP/HTTP receiver under the collector's endpoint.
    fn path(self) -> &'static str {
        match self {
            Self::Traces => "/v1/traces",
            Self::Metrics => "/v1/metrics",
        }
    }
}

/// Reads and writes the trace context of requests in the `traceparent` and
/// `tracestate` headers of W3C Trace Context, in this process's requests
/// and in those it sends, through the global propagator of the
/// OpenTelemetry API.
pub(crate) fn propagate_trace_context() {
    global::set_text_map_propagator(TraceContextPropagator::new());
}

/// The headers that carry the current trace context to the receiver of a
/// request, empty when there is none or no [`Process`](crate::Process) has
/// started.
#[must_use]
pub fn trace_headers() -> HeaderMap {
    let mut headers = HeaderMap::new();
    global::get_text_map_propagator(|propagator| {
        propagator.inject(&mut HeaderInjector(&mut headers));
    });
    headers
}

/// Observes a request: a span for it, a child of the trace context its
/// headers carry, its duration in the request histogram, and a log record,
/// which names the span, with its method, route, status, duration, tenant,
/// actor, and attempt, and the [`RefusalCode`] of its response. The route
/// template stands for the path, which may hold a signed grant, a bearer
/// capability.
/// A request dropped before its response, as when its client closes the
/// connection or the grace period of a shutdown ends, is observed when it is
/// dropped, with no status and the error `aborted`.
pub(crate) async fn observe(mut request: Request, next: Next) -> Response {
    let method = method_name(request.method());
    let parent = global::get_text_map_propagator(|propagator| {
        propagator.extract(&HeaderExtractor(request.headers()))
    });
    let context = Arc::new(RequestContext::default());
    request.extensions_mut().insert(Arc::clone(&context));
    let tracer = global::tracer(SCOPE);
    let span = tracer
        .span_builder(span_method(method))
        .with_kind(SpanKind::Server)
        .with_attributes([KeyValue::new("http.request.method", method)])
        .start_with_context(&tracer, &parent);
    let mut observation = Observation {
        started: Instant::now(),
        method,
        context,
        trace: parent.with_span(span),
        status: None,
        refusal: None,
    };
    let response = next
        .run(request)
        .with_context(observation.trace.clone())
        .await;
    observation.status = Some(response.status());
    observation.refusal = response.extensions().get().cloned();
    response
}

/// Records the route a request matched, for `observe`. A request a
/// nested service answers, such as a file of a served directory, matched no
/// route template, and records none.
pub async fn record_route(matched: Option<MatchedPath>, request: Request, next: Next) -> Response {
    if let (Some(matched), Some(context)) =
        (matched, request.extensions().get::<Arc<RequestContext>>())
    {
        // A request matches one route, so the route is set at most once.
        let _ = context.route.set(matched.as_str().to_owned());
    }
    next.run(request).await
}

/// Telemetry that cannot start, which stops the binary from starting.
#[derive(Debug, Error)]
pub enum TelemetryStartError {
    /// The HTTP client of the exporters cannot be built.
    #[error("cannot build the HTTP client of telemetry")]
    HttpClient(#[source] reqwest::Error),
    /// An exporter cannot be built.
    #[error("cannot export {} to {endpoint}", .signal.name())]
    Exporter {
        /// The signal it exports.
        signal: Signal,
        /// The collector it exports to.
        endpoint: String,
        /// The exporter's error.
        #[source]
        error: ExporterBuildError,
    },
}

/// The name of `method` in telemetry and the log: its own for a method that
/// the OpenTelemetry semantic conventions know, and [`OTHER_METHOD`] for any
/// other, as they ask ("Metrics for HTTP", note on `http.request.method`), so
/// that a client that makes methods up adds one series to the metrics.
fn method_name(method: &Method) -> &'static str {
    match *method {
        Method::GET => "GET",
        Method::HEAD => "HEAD",
        Method::POST => "POST",
        Method::PUT => "PUT",
        Method::DELETE => "DELETE",
        Method::CONNECT => "CONNECT",
        Method::OPTIONS => "OPTIONS",
        Method::TRACE => "TRACE",
        Method::PATCH => "PATCH",
        Method::QUERY => "QUERY",
        _ => OTHER_METHOD,
    }
}

/// The method that begins the name of a request's span, `HTTP` for one that
/// is not known (OpenTelemetry semantic conventions, "Semantic conventions
/// for HTTP spans", "Name").
fn span_method(method: &'static str) -> &'static str {
    if method == OTHER_METHOD {
        "HTTP"
    } else {
        method
    }
}

/// Runs `shutdown`, of `signal`'s provider, on a thread of its own, whose
/// result the receiver gives.
fn shut_down(
    signal: Signal,
    shutdown: impl FnOnce() -> OTelSdkResult + Send + 'static,
) -> (Signal, oneshot::Receiver<OTelSdkResult>) {
    let (sender, receiver) = oneshot::channel();
    std::thread::spawn(move || {
        // A receiver gone has given up waiting at the deadline.
        let _ = sender.send(shutdown());
    });
    (signal, receiver)
}

/// The HTTP client the exporters share, with a connect timeout and a total
/// timeout. The SDK's batch processors export from threads of their own,
/// so it is a blocking client, which is built off the async runtime it
/// would otherwise block.
fn export_client() -> Result<reqwest::blocking::Client, TelemetryStartError> {
    std::thread::spawn(|| {
        reqwest::blocking::Client::builder()
            .connect_timeout(EXPORT_CONNECT_TIMEOUT)
            .timeout(EXPORT_REQUEST_TIMEOUT)
            .build()
    })
    .join()
    .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
    .map_err(TelemetryStartError::HttpClient)
}

/// Sends the exports of one signal, and logs the first of a row that fails
/// and the first that the collector takes after it, neither of which the SDK
/// tells.
#[derive(Debug)]
struct ExportClient {
    http: reqwest::blocking::Client,
    signal: Signal,
    /// Whether the export before this one failed.
    failing: AtomicBool,
}

impl ExportClient {
    /// A client that sends the exports of `signal` through `http`.
    fn new(http: reqwest::blocking::Client, signal: Signal) -> Self {
        Self {
            http,
            signal,
            failing: AtomicBool::new(false),
        }
    }

    /// Logs that an export failed, for the reason `failure`, or, without
    /// one, that the collector took it, unless the one before ended alike.
    fn log(&self, failure: Option<String>) {
        if self.failing.swap(failure.is_some(), Ordering::Relaxed) == failure.is_some() {
            return;
        }
        let signal = ("signal", json!(self.signal.name()));
        match failure {
            Some(error) => log::error(
                "telemetry cannot be exported",
                [signal, ("error", json!(error))],
            ),
            None => log::info("telemetry is exported again", [signal]),
        }
    }
}

impl HttpClient for ExportClient {
    // The signature is the one that `async_trait` writes for the trait's.
    fn send_bytes<'client, 'sending>(
        &'client self,
        request: Request<Bytes>,
    ) -> Pin<Box<dyn Future<Output = Result<Response<Bytes>, HttpError>> + Send + 'sending>>
    where
        'client: 'sending,
        Self: 'sending,
    {
        Box::pin(async move {
            let address = request.uri().to_string();
            let sent = self.http.send_bytes(request).await;
            self.log(match &sent {
                Ok(answer) if answer.status().is_success() => None,
                Ok(answer) => Some(format!("{address} answered {}", answer.status())),
                Err(error) => Some(log::chain(error.as_ref())),
            });
            sent
        })
    }
}

/// A request being observed, which records it when dropped: once its
/// response is produced, or when it is dropped before one.
struct Observation {
    started: Instant,
    method: &'static str,
    context: Arc<RequestContext>,
    trace: Context,
    /// The response's status, once it is produced.
    status: Option<StatusCode>,
    /// The code of the problem the response states, if it is a refusal.
    refusal: Option<RefusalCode>,
}

impl Drop for Observation {
    fn drop(&mut self) {
        let duration = self.started.elapsed();
        let span = self.trace.span();
        let mut attributes = vec![
            KeyValue::new("http.request.method", self.method),
            // Every binary serves HTTP alone; a proxy in front of it ends TLS.
            KeyValue::new("url.scheme", "http"),
        ];
        match self.status {
            Some(status) => attributes.push(KeyValue::new(
                "http.response.status_code",
                i64::from(status.as_u16()),
            )),
            // A request that ends before its status is sent has an error
            // type of the instrumentation's own (OpenTelemetry semantic
            // conventions, "Metrics for HTTP", note on `error.type`).
            None => attributes.push(KeyValue::new("error.type", ABORTED)),
        }
        if let Some(route) = self.context.route.get() {
            span.update_name(format!("{} {route}", span_method(self.method)));
            attributes.push(KeyValue::new("http.route", route.clone()));
        }
        span.set_attributes(attributes.clone());
        if let Some(tenant) = self.context.tenant.get() {
            span.set_attribute(KeyValue::new("provatia.tenant", tenant.clone()));
        }
        if let Some(attempt) = self.context.attempt.get() {
            span.set_attribute(KeyValue::new("provatia.attempt", attempt.clone()));
        }
        match self.status {
            Some(status) if status.is_server_error() => {
                span.set_status(Status::error(status.to_string()));
            }
            Some(_) => {}
            None => span.set_status(Status::error(ABORTED)),
        }
        span.end();
        REQUEST_DURATION.record(duration.as_secs_f64(), &attributes);

        let mut fields = vec![
            ("method", json!(self.method)),
            ("route", json!(self.context.route.get())),
        ];
        match self.status {
            Some(status) => fields.push(("status", json!(status.as_u16()))),
            None => fields.push(("error", json!(ABORTED))),
        }
        fields.push((
            "duration_milliseconds",
            json!(duration.as_secs_f64() * 1000.0),
        ));
        if let Some(RefusalCode(code)) = self.refusal.take() {
            fields.push(("code", code));
        }
        for (name, identifier) in [
            ("tenant", &self.context.tenant),
            ("actor", &self.context.actor),
            ("attempt", &self.context.attempt),
        ] {
            if let Some(identifier) = identifier.get() {
                fields.push((name, json!(identifier)));
            }
        }
        let _attached = self.trace.clone().attach();
        log::info("request", fields);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use axum::Router;
    use axum::body::Body;
    use axum::middleware;
    use axum::routing::{any, get};
    use serde_json::Value;
    use tower::ServiceExt;

    /// A `traceparent` of W3C Trace Context, section 3.2: version 00, a
    /// trace identifier, a parent identifier, and the sampled flag.
    const TRACEPARENT: &str = "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01";

    #[tokio::test]
    async fn a_request_is_handled_in_the_trace_its_traceparent_names_and_passes_it_on() {
        propagate_trace_context();
        let handler = || async {
            let trace = Context::current().span().span_context().trace_id();
            let sent = trace_headers();
            let traceparent = sent
                .get("traceparent")
                .and_then(|value| value.to_str().ok())
                .unwrap_or_default()
                .to_owned();
            format!("{trace} {traceparent}")
        };
        let router = Router::new()
            .route("/items/{item}", get(handler))
            .route_layer(middleware::from_fn(record_route))
            .layer(middleware::from_fn(observe));
        let request = Request::get("/items/1")
            .header("traceparent", TRACEPARENT)
            .body(Body::empty())
            .expect("a request");
        let response = router.oneshot(request).await.expect("a response");
        let body = axum::body::to_bytes(response.into_body(), 1024)
            .await
            .expect("a body");
        let body = String::from_utf8(body.to_vec()).expect("text");
        let (trace, traceparent) = body.split_once(' ').expect("two values");
        assert_eq!(trace, "4bf92f3577b34da6a3ce929d0e0e4736");
        assert!(
            traceparent.starts_with("00-4bf92f3577b34da6a3ce929d0e0e4736-"),
            "{traceparent}"
        );
    }

    #[tokio::test]
    async fn a_method_a_client_makes_up_is_observed_as_every_other() {
        let records = log::capture::start();
        let router = Router::new()
            .route("/made-up-method", any(|| async {}))
            .route_layer(middleware::from_fn(record_route))
            .layer(middleware::from_fn(observe));
        let request = Request::builder()
            .method("BREW")
            .uri("/made-up-method")
            .body(Body::empty())
            .expect("a request");
        router.oneshot(request).await.expect("a response");
        let kept = records.kept.lock().expect("the records are read");
        let observed: Vec<&Value> = kept
            .iter()
            .filter(|record| record["route"] == "/made-up-method")
            .map(|record| &record["method"])
            .collect();
        assert_eq!(observed, ["_OTHER"]);
        assert_eq!(span_method(OTHER_METHOD), "HTTP");
    }

    #[tokio::test]
    async fn a_request_a_nested_service_answers_is_passed_on_without_a_route() {
        let files = tower::service_fn(|_: Request| async {
            Ok::<_, std::convert::Infallible>(Response::new(Body::from("a file")))
        });
        let router = Router::new()
            .route("/items/{item}", get(|| async { "an item" }))
            .nest_service("/files", files)
            .route_layer(middleware::from_fn(record_route))
            .layer(middleware::from_fn(observe));
        let request = Request::get("/files/player.js")
            .body(Body::empty())
            .expect("a request");
        let response = router.oneshot(request).await.expect("a response");
        assert_eq!(response.status(), StatusCode::OK);
    }
}
