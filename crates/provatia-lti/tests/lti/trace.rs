//! The trace context of the requests the library sends, by which an operator
//! follows a launch into the learning platform.

use axum::Router;
use axum::http::HeaderMap;
use axum::routing::get;
use opentelemetry::propagation::text_map_propagator::FieldIter;
use opentelemetry::propagation::{Extractor, Injector, TextMapPropagator};
use opentelemetry::{Context, global};
use provatia_lti::KeySetCache;
use provatia_service_testing::{LocalServer, http_client, seconds_since_epoch};
use serde_json::{Value, json};
use tokio::sync::mpsc;

use crate::support::KEYS;

/// The trace context of every request of this process.
const TRACEPARENT: &str = "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01";

/// A propagator whose current trace context is always [`TRACEPARENT`].
#[derive(Debug)]
struct OneTrace;

impl TextMapPropagator for OneTrace {
    fn inject_context(&self, _: &Context, injector: &mut dyn Injector) {
        injector.set("traceparent", TRACEPARENT.to_owned());
    }

    fn extract_with_context(&self, context: &Context, _: &dyn Extractor) -> Context {
        context.clone()
    }

    fn fields(&self) -> FieldIter<'_> {
        FieldIter::new(&[])
    }
}

/// lti/tool#Trace context of a request the tool makes
#[tokio::test]
async fn a_fetch_of_a_key_set_carries_the_current_trace_context() {
    global::set_text_map_propagator(OneTrace);
    let (received, mut fetches) = mpsc::unbounded_channel();
    let answer = move |headers: HeaderMap| {
        let received = received.clone();
        async move {
            let carried = headers.get("traceparent").cloned();
            received.send(carried).expect("the test goes on");
            "{}"
        }
    };
    let server = LocalServer::start(async { Router::new().route("/", get(answer)) }).await;
    let [key, _] = &*KEYS;
    let token = key
        .sign(&json!({ "exp": seconds_since_epoch() + 300 }))
        .expect("a signed token");
    KeySetCache::new(http_client())
        .verify::<Value>(server.url(), &token)
        .await
        .expect_err("no key set");
    let carried = fetches.recv().await.expect("a fetch");
    assert_eq!(carried.expect("a trace context"), TRACEPARENT);
}
