//! The assessment platform's database: its migrations, the check that a
//! release may serve it, the roles its transactions take, and the commits
//! the tests make fail.

use std::process::Output;

use provatia_platform::database;
use provatia_service::sealing::SealingKey;
use provatia_service::sealing::SealingKeys;
use provatia_service::secret_key::SecretKeyError;
use provatia_service_testing::{TestDatabase, foreign_keys_without_an_index};

use crate::instance::{PlatformDatabase, Served, command};
use crate::support::KERNEL;

/// SQLSTATE `insufficient_privilege`.
const INSUFFICIENT_PRIVILEGE: &str = "42501";

/// Runs the assessment platform's executable with `subcommand` on the
/// database at `url`, configured with the kernel these tests name.
fn run(subcommand: &str, url: &str) -> Output {
    provatia_service_testing::output(
        command(env!("CARGO_BIN_EXE_provatia-platform"), url, KERNEL).arg(subcommand),
    )
    .expect("the assessment platform runs and exits")
}

/// platform/operations#Migrations applied twice
#[tokio::test]
async fn migrations_applied_twice_are_each_recorded_once() {
    let database = TestDatabase::create().await;
    let first = run("migrate", database.url());
    let second = run("migrate", database.url());
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    assert!(
        second.status.success(),
        "{}",
        String::from_utf8_lossy(&second.stderr)
    );

    let recorded: Vec<(i64, i64)> = sqlx::query_as(
        "SELECT version, count(*) FROM _sqlx_migrations GROUP BY version ORDER BY version",
    )
    .fetch_all(&database.pool())
    .await
    .expect("the record of the migrations applied");
    assert!(!recorded.is_empty(), "the migrations are recorded");
    assert!(
        recorded.iter().all(|(_, count)| *count == 1),
        "{recorded:?}"
    );
}

#[tokio::test]
async fn a_user_who_is_no_superuser_migrates_the_database_and_serves_it() {
    let database = PlatformDatabase::create_as_installed().await;
    let executable = env!("CARGO_BIN_EXE_provatia-platform");
    let _served = Served::start(&database, executable, KERNEL, &[]).await;
}

/// platform/operations#Serving without migrating
#[tokio::test]
async fn serving_an_empty_database_exits_with_status_2_naming_the_migration_command() {
    let database = TestDatabase::create().await;
    let output = run("serve", database.url());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(2), "{stderr}");
    assert!(stderr.contains("provatia-platform migrate"), "{stderr}");
}

#[tokio::test]
async fn a_database_whose_migration_was_edited_is_refused() {
    let database = PlatformDatabase::create().await;
    sqlx::query("UPDATE _sqlx_migrations SET checksum = '\\x00' WHERE version = 1")
        .execute(&database.pool)
        .await
        .expect("the record of the first migration changed");
    let output = run("serve", database.url());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(2), "{stderr}");
    assert!(
        stderr.contains("migration 1 as it stood before an edit"),
        "{stderr}"
    );
}

#[tokio::test]
async fn the_organization_role_reads_no_row_without_the_setting() {
    let database = PlatformDatabase::create().await;
    database
        .store_organization("Northfield Examinations Board")
        .await;

    let mut transaction = database.pool.begin().await.expect("a transaction");
    sqlx::query("SET LOCAL ROLE provatia_platform_organization")
        .execute(&mut *transaction)
        .await
        .expect("the organisation role");
    let rows: i64 = sqlx::query_scalar(
        "SELECT (SELECT count(*) FROM organizations)
              + (SELECT count(organization_id) FROM organization_directory)",
    )
    .fetch_one(&mut *transaction)
    .await
    .expect("the organisations the role reads");
    assert_eq!(rows, 0);
}

/// A table added without its policy would show every organisation's rows to
/// each, whatever the endpoints check. A policy that calls the function
/// outside a subquery lets the planner look the organisation up in the
/// statistics, which know nothing of one that is new.
#[tokio::test]
async fn every_table_of_an_organizations_data_compares_its_rows_organization_with_a_subquery() {
    let database = PlatformDatabase::create().await;

    let open: Vec<String> = sqlx::query_scalar(
        "SELECT tables.relname::text
         FROM pg_class AS tables
         JOIN pg_attribute AS columns
              ON columns.attrelid = tables.oid AND columns.attname = 'organization_id'
         WHERE tables.relkind = 'r' AND tables.relnamespace = 'public'::regnamespace
           AND NOT (tables.relrowsecurity AND tables.relforcerowsecurity
                    AND EXISTS (SELECT FROM pg_policies
                                WHERE schemaname = 'public' AND tablename = tables.relname
                                  AND policyname = 'organization_isolation'
                                  AND qual = with_check
                                  AND qual = '(organization_id = ( SELECT provatia_current_organization() AS provatia_current_organization))'))
         ORDER BY tables.relname",
    )
    .fetch_all(&database.pool)
    .await
    .expect("the tables that name an organisation");

    assert_eq!(open, Vec::<String>::new());
}

/// Deleting an examination, a candidate record, or an organisation cascades
/// to the rows that refer to it.
#[tokio::test]
async fn every_foreign_key_has_an_index() {
    let database = PlatformDatabase::create().await;
    assert_eq!(
        foreign_keys_without_an_index(&database.pool).await,
        Vec::<String>::new()
    );
}

#[tokio::test]
async fn the_directory_role_counts_the_entries_waiting_of_every_organization() {
    let database = PlatformDatabase::create().await;
    let mut transaction = database.pool.begin().await.expect("a transaction begins");
    // Entries without the examinations and candidate records they refer to,
    // which the count does not read.
    for statement in [
        "SET LOCAL session_replication_role = replica",
        "INSERT INTO entries (organization_id, entry_id, examination_id, candidate_record_id, state)
         SELECT gen_random_uuid(), gen_random_uuid(), gen_random_uuid(), gen_random_uuid(), state
         FROM unnest(ARRAY['waiting', 'waiting', 'admitted', 'completed']) AS state",
    ] {
        sqlx::query(statement)
            .execute(&mut *transaction)
            .await
            .expect("the entries are stored");
    }
    database::act_for_directory(&mut transaction)
        .await
        .expect("the directory's role is taken");
    let waiting: i64 = sqlx::query_scalar("SELECT provatia_platform_entries_waiting()")
        .fetch_one(&mut *transaction)
        .await
        .expect("the entries waiting are counted");
    assert_eq!(waiting, 2);
}

#[tokio::test]
async fn the_directory_role_cannot_read_an_organizations_table() {
    let database = PlatformDatabase::create().await;
    database
        .store_organization("Northfield Examinations Board")
        .await;

    let mut transaction = database::directory_transaction(&database.pool)
        .await
        .expect("a transaction of the directory");
    let listed: i64 = sqlx::query_scalar("SELECT count(*) FROM organization_directory")
        .fetch_one(&mut *transaction)
        .await
        .expect("the directory");
    assert_eq!(listed, 1);
    let refused = sqlx::query("SELECT organization_id FROM organizations")
        .execute(&mut *transaction)
        .await
        .expect_err("the directory role reads no organisation's table");
    let sqlx::Error::Database(refused) = refused else {
        panic!("a refusal of the database: {refused}");
    };
    assert_eq!(
        refused.code().as_deref(),
        Some(INSUFFICIENT_PRIVILEGE),
        "{refused}"
    );
}

#[tokio::test]
async fn the_first_key_read_is_recorded_and_another_refused() {
    let database = PlatformDatabase::create().await;
    let key = SealingKeys::from(SealingKey::new([7; 32]));
    database::check_sealing_key(&database.pool, &key)
        .await
        .expect("the first key is recorded");
    database::check_sealing_key(&database.pool, &key)
        .await
        .expect("the key recorded is accepted");
    let other = database::check_sealing_key(&database.pool, &SealingKey::new([8; 32]).into()).await;
    assert!(
        other.is_err_and(|error| matches!(error, SecretKeyError::Other(_))),
        "another key is refused"
    );
}

/// Inserts a row into the table `commits` in a transaction of its own.
async fn insert_commit(database: &PlatformDatabase) -> Result<(), sqlx::Error> {
    let mut transaction = database.pool.begin().await.expect("a transaction");
    sqlx::query("INSERT INTO commits VALUES (1)")
        .execute(&mut *transaction)
        .await
        .expect("the insert itself succeeds");
    transaction.commit().await
}

#[tokio::test]
async fn commits_writing_a_table_fail_until_they_are_allowed() {
    let database = PlatformDatabase::create().await;
    sqlx::query("CREATE TABLE commits (value integer)")
        .execute(&database.pool)
        .await
        .expect("a table");

    database.fail_commits_writing("commits").await;
    let failed = insert_commit(&database).await;
    database.allow_commits_writing("commits").await;
    let allowed = insert_commit(&database).await;

    let error = failed.expect_err("the commit fails");
    assert!(
        error
            .to_string()
            .contains("the commit fails, as the test makes it"),
        "{error}"
    );
    allowed.expect("the commit succeeds once allowed");
    let rows: i64 = sqlx::query_scalar("SELECT count(*) FROM commits")
        .fetch_one(&database.pool)
        .await
        .expect("the rows");
    assert_eq!(rows, 1, "the failed commit left no row");
}
