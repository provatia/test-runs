//! Recording a candidate's responses to each family of interaction, as
//! the runtime validates them: the text, association, pairing, point,
//! slider, and media interactions, and the candidate's comments. The
//! choice interaction's responses are in `candidate.rs`.

use reqwest::StatusCode;
use serde_json::{Value, json};

use crate::support::documents::{
    ITEM_TYPE, TEST_TYPE, item, item_package, item_ref, package, test,
};
use crate::support::{CandidateAttempt, without_status};

/// Saves `accepted` as the response `RESPONSE` and checks that it is
/// recorded and returned with the item, then saves `refused`, which the
/// item cannot accept, and checks that it is refused and `accepted` kept.
async fn records_only_what_the_item_accepts(
    attempt: &CandidateAttempt,
    accepted: Value,
    refused: Value,
) {
    let saved = attempt
        .save_responses("I1", "save-1", 0, &json!({ "RESPONSE": accepted }))
        .await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
    assert_eq!(saved.json()["responses"]["RESPONSE"], accepted);
    let rejected = attempt
        .save_responses("I1", "save-2", 1, &json!({ "RESPONSE": refused }))
        .await;
    assert_eq!(
        (rejected.status, rejected.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_response")),
        "{refused}"
    );
    let view = attempt.item().await.json();
    assert_eq!(
        (&view["responses"]["RESPONSE"], &view["revision"]),
        (&accepted, &json!(1))
    );
}

/// kernel/candidate-session#Response survives a reload
/// kernel/candidate-session#Invalid response
#[tokio::test]
async fn a_text_entry_records_a_string_and_refuses_another_base_type() {
    let attempt = CandidateAttempt::presenting(
        r#"<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>"#,
        r#"<p>Mars has <qti-text-entry-interaction response-identifier="RESPONSE" expected-length="2"/> moons.</p>"#,
    )
    .await;
    records_only_what_the_item_accepts(
        &attempt,
        json!({ "base": { "string": "2" } }),
        json!({ "base": { "integer": 2 } }),
    )
    .await;
}

/// kernel/candidate-session#Response survives a reload
/// kernel/candidate-session#Invalid response
#[tokio::test]
async fn a_text_entry_of_a_record_records_its_fields_and_refuses_one_that_the_text_denies() {
    let attempt = CandidateAttempt::presenting(
        r#"<qti-response-declaration identifier="RESPONSE" cardinality="record"/>"#,
        r#"<p>Mars is <qti-text-entry-interaction response-identifier="RESPONSE"/>.</p>"#,
    )
    .await;
    let typed = json!({ "name": "stringValue", "base": { "string": "red" } });
    let number = json!({ "name": "floatValue", "base": { "float": 2.5 } });
    records_only_what_the_item_accepts(
        &attempt,
        json!({ "record": [typed] }),
        json!({ "record": [typed, number] }),
    )
    .await;
}

/// kernel/candidate-session#Response survives a reload
/// kernel/candidate-session#Invalid response
#[tokio::test]
async fn a_match_records_directed_pairs_and_refuses_one_from_the_wrong_set() {
    let attempt = CandidateAttempt::presenting(
        r#"<qti-response-declaration identifier="RESPONSE" cardinality="multiple" base-type="directedPair"/>"#,
        r#"<qti-match-interaction response-identifier="RESPONSE" max-associations="2">
             <qti-simple-match-set>
               <qti-simple-associable-choice identifier="Mars" match-max="1">Mars</qti-simple-associable-choice>
               <qti-simple-associable-choice identifier="Venus" match-max="1">Venus</qti-simple-associable-choice>
             </qti-simple-match-set>
             <qti-simple-match-set>
               <qti-simple-associable-choice identifier="Red" match-max="1">Red</qti-simple-associable-choice>
               <qti-simple-associable-choice identifier="Yellow" match-max="1">Yellow</qti-simple-associable-choice>
             </qti-simple-match-set>
           </qti-match-interaction>"#,
    )
    .await;
    records_only_what_the_item_accepts(
        &attempt,
        json!({ "list": { "directedPair": [["Mars", "Red"], ["Venus", "Yellow"]] } }),
        json!({ "list": { "directedPair": [["Red", "Mars"]] } }),
    )
    .await;
}

/// kernel/candidate-session#Response survives a reload
/// kernel/candidate-session#Invalid response
#[tokio::test]
async fn an_associate_records_pairs_and_refuses_one_naming_no_choice() {
    let attempt = CandidateAttempt::presenting(
        r#"<qti-response-declaration identifier="RESPONSE" cardinality="multiple" base-type="pair"/>"#,
        r#"<qti-associate-interaction response-identifier="RESPONSE" max-associations="2">
             <qti-simple-associable-choice identifier="Mars" match-max="2">Mars</qti-simple-associable-choice>
             <qti-simple-associable-choice identifier="Phobos" match-max="1">Phobos</qti-simple-associable-choice>
             <qti-simple-associable-choice identifier="Deimos" match-max="1">Deimos</qti-simple-associable-choice>
           </qti-associate-interaction>"#,
    )
    .await;
    records_only_what_the_item_accepts(
        &attempt,
        json!({ "list": { "pair": [["Phobos", "Mars"], ["Deimos", "Mars"]] } }),
        json!({ "list": { "pair": [["Titan", "Mars"]] } }),
    )
    .await;
}

/// kernel/candidate-session#Response survives a reload
/// kernel/candidate-session#Invalid response
#[tokio::test]
async fn a_select_point_records_points_and_refuses_more_than_its_maximum() {
    let attempt = CandidateAttempt::presenting(
        r#"<qti-response-declaration identifier="RESPONSE" cardinality="multiple" base-type="point"/>"#,
        r#"<qti-select-point-interaction response-identifier="RESPONSE" max-choices="2">
             <img src="../images/mars.png" alt="A rust-coloured planet" width="160" height="160"/>
           </qti-select-point-interaction>"#,
    )
    .await;
    records_only_what_the_item_accepts(
        &attempt,
        json!({ "list": { "point": [[40, 52], [118, 97]] } }),
        json!({ "list": { "point": [[40, 52], [118, 97], [80, 80]] } }),
    )
    .await;
}

/// kernel/candidate-session#Response survives a reload
/// kernel/candidate-session#Invalid response
#[tokio::test]
async fn a_slider_records_a_value_on_its_step_and_refuses_one_beyond_its_bounds() {
    let attempt = CandidateAttempt::presenting(
        r#"<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="integer"/>"#,
        r#"<qti-slider-interaction response-identifier="RESPONSE" lower-bound="0" upper-bound="10" step="1"/>"#,
    )
    .await;
    records_only_what_the_item_accepts(
        &attempt,
        json!({ "base": { "integer": 2 } }),
        json!({ "base": { "integer": 11 } }),
    )
    .await;
}

/// The declarations of a media interaction bound to `PLAYS`, and of a choice
/// bound to `RESPONSE` where `asks`.
fn recording(asks: bool) -> (String, String) {
    let media = r#"<qti-media-interaction response-identifier="PLAYS" autostart="false" max-plays="2">
             <audio src="../media/briefing.mp3"/>
           </qti-media-interaction>"#;
    let plays = r#"<qti-response-declaration identifier="PLAYS" cardinality="single" base-type="integer"/>"#;
    if !asks {
        return (plays.to_owned(), media.to_owned());
    }
    (
        format!(
            r#"{plays}<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"/>"#
        ),
        format!(
            r#"{media}<qti-choice-interaction response-identifier="RESPONSE" max-choices="1">
             <qti-simple-choice identifier="ChoiceA">One</qti-simple-choice>
             <qti-simple-choice identifier="ChoiceB">Two</qti-simple-choice>
           </qti-choice-interaction>"#
        ),
    )
}

/// kernel/candidate-session#Question listened to
#[tokio::test]
async fn a_question_whose_recording_was_played_is_not_answered_until_an_option_is_chosen() {
    let (declarations, body) = recording(true);
    let attempt = CandidateAttempt::start_of_package_delivered_with(
        &item_package(&declarations, &body),
        &json!({ "end_waits_for_answers": true }),
    )
    .await;
    assert_eq!(attempt.view().await["item"], "I1");
    let played = attempt.play("I1", "play-1", 0, "PLAYS").await;
    assert_eq!(played.status, StatusCode::OK, "{}", played.text());
    assert_eq!(attempt.view().await["moves"]["answered"], json!([]));
    let refused = attempt.end().await;
    assert_eq!(
        (
            refused.status,
            refused.code(),
            &refused.json()["unanswered_items"]
        ),
        (StatusCode::CONFLICT, json!("items_unanswered"), &json!([1]))
    );
    let chosen = attempt.save("I1", "save-1", 1, "ChoiceB").await;
    assert_eq!(chosen.status, StatusCode::OK, "{}", chosen.text());
    assert_eq!(attempt.view().await["moves"]["answered"], json!(["I1"]));
}

/// kernel/candidate-session#Recording alone
#[tokio::test]
async fn an_item_that_only_plays_a_recording_is_answered_by_a_play() {
    let (declarations, body) = recording(false);
    let attempt = CandidateAttempt::presenting(&declarations, &body).await;
    let played = attempt.play("I1", "play-1", 0, "PLAYS").await;
    assert_eq!(played.status, StatusCode::OK, "{}", played.text());
    assert_eq!(attempt.view().await["moves"]["answered"], json!(["I1"]));
}

/// kernel/candidate-session#Two recordings alone
#[tokio::test]
async fn an_item_of_two_recordings_is_answered_by_a_play_of_one_and_lets_the_attempt_end() {
    let (first, one) = recording(false);
    let (second, two) = (
        first.replace("PLAYS", "SECOND"),
        one.replace("PLAYS", "SECOND"),
    );
    let attempt = CandidateAttempt::start_of_package_delivered_with(
        &item_package(&format!("{first}{second}"), &format!("{one}{two}")),
        &json!({ "end_waits_for_answers": true }),
    )
    .await;
    assert_eq!(attempt.view().await["item"], "I1");
    let played = attempt.play("I1", "play-1", 0, "SECOND").await;
    assert_eq!(played.status, StatusCode::OK, "{}", played.text());
    assert_eq!(attempt.view().await["moves"]["answered"], json!(["I1"]));
    let ended = attempt.end().await;
    assert_eq!(ended.status, StatusCode::OK, "{}", ended.text());
}

/// kernel/candidate-session#Response survives a reload
/// kernel/candidate-session#Invalid response
/// kernel/candidate-session#Acknowledgement lost
#[tokio::test]
async fn a_media_interaction_counts_plays_up_to_its_maximum() {
    let attempt = CandidateAttempt::presenting(
        r#"<qti-response-declaration identifier="PLAYS" cardinality="single" base-type="integer"/>"#,
        r#"<qti-media-interaction response-identifier="PLAYS" autostart="false" max-plays="1">
             <audio src="../media/briefing.mp3"/>
           </qti-media-interaction>"#,
    )
    .await;
    let once = json!({ "PLAYS": { "base": { "integer": 1 } } });
    let played = attempt.play("I1", "play-1", 0, "PLAYS").await;
    assert_eq!(played.status, StatusCode::OK, "{}", played.text());
    assert_eq!(
        without_status(played.json()),
        json!({ "item": "I1", "revision": 1, "responses": once })
    );
    let repeated = attempt.play("I1", "play-1", 0, "PLAYS").await;
    assert_eq!(
        repeated.json(),
        played.json(),
        "a repeated play counts once"
    );
    let beyond = attempt.play("I1", "play-2", 1, "PLAYS").await;
    assert_eq!(
        (beyond.status, beyond.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_response"))
    );
    let saved = attempt
        .save_responses(
            "I1",
            "save-1",
            1,
            &json!({ "PLAYS": { "base": { "integer": 0 } } }),
        )
        .await;
    assert_eq!(
        (saved.status, saved.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_response")),
        "a play count is not saved as a response"
    );
    let view = attempt.item().await.json();
    assert_eq!((&view["responses"], &view["revision"]), (&once, &json!(1)));
}

/// Starts an attempt of a test of the choice item `I1`, whose session
/// control sets `allow-comment` to `allowed`, and retrieves the item.
async fn commenting(allowed: bool) -> CandidateAttempt {
    let members = format!(
        r#"<qti-item-session-control allow-comment="{allowed}"/>{}"#,
        item_ref("I1", "items/q1.xml")
    );
    let attempt = CandidateAttempt::start_of_package(&package(&[
        (TEST_TYPE, "test.xml".to_owned(), test("planets", &members)),
        (
            ITEM_TYPE,
            "items/q1.xml".to_owned(),
            item("q1", "Red planet", None),
        ),
    ]))
    .await;
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    attempt
}

/// kernel/candidate-session#Comment returned with the item
#[tokio::test]
async fn a_saved_comment_is_returned_with_the_item() {
    let attempt = commenting(true).await;
    let before = attempt.item().await.json();
    assert_eq!(before["comments_allowed"], true);
    assert!(before.get("comment").is_none(), "{before}");
    let saved = attempt.comment("I1", "comment-1", 0, "Check units").await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
    assert_eq!(
        (&saved.json()["comment"], &saved.json()["revision"]),
        (&json!("Check units"), &json!(1))
    );
    let view = attempt.item().await.json();
    assert_eq!(view["comment"], "Check units");
}

/// kernel/candidate-session#Comment too long
#[tokio::test]
async fn a_comment_longer_than_10000_bytes_is_refused_and_the_one_before_is_kept() {
    let attempt = commenting(true).await;
    let longest = "é".repeat(5_000);
    let saved = attempt.comment("I1", "comment-1", 0, &longest).await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
    let refused = attempt
        .comment("I1", "comment-2", 1, &format!("{longest}!"))
        .await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_request"))
    );
    assert_eq!(refused.json()["errors"][0]["field"], "/comment");
    let after = attempt.item().await.json();
    assert_eq!(
        (&after["revision"], &after["comment"]),
        (&json!(1), &json!(longest))
    );
}

/// kernel/candidate-session#Comments not allowed
#[tokio::test]
async fn a_comment_on_an_item_whose_control_allows_none_is_refused() {
    let attempt = commenting(false).await;
    assert_eq!(attempt.item().await.json()["comments_allowed"], false);
    let refused = attempt.comment("I1", "comment-1", 0, "Check units").await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::CONFLICT, json!("comment_not_allowed"))
    );
    let after = attempt.item().await.json();
    assert_eq!(
        (&after["revision"], after.get("comment")),
        (&json!(0), None)
    );
}
