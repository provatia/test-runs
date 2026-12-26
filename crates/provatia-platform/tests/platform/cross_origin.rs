//! Cross-origin access: the candidate endpoints are usable from a page of
//! any origin, and the staff and sign-in endpoints grant no cross-origin
//! access.

use std::time::Duration;

use provatia_platform::access::Role;
use provatia_service_testing::http_client;
use reqwest::header::{
    ACCESS_CONTROL_ALLOW_HEADERS, ACCESS_CONTROL_ALLOW_METHODS, ACCESS_CONTROL_ALLOW_ORIGIN,
    ACCESS_CONTROL_REQUEST_HEADERS, ACCESS_CONTROL_REQUEST_METHOD, AUTHORIZATION, ORIGIN,
};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::instance::{Instance, SendChecked};
use crate::support::{KERNEL, published_entries};

/// The origin of the page of another site.
const ELSEWHERE: &str = "https://exams.example";

/// How long a preflight, which the published description does not name and
/// a request sends unchecked, is given to answer.
const PREFLIGHT_TIMEOUT: Duration = Duration::from_secs(10);

/// services/api-conventions#Candidate page of another origin
#[tokio::test]
async fn a_page_of_another_origin_reads_a_candidate_endpoints_answer() {
    let (instance, _, _, entries) = published_entries(KERNEL, 1).await;
    let (_, access_code) = &entries[0];

    let preflight = http_client()
        .request(
            Method::OPTIONS,
            instance.url().join("/v1/entry").expect("a path"),
        )
        .header(ORIGIN, ELSEWHERE)
        .header(ACCESS_CONTROL_REQUEST_METHOD, "POST")
        .header(ACCESS_CONTROL_REQUEST_HEADERS, "content-type")
        .timeout(PREFLIGHT_TIMEOUT)
        .send()
        .await
        .expect("the preflight is answered");
    let entered = instance
        .request(Method::POST, "/v1/entry")
        .header(ORIGIN, ELSEWHERE)
        .json(&json!({ "access_code": access_code }))
        .send_checked()
        .await;
    let refused = instance
        .request(Method::POST, "/v1/entry")
        .header(ORIGIN, ELSEWHERE)
        .json(&json!({ "access_code": "NOT-A-CODE" }))
        .send_checked()
        .await;

    assert_eq!(preflight.status(), StatusCode::NO_CONTENT);
    assert_eq!(preflight.headers()[ACCESS_CONTROL_ALLOW_ORIGIN], "*");
    assert_eq!(
        preflight.headers()[ACCESS_CONTROL_ALLOW_METHODS],
        "GET, POST"
    );
    assert!(
        preflight.headers()[ACCESS_CONTROL_ALLOW_HEADERS]
            .to_str()
            .is_ok_and(
                |allowed| allowed.contains("content-type") && allowed.contains("authorization")
            )
    );
    assert_eq!(entered.status(), StatusCode::CREATED);
    assert_eq!(entered.headers()[ACCESS_CONTROL_ALLOW_ORIGIN], "*");
    assert_eq!(refused.headers()[ACCESS_CONTROL_ALLOW_ORIGIN], "*");
}

/// platform/api-conventions#Staff endpoint from another origin
#[tokio::test]
async fn a_staff_or_sign_in_endpoint_grants_no_cross_origin_access() {
    let instance = Instance::start(KERNEL).await;
    let organization = instance.database.store_organization("Northfield").await;
    let session = instance
        .staff_session(organization, "rina@example.org", &[Role::Administrator])
        .await;
    let issued: Value = instance
        .platform_credential(&session, &["candidates:read"])
        .await;
    let secret = issued["secret"].as_str().expect("a secret");

    let listed = instance
        .request(Method::GET, "/v1/candidate-records")
        .header(ORIGIN, ELSEWHERE)
        .header(AUTHORIZATION, format!("Bearer {secret}"))
        .send_checked()
        .await;
    let signed_in = instance
        .request(Method::POST, "/v1/sign-in")
        .header(ORIGIN, ELSEWHERE)
        .json(&json!({ "email_address": "rina@example.org", "password": "x", "code": "000000" }))
        .send_checked()
        .await;
    let preflight = http_client()
        .request(
            Method::OPTIONS,
            instance
                .url()
                .join("/v1/candidate-records")
                .expect("a path"),
        )
        .header(ORIGIN, ELSEWHERE)
        .header(ACCESS_CONTROL_REQUEST_METHOD, "GET")
        .header(ACCESS_CONTROL_REQUEST_HEADERS, "authorization")
        .timeout(PREFLIGHT_TIMEOUT)
        .send()
        .await
        .expect("the preflight is answered");

    assert_eq!(listed.status(), StatusCode::OK);
    for headers in [listed.headers(), signed_in.headers(), preflight.headers()] {
        assert!(
            headers.get(ACCESS_CONTROL_ALLOW_ORIGIN).is_none(),
            "{headers:?}"
        );
    }
}
