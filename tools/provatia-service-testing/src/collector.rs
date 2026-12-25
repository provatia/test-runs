//! What a stand-in OpenTelemetry collector received.

use opentelemetry_proto::tonic::collector::metrics::v1::ExportMetricsServiceRequest;
use opentelemetry_proto::tonic::metrics::v1::metric::Data;
use prost::Message;

use crate::StandIn;

/// The data of the metric `name` in every OTLP/HTTP metric export
/// `collector` has received, in the order received.
///
/// # Panics
///
/// Panics if an export is not an OTLP metric export in protobuf.
#[must_use]
pub fn metric_data(collector: &StandIn, name: &str) -> Vec<Data> {
    collector
        .bodies("/v1/metrics")
        .iter()
        .map(|body| {
            ExportMetricsServiceRequest::decode(body.as_ref()).expect("an export is protobuf")
        })
        .flat_map(|request| request.resource_metrics)
        .flat_map(|resource| resource.scope_metrics)
        .flat_map(|scope| scope.metrics)
        .filter(|metric| metric.name == name)
        .filter_map(|metric| metric.data)
        .collect()
}
