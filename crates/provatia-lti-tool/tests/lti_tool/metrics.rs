//! The metrics and traces the tool's executable exports to a stand-in
//! collector.

use opentelemetry_proto::tonic::common::v1::KeyValue;
use opentelemetry_proto::tonic::common::v1::any_value::Value as Attribute;
use opentelemetry_proto::tonic::metrics::v1::metric::Data;
use opentelemetry_proto::tonic::metrics::v1::number_data_point::Value as Number;
use provatia_lti_tool::configuration;
use provatia_lti_tool_testing::Installation;
use provatia_service_testing::{StandIn, metric_data};
use provatia_test_learning_platform::{Browser, LaunchRequest, Role};
use reqwest::StatusCode;

use crate::support::{KERNEL, UNUSED_CREDENTIAL, until};

/// The media type of an OTLP/HTTP export's answer, which the stand-in
/// collector answers with.
const COLLECTOR_MEDIA_TYPE: &str = "application/x-protobuf";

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

/// A tool that cannot read the scores waiting says so in its log.
///
/// lti/operations#Tool without a collector
#[tokio::test]
async fn the_scores_waiting_are_read_for_a_collector_alone() {
    let collector = StandIn::start(StatusCode::OK, COLLECTOR_MEDIA_TYPE, Vec::new()).await;
    let mut tool = exporting_tool(&collector).await;
    sqlx::raw_sql("REVOKE SELECT ON pending_scores FROM provatia_lti_directory")
        .execute(&tool.database.pool)
        .await
        .expect("the right is revoked");
    let executable = env!("CARGO_BIN_EXE_provatia-lti-tool");
    let endpoint = collector.url().to_string();
    let failed = "the scores waiting to be published cannot be read";
    tool.kill();
    let exporting = [(configuration::OTLP_ENDPOINT, endpoint.as_str())];
    tool.serve_again(executable, &exporting).await;
    until(async || tool.logs().contains(failed)).await;
    tool.kill();
    tool.serve_again(executable, &[]).await;
    assert!(!tool.logs().contains(failed), "{}", tool.logs());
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

/// Whether `collector` has received an age of the oldest score waiting that
/// `expected` holds for.
fn aged(collector: &StandIn, expected: impl Fn(f64) -> bool) -> bool {
    metric_data(collector, "provatia.lti.scores.pending.oldest_age")
        .iter()
        .filter_map(|data| match data {
            Data::Gauge(gauge) => Some(&gauge.data_points),
            _ => None,
        })
        .flatten()
        .any(|point| matches!(point.value, Some(Number::AsDouble(age)) if expected(age)))
}

/// lti/operations#Telemetry exported
#[tokio::test]
async fn launches_publications_requests_and_waiting_scores_are_exported() {
    let collector = StandIn::start(StatusCode::OK, COLLECTOR_MEDIA_TYPE, Vec::new()).await;
    let tool = exporting_tool(&collector).await;
    until(async || aged(&collector, |age| age == 0.0)).await;
    // A launch needs a kernel and the player's bundle, which this suite runs without.
    sqlx::query(
        "WITH launched AS (
             INSERT INTO attempts (attempt_id, registration_id, delivery_id, subject, created_at)
             SELECT 'att_01m92qk88xekcvsskd1yrmwf1d', registration_id, 'dlv_1', 'learner-1', now()
             FROM registrations
             RETURNING *
         )
         INSERT INTO pending_scores
             (registration_id, deployment_id, line_item, subject, attempt_id, occurred_at)
         SELECT registration_id, 'deployment-1', 'https://platform.example/lineitems/7/lineitem',
                subject, attempt_id, now() - interval '2 days'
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
    // First from a browser that kept no cookie of the login, and last from the
    // page loaded again.
    for browser in [&Browser::new(), &browser, &browser] {
        let page = browser.submit(&forged).await.expect("a page");
        assert_eq!(page.status, StatusCode::UNAUTHORIZED, "{}", page.body);
    }

    let launches = "provatia.lti.launches";
    let outcome = "provatia.lti.launch.outcome";
    for counted in ["accepted", "state_mismatch", "invalid_token", "no_login"] {
        until(async || exported(&collector, launches, outcome, counted)).await;
    }
    // The kernel cannot be reached, so the waiting score's publication is
    // retried.
    let publications = "provatia.lti.score.publications";
    let outcome = "provatia.lti.publication.outcome";
    until(async || exported(&collector, publications, outcome, "retried")).await;
    let requests = "http.server.request.duration";
    until(async || exported(&collector, requests, "http.route", "/launch")).await;
    // It waits since now, though its result is older.
    until(async || aged(&collector, |age| age > 0.0 && age < 3600.0)).await;
}
