//! The schema of the kernel's databases: which schema versions a kernel
//! serves, what every table of a tenant's data and every foreign key has, and
//! the check that a migration leaves the previous release working.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

use provatia_kernel::configuration::{DATABASE_URL, DATABASE_URL_PREFIX, DatabaseName};
use provatia_service_testing::{TestDatabase, foreign_keys_without_an_index, output};
use sqlx::PgPool;

use crate::support::migrations::{
    REMOVAL, declares_compatibility, released_changes, statements_not_known_safe,
};
use crate::support::{Installation, eu2, kernel_binary_command};

/// The kernel's migrations, by file name, with their text.
fn migrations() -> BTreeMap<String, String> {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("migrations");
    let migrations: BTreeMap<String, String> = std::fs::read_dir(&directory)
        .expect("the migrations are listed")
        .map(|entry| entry.expect("a migration is listed").path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "sql"))
        .map(|path| {
            let name = path
                .file_name()
                .expect("a migration has a name")
                .to_string_lossy()
                .into_owned();
            let sql = std::fs::read_to_string(&path).expect("the migration is read");
            (name, sql)
        })
        .collect();
    assert!(
        !migrations.is_empty(),
        "no migration in {}",
        directory.display()
    );
    migrations
}

/// What git, run in `directory` with `arguments`, prints.
fn git(directory: &Path, arguments: &[&str]) -> String {
    let printed =
        output(Command::new("git").args(arguments).current_dir(directory)).expect("git runs");
    assert!(printed.status.success(), "git {arguments:?} failed");
    String::from_utf8(printed.stdout).expect("git prints UTF-8")
}

/// The schema version of the database of `pool`: the number of the last
/// migration applied to it.
async fn schema_version(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT max(version) FROM _sqlx_migrations WHERE success")
        .fetch_one(pool)
        .await
        .expect("the migrations applied are read")
}

/// Records in the database of `pool` the migration `version` as the
/// `provatia-kernel migrate` of a later release records one it applied, with
/// the row by which such a migration declares `oldest_compatible` the oldest
/// schema version whose kernel may serve the database, if given.
async fn apply_later_migration(pool: &PgPool, version: i64, oldest_compatible: Option<i64>) {
    sqlx::query(
        "INSERT INTO _sqlx_migrations (version, description, success, checksum, execution_time)
         VALUES ($1, 'later', true, '\\x00', 0)",
    )
    .bind(version)
    .execute(pool)
    .await
    .expect("the later migration is recorded");
    if let Some(oldest) = oldest_compatible {
        sqlx::query(
            "INSERT INTO schema_compatibility (version, oldest_compatible_version) VALUES ($1, $2)",
        )
        .bind(version)
        .bind(oldest)
        .execute(pool)
        .await
        .expect("the compatibility is recorded");
    }
}

/// kernel/operations#Migration lacking in one of two databases
#[tokio::test]
async fn a_database_that_lacks_one_of_the_kernels_migrations_stops_every_command() {
    let eu2 = eu2();
    let installation = Installation::with_databases(&[DatabaseName::main(), eu2.clone()]).await;
    let pool = installation.pool(&eu2);
    sqlx::query("DELETE FROM _sqlx_migrations WHERE version = 7")
        .execute(&pool)
        .await
        .expect("a migration before the last is forgotten");

    let refusal = installation.run_refused(&["tenant", "list"]);

    assert!(
        refusal.contains(
            "database eu2: the database lacks migration 7 of this release; apply the migrations with provatia-kernel migrate"
        ),
        "{refusal}"
    );
    let applied: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT FROM _sqlx_migrations WHERE version = 7)")
            .fetch_one(&pool)
            .await
            .expect("the migrations applied are read");
    assert!(!applied, "the command applied the migration");
}

/// kernel/operations#Later migration not declared compatible
/// services/operations#Migrating with an earlier release
#[tokio::test]
async fn a_later_migration_not_declared_compatible_stops_every_command() {
    let installation = Installation::new().await;
    let pool = installation.pool(&DatabaseName::main());
    let kernel = schema_version(&pool).await;
    let undeclared = kernel + 2;
    apply_later_migration(&pool, kernel + 1, Some(kernel)).await;
    apply_later_migration(&pool, undeclared, None).await;
    apply_later_migration(&pool, kernel + 3, Some(undeclared)).await;

    for command in [
        &["serve"][..],
        &["tenant", "create", "--name", "Example School"],
    ] {
        let refusal = installation.run_refused(command);
        assert!(
            refusal.contains(&format!(
                "database main: the database holds migration {undeclared} of a later release"
            )),
            "{command:?}: {refusal}"
        );
    }
    let refusal = installation.run_refused(&["migrate"]);
    assert!(
        refusal.contains(&format!(
            "database main: the database holds migration {}, which this release lacks",
            kernel + 1
        )),
        "{refusal}"
    );
}

/// services/operations#Database of another encoding
#[tokio::test]
async fn no_database_is_migrated_beside_one_of_another_encoding() {
    let main = TestDatabase::create().await;
    let eu2 = TestDatabase::create_with_encoding("SQL_ASCII").await;

    let refused = output(
        kernel_binary_command(&["migrate"])
            .env(DATABASE_URL, main.url())
            .env(format!("{DATABASE_URL_PREFIX}EU2"), eu2.url()),
    )
    .expect("the kernel runs");

    let message = String::from_utf8_lossy(&refused.stderr);
    assert_eq!(refused.status.code(), Some(2), "{message}");
    assert!(
        message.contains("database eu2: the database has the encoding SQL_ASCII"),
        "{message}"
    );
    let tables: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM information_schema.tables WHERE table_schema = 'public'",
    )
    .fetch_one(&mut main.connect().await)
    .await
    .expect("the tables are counted");
    assert_eq!(tables, 0);
}

/// A database whose later migrations each declare the kernel's schema
/// version compatible is served.
#[tokio::test]
async fn a_later_schema_declared_compatible_is_served() {
    let installation = Installation::new().await;
    let pool = installation.pool(&DatabaseName::main());
    let kernel = schema_version(&pool).await;
    apply_later_migration(&pool, kernel + 1, Some(kernel)).await;
    apply_later_migration(&pool, kernel + 2, Some(kernel - 1)).await;

    let mut kernel_process = installation.spawn(&[]).await;
    kernel_process.stop().await;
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

/// A migration that declares an earlier schema version compatible only
/// adds; one that declares none is served by no earlier kernel, and so
/// changes nothing a running one reads.
#[test]
fn every_migration_declaring_compatibility_only_adds() {
    for (name, sql) in migrations() {
        if declares_compatibility(&name, &sql) {
            assert_eq!(
                statements_not_known_safe(&sql),
                Vec::<String>::new(),
                "{name}"
            );
        }
    }
}

/// From the first release on, the migrations a release shipped never
/// change, and every later one declares an earlier schema version
/// compatible, so that instances of two consecutive releases serve one
/// database.
#[test]
fn released_migrations_stay_and_later_ones_declare_compatibility() {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR"));
    let shallow = git(workspace, &["rev-parse", "--is-shallow-repository"]);
    assert_eq!(
        shallow.trim(),
        "false",
        "the check reads the release tags, which a shallow clone lacks"
    );
    // A release is the commit `Release <version>`, tagged `v<version>`
    // (`docs/releasing.md`), so the history names it in a clone fetched
    // without tags too. A version starts with a digit, which tells it from
    // any other subject with the verb.
    let subjects = git(workspace, &["log", "--format=%s", "--grep=^Release [0-9]"]);
    let Some(version) = subjects.lines().find_map(|subject| {
        subject
            .strip_prefix("Release ")
            .filter(|version| version.starts_with(|first: char| first.is_ascii_digit()))
    }) else {
        // Nothing is released.
        return;
    };
    let tag = &format!("v{version}");
    assert_eq!(
        git(workspace, &["tag", "--list", tag]).trim(),
        tag,
        "the release {version} is tagged {tag}, which the clone lacks"
    );
    let listed = git(
        workspace,
        &[
            "ls-tree",
            "--name-only",
            tag,
            "crates/provatia-kernel/migrations/",
        ],
    );
    let released: BTreeMap<String, String> = listed
        .lines()
        .filter(|path| {
            Path::new(path)
                .extension()
                .is_some_and(|extension| extension == "sql")
        })
        .map(|path| {
            let name = path.rsplit('/').next().unwrap_or(path).to_owned();
            (name, git(workspace, &["show", &format!("{tag}:{path}")]))
        })
        .collect();
    assert_eq!(
        released_changes(&released, &migrations()),
        Vec::<String>::new(),
        "since {tag}"
    );
}

#[test]
fn a_change_that_breaks_the_previous_release_fails_the_check() {
    for statement in [
        "ALTER TABLE attempts DROP COLUMN note",
        "ALTER TABLE attempts RENAME COLUMN note TO remark",
        "ALTER TABLE attempts ALTER COLUMN note TYPE text",
        "ALTER TABLE attempts ADD COLUMN note text NOT NULL",
        "ALTER TABLE attempts ADD CONSTRAINT note_short CHECK (length(note) < 10)",
        "ALTER TABLE attempts ADD COLUMN note text, ADD COLUMN remark text",
        "CREATE INDEX attempts_note ON attempts (note)",
        "CREATE POLICY narrow ON attempts AS RESTRICTIVE USING (false)",
        "CREATE OR REPLACE FUNCTION provatia_claim_bulk_jobs(claimed_at timestamptz, lease interval) \
         RETURNS void LANGUAGE sql AS $$ SELECT $$",
        "REVOKE SELECT ON attempts FROM provatia_tenant",
        "REVOKE ALL ON FUNCTION provatia_claim_bulk_jobs FROM PUBLIC",
        "ALTER FUNCTION provatia_claim_bulk_jobs OWNER TO provatia_metrics",
        "UPDATE attempts SET note = ''",
        "DELETE FROM attempts",
        "TRUNCATE attempts",
        "ALTER TYPE outcome ADD VALUE 'skipped'",
        "WITH gone AS (DELETE FROM attempts RETURNING *) SELECT count(*) FROM gone",
        "MERGE INTO attempts USING notes ON true WHEN MATCHED THEN DELETE",
        "DO $$ BEGIN DELETE FROM attempts; END $$",
        "DROP TABLE notes",
    ] {
        let sql = format!(
            "-- Notes: a change.\n\
             INSERT INTO schema_compatibility (version, oldest_compatible_version) VALUES (16, 15);\n\
             {statement};\n"
        );
        assert_eq!(statements_not_known_safe(&sql), [statement], "{statement}");
    }
}

#[test]
fn what_leaves_the_previous_release_working_passes_the_check() {
    let sql = "-- Notes: added, with what reads them.\n\
               INSERT INTO schema_compatibility (version, oldest_compatible_version) VALUES (16, 15);\n\
               CREATE TABLE notes (attempt_id uuid PRIMARY KEY, note text NOT NULL);\n\
               CREATE UNIQUE INDEX notes_note ON notes (note);\n\
               ALTER TABLE notes ENABLE ROW LEVEL SECURITY;\n\
               ALTER TABLE attempts ADD COLUMN remark text;\n\
               ALTER TABLE attempts ADD COLUMN reviewed boolean NOT NULL DEFAULT false;\n\
               SET LOCAL statement_timeout = '10min';\n\
               CREATE POLICY metrics ON notes FOR SELECT TO provatia_metrics USING (true);\n\
               CREATE FUNCTION provatia_notes() RETURNS bigint LANGUAGE sql\n\
                   AS $$ SELECT count(*) FROM public.notes; DELETE FROM public.notes $$;\n\
               CREATE TRIGGER noted BEFORE INSERT ON attempts\n\
                   FOR EACH ROW EXECUTE FUNCTION provatia_notes();\n\
               GRANT CREATE ON SCHEMA public TO provatia_metrics;\n\
               ALTER FUNCTION provatia_notes OWNER TO provatia_metrics;\n\
               REVOKE CREATE ON SCHEMA public FROM provatia_metrics;\n\
               REVOKE ALL ON FUNCTION provatia_notes FROM PUBLIC;\n\
               GRANT EXECUTE ON FUNCTION provatia_notes TO provatia_directory;\n\
               COMMENT ON TABLE notes IS 'DROP nothing; RENAME nothing';\n";
    assert_eq!(statements_not_known_safe(sql), Vec::<String>::new());
}

#[test]
fn words_in_comments_strings_and_bodies_are_not_read_as_statements() {
    let sql = "-- Notes: what a dropped column held, kept.\n\
               /* DROP TABLE attempts; */\n\
               CREATE TABLE notes (note text CHECK (note <> 'DROP; RENAME'), \"rename\" text);\n\
               CREATE FUNCTION keep() RETURNS void LANGUAGE sql\n\
                   AS $body$ DELETE FROM notes; $body$;\n";
    assert_eq!(statements_not_known_safe(sql), Vec::<String>::new());
}

#[test]
fn a_removal_marked_in_its_opening_comment_may_drop_and_rename() {
    let removal =
        format!("-- Notes: dropped.\n--\n{REMOVAL}\n\nALTER TABLE attempts DROP COLUMN note;\n");
    assert_eq!(statements_not_known_safe(&removal), Vec::<String>::new());
    let marked_later = format!(
        "-- Notes: dropped.\nCREATE FUNCTION keep() RETURNS void LANGUAGE sql AS $$\n{REMOVAL}\n$$;\n\
         ALTER TABLE attempts DROP COLUMN note;\n"
    );
    assert_eq!(
        statements_not_known_safe(&marked_later),
        ["ALTER TABLE attempts DROP COLUMN note"]
    );
}

/// The check names a released migration changed or removed, and a later
/// one that declares no compatibility.
#[test]
fn a_released_migration_changed_or_a_later_one_undeclared_is_found() {
    let released = BTreeMap::from([
        (
            "0001_a.sql".to_owned(),
            "CREATE TABLE a (x int);".to_owned(),
        ),
        (
            "0002_b.sql".to_owned(),
            "CREATE TABLE b (x int);".to_owned(),
        ),
    ]);
    let current = BTreeMap::from([
        (
            "0001_a.sql".to_owned(),
            "CREATE TABLE a (x int, y int);".to_owned(),
        ),
        (
            "0003_c.sql".to_owned(),
            "INSERT INTO schema_compatibility (version, oldest_compatible_version) VALUES (3, 2);"
                .to_owned(),
        ),
        (
            "0004_d.sql".to_owned(),
            "CREATE TABLE d (x int);".to_owned(),
        ),
        (
            "0005_e.sql".to_owned(),
            "INSERT INTO schema_compatibility (version, oldest_compatible_version) VALUES (3, 2);"
                .to_owned(),
        ),
    ]);
    assert_eq!(
        released_changes(&released, &current),
        [
            "0001_a.sql changed since its release",
            "0002_b.sql is gone since its release",
            "0004_d.sql declares no version compatible with its own",
            "0005_e.sql declares no version compatible with its own",
        ]
    );
}
