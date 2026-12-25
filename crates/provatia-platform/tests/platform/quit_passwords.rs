//! The quit password of an examination taken in Safe Exam Browser: read by
//! staff who invigilate, each reading recorded, and stored sealed.

use provatia_platform::access::Role;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::examinations::algebra;
use crate::instance::{Answer, Instance, SendChecked, sealing_key};
use crate::support::signed_in;

/// A draft created with `session` and the members `given`.
async fn draft(instance: &Instance, session: &str, given: &Value) -> String {
    let created = instance
        .with_session(Method::POST, "/v1/examinations", session)
        .json(&algebra(given))
        .send_checked()
        .await;
    assert_eq!(created.status(), StatusCode::CREATED, "{}", created.text());
    created.json::<Value>()["id"]
        .as_str()
        .expect("an identifier")
        .to_owned()
}

/// The path of the quit password of `examination`.
fn path(examination: &str) -> String {
    format!("/v1/examinations/{examination}/safe-exam-browser-quit-password")
}

/// The answer to a reading of the quit password of `examination`.
async fn read(instance: &Instance, session: &str, examination: &str) -> Answer {
    instance
        .with_session(Method::GET, &path(examination), session)
        .send_checked()
        .await
}

/// The quit password `answer` gives.
fn given(answer: &Answer) -> String {
    assert_eq!(answer.status(), StatusCode::OK, "{}", answer.text());
    answer.json::<Value>()["quit_password"]
        .as_str()
        .expect("a quit password")
        .to_owned()
}

/// platform/safe-exam-browser#Password of another examination
/// platform/audit#Quit password disclosed
#[tokio::test]
async fn an_invigilator_reads_one_password_for_each_examination_and_each_reading_is_recorded() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    let taken = json!({ "safe_exam_browser": true });
    let first = draft(&instance, &session, &taken).await;
    let second = draft(&instance, &session, &taken).await;

    // Two readings at once draw one password.
    let (password, at_once) = tokio::join!(
        read(&instance, &session, &first),
        read(&instance, &session, &first)
    );
    let password = given(&password);
    assert_eq!(given(&at_once), password);
    assert_ne!(given(&read(&instance, &session, &second).await), password);

    let groups: Vec<_> = password.split('-').collect();
    assert_eq!(groups.len(), 3, "{password}");
    for group in groups {
        assert_eq!(group.len(), 4, "{password}");
        assert!(
            group
                .bytes()
                .all(|symbol| b"0123456789abcdefghjkmnpqrstvwxyz".contains(&symbol)),
            "{password}"
        );
    }
    let me: Value = instance
        .with_session(Method::GET, "/v1/me", &session)
        .send_checked()
        .await
        .json();
    let recorded: Vec<(Uuid, String)> = sqlx::query_as(
        "SELECT actor_id, resource FROM audit_records
         WHERE action = 'examination.disclose_quit_password' AND resource = $1",
    )
    .bind(&first)
    .fetch_all(&instance.database.pool)
    .await
    .expect("the audit records");
    assert_eq!(recorded.len(), 2);
    for (actor, _) in recorded {
        assert_eq!(
            provatia_platform::id::StaffMemberId::from(actor).to_string(),
            me["id"]
        );
    }
}

/// platform/safe-exam-browser#Quit password with a read scope
/// platform/safe-exam-browser#Examination in any browser
#[tokio::test]
async fn a_password_is_refused_without_the_scope_and_for_an_examination_in_any_browser() {
    let (instance, administrator) = signed_in(&[Role::Administrator]).await;
    let taken = draft(
        &instance,
        &administrator,
        &json!({ "safe_exam_browser": true }),
    )
    .await;
    let in_any = draft(&instance, &administrator, &json!({})).await;
    let credential = instance
        .platform_credential(&administrator, &["examinations:write", "invigilation:read"])
        .await;

    let unscoped = instance
        .request(Method::GET, &path(&taken))
        .bearer_auth(credential["secret"].as_str().expect("a secret"))
        .send_checked()
        .await;
    let none = read(&instance, &administrator, &in_any).await;

    assert_eq!(unscoped.status(), StatusCode::FORBIDDEN);
    let refused: Value = unscoped.json();
    assert_eq!(refused["code"], "missing_scope");
    assert!(
        refused["detail"]
            .as_str()
            .is_some_and(|detail| detail.contains("invigilation:write")),
        "{refused}"
    );
    assert_eq!(none.status(), StatusCode::CONFLICT, "{}", none.text());
    assert_eq!(none.json::<Value>()["code"], "no_quit_password");
    let recorded: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM audit_records WHERE action = 'examination.disclose_quit_password'",
    )
    .fetch_one(&instance.database.pool)
    .await
    .expect("the audit records");
    assert_eq!(recorded, 0);
}

/// platform/operations#Copy of the database
#[tokio::test]
async fn no_row_holds_a_quit_password_that_can_be_read() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    let examination = draft(&instance, &session, &json!({ "safe_exam_browser": true })).await;
    let password = given(&read(&instance, &session, &examination).await);

    let (organization, of, sealed): (Uuid, Uuid, Vec<u8>) = sqlx::query_as(
        "SELECT organization_id, examination_id, sealed_password FROM quit_passwords",
    )
    .fetch_one(&instance.database.pool)
    .await
    .expect("the quit password's row");

    let context = [
        b"quit_password".as_slice(),
        organization.as_bytes(),
        of.as_bytes(),
    ]
    .concat();
    assert_eq!(
        sealing_key().open(&sealed, &context).expect("it opens"),
        password.as_bytes()
    );
    assert!(
        !sealed
            .windows(password.len())
            .any(|bytes| bytes == password.as_bytes())
    );
}
