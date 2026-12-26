//! Following an attempt: its state in every response and its version, and the
//! requests that wait for a change.

use std::time::{Duration, Instant};

use reqwest::StatusCode;
use serde_json::json;

use crate::support::{CANDIDATE, CandidateAttempt, WAIT_SECONDS};

/// kernel/candidate-session#State carried by a save
#[tokio::test]
async fn a_save_carries_the_attempt_as_the_candidate_follows_it() {
    let attempt = CandidateAttempt::start().await;
    attempt.item().await;
    let saved = attempt.save("I1", "save-1", 0, "ChoiceB").await;
    assert_eq!(saved.status, StatusCode::OK);
    let saved = saved.json();
    assert_eq!(
        (
            &saved["attempt"],
            &saved["state"],
            &saved["position"],
            &saved["position_change"],
            &saved["remaining_times"]
        ),
        (
            &json!(attempt.id),
            &json!("in_progress"),
            &json!("I1"),
            &json!("started"),
            &json!([])
        )
    );
    assert_eq!(saved["version"], attempt.follow(None, 0).await["version"]);
}

/// kernel/candidate-session#Attempt and stage named by every response
#[tokio::test]
async fn every_response_to_the_candidate_names_the_attempt_and_whether_a_stage_is_awaited() {
    let attempt = CandidateAttempt::start().await;
    let viewed = attempt.item().await.json();
    let saved = attempt.save("I1", "save-1", 0, "ChoiceB").await.json();
    let state = attempt.follow(None, 0).await;
    let submitted = attempt.submit("I1", 1).await.json();
    let moved = attempt.move_from("I1", "next").await.json();
    for response in [viewed, saved, state, submitted, moved] {
        assert_eq!(
            (&response["attempt"], &response["awaiting_stage"]),
            (&json!(attempt.id), &json!(false)),
            "{response}"
        );
    }
}

/// kernel/candidate-session#Version after a move
#[tokio::test]
async fn a_move_increases_the_attempts_version_by_one() {
    let attempt = CandidateAttempt::start().await;
    attempt.item().await;
    let before = attempt.follow(None, 0).await["version"]
        .as_i64()
        .expect("the state has a version");
    assert_eq!(attempt.move_from("I1", "next").await.status, StatusCode::OK);
    let after = attempt.follow(None, 0).await;
    assert_eq!(
        (&after["position"], &after["version"]),
        (&json!("I2"), &json!(before + 1))
    );
}

/// kernel/candidate-session#Wait longer than allowed
#[tokio::test]
async fn a_wait_for_the_state_longer_than_55_seconds_is_refused() {
    let attempt = CandidateAttempt::start().await;
    let path = format!("/v1/attempts/{}/state?wait=56", attempt.id);
    let refused = attempt.get(&path, &attempt.token).await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_request"))
    );
    assert_eq!(refused.json()["errors"][0]["field"], "wait");
}

/// A change made through another connection than the waiting request's,
/// whose notification is sent after its commit, wakes it.
#[tokio::test]
async fn a_waiting_request_returns_when_the_attempt_is_ended_from_another_connection() {
    let attempt = CandidateAttempt::start_logging_statements().await;
    let status = attempt.follow(None, 0).await;
    assert_eq!(
        (&status["state"], &status["position"]),
        (&json!("in_progress"), &json!("I1"))
    );
    let seen = status["version"].as_i64().expect("the state has a version");

    let started = Instant::now();
    let (waited, ended) = tokio::join!(attempt.follow(Some(seen), WAIT_SECONDS), async {
        attempt.state_read(2).await;
        attempt.end().await
    });
    assert_eq!(ended.status, StatusCode::OK);
    assert_eq!(
        waited["state"], "completed",
        "the request reports the change"
    );
    assert!(waited["version"].as_i64().expect("the state has a version") > seen);
    assert!(
        started.elapsed() < Duration::from_secs(WAIT_SECONDS),
        "the change woke the request"
    );
}

/// kernel/attempts#Request waiting at an erasure
#[tokio::test]
async fn a_waiting_request_is_refused_as_soon_as_its_candidate_is_erased() {
    let attempt = CandidateAttempt::start_logging_statements().await;
    let seen = attempt.follow(None, 0).await["version"].clone();
    let path = format!(
        "/v1/attempts/{}/state?wait={WAIT_SECONDS}&seen={seen}",
        attempt.id
    );

    let started = Instant::now();
    let (waited, erased) = tokio::join!(attempt.get(&path, &attempt.token), async {
        attempt.state_read(2).await;
        let candidate = json!({ "candidate": CANDIDATE });
        let client = &attempt.tenant.client;
        client.post_json("/v1/erasures", &candidate, None).await
    });
    assert_eq!(erased.status, StatusCode::ACCEPTED, "{}", erased.text());
    assert_eq!(waited.status, StatusCode::NOT_FOUND, "{}", waited.text());
    assert!(
        started.elapsed() < Duration::from_secs(WAIT_SECONDS),
        "the erasure woke the request"
    );
}

/// A save, which changes neither the state nor the position, wakes no
/// waiting request, which returns the state it was given once its wait
/// elapses.
#[tokio::test]
async fn a_waiting_request_returns_unchanged_when_its_wait_elapses() {
    let attempt = CandidateAttempt::start_logging_statements().await;
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    let status = attempt.follow(None, 0).await;
    let seen = status["version"].as_i64().expect("the state has a version");

    let started = Instant::now();
    let (waited, saved) = tokio::join!(attempt.follow(Some(seen), 1), async {
        attempt.state_read(2).await;
        attempt.save("I1", "save-1", 0, "ChoiceB").await
    });
    assert_eq!(saved.status, StatusCode::OK);
    let waited_for = started.elapsed();
    assert!(
        waited_for >= Duration::from_secs(1) && waited_for < Duration::from_secs(WAIT_SECONDS),
        "the request waited the second it asked for, not {waited_for:?}"
    );
    assert_eq!(
        waited, status,
        "a save changes neither the state nor the position"
    );

    let moved = attempt.move_from("I1", "next").await;
    assert_eq!(moved.status, StatusCode::OK);
    let at_once = Instant::now();
    let changed = attempt.follow(Some(seen), WAIT_SECONDS).await;
    assert!(
        at_once.elapsed() < Duration::from_secs(WAIT_SECONDS),
        "a state changed since it was seen returns at once"
    );
    assert_eq!(changed["position"], "I2");
}
