//! The audit record of an import and of an assembly whose answer was lost,
//! written before the kernel was asked; and none where what came of either
//! is known.

use std::time::Duration;

use provatia_platform::access::Role;
use provatia_platform::id::OrganizationId;
use reqwest::header::CONTENT_TYPE;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use uuid::Uuid;

use crate::instance::{Answer, Instance, SendChecked};
use crate::support::{import_package, numbered_package, read, signed_in, within, work_due};

/// The actions that say that what was asked of the kernel may have been done.
const UNCONFIRMED: [&str; 2] = ["content.import_unconfirmed", "content.assemble_unconfirmed"];

/// A test of `item` alone.
fn test_of(item: &Value) -> Value {
    json!({
        "title": "Algebra 1",
        "navigation_mode": "nonlinear",
        "parts": [{
            "title": "Algebra",
            "sections": [{ "title": "Equations", "items": [{ "item": item }] }],
        }],
    })
}

/// The answer to a request with `session` to assemble `assembly` at `path`.
async fn assemble(instance: &Instance, session: &str, path: &str, assembly: &Value) -> Answer {
    instance
        .with_session(Method::POST, path, session)
        .json(assembly)
        .send_checked()
        .await
}

/// The action and the resource of each record of an import or an assembly in
/// the audit trail, in its order, and the records not in it yet.
async fn recorded(instance: &Instance, session: &str) -> (Vec<(String, String)>, i64) {
    let trail = read(instance, session, "/v1/audit-records").await;
    let text = |value: &Value| value.as_str().expect("a text").to_owned();
    let records = trail["data"]
        .as_array()
        .expect("the records")
        .iter()
        .map(|record| (text(&record["action"]), text(&record["resource"])))
        .filter(|(action, _)| {
            action.starts_with("content.import") || action.starts_with("content.assemble")
        })
        .collect();
    let kept = sqlx::query_scalar("SELECT count(*) FROM unconfirmed_records")
        .fetch_one(&instance.database.pool)
        .await
        .expect("the records");
    (records, kept)
}

/// platform/audit#Import whose outcome is not known
#[tokio::test]
async fn what_was_asked_of_the_kernel_and_not_answered_is_recorded_as_it_was_asked() {
    let (instance, session, _) = signed_in(&[Role::Author, Role::Administrator]).await;
    let package = numbered_package("numbers", 1..=1);
    let imported: Value = import_package(&instance, &session, &package).await.json();
    let content = imported["content"].as_array().expect("the content");
    let item = content.iter().find(|content| content["kind"] == "item");
    let assembly = test_of(&item.expect("an item")["id"]);
    let test: Value = assemble(&instance, &session, "/v1/tests", &assembly)
        .await
        .json();
    let test = test["id"].as_str().expect("an identifier");
    let me = read(&instance, &session, "/v1/me").await;
    let (before, _) = recorded(&instance, &session).await;

    instance
        .database
        .fail_commits_writing("audit_records")
        .await;
    let versions = format!("/v1/tests/{test}/versions");
    for failed in [
        import_package(&instance, &session, &package).await,
        assemble(&instance, &session, "/v1/tests", &assembly).await,
        assemble(&instance, &session, &versions, &assembly).await,
    ] {
        assert_eq!(failed.status(), StatusCode::INTERNAL_SERVER_ERROR);
    }
    instance
        .database
        .allow_commits_writing("audit_records")
        .await;

    assert_eq!(
        recorded(&instance, &session).await,
        (before.clone(), 3),
        "each request may be at work"
    );
    // Records left 2 minutes ago, which no test may wait for.
    sqlx::query("UPDATE unconfirmed_records SET recorded_at = recorded_at - interval '2 minutes'")
        .execute(&instance.database.pool)
        .await
        .expect("the records of 2 minutes ago");
    work_due(&instance, "unconfirmed_records").await;
    within(Duration::from_secs(60), || async {
        recorded(&instance, &session).await.1 == 0
    })
    .await;

    let organization: Uuid = sqlx::query_scalar("SELECT organization_id FROM organizations")
        .fetch_one(&instance.database.pool)
        .await
        .expect("the organisation");
    let organization = OrganizationId::from(organization).to_string();
    let (after, _) = recorded(&instance, &session).await;
    assert_eq!(
        after[before.len()..],
        [
            (UNCONFIRMED[0].to_owned(), organization.clone()),
            (UNCONFIRMED[1].to_owned(), organization),
            (UNCONFIRMED[1].to_owned(), test.to_owned()),
        ]
    );
    let path = format!("/v1/audit-records?action={}", UNCONFIRMED[0]);
    let record = read(&instance, &session, &path).await["data"][0].clone();
    assert_eq!(record["actor"], me["id"]);
    let recorded_at = record["recorded_at"].as_str().expect("a time");
    let recorded_at = OffsetDateTime::parse(recorded_at, &Rfc3339).expect("an RFC 3339 time");
    assert!(
        recorded_at <= OffsetDateTime::now_utc() - time::Duration::minutes(2),
        "the record has the time of the request"
    );
}

/// platform/audit#Import repeated until it is recorded
#[tokio::test]
async fn a_request_whose_outcome_is_known_leaves_the_one_record_of_it() {
    let (instance, session, _) = signed_in(&[Role::Author, Role::Administrator]).await;
    let import = async |files: &[(String, Vec<u8>)]| {
        instance
            .with_session(Method::POST, "/v1/packages", &session)
            .header(CONTENT_TYPE, "application/zip")
            .header("idempotency-key", "numbers")
            .body(provatia_service_testing::content::archive(files))
            .send_checked()
            .await
    };
    let package = numbered_package("numbers", 1..=1);
    let refused = provatia_service_testing::content::edited(
        "items/item-2.xml",
        r#"<qti-choice-interaction response-identifier="RESPONSE""#,
        r#"<qti-choice-interaction response-identifier="RESPONSE_2""#,
    );

    let refused = import_package(&instance, &session, &refused).await;
    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(recorded(&instance, &session).await, (Vec::new(), 0));

    instance
        .database
        .fail_commits_writing("audit_records")
        .await;
    let failed = import(&package).await;
    assert_eq!(failed.status(), StatusCode::INTERNAL_SERVER_ERROR);
    instance
        .database
        .allow_commits_writing("audit_records")
        .await;
    assert_eq!(recorded(&instance, &session).await, (Vec::new(), 1));
    for repeated in ["recorded first", "answered as recorded"] {
        assert_eq!(import(&package).await.status(), StatusCode::CREATED);
        let (records, kept) = recorded(&instance, &session).await;
        let actions: Vec<&str> = records.iter().map(|(action, _)| action.as_str()).collect();
        assert_eq!((actions, kept), (vec!["content.import"], 0), "{repeated}");
    }
}
