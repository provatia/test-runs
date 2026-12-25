//! Items drawn within a delivery's exposure limit.

use std::collections::BTreeSet;
use std::sync::Arc;

use reqwest::StatusCode;
use serde_json::{Value, json};

use crate::deliveries::package_of_items;
use crate::support::documents::item;
use crate::support::operations::EVERY_SCOPE;
use crate::support::{CandidateAttempt, Tenant, assert_constant, pages_read};

/// A package of a test whose one section selects 4 of the 10 references
/// `I1` to `I10`.
fn four_of_ten() -> Vec<(String, Vec<u8>)> {
    let items: Vec<String> = (1..=10)
        .map(|n| item(&format!("q{n}"), "Planet", None))
        .collect();
    package_of_items(&items)
        .into_iter()
        .map(|(path, bytes)| {
            if path != "test.xml" {
                return (path, bytes);
            }
            let text = String::from_utf8(bytes)
                .expect("the test is UTF-8")
                .replace(
                    r#"title="Planets" visible="true">"#,
                    r#"title="Planets" visible="true"><qti-selection select="4"/>"#,
                );
            (path, text.into_bytes())
        })
        .collect()
}

/// A tenant, logging its statements, and a delivery of [`four_of_ten`]
/// with the exposure limit 40 per cent.
async fn delivered() -> (Arc<Tenant>, String) {
    delivered_as(Tenant::logging_statements(&EVERY_SCOPE).await).await
}

/// [`delivered`], as `tenant`.
async fn delivered_as(tenant: Tenant) -> (Arc<Tenant>, String) {
    let (_, delivery) = tenant
        .client
        .deliver_with(&four_of_ten(), &json!({ "exposure_limit_percent": 40 }))
        .await;
    (Arc::new(tenant), delivery)
}

/// The references the attempt presents.
async fn presented(attempt: &CandidateAttempt) -> BTreeSet<String> {
    let view = attempt.item().await.json();
    view["moves"]["items"]
        .as_array()
        .expect("the view lists the items")
        .iter()
        .map(|key| key.as_str().expect("a key").to_owned())
        .collect()
}

/// kernel/deliveries#Delivery with an exposure limit
/// kernel/deliveries#Exposure limit out of range
#[tokio::test]
async fn a_delivery_carries_an_exposure_limit_from_1_to_99_per_cent() {
    let (tenant, delivery) = delivered().await;
    let read = tenant
        .client
        .get(&format!("/v1/deliveries/{delivery}"))
        .await;
    assert_eq!(
        read.json()["exposure_limit_percent"],
        json!(40),
        "{}",
        read.text()
    );
    let import = tenant.client.import(&four_of_ten()).await.json();
    for percent in [0, 100] {
        let created = tenant
            .client
            .post_json(
                "/v1/deliveries",
                &json!({
                    "test": import["tests"][0]["id"],
                    "test_version": import["tests"][0]["version"],
                    "exposure_limit_percent": percent,
                }),
                None,
            )
            .await;
        assert_eq!(
            created.status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{percent}"
        );
        assert_eq!(
            created.json()["errors"][0]["field"],
            json!("/exposure_limit_percent"),
            "{percent}"
        );
    }
    let listed: Value = tenant.client.get("/v1/deliveries").await.json();
    assert_eq!(listed["data"].as_array().map(Vec::len), Some(1));
}

/// kernel/deliveries#Second attempt draws other items
#[tokio::test]
async fn the_second_attempt_of_a_delivery_within_40_per_cent_presents_none_of_the_firsts_items() {
    let (tenant, delivery) = delivered().await;
    let first = CandidateAttempt::start_through(tenant.clone(), &delivery, "candidate-1").await;
    let second = first.start_for("candidate-2").await;
    let (first, second) = (presented(&first).await, presented(&second).await);
    assert_eq!((first.len(), second.len()), (4, 4));
    assert!(first.is_disjoint(&second), "{first:?} and {second:?}");
}

/// kernel/deliveries#Two attempts started at once
#[tokio::test]
async fn attempts_started_at_once_are_drawn_one_after_another() {
    for _ in 0..4 {
        let (tenant, delivery) = delivered().await;
        let (first, second) = tokio::join!(
            CandidateAttempt::start_through(tenant.clone(), &delivery, "candidate-1"),
            CandidateAttempt::start_through(tenant.clone(), &delivery, "candidate-2"),
        );
        let (first, second) = (presented(&first).await, presented(&second).await);
        assert!(first.is_disjoint(&second), "{first:?} and {second:?}");
    }
}

/// A start within an exposure limit reads and writes as much after 20
/// attempts as after 1: the counts grow with the test's items alone.
#[tokio::test]
async fn a_start_within_an_exposure_limit_costs_the_same_after_many_attempts() {
    // The plans logged give the pages read.
    let (tenant, delivery) = delivered_as(Tenant::logging_plans(&EVERY_SCOPE).await).await;
    let first = CandidateAttempt::start_through(tenant.clone(), &delivery, "candidate-0").await;
    let (_, early) = tenant.statements_of(first.start_for("candidate-1")).await;
    for n in 2..20 {
        first.start_for(&format!("candidate-{n}")).await;
    }
    let (_, late) = tenant.statements_of(first.start_for("candidate-20")).await;
    assert_constant("a start", &early, &late);
    assert!(pages_read(&early) > 0, "a start reads no page");
    assert!(
        pages_read(&late) <= pages_read(&early) + 2,
        "{} pages and then {}",
        pages_read(&early),
        pages_read(&late)
    );
}

/// kernel/deliveries#Removal completed
#[tokio::test]
async fn a_deleted_delivery_with_an_exposure_limit_is_removed_with_its_counts() {
    let (tenant, delivery) = delivered().await;
    let attempt = CandidateAttempt::start_through(tenant.clone(), &delivery, "candidate-1").await;
    assert_eq!(attempt.end().await.status, StatusCode::OK);
    let deleted = tenant
        .client
        .delete(&format!("/v1/deliveries/{delivery}"))
        .await;
    assert_eq!(deleted.status, StatusCode::ACCEPTED, "{}", deleted.text());
    let events = tenant
        .client
        .events("delivery.deleted,delivery.removed", |events| {
            events.len() == 2
        })
        .await;
    let removed: Vec<(&Value, &Value)> = events
        .iter()
        .map(|event| (&event["type"], &event["resource"]["id"]))
        .collect();
    assert_eq!(
        removed,
        [
            (&json!("delivery.deleted"), &json!(delivery)),
            (&json!("delivery.removed"), &json!(delivery)),
        ]
    );
}
