//! The log record of a request: who made it, and why it was refused.

use provatia_platform::access::Role;
use provatia_service_testing::http_client;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::instance::{SendChecked, Served};
use crate::support::{KERNEL, published_entries, staff_member_id};

/// platform/operations#Who was refused
#[tokio::test]
async fn a_request_is_logged_with_who_made_it_and_the_code_of_its_refusal() {
    let (instance, organization, _, entries) = published_entries(KERNEL, 1).await;
    let administrator = instance
        .staff_session(organization, "rina@example.org", &[Role::Administrator])
        .await;
    let marker = instance
        .staff_session(organization, "budi@example.org", &[Role::Marker])
        .await;
    let issued = instance
        .platform_credential(&administrator, &["examinations:read"])
        .await;
    let entered: Value = instance
        .request(Method::POST, "/v1/entry")
        .json(&json!({ "access_code": entries[0].1 }))
        .send_checked()
        .await
        .json();
    let served = Served::start(
        &instance.database,
        env!("CARGO_BIN_EXE_provatia-platform"),
        KERNEL,
        &[],
    )
    .await;
    let get = |path: &str| {
        let url = served.url().join(path).expect("a path");
        http_client().get(url)
    };
    let cookie = format!("__Host-provatia-staff-session={marker}");
    let secret = |value: &Value| value.as_str().expect("a secret").to_owned();

    for (request, status) in [
        (
            get("/v1/staff-members").header("cookie", cookie),
            StatusCode::FORBIDDEN,
        ),
        (
            get("/v1/candidate-records").bearer_auth(secret(&issued["secret"])),
            StatusCode::FORBIDDEN,
        ),
        (
            get("/v1/entry").bearer_auth(secret(&entered["entry_token"])),
            StatusCode::OK,
        ),
    ] {
        let answer = request.send_checked().await;
        assert_eq!(answer.status(), status, "{}", answer.text());
    }

    let records: Vec<Value> = served
        .log()
        .iter()
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect();
    for (route, actor, code) in [
        (
            "/v1/staff-members",
            staff_member_id(&instance, "budi@example.org").await.into(),
            json!("administrator_required"),
        ),
        (
            "/v1/candidate-records",
            issued["platform_credential"]["id"].clone(),
            json!("missing_scope"),
        ),
        ("/v1/entry", entries[0].0.to_string().into(), Value::Null),
    ] {
        let record = records
            .iter()
            .find(|record| record["route"] == route)
            .unwrap_or_else(|| panic!("the request of {route} is logged"));
        assert_eq!((&record["actor"], &record["code"]), (&actor, &code));
    }
}
