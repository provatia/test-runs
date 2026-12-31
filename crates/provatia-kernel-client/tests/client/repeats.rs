//! Requests that a kernel answers with 503 Service Unavailable, as when it is
//! overloaded, and those whose answer is lost on its way.

use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::{future, iter};

use axum::Router;
use axum::http::{StatusCode, header};
use provatia_kernel_client::{
    ANY_TAG, AttemptId, CandidateId, Client, EarlierTokens, HttpClient, ProblemCode, RequestError,
    StartAttempt, UpdateDelivery,
};
use provatia_kernel_testing::answer;
use provatia_service_testing::{LocalServer, free_address};
use reqwest::Url;
use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

use crate::support::{client_through, delivery, item};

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

/// The bytes of an answer of `status`, whose problem document names `code`, or that has
/// none, as that of a proxy.
fn raw(status: u16, code: Option<&str>) -> String {
    let (media_type, body) = code.map_or_else(Default::default, |code| {
        (
            "content-type: application/problem+json\r\n",
            format!(r#"{{ "status": {status}, "code": "{code}", "detail": "refused" }}"#),
        )
    });
    format!("HTTP/1.1 {status} \r\nconnection: close\r\n{media_type}\r\n{body}")
}

/// A client that repeats, of a kernel that sends each of `answers`, as it
/// stands, to whatever arrives at one connection, closes that, and is gone
/// after the last; and how many connections it took.
async fn hanging_up(
    scheme: &str,
    answers: impl Iterator<Item = String> + Send + 'static,
) -> (Client, Arc<AtomicU8>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let address = listener.local_addr().expect("the listener's address");
    let taken = Arc::new(AtomicU8::new(0));
    let taking = Arc::clone(&taken);
    tokio::spawn(async move {
        for answer in answers {
            let (mut connection, _) = listener.accept().await.expect("a connection");
            taking.fetch_add(1, Ordering::SeqCst);
            let read = connection.read(&mut [0; 4096]).await;
            assert!(read.is_ok_and(|read| read > 0), "a request arrives");
            let sent = connection.write_all(answer.as_bytes()).await;
            sent.expect("the client takes the answer");
        }
    });
    (repeating(&format!("{scheme}://{address}")), taken)
}

/// A client that repeats, of the kernel at `url`.
fn repeating(url: &str) -> Client {
    let url = Url::parse(url).expect("a URL");
    client_through(HttpClient::new().repeating(), url)
}

#[tokio::test]
async fn a_request_is_sent_once_more_when_its_answer_is_lost_and_not_after_a_failure() {
    let cut_short = "HTTP/1.1 200 OK\r\ncontent-length: 100\r\n\r\n{";
    let cases = [
        (String::new(), 2),
        (cut_short.to_owned(), 2),
        (raw(502, None), 2),
        (raw(504, None), 2),
        (raw(502, Some("cat_engine_failed")), 1),
        (raw(500, None), 1),
    ];
    let cases = cases.map(|(answer, sent)| {
        tokio::spawn(async move {
            let (client, taken) = hanging_up("http", iter::repeat(answer.clone())).await;
            let error = client.get_delivery(&delivery()).await;
            let error = error.expect_err("each request is answered alike");
            assert_eq!(taken.load(Ordering::SeqCst), sent, "{answer:?}: {error}");
            assert!(!error.is_not_carried_out(), "{answer:?}: {error}");
        })
    });
    for case in cases {
        case.await.expect("the case holds");
    }
}

/// A repeat of a change of a topic that was carried out would be refused as
/// though somebody else had changed the item since it was read.
#[tokio::test]
async fn a_change_of_a_delivery_is_sent_again_and_one_of_a_topic_is_not() {
    let (client, taken) = hanging_up("http", iter::repeat(raw(502, None))).await;
    let update = UpdateDelivery::default();
    let updated = client.update_delivery(&delivery(), &update, ANY_TAG).await;
    updated.expect_err("no answer");
    assert_eq!(taken.swap(0, Ordering::SeqCst), 2);

    let changed = client.change_topic(&item(), Some("Algebra"), "\"1\"").await;
    changed.expect_err("no answer");
    assert_eq!(taken.load(Ordering::SeqCst), 1);
}

/// The first kernel hangs up before the handshake of TLS has ended, and the
/// second is not there.
///
/// platform/api-conventions#Kernel that accepts no connection
#[tokio::test]
async fn a_request_for_which_no_connection_comes_about_is_tried_once_and_not_carried_out() {
    let (insecure, taken) = hanging_up("https", iter::repeat(String::new())).await;
    let gone = repeating(&format!("http://{}", free_address()));
    for client in [insecure, gone] {
        let error = client.get_delivery(&delivery()).await;
        let error = error.expect_err("no connection");
        assert!(error.is_not_carried_out(), "{error:?}");
    }
    assert_eq!(taken.load(Ordering::SeqCst), 1);
}

/// The first kernel goes down with the change it has received, so that the
/// repeat finds it gone. The second refuses the repeat, as where an attempt has
/// started by the schedule that the change gave the delivery.
#[tokio::test]
async fn a_change_whose_answer_was_lost_may_be_carried_out_whatever_becomes_of_its_repeat() {
    let refused = [
        raw(502, None),
        raw(503, None),
        raw(409, Some("attempt_started")),
    ];
    for answers in [vec![String::new()], refused.into()] {
        let (client, _) = hanging_up("http", answers.into_iter()).await;
        let update = UpdateDelivery::default();
        let changed = client.update_delivery(&delivery(), &update, ANY_TAG).await;
        let error = changed.expect_err("no change");
        assert!(!error.is_not_carried_out(), "{error:?}");
    }
}

/// The kernel has deleted the item, and changed the delivery, so that its tag
/// is another.
#[tokio::test]
async fn the_refusal_of_a_repeat_is_returned_where_it_tells_what_the_first_did() {
    let gone = [raw(502, None), raw(404, Some("not_found"))];
    let (client, _) = hanging_up("http", gone.into_iter()).await;
    let deleted = client.delete_content(&item()).await;
    let error = deleted.expect_err("nothing to delete");
    assert!(error.is_refused_with(&ProblemCode::NotFound), "{error:?}");

    let changed = [raw(502, None), raw(412, Some("precondition_failed"))];
    let (client, _) = hanging_up("http", changed.into_iter()).await;
    let update = UpdateDelivery::default();
    let updated = client.update_delivery(&delivery(), &update, "\"1\"").await;
    let error = updated.expect_err("another tag");
    let failed = ProblemCode::PreconditionFailed;
    assert!(error.is_refused_with(&failed), "{error:?}");
}
