//! The end of an item's time in a test part navigated in linear mode: the
//! move the kernel makes, and the end it offers where a minimum time holds
//! that move back.

use std::time::Duration;

use reqwest::StatusCode;
use serde_json::{Value, json};

use crate::support::{CandidateAttempt, attempt_uuid, intervene, poll};

/// The planets test in two linear parts whose items are submitted together:
/// `P1` of `I1` and `I2`, and `P2` of `I3` in the section `S2`, each item
/// reference allowing the seconds `limits` gives it, or no limit for `None`.
fn timed_items(limits: [Option<u32>; 3]) -> Vec<(String, Vec<u8>)> {
    with_limits(
        &limits.map(|limit| {
            limit.map(|seconds| format!(r#"<qti-time-limits max-time="{seconds}"/>"#))
        }),
    )
}

/// The test of [`timed_items`], each item reference holding the time
/// limits `limits` gives it, or none for `None`.
fn with_limits(limits: &[Option<String>; 3]) -> Vec<(String, Vec<u8>)> {
    let reference = |identifier: &str, file: &str, limits: &Option<String>| {
        let limits = limits.as_deref().unwrap_or_default();
        format!(
            r#"<qti-assessment-item-ref identifier="{identifier}" href="items/{file}">{limits}</qti-assessment-item-ref>"#
        )
    };
    let parts = format!(
        r#"<qti-test-part identifier="P1" navigation-mode="linear" submission-mode="simultaneous">
    <qti-assessment-section identifier="S1" title="Planets" visible="true">
      {}{}
    </qti-assessment-section>
  </qti-test-part>
  <qti-test-part identifier="P2" navigation-mode="linear" submission-mode="simultaneous">
    <qti-assessment-section identifier="S2" title="Moons" visible="true">
      {}
    </qti-assessment-section>
  </qti-test-part>"#,
        reference("I1", "item-1.xml", &limits[0]),
        reference("I2", "item-2.xml", &limits[1]),
        reference("I3", "item-3.xml", &limits[2]),
    );
    provatia_service_testing::content::files()
        .into_iter()
        .map(|(name, bytes)| {
            if name != "test.xml" {
                return (name, bytes);
            }
            let text = String::from_utf8(bytes).expect("the file is UTF-8");
            let start = text
                .find("<qti-test-part")
                .expect("the test has a test part");
            let end = text.find("</qti-test-part>").expect("the test part ends")
                + "</qti-test-part>".len();
            let mut edited = text;
            edited.replace_range(start..end, &parts);
            (name, edited.into_bytes())
        })
        .collect()
}

/// An attempt of `files`, at its first item, presented.
async fn presented(files: &[(String, Vec<u8>)]) -> CandidateAttempt {
    let attempt = CandidateAttempt::start_of_package(files).await;
    assert_eq!(attempt.view().await["item"], "I1");
    attempt
}

/// The plan index of the item the database stores `attempt` at, `None`
/// once it has ended, and its state, once the kernel has moved it for an
/// elapsed time limit, or as last read. A request would apply the limit
/// itself, so only the stored attempt shows that the kernel moved on
/// without waiting for the candidate.
async fn moved_by_time(attempt: &CandidateAttempt) -> (Option<i32>, String) {
    let (position, change, state): (Option<i32>, String, String) = poll(
        async || {
            sqlx::query_as(
                "SELECT position, position_change, state FROM attempts WHERE attempt_id = $1",
            )
            .bind(attempt_uuid(&attempt.id))
            .fetch_one(&attempt.tenant.database())
            .await
            .expect("the attempt is read")
        },
        |(_, change, _): &(Option<i32>, String, String)| change == "time_limit_elapsed",
    )
    .await;
    assert_eq!(change, "time_limit_elapsed", "the kernel moves on");
    (position, state)
}

/// kernel/candidate-session#Item whose time runs out
#[tokio::test]
async fn the_kernel_moves_the_candidate_on_when_the_time_of_their_item_ends() {
    let attempt = presented(&timed_items([Some(1), None, None])).await;
    assert_eq!(
        moved_by_time(&attempt).await,
        (Some(1), "in_progress".to_owned())
    );
    assert_eq!(attempt.view().await["item"], "I2");
    let trail = attempt.trail(50).await;
    let navigated: Vec<(&Value, &Value)> = trail
        .iter()
        .filter(|entry| entry["kind"] == "navigated")
        .map(|entry| (&entry["actor"], &entry["item"]))
        .collect();
    assert_eq!(navigated, [(&json!({ "kind": "kernel" }), &json!("I2"))]);
}

/// kernel/candidate-session#Item open for a late submission
#[tokio::test]
async fn an_item_open_for_a_late_submission_holds_the_candidate_once_its_time_ends() {
    let late = r#"<qti-time-limits max-time="1" allow-late-submission="true"/>"#;
    let attempt = presented(&with_limits(&[Some(late.to_owned()), None, None])).await;
    let ended = poll(
        async || attempt.follow(None, 0).await,
        |state| {
            state["remaining_times"]
                .as_array()
                .is_some_and(|times| times.iter().any(|time| time["seconds"] == json!(0.0)))
        },
    )
    .await;
    assert_eq!(ended["position"], "I1", "{ended}");
    let view = attempt.view().await;
    assert_eq!(view["item_state"], "interacting", "{view}");
    let saved = attempt.save("I1", "late-1", 0, "ChoiceA").await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
}

/// kernel/candidate-session#Candidate's own move after the kernel's
#[tokio::test]
async fn a_move_from_the_item_whose_time_ended_after_the_kernel_moved_on_is_refused() {
    let attempt = presented(&timed_items([Some(1), None, None])).await;
    moved_by_time(&attempt).await;
    let refused = attempt.move_from("I1", "next").await;
    assert_eq!(
        (refused.status, &refused.json()["code"]),
        (StatusCode::CONFLICT, &json!("stale_position"))
    );
    assert_eq!(attempt.follow(None, 0).await["position"], "I2");
}

/// kernel/candidate-session#Suspended when the item's time would end
#[tokio::test]
async fn an_item_whose_time_would_end_during_a_suspension_moves_on_after_the_resumption() {
    let attempt =
        CandidateAttempt::start_with_own_clock(&timed_items([Some(600), None, None])).await;
    assert_eq!(attempt.view().await["item"], "I1");
    let client = &attempt.tenant.client;
    let suspended = intervene(client, &attempt.id, "suspension", None).await;
    assert_eq!(suspended.status, StatusCode::OK, "{}", suspended.text());
    attempt.pass(Duration::from_hours(1)).await;
    assert_eq!(attempt.follow(None, 0).await["position"], "I1");
    let resumed = intervene(client, &attempt.id, "resumption", None).await;
    assert_eq!(resumed.status, StatusCode::OK, "{}", resumed.text());
    assert_eq!(attempt.view().await["item_state"], "interacting");
    attempt.pass(Duration::from_mins(10)).await;
    assert_eq!(moved_by_time(&attempt).await.0, Some(1));
}

/// kernel/candidate-session#Last item of a part
#[tokio::test]
async fn the_end_of_the_last_item_of_a_part_moves_the_candidate_to_the_next_part() {
    let attempt = presented(&timed_items([None, Some(1), None])).await;
    let moved = attempt.move_from("I1", "next").await;
    assert_eq!(moved.json()["item"], "I2", "{}", moved.text());
    assert_eq!(moved_by_time(&attempt).await.0, Some(2));
    assert_eq!(attempt.follow(None, 0).await["position"], "I3");
}

/// kernel/candidate-session#Last item of the test
#[tokio::test]
async fn the_end_of_the_last_item_of_the_test_completes_the_attempt() {
    let attempt = presented(&timed_items([None, None, Some(1)])).await;
    for (from, to) in [("I1", "I2"), ("I2", "I3")] {
        let moved = attempt.move_from(from, "next").await;
        assert_eq!(moved.json()["item"], to, "{}", moved.text());
    }
    assert_eq!(
        moved_by_time(&attempt).await,
        (None, "completed".to_owned())
    );
}

/// kernel/candidate-session#Last item closed
#[tokio::test]
async fn the_last_item_closed_while_a_minimum_time_holds_the_end_offers_it_once_that_has_passed() {
    let files: Vec<(String, Vec<u8>)> = timed_items([None, None, Some(1)])
        .into_iter()
        .map(|(name, bytes)| {
            if name != "test.xml" {
                return (name, bytes);
            }
            let text = String::from_utf8(bytes).expect("the file is UTF-8");
            let opening =
                r#"<qti-assessment-section identifier="S2" title="Moons" visible="true">"#;
            let held = text.replace(
                opening,
                &format!(r#"{opening}<qti-time-limits min-time="3"/>"#),
            );
            (name, held.into_bytes())
        })
        .collect();
    let attempt = presented(&files).await;
    for (from, to) in [("I1", "I2"), ("I2", "I3")] {
        let moved = attempt.move_from(from, "next").await;
        assert_eq!(moved.json()["item"], to, "{}", moved.text());
    }
    let closed = poll(
        async || attempt.view().await,
        |view| view["item_state"] == "closed",
    )
    .await;
    assert_eq!(attempt.follow(None, 0).await["position"], "I3");
    let offered = poll(
        async || attempt.view().await,
        |view| view["moves"]["end_test"] == true,
    )
    .await;
    let moves = &offered["moves"];
    assert_eq!(
        (
            &closed["moves"]["end_test"],
            &moves["next_ends_test"],
            &moves["end_test"],
            &moves["next_needs_response"]
        ),
        (&json!(false), &json!(true), &json!(true), &json!(false)),
        "{offered}"
    );
    let ended = attempt.end().await;
    assert_eq!(ended.status, StatusCode::OK, "{}", ended.text());
    assert_eq!(attempt.follow(None, 0).await["state"], "completed");
}
