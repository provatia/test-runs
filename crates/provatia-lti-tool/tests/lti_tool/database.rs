//! The tool's connections to its database, and the migrations of its
//! schema.

use std::process::Command;

use provatia_lti_tool::configuration;
use provatia_lti_tool::database::DATABASE;
use provatia_lti_tool_testing::{SECRET_KEY, ToolDatabase};
use provatia_service_testing::{TestDatabase, foreign_keys_without_an_index};
use sqlx::{AssertSqlSafe, PgPool};

use crate::key_replacement::{replacing, run};

/// The tables of the tool's schema.
const TABLES: [&str; 15] = [
    "registrations",
    "deployments",
    "signing_keys",
    "sealing_key",
    "pending_logins",
    "deep_links",
    "links",
    "attempts",
    "launch_starts",
    "launch_choices",
    "event_positions",
    "pending_scores",
    "publication_holds",
    "attempt_line_items",
    "deep_linking_sessions",
];

/// Removing a registration cascades to the rows that refer to it.
#[tokio::test]
async fn every_foreign_key_has_an_index() {
    let database = ToolDatabase::create().await;
    assert_eq!(
        foreign_keys_without_an_index(&database.pool).await,
        Vec::<String>::new()
    );
}

#[tokio::test]
async fn a_statement_and_a_lock_wait_are_bounded() {
    let database = ToolDatabase::create().await;
    let mut settings = Vec::new();
    for name in ["statement_timeout", "lock_timeout"] {
        let value: String = sqlx::query_scalar("SELECT current_setting($1)")
            .bind(name)
            .fetch_one(&database.pool)
            .await
            .expect("the setting is read");
        settings.push(value);
    }
    assert_eq!(settings, ["30s", "10s"]);
}

#[tokio::test]
async fn a_lock_held_past_the_lock_timeout_refuses_the_statement_with_55p03() {
    let database = ToolDatabase::create().await;
    let mut holding = database.pool.begin().await.expect("a transaction");
    sqlx::query("LOCK TABLE signing_keys IN EXCLUSIVE MODE")
        .execute(&mut *holding)
        .await
        .expect("the lock");
    let mut waiting = database.pool.begin().await.expect("another transaction");
    let refused = sqlx::query("LOCK TABLE signing_keys IN EXCLUSIVE MODE")
        .execute(&mut *waiting)
        .await
        .expect_err("the lock is held past the lock timeout");
    let sqlstate = refused
        .as_database_error()
        .and_then(|error| error.code().map(std::borrow::Cow::into_owned));
    assert_eq!(sqlstate.as_deref(), Some("55P03"), "{refused}");
}

/// services/operations#Migrations applied twice
#[tokio::test]
async fn the_migrations_applied_twice_create_the_schema_once() {
    let empty = TestDatabase::create().await;
    for run in 1..=2 {
        let output = provatia_service_testing::output(
            Command::new(env!("CARGO_BIN_EXE_provatia-lti-tool"))
                .arg("migrate")
                .env_clear()
                .env(configuration::DATABASE_URL, empty.url()),
        )
        .expect("the tool runs and exits");
        assert!(output.status.success(), "run {run}: {output:?}");
    }
    let pool = DATABASE
        .open(empty.url())
        .await
        .expect("the database is reachable");
    let migrations = std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/migrations"))
        .expect("the migrations directory")
        .filter(|entry| {
            entry.as_ref().is_ok_and(|entry| {
                entry
                    .path()
                    .extension()
                    .is_some_and(|extension| extension == "sql")
            })
        })
        .count();
    let applied: i64 = sqlx::query_scalar("SELECT count(*) FROM _sqlx_migrations")
        .fetch_one(&pool)
        .await
        .expect("the applied migrations");
    assert_eq!(applied, i64::try_from(migrations).expect("a count"));
    let mut tables: Vec<String> = sqlx::query_scalar(
        "SELECT table_name::text FROM information_schema.tables
         WHERE table_schema = 'public' AND table_name <> '_sqlx_migrations'",
    )
    .fetch_all(&pool)
    .await
    .expect("the tables");
    tables.sort();
    let mut expected = TABLES.map(str::to_owned).to_vec();
    expected.sort();
    assert_eq!(tables, expected);
}

/// The arguments of each command but `migrate`.
const COMMANDS: [&[&str]; 9] = [
    &["serve"],
    &["key", "rotate"],
    &["replace-key"],
    &["replace-lost-key"],
    &[
        "platform",
        "register",
        "--issuer",
        "https://platform.example",
        "--client-id",
        "provatia-tool",
        "--deployment-id",
        "deployment-1",
        "--key-set-url",
        "https://platform.example/jwks",
        "--authorization-url",
        "https://platform.example/authorize",
        "--token-url",
        "https://platform.example/token",
    ],
    &["platform", "list"],
    &[
        "platform",
        "update",
        "--issuer",
        "https://platform.example",
        "--deployment-id",
        "deployment-1",
    ],
    &["platform", "remove", "--issuer", "https://platform.example"],
    &[
        "link",
        "bind",
        "--issuer",
        "https://platform.example",
        "--deployment-id",
        "deployment-1",
        "--resource-link-id",
        "link-1",
        "--delivery-id",
        "dlv_01m92q79rwft48nwwxbdjt2j29",
    ],
];

/// Checks that each command but `migrate` refuses the database at `url`
/// for the migration `lacking`.
fn assert_refused_for(url: &str, lacking: i64) {
    for arguments in COMMANDS {
        let output = run(replacing(url, arguments));
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(2), "{arguments:?}: {stderr}");
        assert!(
            stderr.contains(&format!(
                "lacks migration {lacking} of this release; apply the migrations with provatia-lti-tool migrate"
            )),
            "{arguments:?}: {stderr}"
        );
    }
}

/// services/operations#Migration forgotten
#[tokio::test]
async fn every_command_but_migrate_refuses_a_database_that_lacks_a_migration() {
    let empty = TestDatabase::create().await;
    assert_refused_for(empty.url(), 1);

    let database = ToolDatabase::create().await;
    let last: i64 = sqlx::query_scalar(
        "DELETE FROM _sqlx_migrations
         WHERE version = (SELECT max(version) FROM _sqlx_migrations) RETURNING version",
    )
    .fetch_one(&database.pool)
    .await
    .expect("the last migration taken away");
    assert_refused_for(database.url(), last);
    let keys: i64 = sqlx::query_scalar("SELECT count(*) FROM signing_keys")
        .fetch_one(&database.pool)
        .await
        .expect("the signing keys");
    assert_eq!(keys, 0);
}

#[tokio::test]
async fn a_database_whose_migration_was_edited_is_refused() {
    let database = ToolDatabase::create().await;
    sqlx::query("UPDATE _sqlx_migrations SET checksum = '\\x00' WHERE version = 1")
        .execute(&database.pool)
        .await
        .expect("the record of the first migration changed");
    let output = run(replacing(database.url(), &["serve"]));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(2), "{stderr}");
    assert!(
        stderr.contains("migration 1 as it stood before an edit"),
        "{stderr}"
    );
}

/// The signing keys are read and stored as one of the tool's roles.
#[tokio::test]
async fn a_user_who_is_no_superuser_migrates_the_database_and_acts_on_it() {
    // The server has the tool's roles from here on.
    drop(ToolDatabase::create().await);
    let database = TestDatabase::create_as_installed().await;
    for arguments in [["migrate"].as_slice(), &["key", "rotate"]] {
        let output = provatia_service_testing::output(
            Command::new(env!("CARGO_BIN_EXE_provatia-lti-tool"))
                .args(arguments)
                .env_clear()
                .env(configuration::DATABASE_URL, database.url())
                .env(configuration::SECRET_KEY, SECRET_KEY),
        )
        .expect("the tool runs and exits");
        assert!(output.status.success(), "{arguments:?}: {output:?}");
    }
}

/// Every table but the signing keys and the record of the key they are
/// sealed under, which are the tool's, holds the data of a registration, or of its tenant, and limits each transaction to the
/// rows of the one it acts for.
#[tokio::test]
async fn every_table_of_a_registrations_data_forces_its_isolation() {
    let database = ToolDatabase::create().await;
    let open: Vec<String> = sqlx::query_scalar(
        "SELECT tables.relname::text FROM pg_class AS tables
         WHERE tables.relkind = 'r' AND tables.relnamespace = 'public'::regnamespace
           AND NOT (tables.relrowsecurity AND tables.relforcerowsecurity
                    AND EXISTS (SELECT FROM pg_policies
                                WHERE schemaname = 'public' AND tablename = tables.relname
                                  AND policyname IN ('registration_isolation', 'tenant_isolation')
                                  AND qual = with_check))
         ORDER BY tables.relname",
    )
    .fetch_all(&database.pool)
    .await
    .expect("the tables without isolation");
    assert_eq!(open, ["_sqlx_migrations", "sealing_key", "signing_keys"]);
}

/// The rows of a registration `a` of the tenant `ten_a` in every table of
/// a registration's data, beside a registration `b` of the tenant `ten_b`
/// with none, written as the database's owner.
const TWO_REGISTRATIONS: &str = "
    INSERT INTO registrations
        (issuer, client_id, tenant_id, key_set_url, authorization_url, token_url, api_credential)
    SELECT 'https://' || name || '.example', name, 'ten_' || name, 'https://platform.example/jwks',
           'https://platform.example/authorize', 'https://platform.example/token', '\\x00'::bytea
    FROM (VALUES ('a'), ('b')) AS platforms (name);
    INSERT INTO deployments SELECT registration_id, 'deployment-1' FROM registrations;
    INSERT INTO pending_logins (state, nonce, registration_id)
        SELECT 'state-a', 'nonce-a', registration_id FROM registrations WHERE client_id = 'a';
    INSERT INTO deep_links (deep_link_id, registration_id, delivery_id)
        SELECT gen_random_uuid(), registration_id, 'dlv-a' FROM registrations WHERE client_id = 'a';
    INSERT INTO links (registration_id, deployment_id, resource_link_id, delivery_id)
        SELECT registration_id, 'deployment-1', 'link-a', 'dlv-a'
        FROM registrations WHERE client_id = 'a';
    INSERT INTO attempts (attempt_id, registration_id, subject, created_at)
        SELECT 'att-a', registration_id, 'learner-a', now() FROM registrations WHERE client_id = 'a';
    INSERT INTO attempt_line_items (attempt_id, line_item, registration_id, deployment_id)
        SELECT attempt_id, 'https://platform.example/lineitems/a', registration_id, 'deployment-1'
        FROM attempts;
    INSERT INTO launch_starts (registration_id, candidate, delivery_id, deployment_id, subject, launches)
        SELECT registration_id, 'candidate-a', 'delivery-1', 'deployment-1', 'learner-a', 1
        FROM registrations WHERE client_id = 'a';
    INSERT INTO launch_choices (choice_id, registration_id, attempt_id, delivery_id, deployment_id, locale)
        SELECT 'choice-a', registration_id, attempt_id, 'delivery-1', 'deployment-1', 'en' FROM attempts;
    INSERT INTO event_positions SELECT registration_id, '1' FROM registrations WHERE client_id = 'a';
    INSERT INTO pending_scores (registration_id, deployment_id, line_item, subject, attempt_id, occurred_at)
        SELECT registration_id, 'deployment-1', 'https://platform.example/lineitems/a', subject, attempt_id, now()
        FROM attempts;
    INSERT INTO publication_holds
        SELECT registration_id, now(), 1 FROM registrations WHERE client_id = 'a';
    INSERT INTO deep_linking_sessions
        (session_id, registration_id, deployment_id, return_url, locale)
        SELECT 'session-a', registration_id, 'deployment-1', 'https://platform.example/return', 'en'
        FROM registrations WHERE client_id = 'a';";

/// The rows of each table of a registration's data that a transaction of
/// the role `provatia_lti_registration` reads, acting for the registration
/// whose client identifier is `client_id`, or for none.
async fn rows_read_for(pool: &PgPool, client_id: Option<&str>) -> Vec<(&'static str, i64)> {
    let registration: Option<i64> = match client_id {
        Some(client_id) => Some(
            sqlx::query_scalar("SELECT registration_id FROM registrations WHERE client_id = $1")
                .bind(client_id)
                .fetch_one(pool)
                .await
                .expect("the registration"),
        ),
        None => None,
    };
    let mut read = Vec::new();
    for table in TABLES
        .into_iter()
        .filter(|table| !matches!(*table, "signing_keys" | "sealing_key"))
    {
        let mut transaction = pool.begin().await.expect("a transaction");
        sqlx::query("SET LOCAL ROLE provatia_lti_registration")
            .execute(&mut *transaction)
            .await
            .expect("the role");
        if let Some(registration) = registration {
            sqlx::query("SELECT set_config('provatia_lti.registration', $1, true)")
                .bind(registration.to_string())
                .execute(&mut *transaction)
                .await
                .expect("the registration is set");
        }
        let rows: i64 = sqlx::query_scalar(AssertSqlSafe(format!("SELECT count(*) FROM {table}")))
            .fetch_one(&mut *transaction)
            .await
            .expect("the rows read");
        read.push((table, rows));
    }
    read
}

/// lti/registrations#Transaction naming no registration
/// lti/registrations#Transaction of another registration
#[tokio::test]
async fn a_transaction_reads_no_row_of_a_registration_it_does_not_act_for() {
    let database = ToolDatabase::create().await;
    sqlx::raw_sql(TWO_REGISTRATIONS)
        .execute(&database.pool)
        .await
        .expect("the rows of two registrations");
    let none = rows_read_for(&database.pool, None).await;
    assert!(none.iter().all(|(_, rows)| *rows == 0), "{none:?}");
    let other = rows_read_for(&database.pool, Some("b")).await;
    let read_by_b = |table: &str| i64::from(matches!(table, "registrations" | "deployments"));
    assert!(
        other.iter().all(|(table, rows)| *rows == read_by_b(table)),
        "{other:?}"
    );
    let own = rows_read_for(&database.pool, Some("a")).await;
    assert!(own.iter().all(|(_, rows)| *rows > 0), "{own:?}");
}

/// Each statement of the tool runs in a transaction that `database` opens,
/// for a registration or as the directory, so that none skips row-level
/// security: the tests connect as a superuser, who passes it unless a
/// transaction takes a role.
#[test]
fn only_the_database_module_opens_a_transaction_or_takes_a_connection() {
    let mut directories = vec![std::path::PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/src"
    ))];
    let mut opening = Vec::new();
    while let Some(directory) = directories.pop() {
        for entry in std::fs::read_dir(&directory).expect("a directory of the sources") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                directories.push(path);
            } else if path.extension().is_some_and(|extension| extension == "rs")
                && !path.ends_with("src/database.rs")
            {
                let source = std::fs::read_to_string(&path).expect("a source");
                if [
                    "Connection::take",
                    "Transaction::begin",
                    ".begin()",
                    ".acquire()",
                ]
                .iter()
                .any(|opens| source.contains(opens))
                {
                    opening.push(path.display().to_string());
                }
            }
        }
    }
    assert_eq!(opening, Vec::<String>::new());
}

/// lti/registrations#Lookup of a registration
#[tokio::test]
async fn the_directory_role_reads_no_api_credential() {
    let database = ToolDatabase::create().await;
    sqlx::raw_sql(TWO_REGISTRATIONS)
        .execute(&database.pool)
        .await
        .expect("the rows of two registrations");
    let mut transaction = database.pool.begin().await.expect("a transaction");
    sqlx::query("SET LOCAL ROLE provatia_lti_directory")
        .execute(&mut *transaction)
        .await
        .expect("the role");
    let refused = sqlx::query("SELECT api_credential FROM registrations")
        .fetch_all(&mut *transaction)
        .await
        .expect_err("the credential is refused");
    let sqlstate = refused
        .as_database_error()
        .and_then(|error| error.code().map(std::borrow::Cow::into_owned));
    assert_eq!(sqlstate.as_deref(), Some("42501"), "{refused}");
}
