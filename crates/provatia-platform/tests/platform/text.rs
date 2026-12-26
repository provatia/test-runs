//! The text a request gives: its control characters, refused in every name,
//! title, reference, comment, and filter before the database, which stores
//! no U+0000, is asked; and its letters, compared without regard to case.

use provatia_platform::access::Role;
use provatia_platform::id::ExaminationId;
use reqwest::header::CONTENT_TYPE;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::instance::{Answer, Instance, PASSWORD, PlatformDatabase, SendChecked};
use crate::support::{KERNEL, move_codes_back, published_entries, signed_in};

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

/// services/api-conventions#Null character in a JSON body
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

        let refused = instance.post(path, &session, &body).await;

        assert_refused(&refused, field);
    }
    let pnp_document = "<access-for-all-pnp xmlns=\"http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0\">\0</access-for-all-pnp>";
    let refused = instance.post("/v1/candidate-records", &session, &json!({ "name": "Budi Santoso", "reference": "2027-0042", "pnp_document": pnp_document }))
    .await;
    assert_refused(&refused, "/pnp_document");
    let records: i64 = sqlx::query_scalar("SELECT count(*) FROM candidate_records")
        .fetch_one(&instance.database.pool)
        .await
        .expect("the candidate records");
    assert_eq!(records, 0);
}

/// services/api-conventions#Null character in a query
#[tokio::test]
async fn a_null_character_in_a_filter_is_refused_naming_the_parameter() {
    let (instance, session) = signed_in(&Role::ALL).await;
    let examination = format!("/v1/examinations/{}", ExaminationId::generate());
    for (path, parameter) in [
        ("/v1/candidate-records", "starts_with"),
        ("/v1/staff-members", "starts_with"),
        ("/v1/audit-records", "action"),
        ("/v1/audit-records", "resource"),
        ("/v1/content", "title"),
        ("/v1/tests", "title"),
        (&format!("{examination}/observation"), "starts_with"),
        (&format!("{examination}/observation/counts"), "room"),
        (&format!("{examination}/report"), "room"),
        (&format!("{examination}/results"), "starts_with"),
    ] {
        let refused = instance
            .get(&format!("{path}?{parameter}=2027%00"), &session)
            .await;

        assert_refused(&refused, parameter);
    }
}

#[tokio::test]
async fn a_control_character_in_a_text_a_list_is_limited_to_is_refused_naming_the_parameter() {
    let (instance, session) = signed_in(&Role::ALL).await;
    let examination = format!("/v1/examinations/{}", ExaminationId::generate());
    for (path, parameter) in [
        ("/v1/candidate-records", "reference"),
        ("/v1/candidate-records", "starts_with"),
        ("/v1/staff-members", "starts_with"),
        (&format!("{examination}/access-codes"), "reference"),
        (&format!("{examination}/entries"), "reference"),
        (&format!("{examination}/entries"), "room"),
        (&format!("{examination}/entries"), "without_outcome"),
        (&format!("{examination}/observation"), "room"),
        (&format!("{examination}/observation"), "starts_with"),
        (&format!("{examination}/results"), "starts_with"),
    ] {
        let refused = instance
            .get(&format!("{path}?{parameter}=20%0127"), &session)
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

    let refused = instance
        .post(
            &format!("/v1/examinations/{examination}/items/ESSAY%00/next-response"),
            &session,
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

/// platform/api-conventions#Capital letters outside ASCII
#[tokio::test]
async fn letters_outside_ascii_are_compared_without_regard_to_case_in_a_database_of_any_locale() {
    let instance = Instance::on(PlatformDatabase::create_in_locale_c().await, KERNEL).await;
    let organization = instance.database.store_organization("Northfield").await;
    let (address, in_capitals) = ("ren\u{e9}e@example.org", "REN\u{c9}E@EXAMPLE.ORG");
    let roles = [Role::Administrator, Role::Invigilator];
    let link = instance.invite(organization, address, &roles).await;
    let enrolled = instance.enroll(&link, address).await;
    let session = &enrolled.session;

    let again = json!({
        "email_address": in_capitals,
        "display_name": "Zo\u{eb} Martin",
        "roles": ["marker"],
    });
    let refused = instance.post("/v1/staff-members", session, &again).await;
    assert_eq!(refused.status(), StatusCode::CONFLICT, "{}", refused.text());
    move_codes_back(&instance, address).await;
    let signed_in = instance
        .sign_in(in_capitals, PASSWORD, &enrolled.code(0))
        .await;
    assert_eq!(signed_in.status(), StatusCode::NO_CONTENT);
    let imported = instance
        .with_session(Method::POST, "/v1/staff-members/import", session)
        .header(CONTENT_TYPE, "text/csv")
        .body(format!(
            "name,email_address,roles,examination,room\r\n\
             Rina Halim,{in_capitals},administrator;invigilator,,\r\n"
        ))
        .send_checked()
        .await;
    assert_eq!(imported.status(), StatusCode::OK, "{}", imported.text());
    assert_eq!(imported.text().lines().count(), 1, "nobody is new");
    let record = json!({ "name": "\u{c9}lodie Martin", "reference": "g\u{e9}-1" });
    let created = instance
        .post("/v1/candidate-records", session, &record)
        .await;
    assert_eq!(created.status(), StatusCode::CREATED, "{}", created.text());

    for path in [
        "/v1/staff-members?starts_with=REN\u{c9}E",
        "/v1/candidate-records?starts_with=\u{e9}lodie",
        "/v1/candidate-records?starts_with=G\u{c9}",
    ] {
        let listed: Value = instance.get(path, session).await.json();
        let found = listed["data"].as_array().map(Vec::len);
        assert_eq!(found, Some(1), "{path}: {listed}");
    }
}
