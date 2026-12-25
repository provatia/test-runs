//! The configuration each command of the assessment platform's executable
//! reads from its environment.

use std::process::Command;

use provatia_platform::configuration;
use provatia_service_testing::TestDatabase;

use crate::instance::PlatformDatabase;
use crate::support::KERNEL;

/// The tables of the database at `database`, other than the system's.
async fn tables(database: &TestDatabase) -> Vec<String> {
    sqlx::query_scalar(
        "SELECT tablename::text FROM pg_tables
         WHERE schemaname NOT IN ('pg_catalog', 'information_schema') ORDER BY tablename",
    )
    .fetch_all(&database.pool())
    .await
    .expect("the database's tables")
}

/// services/operations#Required variable missing
#[tokio::test]
async fn serving_without_the_kernel_url_exits_with_status_2_naming_it() {
    let database = TestDatabase::create().await;
    let output = provatia_service_testing::output(
        Command::new(env!("CARGO_BIN_EXE_provatia-platform"))
            .arg("serve")
            .env_clear()
            .env(configuration::DATABASE_URL, database.url()),
    )
    .expect("the assessment platform runs and exits");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(2), "{stderr}");
    assert!(stderr.contains(configuration::KERNEL_URL), "{stderr}");
    assert_eq!(
        tables(&database).await,
        Vec::<String>::new(),
        "the database is unchanged"
    );
}

/// services/operations#Address of the kernel with a path
#[tokio::test]
async fn an_invalid_value_is_named_and_not_shown() {
    let database = TestDatabase::create().await;
    for value in [
        "https://kernel.example/?credential=pvk_secret",
        "https://platform.example/pvk_secret/",
    ] {
        let output = provatia_service_testing::output(
            Command::new(env!("CARGO_BIN_EXE_provatia-platform"))
                .arg("serve")
                .env_clear()
                .env(configuration::DATABASE_URL, database.url())
                .env(configuration::KERNEL_URL, value),
        )
        .expect("the assessment platform runs and exits");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(2), "{stderr}");
        assert!(stderr.contains(configuration::KERNEL_URL), "{stderr}");
        assert!(!stderr.contains("pvk_secret"), "{stderr}");
    }
}

#[tokio::test]
async fn migrating_reads_the_database_url_alone() {
    let database = TestDatabase::create().await;
    let output = provatia_service_testing::output(
        Command::new(env!("CARGO_BIN_EXE_provatia-platform"))
            .arg("migrate")
            .env_clear()
            .env(configuration::DATABASE_URL, database.url()),
    )
    .expect("the assessment platform runs and exits");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&output.stdout), "migrated\n");
}

#[tokio::test]
async fn serving_without_the_fonts_of_the_report_documents_exits_with_status_2_naming_the_file() {
    let database = PlatformDatabase::create().await;

    let output = provatia_service_testing::output(
        database
            .command(env!("CARGO_BIN_EXE_provatia-platform"), KERNEL)
            .env(configuration::FONT_DIRECTORY, env!("CARGO_MANIFEST_DIR"))
            .arg("serve"),
    )
    .expect("the assessment platform runs and exits");

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(2), "{stderr}");
    assert!(stderr.contains("NotoSans-Regular.ttf"), "{stderr}");
    assert!(stderr.contains("fetch-fonts.sh"), "{stderr}");
}

/// services/operations#Refusal and failure of a command
#[tokio::test]
async fn text_that_is_no_api_credential_is_refused_and_not_shown() {
    let database = PlatformDatabase::create().await;

    let output = provatia_service_testing::output_with_input(
        database
            .command(env!("CARGO_BIN_EXE_provatia-platform"), KERNEL)
            .args(["organization", "create", "--name", "Northfield"]),
        b"pvk_secret\n".to_vec(),
    )
    .expect("the assessment platform runs and exits");

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(2), "{stderr}");
    assert!(!stderr.contains("pvk_secret"), "{stderr}");
}
