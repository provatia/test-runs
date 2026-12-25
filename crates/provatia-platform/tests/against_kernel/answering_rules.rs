//! What an assembled test lets its candidates do at its items, how long they
//! stay at least, and the instructions they read, from its assembly to an
//! attempt.

use std::time::Duration;

use provatia_kernel_testing::candidate_request;
use provatia_platform::access::Role;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use tokio::time::sleep;

use crate::assembled_tests::{assembled, imported_items};
use crate::support::{PreviewAttempt, numbered_package, signed_in};

/// An attempt at the test assembled from `stated`, whose titles are missing
/// and whose items are named by their numbers, 1 to 4; nonlinear where it
/// states nothing else.
async fn attempt_at(stated: &Value) -> PreviewAttempt {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let items = imported_items(&instance, &session, &numbered_package("rules", 1..=4)).await;
    let mut stated = stated.clone();
    stated["title"] = json!("Listening");
    if stated["navigation_mode"].is_null() {
        stated["navigation_mode"] = json!("nonlinear");
    }
    for part in stated["parts"].as_array_mut().expect("the test parts") {
        part["title"] = json!("Listening");
        for section in part["sections"].as_array_mut().expect("the sections") {
            section["title"] = json!("Listening");
            for item in section["items"].as_array_mut().expect("the items") {
                let number = item["item"].as_u64().expect("a number");
                let place = usize::try_from(number - 1).expect("a place");
                item["item"] = json!(items[place]);
            }
        }
    }
    let test = assembled(&instance, &session, &stated).await;
    PreviewAttempt::start(&instance, &session, &test, 1).await
}

/// The answer to `body` sent to `path` of the attempt `preview` as its
/// candidate.
async fn sent(preview: &PreviewAttempt, path: &[&str], body: &Value) -> (StatusCode, Value) {
    let path = [&["v1", "attempts", &preview.attempt], path].concat();
    let answer = candidate_request(&preview.token, Method::POST, &path)
        .json(body)
        .send()
        .await
        .expect("a response from the kernel");
    let status = answer.status();
    (status, answer.json().await.unwrap_or_default())
}

/// The answer to the candidate's move to the next item.
async fn moves_on(preview: &PreviewAttempt, save: &str) -> (StatusCode, Value) {
    let from = preview.item().await["item"].clone();
    let body = json!({ "save": save, "from": from, "move": "next" });
    sent(preview, &["moves"], &body).await
}

/// platform/test-assembly#Two tries
#[tokio::test]
async fn a_candidate_tries_as_often_as_the_test_part_allows() {
    let preview = attempt_at(&json!({
        "explanations_shown": "after_each_item",
        "parts": [{ "rules": { "tries": 2 }, "sections": [{ "items": [{ "item": 1 }] }] }],
    }))
    .await;
    let submit = async |save: &str| {
        let revision = preview.item().await["revision"].clone();
        let body = json!({ "save": save, "revision": revision });
        sent(&preview, &["items", "I1", "submission"], &body).await
    };

    preview.answer("I1", "A").await;
    assert_eq!(submit("first").await.0, StatusCode::OK);
    preview.answer("I1", "B").await;
    assert_eq!(submit("second").await.0, StatusCode::OK);

    assert_eq!(submit("third").await.0, StatusCode::CONFLICT);
}

/// platform/test-assembly#Section that must be answered
#[tokio::test]
async fn a_section_whose_items_must_be_answered_is_not_passed_without_an_answer() {
    let preview = attempt_at(&json!({
        "navigation_mode": "linear",
        "explanations_shown": "after_each_item",
        "parts": [{ "sections": [
            { "items": [{ "item": 1 }] },
            { "items": [{ "item": 2 }], "rules": { "may_skip": false } },
            { "items": [{ "item": 3 }] },
        ] }],
    }))
    .await;

    preview.moved("next").await;
    let (status, refused) = moves_on(&preview, "without").await;

    assert!(status.is_client_error(), "{refused}");
    assert_eq!(preview.item().await["item"], "I2");
    preview.answer("I2", "A").await;
    preview.moved("next").await;
    assert_eq!(preview.item().await["item"], "I3");
}

/// platform/test-assembly#Thirty minutes at least
///
/// The least time is that of the test, in whichever of its test parts the
/// candidate is.
#[tokio::test]
async fn a_test_is_ended_once_its_least_time_has_passed() {
    let preview = attempt_at(&json!({
        "least_time_seconds": 12,
        "parts": [
            { "sections": [{ "items": [{ "item": 1 }] }] },
            { "sections": [{ "items": [{ "item": 2 }] }] },
        ],
    }))
    .await;
    let (status, refused) = sent(&preview, &["end"], &json!({})).await;
    assert_eq!(status, StatusCode::CONFLICT, "{refused}");
    assert_eq!(refused["code"], "minimum_time_not_elapsed");
    preview.moved("end_test_part").await;
    assert_eq!(preview.item().await["item"], "I2");

    let (status, refused) = sent(&preview, &["end"], &json!({})).await;

    assert_eq!(status, StatusCode::CONFLICT, "{refused}");
    assert_eq!(refused["code"], "minimum_time_not_elapsed");
    let left = refused["seconds_until_allowed"].as_f64().expect("a time");
    assert!(left > 0.0 && left <= 12.0, "{left}");
    sleep(Duration::from_secs_f64(left)).await;
    let (status, ended) = sent(&preview, &["end"], &json!({})).await;
    assert_eq!(status, StatusCode::OK, "{ended}");
}

/// platform/test-assembly#Instructions of a section
#[tokio::test]
async fn instructions_are_read_with_each_item_of_what_states_them() {
    let once = "<p>You hear each recording <strong>once</strong>.</p>";
    let preview = attempt_at(&json!({
        "navigation_mode": "linear",
        "instructions": "<p>Work alone.</p>",
        "parts": [{ "sections": [
            { "items": [{ "item": 1 }, { "item": 2 }], "instructions": once },
            { "items": [{ "item": 3 }] },
        ] }],
    }))
    .await;

    let mut read = Vec::new();
    for _ in 0..3 {
        let blocks = preview.item().await["rubric_blocks"].to_string();
        read.push(["Work alone.", "You hear each recording"].map(|text| blocks.contains(text)));
        moves_on(&preview, &format!("move-{}", read.len())).await;
    }

    assert_eq!(read, [[true, true], [true, true], [true, false]]);
}
