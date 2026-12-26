//! A stand-in kernel that holds the results of an examination.

use axum::extract::RawQuery;
use axum::routing::MethodRouter;
use axum::{Json, Router};
use reqwest::Url;
use serde_json::{Value, json};

/// A kernel that answers for the results of a delivery with `results`, and to
/// everything else with [`description`].
pub(crate) fn kernel_with_results(results: MethodRouter) -> Router {
    Router::new()
        .route("/v1/deliveries/{delivery}/results", results)
        .fallback(async || Json(description()))
}

/// The description of a test of no items, which lets a review show solutions.
pub(crate) fn description() -> Value {
    json!({
        "title": "Mars", "qti_identifier": "mars", "root": "rot_01m92px12qfcma3avvey6jgs5a",
        "path": "test.xml", "outcomes": [], "interactions": [], "context_variables": [],
        "adaptive_sections": [], "features": [], "vendor_extensions": [], "plays_sound": false,
        "items": [],
        "structure": { "time_limits": {}, "shows_solutions": true, "parts": [] },
    })
}

/// A page of the final results of the attempts that the request names, 100 at
/// most as the kernel takes them, each with the `SCORE` that `score` gives its
/// attempt.
pub(crate) fn final_results(RawQuery(query): RawQuery, score: impl Fn(&str) -> f64) -> Json<Value> {
    let mut asked = Url::parse("http://kernel.example").expect("a URL");
    asked.set_query(query.as_deref());
    let attempts: Vec<String> = asked
        .query_pairs()
        .filter(|(name, _)| name == "attempts")
        .flat_map(|(_, attempts)| attempts.split(',').map(str::to_owned).collect::<Vec<_>>())
        .collect();
    assert!(attempts.len() <= 100, "the kernel takes 100 attempts");
    let results: Vec<Value> = attempts
        .into_iter()
        .map(|attempt| {
            let score = score(&attempt);
            json!({
                "attempt": attempt, "delivery": "dlv_1", "scored_test_version": 1,
                "status": "final", "revision": 1,
                "reason": "completion", "revised_at": "2027-01-11T09:41:07Z",
                "completed_at": "2027-01-11T09:41:07Z",
                "test_outcomes": { "SCORE": { "base": { "float": score } } },
            })
        })
        .collect();
    Json(json!({ "data": results, "next_cursor": null }))
}
