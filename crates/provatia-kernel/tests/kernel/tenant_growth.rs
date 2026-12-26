//! What a small tenant's requests read of the database beside a large
//! tenant, the only one the server's statistics know: PostgreSQL then
//! expects every row to be the small tenant's, and an index that leads with
//! no tenant to find them as well as one that does.

use reqwest::StatusCode;
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgPool};

use crate::support::documents::item;
use crate::support::operations::EVERY_SCOPE;
use crate::support::{
    CANDIDATE, CandidateAttempt, Tenant, TenantClient, attempt_uuid, intervene, kernel_month,
    rows_passed_over,
};

/// The rows of each kind that the large tenant holds.
const ROWS: i32 = 3_000;

/// How often the small tenant does its work: PostgreSQL plans a statement
/// with its parameters five times, and may keep one plan without them from
/// then on (PREPARE, "Notes").
const TIMES: usize = 7;

/// Gives the tenant of the completed attempt `attempt`, the only one,
/// [`ROWS`] copies of an item, of its delivery, and of the attempt, and as
/// many idempotency keys, candidate session tokens, events, items that its
/// test pins, and sections and stimuli that it pins, which the API would
/// take longer than a test may to make.
async fn enlarge(database: &PgPool, attempt: &str) {
    for insertion in [
        "INSERT INTO content_objects SELECT copy.* FROM content_objects AS copied
         CROSS JOIN generate_series(1, $2) AS number CROSS JOIN LATERAL jsonb_populate_record(copied,
             jsonb_build_object('content_id', gen_random_uuid(), 'qti_identifier', 'copy-' || number)) AS copy
         WHERE $1::uuid IS NOT NULL
           AND copied.content_id = (SELECT content_id FROM content_objects WHERE kind = 'item' LIMIT 1)",
        "INSERT INTO content_objects (tenant_id, content_id, kind, qti_identifier, title)
         SELECT tenant_id, gen_random_uuid(), CASE number % 2 WHEN 0 THEN 'section' ELSE 'stimulus' END,
                'copy-' || number, title
         FROM content_objects CROSS JOIN generate_series(1, $2) AS number
         WHERE $1::uuid IS NOT NULL AND kind = 'test'",
        "INSERT INTO content_versions
             (tenant_id, content_id, version, root_id, path, title, document, memory, text_bytes,
              external_scored, companion_materials, imported)
         SELECT object.tenant_id, object.content_id, 1, version.root_id,
                'copies/' || object.qti_identifier, object.title, version.document, version.memory,
                version.text_bytes, '{}', '{}', false
         FROM content_objects AS object
         CROSS JOIN (SELECT * FROM content_versions WHERE path LIKE 'items/%' LIMIT 1) AS version
         WHERE object.qti_identifier LIKE 'copy-%' AND $1::uuid IS NOT NULL AND $2 > 0",
        "INSERT INTO test_version_items
         SELECT copied.tenant_id, copied.test_id, copied.test_version, 'copy-' || number,
                copied.item_id, copied.item_version, copied.path
         FROM (SELECT * FROM test_version_items LIMIT 1) AS copied
         CROSS JOIN generate_series(1, $2) AS number WHERE $1::uuid IS NOT NULL",
        "INSERT INTO test_version_documents
         SELECT object.tenant_id, test.content_id, 1, object.content_id, 1,
                object.kind || '/' || object.qti_identifier
         FROM content_objects AS object
         CROSS JOIN (SELECT content_id FROM content_objects WHERE kind = 'test') AS test
         WHERE object.qti_identifier LIKE 'copy-%' AND object.kind <> 'item'
           AND $1::uuid IS NOT NULL AND $2 > 0",
        "INSERT INTO deliveries SELECT copy.* FROM deliveries AS copied
         CROSS JOIN generate_series(1, $2) AS number CROSS JOIN LATERAL jsonb_populate_record(copied,
             jsonb_build_object('delivery_id', gen_random_uuid(), 'title', 'copy-' || number)) AS copy
         WHERE $1::uuid IS NOT NULL",
        "INSERT INTO idempotency_keys (tenant_id, key, request_hash, resource_id, created_at)
         SELECT tenant_id, 'copy-' || number, '\\x00', attempt_id, now()
         FROM attempts CROSS JOIN generate_series(1, $2) AS number WHERE attempt_id = $1",
        "INSERT INTO candidate_session_tokens
         SELECT tenant_id, sha256(number::text::bytea), attempt_id, now() + interval '1 hour'
         FROM attempts CROSS JOIN generate_series(1, $2) AS number WHERE attempt_id = $1",
        "INSERT INTO events (tenant_id, type, actor, resource_type, resource_id, state, preview)
         SELECT tenant_id, 'delivery.removed', 'kernel', 'delivery', attempt_id, '{}', false
         FROM attempts CROSS JOIN generate_series(1, $2) AS number WHERE attempt_id = $1",
        "CREATE TABLE copies AS
         SELECT jsonb_build_object('attempt_id', gen_random_uuid(), 'result_id', gen_random_uuid(),
                                   'candidate', 'copy-' || number) AS members
         FROM generate_series(1, $2) AS number WHERE $1::uuid IS NOT NULL",
    ] {
        sqlx::query(insertion)
            .bind(attempt_uuid(attempt))
            .bind(ROWS)
            .execute(database)
            .await
            .unwrap_or_else(|error| panic!("{insertion}: {error}"));
    }
    let mut transaction = database.begin().await.expect("the transaction opens");
    // The first table copied is the one whose rows the others name.
    for (table, named) in [
        ("attempts", "attempt_id"),
        ("attempt_plans", "attempt_id"),
        ("item_sessions", "attempt_id"),
        ("attempt_trail", "attempt_id"),
        ("results", "attempt_id"),
        ("result_revisions", "result_id"),
    ] {
        sqlx::query(AssertSqlSafe(format!(
            "INSERT INTO {table} SELECT copy.* FROM {table} AS copied CROSS JOIN copies
             CROSS JOIN LATERAL jsonb_populate_record(copied, copies.members) AS copy
             WHERE copied.{named} NOT IN (SELECT (members->>'{named}')::uuid FROM copies)"
        )))
        .execute(&mut *transaction)
        .await
        .unwrap_or_else(|error| panic!("the rows of {table} are copied: {error}"));
    }
    transaction
        .commit()
        .await
        .expect("the copies are committed");
    for statement in ["DROP TABLE copies", "ANALYZE"] {
        sqlx::query(statement)
            .execute(database)
            .await
            .unwrap_or_else(|error| panic!("{statement}: {error}"));
    }
}

/// Reads each path of `paths`, which the tenant of `client` may.
async fn read_each(client: &TenantClient, paths: &[String]) {
    for path in paths {
        let read = client.get(path).await;
        assert_eq!(read.status, StatusCode::OK, "{path}: {}", read.text());
    }
}

/// Creates, changes, lists, places, exports, and deletes content of `root`,
/// the root of an imported planets test.
async fn author(client: &TenantClient, root: &str) {
    let path = "items/new.xml";
    let created = client
        .create_content(root, path, &item("new", "New", None), None)
        .await;
    let new = created.created_id();
    let filed = client
        .merge_patch(&format!("/v1/content/{new}"), &json!({ "topic": "Ratios" }))
        .await;
    assert_eq!(filed.status, StatusCode::OK, "{}", filed.text());
    let stored = client
        .create_version(&new, root, path, &item("new", "Newer", None), None)
        .await;
    assert_eq!(stored.status, StatusCode::CREATED, "{}", stored.text());
    read_each(
        client,
        &[
            "/v1/content".to_owned(),
            "/v1/content?kind=item&title=new".to_owned(),
            "/v1/content?qti_identifier=new".to_owned(),
            "/v1/content?topic=ratios&interactions=qti-choice-interaction&order=newest_first"
                .to_owned(),
            "/v1/topics".to_owned(),
            format!("/v1/content/{new}"),
            format!("/v1/content/{new}/references"),
            format!("/v1/roots/{root}/file?path=items/new.xml"),
        ],
    )
    .await;
    let placed = client
        .post_json("/v1/roots", &json!({ "items": [{ "item": new }] }), None)
        .await;
    assert_eq!(placed.status, StatusCode::CREATED, "{}", placed.text());
    let deleted = client.delete(&format!("/v1/content/{new}")).await;
    assert_eq!(deleted.status, StatusCode::NO_CONTENT, "{}", deleted.text());
}

/// Takes an attempt of `delivery` as a candidate does from its start to its
/// review, and returns its identifier.
async fn take(client: &TenantClient, delivery: &str) -> String {
    let attempt = CandidateAttempt::start_through(client, delivery, CANDIDATE).await;
    attempt.view().await;
    for response in [
        attempt.save("I1", "save-1", 0, "ChoiceB").await,
        attempt.submit("I1", 1).await,
        attempt.move_from("I1", "next").await,
        attempt.end().await,
    ] {
        assert_eq!(response.status, StatusCode::OK, "{}", response.text());
    }
    attempt.follow(None, 0).await;
    attempt.review().await;
    attempt.id
}

/// The work of the tenant of `client`: content imported and changed, a
/// delivery taken by two candidates, observed, rescored, and deleted, the
/// data of one candidate erased, and the test deleted.
async fn work(client: &TenantClient) {
    let (import, delivery) = client.deliver_planets().await;
    let named = |value: &Value| value.as_str().expect("an identifier").to_owned();
    let root = named(&import["root"]);
    let (test, scored) = (
        named(&import["tests"][0]["id"]),
        named(&import["items"][0]["id"]),
    );
    author(client, &root).await;
    let attempt = take(client, &delivery).await;
    let second = CandidateAttempt::start_through(client, &delivery, "candidate-second").await;
    for action in ["suspension", "resumption", "termination"] {
        let acted = intervene(client, &second.id, action, None).await;
        assert_eq!(acted.status, StatusCode::OK, "{}", acted.text());
    }
    let of_delivery = format!("/v1/deliveries/{delivery}");
    read_each(
        client,
        &[
            format!("/v1/content/{test}/versions/1/description"),
            "/v1/deliveries?state=open".to_owned(),
            format!("/v1/deliveries?test={test}"),
            of_delivery.clone(),
            format!("{of_delivery}/attempts"),
            format!("{of_delivery}/attempts?candidate={CANDIDATE}&state=completed"),
            format!("{of_delivery}/results"),
            format!("{of_delivery}/results?candidate={CANDIDATE}&status=final"),
            format!("{of_delivery}/results?attempts={attempt}"),
            format!("/v1/attempts/{attempt}"),
            format!("/v1/attempts/{attempt}/trail"),
            format!("/v1/attempts/{attempt}/result"),
            "/v1/events".to_owned(),
            "/v1/events?types=attempt.completed".to_owned(),
        ],
    )
    .await;
    let document = provatia_service_testing::content::file("items/item-1.xml");
    let version = client
        .create_version(
            &scored,
            &root,
            "items/item-1.xml",
            &String::from_utf8(document).expect("the item is text"),
            None,
        )
        .await;
    assert_eq!(version.status, StatusCode::CREATED, "{}", version.text());
    let rescoring = json!({ "item": scored, "version": 2 });
    let erasure = json!({ "candidate": "candidate-second" });
    for (path, body) in [
        (format!("{of_delivery}/rescoring"), &rescoring),
        ("/v1/erasures".to_owned(), &erasure),
    ] {
        let accepted = client.post_json(&path, body, None).await;
        assert_eq!(accepted.status, StatusCode::ACCEPTED, "{}", accepted.text());
    }
    assert_eq!(
        client.delete(&of_delivery).await.status,
        StatusCode::ACCEPTED
    );
    let removed = |events: &[Value]| {
        events
            .iter()
            .any(|event| event["resource"]["id"] == delivery)
    };
    assert!(
        removed(&client.events("delivery.removed", removed).await),
        "the delivery is removed"
    );
    let deleted = client.delete(&format!("/v1/content/{test}")).await;
    assert_eq!(deleted.status, StatusCode::NO_CONTENT, "{}", deleted.text());
}

/// kernel/performance#Small tenant beside a large one
///
/// The operator reads the use of the small tenant too.
#[tokio::test]
async fn a_small_tenants_requests_read_no_row_of_a_large_tenant() {
    let tenant = Tenant::logging_plans(&EVERY_SCOPE).await;
    let large = tenant.other_tenant(&EVERY_SCOPE).await;
    let (_, delivery) = large.deliver_planets().await;
    let attempt = take(&large, &delivery).await;
    enlarge(&tenant.database(), &attempt).await;
    let operator = tenant.operator().await;
    let month = kernel_month(&tenant.database()).await;
    let usage = format!("/v1/tenants/{}/usage?month={month}", tenant.client.tenant());
    let ((), statements) = tenant
        .statements_of(async {
            for _ in 0..TIMES {
                Box::pin(work(&tenant.client)).await;
                let read = operator.get(&usage).await;
                assert_eq!(read.status, StatusCode::OK, "{}", read.text());
            }
        })
        .await;
    let passed = rows_passed_over(&statements, ROWS / 2);
    assert!(passed.is_empty(), "{}", passed.join("\n\n"));
}
