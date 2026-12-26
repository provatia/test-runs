//! The deletion of what has expired: idempotency keys past their window,
//! candidate session tokens past their expiry, and events past the 90 days
//! the log keeps them.

use std::time::Duration;

use provatia_kernel::configuration::DatabaseName;
use provatia_kernel::expiry::{self, Expired};
use provatia_kernel::id::TenantId;
use reqwest::StatusCode;
use sqlx::PgPool;
use uuid::Uuid;

use crate::support::{CandidateAttempt, Installation, SCOPES, Tenant, eu2, lock_table, poll};

/// kernel/operations#Expired records deleted
#[tokio::test]
async fn expired_idempotency_keys_and_candidate_session_tokens_are_deleted_and_others_kept() {
    let attempt = CandidateAttempt::start().await;
    let installation = attempt.tenant.installation();
    installation.first_run_ended("expiry").await;
    let database = attempt.tenant.database();
    let tenant: TenantId = attempt
        .tenant
        .client
        .tenant()
        .parse()
        .expect("a tenant identifier");
    // Only time ages a key or a token, and a test waits for no fixed time.
    for (key, age) in [
        ("key-expired", "25 hours"),
        ("key-held", "25 hours"),
        ("key-honoured", "23 hours"),
    ] {
        sqlx::query(
            "INSERT INTO idempotency_keys (tenant_id, key, request_hash, resource_id, created_at)
             VALUES ($1, $2, '\\x00', $1, now() - $3::interval)",
        )
        .bind(tenant.uuid())
        .bind(key)
        .bind(age)
        .execute(&database)
        .await
        .expect("the key is stored");
        sqlx::query(
            "INSERT INTO operator_idempotency_keys (key, request_hash, resource_id, created_at)
             VALUES ($1, '\\x00', gen_random_uuid(), now() - $2::interval)",
        )
        .bind(key)
        .bind(age)
        .execute(&database)
        .await
        .expect("the operator's key is stored");
    }
    sqlx::query("UPDATE candidate_session_tokens SET expires_at = now() - interval '1 second'")
        .execute(&database)
        .await
        .expect("the token expires");
    let other = attempt.start_for("candidate-in-time").await;

    // As a request that states the key again holds it.
    let mut request = database.begin().await.expect("the transaction opens");
    for held in [
        "SELECT FROM idempotency_keys WHERE key = 'key-held' FOR UPDATE",
        "SELECT FROM operator_idempotency_keys WHERE key = 'key-held' FOR UPDATE",
    ] {
        sqlx::query(held)
            .execute(&mut *request)
            .await
            .expect("the key is locked");
    }

    let databases = installation.databases().await;
    let expired = expiry::expire(&databases).await;
    assert_eq!(
        expired,
        Expired {
            idempotency_keys: 2,
            candidate_session_tokens: 1,
            events: 0
        }
    );
    let keys: Vec<String> = sqlx::query_scalar(
        "SELECT key FROM idempotency_keys WHERE key LIKE 'key-%'
         UNION ALL SELECT key FROM operator_idempotency_keys
         ORDER BY key",
    )
    .fetch_all(&database)
    .await
    .expect("the keys are read");
    assert_eq!(
        keys,
        ["key-held", "key-held", "key-honoured", "key-honoured"]
    );
    let refused = attempt.item().await;
    assert_eq!(refused.status, StatusCode::UNAUTHORIZED);
    other.view().await;
}

/// "Expired records" gives a key and a token an hour after they expire, of
/// which the deletion itself may take half.
#[test]
fn expired_records_are_deleted_twice_an_hour() {
    assert!(2 * expiry::EXPIRY_INTERVAL <= Duration::from_hours(1));
}

/// An instance deletes what has expired once it serves.
#[tokio::test]
async fn an_instance_that_serves_deletes_what_has_expired() {
    let installation = Installation::new().await;
    let database = installation.pool(&DatabaseName::main());
    // Only 25 hours age a key, and a test waits for no fixed time.
    sqlx::query(
        "INSERT INTO operator_idempotency_keys (key, request_hash, resource_id, created_at)
         VALUES ('key-expired', '\\x00', gen_random_uuid(), now() - interval '25 hours')",
    )
    .execute(&database)
    .await
    .expect("the key is stored");
    let _server = installation.serve().await;
    let left = poll(
        async || {
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM operator_idempotency_keys")
                .fetch_one(&database)
                .await
                .expect("the keys are counted")
        },
        |left| *left == 0,
    )
    .await;
    assert_eq!(left, 0);
}

/// kernel/operations#Expiry past a database that fails
#[tokio::test]
async fn the_expired_records_of_a_database_are_deleted_while_another_fails() {
    let eu2 = eu2();
    let installation = Installation::with_databases(&[DatabaseName::main(), eu2.clone()]).await;
    let mut tenants = Vec::new();
    for database in [DatabaseName::main(), eu2.clone()] {
        let tenant: TenantId = installation
            .create_tenant(&database)
            .parse()
            .expect("a tenant identifier");
        // Only 25 hours age a key, and a test waits for no fixed time.
        sqlx::query(
            "INSERT INTO idempotency_keys (tenant_id, key, request_hash, resource_id, created_at)
             VALUES ($1, 'key-expired', '\\x00', $1, now() - interval '25 hours')",
        )
        .bind(tenant.uuid())
        .execute(&installation.pool(&database))
        .await
        .expect("the key is stored");
        tenants.push(database);
    }
    // The deletion on main waits for the lock until its timeout, and fails.
    let main = installation.pool(&DatabaseName::main());
    let held = lock_table(&main, "idempotency_keys").await;
    let databases = installation.databases().await;
    let expired = expiry::expire(&databases).await;
    held.rollback().await.expect("the keys are released");
    assert_eq!(expired.idempotency_keys, 1);
    let mut left = Vec::new();
    for database in &tenants {
        let keys: i64 = sqlx::query_scalar("SELECT count(*) FROM idempotency_keys")
            .fetch_one(&installation.pool(database))
            .await
            .expect("the keys are counted");
        left.push(keys);
    }
    assert_eq!(left, [1, 0], "main keeps its key, and eu2's is deleted");
}

/// kernel/operations#Deletion by an instance whose computer's clock is ahead
#[tokio::test]
async fn an_instance_ahead_of_its_database_deletes_nothing_early() {
    let tenant = Tenant::with_clock_off(&SCOPES, "-13 hours").await;
    let attempt = CandidateAttempt::start_with(tenant).await;
    let databases = attempt.tenant.installation().databases().await;
    let expired = expiry::expire(&databases).await;
    assert_eq!(expired, Expired::default());
    attempt.view().await;
}

/// The operator's keys are on main, whose failure keeps no tenant's rows.
#[tokio::test]
async fn expired_records_are_deleted_while_the_operator_s_keys_cannot_be() {
    let installation = Installation::new().await;
    let tenant: TenantId = installation
        .create_tenant(&DatabaseName::main())
        .parse()
        .expect("a tenant identifier");
    let database = installation.pool(&DatabaseName::main());
    // Only 25 hours age a key, and a test waits for no fixed time.
    sqlx::query(
        "INSERT INTO idempotency_keys (tenant_id, key, request_hash, resource_id, created_at)
         VALUES ($1, 'key-expired', '\\x00', $1, now() - interval '25 hours')",
    )
    .bind(tenant.uuid())
    .execute(&database)
    .await
    .expect("the key is stored");
    let held = lock_table(&database, "operator_idempotency_keys").await;
    let databases = installation.databases().await;
    let expired = expiry::expire(&databases).await;
    held.rollback().await.expect("the keys are released");
    assert_eq!(expired.idempotency_keys, 1);
}

/// Records `count` events of `tenant`, each `age` old, in `database`, since
/// only time ages an event and a test waits for no fixed time.
async fn record_events(database: &PgPool, tenant: TenantId, count: i32, age: &str) {
    sqlx::query(
        "INSERT INTO events (tenant_id, type, occurred_at, actor, resource_type, resource_id, state, preview)
         SELECT $1, 'delivery.removed', now() - $3::interval, 'kernel', 'delivery', gen_random_uuid(), '{}', false
         FROM generate_series(1, $2)",
    )
    .bind(tenant.uuid())
    .bind(count)
    .bind(age)
    .execute(database)
    .await
    .expect("the events are recorded");
}

/// For each tenant of `database`, the events it has and the number of the
/// last one deleted.
async fn logs(database: &PgPool) -> Vec<(Uuid, i64, i64)> {
    sqlx::query_as(
        "SELECT tenant_id, (SELECT count(*) FROM events WHERE events.tenant_id = tenants.tenant_id),
                events_deleted_to
         FROM tenants ORDER BY tenant_id",
    )
    .fetch_all(database)
    .await
    .expect("the logs are read")
}

/// kernel/operations#Old events deleted
///
/// The deletion takes more than one batch, and ends before the first event
/// to keep: one recorded by a transaction that began earlier, and so old
/// enough, stays until those before it go.
#[tokio::test]
async fn events_are_deleted_after_90_days_in_order_and_the_later_ones_kept() {
    let installation = Installation::new().await;
    let database = installation.pool(&DatabaseName::main());
    let mut tenants = Vec::new();
    for _ in 0..2 {
        let tenant = installation.create_tenant(&DatabaseName::main());
        tenants.push(tenant.parse::<TenantId>().expect("a tenant identifier"));
    }
    let [first, second] = tenants[..] else {
        panic!("two tenants")
    };
    record_events(&database, first, 1100, "90 days 1 minute").await;
    record_events(&database, second, 3, "90 days 1 minute").await;
    record_events(&database, first, 1, "89 days 23 hours").await;
    record_events(&database, second, 1, "90 days 1 minute").await;
    let last_of = async |tenant: TenantId, age: &'static str| -> i64 {
        sqlx::query_scalar(
            "SELECT max(sequence) FROM events
             WHERE tenant_id = $1 AND occurred_at < now() - $2::interval",
        )
        .bind(tenant.uuid())
        .bind(age)
        .fetch_one(&database)
        .await
        .expect("the last event of an age")
    };
    let (first_deleted, kept) = (
        last_of(first, "90 days").await,
        last_of(second, "90 days").await,
    );

    let databases = installation.databases().await;
    let expired = expiry::expire(&databases).await;

    assert_eq!(expired.events, 1103);
    let sequences: Vec<(Uuid, i64)> =
        sqlx::query_as("SELECT tenant_id, sequence FROM events ORDER BY sequence")
            .fetch_all(&database)
            .await
            .expect("the events left");
    assert_eq!(sequences.len(), 2);
    assert_eq!(sequences[0].0, first.uuid());
    assert_eq!(sequences[1], (second.uuid(), kept));
    let mut logs = logs(&database).await;
    logs.retain(|(tenant, ..)| *tenant == first.uuid());
    assert_eq!(logs, [(first.uuid(), 1, first_deleted)]);
}

/// kernel/operations#Attempt of ten years ago
#[tokio::test]
async fn an_attempt_s_trail_and_result_are_never_deleted_for_their_age() {
    let attempt = CandidateAttempt::start().await;
    attempt.save("I1", "save-1", 0, "ChoiceB").await;
    assert_eq!(attempt.end().await.status, StatusCode::OK);
    let client = &attempt.tenant.client;
    let paths = ["trail", "result"].map(|kept| format!("/v1/attempts/{}/{kept}", attempt.id));
    let mut before = Vec::new();
    // Only ten years age a record, and a test waits for no fixed time.
    let database = attempt.tenant.database();
    for (table, stamp) in [
        ("attempts", "created_at"),
        ("attempt_trail", "occurred_at"),
        ("results", "completed_at"),
        ("result_revisions", "created_at"),
        ("events", "occurred_at"),
    ] {
        // The names of the tables and columns are fixed text.
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "UPDATE {table} SET {stamp} = {stamp} - interval '10 years'"
        )))
        .execute(&database)
        .await
        .expect("the record ages");
    }
    for path in &paths {
        let kept = client.get(path).await;
        assert_eq!(kept.status, StatusCode::OK, "{}", kept.text());
        before.push(kept.json());
    }

    let databases = attempt.tenant.installation().databases().await;
    let expired = expiry::expire(&databases).await;

    assert!(expired.events > 0, "the events are deleted");
    for (path, before) in paths.iter().zip(before) {
        assert_eq!(client.get(path).await.json(), before);
    }
}
