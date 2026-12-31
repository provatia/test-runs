//! The refusals of what a candidate sends, each asked of every request that
//! the description promises it of: of an attempt that waits, is suspended,
//! or is over, of an item that is not open, and of an earlier revision.
//! Those of a break are in `breaks`.

use std::time::Duration;

use provatia_test_cat_engine::{Operation, TestCatEngine};
use reqwest::StatusCode;
use serde_json::{Value, json};

use crate::schedules::scheduled;
use crate::support::adaptive::{adaptive_section, awaiting_second_stage};
use crate::support::documents::{PDF, item_package};
use crate::support::{CandidateAttempt, Checked, attempt_uuid, choice, intervene};

/// What a candidate sends about `item`, whose last known revision is
/// `revision` and which asks the choice `asked`, and the answer to each.
async fn of_the_item(
    attempt: &CandidateAttempt,
    (item, revision, asked): (&str, i64, &str),
) -> Vec<(&'static str, Checked)> {
    let answer = json!({ asked: choice("ChoiceA")["RESPONSE"] });
    vec![
        (
            "a save",
            attempt
                .save_responses(item, "refused-1", revision, &answer)
                .await,
        ),
        (
            "a play",
            attempt.play(item, "refused-2", revision, "PLAYS").await,
        ),
        (
            "an upload",
            attempt
                .upload(
                    item,
                    ("refused-4", revision),
                    ("report.pdf", "application/pdf"),
                    PDF.to_vec(),
                )
                .await,
        ),
        ("a submission", attempt.submit(item, revision).await),
        (
            "a comment",
            attempt
                .comment(item, "refused-3", revision, "Which planet?")
                .await,
        ),
    ]
}

/// Fails unless each of `answers` is a conflict with `code`.
fn all_conflict(answers: &[(&str, Checked)], code: &str) {
    for (sent, answer) in answers {
        assert_eq!(
            (answer.status, answer.code()),
            (StatusCode::CONFLICT, json!(code)),
            "{sent}: {}",
            answer.text()
        );
    }
}

/// The rows of the item sessions of `attempt`, which no answer to the
/// candidate shows while the attempt waits or is suspended.
async fn stored_rows(attempt: &CandidateAttempt) -> Vec<Value> {
    sqlx::query_scalar(
        "SELECT to_jsonb(item_sessions) FROM item_sessions
         WHERE attempt_id = $1 ORDER BY plan_index",
    )
    .bind(attempt_uuid(&attempt.id))
    .fetch_all(&attempt.tenant.database())
    .await
    .expect("the item sessions are read")
}

/// Fails unless everything the candidate of `attempt` can send about `item`,
/// as [`of_the_item`] takes it, or from it, is a conflict with `code` that
/// changes no item session.
async fn everything_conflicts(attempt: &CandidateAttempt, item: (&str, i64, &str), code: &str) {
    let before = stored_rows(attempt).await;
    all_conflict(&of_the_item(attempt, item).await, code);
    let (item, ..) = item;
    all_conflict(
        &[
            ("a view", attempt.item().await),
            ("a move", attempt.move_from(item, "next").await),
            ("the end", attempt.end().await),
        ],
        code,
    );
    assert_eq!(stored_rows(attempt).await, before);
}

/// An attempt at an item that plays a recording, asks a choice, and takes a
/// file and a comment, of a kernel whose clock [`CandidateAttempt::pass`]
/// moves.
pub(crate) async fn answering() -> CandidateAttempt {
    let mut files = item_package(
        r#"<qti-response-declaration identifier="PLAYS" cardinality="single" base-type="integer"/>
           <qti-response-declaration identifier="CHOICE" cardinality="single" base-type="identifier"/>
           <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="file"/>"#,
        r#"<qti-media-interaction response-identifier="PLAYS" autostart="false" max-plays="2">
             <audio src="../media/briefing.mp3"/>
           </qti-media-interaction>
           <qti-choice-interaction response-identifier="CHOICE" max-choices="1">
             <qti-simple-choice identifier="ChoiceA">Mars</qti-simple-choice>
             <qti-simple-choice identifier="ChoiceB">Venus</qti-simple-choice>
           </qti-choice-interaction>
           <qti-upload-interaction response-identifier="RESPONSE"/>"#,
    );
    let (_, test) = files
        .iter_mut()
        .find(|(path, _)| path == "test.xml")
        .expect("the package holds a test");
    let commented = r#"<qti-item-session-control allow-comment="true"/><qti-assessment-item-ref"#;
    *test = String::from_utf8(test.clone())
        .expect("the test is UTF-8")
        .replacen("<qti-assessment-item-ref", commented, 1)
        .into_bytes();
    let attempt = CandidateAttempt::start_with_own_clock(&files).await;
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    attempt
}

#[tokio::test]
async fn an_attempt_that_awaits_a_stage_takes_nothing_of_its_candidate() {
    let engine = TestCatEngine::start().await;
    engine.hold(Operation::SubmitResults);
    let section = adaptive_section("S1", engine.url().as_str(), &["Q1", "Q2"]);
    let (attempt, moved) = awaiting_second_stage(&engine, section).await;
    assert_eq!(moved["awaiting_stage"], true);
    everything_conflicts(&attempt, ("Q1", 2, "RESPONSE"), "awaiting_stage").await;
    engine.release(Operation::SubmitResults);
}

#[tokio::test]
async fn an_attempt_that_awaits_a_test_part_takes_nothing_of_its_candidate() {
    let (attempt, _) = scheduled(-1, 600, 1_200).await;
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    let ended = attempt.move_from("I1", "end_test_part").await;
    assert_eq!(ended.status, StatusCode::OK, "{}", ended.text());
    everything_conflicts(&attempt, ("I1", 0, "RESPONSE"), "awaiting_opening").await;
}

/// kernel/attempts#Candidate save while suspended
#[tokio::test]
async fn a_suspended_attempt_takes_nothing_of_its_candidate() {
    let attempt = answering().await;
    let suspended = intervene(&attempt.tenant.client, &attempt.id, "suspension", None).await;
    assert_eq!(suspended.status, StatusCode::OK, "{}", suspended.text());
    attempt.pass(Duration::from_secs(61)).await;
    everything_conflicts(&attempt, ("I1", 0, "CHOICE"), "attempt_suspended").await;
}

/// What a candidate does at an item before a pause arrives after it, and is
/// taken. What leads from the item is not, since the page asks for that anew.
///
/// kernel/attempts#Submission as the examination is paused
#[tokio::test]
async fn an_attempt_just_suspended_takes_what_its_candidate_did_at_an_item_and_no_more() {
    let attempt = answering().await;
    let suspended = intervene(&attempt.tenant.client, &attempt.id, "suspension", None).await;
    assert_eq!(suspended.status, StatusCode::OK, "{}", suspended.text());
    attempt.pass(Duration::from_secs(50)).await;
    let answer = json!({ "CHOICE": choice("ChoiceA")["RESPONSE"] });
    let file = ("report.pdf", "application/pdf");
    for (sent, taken) in [
        (
            "a save",
            attempt.save_responses("I1", "late-1", 0, &answer).await,
        ),
        ("a play", attempt.play("I1", "late-2", 1, "PLAYS").await),
        (
            "an upload",
            attempt
                .upload("I1", ("late-3", 2), file, PDF.to_vec())
                .await,
        ),
        (
            "a comment",
            attempt.comment("I1", "late-4", 3, "Which planet?").await,
        ),
    ] {
        assert_eq!(taken.status, StatusCode::OK, "{sent}: {}", taken.text());
        assert_eq!(taken.json()["state"], "suspended", "{sent}");
    }
    let before = stored_rows(&attempt).await;
    all_conflict(
        &[
            ("a submission", attempt.submit("I1", 4).await),
            ("a view", attempt.item().await),
            ("a move", attempt.move_from("I1", "next").await),
            ("the end", attempt.end().await),
        ],
        "attempt_suspended",
    );
    assert_eq!(stored_rows(&attempt).await, before);
}

#[tokio::test]
async fn a_completed_attempt_takes_nothing_more_of_its_candidate() {
    let attempt = answering().await;
    assert_eq!(attempt.end().await.status, StatusCode::OK);
    all_conflict(
        &of_the_item(&attempt, ("I1", 0, "CHOICE")).await,
        "attempt_not_in_progress",
    );
}

/// A comment is about the item, and is taken after its submission.
#[tokio::test]
async fn an_item_that_was_submitted_takes_nothing_more_but_a_comment() {
    let attempt = answering().await;
    let submitted = attempt.submit("I1", 0).await;
    assert_eq!(submitted.status, StatusCode::OK, "{}", submitted.text());
    let mut answers = of_the_item(&attempt, ("I1", 1, "CHOICE")).await;
    let (_, comment) = answers.pop().expect("the comment");
    assert_eq!(comment.status, StatusCode::OK, "{}", comment.text());
    all_conflict(&answers, "item_not_open");
}

#[tokio::test]
async fn an_item_that_was_not_presented_takes_nothing() {
    let attempt = CandidateAttempt::start().await;
    all_conflict(
        &of_the_item(&attempt, ("I2", 0, "RESPONSE")).await,
        "item_not_open",
    );
}

#[tokio::test]
async fn nothing_based_on_an_earlier_revision_is_taken() {
    let attempt = answering().await;
    let played = attempt.play("I1", "play-1", 0, "PLAYS").await;
    assert_eq!(played.status, StatusCode::OK, "{}", played.text());
    all_conflict(
        &of_the_item(&attempt, ("I1", 0, "CHOICE")).await,
        "stale_revision",
    );
}
