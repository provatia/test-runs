//! Routing of a request to the database that holds its tenant's data.

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use futures_util::future::join_all;
use provatia_kernel::configuration::DatabaseName;
use provatia_kernel::id::TenantId;
use reqwest::StatusCode;
use serde_json::json;

use provatia_service_testing::{LoggedStatement, StatementLog, foreign_keys_without_an_index};

use crate::support::{Api, CANDIDATE, CandidateAttempt, Installation, TenantClient};

/// The tables that hold tenant data.
const TENANT_TABLES: [&str; 5] = [
    "tenants",
    "api_credentials",
    "content_objects",
    "attempts",
    "results",
];

/// Runs a delivery of the planets test through `client`: starts an attempt,
/// whose candidate answers its first item and ends it, and reads its
/// result.
async fn run_delivery(client: &TenantClient) {
    let (_, delivery) = client.deliver_planets().await;
    let attempt = CandidateAttempt::start_through(client, &delivery, CANDIDATE).await;
    attempt.view().await;
    for answer in [
        attempt.save("I1", "save-0001", 0, "ChoiceB").await,
        attempt.end().await,
    ] {
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.text());
    }
    let result = client
        .get(&format!("/v1/attempts/{}/result", attempt.id))
        .await;
    assert_eq!(result.status, StatusCode::OK, "{}", result.text());
}

/// The tenants that the transactions of `statements` acted for.
fn tenants_acted_for(statements: &[LoggedStatement]) -> BTreeSet<String> {
    statements
        .iter()
        .filter_map(|statement| statement.message.split_once("provatia.tenant = "))
        .map(|(_, tenant)| tenant.to_owned())
        .collect()
}

/// Whether `statement` names a table that holds tenant data.
fn reads_tenant_data(statement: &LoggedStatement) -> bool {
    TENANT_TABLES.iter().any(|table| {
        statement
            .message
            .split(|character: char| !character.is_ascii_alphanumeric() && character != '_')
            .any(|word| word == *table)
    })
}

/// Whether `statement` reads the tenant directory.
fn reads_directory(statement: &LoggedStatement) -> bool {
    statement.message.contains("tenant_directory")
}

/// Whether `statement` looks up the database of a tenant in the tenant
/// directory, which an instance also reads for the suspended tenants.
fn looks_up_placement(statement: &LoggedStatement) -> bool {
    reads_directory(statement) && statement.message.contains("database_name")
}

/// kernel/operations#Two databases
/// kernel/access#Tenant created on a named database
#[tokio::test]
async fn tenant_data_is_read_only_on_the_tenants_database() {
    let names = [
        DatabaseName::main(),
        "second".parse().expect("second is a database name"),
    ];
    let installation = Installation::with_databases(&names).await;
    let mut tenants = Vec::new();
    for database in &names {
        let tenant = installation.create_tenant(database);
        let credential = installation.issue_credential(
            &tenant,
            &[
                "content:write",
                "deliveries:write",
                "attempts:write",
                "results:read",
            ],
        );
        let uuid = tenant
            .parse::<TenantId>()
            .expect("the command prints a tenant identifier")
            .uuid();
        tenants.push((database, format!("'{uuid}'"), credential));
    }
    let mut logs = Vec::new();
    for (database, _, _) in &tenants {
        logs.push(StatementLog::start(installation.database(database)).await);
    }

    let server = installation.serve().await;
    for (_, _, credential) in &tenants {
        run_delivery(&TenantClient::new(server.url(), credential.clone()).await).await;
    }

    // The last delivery's statements are awaited first: once they are
    // logged, so is every earlier statement on every database.
    for ((database, tenant, _), log) in tenants.iter().zip(&logs).rev() {
        let statements = log
            .statements_once(installation.database(database), |statements| {
                statements
                    .iter()
                    .any(|statement| statement.message.contains("INSERT INTO results"))
            })
            .await;
        assert_eq!(
            tenants_acted_for(&statements),
            BTreeSet::from([tenant.clone()]),
            "database {database} acted for another tenant"
        );
        assert!(
            statements.iter().any(reads_tenant_data),
            "database {database} read no tenant data"
        );
        if **database != DatabaseName::main() {
            assert!(
                !statements.iter().any(reads_directory),
                "database {database} was asked for the directory"
            );
        }
    }

    // The collection of the object store, which begins with the instance,
    // may look a tenant up beside its first request: what each of them reads
    // is kept, and no later request looks again.
    let later_deliveries = async {
        for (_, _, credential) in &tenants {
            run_delivery(&TenantClient::new(server.url(), credential.clone()).await).await;
        }
    };
    let ((), statements) = logs[0]
        .statements_of(installation.database(&names[0]), later_deliveries)
        .await;
    assert!(
        !statements.iter().any(looks_up_placement),
        "the directory was asked again for the database of a tenant"
    );
}

/// kernel/operations#Unknown tenant named again
#[tokio::test]
async fn an_unknown_tenant_is_looked_up_in_the_directory_once() {
    let installation = Installation::new().await;
    let main = installation.database(&DatabaseName::main());
    let log = StatementLog::start(main).await;
    let server = installation.serve().await;
    let api = Api::new(server.url()).await;
    let [unknown, last] = [TenantId::generate(), TenantId::generate()];
    let made_up = |tenant: TenantId| format!("pvk_{tenant}_{}", "0".repeat(64));
    for tenant in [unknown, unknown, unknown, last] {
        let refused = api.send(api.get("/v1/content", &made_up(tenant))).await;
        assert_eq!(refused.status, StatusCode::UNAUTHORIZED, "{tenant}");
    }
    let looked_up = |statements: &[LoggedStatement], tenant: TenantId| {
        let parameter = format!("Parameters: $1 = '{}'", tenant.uuid());
        statements
            .iter()
            .filter(|statement| looks_up_placement(statement) && statement.detail == parameter)
            .count()
    };
    // The last tenant's lookup is awaited: once it is logged, so is every
    // earlier one.
    let statements = log
        .statements_once(main, |statements| looked_up(statements, last) == 1)
        .await;
    assert_eq!(looked_up(&statements, unknown), 1);
}

/// Two lookups run at once, and each waits here for a lock until the lock
/// timeout, 10 seconds.
/// kernel/operations#Tenants looked up while the directory does not answer
#[tokio::test]
async fn a_request_waits_ten_seconds_for_the_lookup_of_its_tenant_and_is_then_refused() {
    let installation = Installation::new().await;
    let server = installation.serve().await;
    let api = &Api::new(server.url()).await;
    let database = installation.pool(&DatabaseName::main());
    let mut held = database.begin().await.expect("a transaction begins");
    sqlx::query("LOCK TABLE tenant_directory IN ACCESS EXCLUSIVE MODE")
        .execute(&mut *held)
        .await
        .expect("the directory is locked");
    let started = Instant::now();
    let refused = join_all((0..8).map(|_| async {
        let secret = format!("pvk_{}_{}", TenantId::generate(), "0".repeat(64));
        api.send(api.get("/v1/content", &secret)).await
    }))
    .await;
    let waited = started.elapsed();
    for refused in refused {
        assert_eq!(
            (refused.status, refused.code()),
            (
                StatusCode::SERVICE_UNAVAILABLE,
                json!("temporarily_unavailable")
            )
        );
    }
    assert!(
        waited < Duration::from_secs(25),
        "eight lookups took {waited:?}, where two at once would take 40 s"
    );
}

/// A table added without its policy would show every tenant's rows to each,
/// whatever the endpoints check. A policy that calls the function outside a
/// subquery lets the planner look the tenant up in the statistics, which
/// know nothing of one that is new. The tenant directory names each tenant,
/// as the record of those deleted does, and holds none of its data, and the
/// role of a tenant's transactions may read neither.
#[tokio::test]
async fn every_table_of_a_tenants_data_compares_its_rows_tenant_with_a_subquery() {
    let installation = Installation::new().await;

    let open: Vec<(String, bool)> = sqlx::query_as(
        "SELECT tables.relname::text,
                has_any_column_privilege('provatia_tenant', tables.oid, 'SELECT')
         FROM pg_class AS tables
         JOIN pg_attribute AS columns
              ON columns.attrelid = tables.oid AND columns.attname = 'tenant_id'
         WHERE tables.relkind = 'r'
           AND tables.relnamespace = 'public'::regnamespace
           AND NOT (tables.relrowsecurity AND tables.relforcerowsecurity
                    AND EXISTS (SELECT FROM pg_policies
                                WHERE schemaname = 'public' AND tablename = tables.relname
                                  AND policyname = 'tenant_isolation'
                                  AND qual = with_check
                                  AND qual = '(tenant_id = ( SELECT provatia_current_tenant() AS provatia_current_tenant))'))
         ORDER BY tables.relname",
    )
    .fetch_all(&installation.pool(&DatabaseName::main()))
    .await
    .expect("the tables that name a tenant");

    assert_eq!(
        open,
        [
            ("deleted_tenants".to_owned(), false),
            ("tenant_directory".to_owned(), false)
        ]
    );
}

/// A row is deleted with what refers to it, or refused while something does,
/// so its deletion looks for that. An API credential is deleted with its
/// tenant alone, once the tenant's events are, which are those of 90 days: an
/// index for them would cost every event a page.
#[tokio::test]
async fn every_foreign_key_to_rows_the_kernel_deletes_has_an_index() {
    let installation = Installation::new().await;
    let pool = installation.pool(&DatabaseName::main());
    assert_eq!(
        foreign_keys_without_an_index(&pool).await,
        ["events (tenant_id, credential_id) -> api_credentials"]
    );
}
