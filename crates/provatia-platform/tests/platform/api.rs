//! What every answer of the API, and every page, carries, and the answer to
//! a path under `/v1` that names no endpoint.

use provatia_service_testing::http_client;
use reqwest::StatusCode;
use reqwest::header::{
    CACHE_CONTROL, CONTENT_SECURITY_POLICY, CONTENT_TYPE, REFERRER_POLICY,
    STRICT_TRANSPORT_SECURITY, X_CONTENT_TYPE_OPTIONS,
};
use serde_json::{Value, json};

use crate::instance::{Instance, SendChecked};
use crate::support::KERNEL;

#[tokio::test]
async fn a_path_under_v1_of_no_endpoint_is_answered_404_with_a_problem_document() {
    let instance = Instance::start(KERNEL).await;
    for path in [
        "/v1/no-such-resource",
        "/v1/examinations/exm_1/no-such-part",
    ] {
        let response = http_client()
            .get(instance.url().join(path).expect("a path"))
            .send_checked()
            .await;
        assert_eq!(response.status(), StatusCode::NOT_FOUND, "{path}");
        assert_eq!(response.headers()[CONTENT_TYPE], "application/problem+json");
        let problem: Value = response.json();
        assert_eq!(problem["code"], "not_found", "{problem}");
        assert_eq!(problem["status"], 404);
        assert!(
            problem["detail"]
                .as_str()
                .is_some_and(|detail| detail.contains(path)),
            "{problem}"
        );
    }
}

/// platform/api-conventions#Answer opened in a browser
#[tokio::test]
async fn a_browser_runs_no_answer_and_keeps_none() {
    let instance = Instance::start(KERNEL).await;
    for (path, status) in [
        ("/v1/openapi.json", StatusCode::OK),
        ("/v1/examinations", StatusCode::UNAUTHORIZED),
        ("/v1/no-such-resource", StatusCode::NOT_FOUND),
    ] {
        let answer = http_client()
            .get(instance.url().join(path).expect("a path"))
            .send_checked()
            .await;

        assert_eq!(answer.status(), status);
        let headers = answer.headers();
        assert_eq!(
            headers[CONTENT_SECURITY_POLICY],
            "default-src 'none'; base-uri 'none'; frame-ancestors 'none'; sandbox",
            "{path}"
        );
        assert_eq!(headers[X_CONTENT_TYPE_OPTIONS], "nosniff", "{path}");
        assert_eq!(headers[CACHE_CONTROL], "no-store", "{path}");
    }
}

/// platform/api-conventions#Page and answer read over HTTPS
/// platform/api-conventions#Request to the kernel from a page
///
/// Each also forbids the browser to sniff another type than the one it
/// states (OWASP ASVS 5.0.0 requirement 3.4.4).
#[tokio::test]
async fn every_page_and_answer_is_asked_for_over_https_alone_and_named_to_no_other_site() {
    let instance = Instance::start(KERNEL).await;
    for (path, status) in [
        ("/sign-in", StatusCode::OK),
        ("/candidate/", StatusCode::OK),
        ("/reports/AAAA", StatusCode::OK),
        ("/v1/examinations", StatusCode::UNAUTHORIZED),
        ("/v1/no-such-resource", StatusCode::NOT_FOUND),
        ("/health/live", StatusCode::OK),
    ] {
        // A page is no operation of the description `send_checked` holds
        // answers to.
        let answer = http_client()
            .get(instance.url().join(path).expect("a path"))
            .send()
            .await
            .expect("the instance answers");

        assert_eq!(answer.status(), status, "{path}");
        assert_eq!(
            answer.headers()[STRICT_TRANSPORT_SECURITY],
            "max-age=31536000; includeSubDomains",
            "{path}"
        );
        assert_eq!(answer.headers()[REFERRER_POLICY], "same-origin", "{path}");
        assert_eq!(
            answer.headers()[X_CONTENT_TYPE_OPTIONS],
            "nosniff",
            "{path}"
        );
    }
}

/// platform/api-conventions#Long body without an account
#[tokio::test]
async fn whoever_has_no_account_sends_no_body_longer_than_16_kib() {
    let instance = Instance::start(KERNEL).await;
    for (path, member) in [
        ("/v1/sign-in", "password"),
        ("/v1/sign-in-link/password", "password"),
        ("/v1/sign-in-link/enrollment/confirmation", "code"),
        ("/v1/entry", "access_code"),
    ] {
        let answer = async |length: usize| {
            http_client()
                .post(instance.url().join(path).expect("a path"))
                .json(&json!({ member: "a".repeat(length) }))
                .send_checked()
                .await
        };
        let long = answer(16 * 1024).await;
        assert_eq!(long.status(), StatusCode::PAYLOAD_TOO_LARGE, "{path}");
        assert_eq!(long.json::<Value>()["code"], "body_too_large", "{path}");
        let shorter = answer(15 * 1024).await;
        assert!(
            [StatusCode::UNAUTHORIZED, StatusCode::UNPROCESSABLE_ENTITY]
                .contains(&shorter.status()),
            "{path}: {}",
            shorter.text()
        );
    }
}
