//! Tenants: creating, listing, retrieving, suspending, and reinstating them
//! through the operator endpoints, with the operator credential, which
//! authorises no other endpoint and which no API credential replaces, and
//! from the command line.

use std::time::Duration;

use provatia_kernel::configuration::{self, DatabaseName};
use provatia_kernel::id::TenantId;
use provatia_service_testing::{FreezingProxy, http_client, wait_for_locks};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use sqlx::PgPool;
use sqlx::postgres::PgListener;

use crate::support::{
    Api, CONFIGURED_OPERATOR_CREDENTIAL, CandidateAttempt, Checked, Installation, OperatorClient,
    POLL_DEADLINE, Tenant, TenantClient, eu2, image_source, lock_table, poll, poll_within,
};

/// The time within which every kernel instance refuses a suspended tenant
/// (`specs/kernel/access` "Tenant suspension").
const SUSPENSION_REACHES_EVERY_INSTANCE: Duration = Duration::from_secs(5);

/// How long a listener waits for the notification of a change a command
/// committed before it exited: a notification sent arrives in well under
/// this, and one never sent never does.
const NOTIFIED_DEADLINE: Duration = Duration::from_secs(10);

/// Takes from the directory's role the right to read the tenant directory
/// of `database`, and returns the answer to `send` once the reads have
/// failed for the 5 seconds "Tenant suspension" allows, asserting that it
/// is a refusal. Every read that succeeded began before the right was
/// taken, so the instance has by then not read the suspended tenants for 5
/// seconds (`specs/kernel/access` "Suspensions unread").
async fn refused_once_the_directory_is_unread(
    database: &PgPool,
    send: impl AsyncFnOnce() -> Checked,
) -> Checked {
    sqlx::query("REVOKE SELECT ON tenant_directory FROM provatia_directory")
        .execute(database)
        .await
        .expect("the directory role may no longer read the directory");
    tokio::time::sleep(SUSPENSION_REACHES_EVERY_INSTANCE).await;
    let refused = send().await;
    assert_eq!(
        (refused.status, refused.code()),
        (
            StatusCode::SERVICE_UNAVAILABLE,
            json!("temporarily_unavailable")
        ),
        "{}",
        refused.text()
    );
    refused
}

/// The tables of `database` that hold rows of `tenant`, with how many each
/// holds, read as the test server's user, whom row-level security does not
/// limit.
async fn rows_of(database: &PgPool, tenant: &str) -> Vec<(String, i64)> {
    let tenant = tenant
        .parse::<TenantId>()
        .expect("a tenant identifier")
        .uuid();
    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT table_name::text FROM information_schema.columns
         WHERE table_schema = 'public' AND column_name = 'tenant_id' ORDER BY table_name",
    )
    .fetch_all(database)
    .await
    .expect("the tables are listed");
    let mut rows = Vec::new();
    for table in tables {
        // The name comes from the catalogue of the test's own database.
        let count: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            r#"SELECT count(*) FROM "{table}" WHERE tenant_id = $1"#
        )))
        .bind(tenant)
        .fetch_one(database)
        .await
        .expect("the rows are counted");
        if count > 0 {
            rows.push((table, count));
        }
    }
    rows
}

/// The JSON object `provatia-kernel` prints, run with `arguments` on
/// `installation`.
fn printed(installation: &Installation, arguments: &[&str]) -> Value {
    serde_json::from_str(&installation.run(arguments)).expect("a JSON object is printed")
}

/// kernel/access#Tenant created by a control plane
#[tokio::test]
async fn a_credential_issued_through_the_operator_endpoints_authenticates_its_tenant() {
    let installation = Installation::new().await;
    let server = installation.serve().await;
    let operator = OperatorClient::new(server.url()).await;
    let created = operator
        .post_json(
            "/v1/tenants",
            &json!({ "name": "Northfield", "database": "main" }),
            None,
        )
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.text());
    let tenant = created.json();
    let id = tenant["id"].as_str().expect("the tenant has an identifier");
    assert_eq!(created.header("location"), format!("/v1/tenants/{id}"));
    assert_eq!(
        operator.get(&format!("/v1/tenants/{id}")).await.json(),
        tenant
    );

    let credential = operator.issue_credential(id, &["content:read"]).await;
    assert!(
        credential.starts_with(&format!("pvk_{id}_")),
        "{credential}"
    );
    let client = TenantClient::new(server.url(), credential).await;
    let content = client.get("/v1/content").await;
    assert_eq!(content.status, StatusCode::OK);
    assert_eq!(content.json(), json!({ "data": [] }));
}

/// kernel/access#Listing tenants
#[tokio::test]
async fn the_tenants_are_listed_with_their_names_and_databases() {
    let names = [
        DatabaseName::main(),
        "eu_2".parse().expect("eu_2 is a database name"),
    ];
    let installation = Installation::with_databases(&names).await;
    let server = installation.serve().await;
    let operator = OperatorClient::new(server.url()).await;
    let northfield = operator.create_tenant("Northfield", "main").await;
    let southfield = operator.create_tenant("Southfield", "eu_2").await;
    let listed = operator.get("/v1/tenants").await;
    assert_eq!(listed.status, StatusCode::OK);
    let listed = listed.json();
    let tenants: Vec<Value> = listed["data"]
        .as_array()
        .expect("a page of tenants")
        .iter()
        .map(|tenant| json!([tenant["id"], tenant["name"], tenant["database"]]))
        .collect();
    assert_eq!(
        tenants,
        [
            json!([northfield["id"], "Northfield", "main"]),
            json!([southfield["id"], "Southfield", "eu_2"]),
        ]
    );
}

/// kernel/access#Tenant created on a named database
#[tokio::test]
async fn a_tenant_created_on_a_named_database_stores_its_data_there_alone() {
    let names = [
        DatabaseName::main(),
        "eu_2".parse().expect("eu_2 is a database name"),
    ];
    let installation = Installation::with_databases(&names).await;
    let server = installation.serve().await;
    let operator = OperatorClient::new(server.url()).await;
    let tenant = operator.create_tenant("Southfield", "eu_2").await;
    let id = tenant["id"].as_str().expect("the tenant has an identifier");
    let credential = operator
        .issue_credential(id, &["content:write", "deliveries:write"])
        .await;
    TenantClient::new(server.url(), credential)
        .await
        .deliver_planets()
        .await;

    assert_eq!(
        rows_of(&installation.pool(&DatabaseName::main()), id).await,
        [("tenant_directory".to_owned(), 1)],
        "main holds nothing of the tenant but its directory entry"
    );
    let on_eu_2 = rows_of(&installation.pool(&names[1]), id).await;
    assert!(
        on_eu_2.contains(&("deliveries".to_owned(), 1)),
        "{on_eu_2:?}"
    );
}

/// kernel/access#Creation whose directory entry fails
#[tokio::test]
async fn a_tenant_whose_directory_entry_fails_leaves_no_row_on_its_database() {
    let names = [
        DatabaseName::main(),
        "eu_2".parse().expect("eu_2 is a database name"),
    ];
    let installation = Installation::with_databases(&names).await;
    let server = installation.serve().await;
    let operator = OperatorClient::new(server.url()).await;
    // The entry waits for the lock until its lock timeout ends.
    let held = lock_table(
        &installation.pool(&DatabaseName::main()),
        "tenant_directory",
    )
    .await;
    let refused = operator
        .post_json(
            "/v1/tenants",
            &json!({ "name": "Southfield", "database": "eu_2" }),
            None,
        )
        .await;
    held.rollback().await.expect("the directory is released");
    assert_eq!(
        refused.status,
        StatusCode::SERVICE_UNAVAILABLE,
        "{}",
        refused.text()
    );
    assert_eq!(refused.json()["code"], "temporarily_unavailable");
    let tenants: i64 = sqlx::query_scalar("SELECT count(*) FROM tenants")
        .fetch_one(&installation.pool(&names[1]))
        .await
        .expect("the tenants are counted");
    assert_eq!(tenants, 0);
}

/// The client leaves while the directory entry waits for a lock it is not
/// given, which fails the creation once nobody waits for its answer.
#[tokio::test]
async fn a_creation_that_fails_once_its_client_has_left_leaves_no_row() {
    let names = [
        DatabaseName::main(),
        "eu_2".parse().expect("eu_2 is a database name"),
    ];
    let installation = Installation::with_databases(&names).await;
    let server = installation.serve().await;
    let operator = OperatorClient::new(server.url()).await;
    let main = installation.pool(&DatabaseName::main());
    let held = lock_table(&main, "tenant_directory").await;
    tokio::select! {
        _ = operator.create_tenant("Southfield", "eu_2") => panic!("the tenant is not placed"),
        () = wait_for_locks(&main, 1) => {}
    }
    let eu_2 = installation.pool(&names[1]);
    let tenants = async || {
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM tenants")
            .fetch_one(&eu_2)
            .await
            .expect("the tenants are counted")
    };
    assert_eq!(tenants().await, 1, "the row precedes its placement");
    // The kernel waits 10 seconds for a lock before it deletes the row.
    let limit = Duration::from_secs(10) + POLL_DEADLINE;
    let left = poll_within(limit, tenants, |tenants| *tenants == 0).await;
    assert_eq!(left, 0);
    held.rollback().await.expect("the directory is released");
}

/// kernel/access#Database not configured
#[tokio::test]
async fn a_tenant_is_not_created_on_a_database_that_is_not_configured() {
    let installation = Installation::new().await;
    let server = installation.serve().await;
    let operator = OperatorClient::new(server.url()).await;
    let refused = operator
        .post_json(
            "/v1/tenants",
            &json!({ "name": "Northfield", "database": "eu_2" }),
            None,
        )
        .await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_request"))
    );
    assert_eq!(refused.json()["errors"][0]["field"], "/database");
    assert_eq!(
        operator.get("/v1/tenants").await.json(),
        json!({ "data": [] })
    );
}

/// The command line takes a tenant's name of 1 to 255 characters, as the
/// operator endpoints do, and the directory holds no other.
#[tokio::test]
async fn a_tenant_name_of_256_characters_is_refused_by_the_command_and_the_directory() {
    let installation = Installation::new().await;
    let long = "N".repeat(256);
    let refusal = installation.run_refused(&["tenant", "create", "--name", &long]);
    assert!(refusal.contains("1 to 255 characters"), "{refusal}");
    let refused = sqlx::query(
        "INSERT INTO tenant_directory (tenant_id, name, database_name)
         VALUES (gen_random_uuid(), $1, 'main')",
    )
    .bind(&long)
    .execute(&installation.pool(&DatabaseName::main()))
    .await
    .expect_err("the directory refuses the name");
    let refused = refused
        .as_database_error()
        .expect("the database refuses the row");
    // 23514 is check_violation.
    assert_eq!(refused.code().as_deref(), Some("23514"), "{refused}");
}

/// kernel/access#API credential on an operator endpoint
#[tokio::test]
async fn an_api_credential_is_refused_on_the_operator_endpoints() {
    let installation = Installation::new().await;
    let credential = installation.credential(&["content:read"]);
    let server = installation.serve().await;
    let api = Api::new(server.url()).await;
    let refused = api.send(api.get("/v1/tenants", &credential)).await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::UNAUTHORIZED, json!("unauthenticated"))
    );
    assert_eq!(
        refused.header("www-authenticate"),
        r#"Bearer realm="operator_credential", error="invalid_token""#
    );
}

/// kernel/access#Operator credential on a management endpoint
#[tokio::test]
async fn the_operator_credential_is_refused_on_a_management_endpoint() {
    let installation = Installation::new().await;
    let server = installation.serve().await;
    let api = Api::new(server.url()).await;
    let refused = api
        .send(api.get("/v1/deliveries", CONFIGURED_OPERATOR_CREDENTIAL))
        .await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::UNAUTHORIZED, json!("unauthenticated"))
    );
}

/// kernel/access#No operator credential
#[tokio::test]
async fn a_kernel_without_an_operator_credential_refuses_every_operator_request() {
    let installation = Installation::new().await;
    let mut kernel = installation.spawn_without_operator_credential().await;
    let api = Api::new(&kernel.url).await;
    let refused = api
        .send(api.get("/v1/tenants", CONFIGURED_OPERATOR_CREDENTIAL))
        .await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::UNAUTHORIZED, json!("unauthenticated"))
    );
    kernel.stop().await;
}

/// An operator request holds a transaction on the tenant directory while it
/// acts on the tenant's database, so the directory's transactions take their
/// connections from a pool apart from the pool of tenant data, and requests
/// at once complete with a pool of one connection.
#[tokio::test]
async fn operator_requests_at_once_complete_with_a_pool_of_one_connection() {
    let installation = Installation::new().await;
    let mut kernel = installation
        .spawn(&[(configuration::DATABASE_POOL_SIZE, "1")])
        .await;
    let operator = OperatorClient::new(&kernel.url).await;
    let tenant = operator.create_tenant("Northfield", "main").await;
    let id = tenant["id"].as_str().expect("the tenant has an identifier");
    let issue = || operator.issue_credential(id, &["content:read"]);
    let secrets = tokio::join!(issue(), issue(), issue(), issue(), issue(), issue());
    assert!(
        secrets.0.starts_with(&format!("pvk_{id}_")),
        "each request issues a credential: {secrets:?}"
    );
    kernel.stop().await;
}

/// services/api-conventions#Key reused with a different body
#[tokio::test]
async fn the_operator_s_keys_are_kept_apart_from_each_tenant_s() {
    let installation = Installation::new().await;
    let server = installation.serve().await;
    let operator = OperatorClient::new(server.url()).await;
    let body = json!({ "name": "Northfield", "database": "main" });
    let first = operator
        .post_json("/v1/tenants", &body, Some("create-1"))
        .await;
    let repeat = operator
        .post_json("/v1/tenants", &body, Some("create-1"))
        .await;
    assert_eq!(repeat.status, StatusCode::CREATED);
    assert_eq!(repeat.json(), first.json());
    let reused = operator
        .post_json(
            "/v1/tenants",
            &json!({ "name": "Southfield", "database": "main" }),
            Some("create-1"),
        )
        .await;
    assert_eq!(
        (reused.status, reused.code()),
        (
            StatusCode::UNPROCESSABLE_ENTITY,
            json!("idempotency_key_reused")
        )
    );
    assert_eq!(
        operator.get("/v1/tenants").await.json()["data"]
            .as_array()
            .map(Vec::len),
        Some(1)
    );

    let tenant = first.json()["id"]
        .as_str()
        .expect("the tenant has an identifier")
        .to_owned();
    let credential = operator
        .issue_credential(&tenant, &["content:write", "deliveries:write"])
        .await;
    let client = TenantClient::new(server.url(), credential).await;
    let (import, _) = client.deliver_planets().await;
    let delivery = client
        .post_json(
            "/v1/deliveries",
            &json!({ "test": import["tests"][0]["id"], "test_version": 1 }),
            Some("create-1"),
        )
        .await;
    assert_eq!(delivery.status, StatusCode::CREATED, "{}", delivery.text());
}

/// services/api-conventions#Repeat after the window
#[tokio::test]
async fn an_operator_creation_repeated_after_24_hours_creates_a_second_tenant() {
    let installation = Installation::new().await;
    let server = installation.serve().await;
    let operator = OperatorClient::new(server.url()).await;
    let body = json!({ "name": "Northfield", "database": "main" });
    let first = operator
        .post_json("/v1/tenants", &body, Some("create-1"))
        .await
        .json();
    // As if the repeat came 25 hours after the first request.
    sqlx::query(
        "UPDATE operator_idempotency_keys SET created_at = created_at - interval '25 hours'",
    )
    .execute(&installation.pool(&DatabaseName::main()))
    .await
    .expect("the key is made older");
    let repeat = operator
        .post_json("/v1/tenants", &body, Some("create-1"))
        .await;
    assert_eq!(repeat.status, StatusCode::CREATED);
    assert_ne!(repeat.json()["id"], first["id"]);
    assert_eq!(
        operator.get("/v1/tenants").await.json()["data"]
            .as_array()
            .map(Vec::len),
        Some(2),
        "a second tenant is created"
    );
}

/// Suspends `tenant` through `operator`, returning the tenant.
async fn suspend(operator: &OperatorClient, tenant: &str) -> Value {
    let suspended = operator
        .post_json(
            &format!("/v1/tenants/{tenant}/suspension"),
            &json!({}),
            None,
        )
        .await;
    assert_eq!(suspended.status, StatusCode::OK, "{}", suspended.text());
    suspended.json()
}

/// Asserts that `response` refuses a request of a suspended tenant made
/// with a secret of the security scheme `realm`.
fn assert_suspended(response: &Checked, realm: &str) {
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::FORBIDDEN, json!("tenant_suspended")),
        "{}",
        response.text()
    );
    assert_eq!(
        response.header("www-authenticate"),
        format!(r#"Bearer realm="{realm}""#)
    );
}

/// kernel/access#Suspended tenant
/// kernel/access#Data kept through suspension
/// kernel/access#Reinstating a tenant
#[tokio::test]
async fn a_suspended_tenant_is_refused_and_keeps_its_data_until_reinstated() {
    let tenant = Tenant::new(&["content:write", "deliveries:read", "deliveries:write"]).await;
    let (import, first) = tenant.client.deliver_planets().await;
    let test = import["tests"][0]["id"].clone();
    let second = tenant
        .client
        .deliver_test(test.as_str().expect("a test"))
        .await;
    let operator = tenant.operator().await;
    let id = tenant.client.tenant().to_owned();
    assert_eq!(suspend(&operator, &id).await["state"], "suspended");

    let refused = tenant
        .client
        .post_json(
            "/v1/deliveries",
            &json!({ "test": test, "test_version": 1 }),
            None,
        )
        .await;
    assert_suspended(&refused, "api_credential");
    let forged = format!("pvk_{id}_{}", "0".repeat(64));
    let unverified = tenant
        .client
        .api
        .send(tenant.client.api.get("/v1/deliveries", &forged))
        .await;
    assert_eq!(
        (unverified.status, unverified.code()),
        (StatusCode::UNAUTHORIZED, json!("unauthenticated")),
        "a secret not verified is not told of the suspension"
    );

    let reinstated = operator
        .post_json(&format!("/v1/tenants/{id}/reinstatement"), &json!({}), None)
        .await;
    assert_eq!(reinstated.json()["state"], "active");
    let listed = tenant.client.get("/v1/deliveries").await;
    assert_eq!(listed.status, StatusCode::OK);
    let listed: Vec<Value> = listed.json()["data"]
        .as_array()
        .expect("a page of deliveries")
        .iter()
        .map(|delivery| delivery["id"].clone())
        .collect();
    assert_eq!(
        listed,
        [json!(first), json!(second)],
        "no delivery is created"
    );
}

/// kernel/access#Suspension seen by another instance
#[tokio::test]
async fn a_suspension_through_one_instance_is_refused_by_another() {
    let tenant = Tenant::new(&["content:read"]).await;
    let other = tenant.serve_again().await;
    let client = TenantClient::new(other.url(), tenant.client.credential().to_owned()).await;
    assert_eq!(client.get("/v1/content").await.status, StatusCode::OK);
    suspend(&tenant.operator().await, tenant.client.tenant()).await;
    let refused = poll_within(
        SUSPENSION_REACHES_EVERY_INSTANCE,
        async || client.get("/v1/content").await,
        |response| response.status != StatusCode::OK,
    )
    .await;
    assert_suspended(&refused, "api_credential");
}

/// kernel/access#Suspension seen by another instance
///
/// A suspension whose notification is lost, as when the instance that made
/// it stops before sending it, reaches every instance by its periodic read
/// of the directory.
#[tokio::test]
async fn a_suspension_without_a_notification_is_refused_by_every_instance() {
    let tenant = Tenant::new(&["content:read"]).await;
    let other = tenant.serve_again().await;
    let other_client = TenantClient::new(other.url(), tenant.client.credential().to_owned()).await;
    let clients = [&tenant.client, &other_client];
    for client in clients {
        assert_eq!(client.get("/v1/content").await.status, StatusCode::OK);
    }
    sqlx::query("UPDATE tenant_directory SET state = 'suspended' WHERE tenant_id = $1")
        .bind(
            tenant
                .client
                .tenant()
                .parse::<TenantId>()
                .expect("a tenant identifier")
                .uuid(),
        )
        .execute(&tenant.database())
        .await
        .expect("the tenant is suspended without a notification");
    for client in clients {
        let refused = poll_within(
            SUSPENSION_REACHES_EVERY_INSTANCE,
            async || client.get("/v1/content").await,
            |response| response.status != StatusCode::OK,
        )
        .await;
        assert_suspended(&refused, "api_credential");
    }
}

/// kernel/access#Tenant directory unreadable
/// kernel/operations#Suspended tenants unread
///
/// Every read fails once the directory's role may no longer read the
/// directory.
#[tokio::test]
async fn an_instance_that_cannot_read_the_directory_is_unready_and_refuses_every_tenant_until_it_can()
 {
    let tenant = Tenant::new(&["content:read"]).await;
    assert_eq!(
        tenant.client.get("/v1/content").await.status,
        StatusCode::OK
    );
    let grant = async |statement: &'static str| {
        sqlx::query(statement)
            .execute(&tenant.database())
            .await
            .expect("the directory role's right is changed");
    };
    // Readiness is outside the API's description, against which the
    // client checks what it sends.
    let readiness = async || {
        tenant
            .client
            .request(Method::GET, "/health/ready")
            .send()
            .await
            .expect("the kernel answers")
            .status()
    };
    refused_once_the_directory_is_unread(&tenant.database(), async || {
        tenant.client.get("/v1/content").await
    })
    .await;
    assert_eq!(readiness().await, StatusCode::SERVICE_UNAVAILABLE);
    grant("GRANT SELECT ON tenant_directory TO provatia_directory").await;
    let accepted = poll(
        async || tenant.client.get("/v1/content").await,
        |response| response.status == StatusCode::OK,
    )
    .await;
    assert_eq!(accepted.status, StatusCode::OK, "{}", accepted.text());
    assert_eq!(readiness().await, StatusCode::OK);
}

/// kernel/access#Asset URL while the tenant directory is unreadable
#[tokio::test]
async fn an_instance_that_cannot_read_the_directory_refuses_asset_urls() {
    let attempt = CandidateAttempt::start().await;
    let view = attempt.item().await.json();
    let image = image_source(view["markup"].as_str().expect("the item has markup")).to_owned();
    let api = &attempt.tenant.client.api;
    assert_eq!(api.load(&image).await.status, StatusCode::OK);
    refused_once_the_directory_is_unread(&attempt.tenant.database(), async || {
        api.load(&image).await
    })
    .await;
}

/// kernel/access#Database that answers late
///
/// A pool tests a connection it hands out for 500 ms, which a round trip of
/// 600 ms outlasts, and opening another takes several round trips: a read of
/// the suspended tenants through it would come too late.
#[tokio::test]
async fn an_instance_whose_database_answers_late_knows_the_suspended_tenants() {
    let installation = Installation::new().await;
    let direct = installation.database(&DatabaseName::main()).url();
    let (proxy, url) = FreezingProxy::before(direct).await;
    let kernel = installation
        .serve_with(&[(configuration::DATABASE_URL, &url)])
        .await;
    let readiness = kernel
        .url()
        .join("health/ready")
        .expect("readiness has a URL");
    proxy.slow_down(Duration::from_millis(300));
    let late_since = tokio::time::Instant::now();
    while late_since.elapsed() < Duration::from_secs(10) {
        let status = http_client()
            .get(readiness.clone())
            .send()
            .await
            .expect("the kernel answers")
            .status();
        assert_eq!(
            status,
            StatusCode::OK,
            "{:?} after the database began to answer late",
            late_since.elapsed()
        );
    }
}

/// kernel/access#Retrieving a tenant and an API credential
#[tokio::test]
async fn the_operator_retrieves_a_tenant_and_an_api_credential() {
    let installation = Installation::new().await;
    let server = installation.serve().await;
    let operator = OperatorClient::new(server.url()).await;
    let tenant = operator.create_tenant("Northfield", "main").await;
    let id = tenant["id"].as_str().expect("the tenant has an identifier");
    assert_eq!(
        operator.get(&format!("/v1/tenants/{id}")).await.json(),
        tenant
    );

    let mut issued = operator
        .post_json(
            &format!("/v1/tenants/{id}/credentials"),
            &json!({ "scopes": ["content:read"] }),
            None,
        )
        .await
        .json();
    issued
        .as_object_mut()
        .expect("the credential is an object")
        .remove("secret")
        .expect("the issuing response holds the secret");
    let credential = issued["id"]
        .as_str()
        .expect("the credential has an identifier");
    let retrieved = operator
        .get(&format!("/v1/tenants/{id}/credentials/{credential}"))
        .await;
    assert_eq!(retrieved.status, StatusCode::OK, "{}", retrieved.text());
    assert_eq!(retrieved.json(), issued);
}

/// kernel/access#Candidate of a suspended tenant
#[tokio::test]
async fn a_candidate_of_a_suspended_tenant_is_refused() {
    let attempt = CandidateAttempt::start().await;
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    suspend(
        &attempt.tenant.operator().await,
        attempt.tenant.client.tenant(),
    )
    .await;
    assert_suspended(&attempt.item().await, "candidate_session_token");
}

/// kernel/access#Asset URL of a suspended tenant
#[tokio::test]
async fn an_asset_url_of_a_suspended_tenant_is_refused() {
    let attempt = CandidateAttempt::start().await;
    let view = attempt.item().await.json();
    let image = image_source(view["markup"].as_str().expect("the item has markup")).to_owned();
    let api = &attempt.tenant.client.api;
    assert_eq!(api.load(&image).await.status, StatusCode::OK);
    suspend(
        &attempt.tenant.operator().await,
        attempt.tenant.client.tenant(),
    )
    .await;
    let refused = api.load(&image).await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::FORBIDDEN, json!("tenant_suspended"))
    );
}

/// services/api-conventions#Repeated suspension
#[tokio::test]
async fn a_repeated_suspension_acts_on_nothing_and_returns_the_tenant_as_it_is() {
    let tenant = Tenant::new(&["content:read"]).await;
    let operator = tenant.operator().await;
    let id = tenant.client.tenant().to_owned();
    let path = format!("/v1/tenants/{id}/suspension");
    operator
        .post_json(&path, &json!({}), Some("suspend-1"))
        .await;
    operator
        .post_json(&format!("/v1/tenants/{id}/reinstatement"), &json!({}), None)
        .await;
    let repeat = operator
        .post_json(&path, &json!({}), Some("suspend-1"))
        .await;
    assert_eq!(repeat.status, StatusCode::OK);
    assert_eq!(repeat.json()["state"], "active");
    assert_eq!(
        tenant.client.get("/v1/content").await.status,
        StatusCode::OK
    );
}

/// kernel/operations#Tenants listed and retrieved from the command line
#[tokio::test]
async fn the_tenant_commands_print_what_the_operator_endpoints_answer() {
    let eu2 = eu2();
    let installation = Installation::with_databases(&[DatabaseName::main(), eu2.clone()]).await;
    let northfield = installation.create_tenant(&DatabaseName::main());
    installation.create_tenant(&eu2);
    let server = installation.serve().await;
    let operator = OperatorClient::new(server.url()).await;

    let listed: Vec<Value> = installation
        .run(&["tenant", "list"])
        .lines()
        .map(|line| serde_json::from_str(line).expect("each line is a JSON object"))
        .collect();
    assert_eq!(
        json!(listed),
        operator.get("/v1/tenants").await.json()["data"]
    );
    assert_eq!(
        printed(&installation, &["tenant", "get", "--tenant", &northfield]),
        operator
            .get(&format!("/v1/tenants/{northfield}"))
            .await
            .json()
    );
}

/// kernel/operations#Tenant suspended from the command line
#[tokio::test]
async fn a_tenant_suspended_from_the_command_line_is_refused_until_reinstated_there() {
    let tenant = Tenant::new(&["content:read"]).await;
    let id = tenant.client.tenant().to_owned();
    let suspended = printed(
        tenant.installation(),
        &["tenant", "suspend", "--tenant", &id],
    );
    assert_eq!(
        suspended,
        tenant
            .operator()
            .await
            .get(&format!("/v1/tenants/{id}"))
            .await
            .json()
    );
    assert_eq!(suspended["state"], "suspended");
    let refused = poll(
        async || tenant.client.get("/v1/content").await,
        |response| response.status != StatusCode::OK,
    )
    .await;
    assert_suspended(&refused, "api_credential");

    let reinstated = printed(
        tenant.installation(),
        &["tenant", "reinstate", "--tenant", &id],
    );
    assert_eq!(reinstated["state"], "active");
    let accepted = poll(
        async || tenant.client.get("/v1/content").await,
        |response| response.status == StatusCode::OK,
    )
    .await;
    assert_eq!(accepted.status, StatusCode::OK);
}

/// kernel/operations#Tenant suspended from the command line
///
/// Every instance learns of the suspension from the notification, rather
/// than at its next read of the directory.
#[tokio::test]
async fn a_suspension_from_the_command_line_is_notified_before_the_command_exits() {
    let installation = Installation::new().await;
    let tenant = installation.create_tenant(&DatabaseName::main());
    let mut listener = PgListener::connect_with(&installation.pool(&DatabaseName::main()))
        .await
        .expect("a connection listens");
    listener
        .listen("provatia_directory")
        .await
        .expect("the directory's channel is listened on");

    printed(&installation, &["tenant", "suspend", "--tenant", &tenant]);

    let notified = tokio::time::timeout(NOTIFIED_DEADLINE, listener.recv())
        .await
        .expect("the suspension is notified")
        .expect("the notification is received");
    assert_eq!(notified.channel(), "provatia_directory");
}
