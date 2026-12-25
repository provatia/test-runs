//! Answers that a delivery makes final once chosen.

use provatia_qti::{Identifier, Single, VariableValue};
use provatia_qti_runtime::ItemState;
use reqwest::StatusCode;
use serde_json::{Value, json};

use crate::candidate::stored_item_sessions;
use crate::support::documents::{item_package, processed_item_package};
use crate::support::{CandidateAttempt, choice};

/// The planets test, its part linear where `linear`, and submitting its
/// items together where `simultaneous`.
fn planets(linear: bool, simultaneous: bool) -> Vec<(String, Vec<u8>)> {
    provatia_service_testing::content::files()
        .into_iter()
        .map(|(name, bytes)| {
            if name != "test.xml" {
                return (name, bytes);
            }
            let mut text = String::from_utf8(bytes).expect("the file is UTF-8");
            if linear {
                text = text.replace(
                    r#"navigation-mode="nonlinear""#,
                    r#"navigation-mode="linear""#,
                );
            }
            if simultaneous {
                text = text.replace(
                    r#"submission-mode="individual""#,
                    r#"submission-mode="simultaneous""#,
                );
            }
            (name, text.into_bytes())
        })
        .collect()
}

/// An attempt of `files`, delivered with answers final when chosen.
async fn final_when_chosen(files: &[(String, Vec<u8>)]) -> CandidateAttempt {
    CandidateAttempt::start_of_package_delivered_with(
        files,
        &json!({ "answers_final_when_chosen": true }),
    )
    .await
}

/// kernel/deliveries#Delivery whose answers are final when chosen
/// kernel/deliveries#Delivery that states nothing of final answers
#[tokio::test]
async fn a_delivery_carries_whether_answers_are_final_when_chosen_false_unless_stated() {
    let mut carried = Vec::new();
    for members in [json!({ "answers_final_when_chosen": true }), json!({})] {
        let attempt =
            CandidateAttempt::start_of_package_delivered_with(&planets(false, false), &members)
                .await;
        let delivery = attempt
            .tenant
            .client
            .get(&format!("/v1/deliveries/{}", attempt.delivery))
            .await;
        carried.push(delivery.json()["answers_final_when_chosen"].clone());
    }
    assert_eq!(carried, [json!(true), json!(false)]);
}

/// kernel/candidate-session#First choice final
/// kernel/candidate-session#Moving on from a final answer
#[tokio::test]
async fn the_first_choice_saved_in_a_linear_individual_part_closes_and_scores_the_item() {
    let attempt = final_when_chosen(&planets(true, false)).await;
    let view = attempt.item().await.json();
    assert_eq!(
        (&view["answer_final_once_chosen"], &view["item_state"]),
        (&json!(true), &json!("interacting"))
    );
    let saved = attempt.save("I1", "save-1", 0, "ChoiceB").await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
    // No answer shows an item's score before the attempt's result, so the
    // test reads the item session stored.
    let sessions = stored_item_sessions(&attempt).await;
    assert_eq!(
        (
            sessions[0].state(),
            sessions[0].variable(&Identifier::from_static("SCORE"))
        ),
        (
            ItemState::Closed,
            Some(VariableValue::Single(Single::Float(1.0)))
        )
    );
    let view = attempt.item().await.json();
    assert_eq!(
        (&view["item_state"], &view["responses"]),
        (&json!("closed"), &choice("ChoiceB"))
    );
    let moved = attempt.move_from("I1", "next").await;
    assert_eq!(moved.status, StatusCode::OK, "{}", moved.text());
    assert_eq!(attempt.item().await.json()["item"], json!("I2"));
    assert_eq!(
        stored_item_sessions(&attempt).await[0].state(),
        ItemState::Closed
    );
}

/// kernel/candidate-session#Part that submits simultaneously
#[tokio::test]
async fn the_first_choice_saved_in_a_simultaneous_part_is_final_and_unscored_until_the_part_ends() {
    let attempt = final_when_chosen(&planets(false, true)).await;
    attempt.item().await;
    let saved = attempt.save("I1", "save-1", 0, "ChoiceB").await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
    attempt.move_to("I1", "I2").await;
    attempt.move_to("I2", "I1").await;
    let view = attempt.item().await.json();
    assert_eq!(
        (&view["item"], &view["item_state"], &view["responses"]),
        (&json!("I1"), &json!("closed"), &choice("ChoiceB"))
    );
    // No answer shows an item's score before the attempt's result.
    assert_eq!(
        stored_item_sessions(&attempt).await[0].variable(&Identifier::from_static("SCORE")),
        Some(VariableValue::Single(Single::Float(0.0))),
        "the item keeps its default score until the part ends"
    );
}

/// kernel/candidate-session#Item of another kind
#[tokio::test]
async fn saves_of_a_text_entry_are_each_recorded_where_answers_are_final_when_chosen() {
    let attempt = final_when_chosen(&item_package(
        r#"<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>"#,
        r#"<p><qti-text-entry-interaction response-identifier="RESPONSE"/></p>"#,
    ))
    .await;
    let view = attempt.item().await.json();
    assert_eq!(view["answer_final_once_chosen"], json!(false));
    let string = |text: &str| json!({ "RESPONSE": { "base": { "string": text } } });
    attempt
        .save_responses("I1", "save-1", 0, &string("Jakarta"))
        .await;
    let saved = attempt
        .save_responses("I1", "save-2", 1, &string("Bandung"))
        .await;
    assert_eq!(
        (saved.status, &saved.json()["responses"]),
        (StatusCode::OK, &string("Bandung"))
    );
}

/// kernel/candidate-session#Delivery that states nothing of final answers
#[tokio::test]
async fn a_second_choice_is_recorded_where_the_delivery_states_nothing_of_final_answers() {
    let attempt = CandidateAttempt::start().await;
    let view = attempt.item().await.json();
    assert_eq!(view["answer_final_once_chosen"], json!(false));
    attempt.save("I1", "save-1", 0, "ChoiceB").await;
    let saved = attempt.save("I1", "save-2", 1, "ChoiceC").await;
    assert_eq!(
        (saved.status, &saved.json()["responses"]),
        (StatusCode::OK, &choice("ChoiceC"))
    );
}

/// kernel/candidate-session#Second choice refused
/// kernel/candidate-session#Final save sent again
#[tokio::test]
async fn a_final_answer_refuses_every_change_but_its_own_save_sent_again() {
    let attempt = final_when_chosen(&planets(false, true)).await;
    attempt.item().await;
    let first = attempt.save("I1", "save-1", 0, "ChoiceB").await.json();
    let refusals: Vec<(StatusCode, Value)> = [
        attempt.save("I1", "save-2", 1, "ChoiceC").await,
        attempt
            .save_responses("I1", "save-3", 1, &json!({ "RESPONSE": { "base": null } }))
            .await,
        attempt.submit("I1", 1).await,
    ]
    .into_iter()
    .map(|refused| (refused.status, refused.code()))
    .collect();
    assert_eq!(
        refusals,
        vec![(StatusCode::CONFLICT, json!("answer_final")); 3]
    );
    let again = attempt.save("I1", "save-1", 0, "ChoiceB").await;
    assert_eq!(again.status, StatusCode::OK, "{}", again.text());
    assert_eq!(
        (&again.json()["revision"], &again.json()["responses"]),
        (&first["revision"], &choice("ChoiceB"))
    );
    assert_eq!(attempt.item().await.json()["responses"], choice("ChoiceB"));
}

/// kernel/candidate-session#Question with a recording
#[tokio::test]
async fn a_final_answer_beside_a_recording_leaves_its_plays_until_the_item_is_submitted() {
    let files = processed_item_package(
        r#"<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier">
             <qti-correct-response><qti-value>ChoiceB</qti-value></qti-correct-response>
           </qti-response-declaration>
           <qti-response-declaration identifier="PLAYS" cardinality="single" base-type="integer"/>
           <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float">
             <qti-default-value><qti-value>0</qti-value></qti-default-value>
           </qti-outcome-declaration>"#,
        r#"<qti-media-interaction response-identifier="PLAYS" autostart="true" max-plays="2">
             <audio src="../media/briefing.mp3"/>
           </qti-media-interaction>
           <qti-choice-interaction response-identifier="RESPONSE" max-choices="1">
             <qti-simple-choice identifier="ChoiceA">Venus</qti-simple-choice>
             <qti-simple-choice identifier="ChoiceB">Mars</qti-simple-choice>
           </qti-choice-interaction>"#,
        r#"<qti-response-condition><qti-response-if>
             <qti-match><qti-variable identifier="RESPONSE"/><qti-correct identifier="RESPONSE"/></qti-match>
             <qti-set-outcome-value identifier="SCORE"><qti-base-value base-type="float">1</qti-base-value></qti-set-outcome-value>
           </qti-response-if></qti-response-condition>"#,
    );
    let attempt = final_when_chosen(&files).await;
    assert_eq!(
        attempt.item().await.json()["answer_final_once_chosen"],
        json!(true)
    );
    let played = attempt.play("I1", "play-1", 0, "PLAYS").await;
    assert_eq!(played.status, StatusCode::OK, "{}", played.text());
    let saved = attempt.save("I1", "save-1", 1, "ChoiceB").await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
    let played = attempt.play("I1", "play-2", 2, "PLAYS").await;
    assert_eq!(played.status, StatusCode::OK, "{}", played.text());
    let changed = attempt.save("I1", "save-2", 3, "ChoiceA").await;
    assert_eq!(
        (changed.status, changed.code()),
        (StatusCode::CONFLICT, json!("answer_final"))
    );
    let view = attempt.item().await.json();
    assert_eq!(
        (&view["item_state"], &view["responses"]),
        (
            &json!("interacting"),
            &json!({
                "RESPONSE": { "base": { "identifier": "ChoiceB" } },
                "PLAYS": { "base": { "integer": 2 } },
            })
        )
    );
    let ended = attempt.end().await;
    assert_eq!(ended.status, StatusCode::OK, "{}", ended.text());
    let result = attempt
        .tenant
        .client
        .get(&format!("/v1/attempts/{}/result", attempt.id))
        .await
        .json();
    assert_eq!(
        result["items"][0]["outcomes"]["SCORE"],
        json!({ "base": { "float": 1.0 } }),
        "{result}"
    );
}

/// kernel/candidate-session#Two choices sent at once
#[tokio::test]
async fn of_two_choices_sent_at_once_the_one_recorded_is_final_and_the_other_refused() {
    let attempt = final_when_chosen(&planets(true, false)).await;
    attempt.item().await;
    let (first, second) = tokio::join!(
        attempt.save("I1", "save-1", 0, "ChoiceB"),
        attempt.save("I1", "save-2", 0, "ChoiceC"),
    );
    let (kept, refused) = if first.status == StatusCode::OK {
        (("ChoiceB", first), second)
    } else {
        (("ChoiceC", second), first)
    };
    assert_eq!(kept.1.status, StatusCode::OK, "{}", kept.1.text());
    assert_eq!(refused.status, StatusCode::CONFLICT, "{}", refused.text());
    let view = attempt.item().await.json();
    assert_eq!(
        (&view["item_state"], &view["responses"]),
        (&json!("closed"), &choice(kept.0))
    );
}
