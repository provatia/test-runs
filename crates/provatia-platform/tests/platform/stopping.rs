//! Stopping an instance at a termination signal: unready at once, its
//! waiting requests answered once it accepts no connection, the changes it
//! makes last notified to the others, and its exit.

use std::sync::mpsc;
use std::time::{Duration, Instant};

use axum::body::Body;
use axum::http::Request;
use provatia_platform::configuration;
use provatia_service::Service as _;
use provatia_service_testing::{http_client, stops_while_it_starts};
use reqwest::header::{AUTHORIZATION, CONTENT_TYPE};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use sqlx::postgres::PgListener;
use tokio::runtime::{Builder, Runtime};
use tower::ServiceExt as _;

use crate::instance::{SendChecked, Served, command, open};
use crate::kernel::enter;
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

/// The runtime of the instance ends once it has stopped, as its process does,
/// and runs nothing meanwhile, so that a change it still gathers is lost. By
/// what it sends a request that waits on another instance wakes.
#[test]
fn an_instance_that_has_stopped_has_notified_its_last_change() {
    let others = Runtime::new().expect("a runtime");
    // What is dropped as an assertion fails needs a runtime too.
    let _entered = others.enter();
    let (other, (entry, access_code), mut notifications) = others.block_on(async {
        let (other, _, _, mut entries) = published_entries(KERNEL, 1).await;
        let entered = entries.remove(0);
        enter(&other, &entered.1).await;
        let mut notifications = PgListener::connect(other.database.url())
            .await
            .expect("a connection");
        let listening = notifications.listen("provatia_entry").await;
        listening.expect("the connection listens");
        (other, entered, notifications)
    });
    let own = Builder::new_current_thread().enable_all().build();
    let own = own.expect("a runtime");

    own.block_on(async {
        let stopping = open(other.database.url(), &other.configuration).await;
        let body = json!({ "access_code": access_code }).to_string();
        let request = Request::post("/v1/entry")
            .header(CONTENT_TYPE, "application/json")
            .body(Body::from(body))
            .expect("a request");
        // The clock stands until the answer is there, however long it takes, so
        // that an outbox still gathers the change. A blocking task keeps a
        // paused clock from advancing by itself.
        let (release, released) = mpsc::channel::<()>();
        tokio::task::spawn_blocking(move || released.recv());
        tokio::time::pause();
        let entered = provatia_service::app(&stopping).oneshot(request).await;
        assert_eq!(entered.expect("an answer").status(), StatusCode::CREATED);
        tokio::time::resume();
        drop(release);
        let now = tokio::time::Instant::now();
        stopping
            .stop_working(now, now + Duration::from_secs(10))
            .await;
    });
    drop(own);

    let notified = others.block_on(async {
        tokio::time::timeout(Duration::from_secs(5), notifications.recv()).await
    });
    let notified = notified.expect("the change is notified in time");
    let notified = notified.expect("the connection listens");
    assert_eq!(notified.payload(), entry.uuid().to_string());
}
