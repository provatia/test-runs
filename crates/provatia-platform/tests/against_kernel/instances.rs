//! Instances of the assessment platform that share one database: an
//! admission on one reaching a candidate waiting on another, and an
//! instance started after attempts completed while none ran.

use std::time::Duration;

use provatia_service_testing::http_client;
use reqwest::header::{COOKIE, ORIGIN};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use crate::instance::{PUBLIC_URL, SendChecked, Served};
use crate::support::{EXECUTABLE, Published, end, essay_package, within, write_essay};

/// The attempts completed while no instance runs.
const ATTEMPTS: usize = 30;

/// platform/operations#Admission on another instance: the time the
/// waiting request takes is the load suite's to measure.
#[tokio::test]
async fn an_admission_on_one_instance_reaches_the_candidate_waiting_on_another() {
    let published = Published::with_entries(1).await;
    let kernel = provatia_kernel_testing::kernel_url();
    let first = Served::start(
        &published.instance.database,
        EXECUTABLE,
        kernel.as_str(),
        &[],
    )
    .await;
    let second = Served::start(
        &published.instance.database,
        EXECUTABLE,
        kernel.as_str(),
        &[],
    )
    .await;
    let (entry, access_code) = published.codes[0].clone();
    let entered: Value = http_client()
        .post(first.url().join("/v1/entry").expect("a path"))
        .json(&json!({ "access_code": access_code }))
        .send_checked()
        .await
        .json();
    let token = entered["entry_token"].as_str().expect("a token");
    // Sent before the admission, and answered 55 seconds later should the
    // admission on the second instance not wake it.
    let address = first.url().socket_addrs(|| None).expect("an address")[0];
    let mut waiting = TcpStream::connect(address).await.expect("a connection");
    waiting
        .write_all(
            format!(
                "GET /v1/entry?seen=waiting&wait=55 HTTP/1.1\r\nHost: {address}\r\n\
                 Authorization: Bearer {token}\r\nConnection: close\r\n\r\n"
            )
            .as_bytes(),
        )
        .await
        .expect("the request is written");
    waiting.flush().await.expect("the request is sent");

    let admitted = http_client()
        .request(
            Method::POST,
            second
                .url()
                .join(&format!(
                    "/v1/examinations/{}/entries/{entry}/admission",
                    published.examination
                ))
                .expect("a path"),
        )
        .header(
            COOKIE,
            format!("__Host-provatia-staff-session={}", published.session),
        )
        .header(ORIGIN, PUBLIC_URL.trim_end_matches('/'))
        .send_checked()
        .await;

    assert_eq!(admitted.status(), StatusCode::OK);
    let mut answer = String::new();
    tokio::time::timeout(Duration::from_secs(20), waiting.read_to_string(&mut answer))
        .await
        .expect("the admission wakes the waiting request")
        .expect("the answer is read");
    let body = answer.split("\r\n\r\n").nth(1).expect("a body");
    let entry_state: Value = serde_json::from_str(body).expect("a JSON body");
    assert_eq!(entry_state["state"], "admitted", "{answer}");
}

/// platform/operations#Stopped while attempts complete
#[tokio::test]
async fn attempts_completed_while_no_instance_runs_are_applied_once_one_starts() {
    let published = Published::of_package(&essay_package(), ATTEMPTS).await;
    let mut accesses = Vec::with_capacity(ATTEMPTS);
    for (entry, _) in &published.codes {
        let token = published.enter(*entry).await;
        assert_eq!(published.admit(*entry).await.status(), StatusCode::OK);
        let access: Value = published
            .as_candidate(Method::POST, "/v1/entry/attempts", &token)
            .await
            .json();
        accesses.push(access);
    }
    let database = published.instance.into_database();

    // No instance runs while the candidates write the essay and end their
    // attempts.
    for access in &accesses {
        let token = access["candidate_session_token"].as_str().expect("a token");
        let attempt = access["attempt"].as_str().expect("an attempt");
        write_essay(token, attempt).await;
        end(token, attempt).await;
    }
    let completed_unserved: i64 =
        sqlx::query_scalar("SELECT count(*) FROM entries WHERE state = 'completed'")
            .fetch_one(&database.pool)
            .await
            .expect("the entries");
    assert_eq!(completed_unserved, 0, "no instance followed the kernel");
    let _served = Served::start(
        &database,
        EXECUTABLE,
        provatia_kernel_testing::kernel_url().as_str(),
        &[],
    )
    .await;

    let expected = i64::try_from(ATTEMPTS).expect("a count");
    within(Duration::from_secs(60), || async {
        let completed: i64 =
            sqlx::query_scalar("SELECT count(*) FROM entries WHERE state = 'completed'")
                .fetch_one(&database.pool)
                .await
                .expect("the entries");
        completed == expected
    })
    .await;
    let responses: i64 = sqlx::query_scalar("SELECT count(*) FROM responses")
        .fetch_one(&database.pool)
        .await
        .expect("the responses to mark");
    assert_eq!(responses, expected);
}
