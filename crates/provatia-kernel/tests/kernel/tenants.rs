//! Tenants: creating, listing, retrieving, suspending, and reinstating them
//! through the operator endpoints, with the operator credential, which
//! authorises no other endpoint and which no API credential replaces, and
//! from the command line.

use std::time::Duration;

use provatia_kernel::configuration::{self, DatabaseName};
use provatia_service_testing::{FreezingProxy, wait_for_locks};
use reqwest::StatusCode;
use serde_json::{Value, json};

use crate::support::{
    Api, CANDIDATE, CONFIGURED_OPERATOR_CREDENTIAL, CandidateAttempt, Checked, Installation,
    OperatorClient, POLL_DEADLINE, Tenant, TenantClient, end_now, eu2, lock_table, poll,
    poll_within,
};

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

/// Asks `operator` for `change`, `suspension` or `reinstatement`, of `tenant`
/// with the idempotency key `key`.
async fn change_state(
    operator: &OperatorClient,
    tenant: &str,
    change: &str,
    key: Option<&str>,
) -> Checked {
    operator
        .post_json(&format!("/v1/tenants/{tenant}/{change}"), &json!({}), key)
        .await
}

/// Suspends `tenant` through `operator`, returning the tenant.
async fn suspend(operator: &OperatorClient, tenant: &str) -> Value {
    let suspended = change_state(operator, tenant, "suspension", None).await;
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

    let reinstated = change_state(&operator, &id, "reinstatement", None).await;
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
    assert_suspended(&client.get("/v1/content").await, "api_credential");
}

/// kernel/access#Suspended tenant
///
/// A request that the kernel received before is answered.
#[tokio::test]
async fn a_request_received_before_its_tenant_is_suspended_is_answered() {
    let tenant = Tenant::new(&["attempts:write"]).await;
    let operator = tenant.operator().await;
    let database = tenant.database();
    let erase = async |key| {
        let candidate = json!({ "candidate": CANDIDATE });
        tenant
            .client
            .post_json("/v1/erasures", &candidate, Some(key))
            .await
    };
    let held = lock_table(&database, "idempotency_keys").await;
    let (received, ()) = tokio::join!(erase("erase-1"), async {
        wait_for_locks(&database, 1).await;
        suspend(&operator, tenant.client.tenant()).await;
        held.rollback().await.expect("the keys are released");
    });
    assert_eq!(received.status, StatusCode::ACCEPTED, "{}", received.text());
    assert_suspended(&erase("erase-2").await, "api_credential");
}

/// kernel/access#Suspension not recorded in the tenant directory
/// kernel/access#Reinstatement not recorded on the tenant's database
///
/// A trigger that PostgreSQL runs at the end of a transaction fails its
/// commit.
#[tokio::test]
async fn a_change_of_state_that_fails_half_way_is_completed_when_given_again() {
    let (main, eu2) = (DatabaseName::main(), eu2());
    let installation = Installation::with_databases(&[main.clone(), eu2.clone()]).await;
    let server = installation.serve().await;
    let operator = OperatorClient::new(server.url()).await;
    let tenant = installation.create_tenant(&eu2);
    let credential = installation.issue_credential(&tenant, &["content:read"]);
    let client = TenantClient::new(server.url(), credential).await;
    let shown =
        async || operator.get(&format!("/v1/tenants/{tenant}")).await.json()["state"].clone();
    for (change, database, table, completed) in [
        ("suspension", &main, "tenant_directory", "suspended"),
        ("reinstatement", &eu2, "tenants", "active"),
    ] {
        let database = installation.pool(database);
        // The table is one of the kernel's, which the test names.
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
            "CREATE FUNCTION test_fail() RETURNS trigger LANGUAGE plpgsql AS $$
             BEGIN RAISE EXCEPTION 'the commit fails'; END $$;
             CREATE CONSTRAINT TRIGGER test_fail AFTER UPDATE ON {table}
                 DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION test_fail();"
        )))
        .execute(&database)
        .await
        .expect("the trigger is created");
        let failed = change_state(&operator, &tenant, change, Some(change)).await;
        assert_eq!(
            (failed.status, failed.code()),
            (StatusCode::INTERNAL_SERVER_ERROR, json!("internal_error")),
            "{change}"
        );
        assert_eq!(shown().await, "active", "{change}");
        assert_suspended(&client.get("/v1/content").await, "api_credential");

        sqlx::raw_sql("DROP FUNCTION test_fail() CASCADE")
            .execute(&database)
            .await
            .expect("the trigger is dropped");
        let given_again = change_state(&operator, &tenant, change, Some(change)).await;
        assert_eq!(given_again.json()["state"], completed, "{change}");
        assert_eq!(shown().await, completed, "{change}");
        let accepted = client.get("/v1/content").await.status == StatusCode::OK;
        assert_eq!(accepted, completed == "active", "{change}");
    }
}

/// kernel/operations#Database of other tenants lost
#[tokio::test]
async fn a_tenant_is_served_while_the_database_of_others_does_not_answer() {
    let names = [DatabaseName::main(), eu2()];
    let further = format!("{}EU2", configuration::DATABASE_URL_PREFIX);
    for (lost, variable, home) in [
        (&names[0], configuration::DATABASE_URL, &names[1]),
        (&names[1], further.as_str(), &names[0]),
    ] {
        let installation = Installation::with_databases(&names).await;
        let (proxy, url) = FreezingProxy::before(installation.database(lost).url()).await;
        let kernel = installation.serve_with(&[(variable, &url)]).await;
        let tenant = installation.create_tenant(home);
        let credential = installation.issue_credential(&tenant, &["content:read"]);
        let client = TenantClient::new(kernel.url(), credential).await;
        assert_eq!(client.get("/v1/content").await.status, StatusCode::OK);
        proxy.freeze();
        let listed = client.get("/v1/content").await;
        assert_eq!(
            listed.status,
            StatusCode::OK,
            "without {lost}: {}",
            listed.text()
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

/// kernel/access#Attempt that ends during a suspension
#[tokio::test]
async fn an_attempt_of_a_suspended_tenant_ends_with_its_delivery() {
    let attempt = CandidateAttempt::start_ending("2100-01-01T00:00:00Z").await;
    let operator = attempt.tenant.operator().await;
    let client = &attempt.tenant.client;
    suspend(&operator, client.tenant()).await;

    let database = attempt.tenant.database();
    end_now(&database, &attempt.delivery).await;
    let state = poll(
        async || {
            sqlx::query_scalar::<_, String>("SELECT state FROM attempts")
                .fetch_one(&database)
                .await
                .expect("the attempt's state is read")
        },
        |state| state == "completed",
    )
    .await;
    assert_eq!(state, "completed");

    change_state(&operator, client.tenant(), "reinstatement", None).await;
    let result = client
        .get(&format!("/v1/attempts/{}/result", attempt.id))
        .await;
    assert_eq!(result.status, StatusCode::OK, "{}", result.text());
}

/// services/api-conventions#Repeated suspension
#[tokio::test]
async fn a_repeated_suspension_acts_on_nothing_and_returns_the_tenant_as_it_is() {
    let tenant = Tenant::new(&["content:read"]).await;
    let operator = tenant.operator().await;
    let id = tenant.client.tenant().to_owned();
    change_state(&operator, &id, "suspension", Some("suspend-1")).await;
    change_state(&operator, &id, "reinstatement", None).await;
    let repeat = change_state(&operator, &id, "suspension", Some("suspend-1")).await;
    assert_eq!(repeat.status, StatusCode::OK);
    assert_eq!(repeat.json()["state"], "active");
    assert_eq!(
        tenant.client.get("/v1/content").await.status,
        StatusCode::OK
    );
}

/// kernel/operations#Tenants listed from the command line
#[tokio::test]
async fn the_list_of_tenants_prints_what_the_operator_endpoint_answers() {
    let eu2 = eu2();
    let installation = Installation::with_databases(&[DatabaseName::main(), eu2.clone()]).await;
    installation.create_tenant(&DatabaseName::main());
    installation.create_tenant(&eu2);
    let server = installation.serve().await;
    let operator = OperatorClient::new(server.url()).await;

    let listed: Vec<Value> = installation
        .run(&["tenant", "list"])
        .lines()
        .map(|line| serde_json::from_str(line).expect("each line is a JSON object"))
        .collect();
    assert_eq!(listed.len(), 2);
    assert_eq!(
        json!(listed),
        operator.get("/v1/tenants").await.json()["data"]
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
    assert_suspended(&tenant.client.get("/v1/content").await, "api_credential");

    let reinstated = printed(
        tenant.installation(),
        &["tenant", "reinstate", "--tenant", &id],
    );
    assert_eq!(reinstated["state"], "active");
    assert_eq!(
        tenant.client.get("/v1/content").await.status,
        StatusCode::OK
    );
}
