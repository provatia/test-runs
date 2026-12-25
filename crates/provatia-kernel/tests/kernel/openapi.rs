//! The OpenAPI description: generated from the handlers, served by the
//! kernel, and committed as `docs/kernel-api/openapi.json`.

use std::collections::{BTreeMap, BTreeSet};
use std::future;

use axum::Router;
use axum::routing::get;
use provatia_kernel::endpoints::DESCRIPTION;
use provatia_service_testing::LocalServer;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::support::operations::{Kind, OPERATIONS};
use crate::support::{Api, Installation};

/// The description committed in the repository.
const COMMITTED: &str = include_str!("../../../../docs/kernel-api/openapi.json");

/// The paths of the operations that need no credential: the assets, which
/// a grant in the path authorises, and the description itself.
const OPEN_PATHS: [&str; 2] = ["/v1/assets/{grant}/{root}/{path}", "/v1/openapi.json"];

/// Each operation of `description`, with its method and path.
fn operations(description: &Value) -> Vec<(&str, &str, &Value)> {
    description["paths"]
        .as_object()
        .expect("the description has paths")
        .iter()
        .flat_map(|(path, item)| {
            item.as_object()
                .expect("a path item is an object")
                .iter()
                .map(move |(method, operation)| (method.as_str(), path.as_str(), operation))
        })
        .collect()
}

#[test]
fn the_committed_description_is_generated_from_the_handlers() {
    assert!(
        COMMITTED == format!("{}\n", *DESCRIPTION),
        "docs/kernel-api/openapi.json differs from the description the handlers generate; \
         regenerate it with: cargo run --package provatia-kernel -- openapi > docs/kernel-api/openapi.json"
    );
}

#[test]
fn the_api_guide_lists_every_problem_code_in_the_order_of_the_description() {
    let committed: Value =
        serde_json::from_str(COMMITTED).expect("the committed description is JSON");
    let described: Vec<&str> = committed["components"]["schemas"]["Code"]["enum"]
        .as_array()
        .expect("the description lists the problem codes")
        .iter()
        .map(|code| code.as_str().expect("a problem code is a string"))
        .collect();
    let listed: Vec<&str> = include_str!("../../../../docs/kernel-api/conventions.md")
        .lines()
        .filter_map(|line| {
            let mut cells = line.split(" | ");
            let status = cells.next()?.strip_prefix("| ")?;
            let code = cells.next()?.strip_prefix('`')?.strip_suffix('`')?;
            (status.len() == 3 && status.bytes().all(|digit| digit.is_ascii_digit()))
                .then_some(code)
        })
        .collect();
    assert_eq!(listed, described, "docs/kernel-api/conventions.md, Errors");
}

#[tokio::test]
async fn the_kernel_serves_the_committed_openapi_3_1_description() {
    let installation = Installation::new().await;
    let server = installation.serve().await;
    let api = Api::new(server.url()).await;
    let committed: Value =
        serde_json::from_str(COMMITTED).expect("the committed description is JSON");
    assert!(
        api.description() == &committed,
        "the served description differs from the committed one"
    );
    assert!(
        committed["openapi"]
            .as_str()
            .is_some_and(|version| version.starts_with("3.1."))
    );
}

/// services/api-conventions#Description matches behaviour
///
/// The client of the tests, [`Api`], checks each response against the served
/// description; here a stand-in kernel answers with a status the description
/// does not give.
#[tokio::test]
#[should_panic(expected = "does not describe the status 418")]
async fn a_response_the_served_description_does_not_describe_fails_its_test() {
    let kernel = Router::new()
        .route(
            "/v1/openapi.json",
            get(|| async { ([("content-type", "application/json")], COMMITTED) }),
        )
        .route("/v1/content", get(|| async { StatusCode::IM_A_TEAPOT }));
    let server = LocalServer::start(future::ready(kernel)).await;
    let api = Api::new(server.url()).await;
    api.send(api.request(Method::GET, "/v1/content")).await;
}

/// kernel/api-conventions#Credential of each endpoint in the description
#[test]
fn every_operation_but_the_open_ones_names_one_credential() {
    let description: Value = serde_json::from_str(COMMITTED).expect("the description is JSON");
    for (method, path, operation) in operations(&description) {
        if OPEN_PATHS.contains(&path) {
            assert!(operation.get("security").is_none(), "{method} {path}");
            continue;
        }
        let schemes: Vec<&String> = operation["security"]
            .as_array()
            .expect("the operation names its security")
            .iter()
            .flat_map(|requirement| requirement.as_object().expect("a requirement").keys())
            .collect();
        assert!(
            matches!(
                schemes.as_slice(),
                [scheme] if ["api_credential", "candidate_session_token", "operator_credential"]
                    .contains(&scheme.as_str())
            ),
            "{method} {path}: {schemes:?}"
        );
    }
}

#[test]
fn every_operation_has_an_identifier_of_its_own() {
    let description: Value = serde_json::from_str(COMMITTED).expect("the description is JSON");
    let operations = operations(&description);
    let identifiers: BTreeSet<&str> = operations
        .iter()
        .map(|(_, _, operation)| {
            operation["operationId"]
                .as_str()
                .expect("every operation has an operationId")
        })
        .collect();
    assert_eq!(identifiers.len(), operations.len(), "operationIds repeat");
}

/// The table the scope, isolation, and convention tests read holds every
/// operation of the description, and only those, each with the secret its
/// security requirement names and, for an API credential, the scope.
#[test]
fn the_operation_table_holds_each_operation_with_its_security_requirement() {
    let description: Value = serde_json::from_str(COMMITTED).expect("the description is JSON");
    let described: BTreeMap<&str, Value> = operations(&description)
        .into_iter()
        .map(|(_, _, operation)| {
            (
                operation["operationId"]
                    .as_str()
                    .expect("every operation has an operationId"),
                operation["security"].clone(),
            )
        })
        .collect();
    let tabled: BTreeMap<&str, Value> = OPERATIONS
        .iter()
        .map(|operation| {
            let security = match operation.kind {
                Kind::Management(scope) => json!([{ "api_credential": [scope] }]),
                Kind::Credential => json!([{ "api_credential": [] }]),
                Kind::Candidate => json!([{ "candidate_session_token": [] }]),
                Kind::Operator => json!([{ "operator_credential": [] }]),
                Kind::Open => Value::Null,
            };
            (operation.id, security)
        })
        .collect();
    assert_eq!(
        tabled, described,
        "tests/kernel/support/operations.rs lists every operation of the description with its security"
    );
}
