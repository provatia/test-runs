//! Deleting a delivery, with its attempts, results, and files.

use std::sync::atomic::{AtomicBool, Ordering};

use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::support::documents::item_package;
use crate::support::{
    BACKENDS, CANDIDATE, CandidateAttempt, Tenant, attempt_uuid, lock_table_against_changes, poll,
    server_process, waiting_for,
};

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

    // The removal waits for the attempts, so that what is answered until
    // then is seen, and not that nothing is left.
    let database = attempt.tenant.database();
    let mut blocking = database.begin().await.expect("a transaction begins");
    sqlx::query("SELECT FROM attempts FOR UPDATE")
        .execute(&mut *blocking)
        .await
        .expect("the attempts are locked");
    let delivery = format!("/v1/deliveries/{}", attempt.delivery);
    let deleted = client.delete(&delivery).await;
    assert_eq!(deleted.status, StatusCode::ACCEPTED, "{}", deleted.text());
    for path in [
        delivery.clone(),
        format!("{delivery}/attempts"),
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
    let review = attempt
        .get(
            &format!("/v1/attempts/{}/review", attempt.id),
            &attempt.token,
        )
        .await;
    assert_eq!(
        (review.status, review.code()),
        (StatusCode::NOT_FOUND, json!("not_found"))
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
        client.delete(&delivery).await.status,
        StatusCode::NOT_FOUND,
        "a deleted delivery is deleted once"
    );

    blocking
        .rollback()
        .await
        .expect("the attempts are released");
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

/// The candidate had begun when the client asked, though the attempt was not
/// stored yet.
///
/// kernel/deliveries#Open attempt
#[tokio::test]
async fn a_deletion_waits_for_a_start_in_progress_and_is_then_refused() {
    let tenant = Tenant::new(&DELETING).await;
    let (_, delivery) = tenant.client.deliver_planets().await;
    let path = format!("/v1/deliveries/{delivery}");
    let database = tenant.database();
    // The start has read the delivery open once it waits to store its attempt.
    let mut blocking = lock_table_against_changes(&database, "attempts").await;
    let holder = server_process(&mut blocking).await;

    let start_ended = AtomicBool::new(false);
    let deletion_ended = AtomicBool::new(false);
    let (started, (deleted, waited)) = tokio::join!(
        async {
            let started = tenant.client.post_attempt(&delivery, CANDIDATE, None).await;
            start_ended.store(true, Ordering::SeqCst);
            started
        },
        async {
            let start = waiting_for(&database, holder, &start_ended)
                .await
                .expect("the start waits to store its attempt");
            tokio::join!(
                async {
                    let deleted = tenant.client.delete(&path).await;
                    deletion_ended.store(true, Ordering::SeqCst);
                    deleted
                },
                async {
                    let waiting = waiting_for(&database, start, &deletion_ended).await;
                    blocking.rollback().await.expect("the table is let go of");
                    waiting
                },
            )
        },
    );
    assert!(waited.is_some(), "the deletion waits for the start");
    assert_eq!(started.status, StatusCode::CREATED, "{}", started.text());
    assert_eq!(
        (deleted.status, deleted.code()),
        (StatusCode::CONFLICT, json!("delivery_in_use"))
    );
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
