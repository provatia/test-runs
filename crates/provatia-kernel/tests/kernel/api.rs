//! Authenticating a request: the API credential, the scheme it is sent
//! with, and the scopes checked before the path is read.

use provatia_kernel::configuration::DatabaseName;
use provatia_kernel::id::TenantId;
use reqwest::{Method, StatusCode, Url};
use serde_json::json;

use crate::support::{Api, Checked, Installation};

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
/// issued, to a tenant it has or to one it has not, is unauthenticated.
#[tokio::test]
async fn an_unknown_credential_is_unauthenticated() {
    let installation = Installation::new().await;
    let tenant = installation.create_tenant(&DatabaseName::main());
    let server = installation.serve().await;
    let forged = |tenant: &str| format!("pvk_{tenant}_{}", "0".repeat(64));
    for credential in [
        "not a credential".to_owned(),
        forged(&tenant),
        forged(&TenantId::generate().to_string()),
    ] {
        let response = get(server.url(), "/v1/content", Some(&credential)).await;
        assert_eq!(
            (response.status, response.code()),
            (StatusCode::UNAUTHORIZED, json!("unauthenticated")),
            "{credential}"
        );
    }
}
