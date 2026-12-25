//! Stopping an instance at a termination signal: unready at once, its
//! waiting requests answered once it accepts no connection, the changes it
//! makes last notified to the others, and its exit.

use std::time::{Duration, Instant};

use provatia_platform::configuration;
use provatia_service_testing::{http_client, stops_while_it_starts};
use reqwest::header::{AUTHORIZATION, CONTENT_TYPE};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use crate::instance::{SendChecked, Served, command};
use crate::support::{KERNEL, published_entries};

/// The candidates whose waiting requests are open at the signal.
const CANDIDATES: usize = 200;

/// services/operations#Termination while it starts
#[test]
fn an_instance_told_to_stop_while_it_starts_ends_at_once() {
    let executable = env!("CARGO_BIN_EXE_provatia-platform");
    let mut serve = command(executable, "postgres://127.0.0.1/none", KERNEL);
    stops_while_it_starts(serve.arg("serve"), configuration::DATABASE_URL);
}

/// services/operations#Termination during a wait
#[tokio::test]
async fn a_terminated_instance_answers_each_waiting_request_and_exits_within_25_seconds() {
    let (instance, _, _, entries) = published_entries(KERNEL, CANDIDATES).await;
    let mut served = Served::start(
        &instance.database,
        env!("CARGO_BIN_EXE_provatia-platform"),
        KERNEL,
        &[],
    )
    .await;
    let url = served.url().clone();
    let mut tokens = Vec::with_capacity(CANDIDATES);
    for (_, access_code) in &entries {
        let entered: Value = http_client()
            .post(url.join("/v1/entry").expect("a path"))
            .json(&json!({ "access_code": access_code }))
            .send_checked()
            .await
            .json();
        tokens.push(entered["entry_token"].as_str().expect("a token").to_owned());
    }
    // Each request is sent before the signal or within the 5 s after it,
    // while the instance still accepts connections, so each waits until it
    // accepts none.
    let waits: Vec<_> = tokens
        .into_iter()
        .map(|token| {
            let url = url.clone();
            tokio::spawn(async move {
                http_client()
                    .request(
                        Method::GET,
                        url.join("/v1/entry?seen=waiting&wait=55").expect("a path"),
                    )
                    .header(AUTHORIZATION, format!("Bearer {token}"))
                    .send_checked()
                    .await
            })
        })
        .collect();

    let signaled = Instant::now();
    served.terminate();

    assert_eq!(
        served.readiness_once(StatusCode::SERVICE_UNAVAILABLE).await,
        Some(StatusCode::SERVICE_UNAVAILABLE),
        "unready once signalled, while connections are accepted"
    );
    for wait in waits {
        let answer = wait.await.expect("the request runs");
        assert_eq!(answer.status(), StatusCode::OK);
        assert_eq!(answer.json::<Value>()["state"], "waiting");
    }
    let (status, exited) = served.exited().await.expect("the instance exits");
    assert!(status.success(), "{status:?}");
    let after = exited - signaled;
    assert!(
        after < Duration::from_secs(25),
        "exited {after:?} after the signal"
    );
}

/// The body of the last request ends once the instance accepts no
/// connection, so that the instance exits as soon as it has answered. The
/// code entered again ends the entry token with which the request on the
/// other instance waits.
#[tokio::test]
async fn the_last_change_of_a_stopping_instance_wakes_the_requests_of_another() {
    let (instance, _, _, entries) = published_entries(KERNEL, 1).await;
    let (_, access_code) = &entries[0];
    let mut served = Served::start(
        &instance.database,
        env!("CARGO_BIN_EXE_provatia-platform"),
        KERNEL,
        &[],
    )
    .await;
    let body = json!({ "access_code": access_code }).to_string();
    let entered: Value = instance
        .request(Method::POST, "/v1/entry")
        .header(CONTENT_TYPE, "application/json")
        .body(body.clone())
        .send_checked()
        .await
        .json();
    let token = entered["entry_token"].as_str().expect("a token").to_owned();
    let waiting = tokio::spawn(
        instance
            .request(Method::GET, "/v1/entry?seen=waiting&wait=55")
            .header(AUTHORIZATION, format!("Bearer {token}"))
            .send_checked(),
    );
    let address = served.url().authority().to_owned();
    let mut last = TcpStream::connect(&address).await.expect("a connection");
    let head = format!(
        "POST /v1/entry HTTP/1.1\r\nHost: {address}\r\nContent-Type: application/json\r\n\
         Content-Length: {}\r\n\r\n",
        body.len()
    );
    last.write_all(head.as_bytes())
        .await
        .expect("the head is sent");

    served.terminate();
    while TcpStream::connect(&address).await.is_ok() {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    last.write_all(body.as_bytes())
        .await
        .expect("the body is sent");
    let mut answer = String::new();
    last.read_to_string(&mut answer).await.expect("an answer");

    assert!(answer.starts_with("HTTP/1.1 201 "), "{answer}");
    let woken = tokio::time::timeout(Duration::from_secs(10), waiting)
        .await
        .expect("the waiting request is woken")
        .expect("the request runs");
    assert_eq!(woken.status(), StatusCode::OK, "{}", woken.text());
    assert_eq!(woken.json::<Value>()["ended"], "replaced");
    let (status, _) = served.exited().await.expect("the instance exits");
    assert!(status.success(), "{status:?}");
}
