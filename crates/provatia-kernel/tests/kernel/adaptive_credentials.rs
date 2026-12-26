//! The credentials of a delivery's CAT engines, given anew.

use provatia_test_cat_engine::{CLIENT_SECRET, Operation, TestCatEngine};
use reqwest::StatusCode;
use serde_json::{Value, json};
use time::OffsetDateTime;

use crate::deliveries::members_named;
use crate::support::adaptive::{
    CAT_ENGINE_VARIABLES, adaptive_attempt_of, adaptive_delivery, adaptive_section,
    adaptive_tenant, answer_and_move, engine_credentials, presented,
};
use crate::support::{CandidateAttempt, SCOPES, Tenant, attempt_uuid, poll};

/// Has the call that `attempt` waits for wait another hour, once it has
/// failed.
async fn put_off(attempt: &CandidateAttempt) {
    let database = attempt.tenant.database();
    let put_off = poll(
        async || {
            sqlx::query(
                "UPDATE cat_engine_calls SET due_at = $2
                 WHERE attempt_id = $1 AND failures > 0 AND claimed_until IS NULL",
            )
            .bind(attempt_uuid(&attempt.id))
            .bind(OffsetDateTime::now_utc() + time::Duration::HOUR)
            .execute(&database)
            .await
            .expect("the call is put off")
            .rows_affected()
        },
        |calls| *calls == 1,
    )
    .await;
    assert_eq!(put_off, 1, "the call has failed");
}

/// The sealed credentials that the one delivery of `attempt` holds.
async fn sealed(attempt: &CandidateAttempt) -> Vec<u8> {
    sqlx::query_scalar("SELECT credentials FROM delivery_cat_engines")
        .fetch_one(&attempt.tenant.database())
        .await
        .expect("the credentials are read")
}

/// kernel/adaptive-delivery#Secret replaced during an attempt
/// kernel/adaptive-delivery#Credentials anew that grant no access token
#[tokio::test]
async fn an_attempt_that_waits_goes_on_once_its_delivery_has_the_new_secret_of_the_engine() {
    let engine = TestCatEngine::start().await;
    let sections = [adaptive_section("S1", engine.url().as_str(), &["Q1", "Q2"])];
    let scopes = [SCOPES.as_slice(), &["events:read"]].concat();
    let tenant = Tenant::with_variables(&scopes, &CAT_ENGINE_VARIABLES).await;
    let attempt = adaptive_attempt_of(tenant, &[&engine], &sections, None).await;
    assert_eq!(presented(&attempt, None).await["position"], "Q1");
    let client = &attempt.tenant.client;
    let closed = client.close_delivery(&attempt.delivery, None).await;
    assert_eq!(closed.status, StatusCode::OK, "{}", closed.text());
    let new_secret = "the-secret-of-this-term";
    engine.set_client_secret(new_secret);
    engine.forget_access_tokens();
    answer_and_move(&attempt, "Q1").await;
    put_off(&attempt).await;

    let path = format!("/v1/deliveries/{}", attempt.delivery);
    let with_secret = |secret: &str| {
        let mut credentials = engine_credentials(engine.url().as_str(), &engine);
        credentials["client_secret"] = json!(secret);
        json!({ "cat_engine_credentials": [credentials] })
    };
    let earlier = sealed(&attempt).await;
    let refused = client.merge_patch(&path, &with_secret(CLIENT_SECRET)).await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::BAD_GATEWAY, json!("cat_engine_failed"))
    );
    let detail = refused.json()["detail"].to_string();
    assert!(
        detail.contains("the token endpoint of the CAT engine"),
        "{detail}"
    );
    assert_eq!(sealed(&attempt).await, earlier);

    let changed = client.merge_patch(&path, &with_secret(new_secret)).await;
    assert_eq!(changed.status, StatusCode::OK, "{}", changed.text());
    assert_eq!(presented(&attempt, Some("Q1")).await["position"], "Q2");
    let events = client
        .events("delivery.updated", |events| events.len() == 1)
        .await;
    assert_eq!(events.len(), 1);
    for answered in [changed.text(), &json!(events).to_string()] {
        assert!(!answered.contains(new_secret), "{answered}");
    }
}

/// kernel/adaptive-delivery#Credentials anew for one engine of two
#[tokio::test]
async fn credentials_anew_are_refused_but_for_each_engine_of_the_delivery_and_no_other() {
    let (first, second) = (TestCatEngine::start().await, TestCatEngine::start().await);
    let sections = [
        adaptive_section("S1", first.url().as_str(), &["Q1", "Q2"]),
        adaptive_section("S2", second.url().as_str(), &["R1", "R2"]),
    ];
    let tenant = adaptive_tenant().await;
    let delivery = adaptive_delivery(&tenant.client, &[&first, &second], &sections).await;
    let tokens = || first.received_for(Operation::Token).len();
    let granted = tokens();
    let given = async |engines: &[(&str, &TestCatEngine)]| {
        let credentials: Vec<Value> = engines
            .iter()
            .map(|(reference, engine)| engine_credentials(reference, engine))
            .collect();
        tenant
            .client
            .merge_patch(
                &format!("/v1/deliveries/{delivery}"),
                &json!({ "cat_engine_credentials": credentials }),
            )
            .await
    };

    let of_first = (first.url().as_str(), &first);
    let lacking = given(&[of_first]).await;
    assert_eq!(
        members_named(&lacking),
        [json!("/cat_engine_credentials")],
        "{}",
        lacking.text()
    );
    assert!(
        lacking.text().contains(second.url().as_str()),
        "{}",
        lacking.text()
    );
    let of_second = (second.url().as_str(), &second);
    let another = given(&[of_first, of_second, ("https://engine.example/", &first)]).await;
    assert_eq!(
        members_named(&another),
        [json!("/cat_engine_credentials/2/engine")]
    );
    assert_eq!(tokens(), granted, "no token endpoint was asked");
}

/// kernel/adaptive-delivery#Credentials anew from two clients at once
#[tokio::test]
async fn of_two_clients_that_give_credentials_anew_on_the_same_tag_one_is_refused() {
    let engine = TestCatEngine::start().await;
    let sections = [adaptive_section("S1", engine.url().as_str(), &["Q1", "Q2"])];
    let scopes = [SCOPES.as_slice(), &["deliveries:read", "events:read"]].concat();
    let tenant = Tenant::with_variables(&scopes, &CAT_ENGINE_VARIABLES).await;
    let client = &tenant.client;
    let delivery = adaptive_delivery(client, &[&engine], &sections).await;
    let path = format!("/v1/deliveries/{delivery}");
    let read = client.get(&path).await;
    assert_eq!(read.status, StatusCode::OK, "{}", read.text());
    let read = read.header("etag").to_owned();
    let given = json!({
        "cat_engine_credentials": [engine_credentials(engine.url().as_str(), &engine)]
    });
    let give = || client.merge_patch_tagged(&path, Some(&read), &given);
    let asked = engine.received_for(Operation::Token).len();

    engine.hold(Operation::Token);
    let (first, second, ()) = tokio::join!(give(), give(), async {
        // Each has found the tag it names, and waits for the token endpoint.
        let received = engine.received_until(Operation::Token, asked + 2).await;
        assert_eq!(received.len(), asked + 2);
        engine.release(Operation::Token);
        engine.release(Operation::Token);
    });

    let (stored, refused) = if first.status == StatusCode::OK {
        (first, second)
    } else {
        (second, first)
    };
    assert_eq!(stored.status, StatusCode::OK, "{}", stored.text());
    assert_eq!(
        (refused.status, refused.code()),
        (
            StatusCode::PRECONDITION_FAILED,
            json!("precondition_failed")
        )
    );
    let events = client
        .events("delivery.updated", |events| !events.is_empty())
        .await;
    assert_eq!(events.len(), 1, "one change is recorded");
    let tag = client.get(&path).await.header("etag").to_owned();
    assert_eq!(stored.header("etag"), tag);
    assert_ne!(tag, read);
}

/// Credentials given anew find the calls that failed through an index, however
/// many the tenant's other deliveries have queued.
#[tokio::test]
async fn credentials_anew_find_the_calls_of_their_delivery_through_an_index() {
    let engine = TestCatEngine::start().await;
    let sections = [adaptive_section("S1", engine.url().as_str(), &["Q1", "Q2"])];
    let tenant = adaptive_tenant().await;
    let delivery = adaptive_delivery(&tenant.client, &[&engine], &sections).await;
    let database = tenant.database();
    // Only the attempts of thousands of candidates would queue them.
    sqlx::raw_sql(
        "INSERT INTO cat_engine_calls (tenant_id, call_id, operation, delivery_id, engine,
                                       credentials, engine_section, due_at)
         SELECT tenant_id, gen_random_uuid(), 'end_section', gen_random_uuid(), engine,
                credentials, 'section', now() + interval '1 hour'
         FROM delivery_cat_engines, generate_series(1, 2000);
         ANALYZE cat_engine_calls",
    )
    .execute(&database)
    .await
    .expect("the calls are queued");

    let path = format!("/v1/deliveries/{delivery}");
    let given = json!({
        "cat_engine_credentials": [engine_credentials(engine.url().as_str(), &engine)]
    });
    // A connection of the kernel may report what it scanned only with a later
    // transaction, so the credentials are given until one has.
    let scans = poll(
        async || -> i64 {
            let changed = tenant.client.merge_patch(&path, &given).await;
            assert_eq!(changed.status, StatusCode::OK, "{}", changed.text());
            sqlx::query_scalar(
                "SELECT coalesce(max(idx_scan), 0) FROM pg_stat_user_indexes
                 WHERE indexrelname = 'cat_engine_calls_delivery'",
            )
            .fetch_one(&database)
            .await
            .expect("the scans of the index are counted")
        },
        |scans| *scans > 0,
    )
    .await;
    assert!(scans > 0, "no request has used the index");
}
