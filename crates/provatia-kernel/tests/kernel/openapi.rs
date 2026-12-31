//! The OpenAPI description: generated from the handlers, served by the
//! kernel, and committed as `docs/kernel-api/openapi.json`.

use std::future;

use axum::Router;
use axum::routing::get;
use provatia_kernel::endpoints::DESCRIPTION;
use provatia_service_testing::{Description, LocalServer};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::support::operations::{Kind, OPERATIONS};
use crate::support::{Api, Installation};

/// The description committed in the repository.
const COMMITTED: &str = include_str!("../../../../docs/kernel-api/openapi.json");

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

/// A run of the guide compares what its commands print. What none prints, such
/// as the answer to the save of a file, is held here.
#[test]
fn each_example_of_the_guide_is_of_a_schema_of_the_description() {
    let committed = serde_json::from_str(COMMITTED).expect("the committed description is JSON");
    let description = Description::new(committed);
    for page in [
        include_str!("../../../../docs/kernel-api/candidate.md"),
        include_str!("../../../../docs/kernel-api/conventions.md"),
        include_str!("../../../../docs/kernel-api/events.md"),
    ] {
        description.check_examples(page);
    }
}

#[tokio::test]
async fn the_kernel_serves_the_committed_openapi_3_1_description() {
    let installation = Installation::new().await;
    let server = installation.serve().await;
    let api = Api::new(server.url()).await;
    let answer = api.send(api.request(Method::GET, "/v1/openapi.json")).await;
    let committed: Value =
        serde_json::from_str(COMMITTED).expect("the committed description is JSON");
    assert!(
        answer.json() == committed,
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

/// The table the scope, isolation, and convention tests read holds every
/// operation of the description, and only those, each once with the secret
/// its security requirement names and, for an API credential, the scope.
///
/// kernel/api-conventions#Credential of each endpoint in the description
#[test]
fn the_operation_table_holds_each_operation_with_its_security_requirement() {
    let description: Value = serde_json::from_str(COMMITTED).expect("the description is JSON");
    let paths = description["paths"].as_object();
    let mut described: Vec<(&str, Value)> = paths
        .expect("the description has paths")
        .values()
        .flat_map(|item| item.as_object().expect("a path item is an object").values())
        .map(|operation| {
            let id = operation["operationId"].as_str();
            (
                id.expect("every operation has an operationId"),
                operation["security"].clone(),
            )
        })
        .collect();
    let mut tabled: Vec<(&str, Value)> = OPERATIONS
        .iter()
        .map(|operation| {
            let security = match operation.kind {
                Kind::Management(scope) => json!([{ "api_credential": [scope] }]),
                Kind::Credential => json!([{ "api_credential": [] }]),
                Kind::Candidate => json!([{ "candidate_session_token": [] }]),
                Kind::Open => Value::Null,
            };
            (operation.id, security)
        })
        .collect();
    described.sort_by_key(|(id, _)| *id);
    tabled.sort_by_key(|(id, _)| *id);
    assert_eq!(
        tabled, described,
        "tests/kernel/support/operations.rs lists every operation of the description with its security"
    );
}
