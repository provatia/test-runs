//! The control characters of text a request gives: refused in every name,
//! title, reference, comment, and filter before the database, which stores
//! no U+0000, is asked.

use provatia_platform::access::Role;
use provatia_platform::id::ExaminationId;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::instance::{Answer, Instance, PASSWORD, SendChecked};
use crate::support::{KERNEL, published_entries, signed_in};

/// The answer to a request with `session` to `path`, with `body` if any.
async fn send(
    instance: &Instance,
    session: &str,
    (method, path): (Method, &str),
    body: Option<&Value>,
) -> Answer {
    let request = instance.with_session(method, path, session);
    match body {
        Some(body) => request.json(body),
        None => request,
    }
    .send_checked()
    .await
}

/// Asserts that `answer` refuses `field` alone as invalid.
fn assert_refused(answer: &Answer, field: &str) {
    assert_eq!(
        answer.status(),
        StatusCode::UNPROCESSABLE_ENTITY,
        "{field}: {}",
        answer.text()
    );
    let problem: Value = answer.json();
    let fields: Vec<&Value> = problem["errors"]
        .as_array()
        .expect("the errors")
        .iter()
        .map(|error| &error["field"])
        .collect();
    assert_eq!(fields, [field], "{problem}");
}

/// platform/api-conventions#Null character in a name
#[tokio::test]
async fn a_null_character_in_a_member_is_refused_naming_it_and_leaves_no_record() {
    let (instance, session) = signed_in(&Role::ALL).await;
    let record = json!({ "name": "Budi Santoso", "reference": "2027-0042" });
    let group = json!({ "name": "Year 12" });
    let examination = json!({
        "title": "Algebra 1, January",
        "test": "tst_01m92pkxq2ebc9va3d6mefk9v4",
        "test_version": 2,
        "opens_at": "2027-01-11T08:00:00Z",
        "closes_at": "2027-01-11T12:00:00Z",
        "attempt_limit": 1,
    });
    let staff_member = json!({
        "email_address": "ani@example.org",
        "display_name": "Ani Wijaya",
        "roles": ["invigilator"],
    });
    let credential = json!({ "name": "Proctoring", "scopes": ["examinations:read"] });
    let test = json!({
        "title": "Algebra",
        "navigation_mode": "linear",
        "parts": [{
            "title": "Algebra",
            "sections": [{
                "title": "Quadratics",
                "items": [{ "item": "itm_01m92pkxq2ebc9va3d6mefk9v4" }],
            }],
        }],
    });
    let mark = json!({ "values": { "SCORE": 4 }, "comment": "Names the oxide." });
    let marks = "/v1/responses/rsp_01m92pkxq2ebc9va3d6mefk9v4/marks";
    for (path, body, field) in [
        ("/v1/candidate-records", &record, "/name"),
        ("/v1/candidate-records", &record, "/reference"),
        ("/v1/groups", &group, "/name"),
        ("/v1/examinations", &examination, "/title"),
        ("/v1/staff-members", &staff_member, "/email_address"),
        ("/v1/staff-members", &staff_member, "/display_name"),
        ("/v1/platform-credentials", &credential, "/name"),
        ("/v1/tests", &test, "/title"),
        ("/v1/tests", &test, "/parts/0/title"),
        ("/v1/tests", &test, "/parts/0/sections/0/title"),
        (marks, &mark, "/comment"),
    ] {
        let mut body = body.clone();
        let member = body.pointer_mut(field).expect("the member");
        *member = json!(format!("{}\0", member.as_str().expect("a text")));

        let refused = send(&instance, &session, (Method::POST, path), Some(&body)).await;

        assert_refused(&refused, field);
    }
    let pnp_document = "<access-for-all-pnp xmlns=\"http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0\">\0</access-for-all-pnp>";
    let refused = send(
        &instance,
        &session,
        (Method::POST, "/v1/candidate-records"),
        Some(&json!({ "name": "Budi Santoso", "reference": "2027-0042", "pnp_document": pnp_document })),
    )
    .await;
    assert_refused(&refused, "/pnp_document");
    let records: i64 = sqlx::query_scalar("SELECT count(*) FROM candidate_records")
        .fetch_one(&instance.database.pool)
        .await
        .expect("the candidate records");
    assert_eq!(records, 0);
}

/// platform/api-conventions#Null character in a filter
#[tokio::test]
async fn a_null_character_in_a_filter_is_refused_naming_the_parameter() {
    let (instance, session) = signed_in(&Role::ALL).await;
    let examination = format!("/v1/examinations/{}", ExaminationId::generate());
    for (path, parameter) in [
        ("/v1/candidate-records", "starts_with"),
        ("/v1/audit-records", "action"),
        ("/v1/audit-records", "resource"),
        ("/v1/content", "title"),
        ("/v1/tests", "title"),
        (&format!("{examination}/observation"), "starts_with"),
        (&format!("{examination}/results"), "starts_with"),
    ] {
        let refused = send(
            &instance,
            &session,
            (Method::GET, &format!("{path}?{parameter}=2027%00")),
            None,
        )
        .await;

        assert_refused(&refused, parameter);
    }
}

#[tokio::test]
async fn an_item_key_with_a_null_character_names_no_response_to_mark() {
    let (instance, organization, examination, _) = published_entries(KERNEL, 1).await;
    let session = instance
        .staff_session(organization, "ani@example.org", &[Role::Marker])
        .await;

    let refused = send(
        &instance,
        &session,
        (
            Method::POST,
            &format!("/v1/examinations/{examination}/items/ESSAY%00/next-response"),
        ),
        None,
    )
    .await;

    assert_eq!(refused.status(), StatusCode::CONFLICT);
    assert_eq!(refused.json::<Value>()["code"], "no_response_to_mark");
}

#[tokio::test]
async fn a_sign_in_with_a_control_character_in_the_email_address_is_not_accepted() {
    let instance = Instance::start(KERNEL).await;

    let refused = instance
        .sign_in("ani\u{1}@example.org", PASSWORD, "123456")
        .await;

    assert_eq!(refused.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(refused.json::<Value>()["code"], "sign_in_failed");
}
