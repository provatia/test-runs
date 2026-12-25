//! The audit records of an examination's life hold identifiers alone: no
//! candidate's name or reference, no access code, no mark, and no content.
//! They say who was answered with which version of a question.

use std::time::Duration;

use provatia_platform::access::Role;
use reqwest::StatusCode;
use serde_json::{Value, json};

use crate::instance::Instance;
use crate::questions::{created, red_planet, test_of};
use crate::rescoring::Rescored;
use crate::support::{PreviewAttempt, attempts, marked_by_one, signed_in, within};

/// Who was answered with a question or a passage, by their email address,
/// and with which version, in the order recorded.
async fn readings(instance: &Instance) -> Vec<(String, String)> {
    sqlx::query_as(
        "SELECT staff_members.email_address, audit_records.resource
         FROM audit_records JOIN staff_members ON staff_member_id = actor_id
         WHERE action = 'content.read' ORDER BY audit_record_id",
    )
    .fetch_all(&instance.database.pool)
    .await
    .expect("the audit trail")
}

/// platform/audit#Candidate record created
#[tokio::test]
async fn the_records_of_an_examination_hold_no_name_reference_code_mark_or_content() {
    let (published, marker) = marked_by_one(1).await;
    let budi = published
        .instance
        .post(
            "/v1/candidate-records",
            &published.session,
            &json!({ "name": "Budi Santoso", "reference": "2027-0042" }),
        )
        .await
        .json_with(StatusCode::CREATED);
    published
        .instance
        .get(
            &format!("/v1/examinations/{}/access-codes", published.examination),
            &published.session,
        )
        .await
        .json_with(StatusCode::OK);
    let taken: Value = published.take(&marker).await.json();
    let recorded = published
        .instance
        .post(
            &format!(
                "/v1/responses/{}/marks",
                taken["id"].as_str().expect("a response")
            ),
            &marker,
            &json!({ "values": { "SCORE": 4 }, "comment": "Names the oxide and its source" }),
        )
        .await;
    assert_eq!(recorded.status(), StatusCode::CREATED);

    let rows: Vec<String> =
        sqlx::query_scalar("SELECT row_to_json(audit_records)::text FROM audit_records")
            .fetch_all(&published.instance.database.pool)
            .await
            .expect("the audit trail");

    let budi_id = budi["id"].as_str().expect("an identifier");
    assert!(
        rows.iter().any(|row| row.contains(budi_id)),
        "the record of the creation names the candidate record: {rows:?}"
    );
    let mut forbidden = vec![
        "Budi Santoso".to_owned(),
        "2027-0042".to_owned(),
        "Candidate 1".to_owned(),
        "2027-0001".to_owned(),
        "Names the oxide and its source".to_owned(),
        "SCORE".to_owned(),
        "Why is Mars red?".to_owned(),
        "Iron oxide in its dust".to_owned(),
        "qti-".to_owned(),
    ];
    forbidden.extend(published.codes.iter().map(|(_, code)| code.clone()));
    for row in &rows {
        for text in &forbidden {
            assert!(!row.contains(text.as_str()), "a record holds {text}: {row}");
        }
    }
}

/// platform/audit#Question read in a result
#[tokio::test]
async fn a_question_read_in_a_result_is_recorded_in_the_version_the_candidate_was_given() {
    let rescored = Rescored::new().await;
    let instance = &rescored.published.instance;
    let corrected = rescored
        .version_with("ChoiceB</qti-value>", "ChoiceA</qti-value>")
        .await;
    let accepted = rescored.rescore(&corrected, "red-planet").await;
    assert_eq!(accepted.status(), StatusCode::ACCEPTED);
    let path = format!(
        "/v1/attempts/{}/result",
        attempts(&rescored.published).await[0]
    );
    within(Duration::from_secs(30), async || {
        let result = instance.read(&path, &rescored.administrator).await;
        result["revisions"].as_array().map_or(0, Vec::len) == 2
    })
    .await;
    let of_the_answers = readings(instance).await.len();

    let question = format!("{path}/items/I1");
    instance.read(&question, &rescored.administrator).await;

    let given = format!("{}/versions/{}", corrected.0, corrected.1 - 1);
    assert_eq!(
        readings(instance).await[of_the_answers..],
        [("ani@example.org".to_owned(), given)]
    );
}

/// platform/audit#Responses taken to mark
#[tokio::test]
async fn a_marker_of_three_responses_to_a_question_has_read_it_once() {
    let (published, marker) = marked_by_one(3).await;

    let mut taken = json!(null);
    for _ in 0..3 {
        let answer = published.take(&marker).await;
        assert_eq!(answer.status(), StatusCode::CREATED, "{}", answer.text());
        taken = answer.json();
    }
    let path = format!("/v1/responses/{}", taken["id"].as_str().expect("one"));
    published.instance.read(&path, &marker).await;

    let essay: String = sqlx::query_scalar(
        "SELECT DISTINCT resource FROM audit_records WHERE action = 'content.read'",
    )
    .fetch_one(&published.instance.database.pool)
    .await
    .expect("the question read");
    assert!(essay.starts_with("itm_") && essay.ends_with("/versions/1"));
    assert_eq!(
        readings(&published.instance).await,
        [("ani@example.org".to_owned(), essay)]
    );
}

/// platform/audit#Preview started
#[tokio::test]
async fn a_preview_of_a_stored_version_is_recorded_and_one_of_a_question_in_hand_is_not() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let question = created(&instance, &session, &red_planet()).await;
    let test = test_of(&instance, &session, &question["id"]).await;

    PreviewAttempt::start(&instance, &session, &test, 1).await;
    PreviewAttempt::of(&instance, &session, &json!({ "question": red_planet() })).await;

    let previewed = format!("{}/versions/1", test["id"].as_str().expect("a test"));
    assert_eq!(
        readings(&instance).await,
        [("rina@example.org".to_owned(), previewed)]
    );
}
