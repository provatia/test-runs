//! Requests a kernel answers with 503 Service Unavailable, sent again by a
//! client whose HTTP client repeats them.

use std::future;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use axum::Router;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use provatia_kernel_client::{
    AttemptId, CandidateId, Client, EarlierTokens, HttpClient, RequestError, StartAttempt,
};
use provatia_service_testing::LocalServer;

use crate::support::{DELIVERY, client_through, delivery};

/// The kernel's answer of an overloaded instance.
const BUSY: &str = r#"{ "type": "about:blank", "title": "Service Unavailable", "status": 503,
    "code": "temporarily_unavailable", "detail": "the database did not answer in time" }"#;

/// An attempt started, as the kernel answers it.
const STARTED: &str = r#"{ "attempt": { "id": "att_01m92qk88xekcvsskd1yrmwf1d", "candidate": "candidate-7f3a", "state": "in_progress", "created_at": "2026-12-05T09:12:08.733905Z", "items_presented": 0, "items_responded": 0, "remaining_times": [] },
    "candidate_session_token": { "token": "<candidate session token>" } }"#;

/// A kernel that answers its first `busy` requests with 503 and
/// `Retry-After: retry_after`, and the others with `answer`, and the times
/// it received each.
struct Busy {
    server: LocalServer,
    received: Arc<Mutex<Vec<Instant>>>,
}

impl Busy {
    async fn start(busy: usize, retry_after: &'static str, answer: &'static str) -> Self {
        let received = Arc::new(Mutex::new(Vec::new()));
        let receiving = Arc::clone(&received);
        let respond = move || {
            let received = Arc::clone(&receiving);
            async move {
                let mut received = received.lock().unwrap_or_else(PoisonError::into_inner);
                received.push(Instant::now());
                if received.len() <= busy {
                    answered(StatusCode::SERVICE_UNAVAILABLE, retry_after, BUSY)
                } else {
                    answered(StatusCode::OK, "", answer)
                }
            }
        };
        let app = Router::new()
            .route("/v1/deliveries/{delivery}", get(respond.clone()))
            .route("/v1/deliveries/{delivery}/attempts", post(respond.clone()))
            .route(
                "/v1/attempts/{attempt}/candidate-session-tokens",
                post(respond),
            );
        Self {
            server: LocalServer::start(future::ready(app)).await,
            received,
        }
    }

    /// A client of the kernel, through an HTTP client that repeats or not.
    fn client(&self, http: HttpClient) -> Client {
        client_through(http, self.server.url().clone())
    }

    /// The pauses between the requests received.
    fn pauses(&self) -> Vec<Duration> {
        let received = self.received.lock().unwrap_or_else(PoisonError::into_inner);
        received
            .windows(2)
            .map(|pair| pair[1].duration_since(pair[0]))
            .collect()
    }
}

/// An answer with `status`, `Retry-After: retry_after` unless it is empty,
/// and the JSON `body`.
fn answered(status: StatusCode, retry_after: &str, body: &'static str) -> Response {
    let media_type = if status.is_success() {
        "application/json"
    } else {
        "application/problem+json"
    };
    let mut response = (status, [(header::CONTENT_TYPE, media_type)], body).into_response();
    if !retry_after.is_empty() {
        response.headers_mut().insert(
            header::RETRY_AFTER,
            retry_after.parse().expect("a header value"),
        );
    }
    response
}

fn start() -> StartAttempt<'static> {
    static CANDIDATE: std::sync::LazyLock<CandidateId> =
        std::sync::LazyLock::new(|| CandidateId::from("candidate-7f3a".to_owned()));
    StartAttempt::of(&CANDIDATE)
}

/// platform/api-conventions#Time the kernel asks to wait
#[tokio::test]
async fn a_start_answered_with_503_is_sent_again_after_retry_after_and_a_pause() {
    let kernel = Busy::start(1, "1", STARTED).await;
    let started = kernel
        .client(HttpClient::new().repeating())
        .start_attempt(&delivery(), &start())
        .await
        .expect("the start is sent again and answered");
    assert_eq!(
        started.attempt.id.as_str(),
        "att_01m92qk88xekcvsskd1yrmwf1d"
    );
    let pauses = kernel.pauses();
    assert_eq!(pauses.len(), 1, "{pauses:?}");
    assert!(
        pauses[0] > Duration::from_millis(1500) && pauses[0] < Duration::from_millis(2500),
        "{pauses:?}"
    );
}

#[tokio::test]
async fn a_read_answered_with_503_without_retry_after_is_sent_again_after_pauses_that_double() {
    let kernel = Busy::start(3, "", DELIVERY).await;
    kernel
        .client(HttpClient::new().repeating())
        .get_delivery(&delivery())
        .await
        .expect("the read is sent again and answered");
    let pauses = kernel.pauses();
    let ceilings = [1000, 2000, 4000].map(Duration::from_millis);
    assert_eq!(pauses.len(), ceilings.len(), "{pauses:?}");
    for (pause, ceiling) in pauses.iter().zip(ceilings) {
        assert!(
            *pause > ceiling / 2 && *pause < ceiling + Duration::from_millis(500),
            "{pauses:?}"
        );
    }
}

/// platform/api-conventions#Kernel busy past the time of a request
#[tokio::test]
async fn a_request_whose_repeat_would_begin_past_the_time_of_a_request_is_not_sent_again() {
    // In seconds, as an HTTP-date in each of the three formats RFC 9110,
    // section 5.6.7, has a recipient accept, and past what a duration holds.
    for retry_after in [
        "30",
        "Fri, 31 Dec 2100 23:59:59 GMT",
        "Friday, 31-Dec-60 23:59:59 GMT",
        "Fri Dec 31 23:59:59 2100",
        "18446744073709551615",
        "99999999999999999999",
    ] {
        let kernel = Busy::start(1, retry_after, STARTED).await;
        let refused = kernel
            .client(HttpClient::new().repeating())
            .start_attempt(&delivery(), &start())
            .await;
        assert!(
            matches!(&refused, Err(RequestError::Problem(problem)) if problem.status == StatusCode::SERVICE_UNAVAILABLE),
            "{retry_after}: {refused:?}"
        );
        assert_eq!(kernel.pauses(), Vec::<Duration>::new(), "{retry_after}");
    }
}

/// platform/api-conventions#Request that changes something answered with 503
#[tokio::test]
async fn a_token_issued_beside_the_earlier_ones_is_not_sent_again() {
    let kernel = Busy::start(1, "1", r#"{ "token": "<candidate session token>" }"#).await;
    let refused = kernel
        .client(HttpClient::new().repeating())
        .issue_candidate_session_token(
            &AttemptId::from("att_01m92qk88xekcvsskd1yrmwf1d".to_owned()),
            EarlierTokens::Kept,
        )
        .await;
    assert!(refused.is_err(), "{refused:?}");
    assert_eq!(kernel.pauses(), Vec::<Duration>::new());
}

#[tokio::test]
async fn a_client_that_does_not_repeat_answers_the_first_503() {
    let kernel = Busy::start(1, "1", DELIVERY).await;
    let refused = kernel
        .client(HttpClient::new())
        .get_delivery(&delivery())
        .await;
    assert!(refused.is_err(), "{refused:?}");
    assert_eq!(kernel.pauses(), Vec::<Duration>::new());
}
