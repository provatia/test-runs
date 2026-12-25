//! The trace context of the requests the library sends.

use opentelemetry::global;
use opentelemetry_http::HeaderInjector;
use reqwest::header::HeaderMap;

/// The headers that carry the current trace context to the receiver of a
/// request, as the global propagator of the OpenTelemetry API writes them:
/// none unless the application installs one, such as W3C Trace Context's.
pub(crate) fn trace_headers() -> HeaderMap {
    let mut headers = HeaderMap::new();
    global::get_text_map_propagator(|propagator| {
        propagator.inject(&mut HeaderInjector(&mut headers));
    });
    headers
}
