//! Readiness, which depends on the tool's signing key, and the headers that
//! tell a browser what an answer may do.

use provatia_lti_tool_testing::Installation;
use provatia_service_testing::http_client;
use reqwest::header::{
    CONTENT_SECURITY_POLICY, REFERRER_POLICY, STRICT_TRANSPORT_SECURITY, X_CONTENT_TYPE_OPTIONS,
};
use reqwest::{StatusCode, Url};

use crate::support::KERNEL;

/// The status of `path` of the tool that serves `url`, an endpoint of it,
/// requested without a credential.
async fn status(url: &Url, path: &str) -> StatusCode {
    http_client()
        .get(url.join(path).expect("a path"))
        .send()
        .await
        .expect("the tool answers")
        .status()
}

/// lti/operations#Signing key that cannot be read
#[tokio::test]
async fn readiness_answers_503_while_no_signing_key_is_read() {
    let tool = Installation::start(KERNEL).await;
    let url = &tool.configuration.public_urls.key_set;
    assert_eq!(status(url, "/health/ready").await, StatusCode::OK);
    sqlx::query("DELETE FROM signing_keys")
        .execute(&tool.database.pool)
        .await
        .expect("the keys are deleted");
    let ready = status(url, "/health/ready").await;
    assert_eq!(ready, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(status(url, "/health/live").await, StatusCode::OK);
}

/// services/operations#Page and answer of the LTI tool
/// services/operations#Answer opened in a browser
///
/// Every answer, of a page, of the key set, or of the health endpoints,
/// tells a browser to reach the tool over HTTPS alone, to sniff no other
/// type than the one it states, and what it may run (OWASP ASVS 5.0.0
/// requirements 3.4.1, 3.4.3, and 3.4.4).
#[tokio::test]
async fn every_answer_asks_for_https_forbids_sniffing_and_names_its_address_to_no_other_site() {
    let tool = Installation::start(KERNEL).await;
    let key_set = &tool.configuration.public_urls.key_set;
    let mut login = tool.configuration.public_urls.login.clone();
    login
        .query_pairs_mut()
        .append_pair("iss", "https://unregistered.example")
        .append_pair("login_hint", "ayu")
        .append_pair("target_link_uri", "https://tool.example/launch");
    let refused_login = format!("{}?{}", login.path(), login.query().expect("a query"));
    let answer_policy = "default-src 'none'; base-uri 'none'; frame-ancestors 'none'; sandbox";
    let page_policy = "default-src 'none'; style-src 'self'; base-uri 'none'; form-action 'none'";
    for (path, referrer_policy, content_policy) in [
        ("/health/live", "same-origin", answer_policy),
        ("/no-such-path", "same-origin", answer_policy),
        ("/submit.js", "same-origin", answer_policy),
        (key_set.path(), "same-origin", answer_policy),
        (&refused_login, "strict-origin", page_policy),
    ] {
        let answer = http_client()
            .get(key_set.join(path).expect("a path"))
            .send()
            .await
            .expect("the tool answers");
        let headers = answer.headers();
        assert_eq!(
            headers[STRICT_TRANSPORT_SECURITY], "max-age=31536000; includeSubDomains",
            "{path}"
        );
        assert_eq!(headers[X_CONTENT_TYPE_OPTIONS], "nosniff", "{path}");
        assert_eq!(headers[REFERRER_POLICY], referrer_policy, "{path}");
        assert_eq!(headers[CONTENT_SECURITY_POLICY], content_policy, "{path}");
    }
}
