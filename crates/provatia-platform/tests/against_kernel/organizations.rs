//! Creating and listing organisations by command, each bound to the
//! tenant of an API credential the kernel returns and each tenant to one
//! organisation, renaming an organisation, replacing its API credential,
//! and removing it.

use std::process::Output;

use provatia_kernel_client::AttemptId;
use provatia_kernel_testing::{IssuedCredential, reinstate, suspend};
use provatia_platform::access::Role;
use provatia_platform::configuration;
use provatia_platform::id::OrganizationId;
use reqwest::{Method, StatusCode};
use serde_json::Value;
use sqlx::AssertSqlSafe;
use uuid::Uuid;

use crate::instance::{Instance, PASSWORD, PlatformDatabase, SendChecked};
use crate::support::{EXECUTABLE, OTHER_KEY, Published, SCOPES, written};
use crate::suspended_organizations::the_tenant;

/// Runs `organization create --name <name>` on `database` with `secret`
/// on standard input.
fn create(database: &PlatformDatabase, name: &str, secret: &str) -> Output {
    let kernel = provatia_kernel_testing::kernel_url();
    create_at(database, kernel.as_str(), name, secret)
}

/// As [`create`], with the kernel at `kernel`.
fn create_at(database: &PlatformDatabase, kernel: &str, name: &str, secret: &str) -> Output {
    provatia_service_testing::output_with_input(
        database
            .command(EXECUTABLE, kernel)
            .args(["organization", "create", "--name", name]),
        format!("{secret}\n").into_bytes(),
    )
    .expect("the assessment platform runs and exits")
}

/// Runs `organization replace-credential --organization <organization>` on
/// `database` with `secret` on standard input.
fn replace(database: &PlatformDatabase, organization: OrganizationId, secret: &str) -> Output {
    provatia_service_testing::output_with_input(
        database
            .command(EXECUTABLE, provatia_kernel_testing::kernel_url().as_str())
            .args([
                "organization",
                "replace-credential",
                "--organization",
                &organization.to_string(),
            ]),
        format!("{secret}\n").into_bytes(),
    )
    .expect("the assessment platform runs and exits")
}

/// An instance with an organisation bound to `credential`, the
/// organisation, and an administrator's staff session in it.
async fn bound_instance(credential: &IssuedCredential) -> (Instance, OrganizationId, String) {
    let instance = Instance::start(provatia_kernel_testing::kernel_url().as_str()).await;
    let organization = instance
        .database
        .bind_organization("Northfield Examinations Board", &credential.secret)
        .await;
    let session = instance
        .staff_session(organization, "rina@example.org", &[Role::Administrator])
        .await;
    (instance, organization, session)
}

/// The status of a request for the item bank with `session`, which the
/// platform answers from the kernel with the organisation's API credential.
async fn item_bank_status(instance: &Instance, session: &str) -> StatusCode {
    instance
        .with_session(Method::GET, "/v1/content", session)
        .send_checked()
        .await
        .status()
}

/// Runs `organization rename --organization <organization> --name <name>` on
/// `database`.
pub(crate) fn rename(database: &PlatformDatabase, organization: &str, name: &str) -> Output {
    provatia_service_testing::output(
        database
            .command(EXECUTABLE, provatia_kernel_testing::kernel_url().as_str())
            .args(["organization", "rename", "--organization", organization])
            .args(["--name", name]),
    )
    .expect("the assessment platform runs and exits")
}

/// Runs `organization remove --organization <organization>` on `database`,
/// with `options` besides.
fn remove(database: &PlatformDatabase, organization: &str, options: &[&str]) -> Output {
    provatia_service_testing::output(
        database
            .command(EXECUTABLE, provatia_kernel_testing::kernel_url().as_str())
            .args(["organization", "remove", "--organization", organization])
            .args(options),
    )
    .expect("the assessment platform runs and exits")
}

/// The organisation of the database of `published`, which holds one.
pub(crate) async fn the_organization(published: &Published) -> String {
    let organization: Uuid = sqlx::query_scalar("SELECT organization_id FROM organizations")
        .fetch_one(&published.instance.database.pool)
        .await
        .expect("the organisation");
    OrganizationId::from(organization).to_string()
}

/// The rows of the database of `published` that hold `organization`, by
/// table, of every table with the column `organization_id`.
async fn rows_of(published: &Published, organization: &str) -> Vec<(String, i64)> {
    let pool = &published.instance.database.pool;
    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT table_name::text FROM information_schema.columns
         WHERE table_schema = 'public' AND column_name = 'organization_id'
         ORDER BY table_name",
    )
    .fetch_all(pool)
    .await
    .expect("the tables");
    let uuid = organization
        .parse::<OrganizationId>()
        .expect("an organisation")
        .uuid();
    let mut rows = Vec::new();
    for table in tables {
        // The table's name comes from the database's own catalogue.
        let count: i64 = sqlx::query_scalar(AssertSqlSafe(format!(
            "SELECT count(*) FROM {table} WHERE organization_id = $1"
        )))
        .bind(uuid)
        .fetch_one(pool)
        .await
        .expect("the rows are counted");
        rows.push((table, count));
    }
    rows
}

/// The organisations `organization list` prints for `database`.
fn listed(database: &PlatformDatabase) -> Vec<Value> {
    let output = provatia_service_testing::output(
        database
            .command(EXECUTABLE, provatia_kernel_testing::kernel_url().as_str())
            .args(["organization", "list"]),
    )
    .expect("the assessment platform runs and exits");
    let (stdout, stderr) = written(&output);
    assert!(output.status.success(), "{stderr}");
    stdout
        .lines()
        .map(|line| serde_json::from_str(line).expect("an organisation as JSON"))
        .collect()
}

/// platform/operations#API credential on standard input
/// platform/organisations#Organisation created
#[tokio::test]
async fn an_organization_is_created_and_listed_with_its_tenant() {
    let database = PlatformDatabase::create().await;
    let credential = IssuedCredential::for_new_tenant("Northfield", &SCOPES).await;

    let output = create(
        &database,
        "Northfield Examinations Board",
        &credential.secret,
    );
    let (stdout, stderr) = written(&output);
    assert!(output.status.success(), "{stderr}");
    let organization = stdout.trim();
    assert!(organization.starts_with("org_"), "{stdout}");
    let random = &credential.secret[credential.secret.len() - 64..];
    assert!(
        !stdout.contains(random) && !stderr.contains(random),
        "{stdout}{stderr}"
    );

    let listed = listed(&database);
    assert_eq!(listed.len(), 1, "{listed:?}");
    assert_eq!(listed[0]["id"], organization);
    assert_eq!(listed[0]["name"], "Northfield Examinations Board");
    assert_eq!(listed[0]["tenant"], credential.tenant.as_str());
}

/// platform/organisations#Organisation renamed
#[tokio::test]
async fn a_renamed_organization_is_listed_and_recorded_with_its_new_name_once() {
    let database = &PlatformDatabase::create().await;
    let organization = database.store_organization("Northfeild").await.to_string();
    for _ in 0..2 {
        let (_, stderr) = written(&rename(database, &organization, "Northfield"));
        assert_eq!(stderr, "");
    }
    let unknown = rename(database, "org_01m92pkxq2ebc9va3d6mefk9v4", "Northfield");

    assert_eq!(unknown.status.code(), Some(2));
    let (_, stderr) = written(&unknown);
    assert!(
        stderr.contains("no organisation has the identifier"),
        "{stderr}"
    );
    assert_eq!(listed(database)[0]["name"], "Northfield");
    let recorded: Vec<(String, String)> = sqlx::query_as(
        "SELECT actor, resource FROM audit_records WHERE action = 'organization.rename'",
    )
    .fetch_all(&database.pool)
    .await
    .expect("the audit records");
    assert_eq!(recorded, [("operator".to_owned(), organization)]);
}

/// platform/organisations#Second organisation on a tenant
#[tokio::test]
async fn a_second_organization_on_a_tenant_is_refused_naming_the_first() {
    let database = PlatformDatabase::create().await;
    let first = IssuedCredential::for_new_tenant("Northfield", &SCOPES).await;
    let second = IssuedCredential::for_tenant(&first.tenant, &SCOPES).await;
    let created = create(&database, "Northfield Examinations Board", &first.secret);
    let (stdout, stderr) = written(&created);
    assert!(created.status.success(), "{stderr}");
    let organization = stdout.trim().to_owned();

    let refused = create(&database, "Northfield Board", &second.secret);

    let (_, stderr) = written(&refused);
    assert_eq!(refused.status.code(), Some(2), "{stderr}");
    assert!(
        stderr.contains(&format!(
            "the tenant is bound to the organisation {organization} already"
        )),
        "{stderr}"
    );
    let listed = listed(&database);
    assert_eq!(listed.len(), 1, "{listed:?}");
    assert_eq!(listed[0]["id"], organization);
}

/// platform/organisations#API credential of the same tenant
#[tokio::test]
async fn a_replaced_api_credential_is_the_one_the_next_request_carries() {
    let first = IssuedCredential::for_new_tenant("Northfield", &SCOPES).await;
    let second = IssuedCredential::for_tenant(&first.tenant, &SCOPES).await;
    let (instance, organization, session) = bound_instance(&first).await;

    let replaced = replace(&instance.database, organization, &second.secret);

    let (_, stderr) = written(&replaced);
    assert!(replaced.status.success(), "{stderr}");
    first.revoke().await;
    assert_eq!(item_bank_status(&instance, &session).await, StatusCode::OK);
}

/// platform/organisations#API credential of another tenant
#[tokio::test]
async fn an_api_credential_of_another_tenant_is_refused_and_the_first_kept() {
    let first = IssuedCredential::for_new_tenant("Northfield", &SCOPES).await;
    let other = IssuedCredential::for_new_tenant("Southfield", &SCOPES).await;
    let (instance, organization, session) = bound_instance(&first).await;

    let refused = replace(&instance.database, organization, &other.secret);

    let (_, stderr) = written(&refused);
    assert_eq!(refused.status.code(), Some(2), "{stderr}");
    assert!(
        stderr.contains(&format!(
            "the API credential is of the tenant {}; the organisation {organization} is bound to {}",
            other.tenant, first.tenant
        )),
        "{stderr}"
    );
    other.revoke().await;
    assert_eq!(item_bank_status(&instance, &session).await, StatusCode::OK);
}

/// platform/organisations#Organisation with a published examination
#[tokio::test]
async fn an_organization_with_a_published_examination_is_not_removed() {
    let published = Published::with_entries(1).await;
    let organization = the_organization(&published).await;
    let before = rows_of(&published, &organization).await;

    let refused = remove(&published.instance.database, &organization, &[]);

    let (_, stderr) = written(&refused);
    assert_eq!(refused.status.code(), Some(2), "{stderr}");
    assert!(
        stderr.contains(&format!(
            "the organisation's examinations {} are published",
            published.examination
        )),
        "{stderr}"
    );
    assert_eq!(rows_of(&published, &organization).await, before);
}

/// platform/organisations#Organisation removed
#[tokio::test]
async fn a_removed_organization_leaves_no_row_and_the_kernel_its_results() {
    let published = Published::with_entries(1).await;
    published.started(published.entry()).await;
    let attempt: String = sqlx::query_scalar("SELECT attempt_id FROM entries")
        .fetch_one(&published.instance.database.pool)
        .await
        .expect("the attempt");
    let closed = published
        .instance
        .with_session(
            Method::POST,
            &format!("/v1/examinations/{}/close", published.examination),
            &published.session,
        )
        .send_checked()
        .await;
    assert_eq!(closed.status(), StatusCode::OK);
    let organization = the_organization(&published).await;
    let invitation = published
        .instance
        .invite(
            organization.parse().expect("an organisation"),
            "dewi@example.org",
            &[Role::Administrator],
        )
        .await;
    let enrolled = published
        .instance
        .enroll(&invitation, "dewi@example.org")
        .await;

    let tenant: String = sqlx::query_scalar("SELECT tenant_id FROM organization_directory")
        .fetch_one(&published.instance.database.pool)
        .await
        .expect("the tenant");

    let removed = remove(&published.instance.database, &organization, &[]);

    let (stdout, stderr) = written(&removed);
    assert!(removed.status.success(), "{stderr}");
    assert_eq!(stdout.trim(), tenant);
    let me = published
        .instance
        .with_session(Method::GET, "/v1/me", &published.session)
        .send_checked()
        .await;
    assert_eq!(me.status(), StatusCode::UNAUTHORIZED);
    let signed_in = published
        .instance
        .sign_in("dewi@example.org", PASSWORD, &enrolled.code(0))
        .await;
    assert_eq!(signed_in.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(signed_in.json::<Value>()["code"], "sign_in_failed");
    let left: Vec<_> = rows_of(&published, &organization)
        .await
        .into_iter()
        .filter(|(_, count)| *count != 0)
        .collect();
    assert_eq!(left, Vec::<(String, i64)>::new());
    published
        .kernel
        .get_result(&AttemptId::from(attempt))
        .await
        .expect("the kernel returns the result");
}

/// platform/organisations#Suspended organisation removed
#[tokio::test]
async fn a_suspended_organization_is_removed_with_its_published_examination_when_the_command_says_so()
 {
    let published = Published::with_entries(1).await;
    published.started(published.entry()).await;
    let organization = the_organization(&published).await;
    let tenant = the_tenant(&published).await;
    let database = &published.instance.database;
    suspend(&tenant).await;

    let closed = published.close().await;
    let refused = remove(database, &organization, &[]);
    let removed = remove(database, &organization, &["--even-if-published"]);

    assert_eq!(closed.status(), StatusCode::FORBIDDEN, "{}", closed.text());
    let (_, stderr) = written(&refused);
    assert_eq!(refused.status.code(), Some(2), "{stderr}");
    assert!(stderr.contains("--even-if-published"), "{stderr}");
    let (stdout, stderr) = written(&removed);
    assert!(removed.status.success(), "{stderr}");
    assert_eq!(stdout.trim(), tenant);
    let left: Vec<_> = rows_of(&published, &organization)
        .await
        .into_iter()
        .filter(|(_, count)| *count != 0)
        .collect();
    assert_eq!(left, Vec::<(String, i64)>::new());
    reinstate(&tenant).await;
    let kept = published.kernel.get_delivery(&published.delivery).await;
    kept.expect("the kernel keeps the delivery");
}

/// platform/organisations#Revoked API credential
/// platform/operations#Refusal and failure of a command
#[tokio::test]
async fn a_revoked_api_credential_creates_no_organization() {
    let database = PlatformDatabase::create().await;
    let credential = IssuedCredential::for_new_tenant("Northfield", &SCOPES).await;
    credential.revoke().await;

    let output = create(
        &database,
        "Northfield Examinations Board",
        &credential.secret,
    );
    let (_, stderr) = written(&output);
    assert_eq!(output.status.code(), Some(2), "{stderr}");
    assert!(
        stderr.contains("the kernel does not return the API credential: unauthenticated"),
        "{stderr}"
    );
    let working = IssuedCredential::for_new_tenant("Southfield", &SCOPES).await;
    let failed = create_at(
        &database,
        "http://kernel.invalid",
        "Southfield Examinations Board",
        &working.secret,
    );
    let (_, stderr) = written(&failed);
    assert_eq!(failed.status.code(), Some(1), "{stderr}");
    assert_eq!(listed(&database), Vec::<Value>::new());
}

/// platform/organisations#API credential without two scopes
#[tokio::test]
async fn an_api_credential_lacking_two_scopes_creates_no_organization() {
    let database = PlatformDatabase::create().await;
    let scopes: Vec<&str> = SCOPES
        .into_iter()
        .filter(|scope| !["results:score", "events:read"].contains(scope))
        .collect();
    let credential = IssuedCredential::for_new_tenant("Northfield", &scopes).await;

    let output = create(
        &database,
        "Northfield Examinations Board",
        &credential.secret,
    );
    let (_, stderr) = written(&output);
    assert_eq!(output.status.code(), Some(2), "{stderr}");
    assert!(
        stderr.contains("the API credential lacks the scopes results:score, events:read"),
        "{stderr}"
    );
    assert_eq!(listed(&database), Vec::<Value>::new());
}

/// platform/operations#Another key
#[tokio::test]
async fn serving_with_another_key_exits_with_status_2_naming_the_variable() {
    let database = PlatformDatabase::create().await;
    let credential = IssuedCredential::for_new_tenant("Northfield", &SCOPES).await;
    let created = create(
        &database,
        "Northfield Examinations Board",
        &credential.secret,
    );
    assert!(created.status.success(), "{}", written(&created).1);

    let output = provatia_service_testing::output(
        database
            .command(EXECUTABLE, provatia_kernel_testing::kernel_url().as_str())
            .env(configuration::SECRET_KEY, OTHER_KEY)
            .arg("serve"),
    )
    .expect("the assessment platform runs and exits");
    let (_, stderr) = written(&output);
    assert_eq!(output.status.code(), Some(2), "{stderr}");
    assert!(stderr.contains(configuration::SECRET_KEY), "{stderr}");
    assert!(!stderr.contains(OTHER_KEY), "{stderr}");
}
