//! Requests that a kernel answers with 503 Service Unavailable, as when it is
//! overloaded.

use std::future;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

use axum::Router;
use axum::http::{StatusCode, header};
use provatia_kernel_client::{
    AttemptId, CandidateId, EarlierTokens, HttpClient, RequestError, StartAttempt,
};
use provatia_kernel_testing::answer;
use provatia_service_testing::LocalServer;
use serde_json::json;

use crate::support::{client_through, delivery};

/// The answer of an overloaded kernel.
const BUSY: &str = r#"{ "type": "about:blank", "title": "Service Unavailable", "status": 503,
    "code": "temporarily_unavailable", "detail": "the database did not answer in time" }"#;

/// A kernel that is busy at its first request and starts an attempt at each
/// other, and how many it received.
async fn busy_at_first() -> (LocalServer, Arc<AtomicU8>) {
    let received = Arc::new(AtomicU8::new(0));
    let receiving = Arc::clone(&received);
    let app = Router::new().fallback(move || {
        let (status, media_type, body) = if receiving.fetch_add(1, Ordering::SeqCst) == 0 {
            (
                StatusCode::SERVICE_UNAVAILABLE,
                "application/problem+json",
                BUSY.to_owned(),
            )
        } else {
            let started = answer("StartedAttempt", json!({}));
            (StatusCode::OK, "application/json", started.to_string())
        };
        future::ready((status, [(header::CONTENT_TYPE, media_type)], body))
    });
    (LocalServer::start(future::ready(app)).await, received)
}

#[tokio::test]
async fn a_start_is_sent_again_by_a_client_that_repeats_alone() {
    let candidate = CandidateId::from("candidate-7f3a".to_owned());
    for (http, sent) in [(HttpClient::new().repeating(), 2), (HttpClient::new(), 1)] {
        let (kernel, received) = busy_at_first().await;
        let started = client_through(http, kernel.url().clone())
            .start_attempt(&delivery(), &StartAttempt::of(&candidate))
            .await;
        assert_eq!(received.load(Ordering::SeqCst), sent);
        assert_eq!(started.is_ok(), sent == 2, "{started:?}");
    }
}

/// platform/api-conventions#Request that changes something answered with 503
#[tokio::test]
async fn a_token_issued_beside_the_earlier_ones_is_not_sent_again() {
    let (kernel, received) = busy_at_first().await;
    let attempt = AttemptId::from("att_01m92qk88xekcvsskd1yrmwf1d".to_owned());
    let refused = client_through(HttpClient::new().repeating(), kernel.url().clone())
        .issue_candidate_session_token(&attempt, EarlierTokens::Kept)
        .await;
    assert!(
        matches!(&refused, Err(RequestError::Problem(problem)) if problem.status == StatusCode::SERVICE_UNAVAILABLE),
        "{refused:?}"
    );
    assert_eq!(received.load(Ordering::SeqCst), 1);
}
