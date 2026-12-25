//! Deleting a delivery, with its attempts, results, and files.

use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::support::documents::item_package;
use crate::support::{BACKENDS, CandidateAttempt, Tenant, attempt_uuid, poll};

/// The scopes of a client that deletes deliveries and reads them, their
/// attempts, and the event log.
const DELETING: [&str; 8] = [
    "content:read",
    "content:write",
    "deliveries:read",
    "deliveries:write",
    "attempts:read",
    "attempts:write",
    "results:read",
    "events:read",
];

/// kernel/deliveries#Delivery with completed attempts
#[tokio::test]
async fn a_deleted_delivery_and_its_attempts_and_results_are_not_retrievable_and_then_removed() {
    let attempt = CandidateAttempt::start_with(Tenant::new(&DELETING).await).await;
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    assert_eq!(attempt.end().await.status, StatusCode::OK);
    let client = &attempt.tenant.client;
    let (other, other_token) = client
        .start_attempt(&attempt.delivery, "candidate-9b21")
        .await;
    let ended = client
        .send(
            client
                .api
                .request(Method::POST, &format!("/v1/attempts/{other}/end"))
                .bearer_auth(&other_token),
        )
        .await;
    assert_eq!(ended.status, StatusCode::OK);
    let (_, kept) = client.deliver_planets().await;

    let deleted = attempt
        .tenant
        .client
        .delete(&format!("/v1/deliveries/{}", attempt.delivery))
        .await;
    assert_eq!(deleted.status, StatusCode::ACCEPTED, "{}", deleted.text());
    for path in [
        format!("/v1/deliveries/{}", attempt.delivery),
        format!("/v1/deliveries/{}/attempts", attempt.delivery),
        format!("/v1/attempts/{}", attempt.id),
        format!("/v1/attempts/{}/result", attempt.id),
        format!("/v1/attempts/{other}/trail"),
    ] {
        let refused = client.get(&path).await;
        assert_eq!(
            (refused.status, refused.code()),
            (StatusCode::NOT_FOUND, json!("not_found")),
            "{path}"
        );
    }
    // The candidate session token authenticates until the removal deletes it,
    // and is then unknown (docs/kernel-api/conventions.md), so the review is
    // refused as not found or as unauthenticated, whichever comes first.
    let review = attempt
        .get(
            &format!("/v1/attempts/{}/review", attempt.id),
            &attempt.token,
        )
        .await;
    let refused = (review.status, review.code());
    assert!(
        refused == (StatusCode::NOT_FOUND, json!("not_found"))
            || refused == (StatusCode::UNAUTHORIZED, json!("unauthenticated")),
        "{refused:?}"
    );
    let listed = client.get("/v1/deliveries").await.json();
    assert_eq!(
        listed["data"]
            .as_array()
            .expect("a page of deliveries")
            .iter()
            .map(|delivery| delivery["id"].clone())
            .collect::<Vec<_>>(),
        [json!(kept)]
    );
    assert_eq!(
        attempt
            .tenant
            .client
            .delete(&format!("/v1/deliveries/{}", attempt.delivery))
            .await
            .status,
        StatusCode::NOT_FOUND,
        "a deleted delivery is deleted once"
    );

    let database = attempt.tenant.database();
    let ids = [attempt_uuid(&attempt.id), attempt_uuid(&other)];
    let remaining = poll(
        async || -> (i64, i64) {
            sqlx::query_as(
                "SELECT (SELECT count(*) FROM attempts WHERE attempt_id = ANY ($1)),
                        (SELECT count(*) FROM deliveries)",
            )
            .bind(&ids[..])
            .fetch_one(&database)
            .await
            .expect("the rows are counted")
        },
        |counts| *counts == (0, 1),
    )
    .await;
    assert_eq!(
        remaining,
        (0, 1),
        "the bulk job removes the attempts and the delivery, and keeps the other"
    );
    let results: i64 = sqlx::query_scalar("SELECT count(*) FROM results")
        .fetch_one(&database)
        .await
        .expect("the results are counted");
    assert_eq!(results, 0);
}

/// kernel/deliveries#Open attempt
#[tokio::test]
async fn a_delivery_with_an_open_attempt_is_not_deleted() {
    let attempt = CandidateAttempt::start_with(Tenant::new(&DELETING).await).await;
    let before = attempt
        .tenant
        .client
        .get(&format!("/v1/deliveries/{}", attempt.delivery))
        .await
        .json();
    let refused = attempt
        .tenant
        .client
        .delete(&format!("/v1/deliveries/{}", attempt.delivery))
        .await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::CONFLICT, json!("delivery_in_use"))
    );
    let after = attempt
        .tenant
        .client
        .get(&format!("/v1/deliveries/{}", attempt.delivery))
        .await
        .json();
    assert_eq!(after, before);
    assert_eq!(attempt.item().await.status, StatusCode::OK);
}

/// kernel/events#Delivery created, closed, and deleted
#[tokio::test]
async fn a_delivery_created_closed_and_deleted_has_one_event_of_each() {
    let tenant = Tenant::new(&DELETING).await;
    let (import, delivery) = tenant.client.deliver_planets().await;
    assert_eq!(
        tenant.client.close_delivery(&delivery, None).await.status,
        StatusCode::OK
    );
    assert_eq!(
        tenant
            .client
            .delete(&format!("/v1/deliveries/{delivery}"))
            .await
            .status,
        StatusCode::ACCEPTED
    );
    let types =
        "delivery.created,delivery.updated,delivery.closed,delivery.deleted,delivery.removed";
    tenant
        .client
        .events(types, |events| events.len() == 4)
        .await;
    // An event becomes visible once every event recorded before it is, so
    // any further event about the delivery, recorded before this marker,
    // is visible with it.
    let test = import["tests"][0]["id"]
        .as_str()
        .expect("the import holds a test");
    let marker = tenant.client.deliver_test(test).await;
    let events = tenant
        .client
        .events(types, |events| {
            events
                .iter()
                .any(|event| event["resource"]["id"] == json!(marker))
        })
        .await;
    let recorded: Vec<(&Value, &Value)> = events
        .iter()
        .filter(|event| event["resource"]["id"] == json!(delivery))
        .map(|event| (&event["type"], &event["resource"]["id"]))
        .collect();
    assert_eq!(
        recorded,
        [
            (&json!("delivery.created"), &json!(delivery)),
            (&json!("delivery.closed"), &json!(delivery)),
            (&json!("delivery.deleted"), &json!(delivery)),
            (&json!("delivery.removed"), &json!(delivery)),
        ]
    );
}

/// kernel/deliveries#Removal completed
#[tokio::test]
async fn a_deleted_delivery_records_when_its_data_and_files_are_removed() {
    for backend in BACKENDS {
        let attempt = CandidateAttempt::start_of(
            Tenant::on_backend(backend, &DELETING).await,
            &item_package(
                r#"<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="file"/>"#,
                r#"<qti-upload-interaction response-identifier="RESPONSE"/>"#,
            ),
        )
        .await;
        assert_eq!(attempt.item().await.status, StatusCode::OK);
        let uploaded = attempt
            .upload(
                "I1",
                ("upload-1", 0),
                ("mars.txt", "text/plain"),
                b"Mars is red.".to_vec(),
            )
            .await;
        assert_eq!(uploaded.status, StatusCode::OK, "{}", uploaded.text());
        assert_eq!(attempt.end().await.status, StatusCode::OK);
        let tenant = &attempt.tenant;
        assert!(
            tenant
                .stored_objects()
                .await
                .iter()
                .any(|object| object.contains(&attempt.id)),
            "the file is stored under the attempt"
        );

        let deleted = tenant
            .client
            .delete(&format!("/v1/deliveries/{}", attempt.delivery))
            .await;
        assert_eq!(deleted.status, StatusCode::ACCEPTED, "{}", deleted.text());
        let events = tenant
            .client
            .events("delivery.deleted,delivery.removed", |events| {
                events.len() == 2
            })
            .await;
        assert_eq!(
            (
                &events[1]["type"],
                &events[1]["resource"]["id"],
                &events[1]["actor"]["kind"]
            ),
            (
                &json!("delivery.removed"),
                &json!(attempt.delivery),
                &json!("kernel")
            )
        );
        let remaining: Vec<i64> = sqlx::query_scalar(
            "SELECT count(*) FROM deliveries
             UNION ALL SELECT count(*) FROM attempts
             UNION ALL SELECT count(*) FROM candidate_files
             UNION ALL SELECT count(*) FROM results
             UNION ALL SELECT count(*) FROM bulk_jobs",
        )
        .fetch_all(&tenant.database())
        .await
        .expect("the rows are counted");
        assert_eq!(remaining, [0; 5], "nothing of the delivery stays");
        assert!(
            !tenant
                .stored_objects()
                .await
                .iter()
                .any(|object| object.contains(&attempt.id)),
            "the file is removed"
        );
    }
}
