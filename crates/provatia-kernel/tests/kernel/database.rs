//! The kernel's databases: its connections to them, and tenant isolation by
//! row-level security and the kernel's two roles.

use provatia_kernel::configuration::DatabaseName;
use provatia_kernel::database::{Database, directory_transaction, tenant_transaction};
use provatia_kernel::id::TenantId;
use provatia_service_testing::http_client;
use reqwest::StatusCode;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::support::{Installation, poll};

/// The number of other connections to the database `name` once `until`
/// holds for it, or when [`poll`] stops waiting.
async fn other_connections(
    connection: &mut PgConnection,
    name: &str,
    until: impl Fn(i64) -> bool,
) -> i64 {
    poll(
        async || {
            sqlx::query_scalar(
                "SELECT count(*) FROM pg_stat_activity WHERE datname = $1 AND pid <> pg_backend_pid()",
            )
            .bind(name)
            .fetch_one(&mut *connection)
            .await
            .expect("the server's activity is read")
        },
        |count| until(*count),
    )
    .await
}

/// Creates a tenant with one credential, acting for that tenant.
async fn tenant_with_credential(database: &Database, tenant: TenantId) {
    let mut transaction = tenant_transaction(database, tenant)
        .await
        .expect("the tenant transaction opens");
    sqlx::query("INSERT INTO tenants (tenant_id, asset_key, event_key) VALUES ($1, $2, $2)")
        .bind(tenant.uuid())
        .bind([0u8; 32].as_slice())
        .execute(&mut *transaction)
        .await
        .expect("the tenant is inserted");
    sqlx::query("INSERT INTO api_credentials (tenant_id, credential_id, secret_digest, scopes) VALUES ($1, $2, $3, '{content:read}')")
        .bind(tenant.uuid())
        .bind(Uuid::now_v7())
        .bind(tenant.uuid().as_bytes().to_vec())
        .execute(&mut *transaction)
        .await
        .expect("the credential is inserted");
    transaction.commit().await.expect("the tenant is committed");
}

#[tokio::test]
async fn a_statement_and_a_lock_wait_are_bounded() {
    let installation = Installation::new().await;
    let databases = installation.databases().await;
    let pool = databases.main().pool();
    let mut settings = Vec::new();
    for name in ["statement_timeout", "lock_timeout"] {
        let value: String = sqlx::query_scalar("SELECT current_setting($1)")
            .bind(name)
            .fetch_one(pool)
            .await
            .expect("the setting is read");
        settings.push(value);
    }
    assert_eq!(settings, ["30s", "10s"]);
}

#[tokio::test]
async fn a_user_who_is_no_superuser_migrates_the_database_and_serves_it() {
    let installation = Installation::without_superuser().await;
    let credential = installation.credential(&["content:read"]);
    let kernel = installation.serve().await;
    let answer = http_client()
        .get(kernel.url().join("v1/content").expect("a URL"))
        .bearer_auth(credential)
        .send()
        .await
        .expect("the kernel answers");
    assert_eq!(answer.status(), StatusCode::OK);
}

#[tokio::test]
async fn a_stopped_instance_holds_no_connection() {
    let installation = Installation::new().await;
    let database = installation.database(&DatabaseName::main());
    let mut connection = database.connect().await;
    let server = installation.serve().await;
    assert!(
        other_connections(&mut connection, database.name(), |count| count >= 2).await >= 2,
        "the instance listens on one connection and sends on another"
    );
    drop(server);
    assert_eq!(
        other_connections(&mut connection, database.name(), |count| count == 0).await,
        0,
        "every connection of the instance is closed"
    );
}

#[tokio::test]
async fn a_tenant_transaction_sees_and_writes_its_own_rows_only() {
    let installation = Installation::new().await;
    let databases = installation.databases().await;
    let database = databases.main();
    let (first, second) = (TenantId::generate(), TenantId::generate());
    tenant_with_credential(database, first).await;
    tenant_with_credential(database, second).await;

    let mut transaction = tenant_transaction(database, first)
        .await
        .expect("the tenant transaction opens");
    let visible: Vec<Uuid> = sqlx::query_scalar("SELECT tenant_id FROM api_credentials")
        .fetch_all(&mut *transaction)
        .await
        .expect("the credentials are read");
    assert_eq!(visible, [first.uuid()]);
    let refused =
        sqlx::query("INSERT INTO tenants (tenant_id, asset_key, event_key) VALUES ($1, $2, $2)")
            .bind(TenantId::generate().uuid())
            .bind([0u8; 32].as_slice())
            .execute(&mut *transaction)
            .await
            .expect_err("the database refuses the row");
    let refused = refused
        .as_database_error()
        .expect("the database refuses the row");
    // 42501 is insufficient_privilege, which a row-level security policy
    // raises.
    assert_eq!(refused.code().as_deref(), Some("42501"), "{refused}");
}

/// kernel/access#Transaction that names no tenant
#[tokio::test]
async fn the_application_role_without_the_setting_sees_no_rows() {
    let installation = Installation::new().await;
    let databases = installation.databases().await;
    let database = databases.main();
    tenant_with_credential(database, TenantId::generate()).await;

    let mut transaction = database
        .pool()
        .begin()
        .await
        .expect("the transaction opens");
    sqlx::query("SET LOCAL ROLE provatia_tenant")
        .execute(&mut *transaction)
        .await
        .expect("the role is set");
    for (table, select) in [
        ("tenants", "SELECT count(*) FROM tenants"),
        ("api_credentials", "SELECT count(*) FROM api_credentials"),
    ] {
        let count: i64 = sqlx::query_scalar(select)
            .fetch_one(&mut *transaction)
            .await
            .expect("the rows are counted");
        assert_eq!(count, 0, "{table}");
    }
}

/// kernel/access#Transaction that names no tenant
#[tokio::test]
async fn the_directory_role_cannot_read_tenant_data() {
    let installation = Installation::new().await;
    let databases = installation.databases().await;
    let database = databases.main();
    tenant_with_credential(database, TenantId::generate()).await;

    for (table, select) in [
        ("tenants", "SELECT * FROM tenants"),
        ("api_credentials", "SELECT * FROM api_credentials"),
    ] {
        let mut transaction = directory_transaction(database)
            .await
            .expect("the directory transaction opens");
        let error = sqlx::query(select)
            .fetch_all(&mut *transaction)
            .await
            .expect_err("the database refuses the read");
        let code = error
            .as_database_error()
            .and_then(sqlx::error::DatabaseError::code);
        assert_eq!(
            code.as_deref(),
            Some("42501"),
            "{table}: insufficient_privilege, not {error}"
        );
    }
    let mut transaction = directory_transaction(database)
        .await
        .expect("the directory transaction opens");
    let directory: i64 = sqlx::query_scalar("SELECT count(*) FROM tenant_directory")
        .fetch_one(&mut *transaction)
        .await
        .expect("the directory is read");
    assert_eq!(directory, 0);
}

/// A function that runs as its owner reads every tenant's rows for whoever
/// calls it, which only the directory role may. Were its search path the
/// caller's, a table of the caller's could stand in for one it names; were its
/// owner the tables', whom no policy names, it would find no row, except where
/// that owner is a superuser, as in these tests.
#[tokio::test]
async fn every_function_across_tenants_is_the_directory_roles_alone() {
    let installation = Installation::new().await;

    let open: Vec<String> = sqlx::query_scalar(
        "SELECT proname::text FROM pg_proc
         WHERE pronamespace = 'public'::regnamespace AND prosecdef
           AND (proconfig @> ARRAY['search_path=public, pg_temp']
                AND proowner::regrole::text IN ('provatia_queue', 'provatia_metrics', 'provatia_expiry')
                AND NOT has_function_privilege('provatia_tenant', oid, 'EXECUTE')) IS NOT TRUE",
    )
    .fetch_all(&installation.pool(&DatabaseName::main()))
    .await
    .expect("the functions are read");

    assert!(open.is_empty(), "{open:?}");
}
