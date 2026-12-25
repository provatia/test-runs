//! Serving the API until a termination signal, which ends the requests in
//! progress before the process exits.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Instant;

use provatia_kernel::configuration::{self, DatabaseName};
use provatia_service::{SHUTDOWN, TERMINATION_PERIOD};
use provatia_service_testing::{StatementLog, http_client};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use tokio::io::AsyncWriteExt;
use tokio::net::{TcpListener, TcpStream};

use crate::support::{
    CANDIDATE, CandidateAttempt, Installation, SCOPES, TenantClient, WAIT_SECONDS, choice,
    lock_table, poll, reads_attempt_state, server_process, waiting_for,
};

/// kernel/operations#Shutdown during a response save
#[tokio::test(flavor = "multi_thread")]
async fn a_save_in_progress_at_a_termination_is_recorded_and_acknowledged() {
    let installation = Installation::new().await;
    let mut kernel = installation.spawn(&[]).await;
    let client = TenantClient::new(&kernel.url, installation.credential(&SCOPES)).await;
    let (_, delivery) = client.deliver_planets().await;
    let attempt = CandidateAttempt::start_through(&client, &delivery, CANDIDATE).await;
    attempt.view().await;
    let pool = installation.pool(&DatabaseName::main());
    let mut holder = lock_table(&pool, "attempts").await;
    let holder_pid = server_process(&mut holder).await;

    let save = {
        let request = client
            .api
            .request(
                Method::POST,
                &format!("/v1/attempts/{}/items/I1/responses", attempt.id),
            )
            .bearer_auth(&attempt.token)
            .json(&json!({ "save": "save-0001", "revision": 0, "responses": choice("ChoiceB") }));
        tokio::spawn(async move { request.send().await })
    };
    let waiting = waiting_for(&pool, holder_pid, &AtomicBool::new(false)).await;
    assert!(waiting.is_some(), "the save waits for the attempt's record");
    kernel.terminate();
    // The save is still in progress once the signal has stopped the kernel
    // accepting connections.
    kernel.refuses_connections().await;
    holder
        .commit()
        .await
        .expect("the attempt's record is released");

    let acknowledged = save
        .await
        .expect("the save is sent")
        .expect("the save is answered");
    assert_eq!(acknowledged.status(), StatusCode::OK);
    let acknowledged: Value = acknowledged.json().await.expect("the answer is JSON");
    assert_eq!(acknowledged["revision"], 1);
    kernel.exited().await;

    let mut replacement = installation.spawn(&[]).await;
    let client = TenantClient::new(&replacement.url, client.credential().to_owned()).await;
    let item = attempt.through(&client).view().await;
    assert_eq!(
        (&item["revision"], &item["responses"]),
        (&json!(1), &choice("ChoiceB")),
        "the save is recorded"
    );
    replacement.stop().await;
}

/// kernel/operations#Shutdown during a wait
#[tokio::test(flavor = "multi_thread")]
async fn a_waiting_request_returns_the_state_at_a_termination_and_the_process_exits() {
    let installation = Installation::new().await;
    let main = installation.database(&DatabaseName::main());
    let log = StatementLog::start(main).await;
    let mut kernel = installation.spawn(&[]).await;
    let client = TenantClient::new(&kernel.url, installation.credential(&SCOPES)).await;
    let (_, delivery) = client.deliver_planets().await;
    let attempt = CandidateAttempt::start_through(&client, &delivery, CANDIDATE).await;
    attempt.view().await;
    let version = attempt.follow(None, 0).await["version"]
        .as_i64()
        .expect("the state has a version");

    let waiting = {
        let request = client.api.get(
            &format!(
                "/v1/attempts/{}/state?seen={version}&wait={WAIT_SECONDS}",
                attempt.id
            ),
            &attempt.token,
        );
        tokio::spawn(async move { request.send().await })
    };
    log.statements_once(main, |statements| {
        statements
            .iter()
            .filter(|statement| reads_attempt_state(statement))
            .count()
            >= 2
    })
    .await;
    let terminated = Instant::now();
    kernel.terminate();

    // Well before its wait of WAIT_SECONDS ends.
    let answered = tokio::time::timeout(SHUTDOWN.delay + SHUTDOWN.grace, waiting)
        .await
        .expect("the waiting request returns once the instance stops accepting requests")
        .expect("the request is sent")
        .expect("the request is answered");
    assert_eq!(answered.status(), StatusCode::OK);
    let answered: Value = answered.json().await.expect("the answer is JSON");
    assert_eq!(answered["version"], version, "the state as it is");
    kernel.exited().await;
    assert!(
        terminated.elapsed() < TERMINATION_PERIOD,
        "the kernel exits within {TERMINATION_PERIOD:?} of the signal"
    );
}

/// The telemetry left to export when the process stops is given up, rather
/// than awaited until each exporter's timeout, once the process would
/// outlast the time Kubernetes grants it: an upload holds the whole grace
/// period, so the export begins only once the grace ends.
#[tokio::test(flavor = "multi_thread")]
async fn a_collector_that_never_answers_holds_the_exit_within_the_termination_period() {
    let collector = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("a local port is listened on");
    let endpoint = format!(
        "http://{}",
        collector.local_addr().expect("the port listened on")
    );
    let connections = Arc::new(AtomicUsize::new(0));
    let silent = tokio::spawn({
        let connections = Arc::clone(&connections);
        async move {
            let mut accepted = Vec::new();
            // Each connection is kept open and never answered.
            while let Ok((connection, _)) = collector.accept().await {
                accepted.push(connection);
                connections.fetch_add(1, Ordering::SeqCst);
            }
        }
    });
    let installation = Installation::new().await;
    let mut kernel = installation
        .spawn(&[(configuration::OTLP_ENDPOINT, &endpoint)])
        .await;
    let client = TenantClient::new(&kernel.url, installation.credential(&SCOPES)).await;
    assert_eq!(client.get("/v1/content").await.status, StatusCode::OK);
    // An upload whose body stops arriving holds the whole grace period.
    let root = client.create_root().await;
    let address = kernel
        .url
        .socket_addrs(|| None)
        .expect("the kernel's address")[0];
    let mut stalled = TcpStream::connect(address)
        .await
        .expect("the kernel accepts");
    stalled
        .write_all(
            format!(
                "POST /v1/assets?root={root}&path=images/stalled.png HTTP/1.1\r\nHost: {address}\r\n\
                 Authorization: Bearer {}\r\nContent-Type: image/png\r\nContent-Length: 1000\r\n\r\n\
                 \u{89}PNG",
                client.credential()
            )
            .as_bytes(),
        )
        .await
        .expect("the upload begins");

    let signaled = Instant::now();
    kernel.terminate();
    kernel.exited().await;
    let exited = signaled.elapsed();
    silent.abort();

    assert!(
        connections.load(Ordering::SeqCst) >= 1,
        "the kernel exports to the collector"
    );
    assert!(
        (SHUTDOWN.delay + SHUTDOWN.grace..TERMINATION_PERIOD).contains(&exited),
        "exited after {exited:?}"
    );
}

/// kernel/operations#Termination while routed
#[tokio::test]
async fn a_terminated_instance_is_unready_and_answers_requests_until_it_closes() {
    let installation = Installation::new().await;
    let mut kernel = installation.spawn(&[]).await;
    let client = TenantClient::new(&kernel.url, installation.credential(&SCOPES)).await;
    let ready = kernel.url.join("/health/ready").expect("a path");
    let readiness = async || {
        http_client()
            .get(ready.clone())
            .send()
            .await
            .expect("the kernel answers")
            .status()
    };
    assert_eq!(readiness().await, StatusCode::OK);
    let address = kernel
        .url
        .socket_addrs(|| None)
        .expect("the kernel's address")[0];

    kernel.terminate();
    let unready = poll(readiness, |status| *status != StatusCode::OK).await;
    let routed = client.get("/v1/content").await;
    let closed = poll(
        async || TcpStream::connect(address).await.is_err(),
        |refused| *refused,
    )
    .await;
    kernel.exited().await;

    assert_eq!(unready, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(routed.status, StatusCode::OK, "{}", routed.text());
    assert!(closed, "no connection is accepted once the delay ends");
}

/// kernel/operations#Version of a running instance
#[tokio::test]
async fn an_instance_names_in_its_log_the_version_its_executable_prints() {
    let installation = Installation::new().await;
    let printed = installation.run(&["--version"]);
    let mut kernel = installation.spawn(&[]).await;
    let log = kernel.stop().await;
    let started: Value = log
        .iter()
        .filter_map(|line| serde_json::from_str(line).ok())
        .find(|record: &Value| record["message"] == "listening")
        .expect("the kernel logs that it listens");
    let version = started["version"].as_str().expect("a version");
    assert_eq!(printed.trim_end(), format!("provatia-kernel {version}"));
}
