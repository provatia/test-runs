//! What the assessment platform exports to a stand-in collector.

use std::time::{Duration, Instant};

use opentelemetry_proto::tonic::common::v1::KeyValue;
use opentelemetry_proto::tonic::common::v1::any_value::Value as Attribute;
use opentelemetry_proto::tonic::metrics::v1::metric::Data;
use opentelemetry_proto::tonic::metrics::v1::number_data_point::Value as Number;
use provatia_service_testing::{StandIn, metric_data};
use reqwest::StatusCode;

/// How long the exports are read again until they hold what is expected.
pub(crate) const EXPORT_DEADLINE: Duration = Duration::from_secs(30);

/// A collector, which answers each export with the media type of
/// OTLP/HTTP's answers.
pub(crate) async fn collector() -> StandIn {
    StandIn::start(StatusCode::OK, "application/x-protobuf", Vec::new()).await
}

/// The latest value of the metric `name` the collector received, a
/// counter's sum or a gauge's value, for the data point that has
/// `attribute`, its key and its text, if one is given.
pub(crate) fn latest(
    collector: &StandIn,
    name: &str,
    attribute: Option<(&str, &str)>,
) -> Option<f64> {
    metric_data(collector, name)
        .into_iter()
        .flat_map(|data| match data {
            Data::Sum(sum) => sum.data_points,
            Data::Gauge(gauge) => gauge.data_points,
            _ => Vec::new(),
        })
        .filter(|point| attribute.is_none_or(|(key, text)| has_text(&point.attributes, key, text)))
        .filter_map(|point| match point.value? {
            // The counts of the tests are far below 2^53, which a float
            // holds exactly.
            #[expect(clippy::cast_precision_loss)]
            Number::AsInt(value) => Some(value as f64),
            Number::AsDouble(value) => Some(value),
        })
        .next_back()
}

/// Whether the attribute `key` of `attributes` is the text `value`.
fn has_text(attributes: &[KeyValue], key: &str, value: &str) -> bool {
    attributes.iter().any(|attribute| {
        attribute.key == key
            && matches!(
                attribute.value.as_ref().and_then(|any| any.value.as_ref()),
                Some(Attribute::StringValue(text)) if text == value
            )
    })
}

/// Waits until the collector holds `expected` as the latest value of the
/// metric `name` for `attribute`, and returns the latest value it holds.
pub(crate) async fn latest_once(
    collector: &StandIn,
    name: &str,
    attribute: Option<(&str, &str)>,
    expected: f64,
) -> Option<f64> {
    let deadline = Instant::now() + EXPORT_DEADLINE;
    loop {
        let value = latest(collector, name, attribute);
        if value == Some(expected) || Instant::now() >= deadline {
            return value;
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
}
