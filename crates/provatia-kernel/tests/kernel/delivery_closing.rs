//! Closing a delivery, beside the attempts open in it and those being started.

use std::sync::atomic::{AtomicBool, Ordering};

use provatia_kernel::id::{DeliveryId, TenantId};
use reqwest::StatusCode;
use serde_json::{Value, json};

use crate::deliveries::logged;
use crate::support::{CANDIDATE, CandidateAttempt, SCOPES, Tenant, server_process, waiting_for};

/// The attempts of `delivery` that the tenant's client lists.
async fn attempts(tenant: &Tenant, delivery: &str) -> Value {
    let listed = tenant
        .client
        .get(&format!("/v1/deliveries/{delivery}/attempts"))
        .await;
    assert_eq!(listed.status, StatusCode::OK, "{}", listed.text());
    listed.json()["data"].clone()
}

/// kernel/deliveries#Start after close
#[tokio::test]
async fn a_closed_delivery_starts_no_attempt_for_a_candidate_without_one() {
    let tenant = Tenant::new(&SCOPES).await;
    let (_, delivery) = tenant.client.deliver_planets().await;
    let closed = tenant.client.close_delivery(&delivery, None).await;
    assert_eq!(
        (closed.status, &closed.json()["state"]),
        (StatusCode::OK, &json!("closed"))
    );
    let refused = tenant
        .client
        .post_attempt(&delivery, "candidate-c41d", None)
        .await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::CONFLICT, json!("delivery_closed"))
    );
    assert_eq!(
        attempts(&tenant, &delivery).await,
        json!([]),
        "no attempt is stored"
    );
}

/// kernel/deliveries#Open attempt at close
/// kernel/attempts#Returning to an open attempt after close
#[tokio::test]
async fn an_attempt_open_when_its_delivery_closes_runs_to_completion() {
    let attempt = CandidateAttempt::start().await;
    let client = &attempt.tenant.client;
    let closed = client.close_delivery(&attempt.delivery, None).await;
    assert_eq!(closed.status, StatusCode::OK);

    let returned = client
        .post_attempt(&attempt.delivery, CANDIDATE, None)
        .await;
    assert_eq!(
        (returned.status, &returned.json()["attempt"]["id"]),
        (StatusCode::OK, &json!(attempt.id)),
        "the candidate's open attempt is returned"
    );
    let item = attempt.item().await;
    assert_eq!(item.status, StatusCode::OK);
    let saved = attempt.save("I1", "save-0001", 0, "ChoiceB").await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
    let submitted = attempt.submit("I1", 1).await;
    assert_eq!(submitted.status, StatusCode::OK, "{}", submitted.text());
    let ended = attempt.end().await;
    assert_eq!(ended.status, StatusCode::OK, "{}", ended.text());
    let result = client
        .get(&format!("/v1/attempts/{}/result", attempt.id))
        .await;
    assert_eq!(
        (result.status, &result.json()["test_outcomes"]["SCORE"]),
        (StatusCode::OK, &json!({ "base": { "float": 1.0 } }))
    );
}

#[tokio::test]
async fn a_start_waits_for_a_closing_in_progress_and_then_finds_the_delivery_closed() {
    let tenant = Tenant::new(&SCOPES).await;
    let (_, delivery) = tenant.client.deliver_planets().await;
    let database = tenant.database();
    let mut closing = database.begin().await.expect("a transaction begins");
    let holder = server_process(&mut closing).await;
    // The API commits a closing at once: only the database holds one open.
    sqlx::query("UPDATE deliveries SET state = 'closed' WHERE delivery_id = $1")
        .bind(
            delivery
                .parse::<DeliveryId>()
                .expect("a delivery identifier")
                .uuid(),
        )
        .execute(&mut *closing)
        .await
        .expect("the delivery is closed, uncommitted");

    let ended = AtomicBool::new(false);
    let (started, waited) = tokio::join!(
        async {
            let started = tenant
                .client
                .post_attempt(&delivery, "candidate-c41d", None)
                .await;
            ended.store(true, Ordering::SeqCst);
            started
        },
        async {
            let waiting = waiting_for(&database, holder, &ended).await;
            closing.commit().await.expect("the closing commits");
            waiting
        },
    );
    assert!(waited.is_some(), "the start waits for the closing");
    assert_eq!(
        (started.status, started.code()),
        (StatusCode::CONFLICT, json!("delivery_closed"))
    );
    assert_eq!(
        attempts(&tenant, &delivery).await,
        json!([]),
        "no attempt is stored"
    );
}

#[tokio::test]
async fn a_closing_waits_for_a_start_in_progress_and_then_closes_the_delivery() {
    let tenant = Tenant::new(&SCOPES).await;
    let (_, delivery) = tenant.client.deliver_planets().await;
    let database = tenant.database();
    // An uncommitted attempt of the candidate holds back the start's insert
    // of its own, once the start has read the delivery open.
    let mut blocking = database.begin().await.expect("a transaction begins");
    let holder = server_process(&mut blocking).await;
    sqlx::query(
        "INSERT INTO attempts
             (tenant_id, attempt_id, delivery_id, candidate, preview, state, position_change,
              awaiting_stage, test_session, timers, pinned_rescoring, scored_rescoring,
              breaks_granted)
         VALUES ($1, gen_random_uuid(), $2, $3, false, 'in_progress', 'started', false, '{}', '{}', 0,
                 0, false)",
    )
    .bind(
        tenant
            .client
            .tenant()
            .parse::<TenantId>()
            .expect("a tenant identifier")
            .uuid(),
    )
    .bind(
        delivery
            .parse::<DeliveryId>()
            .expect("a delivery identifier")
            .uuid(),
    )
    .bind(CANDIDATE)
    .execute(&mut *blocking)
    .await
    .expect("an attempt of the candidate is stored, uncommitted");

    let start_ended = AtomicBool::new(false);
    let close_ended = AtomicBool::new(false);
    let (started, (closed, close_waited)) = tokio::join!(
        async {
            let started = tenant.client.post_attempt(&delivery, CANDIDATE, None).await;
            start_ended.store(true, Ordering::SeqCst);
            started
        },
        async {
            let start = waiting_for(&database, holder, &start_ended)
                .await
                .expect("the start waits for the uncommitted attempt");
            tokio::join!(
                async {
                    let closed = tenant.client.close_delivery(&delivery, None).await;
                    close_ended.store(true, Ordering::SeqCst);
                    closed
                },
                async {
                    let waiting = waiting_for(&database, start, &close_ended).await;
                    blocking
                        .rollback()
                        .await
                        .expect("the attempt is rolled back");
                    waiting
                },
            )
        },
    );
    assert!(close_waited.is_some(), "the closing waits for the start");
    assert_eq!(started.status, StatusCode::CREATED, "{}", started.text());
    assert_eq!(
        (closed.status, &closed.json()["state"]),
        (StatusCode::OK, &json!("closed"))
    );
}

#[tokio::test]
async fn closing_records_one_event_however_often_it_is_repeated() {
    let tenant = Tenant::new(&["content:write", "deliveries:write", "events:read"]).await;
    let (_, delivery) = tenant.client.deliver_planets().await;
    let first = tenant
        .client
        .close_delivery(&delivery, Some("close-planets"))
        .await;
    assert_eq!(first.status, StatusCode::OK);
    for key in [Some("close-planets"), None] {
        let repeated = tenant.client.close_delivery(&delivery, key).await;
        assert_eq!(
            (repeated.status, repeated.json()),
            (StatusCode::OK, first.json()),
            "{key:?}"
        );
    }
    // A change after the repeats records an event, which becomes visible
    // after any the repeats would have recorded.
    let retitled = tenant
        .client
        .merge_patch(
            &format!("/v1/deliveries/{delivery}"),
            &json!({ "title": "Planets, closed" }),
        )
        .await;
    assert_eq!(retitled.status, StatusCode::OK);
    assert_eq!(
        logged(&tenant, "delivery.closed,delivery.updated", 2).await,
        [
            (json!("delivery.closed"), json!({ "state": "closed" })),
            (
                json!("delivery.updated"),
                json!({ "title": "Planets, closed", "review_policy": "none" })
            ),
        ]
    );
}
