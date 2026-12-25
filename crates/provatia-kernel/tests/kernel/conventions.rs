//! The conventions of every request, seen in those to deliveries: problems,
//! limits of a body, and idempotency keys.

use provatia_service_testing::{http_client, wait_for_locks};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::deliveries::{deliveries, planets};
use crate::support::{Installation, Tenant, hold_after_insertion};

/// kernel/api-conventions#Validation failure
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
            &json!({ "test_version": 1, "state": "open" }),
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
        [json!("/test"), json!("/state")],
        "a missing and an unknown member are named"
    );
    assert_eq!(deliveries(&tenant).await, json!({ "data": [] }));
}

/// kernel/api-conventions#Method an endpoint does not take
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

#[tokio::test]
async fn a_refusal_lists_the_first_100_problems_and_counts_the_rest() {
    let tenant = Tenant::new(&["deliveries:read", "deliveries:write"]).await;
    let mut body = json!({});
    for member in 0..150 {
        body[format!("unknown_{member}")] = json!(true);
    }
    let response = tenant.client.post_json("/v1/deliveries", &body, None).await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_request"))
    );
    let problem = response.json();
    assert_eq!(
        problem["errors"]
            .as_array()
            .expect("the problem lists the errors")
            .len(),
        100,
        "{problem}"
    );
    assert_eq!(
        problem["detail"],
        "the request has invalid fields, which errors lists; 52 more problems were found and are not listed",
        "two missing members and 150 unknown ones"
    );
    assert_eq!(deliveries(&tenant).await, json!({ "data": [] }));
}

/// kernel/api-conventions#JSON body nested too deep
#[tokio::test]
async fn a_body_nested_deeper_than_32_levels_is_refused_as_malformed() {
    let tenant = Tenant::new(&["deliveries:read", "deliveries:write"]).await;
    // 31 arrays, one inside the other.
    let mut nested = json!([]);
    for _ in 1..31 {
        nested = json!([nested]);
    }
    let at_the_limit = tenant
        .client
        .post_json("/v1/deliveries", &json!({ "title": nested }), None)
        .await;
    assert_eq!(
        (at_the_limit.status, at_the_limit.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_request")),
        "a body of 32 levels is read"
    );
    let deeper = tenant
        .client
        .post_json("/v1/deliveries", &json!([[nested]]), None)
        .await;
    assert_eq!(
        (deeper.status, deeper.code()),
        (StatusCode::BAD_REQUEST, json!("malformed_request"))
    );
    assert_eq!(deliveries(&tenant).await, json!({ "data": [] }));
}

/// kernel/api-conventions#JSON body of very many values
#[tokio::test]
async fn a_body_of_more_than_30_000_values_is_refused_as_malformed() {
    let tenant = Tenant::new(&["deliveries:write"]).await;
    // The body and its list are two of the values.
    for (count, status, code) in [
        (14_999, StatusCode::UNPROCESSABLE_ENTITY, "invalid_request"),
        (250_000, StatusCode::BAD_REQUEST, "malformed_request"),
    ] {
        let body = json!({ "title": vec![json!({ "a": 0 }); count] });
        let answer = tenant.client.post_json("/v1/deliveries", &body, None).await;
        assert_eq!(
            (answer.status, answer.code()),
            (status, json!(code)),
            "{count}"
        );
    }
}

/// kernel/api-conventions#Oversized JSON body
#[tokio::test]
async fn a_body_longer_than_2_mib_is_refused_as_too_large() {
    let tenant = Tenant::new(&["deliveries:read", "deliveries:write"]).await;
    let response = tenant
        .client
        .post_json(
            "/v1/deliveries",
            &json!({ "test": "a".repeat(3 * 1024 * 1024) }),
            None,
        )
        .await;
    assert_eq!(
        (response.status, response.content_type(), response.code()),
        (
            StatusCode::PAYLOAD_TOO_LARGE,
            "application/problem+json",
            json!("body_too_large")
        )
    );
    assert_eq!(deliveries(&tenant).await, json!({ "data": [] }));
}

/// kernel/api-conventions#Retry after a timeout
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

/// kernel/api-conventions#Repeat after the window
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

/// kernel/api-conventions#Same key from two tenants
#[tokio::test]
async fn two_tenants_each_create_a_delivery_with_the_same_key() {
    let mut created = Vec::new();
    for _ in 0..2 {
        let (tenant, test) = planets().await;
        let body = json!({ "test": test, "test_version": 1 });
        let delivery = tenant
            .client
            .post_json("/v1/deliveries", &body, Some("create-1"))
            .await;
        assert_eq!(delivery.status, StatusCode::CREATED);
        assert_eq!(deliveries(&tenant).await["data"], json!([delivery.json()]));
        created.push(delivery.json()["id"].clone());
    }
    assert_ne!(created[0], created[1]);
}

/// kernel/api-conventions#Same condition on two endpoints
#[tokio::test]
async fn a_limit_of_101_is_refused_alike_by_two_lists() {
    let tenant = Tenant::new(&["content:read", "deliveries:read"]).await;
    for path in ["/v1/deliveries?limit=101", "/v1/content?limit=101"] {
        let response = tenant.client.get(path).await;
        assert_eq!(
            (response.status, response.code()),
            (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_request")),
            "{path}"
        );
    }
}

/// kernel/api-conventions#Key reused with a different body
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

/// kernel/api-conventions#Refusal opened in a browser
#[tokio::test]
async fn a_browser_runs_no_answer_shows_it_in_no_frame_and_keeps_none() {
    let installation = Installation::new().await;
    let kernel = installation.serve().await;
    for (path, status) in [
        ("/v1/openapi.json", StatusCode::OK),
        (
            "/v1/items/itm_00000000000000000000000000",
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

/// A key that is deleted once a repeat has found it in use, as with the
/// attempts of an erased candidate, is claimed by the repeat.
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
    let mut holder = hold_after_insertion(&database, "idempotency_keys").await;
    let (second, ()) = tokio::join!(create(), async {
        wait_for_locks(&database, 1).await;
        sqlx::query("DELETE FROM idempotency_keys")
            .execute(&mut *holder)
            .await
            .expect("the key is deleted");
        holder.commit().await.expect("the deletion is committed");
    });
    assert_ne!(first, second);
    assert_eq!(create().await, second);
}
