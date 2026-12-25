//! Scopes: each management operation is authorised by the one scope
//! `specs/kernel/access` "Read scopes" and "Write scopes" give it, and
//! refused with any other.

use std::collections::BTreeMap;

use provatia_kernel::configuration::DatabaseName;
use reqwest::StatusCode;
use serde_json::json;

use crate::support::endpoints::{Operation, operations};
use crate::support::operations::{EVERY_SCOPE, Kind, OPERATIONS};
use crate::support::{Api, Installation};

/// `path` with each parameter replaced by a value that names no resource.
fn without_parameters(path: &str) -> String {
    path.split('/')
        .map(|segment| {
            if segment.starts_with('{') {
                "x"
            } else {
                segment
            }
        })
        .collect::<Vec<_>>()
        .join("/")
}

/// kernel/access#Missing scope
/// kernel/access#Activity trail
/// kernel/access#Rescoring
/// kernel/access#Revoking candidate session tokens
#[tokio::test]
async fn every_management_operation_is_refused_with_every_scope_but_its_own() {
    let installation = Installation::new().await;
    let tenant = installation.create_tenant(&DatabaseName::main());
    let credentials: BTreeMap<&str, String> = EVERY_SCOPE
        .into_iter()
        .map(|scope| (scope, installation.issue_credential(&tenant, &[scope])))
        .collect();
    let server = installation.serve().await;
    let api = Api::new(server.url()).await;
    let operations = operations(api.description());
    for (operation, required) in OPERATIONS
        .iter()
        .filter_map(|operation| match operation.kind {
            Kind::Management(scope) => Some((operation.id, scope)),
            _ => None,
        })
    {
        let Operation { method, path, .. } = &operations[operation];
        for (scope, credential) in &credentials {
            let response = api
                .send(
                    api.request(method.clone(), &without_parameters(path))
                        .bearer_auth(credential),
                )
                .await;
            if *scope == required {
                assert_ne!(
                    response.code(),
                    json!("missing_scope"),
                    "{operation} with {scope}"
                );
                continue;
            }
            assert_eq!(
                (response.status, response.code()),
                (StatusCode::FORBIDDEN, json!("missing_scope")),
                "{operation} with {scope}"
            );
            let detail = response.json()["detail"].clone();
            assert!(
                detail
                    .as_str()
                    .is_some_and(|detail| detail.contains(required)),
                "{operation} with {scope} names {required}: {detail}"
            );
            assert_eq!(
                response.header("www-authenticate"),
                format!(
                    r#"Bearer realm="api_credential", error="insufficient_scope", scope="{required}""#
                ),
                "{operation} with {scope}"
            );
        }
    }
}
