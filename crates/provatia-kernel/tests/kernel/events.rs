//! The event log: ordered retrieval, contents, and waiting.

use std::collections::HashSet;
use std::iter;
use std::pin::pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use aws_lc_rs::cipher::{AES_256, DecryptingKey, DecryptionContext, UnboundCipherKey};
use provatia_kernel::configuration::DatabaseName;
use provatia_kernel::expiry;
use provatia_kernel::id::TenantId;
use provatia_service_testing::{LoggedStatement, wait_for_locks};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use sqlx::PgConnection;
use tokio::task::JoinSet;
use uuid::Uuid;

use crate::support::endpoints::call_every_endpoint;
use crate::support::operations::EVERY_SCOPE;
use crate::support::scanned::{
    SCANNED_CANDIDATE, SENT, answer_with_sensitive_data, register_parts,
};
use crate::support::sensitive::disclosed;
use crate::support::{
    CANDIDATE, CandidateAttempt, Installation, POLL_DEADLINE, Tenant, TenantClient, WAIT_SECONDS,
    attempt_uuid, float, lock_table, poll,
};

/// The scopes of the tenant of [`attempt`].
const SCOPES: [&str; 5] = [
    "content:write",
    "deliveries:write",
    "attempts:write",
    "events:read",
    "results:read",
];

/// The number of event types `specs/kernel/events` "Event types" lists.
const EVENT_TYPES: usize = 17;

/// The wait, in seconds, of the scenarios of `specs/kernel/events` "Waiting
/// for events".
const SCENARIO_WAIT: u64 = 30;

/// An attempt of the planets test, started by a tenant that may also read
/// events.
async fn attempt() -> CandidateAttempt {
    CandidateAttempt::start_with(Tenant::new(&SCOPES).await).await
}

/// The events of `page`.
fn data(page: &Value) -> &[Value] {
    page["data"].as_array().expect("a read has data")
}

/// The events after `after`, waiting up to `wait` seconds.
async fn read(client: &TenantClient, after: Option<&str>, wait: u64) -> Value {
    let mut query = vec![("wait", wait.to_string())];
    query.extend(after.map(|after| ("after", after.to_owned())));
    let response = client
        .send(client.request(Method::GET, "/v1/events").query(&query))
        .await;
    assert_eq!(response.status, StatusCode::OK);
    response.json()
}

/// The first `count` events after `after`, following the log as its
/// events become visible, for at most [`POLL_DEADLINE`].
async fn read_events(client: &TenantClient, after: Option<&str>, count: usize) -> Value {
    let mut events: Vec<Value> = Vec::new();
    let mut position = after.map(str::to_owned);
    let deadline = Instant::now() + POLL_DEADLINE;
    while events.len() < count && Instant::now() < deadline {
        let page = read(client, position.as_deref(), 1).await;
        events.extend(data(&page).iter().cloned());
        position = page["position"].as_str().map(str::to_owned);
    }
    json!({ "data": events, "position": position })
}

/// The position of the latest of the first `count` events.
async fn latest_position(client: &TenantClient, count: usize) -> String {
    read_events(client, None, count).await["position"]
        .as_str()
        .expect("the log has a position")
        .to_owned()
}

/// The page of at most `limit` events after `after`, read again until it
/// holds `count` events or [`POLL_DEADLINE`] passes.
async fn read_page(client: &TenantClient, after: Option<&str>, limit: u8, count: usize) -> Value {
    let mut query = vec![("limit", limit.to_string())];
    query.extend(after.map(|after| ("after", after.to_owned())));
    poll(
        async || {
            let response = client
                .send(client.request(Method::GET, "/v1/events").query(&query))
                .await;
            assert_eq!(response.status, StatusCode::OK);
            response.json()
        },
        |page: &Value| data(page).len() == count,
    )
    .await
}

/// Creates an item with the QTI identifier `identifier` at
/// `<identifier>.xml` of `root`, which records one event, and returns its
/// identifier.
async fn create_item(client: &TenantClient, root: &str, identifier: &str) -> String {
    let document = String::from_utf8(provatia_service_testing::content::file("items/item-1.xml"))
        .expect("the item is UTF-8")
        .replace("red-planet", identifier);
    let response = client
        .send(
            client
                .request(Method::POST, "/v1/items")
                .query(&[("root", root), ("path", &format!("{identifier}.xml"))])
                .header("content-type", "application/xml")
                .body(document),
        )
        .await;
    assert_eq!(response.status, StatusCode::CREATED);
    response.json()["id"]
        .as_str()
        .expect("an item has an identifier")
        .to_owned()
}

/// Records, through `client`, an event of every type, the candidate of the
/// attempt answering with a response, a comment, a file, and a PNP document
/// nothing else holds: the attempt is suspended, resumed, and terminated,
/// its score supplied and corrected, its delivery updated, rescored,
/// closed, and deleted, its candidate erased, and another item deleted.
async fn record_every_event_type(client: &TenantClient) {
    let (attempt, _) = answer_with_sensitive_data(client).await;
    let path = format!("/v1/attempts/{}", attempt.id);
    for action in ["suspension", "resumption", "termination"] {
        let acted = client
            .send(client.request(Method::POST, &format!("{path}/{action}")))
            .await;
        assert_eq!(acted.status, StatusCode::OK, "{action}: {}", acted.text());
    }
    for value in [3.0, 4.0] {
        let scored = client
            .post_json(
                &format!("{path}/result/scores"),
                &json!({
                    "scorer": "rater-12",
                    "scores": [{ "key": "I1", "outcome": "SCORE", "value": float(value) }]
                }),
                None,
            )
            .await;
        assert_eq!(scored.status, StatusCode::OK, "{}", scored.text());
    }

    let delivery = client.get(&path).await.json()["delivery"]
        .as_str()
        .expect("the attempt names its delivery")
        .to_owned();
    let delivery_path = format!("/v1/deliveries/{delivery}");
    let updated = client
        .merge_patch(&delivery_path, &json!({ "title": "Planets, resit" }))
        .await;
    assert_eq!(updated.status, StatusCode::OK, "{}", updated.text());
    let test = client.get(&delivery_path).await.json()["test"]
        .as_str()
        .map(|test| format!("/v1/tests/{test}"))
        .expect("the delivery names its test");
    let test = client.get(&test).await.json();
    let item = test["items"][0]["item"]
        .as_str()
        .expect("the test pins an item");
    let delivered = client.get(&format!("/v1/items/{item}/versions/1")).await;
    let revised = client
        .post_document(
            &format!("/v1/items/{item}/versions"),
            test["root"].as_str().expect("the test has a root"),
            "items/scan.xml",
            delivered.text(),
            None,
        )
        .await;
    assert_eq!(revised.status, StatusCode::CREATED, "{}", revised.text());
    let rescored = client
        .post_json(
            &format!("{delivery_path}/rescoring"),
            &json!({ "item": item, "version": 2 }),
            None,
        )
        .await;
    assert_eq!(rescored.status, StatusCode::ACCEPTED, "{}", rescored.text());
    client
        .events("delivery.rescored", |events| events.len() == 1)
        .await;

    assert_eq!(
        client.close_delivery(&delivery, None).await.status,
        StatusCode::OK
    );
    let erased = client
        .post_json(
            "/v1/erasures",
            &json!({ "candidate": SCANNED_CANDIDATE }),
            None,
        )
        .await;
    assert_eq!(erased.status, StatusCode::ACCEPTED, "{}", erased.text());
    let deleted = client
        .send(client.request(Method::DELETE, &delivery_path))
        .await;
    assert_eq!(deleted.status, StatusCode::ACCEPTED, "{}", deleted.text());
    let unused = create_item(client, &client.create_root().await, "unused").await;
    let deleted = client
        .send(client.request(Method::DELETE, &format!("/v1/items/{unused}")))
        .await;
    assert_eq!(deleted.status, StatusCode::NO_CONTENT, "{}", deleted.text());
}

/// The 128 bits of `position`, which is 26 digits of Crockford's base32
/// alphabet in lower case, as an identifier is.
fn position_bits(position: &Value) -> u128 {
    position
        .as_str()
        .expect("an event has a position")
        .bytes()
        .fold(0, |bits, digit| {
            let value = b"0123456789abcdefghjkmnpqrstvwxyz"
                .iter()
                .position(|&candidate| candidate == digit)
                .expect("a position is written in base32");
            bits << 5 | u128::try_from(value).expect("a base32 digit fits in 128 bits")
        })
}

/// The types of the events of `page`.
fn types(page: &Value) -> Vec<&str> {
    data(page)
        .iter()
        .map(|event| event["type"].as_str().expect("an event has a type"))
        .collect()
}

/// Returns once the kernel has read the log after its latest event, with
/// statements logged. A read waits once it has read the log, since it sets
/// up its wait first; the reads before it stopped short of the latest
/// event.
async fn read_after_latest_event(tenant: &Tenant) {
    let latest: i64 = sqlx::query_scalar("SELECT max(sequence) FROM events")
        .fetch_one(&tenant.database())
        .await
        .expect("the latest event is read");
    let parameters = format!("Parameters: $1 = '{latest}',");
    tenant
        .statements_once(|statements| {
            statements.iter().any(|statement| {
                statement.message.contains("WHERE sequence > $1")
                    && statement.detail.starts_with(&parameters)
            })
        })
        .await;
}

/// The channels and payloads that a notification statement of the kernel
/// names, in pairs, from its logged parameters; `None` for another
/// statement.
fn notified(statement: &LoggedStatement) -> Option<Vec<(String, String)>> {
    if !statement.message.contains("pg_notify") {
        return None;
    }
    // A text array is logged as `$<n> = '{<element>,...}'`; channels and
    // UUIDs need no quoting within it.
    let array = |number: u8| {
        let start = format!("${number} = '{{");
        let elements = &statement.detail[statement.detail.find(&start)? + start.len()..];
        let elements = &elements[..elements.find("}'")?];
        Some(elements.split(',').map(str::to_owned).collect::<Vec<_>>())
    };
    Some(iter::zip(array(1)?, array(2)?).collect())
}

/// kernel/events#Reading twice
/// kernel/events#Attempt completes
/// kernel/events#Completion by the candidate
#[tokio::test]
async fn events_are_read_after_a_position_in_the_order_they_were_recorded() {
    let attempt = attempt().await;
    assert_eq!(attempt.end().await.status, StatusCode::OK);
    let client = &attempt.tenant.client;
    let all = read_events(client, None, 9).await;
    assert_eq!(
        types(&all),
        [
            "content.versioned",
            "content.versioned",
            "content.versioned",
            "content.versioned",
            "delivery.created",
            "attempt.started",
            "attempt.completed",
            "result.created",
            "result.finalized",
        ]
    );
    let events = data(&all);
    assert_eq!(
        all["position"],
        events.last().expect("the log has events")["position"]
    );
    let test = &events[..4]
        .iter()
        .find(|event| event["resource"]["type"] == "test")
        .expect("the test gains a version")["resource"]["id"];
    let delivery = json!(attempt.delivery);
    let result = json!({ "attempt": attempt.id, "status": "final", "revision": 1 });
    let states: Vec<&Value> = events.iter().map(|event| &event["state"]).collect();
    assert_eq!(
        states,
        [
            &json!({ "version": 1 }),
            &json!({ "version": 1 }),
            &json!({ "version": 1 }),
            &json!({ "version": 1 }),
            &json!({ "test": test, "test_version": 1, "state": "open" }),
            &json!({ "delivery": delivery, "state": "in_progress" }),
            &json!({ "delivery": delivery, "state": "completed" }),
            &result,
            &result,
        ],
        "each event's state, as the log stores and serves it"
    );

    let delivery_created = events[4]["position"]
        .as_str()
        .expect("an event has a position");
    let later = read_events(client, Some(delivery_created), 4).await;
    assert_eq!(data(&later), &events[5..], "every later event, in order");
    assert_eq!(
        read_events(client, Some(delivery_created), 4).await,
        later,
        "reading twice yields the same events"
    );

    let completed = &events[6];
    assert_eq!(
        (&completed["resource"]["type"], &completed["resource"]["id"]),
        (&json!("attempt"), &json!(attempt.id))
    );
    assert_eq!(
        (&completed["actor"], &completed["state"]["state"]),
        (&json!({ "kind": "candidate" }), &json!("completed"))
    );
    assert_eq!(events[4]["actor"]["kind"], "credential");
}

/// kernel/events#Catching up after downtime
/// kernel/events#Reading from the beginning
#[tokio::test]
async fn a_client_catches_up_in_pages_of_its_limit() {
    let tenant = Tenant::new(&["content:write", "events:read"]).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    create_item(client, &root, "processed").await;
    let processed = read_page(client, None, 100, 1).await;
    let processed = processed["position"]
        .as_str()
        .expect("the log has a position");
    for number in 0..120 {
        create_item(client, &root, &format!("item-{number}")).await;
    }

    let first = read_page(client, Some(processed), 100, 100).await;
    assert_eq!(first["position"], data(&first)[99]["position"]);
    let first_position = first["position"].as_str().expect("a position");
    let second = read_page(client, Some(first_position), 100, 20).await;
    let read: Vec<&Value> = data(&first).iter().chain(data(&second)).collect();
    assert!(
        read.iter()
            .all(|event| event["type"] == "content.versioned")
    );
    let items: HashSet<&Value> = read.iter().map(|event| &event["resource"]["id"]).collect();
    assert_eq!(items.len(), 120, "the 120 events, none twice");

    let beginning = read_page(client, None, 10, 10).await;
    assert_eq!(data(&beginning)[1..], data(&first)[..9]);
}

#[tokio::test]
async fn a_read_filtered_by_type_returns_the_events_of_those_types_alone() {
    let attempt = attempt().await;
    assert_eq!(attempt.end().await.status, StatusCode::OK);
    let client = &attempt.tenant.client;
    let filtered = client
        .events("attempt.completed,delivery.created", |events| {
            events.len() == 2
        })
        .await;
    let filtered = json!({ "data": filtered });
    assert_eq!(types(&filtered), ["delivery.created", "attempt.completed"]);

    let delivery_created = data(&filtered)[0]["position"]
        .as_str()
        .expect("an event has a position");
    assert_eq!(
        types(&read_events(client, Some(delivery_created), 4).await),
        [
            "attempt.started",
            "attempt.completed",
            "result.created",
            "result.finalized"
        ],
        "a position read with one filter serves a read without it"
    );

    let refused = client
        .send(
            client
                .request(Method::GET, "/v1/events")
                .query(&[("types", "attempt.completed,attempt.paused,item.created")]),
        )
        .await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_request"))
    );
    assert_eq!(refused.json()["errors"][0]["field"], "types");
}

/// kernel/events#Filtered read past other events
#[tokio::test]
async fn a_filtered_read_answers_with_the_position_of_the_last_event_it_examined() {
    let attempt = attempt().await;
    let client = &attempt.tenant.client;
    let latest = latest_position(client, 6).await;
    let root = client.create_root().await;
    for number in 0..5 {
        create_item(client, &root, &format!("other-{number}")).await;
    }
    read_events(client, Some(&latest), 5).await;
    let query = [("after", latest.as_str()), ("types", "attempt.completed")];
    let response = client
        .send(client.request(Method::GET, "/v1/events").query(&query))
        .await;
    assert_eq!(response.status, StatusCode::OK);
    let filtered = response.json();
    assert_eq!(data(&filtered), [] as [Value; 0]);
    let past = filtered["position"]
        .as_str()
        .expect("a read has a position");
    assert_ne!(past, latest, "the read examined the five events");
    assert_eq!(
        data(&read(client, Some(past), 0).await),
        [] as [Value; 0],
        "no event of every type follows the position"
    );
}

/// kernel/events#Failed operation
#[tokio::test]
async fn a_start_refused_in_a_closed_delivery_records_no_event() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let (_, delivery) = client.deliver_planets().await;
    assert_eq!(
        client.close_delivery(&delivery, None).await.status,
        StatusCode::OK
    );
    let refused = client.post_attempt(&delivery, CANDIDATE, None).await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::CONFLICT, json!("delivery_closed"))
    );
    // An event recorded after the refusal becomes visible only after any
    // event the refused start recorded.
    let root = client.create_root().await;
    create_item(client, &root, "after-refusal").await;
    assert_eq!(
        types(&read_events(client, None, 7).await),
        [
            "content.versioned",
            "content.versioned",
            "content.versioned",
            "content.versioned",
            "delivery.created",
            "delivery.closed",
            "content.versioned",
        ]
    );
}

/// An operation whose transaction fails once its state change and its
/// event are written, at its commit, leaves neither.
#[tokio::test]
async fn a_start_whose_commit_fails_records_neither_the_attempt_nor_its_event() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let (_, delivery) = client.deliver_planets().await;
    let database = tenant.database();
    // A deferred constraint trigger runs at the commit, after every
    // statement of the transaction.
    sqlx::raw_sql(
        "CREATE FUNCTION fail_attempt_started() RETURNS trigger LANGUAGE plpgsql AS $$
         BEGIN
             IF NEW.type = 'attempt.started' THEN
                 RAISE EXCEPTION 'the commit of an attempt.started event fails';
             END IF;
             RETURN NULL;
         END
         $$;
         CREATE CONSTRAINT TRIGGER fail_attempt_started AFTER INSERT ON events
             DEFERRABLE INITIALLY DEFERRED
             FOR EACH ROW EXECUTE FUNCTION fail_attempt_started();",
    )
    .execute(&database)
    .await
    .expect("the trigger is created");
    let failed = client.post_attempt(&delivery, CANDIDATE, None).await;
    assert_eq!(failed.status, StatusCode::INTERNAL_SERVER_ERROR);

    sqlx::raw_sql("DROP TRIGGER fail_attempt_started ON events")
        .execute(&database)
        .await
        .expect("the trigger is dropped");
    let started = client.post_attempt(&delivery, CANDIDATE, None).await;
    assert_eq!(
        started.status,
        StatusCode::CREATED,
        "no attempt was stored, which a start would return"
    );
    let events = read_events(client, None, 6).await;
    assert_eq!(
        types(&events),
        [
            "content.versioned",
            "content.versioned",
            "content.versioned",
            "content.versioned",
            "delivery.created",
            "attempt.started",
        ],
        "the failed start recorded no event"
    );
    assert_eq!(
        data(&events)[5]["resource"]["id"],
        started.json()["attempt"]["id"]
    );
}

/// kernel/events#Another tenant's events between two events
#[tokio::test]
async fn positions_count_nothing_of_another_tenants_events_between_them() {
    let tenant = Tenant::new(&["content:write", "events:read"]).await;
    let client = &tenant.client;
    let other = tenant.other_tenant(&["content:write"]).await;
    let (root, other_root) = (client.create_root().await, other.create_root().await);
    create_item(client, &root, "before").await;
    for number in 0..5 {
        create_item(&other, &other_root, &format!("other-{number}")).await;
    }
    create_item(client, &root, "after").await;

    let events = read_events(client, None, 2).await;
    let positions: Vec<u128> = data(&events)
        .iter()
        .map(|event| position_bits(&event["position"]))
        .collect();
    let stored: Vec<i64> = sqlx::query_scalar("SELECT sequence FROM events ORDER BY sequence")
        .fetch_all(&tenant.database())
        .await
        .expect("the events of both tenants are read");

    // Each position is the AES-256 encryption of its event's sequence under
    // the tenant's event key: a permutation that only the key inverts, which
    // no mask of the plain values is.
    let key: Vec<u8> = sqlx::query_scalar("SELECT event_key FROM tenants WHERE tenant_id = $1")
        .bind(tenant_id(client).uuid())
        .fetch_one(&tenant.database())
        .await
        .expect("the tenant's event key is read");
    let key = DecryptingKey::ecb(
        UnboundCipherKey::new(&AES_256, &key).expect("the event key is one of AES-256"),
    )
    .expect("an ECB key");
    // The tenant's two events are the first and the last of the seven.
    for (position, sequence) in iter::zip(&positions, [stored[0], stored[6]]) {
        let mut block = position.to_be_bytes();
        key.decrypt(&mut block, DecryptionContext::None)
            .expect("ECB decrypts one block");
        assert_eq!(i64::try_from(u128::from_be_bytes(block)), Ok(sequence));
    }
}

/// A position read by one tenant is refused to another, which holds
/// another key, with the request's other invalid parameters.
#[tokio::test]
async fn a_position_of_another_tenant_is_refused_with_the_other_invalid_parameters() {
    let tenant = Tenant::new(&["content:write", "events:read"]).await;
    create_item(&tenant.client, &tenant.client.create_root().await, "read").await;
    let position = latest_position(&tenant.client, 1).await;
    let other = tenant.other_tenant(&["events:read"]).await;
    let refused = other
        .send(
            other
                .request(Method::GET, "/v1/events")
                .query(&[("after", position.as_str()), ("limit", "0")]),
        )
        .await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_request"))
    );
    let problem = refused.json();
    let fields: Vec<&Value> = problem["errors"]
        .as_array()
        .expect("the problem lists its errors")
        .iter()
        .map(|error| &error["field"])
        .collect();
    assert_eq!(fields, [&json!("after"), &json!("limit")]);
}

/// kernel/events#Result event
#[tokio::test]
async fn a_result_event_identifies_the_result_and_its_attempt() {
    let attempt = attempt().await;
    assert_eq!(attempt.end().await.status, StatusCode::OK);
    let client = &attempt.tenant.client;
    let all = read_events(client, None, 9).await;
    let created = data(&all)
        .iter()
        .find(|event| event["type"] == "result.created")
        .expect("a result is created");
    let result = client
        .get(&format!("/v1/attempts/{}/result", attempt.id))
        .await;
    assert_eq!(result.status, StatusCode::OK);
    let result = result.json();
    assert_eq!(
        (&created["resource"]["type"], &created["resource"]["id"]),
        (&json!("result"), &result["id"])
    );
    assert_eq!(created["state"]["attempt"], attempt.id.as_str());
}

/// kernel/events#Result event
///
/// Every endpoint is called, as the test of the API conventions calls it,
/// and an event of every type is recorded about an attempt whose candidate
/// answers with a response, a comment, a file, and a PNP document found
/// nowhere else; no event holds any of them or a candidate identifier.
#[tokio::test]
async fn no_event_of_every_endpoint_holds_candidate_data() {
    let installation = Installation::new().await;
    let server = installation.serve().await;
    call_every_endpoint(server.url()).await;
    let client = TenantClient::new(server.url(), installation.credential(&EVERY_SCOPE)).await;
    record_every_event_type(&client).await;
    register_parts(server.url());
    let sensitive = installation.sensitive_texts();
    for sent in SENT {
        assert!(
            sensitive
                .lock()
                .expect("the registered texts are read")
                .contains(sent),
            "{sent} is scanned for"
        );
    }

    // The removals of the erasure and of the delivery end in the background.
    let database = installation.pool(&DatabaseName::main());
    let events = poll(
        async || -> Vec<(String, String)> {
            sqlx::query_as("SELECT type, row_to_json(events)::text FROM events")
                .fetch_all(&database)
                .await
                .expect("the events are read")
        },
        |events| {
            let recorded: HashSet<&str> = events.iter().map(|(kind, _)| kind.as_str()).collect();
            recorded.len() == EVENT_TYPES
        },
    )
    .await;
    let recorded: HashSet<&str> = events.iter().map(|(kind, _)| kind.as_str()).collect();
    assert_eq!(recorded.len(), EVENT_TYPES, "{recorded:?}");
    let rows: Vec<&[u8]> = events.iter().map(|(_, row)| row.as_bytes()).collect();
    assert_eq!(disclosed(&sensitive, &rows), Vec::<String>::new());
}

/// kernel/events#Event arrives during the wait
///
/// The second within which the events arrive is a performance budget,
/// which only a measurement checks.
#[tokio::test]
async fn a_waiting_read_returns_the_new_events_before_its_wait_elapses() {
    let attempt = CandidateAttempt::start_with(Tenant::logging_statements(&SCOPES).await).await;
    let client = &attempt.tenant.client;
    let latest = latest_position(client, 6).await;
    let started = Instant::now();
    let (waited, ()) = tokio::join!(read(client, Some(&latest), SCENARIO_WAIT), async {
        read_after_latest_event(&attempt.tenant).await;
        // The scenario's attempt is completed 2 seconds into the wait.
        tokio::time::sleep(Duration::from_secs(2)).await;
        assert_eq!(attempt.end().await.status, StatusCode::OK);
    });
    assert_eq!(
        types(&waited),
        ["attempt.completed", "result.created", "result.finalized"]
    );
    assert!(
        started.elapsed() < Duration::from_secs(SCENARIO_WAIT),
        "the events ended the wait"
    );
}

/// The tenant of `client`.
fn tenant_id(client: &TenantClient) -> TenantId {
    client
        .tenant()
        .parse()
        .expect("the tenant has an identifier")
}

/// Records an event of `tenant` in `transaction`. The API commits an event
/// with its request, so only the database holds one back while later ones
/// commit.
async fn record_in(transaction: &mut PgConnection, tenant: TenantId) {
    sqlx::query(
        "INSERT INTO events (tenant_id, type, actor, resource_type, resource_id, state, preview)
         VALUES ($1, 'content.deleted', 'kernel', 'item', gen_random_uuid(), '{}', false)",
    )
    .bind(tenant.uuid())
    .execute(transaction)
    .await
    .expect("the event is recorded");
}

/// kernel/events#Earlier event committed later
#[tokio::test]
async fn a_waiting_read_returns_an_event_once_the_transactions_before_it_have_ended() {
    let attempt = CandidateAttempt::start_with(Tenant::logging_statements(&SCOPES).await).await;
    let client = &attempt.tenant.client;
    let latest = latest_position(client, 6).await;
    let database = attempt.tenant.database();
    let mut earlier = database.begin().await.expect("a transaction begins");
    record_in(&mut earlier, tenant_id(client)).await;
    let held = AtomicBool::new(true);
    let reads = |statements: &[LoggedStatement]| {
        statements
            .iter()
            .filter(|statement| statement.message.contains("WHERE sequence > $1"))
            .count()
    };
    let started = Instant::now();
    let (waited, ()) = tokio::join!(
        async {
            let page = read(client, Some(&latest), WAIT_SECONDS).await;
            assert!(!held.load(Ordering::SeqCst), "the read waited: {page}");
            page
        },
        async {
            assert_eq!(attempt.end().await.status, StatusCode::OK);
            let until_now = reads(&attempt.tenant.statements_once(|_| true).await);
            attempt
                .tenant
                .statements_once(|statements| reads(statements) > until_now + 1)
                .await;
            held.store(false, Ordering::SeqCst);
            earlier.commit().await.expect("the transaction ends");
        }
    );
    assert_eq!(
        types(&waited),
        [
            "content.deleted",
            "attempt.completed",
            "result.created",
            "result.finalized"
        ]
    );
    assert!(
        started.elapsed() < Duration::from_secs(WAIT_SECONDS),
        "the transaction's end let the events through, not the end of the wait"
    );
}

/// The import is held as it stores what its test pins, by a lock on their
/// table, which no request can be timed to: what a package of 5,000 items
/// then still stores takes no longer.
///
/// kernel/events#Attempt completed during a large import
#[tokio::test]
async fn an_import_that_still_stores_content_holds_back_no_event_of_another_tenant() {
    let attempt = attempt().await;
    let client = &attempt.tenant.client;
    let latest = latest_position(client, 6).await;
    let author = attempt.tenant.other_tenant(&["content:write"]).await;
    let package = provatia_service_testing::content::files();
    let database = attempt.tenant.database();
    let held = lock_table(&database, "test_version_items").await;
    let mut import = pin!(author.import(&package));
    tokio::select! {
        _ = &mut import => panic!("the import stores what its test pins"),
        () = wait_for_locks(&database, 1) => {}
    }

    let (waited, ended) = tokio::select! {
        _ = &mut import => panic!("the import is held"),
        read = async { tokio::join!(read(client, Some(&latest), WAIT_SECONDS), attempt.end()) } => read,
    };

    assert_eq!(ended.status, StatusCode::OK);
    assert_eq!(
        types(&waited),
        ["attempt.completed", "result.created", "result.finalized"]
    );
    held.commit().await.expect("the lock is given up");
    assert_eq!(import.await.status, StatusCode::CREATED);
}

/// kernel/events#Transaction of another application open
#[tokio::test]
async fn a_transaction_that_recorded_no_event_holds_none_back() {
    let attempt = attempt().await;
    let client = &attempt.tenant.client;
    let latest = latest_position(client, 6).await;
    let elsewhere = Tenant::new(&SCOPES).await;
    let mut open = Vec::new();
    for database in [attempt.tenant.database(), elsewhere.database()] {
        let mut transaction = database.begin().await.expect("a transaction begins");
        sqlx::query("SELECT pg_current_xact_id()")
            .execute(&mut *transaction)
            .await
            .expect("the transaction has an identifier, as one that has written");
        open.push(transaction);
    }

    assert_eq!(attempt.end().await.status, StatusCode::OK);
    assert_eq!(
        types(&read(client, Some(&latest), 0).await),
        ["attempt.completed", "result.created", "result.finalized"]
    );
    drop(open);
}

/// Many transactions record events at once, some take long to commit, and
/// some roll back, while a client follows the log.
#[tokio::test(flavor = "multi_thread")]
async fn a_client_that_follows_a_busy_log_misses_no_event() {
    let tenant = Tenant::new(&["events:read"]).await;
    let database = tenant.database();
    let recording = tenant_id(&tenant.client);
    let mut writers = JoinSet::new();
    for writer in 0..8 {
        let database = database.clone();
        writers.spawn(async move {
            for change in 0..40_u64 {
                let mut transaction = database.begin().await.expect("a transaction begins");
                record_in(&mut transaction, recording).await;
                tokio::time::sleep(Duration::from_millis((writer * 7 + change * 5) % 13)).await;
                record_in(&mut transaction, recording).await;
                if change % 10 == 9 {
                    transaction.rollback().await.expect("it is rolled back");
                } else {
                    transaction.commit().await.expect("it is committed");
                }
            }
        });
    }
    let writing = tokio::spawn(writers.join_all());
    // The client follows for as long as the writers take, and stops at the
    // first wait after them that brings nothing.
    let mut followed: Vec<Value> = Vec::new();
    let mut position: Option<String> = None;
    loop {
        let ended = writing.is_finished();
        let page = read(&tenant.client, position.as_deref(), 1).await;
        if ended && data(&page).is_empty() {
            break;
        }
        followed.extend(data(&page).iter().cloned());
        position = page["position"].as_str().map(str::to_owned);
    }
    writing.await.expect("the writers end");

    let committed = 8 * 36 * 2;
    let stored = read_events(&tenant.client, None, committed).await;
    assert_eq!(data(&stored).len(), committed);
    assert_eq!(followed, *data(&stored));
}

/// Completing an attempt changes its state and records its events in one
/// commit; one notification statement announces both changes, and wakes
/// the request that follows the state and the read that waits for events.
#[tokio::test]
async fn one_notification_statement_announces_the_changes_of_a_commit_to_each_waiting_request() {
    let attempt = CandidateAttempt::start_with(Tenant::logging_statements(&SCOPES).await).await;
    let client = &attempt.tenant.client;
    let latest = latest_position(client, 6).await;
    let seen = attempt.follow(None, 0).await["version"]
        .as_i64()
        .expect("the state has a version");
    let started = Instant::now();
    let (followed, waited, ()) = tokio::join!(
        attempt.follow(Some(seen), WAIT_SECONDS),
        read(client, Some(&latest), WAIT_SECONDS),
        async {
            attempt.state_read(2).await;
            read_after_latest_event(&attempt.tenant).await;
            assert_eq!(attempt.end().await.status, StatusCode::OK);
        }
    );
    assert_eq!(followed["state"], "completed");
    assert_eq!(
        types(&waited),
        ["attempt.completed", "result.created", "result.finalized"]
    );
    assert!(
        started.elapsed() < Duration::from_secs(WAIT_SECONDS),
        "the notification ended both waits"
    );

    let id = attempt_uuid(&attempt.id);
    let tenant: Uuid = sqlx::query_scalar("SELECT tenant_id FROM attempts WHERE attempt_id = $1")
        .bind(id)
        .fetch_one(&attempt.tenant.database())
        .await
        .expect("the attempt is read");
    let state_changed = ("provatia_attempt".to_owned(), id.to_string());
    let events_recorded = ("provatia_event".to_owned(), tenant.to_string());
    let statements = attempt
        .tenant
        .statements_once(|statements| {
            statements
                .iter()
                .filter_map(notified)
                .any(|notified| notified.contains(&state_changed))
        })
        .await;
    let announcing: Vec<_> = statements
        .iter()
        .filter_map(notified)
        .filter(|notified| notified.contains(&state_changed))
        .collect();
    assert_eq!(announcing.len(), 1, "{announcing:?}");
    assert!(announcing[0].contains(&events_recorded), "{announcing:?}");
}

/// kernel/events#Wait longer than allowed
#[tokio::test]
async fn a_wait_longer_than_55_seconds_is_refused() {
    let tenant = Tenant::new(&SCOPES).await;
    let response = tenant
        .client
        .send(
            tenant
                .client
                .request(Method::GET, "/v1/events")
                .query(&[("wait", "56")]),
        )
        .await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_request"))
    );
    assert_eq!(response.json()["errors"][0]["field"], "wait");
}

/// kernel/events#Nothing happens
#[tokio::test]
async fn a_waiting_read_with_no_event_returns_an_empty_list_and_the_same_position() {
    let attempt = attempt().await;
    let client = &attempt.tenant.client;
    let latest = latest_position(client, 6).await;
    let started = Instant::now();
    let page = read(client, Some(&latest), SCENARIO_WAIT).await;
    assert!(
        started.elapsed() >= Duration::from_secs(SCENARIO_WAIT),
        "the read waited"
    );
    assert_eq!(page, json!({ "data": [], "position": latest }));
}

/// Deletes the events of `tenant`'s log up to the one at `position`, each
/// made old enough, as the kernel's deletion does, and returns how many.
async fn delete_to(tenant: &Tenant, position: &str) -> i64 {
    let installation = tenant.installation();
    installation.first_run_ended("expiry").await;
    let events = read(&tenant.client, None, 0).await;
    let place = data(&events)
        .iter()
        .position(|event| event["position"] == position)
        .expect("the event is in the log");
    // Only 90 days age an event, and a test waits for no fixed time.
    sqlx::query(
        "UPDATE events SET occurred_at = occurred_at - interval '91 days'
         WHERE sequence IN (SELECT sequence FROM events ORDER BY sequence LIMIT $1)",
    )
    .bind(i64::try_from(place + 1).expect("a place fits"))
    .execute(&tenant.database())
    .await
    .expect("the events are made old");
    let databases = installation.databases().await;
    expiry::expire(&databases)
        .await
        .expect("what has expired is deleted")
        .events
}

/// kernel/events#Position before the events kept
/// kernel/events#Position of the last event deleted
/// kernel/events#Event log read from its first event kept
#[tokio::test]
async fn a_position_before_the_events_kept_is_refused_with_one_to_go_on_after() {
    let tenant = Tenant::new(&["content:write", "events:read"]).await;
    let client = &tenant.client;
    let empty = read(client, None, 0).await;
    let root = client.create_root().await;
    for name in ["first", "second", "third"] {
        create_item(client, &root, name).await;
    }
    let events = read_page(client, None, 100, 3).await;
    let position = |place: usize| {
        data(&events)[place]["position"]
            .as_str()
            .expect("a position")
    };
    assert_eq!(delete_to(&tenant, position(1)).await, 2);

    let at_start = empty["position"]
        .as_str()
        .expect("an empty log has a position");
    for missed in [at_start, position(0)] {
        let refused = client.get(&format!("/v1/events?after={missed}")).await;
        assert_eq!(
            (refused.status, refused.code()),
            (StatusCode::GONE, json!("position_expired"))
        );
        assert_eq!(refused.json()["position"], position(2));
    }
    for path in [
        format!("/v1/events?after={}", position(1)),
        "/v1/events".to_owned(),
        "/v1/events?limit=1".to_owned(),
    ] {
        assert_eq!(
            client.get(&path).await.json()["data"],
            json!([data(&events)[2]])
        );
    }

    assert_eq!(delete_to(&tenant, position(2)).await, 1);
    let emptied = read(client, None, 0).await;
    assert_eq!(emptied, json!({ "data": [], "position": position(2) }));
    create_item(client, &root, "fourth").await;
    let after = read(client, Some(position(2)), 0).await;
    assert_eq!(types(&after), ["content.versioned"]);
}

/// The whole wait is longer than the silence of the database after which a
/// request is given up, so the test fails when a wait holds a connection.
///
/// kernel/operations#Wait longer than a silence
#[tokio::test]
async fn requests_that_wait_for_as_long_as_they_may_are_answered_at_the_end_of_their_wait() {
    let attempt = attempt().await;
    let client = &attempt.tenant.client;
    let seen = attempt.follow(None, 0).await["version"]
        .as_i64()
        .expect("the state has a version");
    let latest = latest_position(client, 6).await;
    let started = Instant::now();
    let (state, events) = tokio::join!(
        attempt.follow(Some(seen), WAIT_SECONDS),
        read(client, Some(&latest), WAIT_SECONDS),
    );
    assert!(started.elapsed() >= Duration::from_secs(WAIT_SECONDS));
    assert_eq!(state["version"], seen);
    assert!(data(&events).is_empty(), "{events}");
}
