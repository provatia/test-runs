//! Tenants: created, listed, suspended, and reinstated by the operator's
//! commands, and what the requests of a suspended one are answered.

use provatia_service_testing::wait_for_locks;
use reqwest::StatusCode;
use serde_json::{Value, json};

use crate::support::{
    CANDIDATE, CandidateAttempt, Checked, Installation, Tenant, end_now, lock_table, poll,
};

/// Changes the state of `tenant` by the command `change`, `suspend` or
/// `reinstate`, returning the tenant it prints.
fn change_state(installation: &Installation, change: &str, tenant: &str) -> Value {
    installation
        .objects(&["tenant", change, "--tenant", tenant])
        .remove(0)
}

/// Asserts that `response` refuses a request of a suspended tenant.
fn assert_suspended(response: &Checked) {
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::FORBIDDEN, json!("tenant_suspended")),
        "{}",
        response.text()
    );
    assert_eq!(
        response.header("www-authenticate"),
        r#"Bearer realm="api_credential""#
    );
}

/// kernel/operations#Tenants listed from the command line
#[tokio::test]
async fn each_tenant_is_listed_with_its_name_and_its_state() {
    let installation = Installation::new().await;
    let create = |name: &str| installation.run(&["tenant", "create", "--name", name]);
    let northfield = create("Northfield");
    let southfield = create("Southfield");
    change_state(&installation, "suspend", &southfield);

    let listed = installation.objects(&["tenant", "list"]);

    let members = ["id", "name", "state"];
    let tenants: Vec<Value> = listed
        .iter()
        .map(|tenant| json!(members.map(|member| &tenant[member])))
        .collect();
    assert_eq!(
        tenants,
        [
            json!([northfield, "Northfield", "active"]),
            json!([southfield, "Southfield", "suspended"]),
        ]
    );
}

/// The command reads a hundred tenants at a time.
#[tokio::test]
async fn every_tenant_is_listed_once_however_many_there_are() {
    let installation = Installation::new().await;
    sqlx::query(
        "INSERT INTO tenants (tenant_id, name, asset_key, event_key)
         SELECT gen_random_uuid(), 'Tenant ' || number, sha256(''), sha256('')
         FROM generate_series(1, 201) AS number",
    )
    .execute(&installation.pool())
    .await
    .expect("the tenants are entered");
    let listed = installation.objects(&["tenant", "list"]);
    let mut names: Vec<String> = listed
        .iter()
        .map(|tenant| tenant["name"].as_str().expect("a name").to_owned())
        .collect();
    names.sort();
    let mut entered: Vec<String> = (1..=201).map(|number| format!("Tenant {number}")).collect();
    entered.sort();
    assert_eq!(names, entered);
}

/// The command takes a tenant's name of 1 to 255 characters, and the database
/// holds no other.
#[tokio::test]
async fn a_tenant_name_of_256_characters_is_refused_by_the_command_and_the_database() {
    let installation = Installation::new().await;
    let long = "N".repeat(256);
    let refusal = installation.run_refused(&["tenant", "create", "--name", &long]);
    assert!(refusal.contains("1 to 255 characters"), "{refusal}");
    let refused = sqlx::query(
        "INSERT INTO tenants (tenant_id, name, asset_key, event_key)
         VALUES (gen_random_uuid(), $1, sha256(''), sha256(''))",
    )
    .bind(&long)
    .execute(&installation.pool())
    .await
    .expect_err("the database refuses the name");
    let refused = refused
        .as_database_error()
        .expect("the database refuses the row");
    // 23514 is check_violation.
    assert_eq!(refused.code().as_deref(), Some("23514"), "{refused}");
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
    let id = tenant.client.tenant();
    let suspended = change_state(tenant.installation(), "suspend", id);
    assert_eq!(suspended["state"], "suspended");

    let refused = tenant
        .client
        .post_json(
            "/v1/deliveries",
            &json!({ "test": test, "test_version": 1 }),
            None,
        )
        .await;
    assert_suspended(&refused);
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

    let reinstated = change_state(tenant.installation(), "reinstate", id);
    assert_eq!(reinstated["state"], "active");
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

/// kernel/access#Suspended tenant
///
/// A request that the kernel received before is answered.
#[tokio::test]
async fn a_request_received_before_its_tenant_is_suspended_is_answered() {
    let tenant = Tenant::new(&["attempts:write"]).await;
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
        change_state(tenant.installation(), "suspend", tenant.client.tenant());
        held.rollback().await.expect("the keys are released");
    });
    assert_eq!(received.status, StatusCode::ACCEPTED, "{}", received.text());
    assert_suspended(&erase("erase-2").await);
}

/// kernel/access#Attempt that ends during a suspension
#[tokio::test]
async fn an_attempt_of_a_suspended_tenant_ends_with_its_delivery() {
    let attempt = CandidateAttempt::start_ending("2100-01-01T00:00:00Z").await;
    let installation = attempt.tenant.installation();
    let client = &attempt.tenant.client;
    change_state(installation, "suspend", client.tenant());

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

    change_state(installation, "reinstate", client.tenant());
    let result = client
        .get(&format!("/v1/attempts/{}/result", attempt.id))
        .await;
    assert_eq!(result.status, StatusCode::OK, "{}", result.text());
}
