//! Publication: the examination's delivery created in the kernel, its
//! entries' access codes stored sealed and disclosed to an invigilator, and
//! a publication repeated after a failure.

use provatia_kernel_client::{AttemptState, DeliveryId, DeliveryQuery};
use provatia_platform::access::Role;
use provatia_platform::id::{OrganizationId, StaffMemberId};
use provatia_platform::staff::totp::{self, TotpSecret};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use time::OffsetDateTime;
use time::macros::datetime;
use uuid::Uuid;

use crate::instance::{Instance, sealing_key};
use crate::support::{
    Published, access_codes, every_row, examination_with_entries, kernel, open_window, publish,
    read, signed_in, taken_attempt, timed_package, written_window,
};

/// The end of the examinations these tests publish.
const ENDS_AT: OffsetDateTime = datetime!(2047-01-11 12:30 UTC);

/// platform/examinations#Examination published
/// platform/examinations#Examination with an end
/// platform/operations#Copy of the database
#[tokio::test]
async fn an_examination_is_published_with_its_delivery_and_codes_no_row_reveals() {
    let (instance, session, credential) = signed_in(&[Role::Author, Role::Invigilator]).await;
    let examination = examination_with_entries(
        &instance,
        &session,
        (&provatia_service_testing::content::files(), 30),
        &written_window(),
    )
    .await;
    let enrolled_secret: Vec<u8> = sqlx::query_scalar("SELECT totp_secret FROM staff_members")
        .fetch_one(&instance.database.pool)
        .await
        .expect("the enrolled staff member's sealed secret");

    let published = publish(&instance, &session, &examination).await;

    assert_eq!(published.status(), StatusCode::OK);
    let published: Value = published.json();
    assert_eq!(published["state"], "published");
    let held = read(
        &instance,
        &session,
        &format!("/v1/examinations/{examination}"),
    )
    .await;
    assert_eq!(held["test_title"], "Planets");
    let delivery = DeliveryId::from(
        published["delivery"]
            .as_str()
            .expect("the examination names its delivery")
            .to_owned(),
    );
    let delivered = kernel(&credential)
        .get_delivery(&delivery)
        .await
        .expect("the delivery");
    assert_eq!(delivered.ends_at, Some(ENDS_AT));
    let codes = access_codes(&instance, &session, &examination).await;
    assert_eq!(codes.len(), 30);

    let rows = every_row(&instance).await;
    assert!(rows.contains("planets, january") && rows.contains("candidate 30"));
    let api_credential = credential.secret.to_lowercase();
    assert!(!rows.contains(&api_credential));
    assert!(!rows.contains(&base16ct::lower::encode_string(api_credential.as_bytes())));
    let totp_secret = sealing_key()
        .open(&enrolled_secret, &staff_context(&instance).await)
        .expect("the two-step verification secret opens");
    assert!(!rows.contains(&base16ct::lower::encode_string(&totp_secret)));
    let totp_secret = TotpSecret::from_bytes(&totp_secret).expect("a secret of 160 bits");
    assert!(!rows.contains(&totp_secret.base32().to_lowercase()));
    for (_, code) in codes {
        let code = code.to_lowercase();
        assert!(!rows.contains(&code), "{code}");
        assert!(!rows.contains(&base16ct::lower::encode_string(code.as_bytes())));
    }
}

/// The context the enrolled staff member's secret is sealed for.
async fn staff_context(instance: &Instance) -> Vec<u8> {
    let (organization, staff_member): (Uuid, Uuid) =
        sqlx::query_as("SELECT organization_id, staff_member_id FROM staff_members")
            .fetch_one(&instance.database.pool)
            .await
            .expect("the staff member");
    totp::sealing_context(
        OrganizationId::from(organization),
        StaffMemberId::from(staff_member),
    )
}

#[tokio::test]
async fn a_publication_repeated_after_a_failed_commit_creates_one_delivery() {
    let (instance, session, credential) = signed_in(&[Role::Author, Role::Invigilator]).await;
    let examination = examination_with_entries(
        &instance,
        &session,
        (&provatia_service_testing::content::files(), 3),
        &written_window(),
    )
    .await;

    instance.database.fail_commits_writing("examinations").await;
    let failed = publish(&instance, &session, &examination).await;
    assert_eq!(failed.status(), StatusCode::INTERNAL_SERVER_ERROR);
    instance
        .database
        .allow_commits_writing("examinations")
        .await;
    let repeated = publish(&instance, &session, &examination).await;
    let again = publish(&instance, &session, &examination).await;

    assert_eq!(repeated.status(), StatusCode::OK);
    let repeated: Value = repeated.json();
    let again: Value = again.json();
    assert_eq!(repeated["state"], "published");
    assert_eq!(again, repeated);
    let deliveries = kernel(&credential)
        .list_deliveries(&DeliveryQuery {
            test: None,
            state: None,
            cursor: None,
        })
        .await
        .expect("the tenant's deliveries");
    assert_eq!(deliveries.data.len(), 1);
    assert_eq!(deliveries.data[0].id.as_str(), repeated["delivery"]);
    assert_eq!(
        access_codes(&instance, &session, &examination).await.len(),
        3
    );
    let records: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM audit_records WHERE action = 'examination.publish'",
    )
    .fetch_one(&instance.database.pool)
    .await
    .expect("the audit records");
    let events: i64 =
        sqlx::query_scalar("SELECT count(*) FROM events WHERE type = 'examination.published'")
            .fetch_one(&instance.database.pool)
            .await
            .expect("the events");
    assert_eq!((records, events), (1, 1));
}

/// An examination of the planets test with one entry, whose end waits for
/// every answer and which warns 1 minute before the end, published.
async fn waiting_for_every_answer() -> Published {
    let mut members = open_window();
    members["end_waits_for_answers"] = json!(true);
    members["time_warning_minutes"] = json!(1);
    Published::of_members((&provatia_service_testing::content::files(), 1), &members).await
}

/// platform/examinations#Settings of the question screen given to the delivery
#[tokio::test]
async fn an_examination_gives_its_delivery_the_settings_of_the_question_screen() {
    let published = waiting_for_every_answer().await;
    let examination = published.read().await;
    assert_eq!(
        (
            &examination["end_waits_for_answers"],
            &examination["time_warning_minutes"]
        ),
        (&json!(true), &json!(1))
    );
    let delivered = published
        .kernel
        .get_delivery(&published.delivery)
        .await
        .expect("the delivery");
    assert_eq!(
        (
            delivered.end_waits_for_answers,
            delivered.time_warning_minutes
        ),
        (true, 1)
    );
    let entry_token = published.started(published.entry()).await;
    let (token, attempt) = taken_attempt(&published, &entry_token).await;
    let status = provatia_kernel_testing::send_as_candidate(
        &token,
        Method::GET,
        &["v1", "attempts", &attempt, "state"],
        None,
    )
    .await;
    assert_eq!(status["time_warning_minutes"], json!(1));
}

/// platform/examinations#Answer final in EPS-TOPIK
/// platform/examinations#Rules of an examination given to the delivery
#[tokio::test]
async fn an_answer_chosen_in_an_examination_whose_answers_are_final_when_chosen_is_kept() {
    let mut members = open_window();
    members["answers_final_when_chosen"] = json!(true);
    let published =
        Published::of_members((&provatia_service_testing::content::files(), 1), &members).await;
    assert_eq!(
        published.read().await["answers_final_when_chosen"],
        json!(true)
    );
    let delivered = published
        .kernel
        .get_delivery(&published.delivery)
        .await
        .expect("the delivery");
    assert!(delivered.answers_final_when_chosen);
    let entry_token = published.started(published.entry()).await;
    let (token, attempt) = taken_attempt(&published, &entry_token).await;
    let view = provatia_kernel_testing::move_to_item(&token, &attempt, "I3").await;
    let save = async |save: &str, revision: &Value, choice: &str| {
        provatia_kernel_testing::post_as_candidate(
            &token,
            &["v1", "attempts", &attempt, "items", "I3", "responses"],
            Some(json!({
                "save": save,
                "revision": revision,
                "responses": { "RESPONSE": { "base": { "identifier": choice } } },
            })),
        )
        .await
    };
    let (_, confirmed) = save("I3-1", &view["revision"], "ChoiceB").await;
    let (status, refused) = save("I3-2", &confirmed["revision"], "ChoiceC").await;
    assert_eq!(
        (status, &refused["code"]),
        (StatusCode::CONFLICT, &json!("answer_final"))
    );
    let view = provatia_kernel_testing::move_to_item(&token, &attempt, "I3").await;
    assert_eq!(
        view["responses"],
        json!({ "RESPONSE": { "base": { "identifier": "ChoiceB" } } })
    );
}

/// platform/examinations#End that waits for every answer
#[tokio::test]
async fn a_candidate_ends_an_examination_whose_end_waits_once_every_question_is_answered() {
    let published = waiting_for_every_answer().await;
    let entry_token = published.started(published.entry()).await;
    let (token, attempt) = taken_attempt(&published, &entry_token).await;
    let answer = async |item: &str| {
        let view = provatia_kernel_testing::move_to_item(&token, &attempt, item).await;
        provatia_kernel_testing::send_as_candidate(
            &token,
            Method::POST,
            &["v1", "attempts", &attempt, "items", item, "responses"],
            Some(json!({
                "save": format!("{item}-1"),
                "revision": view["revision"],
                "responses": { "RESPONSE": { "base": { "identifier": "ChoiceA" } } },
            })),
        )
        .await;
    };
    answer("I1").await;
    let end = ["v1", "attempts", attempt.as_str(), "end"];
    let (status, refused) = provatia_kernel_testing::post_as_candidate(&token, &end, None).await;
    assert_eq!(
        (status, &refused["code"], &refused["unanswered_items"]),
        (
            StatusCode::CONFLICT,
            &json!("items_unanswered"),
            &json!([2, 3])
        )
    );
    assert_eq!(published.attempts(None).await, [AttemptState::InProgress]);
    answer("I2").await;
    answer("I3").await;
    let (status, ended) = provatia_kernel_testing::post_as_candidate(&token, &end, None).await;
    assert_eq!(
        (status, &ended["state"]),
        (StatusCode::OK, &json!("completed"))
    );
}

/// platform/examinations#Two candidates of one examination
#[tokio::test]
async fn the_first_two_candidates_of_an_examination_within_an_exposure_limit_see_different_items() {
    let files: Vec<(String, Vec<u8>)> = provatia_service_testing::content::files()
        .into_iter()
        .map(|(name, bytes)| {
            if name != "test.xml" {
                return (name, bytes);
            }
            let text = String::from_utf8(bytes)
                .expect("the test is UTF-8")
                .replace(
                    r#"title="Planets" visible="true">"#,
                    r#"title="Planets" visible="true"><qti-selection select="1"/>"#,
                );
            (name, text.into_bytes())
        })
        .collect();
    let mut members = open_window();
    members["admitted_by"] = json!("automatic");
    members["exposure_limit_percent"] = json!(40);
    let published = Published::of_members((&files, 2), &members).await;
    assert_eq!(published.read().await["exposure_limit_percent"], json!(40));
    let delivered = published
        .kernel
        .get_delivery(&published.delivery)
        .await
        .expect("the delivery");
    assert_eq!(delivered.exposure_limit_percent, Some(40));
    let mut presented = Vec::new();
    for position in 0..2 {
        let (token, attempt) = crate::score_board::started(&published, position).await;
        let state = provatia_kernel_testing::send_as_candidate(
            &token,
            Method::GET,
            &["v1", "attempts", &attempt, "item"],
            None,
        )
        .await;
        presented.push(state["moves"]["items"].clone());
    }
    assert_eq!(
        presented[0].as_array().map(Vec::len),
        Some(1),
        "{presented:?}"
    );
    assert_ne!(presented[0], presented[1]);
}

#[tokio::test]
async fn a_change_refused_for_its_schedule_gives_the_delivery_no_browser_exam_key() {
    let key = "d4c3e8a11256ab82a4fc72560eb4a2b0e87bad820c290dd9b03616de240aa6db";
    let added = "b79606fb3afea5bd1609ed40b622142f1c98125abcfe89a76a661b0e8e343910";
    let mut members = open_window();
    members["safe_exam_browser"] = json!(true);
    members["browser_exam_keys"] = json!([key]);
    let published = Published::of_members((&timed_package(1..=2, 3_000), 1), &members).await;

    let refused = published
        .change(&json!({
            "browser_exam_keys": [key, added],
            "part_schedule": [{
                "test_part": "physics",
                "opens_at": "2047-01-11T08:00:00Z",
                "closes_at": "2047-01-11T09:00:00Z",
            }],
        }))
        .await;

    assert_eq!(
        refused.status(),
        StatusCode::UNPROCESSABLE_ENTITY,
        "{}",
        refused.text()
    );
    let delivered = published
        .kernel
        .get_delivery(&published.delivery)
        .await
        .expect("the delivery")
        .safe_exam_browser
        .expect("the keys of the delivery");
    assert_eq!(delivered.browser_exam_keys, [key]);
}
