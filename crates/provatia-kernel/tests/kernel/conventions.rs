//! The conventions of every request, seen in those to deliveries: problems,
//! limits of a body, and idempotency keys.

use provatia_service_testing::{content, http_client, wait_for_locks};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::deliveries::{deliveries, planets};
use crate::support::operations::EVERY_SCOPE;
use crate::support::{Installation, Tenant};

/// services/api-conventions#Validation failure
/// services/api-conventions#Misspelt member
#[tokio::test]
async fn a_delivery_with_two_invalid_fields_is_refused_listing_both() {
    let (tenant, _) = planets().await;
    let response = tenant
        .client
        .post_json(
            "/v1/deliveries",
            &json!({ "test": "itm_00000000000000000000000000", "test_version": 0 }),
            None,
        )
        .await;
    assert_eq!(response.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(response.code(), "invalid_request");
    let problem = response.json();
    let fields: Vec<&Value> = problem["errors"]
        .as_array()
        .expect("the problem lists the errors")
        .iter()
        .map(|error| &error["field"])
        .collect();
    assert_eq!(fields, ["/test", "/test_version"], "{problem}");

    let response = tenant
        .client
        .post_json(
            "/v1/deliveries",
            &json!({ "test_version": 1, "titel": "Mars" }),
            None,
        )
        .await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_request"))
    );
    let fields: Vec<Value> = response.json()["errors"]
        .as_array()
        .expect("the problem lists the errors")
        .iter()
        .map(|error| error["field"].clone())
        .collect();
    assert_eq!(
        fields,
        [json!("/test"), json!("/titel")],
        "a missing and an unknown member are named"
    );
    assert_eq!(deliveries(&tenant).await, json!({ "data": [] }));
}

/// services/api-conventions#Method an endpoint does not take
#[tokio::test]
async fn a_method_no_endpoint_at_the_path_takes_is_refused_as_a_problem() {
    let installation = Installation::new().await;
    let kernel = installation.serve().await;
    // The description, which the tests' client holds an answer to, describes
    // no operation of the method.
    let response = http_client()
        .put(kernel.url().join("/v1/deliveries").expect("a path"))
        .send()
        .await
        .expect("an answer");
    assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(
        response.headers()["content-type"],
        "application/problem+json"
    );
    assert_eq!(response.headers()["allow"], "GET,HEAD,POST");
    let problem: Value = response.json().await.expect("a problem");
    assert_eq!(problem["code"], "method_not_allowed");
}

/// services/api-conventions#Retry after a timeout
#[tokio::test]
async fn a_repeated_creation_with_the_same_key_returns_the_first_delivery() {
    let (tenant, test) = planets().await;
    let body = json!({ "test": test, "test_version": 1 });
    let first = tenant
        .client
        .post_json("/v1/deliveries", &body, Some("deliver-planets"))
        .await
        .json();
    let repeat = tenant
        .client
        .post_json("/v1/deliveries", &body, Some("deliver-planets"))
        .await;
    assert_eq!((repeat.status, repeat.json()), (StatusCode::CREATED, first));
    assert_eq!(
        deliveries(&tenant).await["data"]
            .as_array()
            .expect("a page has data")
            .len(),
        1,
        "no second delivery is created"
    );
}

/// services/api-conventions#Repeat after the window
#[tokio::test]
async fn a_creation_repeated_after_24_hours_creates_a_second_delivery() {
    let (tenant, test) = planets().await;
    let body = json!({ "test": test, "test_version": 1 });
    let first = tenant
        .client
        .post_json("/v1/deliveries", &body, Some("deliver-planets"))
        .await
        .json();
    // As if the repeat came 25 hours after the first request.
    sqlx::query("UPDATE idempotency_keys SET created_at = created_at - interval '25 hours'")
        .execute(&tenant.database())
        .await
        .expect("the key is made older");
    let repeat = tenant
        .client
        .post_json("/v1/deliveries", &body, Some("deliver-planets"))
        .await;
    assert_eq!(repeat.status, StatusCode::CREATED);
    assert_ne!(repeat.json()["id"], first["id"]);
    assert_eq!(
        deliveries(&tenant).await["data"]
            .as_array()
            .expect("a page has data")
            .len(),
        2,
        "a second delivery is created"
    );
}

/// services/api-conventions#Same key from two tenants
#[tokio::test]
async fn two_tenants_each_create_a_delivery_with_the_same_key() {
    let tenant = Tenant::new(&EVERY_SCOPE).await;
    let other = tenant.other_tenant(&EVERY_SCOPE).await;
    let mut created = Vec::new();
    for client in [&tenant.client, &other] {
        let import = client.import(&content::files()).await.json();
        let body = json!({ "test": import["tests"][0]["id"], "test_version": 1 });
        let delivery = client
            .post_json("/v1/deliveries", &body, Some("create-1"))
            .await;
        assert_eq!(delivery.status, StatusCode::CREATED, "{}", delivery.text());
        let listed = client.get("/v1/deliveries").await.json();
        assert_eq!(listed["data"], json!([delivery.json()]));
        created.push(delivery.json()["id"].clone());
    }
    assert_ne!(created[0], created[1]);
}

/// services/api-conventions#Key reused with a different body
#[tokio::test]
async fn a_key_reused_for_another_delivery_creation_or_closing_is_refused() {
    let (tenant, test) = planets().await;
    let created = tenant
        .client
        .post_json(
            "/v1/deliveries",
            &json!({ "test": test, "test_version": 1 }),
            Some("deliver-planets"),
        )
        .await;
    assert_eq!(created.status, StatusCode::CREATED);
    let reused = tenant
        .client
        .post_json(
            "/v1/deliveries",
            &json!({ "test": test, "test_version": 1, "title": "Planets, resit" }),
            Some("deliver-planets"),
        )
        .await;
    assert_eq!(
        (reused.status, reused.code()),
        (
            StatusCode::UNPROCESSABLE_ENTITY,
            json!("idempotency_key_reused")
        )
    );
    assert_eq!(deliveries(&tenant).await["data"], json!([created.json()]));

    let first = created.json()["id"]
        .as_str()
        .expect("the delivery has an identifier")
        .to_owned();
    let second = tenant.client.deliver_test(&test).await;
    let closed = tenant
        .client
        .close_delivery(&first, Some("close-planets"))
        .await;
    assert_eq!(closed.status, StatusCode::OK);
    let reused = tenant
        .client
        .close_delivery(&second, Some("close-planets"))
        .await;
    assert_eq!(
        (reused.status, reused.code()),
        (
            StatusCode::UNPROCESSABLE_ENTITY,
            json!("idempotency_key_reused")
        )
    );
    let still_open = tenant.client.get(&format!("/v1/deliveries/{second}")).await;
    assert_eq!(still_open.json()["state"], "open");
}

/// services/operations#Answer opened in a browser
#[tokio::test]
async fn a_browser_runs_no_answer_shows_it_in_no_frame_and_keeps_none() {
    let installation = Installation::new().await;
    let kernel = installation.serve().await;
    for (path, status) in [
        ("/v1/openapi.json", StatusCode::OK),
        (
            "/v1/content/itm_00000000000000000000000000",
            StatusCode::UNAUTHORIZED,
        ),
        ("/v1/no-such-resource", StatusCode::NOT_FOUND),
    ] {
        let answer = http_client()
            .get(kernel.url().join(path).expect("a path"))
            .send()
            .await
            .expect("the kernel answers");
        assert_eq!(answer.status(), status, "{path}");
        for (name, value) in [
            (
                "content-security-policy",
                "default-src 'none'; base-uri 'none'; frame-ancestors 'none'; sandbox",
            ),
            (
                "strict-transport-security",
                "max-age=31536000; includeSubDomains",
            ),
            ("x-content-type-options", "nosniff"),
            ("cache-control", "no-store"),
            ("referrer-policy", "same-origin"),
        ] {
            assert_eq!(
                answer
                    .headers()
                    .get(name)
                    .map(reqwest::header::HeaderValue::as_bytes),
                Some(value.as_bytes()),
                "{name} of {path}"
            );
        }
    }
}

/// A key deleted as its repeat claims it, as with the attempts of an erased
/// candidate, is claimed anew by the repeat, which waits for the deletion.
#[tokio::test]
async fn a_key_deleted_beside_its_repeat_is_the_repeat_s() {
    let tenant = Tenant::new(&["content:write"]).await;
    let database = tenant.database();
    let create = async || {
        let request = tenant.client.request(Method::POST, "/v1/roots");
        let created = tenant.client.send(request.header("idempotency-key", "k1"));
        created.await.created_id()
    };
    let first = create().await;
    let mut deletion = database.begin().await.expect("the transaction opens");
    sqlx::query("DELETE FROM idempotency_keys")
        .execute(&mut *deletion)
        .await
        .expect("the key is deleted");
    let (second, ()) = tokio::join!(create(), async {
        wait_for_locks(&database, 1).await;
        deletion.commit().await.expect("the deletion is committed");
    });
    assert_ne!(first, second);
    assert_eq!(create().await, second);
}
