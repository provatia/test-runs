//! A stand-in for the kernel that serves the completed attempt of whoever
//! launches, a result, its delivery, and its test's description, and an event
//! log, and keeps what was read of it.

use std::future;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use axum::extract::{Path, Query};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use provatia_lti_tool_testing::served_delivery;
use provatia_service_testing::LocalServer;
use reqwest::Url;
use serde_json::{Value, json};

/// An API credential of the tenant of [`UNUSED_CREDENTIAL`] that the
/// stand-in kernels refuse, as the kernel refuses a revoked one.
pub(crate) const REFUSED_CREDENTIAL: &str = "pvk_ten_01m92pkxq2ebc9va3d6mefk9v4_1111111111111111111111111111111111111111111111111111111111111111";

/// The attempt that whoever launches has completed on a stand-in kernel.
const COMPLETED_ATTEMPT: &str = "att_01m92r2d5sfrz8wn4bqvt3h6xk";

/// A read of a stand-in kernel's event log.
pub(crate) struct EventRead {
    /// Whether the read carried [`REFUSED_CREDENTIAL`], and was refused.
    pub(crate) refused: bool,
    /// The read's `types` parameter.
    pub(crate) types: String,
}

/// The reads of a stand-in kernel's event log, in the order they came.
pub(crate) type EventReads = Arc<Mutex<Vec<EventRead>>>;

/// A stand-in kernel, which serves until it is dropped.
pub(crate) struct StandInKernel {
    server: LocalServer,
    /// The reads of its event log.
    pub(crate) event_reads: EventReads,
    /// What its other requests read, `result`, `attempt`, `delivery`, or
    /// `description`, in the order they came.
    reads: Arc<Mutex<Vec<&'static str>>>,
}

impl StandInKernel {
    /// The kernel's base URL.
    pub(crate) fn url(&self) -> &Url {
        self.server.url()
    }

    /// How many requests read `what`.
    pub(crate) fn count(&self, what: &str) -> usize {
        self.reads
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .filter(|read| **read == what)
            .count()
    }
}

/// A stand-in kernel whose final result of any attempt has the score
/// `given` of a test declaring the maximum `maximum`, or that answers the
/// result with `result_status` when it is not 200. Its event log holds
/// nothing, and a read of it waits its whole wait.
pub(crate) async fn kernel(result_status: StatusCode, given: f64, maximum: f64) -> StandInKernel {
    kernel_with_status(result_status, "final", given, maximum, Vec::new()).await
}

/// A stand-in kernel as [`kernel`] gives, whose result is in the status
/// `status` of the API, and whose event log holds `logged`: a read from
/// the log's beginning returns them, and a read after them waits its whole
/// wait. A read with [`REFUSED_CREDENTIAL`] is answered 401.
pub(crate) async fn kernel_with_status(
    result_status: StatusCode,
    status: &'static str,
    given: f64,
    maximum: f64,
    logged: Vec<Value>,
) -> StandInKernel {
    let result_status = ResultStatus::new(Mutex::new(result_status));
    kernel_answering(result_status, status, given, maximum, logged).await
}

/// The status a stand-in kernel answers a result with, which a test may
/// change while the kernel serves. While it is 403, the tenant is suspended,
/// and a read of the event log is refused too.
pub(crate) type ResultStatus = Arc<Mutex<StatusCode>>;

/// A stand-in kernel as [`kernel_with_status`] gives, that answers the
/// result with the status `result_status` holds when the result is read.
pub(crate) async fn kernel_answering(
    result_status: ResultStatus,
    status: &'static str,
    given: f64,
    maximum: f64,
    logged: Vec<Value>,
) -> StandInKernel {
    let reads = Arc::new(Mutex::new(Vec::new()));
    let read = |what: &'static str| {
        let reads = Arc::clone(&reads);
        move || {
            reads
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(what);
        }
    };
    let (read_result, read_attempt) = (read("result"), read("attempt"));
    let (read_delivery, read_description) = (read("delivery"), read("description"));
    let events_status = Arc::clone(&result_status);
    let result = move |Path(attempt): Path<String>| async move {
        read_result();
        let result_status = *result_status.lock().unwrap_or_else(PoisonError::into_inner);
        if result_status != StatusCode::OK {
            return problem(result_status);
        }
        Json(served_result(&attempt, status, given)).into_response()
    };
    let attempt = move || async move {
        read_attempt();
        problem(StatusCode::NOT_FOUND)
    };
    let delivery = move |Path(delivery): Path<String>| async move {
        read_delivery();
        Json(served_delivery(&delivery))
    };
    let description = move || async move {
        read_description();
        Json(served_description(maximum))
    };
    let event_reads = EventReads::default();
    let logged_reads = Arc::clone(&event_reads);
    let events = move |headers: HeaderMap, Query(query): Query<Vec<(String, String)>>| async move {
        let parameter = |name: &str| {
            query
                .iter()
                .find(|(parameter, _)| parameter == name)
                .map(|(_, value)| value.clone())
        };
        let refused = headers
            .get(header::AUTHORIZATION)
            .is_some_and(|value| *value == format!("Bearer {REFUSED_CREDENTIAL}"));
        logged_reads
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(EventRead {
                refused,
                types: parameter("types").unwrap_or_default(),
            });
        if refused {
            return problem(StatusCode::UNAUTHORIZED);
        }
        if *events_status.lock().unwrap_or_else(PoisonError::into_inner) == StatusCode::FORBIDDEN {
            return problem(StatusCode::FORBIDDEN);
        }
        let after = parameter("after");
        if after.is_none() && !logged.is_empty() {
            return Json(json!({ "data": logged, "position": "1" })).into_response();
        }
        let wait = parameter("wait")
            .and_then(|seconds| seconds.parse().ok())
            .unwrap_or(0);
        tokio::time::sleep(Duration::from_secs(wait)).await;
        let position = after.unwrap_or_else(|| "0".to_owned());
        Json(json!({ "data": [], "position": position })).into_response()
    };
    let attempts = async || {
        let attempt = json!({
            "id": COMPLETED_ATTEMPT,
            "candidate": "candidate-7f3a",
            "state": "completed",
            "created_at": "2026-12-07T09:00:00Z",
            "items_presented": 1,
            "items_responded": 1,
            "remaining_times": [],
        });
        Json(json!({ "data": [attempt] }))
    };
    let app = Router::new()
        .route("/v1/deliveries/{delivery}/attempts", get(attempts))
        .route("/v1/attempts/{attempt}/result", get(result))
        .route("/v1/attempts/{attempt}", get(attempt))
        .route("/v1/deliveries/{delivery}", get(delivery))
        .route(
            "/v1/content/{test}/versions/{version}/description",
            get(description),
        )
        .route("/v1/events", get(events));
    StandInKernel {
        server: LocalServer::start(future::ready(app)).await,
        event_reads,
        reads,
    }
}

/// The result of `attempt` in the status `status`, whose score is `given`, as
/// the kernel serves it that came to the attempt's end 20 minutes late.
pub(crate) fn served_result(attempt: &str, status: &str, given: f64) -> Value {
    json!({
        "attempt": attempt,
        "delivery": "dlv_01m92q79rwft48nwwxbdjt2j29",
        "candidate": "candidate-7f3a",
        "scored_test_version": 1,
        "status": status,
        "revision": 1,
        "reason": "completion",
        "revised_at": "2026-12-07T10:00:00Z",
        "completed_at": "2026-12-07T09:40:00Z",
        "test_outcomes": { "SCORE": { "base": { "float": given } } },
        "items": [],
    })
}

/// The description of a test that declares the maximum `maximum` for
/// `SCORE`, as the kernel serves it.
pub(crate) fn served_description(maximum: f64) -> Value {
    json!({
        "kind": "test",
        "qti_identifier": "planets",
        "title": "Planets",
        "root": "rot_01m92px12qfcma3avvey6jgs5a",
        "path": "test.xml",
        "interactions": ["qti-choice-interaction"],
        "context_variables": [],
        "features": [],
        "items": [], "vendor_extensions": [], "plays_sound": false,
        "outcomes": [{ "identifier": "SCORE", "cardinality": "single", "base_type": "float", "maximum": maximum }],
        "adaptive_sections": [],
    })
}

/// A problem details document of `status`.
pub(crate) fn problem(status: StatusCode) -> Response {
    let code = match status {
        StatusCode::NOT_FOUND => "not_found",
        StatusCode::UNAUTHORIZED => "unauthenticated",
        StatusCode::FORBIDDEN => "tenant_suspended",
        _ => "internal_error",
    };
    (
        status,
        [("content-type", "application/problem+json")],
        json!({ "type": "about:blank", "title": "Refused", "status": status.as_u16(), "code": code, "detail": "a stand-in" })
            .to_string(),
    )
        .into_response()
}
