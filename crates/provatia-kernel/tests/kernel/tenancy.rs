//! Routing of a request to the database that holds its tenant's data.

use std::collections::BTreeSet;

use provatia_kernel::configuration::DatabaseName;
use provatia_kernel::id::TenantId;
use reqwest::StatusCode;

use provatia_service_testing::{LoggedStatement, StatementLog, foreign_keys_without_an_index};

use crate::support::{CANDIDATE, CandidateAttempt, Installation, TenantClient};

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

/// Whether `statement` reads the tenant directory, as the lookup of a
/// tenant's database does.
fn reads_directory(statement: &LoggedStatement) -> bool {
    statement.message.contains("tenant_directory")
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
        !statements.iter().any(reads_directory),
        "the directory was asked again for the database of a tenant"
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
