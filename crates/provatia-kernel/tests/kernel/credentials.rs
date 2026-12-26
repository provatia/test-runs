//! API credentials: issued by the operator's commands with their scopes and
//! an optional expiry time, one of a tenant to start attempts with, listed
//! without their secrets, and revoked; refused when unknown, revoked, or
//! expired; and read by the client that holds one.

use provatia_kernel::configuration::DatabaseName;
use provatia_kernel::id::TenantId;
use provatia_kernel::tenancy::credentials::{self, CredentialError};
use provatia_kernel::tenancy::scope::Scope;
use provatia_service_testing::wait_for_locks;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::support::{Api, Checked, Installation, hold_commits, tenant_of};

/// The credentials of `tenant`, as `provatia-kernel credential list` prints
/// them.
fn listed(installation: &Installation, tenant: &str) -> Vec<Value> {
    installation.objects(&["credential", "list", "--tenant", tenant])
}

/// The identifier of the credential of `tenant` issued first.
fn first_issued(installation: &Installation, tenant: &str) -> String {
    let first = &listed(installation, tenant)[0]["id"];
    first.as_str().expect("an identifier").to_owned()
}

/// Revokes the credential `credential` of `tenant`, returning it as it is
/// printed.
fn revoke(installation: &Installation, tenant: &str, credential: &str) -> Value {
    let revoke = ["credential", "revoke", "--tenant", tenant];
    installation
        .objects(&[revoke.as_slice(), &["--credential", credential]].concat())
        .remove(0)
}

async fn list_content(api: &Api, credential: &str) -> Checked {
    api.send(api.get("/v1/content", credential)).await
}

/// Reads the API credential `credential` with itself.
async fn read_credential(api: &Api, credential: &str) -> Checked {
    api.send(api.get("/v1/credential", credential)).await
}

/// Asserts that `response` refuses a request whose bearer token is not a
/// valid API credential.
fn assert_invalid_token(response: &Checked) {
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::UNAUTHORIZED, json!("unauthenticated"))
    );
    assert_eq!(
        response.header("www-authenticate"),
        r#"Bearer realm="api_credential", error="invalid_token""#
    );
}

/// kernel/operations#Bootstrapping a tenant
#[tokio::test]
async fn listing_content_with_an_issued_credential_succeeds() {
    let installation = Installation::new().await;
    let tenant = installation.create_tenant(&DatabaseName::main());
    let credential = installation.issue_credential(&tenant, &["content:read"]);
    assert!(
        credential.starts_with(&format!("pvk_{tenant}_")),
        "{credential}"
    );
    let server = installation.serve().await;
    let page = list_content(&Api::new(server.url()).await, &credential).await;
    assert_eq!(
        (page.status, page.content_type()),
        (StatusCode::OK, "application/json")
    );
    assert_eq!(page.json(), json!({ "data": [] }));
}

/// A bearer token that is no API credential, or names none the kernel
/// issued, to a tenant it has or to one it has not, is unauthenticated.
#[tokio::test]
async fn an_unknown_credential_is_unauthenticated() {
    let installation = Installation::new().await;
    let tenant = installation.create_tenant(&DatabaseName::main());
    let server = installation.serve().await;
    let api = Api::new(server.url()).await;
    let forged = |tenant: &str| format!("pvk_{tenant}_{}", "0".repeat(64));
    for credential in [
        "not a credential".to_owned(),
        forged(&tenant),
        forged(&TenantId::generate().to_string()),
    ] {
        let response = list_content(&api, &credential).await;
        assert_eq!(
            (response.status, response.code()),
            (StatusCode::UNAUTHORIZED, json!("unauthenticated")),
            "{credential}"
        );
    }
}

/// kernel/access#Secret shown once
#[tokio::test]
async fn a_credential_s_secret_is_printed_when_issued_and_never_listed() {
    let installation = Installation::new().await;
    let tenant = installation.create_tenant(&DatabaseName::main());
    let secret = installation.issue_credential(&tenant, &["content:read", "events:read"]);
    let output = installation.run(&["credential", "list", "--tenant", &tenant]);
    assert!(!output.contains(&secret), "{output}");
    let credentials = listed(&installation, &tenant);
    let [credential] = credentials.as_slice() else {
        panic!("one credential is listed: {credentials:?}");
    };
    assert_eq!(credential["scopes"], json!(["content:read", "events:read"]));
    assert_eq!(credential["expires_at"], Value::Null);
    assert_eq!(credential["revoked_at"], Value::Null);
    assert!(credential.get("secret").is_none(), "{credential}");
    assert!(
        credential["id"]
            .as_str()
            .is_some_and(|id| id.starts_with("crd_")),
        "{credential}"
    );
}

/// kernel/access#Copy of the database
///
/// A copy of the database, such as a backup, holds no secret that
/// authenticates: a credential is stored as the SHA-256 digest of its
/// secret alone.
#[tokio::test]
async fn a_credential_is_stored_as_the_digest_of_its_secret_alone() {
    let installation = Installation::new().await;
    let tenant = installation.create_tenant(&DatabaseName::main());
    let secret = installation.issue_credential(&tenant, &["content:read"]);
    let (digest, row): (Vec<u8>, String) =
        sqlx::query_as("SELECT secret_digest, api_credentials::text FROM api_credentials")
            .fetch_one(&installation.pool(&DatabaseName::main()))
            .await
            .expect("the stored credential is read");
    assert_eq!(digest, Sha256::digest(&secret).to_vec());
    let random = secret
        .rsplit('_')
        .next()
        .expect("a secret ends with its random part");
    assert!(!row.contains(random), "{row}");
}

/// kernel/access#Revoked API credential
#[tokio::test]
async fn a_revoked_credential_is_refused_as_unauthenticated() {
    let installation = Installation::new().await;
    let credential = installation.credential(&["content:read"]);
    let tenant = tenant_of(&credential);
    let kept = installation.issue_credential(tenant, &["content:read"]);
    let server = installation.serve().await;
    let api = Api::new(server.url()).await;
    assert_eq!(list_content(&api, &credential).await.status, StatusCode::OK);

    let id = first_issued(&installation, tenant);
    let revoked = revoke(&installation, tenant, &id);
    assert_eq!(revoked["id"], json!(id));
    assert!(revoked["revoked_at"].is_string(), "{revoked}");
    assert_invalid_token(&list_content(&api, &credential).await);
    assert_eq!(list_content(&api, &kept).await.status, StatusCode::OK);

    assert_eq!(
        revoke(&installation, tenant, &id),
        revoked,
        "revoking again keeps the first revocation"
    );
}

/// kernel/access#Expired API credential
#[tokio::test]
async fn a_credential_past_its_expiry_time_is_refused_as_unauthenticated() {
    let installation = Installation::new().await;
    let tenant = installation.create_tenant(&DatabaseName::main());
    let credential = installation.run(&[
        "credential",
        "issue",
        "--tenant",
        &tenant,
        "--scope",
        "content:read",
        "--expires-at",
        "2999-01-01T00:00:00Z",
    ]);
    assert_eq!(
        listed(&installation, &tenant)[0]["expires_at"],
        "2999-01-01T00:00:00Z"
    );
    let server = installation.serve().await;
    let api = Api::new(server.url()).await;
    assert_eq!(list_content(&api, &credential).await.status, StatusCode::OK);

    // As if the request were made 1 second after the expiry time.
    sqlx::query("UPDATE api_credentials SET expires_at = now() - interval '1 second'")
        .execute(&installation.pool(&DatabaseName::main()))
        .await
        .expect("the credential's expiry time is moved");
    assert_invalid_token(&list_content(&api, &credential).await);
}

#[tokio::test]
async fn a_credential_is_issued_only_with_known_scopes_and_an_expiry_time_to_come() {
    let installation = Installation::new().await;
    let tenant = installation.create_tenant(&DatabaseName::main());
    let issue = ["credential", "issue", "--tenant", &tenant];
    for (options, reason) in [
        (&[][..], "--scope"),
        (&["--scope", "content:admin"], "content:admin"),
        (
            &["--scope", "content:read", "--expires-at", "tomorrow"],
            "tomorrow",
        ),
        (
            &[
                "--scope",
                "content:read",
                "--expires-at",
                "2020-01-01T00:00:00Z",
            ],
            "has passed",
        ),
    ] {
        let refusal = installation.run_refused(&[issue.as_slice(), options].concat());
        assert!(refusal.contains(reason), "{options:?}: {refusal}");
    }
    assert_eq!(listed(&installation, &tenant), Vec::<Value>::new());
}

/// kernel/access#Second client of a tenant
/// kernel/access#Credential of a client replaced
/// kernel/access#Client that starts nothing
#[tokio::test]
async fn a_second_credential_that_starts_attempts_is_refused_unless_two_are_wanted() {
    let installation = Installation::new().await;
    let tenant = installation.create_tenant(&DatabaseName::main());
    let scopes = ["attempts:read", "attempts:write"];
    let first = installation.issue_credential(&tenant, &scopes);
    let id = first_issued(&installation, &tenant);
    let mut issue = vec!["credential", "issue", "--tenant", &tenant];
    issue.extend(["--scope", "attempts:write"]);

    let refused = installation.run_refused(&issue);

    let option = "--even-if-another-starts-attempts";
    assert_eq!(
        refused,
        format!(
            "provatia-kernel: the credential {id} of this tenant starts attempts already. Whoever \
             holds a second one starts attempts in every delivery of the tenant, those of the \
             other client included. Create a tenant for the new client. To replace the old \
             credential, add {option}.\n"
        )
    );
    assert_eq!(listed(&installation, &tenant).len(), 1);
    installation.issue_credential(&tenant, &["content:read"]);
    issue.push(option);
    let second = installation.run(&issue);
    let server = installation.serve().await;
    let api = Api::new(server.url()).await;
    for secret in [&first, &second] {
        assert_eq!(read_credential(&api, secret).await.status, StatusCode::OK);
    }
}

/// kernel/access#First credential revoked or expired
#[tokio::test]
async fn a_credential_starts_attempts_after_the_one_before_it_was_revoked_or_has_expired() {
    let installation = Installation::new().await;
    let tenant = installation.create_tenant(&DatabaseName::main());
    let scopes = ["attempts:write"];
    installation.issue_credential(&tenant, &scopes);
    revoke(
        &installation,
        &tenant,
        &first_issued(&installation, &tenant),
    );

    installation.issue_credential(&tenant, &scopes);
    // As if the next were issued 1 second after this one's expiry time.
    sqlx::query("UPDATE api_credentials SET expires_at = now() - interval '1 second'")
        .execute(&installation.pool(&DatabaseName::main()))
        .await
        .expect("the credential's expiry time is moved");
    installation.issue_credential(&tenant, &scopes);
}

/// The commit of the credential issued first is held until the other command
/// waits too.
///
/// kernel/access#Two issued at once
#[tokio::test]
async fn of_two_credentials_that_start_attempts_issued_at_once_the_second_is_refused() {
    let installation = Installation::new().await;
    let tenant = installation.create_tenant(&DatabaseName::main());
    let database = installation.pool(&DatabaseName::main());
    let held = hold_commits(&database, "INSERT ON api_credentials").await;
    let databases = installation.databases().await;
    let id: TenantId = tenant.parse().expect("a tenant identifier");
    let issue = || credentials::issue(databases.main(), id, &[Scope::AttemptsWrite], None, false);

    let (one, other, ()) = tokio::join!(issue(), issue(), async {
        wait_for_locks(&database, 2).await;
        held.rollback().await.expect("the commits go on");
    });

    let refused = match (one, other) {
        (Ok(_), Err(refused)) | (Err(refused), Ok(_)) => refused,
        issued => panic!("one is issued: {issued:?}"),
    };
    let CredentialError::AnotherStartsAttempts(another) = refused else {
        panic!("the other is refused for the one issued: {refused:?}");
    };
    assert_eq!(another.to_string(), first_issued(&installation, &tenant));
}

/// The challenge names no error when the request carried no bearer token
/// (RFC 6750, section 3.1).
///
/// services/api-conventions#Request without a credential
#[tokio::test]
async fn a_request_without_a_credential_is_challenged_for_one() {
    let installation = Installation::new().await;
    let server = installation.serve().await;
    let api = Api::new(server.url()).await;
    let management = api.send(api.request(Method::GET, "/v1/content")).await;
    assert_eq!(
        (management.status, management.code()),
        (StatusCode::UNAUTHORIZED, json!("unauthenticated"))
    );
    assert_eq!(
        management.header("www-authenticate"),
        r#"Bearer realm="api_credential""#
    );
    let candidate = api
        .send(api.request(Method::GET, "/v1/candidate-session"))
        .await;
    assert_eq!(
        candidate.header("www-authenticate"),
        r#"Bearer realm="candidate_session_token""#
    );
}

/// kernel/access#Client checks its scopes
#[tokio::test]
async fn a_client_reads_the_tenant_and_scopes_of_its_credential_without_its_secret() {
    let installation = Installation::new().await;
    let tenant = installation.create_tenant(&DatabaseName::main());
    let server = installation.serve().await;
    let api = Api::new(server.url()).await;
    for (index, expiry) in [None, Some("2999-01-01T00:00:00Z")].into_iter().enumerate() {
        let mut issue = vec!["credential", "issue", "--tenant", &tenant];
        issue.extend(["--scope", "content:read", "--scope", "events:read"]);
        issue.extend(
            expiry
                .into_iter()
                .flat_map(|expiry| ["--expires-at", expiry]),
        );
        let secret = installation.run(&issue);
        let read = read_credential(&api, &secret).await;
        assert_eq!(read.status, StatusCode::OK);
        assert!(!read.text().contains(&secret), "{}", read.text());
        let id = listed(&installation, &tenant)[index]["id"].clone();
        assert_eq!(
            read.json(),
            json!({
                "id": id,
                "tenant": tenant,
                "scopes": ["content:read", "events:read"],
                "expires_at": expiry,
            })
        );
    }
}
