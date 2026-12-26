//! The refusals every endpoint shares, each asked of every endpoint that the
//! description promises it of: of a suspended tenant, of a database that
//! does not answer, and of a failure of the kernel; and what every endpoint
//! that takes an idempotency key does for it once.

use provatia_kernel::configuration::{self, DatabaseName};
use provatia_service_testing::FreezingProxy;
use reqwest::StatusCode;
use serde_json::json;

use crate::support::endpoints::EveryEndpoint;
use crate::support::operations::{EVERY_SCOPE, Kind};
use crate::support::{Installation, Tenant, TenantClient};

/// kernel/access#Suspended tenant
/// kernel/access#Asset URL of a suspended tenant
/// kernel/access#Candidate of a suspended tenant
#[tokio::test]
async fn every_endpoint_that_takes_a_tenants_secret_refuses_a_suspended_tenant() {
    let tenant = Tenant::new(&EVERY_SCOPE).await;
    let endpoints = EveryEndpoint::new(&tenant.client).await;
    let suspend = ["tenant", "suspend", "--tenant", tenant.client.tenant()];
    tenant.installation().run(&suspend);
    endpoints
        .all_refuse(
            |name, _| name != "get_openapi_description",
            StatusCode::FORBIDDEN,
            "tenant_suspended",
        )
        .await;
}

/// kernel/safe-exam-browser#Save without the headers
#[tokio::test]
async fn every_endpoint_of_a_candidate_refuses_a_browser_that_is_not_safe_exam_browser() {
    let tenant = Tenant::new(&EVERY_SCOPE).await;
    let endpoints = EveryEndpoint::new(&tenant.client).await;
    endpoints
        .change_delivery(&json!({ "safe_exam_browser": {
            "config_key": "ab".repeat(32),
            "browser_exam_keys": ["cd".repeat(32)],
        } }))
        .await;
    endpoints
        .all_refuse(
            |_, kind| kind == Kind::Candidate,
            StatusCode::FORBIDDEN,
            "safe_exam_browser_required",
        )
        .await;
}

/// services/operations#Database server gone during requests
/// services/api-conventions#Database too busy for a while
#[tokio::test]
async fn every_endpoint_says_when_to_ask_again_while_the_database_does_not_answer() {
    let installation = Installation::new().await;
    let direct = installation.database(&DatabaseName::main()).url();
    let (proxy, url) = FreezingProxy::before(direct).await;
    let server = installation
        .serve_with(&[(configuration::DATABASE_URL, &url)])
        .await;
    let client = TenantClient::new(server.url(), installation.credential(&EVERY_SCOPE)).await;
    let endpoints = EveryEndpoint::new(&client).await;
    proxy.freeze();
    endpoints
        .all_refuse(
            |name, _| name != "get_openapi_description",
            StatusCode::SERVICE_UNAVAILABLE,
            "temporarily_unavailable",
        )
        .await;
}

#[tokio::test]
async fn every_endpoint_answers_a_failure_of_the_kernel_without_its_cause() {
    let tenant = Tenant::new(&EVERY_SCOPE).await;
    let endpoints = EveryEndpoint::new(&tenant.client).await;
    sqlx::raw_sql(
        "ALTER TABLE api_credentials RENAME TO lost_credentials;
         ALTER TABLE candidate_session_tokens RENAME TO lost_tokens;
         ALTER TABLE tenant_directory RENAME TO lost_tenants;
         ALTER TABLE assets RENAME TO lost_assets;",
    )
    .execute(&tenant.database())
    .await
    .expect("the tables are renamed");
    endpoints
        .all_refuse(
            |name, _| name != "get_openapi_description",
            StatusCode::INTERNAL_SERVER_ERROR,
            "internal_error",
        )
        .await;
}

/// services/api-conventions#Idempotency key with a space
/// services/api-conventions#Key reused with a different body
#[tokio::test]
async fn every_endpoint_that_takes_an_idempotency_key_refuses_an_invalid_one_and_another_s() {
    let tenant = Tenant::new(&EVERY_SCOPE).await;
    let endpoints = EveryEndpoint::new(&tenant.client).await;
    endpoints.all_check_idempotency_keys().await;
}

/// services/api-conventions#Repeated issue of a secret
#[tokio::test]
async fn every_endpoint_that_takes_an_idempotency_key_acts_once_for_it() {
    let tenant = Tenant::new(&EVERY_SCOPE).await;
    let names = EveryEndpoint::new(&tenant.client).await.taking_a_key();
    // The attempt has no time limit, no item replaced, and no score awaited,
    // and an erasure forgets its key once its data is removed: the tests of
    // interrupted requests, of rescoring, and of erasure repeat these.
    let elsewhere = [
        "erase_candidate",
        "grant_time",
        "rescore_delivery",
        "supply_external_scores",
    ];
    for name in &names {
        if !elsewhere.contains(&name.as_str()) {
            let client = tenant.other_tenant(&EVERY_SCOPE).await;
            let endpoints = EveryEndpoint::new(&client).await;
            endpoints.acts_once(&tenant.database(), name).await;
        }
    }
}
