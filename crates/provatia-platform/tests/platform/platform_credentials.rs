//! Platform credentials: issued, listed, retrieved, and revoked by an
//! administrator, their secret disclosed once, and sent by a client to the
//! staff endpoints as bearer tokens, acting with their scopes until they
//! are revoked or expire.

use provatia_platform::access::Role;
use reqwest::header::AUTHORIZATION;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::instance::{Answer, Instance, SendChecked};
use crate::support::{audit_trail, signed_in};

/// The answer to the issue by the staff session `session` of the platform
/// credential `body` asks for.
async fn issue(instance: &Instance, session: &str, body: &Value) -> Answer {
    instance
        .post("/v1/platform-credentials", session, body)
        .await
}

/// The identifier and the secret of a credential named "Proctoring",
/// issued by the staff session `session`, with the proctoring service's
/// scopes.
async fn proctoring(instance: &Instance, session: &str) -> (String, String) {
    let issued: Value = issue(
        instance,
        session,
        &json!({
            "name": "Proctoring",
            "scopes": ["examinations:read", "admission:write", "invigilation:read", "invigilation:write"],
        }),
    )
    .await
    .json();
    (
        issued["platform_credential"]["id"]
            .as_str()
            .expect("an identifier")
            .to_owned(),
        issued["secret"].as_str().expect("a secret").to_owned(),
    )
}

/// The answer to a request with `method` to `path` carrying the platform
/// credential `secret`.
async fn with_credential(instance: &Instance, method: Method, path: &str, secret: &str) -> Answer {
    instance
        .request(method, path)
        .header(AUTHORIZATION, format!("Bearer {secret}"))
        .send_checked()
        .await
}

/// platform/access#Secret after issue
#[tokio::test]
async fn a_credential_retrieved_after_its_issue_holds_no_secret() {
    let (instance, session) = signed_in(&[Role::Administrator]).await;

    let issued = issue(
        &instance,
        &session,
        &json!({ "name": "Proctoring", "scopes": ["examinations:read"], "expires_at": "2099-01-01T00:00:00Z" }),
    )
    .await;

    assert_eq!(issued.status(), StatusCode::CREATED);
    let issued: Value = issued.json();
    let secret = issued["secret"].as_str().expect("a secret");
    assert!(secret.starts_with("ppk_org_"), "{secret}");
    let id = issued["platform_credential"]["id"]
        .as_str()
        .expect("an identifier");
    let retrieved = instance
        .get(&format!("/v1/platform-credentials/{id}"), &session)
        .await;
    let listed = instance.get("/v1/platform-credentials", &session).await;
    let credential: Value = retrieved.json();
    assert_eq!(credential["name"], "Proctoring");
    assert_eq!(credential["scopes"], json!(["examinations:read"]));
    assert_eq!(credential["expires_at"], "2099-01-01T00:00:00Z");
    assert_eq!(credential["revoked_at"], Value::Null);
    for answer in [&retrieved, &listed] {
        assert!(!answer.text().contains(secret), "{}", answer.text());
    }
    assert_eq!(
        audit_trail(&instance).await.last(),
        Some(&(
            "staff_member".to_owned(),
            "platform_credential.issue".to_owned(),
            id.to_owned()
        ))
    );
}

#[tokio::test]
async fn a_credential_acts_with_its_scopes_from_any_origin_and_is_recorded_as_the_actor() {
    let (instance, session) = signed_in(&[Role::Administrator]).await;
    let issued: Value = issue(
        &instance,
        &session,
        &json!({ "name": "Registry", "scopes": ["candidates:write"] }),
    )
    .await
    .json();
    let id = issued["platform_credential"]["id"]
        .as_str()
        .expect("an identifier");
    let secret = issued["secret"].as_str().expect("a secret");

    let created = instance
        .request(Method::POST, "/v1/candidate-records")
        .header(AUTHORIZATION, format!("Bearer {secret}"))
        .header("Origin", "https://registry.example")
        .json(&json!({ "name": "Budi Santoso", "reference": "2027-0042" }))
        .send_checked()
        .await;
    let listed = with_credential(&instance, Method::GET, "/v1/candidate-records", secret).await;

    assert_eq!(created.status(), StatusCode::CREATED);
    let record = created.json::<Value>()["id"]
        .as_str()
        .expect("an identifier")
        .to_owned();
    assert!(audit_trail(&instance).await.contains(&(
        "platform_credential".to_owned(),
        "candidate.create".to_owned(),
        record
    )));
    let actor: uuid::Uuid =
        sqlx::query_scalar("SELECT actor_id FROM audit_records WHERE action = 'candidate.create'")
            .fetch_one(&instance.database.pool)
            .await
            .expect("the record");
    assert_eq!(
        provatia_platform::id::PlatformCredentialId::from(actor).to_string(),
        id
    );
    assert_eq!(listed.status(), StatusCode::FORBIDDEN);
    assert_eq!(listed.json::<Value>()["code"], "missing_scope");
}

/// platform/access#Revoked platform credential
#[tokio::test]
async fn a_revoked_credential_is_refused_as_unauthenticated() {
    let (instance, session) = signed_in(&[Role::Administrator]).await;
    let (id, secret) = proctoring(&instance, &session).await;
    assert_eq!(
        with_credential(&instance, Method::GET, "/v1/examinations", &secret)
            .await
            .status(),
        StatusCode::OK
    );

    let revoked = instance
        .post(
            &format!("/v1/platform-credentials/{id}/revocation"),
            &session,
            None,
        )
        .await;
    let trail = audit_trail(&instance).await;
    let again = instance
        .post(
            &format!("/v1/platform-credentials/{id}/revocation"),
            &session,
            None,
        )
        .await;

    assert_eq!(revoked.status(), StatusCode::OK);
    assert!(revoked.json::<Value>()["revoked_at"].is_string());
    assert_eq!(
        trail.last(),
        Some(&(
            "staff_member".to_owned(),
            "platform_credential.revoke".to_owned(),
            id.clone()
        ))
    );
    assert_eq!(again.status(), StatusCode::OK);
    assert_eq!(
        audit_trail(&instance).await,
        trail,
        "a repeat changes nothing"
    );
    let refused = with_credential(&instance, Method::GET, "/v1/examinations", &secret).await;
    assert_eq!(refused.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(refused.json::<Value>()["code"], "unauthenticated");
}

/// platform/access#Expired platform credential
#[tokio::test]
async fn a_credential_1_second_after_its_expiry_is_refused_as_unauthenticated() {
    let (instance, session) = signed_in(&[Role::Administrator]).await;
    let issued: Value = issue(
        &instance,
        &session,
        &json!({ "name": "Proctoring", "scopes": ["examinations:read"], "expires_at": "2100-01-01T00:00:00Z" }),
    )
    .await
    .json();
    let secret = issued["secret"].as_str().expect("a secret");
    let before = with_credential(&instance, Method::GET, "/v1/examinations", secret).await;
    // The credential expires in 2100, later than a test may wait for.
    sqlx::query("UPDATE platform_credentials SET expires_at = now() - interval '1 second'")
        .execute(&instance.database.pool)
        .await
        .expect("the expiry a second ago");

    let after = with_credential(&instance, Method::GET, "/v1/examinations", secret).await;

    assert_eq!(before.status(), StatusCode::OK);
    assert_eq!(after.status(), StatusCode::UNAUTHORIZED);
}

/// platform/access#Expiry in the past
#[tokio::test]
async fn an_expiry_in_the_past_is_refused_naming_it() {
    let (instance, session) = signed_in(&[Role::Administrator]).await;
    let before = audit_trail(&instance).await;

    let refused = issue(
        &instance,
        &session,
        &json!({ "name": "Proctoring", "scopes": ["examinations:read"], "expires_at": "2020-01-01T00:00:00Z" }),
    )
    .await;

    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let problem: Value = refused.json();
    assert_eq!(problem["code"], "invalid_request");
    assert_eq!(problem["errors"][0]["field"], "/expires_at");
    assert_eq!(audit_trail(&instance).await, before);
}

/// platform/api-conventions#Platform credential in the query
/// services/api-conventions#Credential in the place of a parameter
#[tokio::test]
async fn a_credential_in_the_query_is_refused_and_not_repeated() {
    let (instance, session) = signed_in(&[Role::Administrator]).await;
    let (_, secret) = proctoring(&instance, &session).await;

    for (query, named) in [
        (format!("access_token={secret}"), "access_token"),
        (secret.clone(), "ppk_org_"),
    ] {
        let refused = instance
            .request(Method::GET, &format!("/v1/examinations?{query}"))
            .send_checked()
            .await;

        assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let problem: Value = refused.json();
        let field = problem["errors"][0]["field"].as_str().expect("a field");
        assert!(field.starts_with(named), "{field}");
        assert!(field.chars().count() < 20, "{field}");
        assert!(!refused.text().contains(&secret), "{}", refused.text());
    }
}

/// platform/api-conventions#Platform credential on a candidate endpoint
#[tokio::test]
async fn a_credential_on_a_candidate_endpoint_is_refused_as_unauthenticated() {
    let (instance, session) = signed_in(&[Role::Administrator]).await;
    let (_, secret) = proctoring(&instance, &session).await;

    let refused = with_credential(&instance, Method::GET, "/v1/entry", &secret).await;

    assert_eq!(refused.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn scopes_that_are_empty_repeated_or_unknown_are_refused() {
    let (instance, session) = signed_in(&[Role::Administrator]).await;
    for scopes in [
        json!([]),
        json!(["marks:write", "marks:write"]),
        json!(["marks:delete"]),
    ] {
        let refused = issue(
            &instance,
            &session,
            &json!({ "name": "Proctoring", "scopes": scopes }),
        )
        .await;
        assert_eq!(
            refused.status(),
            StatusCode::UNPROCESSABLE_ENTITY,
            "{scopes}"
        );
    }
}
