//! A proxy in front of the kernel that records every request a service
//! under test sends it.

use std::collections::HashMap;
use std::fmt;
use std::future;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use axum::Router;
use axum::body::{Body, Bytes, to_bytes};
use axum::extract::{Request, State};
use axum::http::header::{AUTHORIZATION, CONTENT_TYPE, ETAG, RETRY_AFTER};
use axum::http::{HeaderName, HeaderValue, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use provatia_service_testing::{LocalServer, http_client_builder};
use reqwest::{Method, Url};
use serde_json::Value;
use tokio::sync::Semaphore;

use crate::kernel_url;

/// The headers of a request that the proxy passes on, besides its
/// method, path, query, and body.
const FORWARDED_HEADERS: [&str; 4] = [
    "authorization",
    "content-type",
    "idempotency-key",
    "if-match",
];

/// The headers of the kernel's answer that the proxy passes on, besides its
/// status and body: those a client of the kernel reads.
const ANSWER_HEADERS: [HeaderName; 3] = [CONTENT_TYPE, ETAG, RETRY_AFTER];

/// The largest request body the proxy passes on, in bytes: a content
/// package's bound, 128 MiB, the largest body a service sends the kernel.
const MAX_BODY_BYTES: usize = 128 * 1024 * 1024;

/// A request that reached the proxy. Its `Debug` leaves out the credential
/// and the body, so that a failed check prints neither.
#[derive(Clone)]
pub struct Recorded {
    /// The method.
    pub method: Method,
    /// The path.
    pub path: String,
    /// The query, if any.
    pub query: Option<String>,
    /// The `Authorization` header, if any.
    pub authorization: Option<String>,
    /// The media type of the body, from `Content-Type`, if given.
    pub media_type: Option<String>,
    /// The W3C Trace Context the request carries, its `traceparent`, if
    /// any.
    pub traceparent: Option<String>,
    /// The body.
    pub body: Bytes,
}

impl fmt::Debug for Recorded {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Recorded")
            .field("method", &self.method)
            .field("path", &self.path)
            .field("query", &self.query)
            .field("media_type", &self.media_type)
            .field("traceparent", &self.traceparent)
            .field("body_bytes", &self.body.len())
            .finish_non_exhaustive()
    }
}

/// A request the proxy holds back until the test lets it go on, as one that
/// another request overtakes, or refuses it.
#[derive(Debug, Clone)]
pub struct Held {
    arrived: Arc<Semaphore>,
    released: Arc<Semaphore>,
    refusal: Arc<Mutex<Option<Refusal>>>,
}

impl Held {
    /// Returns once the request has arrived at the proxy.
    ///
    /// # Panics
    ///
    /// Panics if the proxy has stopped.
    pub async fn arrived(&self) {
        self.arrived
            .acquire()
            .await
            .expect("the proxy is served")
            .forget();
    }

    /// Passes the request on.
    pub fn release(&self) {
        self.released.add_permits(1);
    }

    /// Answers the request in the kernel's place, and each one of the same
    /// path and query after it, with `problem`, a problem document whose
    /// `status` is the answer's.
    ///
    /// # Panics
    ///
    /// Panics if `problem` lacks what the kernel's client reads.
    pub fn refuse(&self, problem: Value) {
        self.answer(Refusal {
            problem: Some(problem),
            each: true,
        });
    }

    /// Answers the request in the kernel's place with `problem`, and passes
    /// each one after it on, as a kernel busy for a moment does.
    ///
    /// # Panics
    ///
    /// Panics if `problem` lacks what the kernel's client reads.
    pub fn refuse_once(&self, problem: Value) {
        self.answer(Refusal {
            problem: Some(problem),
            each: false,
        });
    }

    /// Answers the request 502, without a problem document, as a proxy that
    /// lost its connection to the kernel, and passes each one after it on.
    pub fn lose(&self) {
        self.answer(Refusal {
            problem: None,
            each: false,
        });
    }

    /// Lets the request go on to `refusal`.
    fn answer(&self, refusal: Refusal) {
        // Without them, the client takes the answer for a failure of the
        // kernel, and the test shows what follows one in place of a refusal.
        if let Some(problem) = &refusal.problem {
            for member in ["code", "detail"] {
                assert!(problem[member].is_string(), "no `{member}`: {problem}");
            }
        }
        *self.refusal.lock().unwrap_or_else(PoisonError::into_inner) = Some(refusal);
        self.release();
    }

    /// How the test refused the request; `None` once the test has let it
    /// go on.
    async fn refused(&self) -> Option<Refusal> {
        self.arrived.add_permits(1);
        // The next of those held together goes on with this one.
        drop(
            self.released
                .acquire()
                .await
                .expect("the test lets it go on"),
        );
        self.refusal
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    }
}

/// A proxy in front of the kernel `PROVATIA_URL` names, served on a local
/// port until dropped, that records each request it passes on.
#[derive(Debug)]
pub struct RecordingProxy {
    server: LocalServer,
    recorded: Arc<Mutex<Vec<Recorded>>>,
    stop: Arc<Mutex<Option<Stop>>>,
    hold: Arc<Mutex<Option<Hold>>>,
}

impl RecordingProxy {
    /// Serves the proxy.
    ///
    /// # Panics
    ///
    /// Panics if no local port can be served.
    pub async fn start() -> Self {
        let recorded = Arc::new(Mutex::new(Vec::new()));
        let stop = Arc::new(Mutex::new(None));
        let hold = Arc::new(Mutex::new(None));
        let proxy = Proxy {
            kernel: kernel_url(),
            // Longer than a waiting read of the event log, which a service
            // gives up on first.
            http: http_client_builder()
                .timeout(Duration::from_secs(90))
                .build()
                .expect("the HTTP client builds"),
            recorded: Arc::clone(&recorded),
            stop: Arc::clone(&stop),
            hold: Arc::clone(&hold),
            refused: Arc::new(Mutex::new(HashMap::new())),
        };
        let app = Router::new().fallback(forward).with_state(proxy);
        let server = LocalServer::start(future::ready(app)).await;
        Self {
            server,
            recorded,
            stop,
            hold,
        }
    }

    /// Passes on the next `count` requests whose path ends in `path_end`,
    /// and after them no request, as a kernel that stops: each is answered
    /// 502, without a problem document, as by a proxy whose kernel is gone.
    pub fn stop_after(&self, path_end: &str, count: usize) {
        *self.stop.lock().unwrap_or_else(PoisonError::into_inner) = Some(Stop {
            path_end: path_end.to_owned(),
            left: count,
        });
    }

    /// Passes every request on again, as a kernel that is reachable again
    /// after a stop.
    pub fn restart(&self) {
        *self.stop.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }

    /// Holds back the next request whose path ends in `path_end`.
    #[must_use]
    pub fn hold(&self, path_end: &str) -> Held {
        self.hold_back((false, false), path_end, false)
    }

    /// Holds back the next change whose path ends in `path_end`.
    #[must_use]
    pub fn hold_change(&self, path_end: &str) -> Held {
        self.hold_back((true, false), path_end, false)
    }

    /// Holds back every change from now on whose path ends in `path_end`, as
    /// far as the client sends them at once, until the test lets all go on.
    #[must_use]
    pub fn hold_each_change(&self, path_end: &str) -> Held {
        self.hold_back((true, true), path_end, false)
    }

    /// Holds back the kernel's answer to the next change whose path ends in
    /// `path_end`, as one that a later event of the kernel overtakes.
    #[must_use]
    pub fn hold_answer(&self, path_end: &str) -> Held {
        self.hold_back((true, false), path_end, true)
    }

    /// Holds back the kernel's answer to the next read whose path ends in
    /// `path_end`, as one that a change overtakes.
    #[must_use]
    pub fn hold_read(&self, path_end: &str) -> Held {
        self.hold_back((false, false), path_end, true)
    }

    /// The proxy's base URL, which the service under test takes for the
    /// kernel's.
    #[must_use]
    pub fn url(&self) -> &Url {
        self.server.url()
    }

    /// Each request passed on so far, in the order it arrived.
    #[must_use]
    pub fn recorded(&self) -> Vec<Recorded> {
        self.recorded
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Holds back the next request, or only one that `changes` something,
    /// whose path ends in `path_end`, or, once it is `answered`, its answer.
    fn hold_back(&self, (changes, each): (bool, bool), path_end: &str, answered: bool) -> Held {
        let held = Held {
            arrived: Arc::new(Semaphore::new(0)),
            released: Arc::new(Semaphore::new(0)),
            refusal: Arc::new(Mutex::new(None)),
        };
        *self.hold.lock().unwrap_or_else(PoisonError::into_inner) = Some(Hold {
            changes,
            each,
            path_end: path_end.to_owned(),
            held: held.clone(),
            answered,
        });
        held
    }
}

/// What the proxy shares between requests.
#[derive(Clone)]
struct Proxy {
    kernel: Url,
    http: reqwest::Client,
    recorded: Arc<Mutex<Vec<Recorded>>>,
    stop: Arc<Mutex<Option<Stop>>>,
    hold: Arc<Mutex<Option<Hold>>>,
    /// The problem that answers each path and query the test has refused.
    refused: Arc<Mutex<HashMap<Uri, Option<Value>>>>,
}

/// The request the proxy holds back.
#[derive(Debug)]
struct Hold {
    /// Whether only a request that changes something is held, and no `GET`.
    changes: bool,
    /// Whether each request is held, and not the next alone.
    each: bool,
    path_end: String,
    held: Held,
    /// Whether the kernel answers it first, and its answer is held back.
    answered: bool,
}

/// The answer the test gave a request it held back in the kernel's place.
#[derive(Debug)]
struct Refusal {
    /// A problem document, whose `status` is the answer's, or `None` for the
    /// 502 of a proxy that gives none.
    problem: Option<Value>,
    /// Whether the requests of the same path and query after it are
    /// answered so too, or passed on.
    each: bool,
}

/// The answer that `problem`, a problem document, makes, or the 502 of a
/// proxy that gives none. A 503 carries `Retry-After: 1`, the wait the kernel
/// asks for after each 503 but one for a turn (`specs/services/api-conventions`
/// "Wait after a 503").
fn refusal(problem: Option<&Value>) -> Response {
    let Some(problem) = problem else {
        return StatusCode::BAD_GATEWAY.into_response();
    };
    let status = problem["status"]
        .as_u64()
        .and_then(|status| u16::try_from(status).ok())
        .and_then(|status| StatusCode::from_u16(status).ok())
        .expect("a problem has a status of HTTP");
    let media_type = [(CONTENT_TYPE, "application/problem+json")];
    let mut response = (status, media_type, problem.to_string()).into_response();
    if status == StatusCode::SERVICE_UNAVAILABLE {
        response
            .headers_mut()
            .insert(RETRY_AFTER, HeaderValue::from_static("1"));
    }
    response
}

/// When the proxy stops passing requests on.
#[derive(Debug)]
struct Stop {
    /// The end of the path of the requests counted.
    path_end: String,
    /// How many of them it passes on before it stops.
    left: usize,
}

impl Proxy {
    /// Whether a request to `path` is passed on: until the requests a stop
    /// counts have been, and then none.
    fn passes(&self, path: &str) -> bool {
        let mut stop = self.stop.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(stop) = stop.as_mut() else {
            return true;
        };
        if stop.left > 0 && path.ends_with(&stop.path_end) {
            stop.left -= 1;
            return true;
        }
        stop.left > 0
    }

    /// The hold of the request of `method` to `path`, if it is the one held
    /// back, before the kernel has it or once it is `answered`.
    fn held(&self, method: &Method, path: &str, answered: bool) -> Option<Held> {
        let mut current = self.hold.lock().unwrap_or_else(PoisonError::into_inner);
        let of = current.as_ref().filter(|hold| {
            hold.answered == answered
                && path.ends_with(&hold.path_end)
                && !(hold.changes && method == Method::GET)
        })?;
        let (held, each) = (of.held.clone(), of.each);
        if !each {
            *current = None;
        }
        Some(held)
    }
}

/// Passes `request` to the kernel, records it, and returns the kernel's
/// answer, or answers itself: 502 once the proxy has stopped, and what the
/// test has refused with its problem.
async fn forward(State(proxy): State<Proxy>, request: Request) -> Response {
    if !proxy.passes(request.uri().path()) {
        return refusal(None);
    }
    if let Some(held) = proxy.held(request.method(), request.uri().path(), false)
        && let Some(Refusal { problem, each }) = held.refused().await
    {
        if !each {
            return refusal(problem.as_ref());
        }
        proxy
            .refused
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(request.uri().clone(), problem);
    }
    if let Some(problem) = proxy
        .refused
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(request.uri())
    {
        return refusal(problem.as_ref());
    }
    let (parts, body) = request.into_parts();
    let body = to_bytes(body, MAX_BODY_BYTES)
        .await
        .expect("a request body within the limit");
    proxy
        .recorded
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push(Recorded {
            method: parts.method.clone(),
            path: parts.uri.path().to_owned(),
            query: parts.uri.query().map(str::to_owned),
            authorization: parts
                .headers
                .get(AUTHORIZATION)
                .and_then(|value| value.to_str().ok())
                .map(str::to_owned),
            media_type: parts
                .headers
                .get(CONTENT_TYPE)
                .and_then(|value| value.to_str().ok())
                .and_then(|value| value.split(';').next())
                .map(|media_type| media_type.trim().to_owned()),
            traceparent: parts
                .headers
                .get("traceparent")
                .and_then(|value| value.to_str().ok())
                .map(str::to_owned),
            body: body.clone(),
        });
    let target = proxy
        .kernel
        .join(
            parts
                .uri
                .path_and_query()
                .map_or("/", |path| path.as_str())
                .trim_start_matches('/'),
        )
        .expect("a path on the kernel");
    let mut forwarded = proxy.http.request(parts.method.clone(), target).body(body);
    for name in FORWARDED_HEADERS {
        if let Some(value) = parts.headers.get(name) {
            forwarded = forwarded.header(name, value);
        }
    }
    let answer = passed_on(forwarded.send().await.expect("the kernel's answer")).await;
    match proxy.held(&parts.method, parts.uri.path(), true) {
        Some(held) => held
            .refused()
            .await
            .map_or(answer, |given| refusal(given.problem.as_ref())),
        None => answer,
    }
}

/// `answer`, the kernel's, as the proxy passes it on: its status, its body,
/// and its [`ANSWER_HEADERS`].
async fn passed_on(answer: reqwest::Response) -> Response {
    let status = answer.status();
    let headers: Vec<(HeaderName, HeaderValue)> = ANSWER_HEADERS
        .iter()
        .filter_map(|name| Some((name.clone(), answer.headers().get(name)?.clone())))
        .collect();
    let bytes = answer.bytes().await.expect("the kernel's body");
    let mut response = (status, Body::from(bytes)).into_response();
    response.headers_mut().extend(headers);
    response
}

// The proxy's answers are tested without a kernel, which this crate's own
// tests run without.
#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_503_in_the_kernels_place_asks_for_a_wait_of_1_second() {
        let refused = refusal(Some(&json!({
            "type": "about:blank", "title": "Service Unavailable", "status": 503,
            "code": "temporarily_unavailable", "detail": "the database was unavailable",
        })));
        assert_eq!(refused.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(refused.headers()[RETRY_AFTER], "1");
        let failed = refusal(Some(&json!({
            "type": "about:blank", "title": "Internal Server Error", "status": 500,
            "code": "internal_error", "detail": "the kernel failed",
        })));
        assert_eq!(failed.headers().get(RETRY_AFTER), None);
    }

    #[tokio::test]
    async fn the_kernels_answer_is_passed_on_with_the_wait_it_asks_for() {
        let answer = axum::http::Response::builder()
            .status(StatusCode::SERVICE_UNAVAILABLE)
            .header(CONTENT_TYPE, "application/problem+json")
            .header(RETRY_AFTER, "10")
            .header(ETAG, "\"read\"")
            .header("x-other", "left out")
            .body("{}")
            .expect("an answer");
        let passed = passed_on(reqwest::Response::from(answer)).await;
        assert_eq!(passed.status(), StatusCode::SERVICE_UNAVAILABLE);
        let headers: Vec<(&str, &str)> = passed
            .headers()
            .iter()
            .map(|(name, value)| (name.as_str(), value.to_str().expect("a text value")))
            .collect();
        assert_eq!(
            headers,
            [
                ("content-type", "application/problem+json"),
                ("etag", "\"read\""),
                ("retry-after", "10"),
            ]
        );
    }
}
