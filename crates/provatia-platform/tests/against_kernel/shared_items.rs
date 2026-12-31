//! The items an examination shares with others, found through the
//! descriptions of their test versions, which a kernel gives.

use provatia_platform::access::Role;
use reqwest::StatusCode;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::support::{
    examination_members, examination_with_entries, import_package, numbered_package, publish,
    signed_in, written_window,
};

/// The test, as an import of `files` with `session` answers with it.
async fn imported_test(
    instance: &crate::instance::Instance,
    session: &str,
    files: &[(String, Vec<u8>)],
) -> Value {
    let imported: Value = import_package(instance, session, files).await.json();
    let test = imported["content"][0].clone();
    assert_eq!(test["kind"], "test", "{imported}");
    test
}

/// The identifier of a published examination of the test of `files`, with
/// one entry.
async fn published(
    instance: &crate::instance::Instance,
    session: &str,
    files: &[(String, Vec<u8>)],
) -> String {
    let examination =
        examination_with_entries(instance, session, (files, 1), &written_window()).await;
    let published = publish(instance, session, &examination).await;
    assert_eq!(published.status(), StatusCode::OK, "{}", published.text());
    examination
}

/// The identifier of a draft of `test`.
async fn draft(instance: &crate::instance::Instance, session: &str, test: &Value) -> String {
    let created = examination_members(test, &written_window());
    let created = instance
        .post("/v1/examinations", session, &created)
        .await
        .json_with(StatusCode::CREATED);
    created["id"].as_str().expect("an identifier").to_owned()
}

/// platform/examinations#Morning and afternoon examinations
/// platform/examinations#Shared items read by an invigilator
#[tokio::test]
async fn a_draft_names_each_published_examination_that_shares_items_with_it() {
    let (instance, administrator, _) = signed_in(&[Role::Administrator]).await;
    // Version 1 of the test "utbk" pins q1 to q8, and version 2 q3 to q10:
    // the two share q3 to q8.
    let morning = published(&instance, &administrator, &numbered_package("utbk", 1..=8)).await;
    let test = imported_test(&instance, &administrator, &numbered_package("utbk", 3..=10)).await;
    assert_eq!(test["version"], 2);
    let afternoon = draft(&instance, &administrator, &test).await;
    let organization: Uuid = sqlx::query_scalar("SELECT organization_id FROM examinations LIMIT 1")
        .fetch_one(&instance.database.pool)
        .await
        .expect("the organisation");
    let invigilator = instance
        .staff_session(organization.into(), "eka@example.org", &[Role::Invigilator])
        .await;
    let path = format!("/v1/examinations/{afternoon}");
    let window = written_window();

    let read_by_administrator = instance.read(&path, &administrator).await;
    let read_by_invigilator = instance.read(&path, &invigilator).await;

    assert_eq!(
        read_by_administrator["shared_items"],
        json!([{
            "examination": morning, "title": "Planets, January", "opens_at": window["opens_at"], "same_test": false, "items": 6,
            "titles": ["Question 3", "Question 4", "Question 5"], "annulled": 0, "annulled_titles": [],
            "corrected_items": [],
        }])
    );
    assert_eq!(
        read_by_invigilator["shared_items"],
        json!([{
            "examination": morning, "title": "Planets, January", "opens_at": window["opens_at"], "same_test": false, "items": 6,
            "annulled": 0, "corrected_items": [],
        }])
    );
    // A draft can present nothing yet, so the morning examination is told
    // of no other.
    let morning = instance
        .read(&format!("/v1/examinations/{morning}"), &administrator)
        .await;
    assert_eq!(morning["shared_items"], json!([]));
}

/// platform/examinations#Examinations of different tests
#[tokio::test]
async fn an_examination_names_another_of_another_test_that_can_present_its_items() {
    let (instance, administrator, _) = signed_in(&[Role::Administrator]).await;
    let tryout_2 = published(
        &instance,
        &administrator,
        &numbered_package("tryout-2", 1..=5),
    )
    .await;
    let tryout_3 = imported_test(
        &instance,
        &administrator,
        &numbered_package("tryout-3", 3..=7),
    )
    .await;
    let examination = draft(&instance, &administrator, &tryout_3).await;
    let window = written_window();

    let read = instance
        .read(&format!("/v1/examinations/{examination}"), &administrator)
        .await;

    assert_eq!(
        read["shared_items"],
        json!([{
            "examination": tryout_2, "title": "Planets, January", "opens_at": window["opens_at"], "same_test": false, "items": 3,
            "titles": ["Question 3", "Question 4", "Question 5"], "annulled": 0, "annulled_titles": [],
            "corrected_items": [],
        }])
    );
}

/// platform/examinations#Second session of the same test
#[tokio::test]
async fn a_draft_names_a_published_examination_of_the_same_version_of_its_test_as_such() {
    let (instance, administrator, _) = signed_in(&[Role::Administrator]).await;
    let files = numbered_package("utbk", 1..=2);
    let session_a = published(&instance, &administrator, &files).await;
    let offered = instance
        .read(&format!("/v1/examinations/{session_a}"), &administrator)
        .await;
    let test = json!({ "id": offered["test"], "version": offered["test_version"] });
    let session_b = draft(&instance, &administrator, &test).await;
    let window = written_window();

    let read = instance
        .read(&format!("/v1/examinations/{session_b}"), &administrator)
        .await;

    assert_eq!(
        read["shared_items"],
        json!([{
            "examination": session_a, "title": "Planets, January", "opens_at": window["opens_at"], "same_test": true, "items": 2,
            "titles": ["Question 1", "Question 2"], "annulled": 0, "annulled_titles": [],
            "corrected_items": [],
        }])
    );
}
