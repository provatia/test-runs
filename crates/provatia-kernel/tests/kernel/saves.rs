//! Saving a response: what is recorded and refused, a save sent again, and two
//! tabs.

use reqwest::StatusCode;
use serde_json::json;

use crate::support::documents::{ESSAY, essay_of_texts, essays};
use crate::support::operations::EVERY_SCOPE;
use crate::support::{CandidateAttempt, Tenant, choice, rows_passed_over, without_status};

/// kernel/candidate-session#Response survives a reload
#[tokio::test]
async fn a_saved_response_is_returned_when_the_item_is_retrieved_again() {
    let attempt = CandidateAttempt::start().await;
    attempt.item().await;
    let saved = attempt.save("I1", "save-1", 0, "ChoiceB").await;
    assert_eq!(saved.status, StatusCode::OK);
    assert_eq!(
        without_status(saved.json()),
        json!({ "item": "I1", "revision": 1, "responses": choice("ChoiceB") })
    );

    let issued = attempt.tenant.client.issue_token(&attempt.id).await;
    let resumed = issued.json()["token"]
        .as_str()
        .expect("a candidate session token is issued")
        .to_owned();
    let reloaded = attempt
        .get(&format!("/v1/attempts/{}/item", attempt.id), &resumed)
        .await
        .json();
    assert_eq!(
        (&reloaded["responses"], &reloaded["revision"]),
        (&choice("ChoiceB"), &json!(1))
    );
}

/// kernel/candidate-session#Invalid response
#[tokio::test]
async fn a_response_the_item_cannot_accept_is_refused_and_the_recorded_one_kept() {
    let attempt = CandidateAttempt::start().await;
    attempt.item().await;
    attempt.save("I1", "save-1", 0, "ChoiceB").await;
    let refused = attempt.save("I1", "save-2", 1, "ChoiceZ").await;
    assert_eq!(
        (refused.status, refused.code(), &refused.json()["errors"]),
        (
            StatusCode::UNPROCESSABLE_ENTITY,
            json!("invalid_response"),
            &json!([{
                "pointer": "/responses/RESPONSE",
                "detail": "the response to RESPONSE names ChoiceZ, which its interaction does not offer"
            }])
        ),
        "a choice the interaction does not offer breaks no constraint"
    );
    let item = attempt.item().await.json();
    assert_eq!(
        (&item["responses"], &item["revision"]),
        (&choice("ChoiceB"), &json!(1))
    );
}

/// kernel/candidate-session#Response past a maximum
#[tokio::test]
async fn a_save_past_max_choices_is_refused_naming_the_response_and_the_constraint() {
    let attempt = CandidateAttempt::presenting(
        r#"<qti-response-declaration identifier="RESPONSE" cardinality="multiple" base-type="identifier"/>"#,
        r#"<qti-choice-interaction response-identifier="RESPONSE" max-choices="2">
             <qti-simple-choice identifier="Mercury">Mercury</qti-simple-choice>
             <qti-simple-choice identifier="Venus">Venus</qti-simple-choice>
             <qti-simple-choice identifier="Mars">Mars</qti-simple-choice>
           </qti-choice-interaction>"#,
    )
    .await;
    let three = json!({ "RESPONSE": { "list": { "identifier": ["Mercury", "Venus", "Mars"] } } });
    let refused = attempt.save_responses("I1", "save-1", 0, &three).await;
    assert_eq!(
        (refused.status, refused.code(), &refused.json()["errors"]),
        (
            StatusCode::UNPROCESSABLE_ENTITY,
            json!("invalid_response"),
            &json!([{
                "pointer": "/responses/RESPONSE",
                "constraint": "max_choices",
                "detail": "the response to RESPONSE selects more than the 2 choices allowed"
            }])
        )
    );
    assert_eq!(
        attempt.item().await.json()["revision"],
        0,
        "nothing is saved"
    );
}

/// kernel/candidate-session#Acknowledgement lost
#[tokio::test]
async fn a_repeated_save_is_acknowledged_without_being_applied_again() {
    let attempt = CandidateAttempt::start().await;
    attempt.item().await;
    let first = attempt.save("I1", "save-1", 0, "ChoiceB").await.json();
    let repeated = attempt.save("I1", "save-1", 0, "ChoiceB").await;
    assert_eq!((repeated.status, repeated.json()), (StatusCode::OK, first));
    assert_eq!(
        attempt.item().await.json()["revision"],
        1,
        "the revision changed once"
    );
}

#[tokio::test]
async fn saves_of_two_items_under_one_identifier_are_both_applied() {
    let attempt = CandidateAttempt::start().await;
    attempt.item().await;
    attempt.save("I1", "save-1", 0, "ChoiceB").await;
    attempt.move_from("I1", "next").await;
    // The trail is asked only of an item changed before.
    attempt.save("I2", "save-2", 0, "ChoiceA").await;
    let second = attempt.save("I2", "save-1", 1, "ChoiceC").await;
    assert_eq!(second.status, StatusCode::OK, "{}", second.text());
    assert_eq!(second.json()["responses"], choice("ChoiceC"));
}

/// kernel/candidate-session#Save sent again after a newer answer
#[tokio::test]
async fn a_save_sent_again_after_a_newer_answer_leaves_the_newer_one() {
    let attempt = CandidateAttempt::start().await;
    attempt.item().await;
    let (first, second) = ("tab-a-1", "tab-b-1");
    // Its acknowledgement is lost.
    assert_eq!(
        attempt.save("I1", first, 0, "ChoiceB").await.status,
        StatusCode::OK
    );
    assert_eq!(
        attempt.save("I1", second, 1, "ChoiceC").await.status,
        StatusCode::OK
    );
    let again = attempt.save("I1", first, 0, "ChoiceB").await;
    assert_eq!(again.status, StatusCode::OK, "{}", again.text());
    assert_eq!(
        (&again.json()["revision"], &again.json()["responses"]),
        (&json!(2), &choice("ChoiceC"))
    );
    assert_eq!(attempt.end().await.status, StatusCode::OK);
    let again = attempt.save("I1", first, 0, "ChoiceB").await;
    assert_eq!(again.status, StatusCode::OK, "{}", again.text());
}

/// kernel/candidate-session#Save sent again by a page opened again
#[tokio::test]
async fn a_save_sent_again_from_the_revision_a_reopened_page_finds_leaves_the_newer_answer() {
    let attempt = CandidateAttempt::start().await;
    attempt.item().await;
    // Its acknowledgement is lost.
    attempt.save("I1", "device-a-1", 0, "ChoiceB").await;
    attempt.save("I1", "device-b-1", 1, "ChoiceC").await;
    let found = attempt.view().await["revision"].as_i64();
    let again = attempt
        .save("I1", "device-a-1", found.expect("a revision"), "ChoiceB")
        .await;
    assert_eq!(again.status, StatusCode::OK, "{}", again.text());
    assert_eq!(
        (&again.json()["revision"], &again.json()["responses"]),
        (&json!(2), &choice("ChoiceC"))
    );
}

/// Whether the trail holds the save of a change from a tab that has not
/// reloaded is looked up through an index, and not along the whole trail,
/// which would make a save cost more with each one before it
/// (`specs/kernel/performance` "Saving a response has constant cost"). Rows
/// are counted, since the pages of a table with one attempt depend on when
/// its dead rows were removed. PostgreSQL may read a table of a few rows
/// whole, and no more than 10 count as a few.
#[tokio::test]
async fn a_stale_change_after_500_saves_is_found_without_reading_along_the_trail() {
    let attempt = CandidateAttempt::start_of(
        Tenant::logging_plans(&EVERY_SCOPE).await,
        &provatia_service_testing::content::files(),
    )
    .await;
    attempt.item().await;
    for revision in 0..500 {
        let choice = if revision % 2 == 0 {
            "ChoiceB"
        } else {
            "ChoiceC"
        };
        let saved = attempt
            .save("I1", &format!("save-{revision}"), revision, choice)
            .await;
        assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
    }
    // A plan made while the trail was short reads it whole, and is kept until
    // the statistics of the table are gathered again, as autovacuum does.
    sqlx::query("ANALYZE attempt_trail")
        .execute(&attempt.tenant.database())
        .await
        .expect("the trail is analysed");
    let (stale, statements) = attempt
        .tenant
        .statements_of(attempt.save("I1", "tab-b-1", 0, "ChoiceB"))
        .await;
    assert_eq!(stale.status, StatusCode::CONFLICT, "{}", stale.text());
    let passed = rows_passed_over(&statements, 10);
    assert!(passed.is_empty(), "{passed:#?}");
}

/// kernel/candidate-session#Two browser tabs
#[tokio::test]
async fn a_change_from_a_tab_that_has_not_reloaded_is_refused_with_the_current_revision() {
    let attempt = CandidateAttempt::start().await;
    attempt.item().await;
    assert_eq!(
        attempt.save("I1", "tab-a-1", 0, "ChoiceB").await.status,
        StatusCode::OK
    );
    let stale = attempt.save("I1", "tab-b-1", 0, "ChoiceC").await;
    assert_eq!(
        (stale.status, stale.code()),
        (StatusCode::CONFLICT, json!("stale_revision"))
    );
    assert_eq!(stale.json()["current_revision"], 1);
    assert_eq!(attempt.item().await.json()["responses"], choice("ChoiceB"));
    let stale = attempt.submit("I1", 0).await;
    assert_eq!(
        (
            stale.status,
            stale.code(),
            &stale.json()["current_revision"]
        ),
        (StatusCode::CONFLICT, json!("stale_revision"), &json!(1)),
        "a submission too, which would end the attempt at an answer not seen"
    );
}

/// kernel/candidate-session#Different items in two tabs
#[tokio::test]
async fn responses_to_different_items_from_two_tabs_are_both_recorded() {
    let attempt = CandidateAttempt::start().await;
    attempt.item().await;
    let moved = attempt.move_from("I1", "next").await;
    assert_eq!(
        (moved.status, moved.json()["item"].clone()),
        (StatusCode::OK, json!("I2"))
    );
    assert_eq!(
        attempt.save("I2", "tab-b-1", 0, "ChoiceA").await.status,
        StatusCode::OK
    );
    assert_eq!(
        attempt.save("I1", "tab-a-1", 0, "ChoiceB").await.status,
        StatusCode::OK
    );

    let back = attempt.move_from("I2", "previous").await.json();
    assert_eq!(
        (&back["item"], &back["responses"]),
        (&json!("I1"), &choice("ChoiceB"))
    );
    let forward = attempt.move_from("I1", "next").await.json();
    assert_eq!(
        (&forward["item"], &forward["responses"]),
        (&json!("I2"), &choice("ChoiceA"))
    );
}

/// kernel/candidate-session#Responses too long together
#[tokio::test]
async fn responses_that_take_more_than_4_mib_together_are_refused_until_one_is_shorter() {
    let attempt = CandidateAttempt::start_of_package(&essays(ESSAY, 3)).await;
    attempt.write_essays(&[2_000_000, 2_000_000]).await;
    let moved = attempt.move_from("I2", "next").await;
    assert_eq!(moved.status, StatusCode::OK, "{}", moved.text());
    let refused = attempt.write_essay("I3", 0, 2_000_000).await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_response"))
    );
    let item = attempt.item().await.json();
    assert_eq!(
        (&item["revision"], &item["responses"]["RESPONSE"]["base"]),
        (&json!(0), &json!(null)),
        "nothing is recorded"
    );
    for (item, revision, length) in [("I1", 1, 1_000), ("I3", 0, 2_000_000)] {
        let saved = attempt.write_essay(item, revision, length).await;
        assert_eq!(saved.status, StatusCode::OK, "{item}: {}", saved.text());
    }
}

/// kernel/candidate-session#Response of very many values
#[tokio::test]
async fn a_response_of_more_values_than_the_memory_of_an_attempt_holds_is_refused() {
    let attempt = CandidateAttempt::start_of_package(&essays(&essay_of_texts(), 1)).await;
    attempt.view().await;
    let refused = attempt.write_texts("I1", 28_000).await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_response"))
    );
    let saved = attempt.write_texts("I1", 27_000).await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
}
