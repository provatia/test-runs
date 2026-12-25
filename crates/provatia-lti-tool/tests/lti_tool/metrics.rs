//! The metrics and traces the tool's executable exports to a stand-in
//! collector, and the trace context its log records name.

use std::time::Duration;

use opentelemetry_proto::tonic::common::v1::KeyValue;
use opentelemetry_proto::tonic::common::v1::any_value::Value as Attribute;
use opentelemetry_proto::tonic::metrics::v1::metric::Data;
use opentelemetry_proto::tonic::metrics::v1::number_data_point::Value as Number;
use provatia_lti_tool::configuration;
use provatia_lti_tool_testing::Installation;
use provatia_service_testing::{StandIn, http_client, metric_data};
use provatia_test_learning_platform::{Browser, LaunchRequest, Role};
use reqwest::StatusCode;
use serde_json::Value;
use tokio::task::JoinSet;

use crate::support::{KERNEL, UNUSED_CREDENTIAL};

/// The media type of an OTLP/HTTP export's answer, which the stand-in
/// collector answers with.
const COLLECTOR_MEDIA_TYPE: &str = "application/x-protobuf";

/// A `traceparent` of W3C Trace Context, section 3.2: version 00, a trace
/// identifier, a parent identifier, and the sampled flag.
const TRACEPARENT: &str = "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01";

/// The tool's executable exporting to `collector` every second.
async fn exporting_tool(collector: &StandIn) -> Installation {
    let endpoint = collector.url().to_string();
    Installation::serve_executable(
        KERNEL,
        UNUSED_CREDENTIAL,
        env!("CARGO_BIN_EXE_provatia-lti-tool"),
        &[
            (configuration::OTLP_ENDPOINT, endpoint.as_str()),
            ("OTEL_METRIC_EXPORT_INTERVAL", "1000"),
        ],
    )
    .await
    .0
}

/// Whether the attribute `key` of `attributes` is the text `value`.
fn has_text(attributes: &[KeyValue], key: &str, value: &str) -> bool {
    attributes.iter().any(|attribute| {
        attribute.key == key
            && matches!(
                attribute.value.as_ref().and_then(|value| value.value.as_ref()),
                Some(Attribute::StringValue(text)) if text == value
            )
    })
}

/// Whether `collector` has received a data point of the metric `name` with
/// the attribute `key` set to `value`.
fn exported(collector: &StandIn, name: &str, key: &str, value: &str) -> bool {
    metric_data(collector, name).iter().any(|data| match data {
        Data::Sum(sum) => sum
            .data_points
            .iter()
            .any(|point| has_text(&point.attributes, key, value)),
        Data::Histogram(histogram) => histogram
            .data_points
            .iter()
            .any(|point| has_text(&point.attributes, key, value)),
        _ => false,
    })
}

/// Whether `collector` has received a value of the gauge `name`.
fn gauged(collector: &StandIn, name: &str) -> bool {
    metric_data(collector, name)
        .iter()
        .any(|data| matches!(data, Data::Gauge(gauge) if !gauge.data_points.is_empty()))
}

/// Waits until `ready` holds, reading it every 100 ms until a deadline of
/// 20 seconds; the collector notifies no one of an export.
async fn until(mut ready: impl FnMut() -> bool) -> bool {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
    while !ready() {
        if tokio::time::Instant::now() >= deadline {
            return false;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    true
}

/// lti/tool#Telemetry exported
#[tokio::test]
async fn launches_publications_requests_and_waiting_scores_are_exported() {
    let collector = StandIn::start(StatusCode::OK, COLLECTOR_MEDIA_TYPE, Vec::new()).await;
    let tool = exporting_tool(&collector).await;
    // A launch needs a kernel and the player's bundle, which this suite runs without.
    sqlx::query(
        "WITH launched AS (
             INSERT INTO attempts (attempt_id, registration_id, subject, created_at)
             SELECT 'att_01m92qk88xekcvsskd1yrmwf1d', registration_id, 'learner-1', now() FROM registrations
             RETURNING *
         )
         INSERT INTO pending_scores
             (registration_id, deployment_id, line_item, subject, attempt_id, occurred_at)
         SELECT registration_id, 'deployment-1', 'https://platform.example/lineitems/7/lineitem',
                subject, attempt_id, now()
         FROM launched",
    )
    .execute(&tool.database.pool)
    .await
    .expect("a waiting score");
    let launch_url =
        tool.platform
            .launch_url(&LaunchRequest::of("learner-1", "link-1", Role::Learner));
    let browser = Browser::new();
    let page = browser.open(launch_url.clone()).await.expect("a page");
    // The link is bound to no delivery, once the launch is validated.
    assert_eq!(page.status, StatusCode::NOT_FOUND, "{}", page.body);
    let mut forged = browser.submission(launch_url).await.expect("a form");
    for (name, value) in &mut forged.fields {
        if name == "id_token" {
            "a.b.c".clone_into(value);
        }
    }
    let page = browser.submit(&forged).await.expect("a page");
    assert_eq!(page.status, StatusCode::UNAUTHORIZED, "{}", page.body);

    let launches = "provatia.lti.launches";
    for outcome in ["accepted", "invalid_token"] {
        assert!(
            until(|| exported(&collector, launches, "provatia.lti.launch.outcome", outcome)).await,
            "{launches} counts a launch as {outcome}"
        );
    }
    // The kernel cannot be reached, so the waiting score's publication is
    // retried.
    let publications = "provatia.lti.score.publications";
    assert!(
        until(|| exported(
            &collector,
            publications,
            "provatia.lti.publication.outcome",
            "retried"
        ))
        .await,
        "{publications} is exported"
    );
    let requests = "http.server.request.duration";
    assert!(
        until(|| exported(&collector, requests, "http.route", "/launch")).await,
        "{requests} is exported"
    );
    for gauge in [
        "provatia.lti.scores.pending",
        "provatia.lti.scores.pending.oldest_age",
    ] {
        assert!(
            until(|| gauged(&collector, gauge)).await,
            "{gauge} is exported"
        );
    }
}

/// lti/tool#Database connections in use
#[tokio::test]
async fn the_share_of_the_pool_that_logins_hold_is_exported() {
    let collector = StandIn::start(StatusCode::OK, COLLECTOR_MEDIA_TYPE, Vec::new()).await;
    let tool = exporting_tool(&collector).await;
    // Each login holds a connection while it waits to be kept.
    let mut holder = tool.database.pool.begin().await.expect("a transaction");
    sqlx::query("LOCK TABLE pending_logins")
        .execute(&mut *holder)
        .await
        .expect("the table is locked");
    let mut logins = JoinSet::new();
    for _ in 0..4 {
        let launch = LaunchRequest::of("learner-1", "link-1", Role::Learner);
        let url = tool.platform.launch_url(&launch);
        logins.spawn(async move { Browser::new().open(url).await.expect("a page") });
    }

    let exported = until(|| {
        metric_data(&collector, "provatia.db.client.connection.utilization")
            .into_iter()
            .filter_map(|data| match data {
                Data::Gauge(gauge) => Some(gauge.data_points),
                _ => None,
            })
            .flatten()
            .any(|point| {
                point.value == Some(Number::AsDouble(0.4))
                    && has_text(&point.attributes, "db.client.connection.pool.name", "main")
            })
    })
    .await;

    holder.rollback().await.expect("the table is released");
    // A login that was held for too long is refused, and one that was not is
    // answered: which of the two is not asked here.
    logins.join_all().await;
    assert!(exported, "4 connections of 10 are in use");
}

/// lti/tool#Trace context of a request
#[tokio::test]
async fn a_requests_log_record_names_the_trace_its_traceparent_carries() {
    let (tool, _) = Installation::serve_executable(
        KERNEL,
        UNUSED_CREDENTIAL,
        env!("CARGO_BIN_EXE_provatia-lti-tool"),
        &[],
    )
    .await;
    let status = http_client()
        .get(tool.configuration.public_urls.configuration.clone())
        .header("traceparent", TRACEPARENT)
        .send()
        .await
        .expect("a response")
        .status();
    assert_eq!(status, StatusCode::OK);
    let recorded = || {
        tool.logs().lines().any(|line| {
            serde_json::from_str::<Value>(line).is_ok_and(|record| {
                record["message"] == "request"
                    && record["route"] == "/configuration"
                    && record["trace_id"] == "4bf92f3577b34da6a3ce929d0e0e4736"
            })
        })
    };
    assert!(until(recorded).await, "{}", tool.logs());
}
