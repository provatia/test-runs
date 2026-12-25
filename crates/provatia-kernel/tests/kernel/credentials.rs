//! API credentials: issued with their scopes and an optional expiry time,
//! listed without their secrets, and revoked, from the command line and
//! through the operator endpoints, refused once revoked or expired, and
//! read by the client that holds one.

use provatia_kernel::configuration::DatabaseName;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::support::{Api, Checked, Installation, OperatorClient, poll, tenant_of};

/// The credentials of `tenant`, as `provatia-kernel credential list` prints
/// them.
fn listed(installation: &Installation, tenant: &str) -> Vec<Value> {
    installation
        .run(&["credential", "list", "--tenant", tenant])
        .lines()
        .map(|line| serde_json::from_str(line).expect("each line is a JSON object"))
        .collect()
}

/// Lists content with `credential`.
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

    let id = listed(&installation, tenant)[0]["id"]
        .as_str()
        .expect("a credential has an identifier")
        .to_owned();
    let revoked: Value = serde_json::from_str(&installation.run(&[
        "credential",
        "revoke",
        "--tenant",
        tenant,
        "--credential",
        &id,
    ]))
    .expect("the revoked credential is printed as JSON");
    assert_eq!(revoked["id"], json!(id));
    assert!(revoked["revoked_at"].is_string(), "{revoked}");
    assert_invalid_token(&list_content(&api, &credential).await);
    assert_eq!(list_content(&api, &kept).await.status, StatusCode::OK);

    let again: Value = serde_json::from_str(&installation.run(&[
        "credential",
        "revoke",
        "--tenant",
        tenant,
        "--credential",
        &id,
    ]))
    .expect("the revoked credential is printed as JSON");
    assert_eq!(
        again["revoked_at"], revoked["revoked_at"],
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
async fn a_credential_is_not_issued_with_an_expiry_time_that_has_passed() {
    let installation = Installation::new().await;
    let tenant = installation.create_tenant(&DatabaseName::main());
    let refusal = installation.run_refused(&[
        "credential",
        "issue",
        "--tenant",
        &tenant,
        "--scope",
        "content:read",
        "--expires-at",
        "2020-01-01T00:00:00Z",
    ]);
    assert!(refusal.contains("has passed"), "{refusal}");
    assert_eq!(listed(&installation, &tenant), Vec::<Value>::new());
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

/// An installation served with a tenant created through the operator
/// endpoints, and a client of them.
async fn operator_and_tenant() -> (
    Installation,
    provatia_service_testing::LocalServer,
    OperatorClient,
    String,
) {
    let installation = Installation::new().await;
    let server = installation.serve().await;
    let operator = OperatorClient::new(server.url()).await;
    let tenant = operator.create_tenant("Northfield", "main").await["id"]
        .as_str()
        .expect("the tenant has an identifier")
        .to_owned();
    (installation, server, operator, tenant)
}

/// kernel/access#Secret shown once
#[tokio::test]
async fn a_credential_s_secret_is_in_the_issuing_response_alone() {
    let (_installation, server, operator, tenant) = operator_and_tenant().await;
    let path = format!("/v1/tenants/{tenant}/credentials");
    let issued = operator
        .post_json(
            &path,
            &json!({ "scopes": ["results:read", "content:read"], "expires_at": "2999-01-01T00:00:00Z" }),
            None,
        )
        .await;
    assert_eq!(issued.status, StatusCode::CREATED, "{}", issued.text());
    let issued = issued.json();
    let secret = issued["secret"].as_str().expect("the secret is issued");
    let id = issued["id"]
        .as_str()
        .expect("the credential has an identifier");
    assert_eq!(issued["scopes"], json!(["results:read", "content:read"]));
    assert_eq!(issued["expires_at"], "2999-01-01T00:00:00Z");

    let listed = operator.get(&path).await;
    assert_eq!(listed.status, StatusCode::OK);
    assert!(!listed.text().contains(secret), "{}", listed.text());
    let mut credential = issued.clone();
    credential
        .as_object_mut()
        .expect("a credential is an object")
        .remove("secret");
    assert_eq!(listed.json(), json!({ "data": [credential] }));
    assert_eq!(
        operator.get(&format!("{path}/{id}")).await.json(),
        credential
    );
    let api = Api::new(server.url()).await;
    assert_eq!(
        api.send(api.get("/v1/content", secret)).await.status,
        StatusCode::OK
    );
}

/// services/api-conventions#Repeated issue of a secret
#[tokio::test]
async fn a_repeated_issue_returns_the_same_credential_without_its_secret() {
    let (_installation, _server, operator, tenant) = operator_and_tenant().await;
    let path = format!("/v1/tenants/{tenant}/credentials");
    let body = json!({ "scopes": ["content:read"] });
    let first = operator.post_json(&path, &body, Some("issue-1")).await;
    let repeat = operator.post_json(&path, &body, Some("issue-1")).await;
    assert_eq!(repeat.status, StatusCode::CREATED);
    assert_eq!(repeat.header("location"), first.header("location"));
    let mut expected = first.json();
    expected
        .as_object_mut()
        .expect("a credential is an object")
        .remove("secret");
    assert_eq!(repeat.json(), expected);
    let listed = operator.get(&path).await.json();
    assert_eq!(listed["data"].as_array().map(Vec::len), Some(1));
}

/// The credential's commit takes a second, as on a busy disk, in which the
/// client leaves; its repeat finds the credential.
#[tokio::test]
async fn an_issue_repeated_after_its_client_left_issues_no_second_credential() {
    let (installation, _server, operator, tenant) = operator_and_tenant().await;
    let database = installation.pool(&DatabaseName::main());
    sqlx::raw_sql(
        "CREATE FUNCTION commit_slowly() RETURNS trigger LANGUAGE plpgsql
             AS $$ BEGIN PERFORM pg_sleep(1); RETURN NULL; END $$;
         CREATE CONSTRAINT TRIGGER slow AFTER INSERT ON api_credentials DEFERRABLE INITIALLY DEFERRED
             FOR EACH ROW EXECUTE FUNCTION commit_slowly()",
    )
    .execute(&database)
    .await
    .expect("the commit of a credential is slowed");
    let committing = async || {
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM pg_stat_activity
             WHERE datname = current_database() AND wait_event = 'PgSleep'",
        )
        .fetch_one(&database)
        .await
        .expect("the commits are counted")
    };
    let path = format!("/v1/tenants/{tenant}/credentials");
    let body = json!({ "scopes": ["content:read"] });
    tokio::select! {
        _ = operator.post_json(&path, &body, Some("issue-1")) => panic!("the credential commits"),
        _ = poll(committing, |committing| *committing == 1) => {}
    }

    let repeat = operator.post_json(&path, &body, Some("issue-1")).await;

    assert_eq!(repeat.status, StatusCode::CREATED, "{}", repeat.text());
    let listed = operator.get(&path).await.json();
    assert_eq!(listed["data"], json!([repeat.json()]));
}

/// kernel/access#Revoked API credential
#[tokio::test]
async fn a_credential_revoked_through_the_operator_endpoints_is_refused() {
    let (_installation, server, operator, tenant) = operator_and_tenant().await;
    let secret = operator.issue_credential(&tenant, &["content:read"]).await;
    let id = operator
        .get(&format!("/v1/tenants/{tenant}/credentials"))
        .await
        .json()["data"][0]["id"]
        .as_str()
        .expect("the credential has an identifier")
        .to_owned();
    let path = format!("/v1/tenants/{tenant}/credentials/{id}/revocation");
    let revoked = operator
        .post_json(&path, &json!({}), Some("revoke-1"))
        .await;
    assert_eq!(revoked.status, StatusCode::OK, "{}", revoked.text());
    assert!(revoked.json()["revoked_at"].is_string());
    let repeat = operator
        .post_json(&path, &json!({}), Some("revoke-1"))
        .await;
    assert_eq!(repeat.json(), revoked.json());
    let api = Api::new(server.url()).await;
    assert_invalid_token(&list_content(&api, &secret).await);
}

#[tokio::test]
async fn a_credential_is_issued_only_with_known_scopes_each_once_and_a_future_expiry() {
    let (_installation, _server, operator, tenant) = operator_and_tenant().await;
    let path = format!("/v1/tenants/{tenant}/credentials");
    for (body, field) in [
        (json!({}), "/scopes"),
        (json!({ "scopes": [] }), "/scopes"),
        (json!({ "scopes": ["content:admin"] }), "/scopes"),
        (
            json!({ "scopes": ["content:read", "content:read"] }),
            "/scopes",
        ),
        (
            json!({ "scopes": ["content:read"], "expires_at": "tomorrow" }),
            "/expires_at",
        ),
        (
            json!({ "scopes": ["content:read"], "expires_at": "2020-01-01T00:00:00Z" }),
            "/expires_at",
        ),
    ] {
        let refused = operator.post_json(&path, &body, None).await;
        assert_eq!(
            (refused.status, refused.code()),
            (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_request")),
            "{body}"
        );
        assert_eq!(refused.json()["errors"][0]["field"], field, "{body}");
    }
    assert_eq!(operator.get(&path).await.json(), json!({ "data": [] }));
    let unknown = operator
        .post_json(
            &format!(
                "/v1/tenants/{}/credentials",
                provatia_kernel::id::TenantId::generate()
            ),
            &json!({ "scopes": ["content:read"] }),
            None,
        )
        .await;
    assert_eq!(
        (unknown.status, unknown.code()),
        (StatusCode::NOT_FOUND, json!("not_found"))
    );
}

#[tokio::test]
async fn the_credential_command_prints_what_the_operator_endpoint_answers() {
    let installation = Installation::new().await;
    let tenant = installation.create_tenant(&DatabaseName::main());
    installation.issue_credential(&tenant, &["content:read"]);
    let credential = listed(&installation, &tenant)[0]["id"]
        .as_str()
        .expect("the credential has an identifier")
        .to_owned();
    let server = installation.serve().await;
    let printed: Value = serde_json::from_str(&installation.run(&[
        "credential",
        "get",
        "--tenant",
        &tenant,
        "--credential",
        &credential,
    ]))
    .expect("a JSON object is printed");
    let answered = OperatorClient::new(server.url())
        .await
        .get(&format!("/v1/tenants/{tenant}/credentials/{credential}"))
        .await;
    assert_eq!(printed, answered.json());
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

/// kernel/access#Revoked API credential
#[tokio::test]
async fn a_revoked_credential_cannot_read_itself() {
    let installation = Installation::new().await;
    let tenant = installation.create_tenant(&DatabaseName::main());
    let secret = installation.issue_credential(&tenant, &["events:read"]);
    let server = installation.serve().await;
    let api = Api::new(server.url()).await;
    assert_eq!(read_credential(&api, &secret).await.status, StatusCode::OK);
    let id = listed(&installation, &tenant)[0]["id"]
        .as_str()
        .expect("a credential has an identifier")
        .to_owned();
    installation.run(&[
        "credential",
        "revoke",
        "--tenant",
        &tenant,
        "--credential",
        &id,
    ]);
    assert_invalid_token(&read_credential(&api, &secret).await);
}
