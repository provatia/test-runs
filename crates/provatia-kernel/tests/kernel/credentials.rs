//! API credentials: issued with their scopes and an optional expiry time,
//! one of a tenant to start attempts with, listed without their secrets, and
//! revoked, from the command line and through the operator endpoints,
//! refused once revoked or expired, and read by the client that holds one.

use provatia_kernel::configuration::DatabaseName;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::PgPool;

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

/// Why a second credential that starts attempts is refused beside `first`,
/// where `both` says in the request that two are wanted.
fn refusal_beside(first: &str, both: &str) -> String {
    format!(
        "the credential {first} of this tenant starts attempts already. Whoever holds a second \
         one starts attempts in every delivery of the tenant, those of the other client included. \
         Create a tenant for the new client. To replace the old credential, add {both}."
    )
}

/// kernel/access#Second client of a tenant
/// kernel/access#Credential of a client replaced
#[tokio::test]
async fn the_command_refuses_a_second_credential_that_starts_attempts_unless_two_are_wanted() {
    let installation = Installation::new().await;
    let tenant = installation.create_tenant(&DatabaseName::main());
    installation.issue_credential(&tenant, &["attempts:write"]);
    let first = listed(&installation, &tenant)[0]["id"]
        .as_str()
        .expect("a credential has an identifier")
        .to_owned();
    let mut issue = vec!["credential", "issue", "--tenant", &tenant];
    issue.extend(["--scope", "attempts:write"]);

    let refused = installation.run_refused(&issue);

    let option = "--even-if-another-starts-attempts";
    let expected = refusal_beside(&first, option);
    assert_eq!(refused, format!("provatia-kernel: {expected}\n"));
    assert_eq!(listed(&installation, &tenant).len(), 1);
    issue.push(option);
    installation.run(&issue);
    assert_eq!(listed(&installation, &tenant).len(), 2);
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

/// kernel/access#Second client of a tenant
/// kernel/access#Credential of a client replaced
/// kernel/access#Client that starts nothing
#[tokio::test]
async fn a_second_credential_that_starts_attempts_is_refused_unless_two_are_wanted() {
    let (_installation, server, operator, tenant) = operator_and_tenant().await;
    let path = format!("/v1/tenants/{tenant}/credentials");
    let first = operator
        .issue_credential(&tenant, &["attempts:read", "attempts:write"])
        .await;
    let listed = operator.get(&path).await.json();
    let id = listed["data"][0]["id"].as_str().expect("an identifier");
    let mut body = json!({ "scopes": ["attempts:write"] });

    let refused = operator.post_json(&path, &body, None).await;

    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::CONFLICT, json!("another_starts_attempts"))
    );
    assert_eq!(
        refused.json()["detail"],
        refusal_beside(id, r#""even_if_another_starts_attempts": true"#)
    );
    assert_eq!(operator.get(&path).await.json(), listed);
    operator.issue_credential(&tenant, &["content:read"]).await;
    body["even_if_another_starts_attempts"] = json!(true);
    let second = operator.post_json(&path, &body, None).await;
    assert_eq!(second.status, StatusCode::CREATED, "{}", second.text());
    let second = second.json();
    let api = Api::new(server.url()).await;
    for secret in [&first, second["secret"].as_str().expect("the secret")] {
        assert_eq!(read_credential(&api, secret).await.status, StatusCode::OK);
    }
}

/// kernel/access#First credential revoked or expired
#[tokio::test]
async fn a_credential_starts_attempts_after_the_one_before_it_was_revoked_or_has_expired() {
    let (installation, _server, operator, tenant) = operator_and_tenant().await;
    let path = format!("/v1/tenants/{tenant}/credentials");
    let scopes = ["attempts:write"];
    operator.issue_credential(&tenant, &scopes).await;
    let listed = operator.get(&path).await.json();
    let first = listed["data"][0]["id"].as_str().expect("an identifier");
    let revocation = format!("{path}/{first}/revocation");
    let revoked = operator.post_json(&revocation, &json!({}), None).await;
    assert_eq!(revoked.status, StatusCode::OK, "{}", revoked.text());

    operator.issue_credential(&tenant, &scopes).await;
    // As if the next were issued 1 second after this one's expiry time.
    sqlx::query("UPDATE api_credentials SET expires_at = now() - interval '1 second'")
        .execute(&installation.pool(&DatabaseName::main()))
        .await
        .expect("the credential's expiry time is moved");
    operator.issue_credential(&tenant, &scopes).await;
}

/// The commit of the credential issued first takes a second, in which the
/// other request looks for one.
///
/// kernel/access#Two issued at once
#[tokio::test]
async fn of_two_credentials_that_start_attempts_issued_at_once_the_second_is_refused() {
    let (installation, _server, operator, tenant) = operator_and_tenant().await;
    commit_credentials_slowly(&installation.pool(&DatabaseName::main())).await;
    let path = format!("/v1/tenants/{tenant}/credentials");
    let body = json!({ "scopes": ["attempts:write"] });

    let (one, other) = tokio::join!(
        operator.post_json(&path, &body, None),
        operator.post_json(&path, &body, None),
    );

    let (issued, refused) = if one.status == StatusCode::CREATED {
        (one, other)
    } else {
        (other, one)
    };
    assert_eq!(issued.status, StatusCode::CREATED, "{}", issued.text());
    assert_eq!(refused.code(), json!("another_starts_attempts"));
    let id = issued.json()["id"]
        .as_str()
        .expect("an identifier")
        .to_owned();
    assert!(refused.text().contains(&id), "{}", refused.text());
}

/// services/api-conventions#Repeated issue of a secret
#[tokio::test]
async fn a_repeated_issue_of_a_credential_that_starts_attempts_is_no_second_one() {
    let (_installation, _server, operator, tenant) = operator_and_tenant().await;
    let path = format!("/v1/tenants/{tenant}/credentials");
    let mut body = json!({ "scopes": ["attempts:write"] });
    let first = operator.post_json(&path, &body, Some("issue-1")).await;

    let repeat = operator.post_json(&path, &body, Some("issue-1")).await;

    assert_eq!(repeat.status, StatusCode::CREATED, "{}", repeat.text());
    assert_eq!(repeat.json()["id"], first.json()["id"]);
    body["even_if_another_starts_attempts"] = json!(true);
    let changed = operator.post_json(&path, &body, Some("issue-1")).await;
    assert_eq!(changed.code(), json!("idempotency_key_reused"));
}

/// Makes each commit of a credential on `database` take a second, as on a
/// busy disk.
async fn commit_credentials_slowly(database: &PgPool) {
    sqlx::raw_sql(
        "CREATE FUNCTION commit_slowly() RETURNS trigger LANGUAGE plpgsql
             AS $$ BEGIN PERFORM pg_sleep(1); RETURN NULL; END $$;
         CREATE CONSTRAINT TRIGGER slow AFTER INSERT ON api_credentials DEFERRABLE INITIALLY DEFERRED
             FOR EACH ROW EXECUTE FUNCTION commit_slowly()",
    )
    .execute(database)
    .await
    .expect("the commit of a credential is slowed");
}

/// The client leaves while the credential's commit takes its second; its
/// repeat finds the credential.
#[tokio::test]
async fn an_issue_repeated_after_its_client_left_issues_no_second_credential() {
    let (installation, _server, operator, tenant) = operator_and_tenant().await;
    let database = installation.pool(&DatabaseName::main());
    commit_credentials_slowly(&database).await;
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
        (
            json!({ "scopes": ["content:read"], "even_if_another_starts_attempts": "yes" }),
            "/even_if_another_starts_attempts",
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
