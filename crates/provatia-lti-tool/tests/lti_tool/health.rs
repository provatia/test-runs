//! The health endpoints, which answer without a credential: liveness, and
//! readiness, which depends on reading the signing key from the database.

use std::time::Duration;

use provatia_lti_tool_testing::Installation;
use provatia_service_testing::http_client;
use reqwest::header::{
    CONTENT_SECURITY_POLICY, REFERRER_POLICY, STRICT_TRANSPORT_SECURITY, X_CONTENT_TYPE_OPTIONS,
};
use reqwest::{StatusCode, Url};
use tokio::time::Instant;

use crate::support::{KERNEL, UNUSED_CREDENTIAL};

/// How long a test reads an endpoint again until it answers as expected.
const POLL_DEADLINE: Duration = Duration::from_secs(30);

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

/// The status of readiness once it is `expected`, or the last one read
/// after [`POLL_DEADLINE`].
async fn readiness_once(url: &Url, expected: StatusCode) -> StatusCode {
    let deadline = Instant::now() + POLL_DEADLINE;
    loop {
        let status = status(url, "/health/ready").await;
        if status == expected || Instant::now() >= deadline {
            return status;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// lti/tool#Database reachable
#[tokio::test]
async fn readiness_and_liveness_answer_200_while_the_database_answers() {
    let tool = Installation::start(KERNEL).await;
    let urls = &tool.configuration.public_urls;
    assert_eq!(status(&urls.key_set, "/health/ready").await, StatusCode::OK);
    assert_eq!(status(&urls.key_set, "/health/live").await, StatusCode::OK);
}

/// lti/tool#Database unreachable
#[tokio::test]
async fn readiness_answers_503_and_liveness_200_once_the_database_is_unreachable() {
    let tool = Installation::start(KERNEL).await;
    let key_set = &tool.configuration.public_urls.key_set;

    tool.database.test_database().allow_connections(false).await;
    let unreachable = readiness_once(key_set, StatusCode::SERVICE_UNAVAILABLE).await;
    let live = status(key_set, "/health/live").await;
    tool.database.test_database().allow_connections(true).await;

    assert_eq!(unreachable, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(live, StatusCode::OK);
    assert_eq!(
        readiness_once(key_set, StatusCode::OK).await,
        StatusCode::OK,
        "the database is reachable again"
    );
}

/// lti/tool#Termination while routed
#[tokio::test]
async fn a_terminated_instance_is_unready_and_still_answers() {
    let (tool, _) = Installation::serve_executable(
        KERNEL,
        UNUSED_CREDENTIAL,
        env!("CARGO_BIN_EXE_provatia-lti-tool"),
        &[],
    )
    .await;
    let urls = &tool.configuration.public_urls;
    assert_eq!(status(&urls.key_set, "/health/ready").await, StatusCode::OK);

    tool.terminate();
    let unready = readiness_once(&urls.key_set, StatusCode::SERVICE_UNAVAILABLE).await;
    let configuration = http_client()
        .get(urls.configuration.clone())
        .send()
        .await
        .expect("the tool answers")
        .status();

    assert_eq!(unready, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(configuration, StatusCode::OK);
}

/// lti/tool#Page and answer opened in a browser
/// lti/tool#Key set opened in a browser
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
