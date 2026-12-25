//! Authenticating a request: the API credential, the scheme it is sent
//! with, and the scopes checked before the path is read.

use provatia_kernel::configuration::DatabaseName;
use reqwest::{Method, StatusCode, Url};
use serde_json::json;

use crate::support::{Api, Checked, Installation, Tenant};

/// GETs `path` of the kernel at `base`, with `credential` when given.
async fn get(base: &Url, path: &str, credential: Option<&str>) -> Checked {
    let api = Api::new(base).await;
    let mut request = api.request(Method::GET, path);
    if let Some(credential) = credential {
        request = request.bearer_auth(credential);
    }
    api.send(request).await
}

/// kernel/operations#Bootstrapping a tenant
#[tokio::test]
async fn listing_content_with_an_issued_credential_succeeds() {
    let installation = Installation::new().await;
    let tenant = installation.create_tenant(&DatabaseName::main());
    let credential = installation.issue_credential(&tenant, &["content:read"]);
    assert!(
        credential.starts_with(&format!("pvk_{tenant}_")),
        "{credential}"
    );
    let server = installation.serve().await;
    let page = get(server.url(), "/v1/content", Some(&credential)).await;
    assert_eq!(
        (page.status, page.content_type()),
        (StatusCode::OK, "application/json")
    );
    assert_eq!(page.json(), json!({ "data": [] }));
}

/// A bearer token that is no API credential, or names none the kernel
/// issued, is unauthenticated.
#[tokio::test]
async fn an_unknown_credential_is_unauthenticated() {
    let installation = Installation::new().await;
    let tenant = installation.create_tenant(&DatabaseName::main());
    let server = installation.serve().await;
    let forged = format!("pvk_{tenant}_{}", "0".repeat(64));
    for credential in ["not a credential", forged.as_str()] {
        let response = get(server.url(), "/v1/content", Some(credential)).await;
        assert_eq!(
            (response.status, response.code()),
            (StatusCode::UNAUTHORIZED, json!("unauthenticated")),
            "{credential}"
        );
    }
}

/// A credential's scope is checked before the path is read, so a malformed
/// identifier is answered as a well-formed one is.
#[tokio::test]
async fn a_version_is_refused_for_a_missing_scope_before_its_path_is_read() {
    let tenant = Tenant::new(&["content:write"]).await;
    for path in [
        "/v1/content/not-an-item/versions/1",
        "/v1/content/not-an-item/versions/1/description",
        "/v1/content/not-a-test/versions/1",
        "/v1/content/not-a-test/versions/1/description",
    ] {
        let response = tenant.client.get(path).await;
        assert_eq!(
            (response.status, response.code()),
            (StatusCode::FORBIDDEN, json!("missing_scope")),
            "{path}"
        );
    }
}

/// The scheme of an `Authorization` header is matched without regard to
/// case (RFC 9110, section 11.1), and one or more spaces follow it (RFC
/// 6750, section 2.1).
#[tokio::test]
async fn a_credential_is_read_whatever_the_case_of_its_scheme_and_the_spaces_after_it() {
    let installation = Installation::new().await;
    let credential = installation.credential(&["content:read"]);
    let server = installation.serve().await;
    let api = Api::new(server.url()).await;
    for scheme in ["bearer ", "BEARER ", "Bearer   "] {
        let request = api
            .request(Method::GET, "/v1/content")
            .header("authorization", format!("{scheme}{credential}"));
        assert_eq!(api.send(request).await.status, StatusCode::OK, "{scheme}");
    }
}

/// Every answer, of an endpoint or to a path of none, tells a browser to
/// reach the kernel over HTTPS alone and to sniff no other type than the one
/// it states (OWASP ASVS 5.0.0 requirements 3.4.1 and 3.4.4).
#[tokio::test]
async fn every_answer_asks_for_https_and_forbids_sniffing() {
    let installation = Installation::new().await;
    let server = installation.serve().await;
    for path in ["/v1/content", "/v1/no-such-path"] {
        let answer = get(server.url(), path, None).await;
        assert_eq!(
            answer.header("strict-transport-security"),
            "max-age=31536000; includeSubDomains",
            "{path}"
        );
        assert_eq!(answer.header("x-content-type-options"), "nosniff", "{path}");
    }
}
