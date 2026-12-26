//! Logs, metrics, and traces of the running kernel.

use std::collections::BTreeSet;
use std::fs::File;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::routing::post;
use provatia_kernel::configuration;
use provatia_kernel::id::CredentialId;
use provatia_service_testing::{LocalServer, http_client};
use provatia_test_cat_engine::{CLIENT_ID, CLIENT_SECRET, TestCatEngine};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use tokio::net::TcpListener;
use uuid::Uuid;

use crate::support::adaptive::{
    CAT_ENGINE_VARIABLES, adaptive_package, adaptive_section, engine_credentials, presented,
};
use crate::support::scanned::{
    RESPONSE, SCANNED_CANDIDATE, SENT, answer_with_sensitive_data, register_parts,
};
use crate::support::sensitive::disclosed;
use crate::support::{
    CANDIDATE, CandidateAttempt, Installation, ObservedKernel, TenantClient, choice, image_source,
    poll,
};

/// The default address of an OTLP/HTTP receiver.
const DEFAULT_COLLECTOR: SocketAddr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 4318);

/// The scopes with which a tenant saves a response to an item of the planets
/// test.
const SAVING: [&str; 3] = ["content:write", "deliveries:write", "attempts:write"];

/// The scopes of the client of [`no_log_or_telemetry_holds_what_it_may_not`],
/// which reads and exports content, delivers it, follows its attempts, and
/// reads their results.
const SCANNING: [&str; 6] = [
    "content:read",
    "content:write",
    "deliveries:write",
    "attempts:read",
    "attempts:write",
    "results:read",
];

/// Whether `body` holds the bytes of `text`.
fn contains(body: &[u8], text: &str) -> bool {
    body.windows(text.len())
        .any(|window| window == text.as_bytes())
}

/// Delivers, through `client`, a test of one adaptive section on `engine`,
/// with the engine's credentials, and starts an attempt that the engine
/// then gives a stage.
async fn deliver_adaptively(client: &TenantClient, engine: &TestCatEngine) {
    let url = engine.url().as_str();
    let import = client
        .import(&adaptive_package(&[adaptive_section(
            "adaptive",
            url,
            &["A1", "A2"],
        )]))
        .await;
    assert_eq!(import.status, StatusCode::CREATED, "{}", import.text());
    let test = import.json()["tests"][0]["id"]
        .as_str()
        .expect("the import holds a test")
        .to_owned();
    let credentials = json!({ "cat_engine_credentials": [engine_credentials(url, engine)] });
    let delivery = client.deliver_test_with(&test, &credentials).await;
    let attempt = CandidateAttempt::start_through(client, &delivery, SCANNED_CANDIDATE).await;
    presented(&attempt, None).await;
}

/// Lists the content of the tenant of `kernel`'s client.
async fn list_content(kernel: &ObservedKernel) {
    assert_eq!(
        kernel.client.get("/v1/content").await.status,
        StatusCode::OK
    );
}

/// Delivers the planets test, starts an attempt, and saves a response to its
/// first item as the candidate, after loading the item's image as a browser
/// would. Returns the grant in the image's URL.
async fn save_a_response(client: &TenantClient) -> String {
    let (_, delivery) = client.deliver_planets().await;
    let (attempt, token) = client.start_attempt(&delivery, CANDIDATE).await;
    let api = &client.api;
    let item = api
        .send(api.get(&format!("/v1/attempts/{attempt}/item"), &token))
        .await
        .json();
    let image = image_source(item["markup"].as_str().expect("the item has markup"));
    let grant = image
        .strip_prefix("/v1/assets/")
        .and_then(|rest| rest.split('/').next())
        .expect("the asset URL holds a grant")
        .to_owned();
    assert_eq!(api.load(image).await.status, StatusCode::OK);
    let saved = api
        .send(
            api.request(
                Method::POST,
                &format!("/v1/attempts/{attempt}/items/I1/responses"),
            )
            .bearer_auth(&token)
            .json(&json!({
                "save": "save-1",
                "revision": 0,
                "responses": choice("ChoiceA")
            })),
        )
        .await;
    assert_eq!(saved.status, StatusCode::OK);
    grant
}

/// kernel/operations#Authenticated request
/// services/operations#Request record
#[tokio::test(flavor = "multi_thread")]
async fn a_configured_collector_receives_traces_and_metrics_of_a_request() {
    let mut kernel = ObservedKernel::start(configuration::OTLP_ENDPOINT, &["content:read"]).await;
    let credential = kernel.client.credential().to_owned();
    let tenant = kernel.client.tenant().to_owned();
    list_content(&kernel).await;
    let lines = kernel.stop().await;

    assert!(
        lines.iter().all(|line| !line.contains(&credential)),
        "no record holds the credential"
    );
    let records: Vec<Value> = lines
        .iter()
        .map(|line| serde_json::from_str(line).expect("each line is a JSON record"))
        .collect();
    let request = records
        .iter()
        .find(|record| record["message"] == "request" && record["route"] == "/v1/content")
        .expect("the request is logged");
    assert_eq!(
        (&request["method"], &request["status"], &request["tenant"]),
        (&json!("GET"), &json!(200), &json!(tenant))
    );
    assert!(
        request["duration_milliseconds"]
            .as_f64()
            .is_some_and(|duration| duration > 0.0),
        "{request}"
    );

    let traces = kernel.collector.bodies("/v1/traces");
    for text in ["GET /v1/content", "transaction", "provatia.tenant", &tenant] {
        assert!(
            traces.iter().any(|body| contains(body, text)),
            "a trace holds {text}"
        );
    }
    assert!(
        traces.iter().all(|body| !contains(body, &credential)),
        "no trace holds the credential"
    );
    assert!(
        kernel
            .collector
            .bodies("/v1/metrics")
            .iter()
            .any(|body| contains(body, "http.server.request.duration")),
        "the request histogram is exported"
    );
}

/// services/operations#Request with a traceparent
#[tokio::test(flavor = "multi_thread")]
async fn a_request_with_a_traceparent_is_logged_and_traced_in_its_trace() {
    // W3C Trace Context, section 3.2: version 00, a trace identifier, a
    // parent identifier, and the sampled flag.
    let traceparent = "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01";
    let trace: [u8; 16] = [
        0x4b, 0xf9, 0x2f, 0x35, 0x77, 0xb3, 0x4d, 0xa6, 0xa3, 0xce, 0x92, 0x9d, 0x0e, 0x0e, 0x47,
        0x36,
    ];
    let mut kernel = ObservedKernel::start(configuration::OTLP_ENDPOINT, &["content:read"]).await;
    let status = http_client()
        .get(kernel.url().join("v1/content").expect("a URL"))
        .bearer_auth(kernel.client.credential())
        .header("traceparent", traceparent)
        .send()
        .await
        .expect("a response")
        .status();
    assert_eq!(status, StatusCode::OK);
    let lines = kernel.stop().await;

    let records: Vec<Value> = lines
        .iter()
        .map(|line| serde_json::from_str(line).expect("each line is a JSON record"))
        .collect();
    let request = records
        .iter()
        .find(|record| record["message"] == "request" && record["route"] == "/v1/content")
        .expect("the request is logged");
    assert_eq!(request["trace_id"], "4bf92f3577b34da6a3ce929d0e0e4736");
    assert!(
        kernel
            .collector
            .bodies("/v1/traces")
            .iter()
            .any(|body| body.windows(trace.len()).any(|window| window == trace)),
        "a span of the trace is exported"
    );
}

/// services/operations#Record of a refusal
#[tokio::test(flavor = "multi_thread")]
async fn a_refusal_is_logged_with_its_code_and_who_was_refused() {
    let mut kernel = ObservedKernel::start(configuration::OTLP_ENDPOINT, &SAVING).await;
    let (_, delivery) = kernel.client.deliver_planets().await;
    let (own, token) = kernel.client.start_attempt(&delivery, CANDIDATE).await;
    let (attempt, _) = kernel
        .client
        .start_attempt(&delivery, "another candidate")
        .await;
    let api = &kernel.client.api;
    let refused = api
        .send(api.get(&format!("/v1/attempts/{attempt}/item"), &token))
        .await;
    assert_eq!(refused.status, StatusCode::NOT_FOUND);
    let refused = kernel.client.get("/v1/events").await;
    assert_eq!(refused.status, StatusCode::FORBIDDEN);
    let credential: Uuid = sqlx::query_scalar(
        "SELECT credential_id FROM api_credentials
         WHERE secret_digest = sha256(convert_to($1, 'UTF8'))",
    )
    .bind(kernel.client.credential())
    .fetch_one(&kernel.database())
    .await
    .expect("the credential is stored");
    let lines = kernel.stop().await;

    let records: Vec<Value> = lines
        .iter()
        .map(|line| serde_json::from_str(line).expect("each line is a JSON record"))
        .collect();
    let refusal = |route: &str| {
        records
            .iter()
            .find(|record| record["route"] == route && !record["code"].is_null())
            .unwrap_or_else(|| panic!("the refusal at {route} is logged with its code"))
    };
    let of_candidate = refusal("/v1/attempts/{attempt}/item");
    assert_eq!(of_candidate["code"], "not_found");
    assert_eq!(of_candidate["attempt"], own.as_str());
    let of_credential = refusal("/v1/events");
    assert_eq!(of_credential["code"], "missing_scope");
    assert_eq!(
        of_credential["actor"],
        CredentialId::from(credential).to_string()
    );
}

/// services/operations#Collector configured
///
/// The response save loads an asset first, whose path holds a signed grant,
/// a bearer capability: neither the log nor the traces may hold it.
#[tokio::test(flavor = "multi_thread")]
async fn a_configured_collector_receives_the_trace_and_metrics_of_a_response_save() {
    let mut kernel = ObservedKernel::start(configuration::OTLP_ENDPOINT, &SAVING).await;
    let grant = save_a_response(&kernel.client).await;
    let lines = kernel.stop().await;

    let save_route = "/v1/attempts/{attempt}/items/{item_key}/responses";
    let traces = kernel.collector.bodies("/v1/traces");
    assert!(
        traces
            .iter()
            .any(|body| contains(body, &format!("POST {save_route}"))),
        "a trace holds the save"
    );
    assert!(
        kernel
            .collector
            .bodies("/v1/metrics")
            .iter()
            .any(
                |body| contains(body, "http.server.request.duration") && contains(body, save_route)
            ),
        "the request histogram counts the save"
    );
    assert!(
        lines.iter().any(|line| line.contains(save_route)),
        "the save is logged"
    );
    assert!(
        lines.iter().all(|line| !line.contains(&grant))
            && traces.iter().all(|body| !contains(body, &grant)),
        "no record or trace holds the grant"
    );
}

/// The collector takes metrics from the fourth export on, and no traces.
///
/// services/operations#Collector that refuses exports
#[tokio::test(flavor = "multi_thread")]
async fn the_first_export_that_fails_in_a_row_is_logged_and_the_first_taken_after_it() {
    let exports = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&exports);
    let metrics = post(async move || match counted.fetch_add(1, Ordering::SeqCst) {
        0..3 => StatusCode::NOT_FOUND,
        _ => StatusCode::OK,
    });
    let collector = LocalServer::start(async { Router::new().route("/v1/metrics", metrics) }).await;
    let url = collector.url().as_str();
    let installation = Installation::new().await;
    let variables = [
        (configuration::OTLP_ENDPOINT, url),
        ("OTEL_METRIC_EXPORT_INTERVAL", "100"),
    ];
    let mut kernel = installation.spawn(&variables).await;
    let traced = kernel.url.join("v1/content").expect("a path");
    let refused = http_client().get(traced).send().await;
    refused.expect("the kernel answers");
    let sent = poll(async || exports.load(Ordering::SeqCst), |sent| *sent > 3).await;
    assert!(sent > 3, "metrics are exported every 100 ms: {sent}");
    let lines = kernel.stop().await;

    let records: Vec<Value> = lines
        .iter()
        .map(|line| serde_json::from_str(line).expect("each line is a JSON record"))
        .collect();
    let told = |signal: &str| -> Vec<Value> {
        records
            .iter()
            .filter(|record| record["signal"] == signal)
            .map(|record| json!([record["level"], record["message"], record["error"]]))
            .collect()
    };
    let failed = |signal: &str| {
        let answered = format!("{url}v1/{signal} answered 404 Not Found");
        json!(["error", "telemetry cannot be exported", answered])
    };
    let again = json!(["info", "telemetry is exported again", null]);
    assert_eq!(told("metrics"), [failed("metrics"), again]);
    assert_eq!(told("traces").first(), Some(&failed("traces")));
}

/// services/operations#No endpoint configured
#[tokio::test(flavor = "multi_thread")]
async fn without_an_endpoint_a_collector_at_the_default_address_receives_nothing() {
    // Runs of the suite on one host take the address in turn, each holding
    // the lock until its test ends.
    let _turn = tokio::task::spawn_blocking(|| {
        let turn = File::create(std::env::temp_dir().join("provatia-test-default-collector.lock"))?;
        turn.lock()?;
        Ok::<_, std::io::Error>(turn)
    })
    .await
    .expect("the lock is waited for")
    .expect("the lock of the default OTLP/HTTP address is taken");
    let listener = TcpListener::bind(DEFAULT_COLLECTOR)
        .await
        .expect("the default OTLP/HTTP address is free");
    let mut kernel = ObservedKernel::start_unconfigured(listener, &SAVING).await;
    save_a_response(&kernel.client).await;
    let reads_gauges: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT FROM leases WHERE name = 'gauges')")
            .fetch_one(&kernel.database())
            .await
            .expect("the leases are read");
    kernel.stop().await;
    assert_eq!(
        kernel.collector.requests(),
        Vec::<String>::new(),
        "the collector received nothing"
    );
    assert!(!reads_gauges, "an instance reads its gauges for nobody");
}

/// services/operations#Only the standard endpoint variable set
#[tokio::test(flavor = "multi_thread")]
async fn the_standard_endpoint_variable_alone_exports_nothing() {
    let mut kernel = ObservedKernel::start("OTEL_EXPORTER_OTLP_ENDPOINT", &["content:read"]).await;
    list_content(&kernel).await;
    kernel.stop().await;
    assert_eq!(
        kernel.collector.requests(),
        Vec::<String>::new(),
        "the collector received nothing"
    );
}

/// kernel/operations#Authenticated request
/// kernel/operations#Trace of a response save
/// kernel/operations#Start with a PNP document
///
/// A candidate answers with each kind of data the logs and telemetry may not
/// hold; the client issues a candidate session token, reads the result, and
/// exports the test; the candidate reviews the attempt; and an adaptive
/// delivery carries CAT engine credentials. Stopping the kernel scans its
/// log and exports for each, as it does for every kernel process of the
/// tests (`support::sensitive`).
#[tokio::test(flavor = "multi_thread")]
async fn no_log_or_telemetry_holds_what_it_may_not() {
    let engine = TestCatEngine::start().await;
    let mut kernel = ObservedKernel::exporting_every_second(&SCANNING, &CAT_ENGINE_VARIABLES).await;
    let client = Arc::clone(&kernel.client);
    let (attempt, test) = answer_with_sensitive_data(&client).await;
    register_parts(kernel.url());
    let issued = client.issue_token(&attempt.id).await;
    assert_eq!(issued.status, StatusCode::CREATED, "{}", issued.text());
    let token = issued.json()["token"]
        .as_str()
        .expect("a candidate session token is issued")
        .to_owned();
    assert_eq!(attempt.end().await.status, StatusCode::OK);
    let reviewed = client
        .merge_patch(
            &format!("/v1/deliveries/{}", attempt.delivery),
            &json!({ "review_policy": "responses" }),
        )
        .await;
    assert_eq!(reviewed.status, StatusCode::OK, "{}", reviewed.text());
    for answer in [
        client
            .get(&format!("/v1/attempts/{}/result", attempt.id))
            .await,
        attempt
            .get(&format!("/v1/attempts/{}/review", attempt.id), &token)
            .await,
        client
            .post_json(
                "/v1/exports",
                &json!({ "test": test, "test_version": 1 }),
                None,
            )
            .await,
    ] {
        assert_eq!(answer.status, StatusCode::OK);
    }
    deliver_adaptively(&client, &engine).await;
    for planted in [
        client.credential(),
        &attempt.token,
        &token,
        CLIENT_ID,
        CLIENT_SECRET,
        &format!("/v1/attempts/{}/item", attempt.id),
    ]
    .into_iter()
    .chain(SENT)
    {
        assert!(kernel.registers(planted), "{planted} is scanned for");
    }
    kernel.stop().await;

    let save = "POST /v1/attempts/{attempt}/items/{item_key}/responses";
    assert!(
        kernel
            .collector
            .bodies("/v1/traces")
            .iter()
            .any(|body| contains(body, save)
                && contains(body, client.tenant())
                && contains(body, &attempt.id)),
        "the trace of a response save identifies its tenant and attempt"
    );
}

#[test]
fn a_planted_secret_is_detected() {
    let secret = format!("pvk_{}_planted", "ten_01m92q2y8ffbt8t2mbbzjvzgms");
    let line = format!(
        r#"{{"level":"info","message":"request","route":"/v1/content","note":"{secret}"}}"#
    );
    let registered = Arc::new(Mutex::new(BTreeSet::from([
        secret.clone(),
        RESPONSE.to_owned(),
    ])));
    assert_eq!(disclosed(&registered, &[line.as_bytes()]), [secret]);
}
