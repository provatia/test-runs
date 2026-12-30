//! What ending an item and an attempt records.

use std::sync::Arc;

use provatia_qti::{Identifier, Single, VariableValue};
use provatia_qti_runtime::ItemState;
use provatia_service_testing::LogCapture;
use provatia_test_cat_engine::TestCatEngine;
use reqwest::StatusCode;
use serde_json::{Value, json};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::candidate::stored_item_sessions;
use crate::support::adaptive::{
    adaptive_package, adaptive_section, adaptive_tenant, answer_and_move, engine_credentials,
    presented,
};
use crate::support::documents::{first_asking_nothing, gaps_filled, notes};
use crate::support::{
    CANDIDATE, CandidateAttempt, attempt_uuid, choice, end_now, float, intervene, poll, unanswered,
};

/// kernel/candidate-session#Submission computes outcomes
#[tokio::test]
async fn submitting_an_item_computes_its_outcomes() {
    let attempt = CandidateAttempt::start().await;
    attempt.item().await;
    attempt.save("I1", "save-1", 0, "ChoiceB").await;
    let submitted = attempt.submit("I1", 1).await;
    assert_eq!(submitted.status, StatusCode::OK);
    let submitted = submitted.json();
    assert_eq!(
        (
            &submitted["item"],
            &submitted["revision"],
            &submitted["item_state"],
            &submitted["responses"]
        ),
        (
            &json!("I1"),
            &json!(2),
            &json!("closed"),
            &choice("ChoiceB")
        )
    );
    assert_eq!(submitted["test_feedback"], json!([]));
    let sessions = stored_item_sessions(&attempt).await;
    assert_eq!(
        sessions[0].variable(&Identifier::from_static("SCORE")),
        Some(VariableValue::Single(Single::Float(1.0))),
        "response processing scored the correct choice"
    );
}

/// kernel/attempts#Candidate ends the attempt
#[tokio::test]
async fn ending_the_attempt_closes_its_item_sessions() {
    let attempt = CandidateAttempt::start().await;
    attempt.item().await;
    attempt.move_from("I1", "next").await;
    attempt.save("I1", "save-1", 0, "ChoiceB").await;
    let ended = attempt.end().await;
    assert_eq!(ended.status, StatusCode::OK);
    assert_eq!(
        ended.json(),
        json!({
            "attempt": attempt.id,
            "state": "completed",
            "version": 2,
            "position_change": "ended",
            "awaiting_stage": false,
            "remaining_times": [],
            "time_warning_minutes": 5
        })
    );

    let sessions = stored_item_sessions(&attempt).await;
    assert_eq!(sessions.len(), 2, "each item presented has a session row");
    for session in &sessions {
        assert_eq!(session.state(), ItemState::Closed);
    }
    let refused = attempt.save("I1", "save-2", 1, "ChoiceA").await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::CONFLICT, json!("attempt_not_in_progress"))
    );
    let result = attempt
        .tenant
        .client
        .get(&format!("/v1/attempts/{}/result", attempt.id))
        .await;
    assert_eq!(result.status, StatusCode::OK, "a result is produced");
}

/// Under the review policy `none` a candidate sees nothing of a completed
/// attempt, and the trail ends with the completion.
#[tokio::test]
async fn a_completed_attempt_has_no_current_item() {
    let attempt = CandidateAttempt::start().await;
    attempt.item().await;
    attempt.end().await;
    let refused = attempt.item().await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::CONFLICT, json!("attempt_not_in_progress"))
    );
    let entries = attempt.trail(50).await;
    assert_eq!(
        entries.last().map(|entry| entry["kind"].clone()),
        Some(json!("attempt_completed"))
    );
}

/// The planets package, whose test part of three items is navigated in
/// nonlinear mode, with the item `I1` a page of instructions where
/// `instructions` holds, and the test's time limited to `limit` seconds
/// where it is given.
fn planets(instructions: bool, limit: Option<u32>) -> Vec<(String, Vec<u8>)> {
    let edit = |name: &str, text: String| -> String {
        if name == "items/item-1.xml" && instructions {
            let start = text
                .find("<qti-choice-interaction")
                .expect("the item has an interaction");
            let end = text
                .find("</qti-choice-interaction>")
                .expect("the interaction ends")
                + "</qti-choice-interaction>".len();
            format!(
                "{}<p>Answer the questions that follow.</p>{}",
                &text[..start],
                &text[end..]
            )
        } else if name == "test.xml"
            && let Some(limit) = limit
        {
            text.replacen(
                "<qti-test-part ",
                &format!(r#"<qti-time-limits max-time="{limit}"/><qti-test-part "#),
                1,
            )
        } else {
            text
        }
    };
    provatia_service_testing::content::files()
        .into_iter()
        .map(|(name, bytes)| {
            if name != "test.xml" && name != "items/item-1.xml" {
                return (name, bytes);
            }
            let text = String::from_utf8(bytes).expect("the file is UTF-8");
            let edited = edit(&name, text).into_bytes();
            (name, edited)
        })
        .collect()
}

/// An attempt of [`planets`], whose delivery's end waits for every answer.
async fn waiting_end(instructions: bool, limit: Option<u32>) -> CandidateAttempt {
    CandidateAttempt::start_of_package_delivered_with(
        &planets(instructions, limit),
        &json!({ "end_waits_for_answers": true }),
    )
    .await
}

/// kernel/candidate-session#End with an item unanswered
/// kernel/candidate-session#End once every item is answered
#[tokio::test]
async fn an_end_that_waits_for_every_answer_is_refused_naming_each_item_unanswered() {
    let attempt = waiting_end(false, None).await;
    let first = attempt.item().await.json();
    assert_eq!(first["end_waits_for_answers"], json!(true));
    attempt.save("I1", "save-1", 0, "ChoiceB").await;
    attempt.move_to("I1", "I3").await;
    attempt.save("I3", "save-2", 0, "ChoiceA").await;
    let before = attempt.follow(None, 0).await;
    for refused in [
        attempt.end().await,
        attempt.move_from("I3", "end_test_part").await,
    ] {
        assert_eq!(
            (refused.status, refused.code(), unanswered(&refused)),
            (StatusCode::CONFLICT, json!("items_unanswered"), vec![2])
        );
    }
    let after = attempt.follow(None, 0).await;
    assert_eq!(
        (&after["state"], &after["position"], &after["version"]),
        (&before["state"], &before["position"], &before["version"])
    );
    attempt.move_to("I3", "I2").await;
    attempt.save("I2", "save-3", 0, "ChoiceA").await;
    let ended = attempt.end().await;
    assert_eq!(ended.status, StatusCode::OK, "{}", ended.text());
    assert_eq!(ended.json()["state"], json!("completed"));
}

/// kernel/candidate-session#End with an item of several questions unanswered
#[tokio::test]
async fn a_refused_end_names_each_question_of_an_item_that_states_several() {
    let attempt = CandidateAttempt::start_of_package_delivered_with(
        &notes(),
        &json!({ "end_waits_for_answers": true }),
    )
    .await;
    attempt.item().await;
    attempt.save("I1", "save-1", 0, "ChoiceB").await;
    attempt.move_to("I1", "I3").await;
    attempt.save("I3", "save-2", 0, "ChoiceB").await;
    attempt.move_to("I3", "I2").await;
    let questions: Vec<usize> = (2..=11).collect();
    assert_eq!(unanswered(&attempt.end().await), questions);
    attempt
        .save_responses("I2", "save-3", 0, &gaps_filled(3))
        .await;
    let ended = attempt.end().await;
    assert_eq!(ended.status, StatusCode::OK, "{}", ended.text());
}

/// kernel/candidate-session#End with an item of no question unanswered
#[tokio::test]
async fn an_end_waits_for_no_item_that_stands_for_no_question() {
    let attempt = CandidateAttempt::start_of_package_delivered_with(
        &first_asking_nothing(),
        &json!({ "end_waits_for_answers": true }),
    )
    .await;
    attempt.item().await;
    attempt.move_to("I1", "I2").await;
    attempt.save("I2", "save-1", 0, "ChoiceB").await;
    attempt.move_to("I2", "I3").await;
    assert_eq!(unanswered(&attempt.end().await), [2]);
    attempt.save("I3", "save-2", 0, "ChoiceB").await;
    let ended = attempt.end().await;
    assert_eq!(ended.status, StatusCode::OK, "{}", ended.text());
}

/// kernel/candidate-session#Item submitted without an answer
/// kernel/candidate-session#End that waits for nothing
#[tokio::test]
async fn an_item_closed_without_an_answer_is_named_only_where_the_end_waits() {
    let mut named = Vec::new();
    for waits in [true, false] {
        let attempt = CandidateAttempt::start_of_package_delivered_with(
            &planets(false, None),
            &json!({ "end_waits_for_answers": waits }),
        )
        .await;
        attempt.item().await;
        let submitted = attempt.submit("I1", 0).await;
        assert_eq!(submitted.json()["item_state"], json!("closed"));
        attempt.move_to("I1", "I2").await;
        named.push(attempt.item().await.json()["moves"]["closed_unanswered"].clone());
    }
    assert_eq!(named, [json!(["I1"]), json!([])]);
}

/// kernel/candidate-session#End with an item closed unanswered
#[tokio::test]
async fn an_end_waits_for_no_item_whose_section_ended_before_its_answer() {
    let sections = provatia_service_testing::content::edited(
        "test.xml",
        r#"visible="true">"#,
        r#"visible="true"><qti-time-limits max-time="1"/>"#,
    );
    let files: Vec<(String, Vec<u8>)> = sections
        .into_iter()
        .map(|(name, bytes)| {
            if name != "test.xml" {
                return (name, bytes);
            }
            let text = String::from_utf8_lossy(&bytes).replace(
                r#"<qti-assessment-item-ref identifier="I3""#,
                r#"</qti-assessment-section><qti-assessment-section identifier="S2" title="Moons" visible="true"><qti-assessment-item-ref identifier="I3""#,
            );
            (name, text.into_bytes())
        })
        .collect();
    let attempt = CandidateAttempt::start_of_package_delivered_with(
        &files,
        &json!({ "end_waits_for_answers": true }),
    )
    .await;
    attempt.item().await;
    attempt.save("I1", "save-1", 0, "ChoiceB").await;
    let ended = poll(
        async || attempt.item().await.json(),
        |view| view["item_state"] == json!("closed"),
    )
    .await;
    // The item never opened is closed with its section too.
    assert_eq!(ended["moves"]["closed_unanswered"], json!(["I2"]));
    attempt.move_to("I1", "I3").await;
    attempt.save("I3", "save-2", 0, "ChoiceA").await;
    let completed = attempt.end().await;
    assert_eq!(
        (completed.status, &completed.json()["state"]),
        (StatusCode::OK, &json!("completed"))
    );
}

/// kernel/candidate-session#Last item of a linear part unanswered
/// kernel/candidate-session#Last item of a part whose end waits
#[tokio::test]
async fn a_move_that_ends_a_linear_test_waits_for_the_answer_to_its_last_item() {
    let attempt = CandidateAttempt::start_of_package_delivered_with(
        &linear_planets(false, &[]),
        &json!({ "end_waits_for_answers": true }),
    )
    .await;
    attempt.item().await;
    attempt.move_from("I1", "next").await;
    let waits = async || attempt.item().await.json()["moves"]["next_needs_response"] == json!(true);
    assert!(!waits().await, "I3 follows I2");
    let passed_over = attempt.move_from("I2", "next").await;
    assert_eq!(passed_over.status, StatusCode::OK, "{}", passed_over.text());
    assert!(waits().await, "no item follows I3");
    let refused = attempt.move_from("I3", "next").await;
    assert_eq!(
        (refused.status, refused.code(), unanswered(&refused)),
        (StatusCode::CONFLICT, json!("items_unanswered"), vec![3])
    );
    let view = attempt.item().await.json();
    assert_eq!(
        (&view["item"], &view["item_state"], &view["revision"]),
        (&json!("I3"), &json!("interacting"), &json!(0))
    );
    attempt.save("I3", "save-1", 0, "ChoiceA").await;
    let ended = attempt.move_from("I3", "next").await;
    assert_eq!(ended.status, StatusCode::OK, "{}", ended.text());
    assert_eq!(ended.json()["state"], json!("completed"));
}

/// kernel/candidate-session#End of the test with questions still to come
#[tokio::test]
async fn an_end_that_waits_for_every_answer_is_refused_while_questions_are_still_to_come() {
    let two_parts = provatia_service_testing::content::edited(
        "test.xml",
        r#"<qti-assessment-item-ref identifier="I2""#,
        r#"</qti-assessment-section></qti-test-part><qti-test-part identifier="P2" navigation-mode="nonlinear" submission-mode="individual"><qti-assessment-section identifier="S2" title="Moons" visible="true"><qti-assessment-item-ref identifier="I2""#,
    );
    for files in [linear_planets(false, &[]), two_parts] {
        let attempt = CandidateAttempt::start_of_package_delivered_with(
            &files,
            &json!({ "end_waits_for_answers": true }),
        )
        .await;
        attempt.item().await;
        attempt.save("I1", "save-1", 0, "ChoiceB").await;
        let view = attempt.item().await.json();
        assert_eq!(view["moves"]["end_test"], json!(false));
        let refused = attempt.end().await;
        assert_eq!(
            (refused.status, refused.code(), unanswered(&refused)),
            (StatusCode::CONFLICT, json!("items_unanswered"), vec![])
        );
        let after = attempt.follow(None, 0).await;
        assert_eq!(
            (&after["state"], &after["position"]),
            (&json!("in_progress"), &json!("I1"))
        );
    }
}

/// kernel/candidate-session#End of a test part with questions of it still to come
#[tokio::test]
async fn an_end_of_a_part_that_waits_for_every_answer_is_refused_before_its_last_question() {
    let moons = r#"</qti-assessment-section></qti-test-part><qti-test-part identifier="P2" navigation-mode="linear" submission-mode="individual"><qti-assessment-section identifier="S2" title="Moons" visible="true">"#;
    let third = r#"<qti-assessment-item-ref identifier="I3""#;
    let attempt = CandidateAttempt::start_of_package_delivered_with(
        &linear_planets(false, &[(third.to_owned(), format!("{moons}{third}"))]),
        &json!({ "end_waits_for_answers": true }),
    )
    .await;
    let ends = async || attempt.item().await.json()["moves"]["end_test_part"] == json!(true);
    attempt.item().await;
    attempt.save("I1", "save-1", 0, "ChoiceB").await;
    assert!(!ends().await, "I2 is in the part, too");
    let refused = attempt.move_from("I1", "end_test_part").await;
    assert_eq!(
        (refused.status, refused.code(), unanswered(&refused)),
        (StatusCode::CONFLICT, json!("items_unanswered"), vec![])
    );
    attempt.move_from("I1", "next").await;
    attempt.save("I2", "save-2", 0, "ChoiceB").await;
    assert!(ends().await, "what follows is in the next part");
    let left = attempt.move_from("I2", "end_test_part").await;
    assert_eq!(
        (left.status, &left.json()["position"]),
        (StatusCode::OK, &json!("I3"))
    );
}

/// The planets, `instructions` as [`planets`] takes it, in a test part
/// navigated in linear mode, with each of `edits` made in the test.
fn linear_planets(instructions: bool, edits: &[(String, String)]) -> Vec<(String, Vec<u8>)> {
    planets(instructions, None)
        .into_iter()
        .map(|(name, bytes)| {
            if name != "test.xml" {
                return (name, bytes);
            }
            let test = String::from_utf8(bytes)
                .expect("the test is UTF-8")
                .replace("nonlinear", "linear");
            let edited = edits
                .iter()
                .fold(test, |test, (old, new)| test.replace(old, new));
            (name, edited.into_bytes())
        })
        .collect()
}

/// kernel/candidate-session#Rule that passes over the questions still to come
#[tokio::test]
async fn an_end_waits_for_no_question_that_a_rule_passes_over() {
    let ruled = |item: &str, rule: &str| {
        (
            format!(r#"{item}.xml"/>"#),
            format!(r#"{item}.xml">{rule}</qti-assessment-item-ref>"#),
        )
    };
    let never = r#"<qti-pre-condition><qti-base-value base-type="boolean">false</qti-base-value></qti-pre-condition>"#;
    let out = r#"<qti-branch-rule target="EXIT_TEST"><qti-base-value base-type="boolean">true</qti-base-value></qti-branch-rule>"#;
    for edits in [
        vec![ruled("item-1", out)],
        vec![ruled("item-2", never), ruled("item-3", never)],
    ] {
        let attempt = CandidateAttempt::start_of_package_delivered_with(
            &linear_planets(false, &edits),
            &json!({ "end_waits_for_answers": true }),
        )
        .await;
        attempt.item().await;
        attempt.save("I1", "save-1", 0, "ChoiceB").await;
        let moved = attempt.move_from("I1", "next").await;
        assert_eq!(
            (moved.status, &moved.json()["state"]),
            (StatusCode::OK, &json!("completed"))
        );
    }
}

/// kernel/candidate-session#Page of instructions after the last question
#[tokio::test]
async fn an_end_waits_for_no_page_of_instructions_after_the_last_question() {
    let swapped = [("I1", "1", "3"), ("I3", "3", "1")].map(|(reference, old, new)| {
        let to = |item: &str| format!(r#""{reference}" href="items/item-{item}.xml""#);
        (to(old), to(new))
    });
    let attempt = CandidateAttempt::start_of_package_delivered_with(
        &linear_planets(true, &swapped),
        &json!({ "end_waits_for_answers": true }),
    )
    .await;
    attempt.item().await;
    let ends = async || attempt.item().await.json()["moves"]["end_test"] == json!(true);
    attempt.save("I1", "save-1", 0, "ChoiceB").await;
    assert!(!ends().await, "I2 is a question");
    attempt.move_from("I1", "next").await;
    attempt.save("I2", "save-2", 0, "ChoiceB").await;
    assert!(ends().await, "I3 is a page of instructions");
    let ended = attempt.end().await;
    assert_eq!(
        (ended.status, &ended.json()["state"]),
        (StatusCode::OK, &json!("completed"))
    );
}

/// kernel/candidate-session#Last item of a stage unanswered
/// kernel/candidate-session#Last item of a stage
/// kernel/candidate-session#End with a stage still to come
#[tokio::test]
async fn a_move_from_the_last_item_of_a_stage_which_may_end_the_test_waits_for_its_answer() {
    let engine = TestCatEngine::start().await;
    let url = engine.url().as_str();
    let tenant = adaptive_tenant().await;
    let members = json!({
        "cat_engine_credentials": [engine_credentials(url, &engine)],
        "end_waits_for_answers": true,
    });
    let files = adaptive_package(&[adaptive_section("S1", url, &["Q1", "Q2", "Q3"])]);
    let (_, delivery) = tenant.client.deliver_with(&files, &members).await;
    let attempt = CandidateAttempt::start_through(Arc::new(tenant), &delivery, CANDIDATE).await;
    presented(&attempt, None).await;
    let waits = async || attempt.item().await.json()["moves"]["next_needs_response"] == json!(true);
    assert!(waits().await, "Q1 is the first stage");
    attempt.save("Q1", "save-Q1", 0, "ChoiceB").await;
    let ends = [
        attempt.end().await,
        attempt.move_from("Q1", "end_test_part").await,
    ];
    for refused in ends {
        assert_eq!(
            (refused.code(), unanswered(&refused)),
            (json!("items_unanswered"), vec![]),
            "a stage may follow Q1"
        );
    }
    answer_and_move(&attempt, "Q1").await;
    presented(&attempt, Some("Q1")).await;
    assert!(!waits().await, "Q3 follows Q2 in the second stage");
    let passed_over = attempt.move_from("Q2", "next").await;
    assert_eq!(passed_over.status, StatusCode::OK, "{}", passed_over.text());
    assert!(waits().await, "the second stage ends with Q3");
    let refused = attempt.move_from("Q3", "next").await;
    assert_eq!(
        (refused.status, refused.code(), unanswered(&refused)),
        (StatusCode::CONFLICT, json!("items_unanswered"), vec![3])
    );
    answer_and_move(&attempt, "Q3").await;
    let ended = poll(
        async || attempt.follow(None, 0).await,
        |state| state["state"] == "completed",
    )
    .await;
    assert_eq!(ended["state"], "completed", "the engine ends the section");
}

/// kernel/candidate-session#Item without an interaction
#[tokio::test]
async fn an_end_that_waits_for_every_answer_leaves_out_a_page_of_instructions() {
    let attempt = waiting_end(true, None).await;
    attempt.item().await;
    attempt.move_to("I1", "I2").await;
    attempt.save("I2", "save-1", 0, "ChoiceA").await;
    attempt.move_to("I2", "I3").await;
    attempt.save("I3", "save-2", 0, "ChoiceA").await;
    let ended = attempt.end().await;
    assert_eq!(
        (ended.status, &ended.json()["state"]),
        (StatusCode::OK, &json!("completed"))
    );
}

/// kernel/candidate-session#End of a test part before the next opens
#[tokio::test]
async fn a_move_out_of_a_part_waits_for_every_answer_where_the_next_has_yet_to_open() {
    let two_parts = provatia_service_testing::content::edited(
        "test.xml",
        r#"<qti-assessment-item-ref identifier="I3""#,
        r#"</qti-assessment-section></qti-test-part><qti-test-part identifier="P2" navigation-mode="linear" submission-mode="individual"><qti-assessment-section identifier="S2" title="Moons" visible="true"><qti-assessment-item-ref identifier="I3""#,
    );
    let at = |hours: i64| {
        (OffsetDateTime::now_utc() + time::Duration::hours(hours))
            .format(&Rfc3339)
            .expect("the time formats")
    };
    let attempt = CandidateAttempt::start_of_package_delivered_with(
        &two_parts,
        &json!({
            "end_waits_for_answers": true,
            "part_schedule": [
                { "test_part": "P1", "opens_at": at(-1), "closes_at": at(1) },
                { "test_part": "P2", "opens_at": at(2), "closes_at": at(3) },
            ],
        }),
    )
    .await;
    attempt.item().await;
    attempt.save("I1", "save-1", 0, "ChoiceB").await;
    let refused = attempt.move_from("I1", "end_test_part").await;
    assert_eq!(
        (refused.status, refused.code(), unanswered(&refused)),
        (StatusCode::CONFLICT, json!("items_unanswered"), vec![2])
    );
    attempt.move_to("I1", "I2").await;
    attempt.save("I2", "save-2", 0, "ChoiceA").await;
    let left = attempt.move_from("I2", "end_test_part").await;
    assert_eq!(
        (
            left.status,
            &left.json()["awaiting_test_part"]["identifier"]
        ),
        (StatusCode::OK, &json!("P2"))
    );
    assert_eq!(attempt.end().await.code(), json!("awaiting_opening"));
}

/// kernel/candidate-session#Time limit with an item unanswered
#[tokio::test]
async fn the_tests_time_completes_an_attempt_whose_end_waits_with_an_item_unanswered() {
    let attempt = waiting_end(false, Some(3)).await;
    attempt.item().await;
    attempt.save("I1", "save-1", 0, "ChoiceB").await;
    // A request would apply the limit itself: only the stored attempt shows
    // that the kernel completed it without one.
    let stored: (String, String) = poll(
        async || {
            sqlx::query_as("SELECT state, position_change FROM attempts WHERE attempt_id = $1")
                .bind(attempt_uuid(&attempt.id))
                .fetch_one(&attempt.tenant.database())
                .await
                .expect("the attempt is read")
        },
        |(state, _): &(String, String)| state == "completed",
    )
    .await;
    assert_eq!(
        stored,
        ("completed".to_owned(), "time_limit_elapsed".to_owned())
    );
}

/// kernel/candidate-session#Delivery that states nothing
#[tokio::test]
async fn an_end_of_a_delivery_that_states_nothing_completes_with_an_item_unanswered() {
    let attempt = CandidateAttempt::start().await;
    let first = attempt.item().await.json();
    assert_eq!(first["end_waits_for_answers"], json!(false));
    attempt.save("I1", "save-1", 0, "ChoiceB").await;
    let ended = attempt.end().await;
    assert_eq!(
        (ended.status, &ended.json()["state"]),
        (StatusCode::OK, &json!("completed"))
    );
}

/// An attempt of a delivery with an end, at a test whose first part shuffles
/// `I1` and `I2` and whose second holds `I3`. The candidate has answered both
/// items of the first part right, and submitted neither.
async fn both_right() -> CandidateAttempt {
    let attempt = CandidateAttempt::start_of_package_delivered_with(
        &provatia_service_testing::content::edited(
            "test.xml",
            r#"
      <qti-assessment-item-ref identifier="I1" href="items/item-1.xml"/>
      <qti-assessment-item-ref identifier="I2" href="items/item-2.xml"/>"#,
            r#"
      <qti-ordering shuffle="true"/>
      <qti-assessment-item-ref identifier="I1" href="items/item-1.xml"/>
      <qti-assessment-item-ref identifier="I2" href="items/item-1.xml"/>
    </qti-assessment-section>
  </qti-test-part>
  <qti-test-part identifier="P2" navigation-mode="nonlinear" submission-mode="individual">
    <qti-assessment-section identifier="S2" title="Moons" visible="true">"#,
        ),
        &json!({ "ends_at": "2999-01-11T12:30:00Z" }),
    )
    .await;
    for save in ["save-1", "save-2"] {
        let item = attempt.item().await.json()["item"].take();
        let item = item.as_str().expect("the view names the item");
        let saved = attempt.save(item, save, 0, "ChoiceB").await;
        assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
        if save == "save-1" {
            attempt.move_from(item, "next").await;
        }
    }
    attempt
}

/// The attempt of [`both_right`], the order stored of whose three items is
/// reversed, which no selection and ordering gives.
async fn out_of_order() -> CandidateAttempt {
    let attempt = both_right().await;
    for statement in [
        "UPDATE attempt_plans SET (item_keys, item_ids, item_versions, instances) = (
             SELECT array_agg(key ORDER BY place DESC), array_agg(id ORDER BY place DESC),
                    array_agg(version ORDER BY place DESC), array_agg(instance ORDER BY place DESC)
             FROM unnest(item_keys, item_ids, item_versions, instances)
                  WITH ORDINALITY AS planned (key, id, version, instance, place))",
        // Past the places in use first, since each row is checked alone.
        "UPDATE item_sessions SET plan_index = plan_index + 3",
        "UPDATE item_sessions SET plan_index = 5 - plan_index",
    ] {
        sqlx::query(statement)
            .execute(&attempt.tenant.database())
            .await
            .expect("the order is changed");
    }
    let refused = attempt.item().await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::INTERNAL_SERVER_ERROR, json!("internal_error"))
    );
    attempt
}

/// Asserts that the result of `attempt`, completed, scores both items of
/// [`out_of_order`] answered right.
async fn assert_both_scored(attempt: &CandidateAttempt) {
    let result = attempt
        .tenant
        .client
        .get(&format!("/v1/attempts/{}/result", attempt.id))
        .await;
    assert_eq!(
        (result.status, &result.json()["test_outcomes"]["SCORE"]),
        (StatusCode::OK, &float(2.0)),
        "{}",
        result.text()
    );
}

/// kernel/attempts#Termination of an attempt that cannot continue
#[tokio::test]
async fn an_attempt_whose_stored_order_is_wrong_is_read_and_terminated_with_its_answers() {
    let attempt = out_of_order().await;
    let client = &attempt.tenant.client;
    let read = client.get(&format!("/v1/attempts/{}", attempt.id)).await;
    assert_eq!(
        (read.status, &read.json()["state"]),
        (StatusCode::OK, &json!("in_progress")),
        "{}",
        read.text()
    );
    let refused = intervene(client, &attempt.id, "suspension", None).await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::INTERNAL_SERVER_ERROR, json!("internal_error"))
    );
    let terminated = intervene(client, &attempt.id, "termination", None).await;
    assert_eq!(
        (terminated.status, &terminated.json()["state"]),
        (StatusCode::OK, &json!("completed")),
        "{}",
        terminated.text()
    );
    assert_both_scored(&attempt).await;
}

/// kernel/attempts#End of a delivery with an attempt that cannot continue
#[tokio::test]
async fn an_attempt_whose_stored_order_is_wrong_is_completed_at_its_deliverys_end() {
    let attempt = out_of_order().await;
    assert_completed_with_delivery(&attempt).await;
    assert_both_scored(&attempt).await;
}

/// Asserts that the end of its delivery completes `attempt`, the only one,
/// which nobody asks for.
async fn assert_completed_with_delivery(attempt: &CandidateAttempt) {
    let database = attempt.tenant.database();
    end_now(&database, &attempt.delivery).await;
    // The state is read from the database, as a request for the attempt
    // would apply the end itself.
    let state: String = poll(
        async || {
            sqlx::query_scalar("SELECT state FROM attempts")
                .fetch_one(&database)
                .await
                .expect("the state is read")
        },
        |state: &String| state == "completed",
    )
    .await;
    assert_eq!(state, "completed");
}

/// The attempt of [`both_right`] with the session of its first item in a form
/// that no kernel writes.
async fn with_an_unreadable_item() -> CandidateAttempt {
    let attempt = both_right().await;
    sqlx::query("UPDATE item_sessions SET session = '{\"version\": 0}' WHERE plan_index = 0")
        .execute(&attempt.tenant.database())
        .await
        .expect("the item session is spoilt");
    attempt
}

/// Asserts that `attempt`, of [`with_an_unreadable_item`] and completed,
/// scores the second item, awaits the score of the first, and keeps what was
/// stored of it.
async fn assert_second_scored(attempt: &CandidateAttempt) {
    let result = attempt
        .tenant
        .client
        .get(&format!("/v1/attempts/{}/result", attempt.id))
        .await;
    let read = result.json();
    assert_eq!(
        (
            result.status,
            &read["status"],
            &read["test_outcomes"]["SCORE"],
            &read["unsettled_outcomes"],
        ),
        (
            StatusCode::OK,
            &json!("pending_external_scoring"),
            &float(1.0),
            &json!(["SCORE"])
        ),
        "{read}"
    );
    let item = |index: usize| {
        let item = &read["items"][index];
        (&item["stopped_processing"], &item["outcomes"]["SCORE"])
    };
    assert_eq!(
        [item(0), item(1)],
        [
            (&json!("response"), &float(0.0)),
            (&Value::Null, &float(1.0))
        ],
        "{read}"
    );
    let kept: Vec<Value> = sqlx::query_scalar(
        "SELECT unreadable -> 'session' FROM item_sessions WHERE unreadable IS NOT NULL",
    )
    .fetch_all(&attempt.tenant.database())
    .await
    .expect("what was kept is read");
    assert_eq!(kept, [json!({ "version": 0 })]);
}

/// kernel/attempts#Termination of an attempt with an item that cannot be read
#[tokio::test]
async fn an_attempt_with_an_item_that_cannot_be_read_is_terminated_with_the_others_answers() {
    let attempt = with_an_unreadable_item().await;
    let client = &attempt.tenant.client;
    let log = LogCapture::start();
    let terminated = intervene(client, &attempt.id, "termination", None).await;
    assert_eq!(
        (terminated.status, &terminated.json()["state"]),
        (StatusCode::OK, &json!("completed")),
        "{}",
        terminated.text()
    );
    let logged = log.record(|record| record["attempt"] == attempt.id).await;
    assert_eq!(
        (&logged["message"], &logged["level"]),
        (&json!("stored attempt cannot be used"), &json!("error")),
        "{logged}"
    );
    assert!(["I1", "I2"].map(|key| json!(key)).contains(&logged["item"]));
    assert_second_scored(&attempt).await;
}

/// kernel/attempts#End of a delivery with an item that cannot be read
#[tokio::test]
async fn an_attempt_with_an_item_that_cannot_be_read_is_completed_at_its_deliverys_end() {
    let attempt = with_an_unreadable_item().await;
    assert_completed_with_delivery(&attempt).await;
    assert_second_scored(&attempt).await;
}

/// kernel/attempts#End of a delivery with a test session that cannot be read
#[tokio::test]
async fn an_attempt_whose_test_level_part_cannot_be_read_is_completed_with_its_items_scores() {
    let attempt = both_right().await;
    let database = attempt.tenant.database();
    sqlx::query("UPDATE attempts SET test_session = '{}'")
        .execute(&database)
        .await
        .expect("the test-level part is spoilt");
    assert_completed_with_delivery(&attempt).await;
    let result = attempt
        .tenant
        .client
        .get(&format!("/v1/attempts/{}/result", attempt.id))
        .await;
    let read = result.json();
    assert_eq!(
        (
            result.status,
            &read["status"],
            &read["outcome_processing_stopped"],
            &read["items"][0]["outcomes"]["SCORE"],
            &read["items"][1]["outcomes"]["SCORE"],
        ),
        (
            StatusCode::OK,
            &json!("pending_external_scoring"),
            &json!(true),
            &float(1.0),
            &float(1.0),
        ),
        "{read}"
    );
    let kept: Value = sqlx::query_scalar("SELECT unreadable FROM attempts")
        .fetch_one(&database)
        .await
        .expect("what was kept is read");
    assert_eq!(kept, json!({}));
}
