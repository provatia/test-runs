//! The assessment platform's database: its migrations, the check that a
//! release may serve it, the roles its transactions take, and the commits
//! the tests make fail.

use std::process::Output;

use provatia_platform::database;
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

#[tokio::test]
async fn a_user_who_is_no_superuser_migrates_the_database_and_serves_it() {
    let database = PlatformDatabase::create_as_installed().await;
    let executable = env!("CARGO_BIN_EXE_provatia-platform");
    let _served = Served::start(&database, executable, KERNEL, &[]).await;
}

/// services/operations#Migration forgotten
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

/// platform/organisations#Transaction that names no organisation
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
    .expect("the tables without isolation");

    // The records of the migrations and of the key secrets are sealed under
    // are no organisation's, and neither is the note that the assessment
    // platform serves.
    assert_eq!(
        open,
        [
            "_sqlx_migrations",
            "schema_compatibility",
            "sealing_key",
            "serving"
        ]
    );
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

/// A table that names a row of another by its identifier finds its own rows by
/// it, with a foreign key or without: what is kept of an entry goes with it.
/// The three left are read whole, or by other columns, and hold what is soon
/// done.
#[tokio::test]
async fn an_index_serves_every_identifier_of_a_row_of_another_table() {
    let database = PlatformDatabase::create().await;

    let unserved: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT format('%s (%I)', named.attrelid::regclass, named.attname)
         FROM pg_constraint AS key
         JOIN pg_attribute AS identifier
              ON identifier.attrelid = key.conrelid
             AND identifier.attnum = key.conkey[cardinality(key.conkey)]
         JOIN pg_attribute AS named
              ON named.attname = identifier.attname AND named.atttypid = 'uuid'::regtype
         JOIN pg_class AS holding ON holding.oid = named.attrelid AND holding.relkind = 'r'
         WHERE key.contype = 'p' AND cardinality(key.conkey) = 2
           AND NOT EXISTS (
               SELECT FROM pg_index AS serving
               WHERE serving.indrelid = named.attrelid
                 AND named.attnum = ANY ((serving.indkey::int2[])[0:1]))
         ORDER BY 1",
    )
    .fetch_all(&database.pool)
    .await
    .expect("the catalogue is read");

    assert_eq!(
        unserved,
        [
            "erasures (candidate_record_id)",
            "publications (examination_id)",
            "unconfirmed_records (audit_record_id)",
        ]
    );
}

/// The removal of an organisation deletes every row of it, level by level,
/// and fails on a foreign key that neither deletes its own row nor empties
/// its column.
///
/// platform/organisations#Organisation removed
#[tokio::test]
async fn no_foreign_key_holds_up_the_deletion_of_the_row_it_names() {
    let database = PlatformDatabase::create().await;

    let refusing: Vec<String> = sqlx::query_scalar(
        "SELECT conrelid::regclass || ': ' || conname FROM pg_constraint
         WHERE contype = 'f' AND connamespace = 'public'::regnamespace
           AND confdeltype NOT IN ('c', 'n')
         ORDER BY 1",
    )
    .fetch_all(&database.pool)
    .await
    .expect("the foreign keys");

    assert!(refusing.is_empty(), "{refusing:?}");
}

/// platform/organisations#Transaction that names no organisation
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

/// Its policies let the directory role see the rows of every organisation, so
/// a grant of a whole table would show it their data.
///
/// platform/organisations#Role that finds an organisation
#[tokio::test]
async fn the_directory_role_reads_the_columns_that_find_an_organization_alone() {
    let database = PlatformDatabase::create().await;

    let read: Vec<(String, String)> = sqlx::query_as(
        "SELECT attrelid::regclass::text,
                CASE WHEN bool_and(is_read) THEN '*'
                     ELSE string_agg(attname, ', ' ORDER BY attname) FILTER (WHERE is_read) END
         FROM pg_attribute JOIN pg_class ON pg_class.oid = attrelid,
              LATERAL (SELECT has_column_privilege('provatia_platform_directory', attrelid,
                                                   attnum, 'SELECT') AS is_read) AS granted
         WHERE relnamespace = 'public'::regnamespace AND relkind IN ('r', 'p', 'v', 'm', 'f')
           AND attnum > 0 AND NOT attisdropped
         GROUP BY attrelid HAVING bool_or(is_read)
         ORDER BY 1",
    )
    .fetch_all(&database.pool)
    .await
    .expect("the columns the role reads");

    let read: Vec<(&str, &str)> = read.iter().map(|(table, of)| (&**table, &**of)).collect();
    assert_eq!(
        read,
        [
            ("entries", "access_code_digest, entry_id, organization_id"),
            (
                "examinations",
                "examination_id, organization_id, score_board"
            ),
            ("organization_directory", "*"),
            ("queued_work", "*"),
            ("score_reports", "organization_id, report_number"),
            ("serving", "*"),
            (
                "staff_members",
                "email_address_searched, organization_id, staff_member_id"
            ),
        ]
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
