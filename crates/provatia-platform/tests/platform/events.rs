//! Reading the event log: in order after a position, alike each time, and
//! with positions that tell nothing of another organisation.

use std::fmt::Write as _;

use provatia_platform::access::Role;
use provatia_platform::database::organization_transaction;
use provatia_platform::records::event_type::EventType;
use provatia_platform::{expiry, organizations};
use reqwest::header::CONTENT_TYPE;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::instance::{Answer, Instance, PlatformDatabase, SendChecked, wait_for_locks};
use crate::support::{KERNEL, description, signed_in};

/// The roles of a staff member who creates candidate records and reads
/// events.
const ROLES: [Role; 2] = [Role::Administrator, Role::Invigilator];

/// Creates a candidate record for each of `references`, each of which
/// records an event, and returns their identifiers.
async fn create_records(instance: &Instance, session: &str, references: &[&str]) -> Vec<Value> {
    let mut created = Vec::new();
    for reference in references {
        let answer = instance
            .post(
                "/v1/candidate-records",
                session,
                &json!({ "name": "Budi Santoso", "reference": reference }),
            )
            .await;
        assert_eq!(answer.status(), StatusCode::CREATED, "{}", answer.text());
        created.push(answer.json::<Value>()["id"].clone());
    }
    created
}

/// The answer to a read of the events with the query `query`.
async fn read(instance: &Instance, session: &str, query: &str) -> Answer {
    instance.get(&format!("/v1/events{query}"), session).await
}

/// The events a read with the query `query` returns.
async fn events(instance: &Instance, session: &str, query: &str) -> Vec<Value> {
    let answer = read(instance, session, query).await;
    assert_eq!(answer.status(), StatusCode::OK, "{}", answer.text());
    let page: Value = answer.json();
    page["data"].as_array().expect("the events").clone()
}

/// The resource of each of `events`.
fn resources(events: &[Value]) -> Vec<Value> {
    events
        .iter()
        .map(|event| event["resource"].clone())
        .collect()
}

/// platform/events#Following from a stored position
/// platform/events#Same position read twice
#[tokio::test]
async fn events_are_read_in_order_after_a_position_and_alike_each_time() {
    let (instance, session) = signed_in(&ROLES).await;
    let mut records = create_records(&instance, &session, &["1", "2", "3"]).await;
    let first = events(&instance, &session, "").await;
    assert_eq!(resources(&first), records);
    assert_eq!(
        (&first[0]["type"], &first[0]["state"]),
        (&json!("candidate.created"), &json!({}))
    );
    let position = first[2]["position"].as_str().expect("a position");
    let after = format!("?after={position}");
    assert_eq!(events(&instance, &session, &after).await, [] as [Value; 0]);

    records.extend(create_records(&instance, &session, &["4", "5"]).await);
    let later = events(&instance, &session, &after).await;
    assert_eq!(resources(&later), records[3..]);
    records.extend(create_records(&instance, &session, &["6"]).await);
    let again = events(&instance, &session, &after).await;
    assert_eq!(again[..2], later);
    assert_eq!(resources(&again), records[3..]);

    let limited = events(&instance, &session, "?limit=2").await;
    assert_eq!(limited, first[..2]);
}

/// An event recorded after one whose transaction is still open is held back,
/// so that no event appears before one already read. A transaction that
/// records none holds none back.
#[tokio::test]
async fn an_event_is_read_only_once_no_transaction_of_an_earlier_one_is_open() {
    let (instance, session) = signed_in(&ROLES).await;
    let mut other = instance.database.pool.begin().await.expect("a transaction");
    sqlx::query("SELECT pg_current_xact_id()")
        .execute(&mut *other)
        .await
        .expect("the transaction has an identifier, as one that has written");
    let mut open = instance.database.pool.begin().await.expect("a transaction");
    // No request of the API holds its transaction open while another reads.
    sqlx::query(
        "INSERT INTO events (organization_id, type, actor, resource, state)
         SELECT organization_id, 'candidate.created', 'operator', 'cnd_first', '{}' FROM organizations",
    )
    .execute(&mut *open)
    .await
    .expect("an event of a transaction still open");
    let records = create_records(&instance, &session, &["1"]).await;
    assert_eq!(events(&instance, &session, "").await, [] as [Value; 0]);

    open.commit().await.expect("the transaction commits");
    let read = events(&instance, &session, "").await;
    assert_eq!(resources(&read), [json!("cnd_first"), records[0].clone()]);
}

/// platform/events#Following from a stored position
#[tokio::test]
async fn a_read_under_way_while_an_earlier_event_is_committed_passes_over_none() {
    let (instance, session) = signed_in(&ROLES).await;
    let pool = &instance.database.pool;
    let mut earlier = pool.begin().await.expect("a transaction");
    sqlx::query(
        "INSERT INTO events (organization_id, type, actor, resource, state)
         SELECT organization_id, 'candidate.created', 'operator', 'cnd_first', '{}' FROM organizations",
    )
    .execute(&mut *earlier)
    .await
    .expect("an event of a transaction still open");
    let records = create_records(&instance, &session, &["1"]).await;

    // The read waits for the roles of its staff member, once begun.
    let mut roles = pool.begin().await.expect("a transaction");
    sqlx::query("LOCK TABLE staff_members IN ACCESS EXCLUSIVE MODE")
        .execute(&mut *roles)
        .await
        .expect("the staff members are locked");
    let (answer, ()) = tokio::join!(read(&instance, &session, ""), async {
        wait_for_locks(pool, 1).await;
        earlier.commit().await.expect("the earlier event commits");
        roles.commit().await.expect("the lock is given back");
    });
    let page: Value = answer.json_with(StatusCode::OK);

    let mut followed = resources(page["data"].as_array().expect("the events"));
    let position = page["position"].as_str().expect("a position");
    followed.extend(resources(
        &events(&instance, &session, &format!("?after={position}")).await,
    ));
    assert_eq!(followed, [json!("cnd_first"), records[0].clone()]);
}

/// What takes its number between the horizon's reads of the sequence and of the
/// locks holds the horizon below its events. A renaming of the sequence keeps
/// the first read waiting until it is taken back. The number is held by the
/// session here, which outlasts the renaming, where
/// `provatia_hold_event_sequence` holds it by the transaction.
///
/// platform/events#Following from a stored position
#[tokio::test]
async fn an_event_begun_while_the_horizon_is_read_lies_beyond_it() {
    let database = PlatformDatabase::create().await;
    let pool = &database.pool;
    let mut writer = pool.acquire().await.expect("a connection");
    sqlx::raw_sql("BEGIN; ALTER SEQUENCE events_sequence_seq RENAME TO events_held")
        .execute(&mut *writer)
        .await
        .expect("the sequence is held");

    let horizon = sqlx::query_scalar("SELECT provatia_event_horizon()").fetch_one(pool);
    let (horizon, held): (Result<i64, _>, i64) = tokio::join!(horizon, async {
        wait_for_locks(pool, 1).await;
        let held: i64 = sqlx::query_scalar("SELECT nextval('events_held')")
            .fetch_one(&mut *writer)
            .await
            .expect("a number to hold");
        sqlx::query("SELECT pg_advisory_lock(($1 >> 31)::integer, ($1 & 2147483647)::integer)")
            .bind(held)
            .execute(&mut *writer)
            .await
            .expect("the number is held");
        sqlx::raw_sql("SELECT nextval('events_held'); ROLLBACK")
            .execute(&mut *writer)
            .await
            .expect("the number of an event, and the sequence let go");
        held
    });

    assert_eq!(horizon.expect("the horizon"), held);
}

/// platform/events#Backup restored on another server
#[tokio::test]
async fn the_events_of_a_restored_backup_are_read_and_followed_by_the_new_ones() {
    let (instance, session) = signed_in(&ROLES).await;
    create_records(&instance, &session, &["1", "2"]).await;
    let before = events(&instance, &session, "").await;

    let instance = Instance::on(instance.database.restored().await, KERNEL).await;

    assert_eq!(events(&instance, &session, "").await, before);
    let added = create_records(&instance, &session, &["3"]).await;
    let read = before[1]["position"].as_str().expect("a position");
    let later = events(&instance, &session, &format!("?after={read}")).await;
    assert_eq!(resources(&later), added);
}

/// platform/events#Position before the events kept
/// platform/events#Position of the last event deleted
#[tokio::test]
async fn a_position_before_the_events_kept_is_refused_with_one_to_go_on_after() {
    let (instance, session) = signed_in(&ROLES).await;
    let pool = &instance.database.pool;
    let organizations = organizations::list(pool).await.expect("the organisations");
    let organization = organizations[0].id;
    let empty: Value = read(&instance, &session, "").await.json();
    create_records(&instance, &session, &["1", "2", "3"]).await;
    let recorded = events(&instance, &session, "").await;
    let position = |event: &Value| event["position"].as_str().expect("a position").to_owned();
    let delete = async |count: i64| {
        // An event is deleted after 90 days, longer than a test may wait.
        sqlx::query(
            "UPDATE events SET occurred_at = now() - interval '90 days 1 minute'
             WHERE sequence IN (SELECT sequence FROM events ORDER BY sequence LIMIT $1)",
        )
        .bind(count)
        .execute(pool)
        .await
        .expect("the events are made old");
        expiry::delete_expired(pool, organization)
            .await
            .expect("the expired records are deleted");
    };
    delete(2).await;

    for missed in [position(&empty), position(&recorded[0])] {
        let refused = read_after(&instance, &session, &missed).await;
        assert_eq!(refused.status(), StatusCode::GONE);
        let problem: Value = refused.json();
        assert_eq!(problem["code"], "position_expired");
        assert_eq!(problem["position"], recorded[2]["position"]);
    }
    let after_deleted = format!("?after={}", position(&recorded[1]));
    for query in [after_deleted.as_str(), "", "?limit=1"] {
        assert_eq!(events(&instance, &session, query).await, recorded[2..]);
    }

    delete(1).await;
    let emptied: Value = read(&instance, &session, "").await.json();
    assert_eq!(
        emptied,
        json!({ "data": [], "position": recorded[2]["position"] })
    );
    let added = create_records(&instance, &session, &["4"]).await;
    let later = events(
        &instance,
        &session,
        &format!("?after={}", position(&emptied)),
    )
    .await;
    assert_eq!(resources(&later), added);
}

/// The log is immutable: the API only reads it, and no role the platform acts
/// with may change an event. The role that acts for an organisation deletes
/// those that have expired.
#[tokio::test]
async fn no_operation_changes_or_deletes_an_event_and_no_role_changes_one() {
    let description = description();
    let of_events: Vec<String> = description["paths"]
        .as_object()
        .expect("the description has paths")
        .iter()
        .filter(|(path, _)| path.starts_with("/v1/events"))
        .flat_map(|(path, item)| {
            let methods = item.as_object().expect("a path item").keys();
            methods.map(move |method| format!("{method} {path}"))
        })
        .collect();
    assert_eq!(of_events, ["get /v1/events"]);
    let instance = Instance::start(KERNEL).await;

    let granted: Vec<(String, String)> = sqlx::query_as(
        "SELECT grantee::text, privilege_type::text FROM information_schema.role_table_grants
         WHERE table_name = 'events' AND grantee::text LIKE 'provatia_platform_%'
         UNION
         SELECT grantee::text, privilege_type::text FROM information_schema.role_column_grants
         WHERE table_name = 'events' AND grantee::text LIKE 'provatia_platform_%'
         ORDER BY grantee, privilege_type",
    )
    .fetch_all(&instance.database.pool)
    .await
    .expect("the grants");

    let organization = "provatia_platform_organization".to_owned();
    assert_eq!(
        granted,
        [
            (organization.clone(), "DELETE".to_owned()),
            (organization.clone(), "INSERT".to_owned()),
            (organization, "SELECT".to_owned()),
        ]
    );
}

/// platform/events#Busy neighbour
/// platform/events#Position of another organisation
#[tokio::test]
async fn positions_tell_nothing_of_another_organizations_events() {
    let (instance, session) = signed_in(&ROLES).await;
    let neighbor = instance.database.store_organization("Southfield").await;
    let of_neighbor = instance
        .staff_session(neighbor, "ani@example.org", &ROLES)
        .await;
    create_records(&instance, &session, &["1"]).await;
    let mut file = String::from("reference,name,groups\r\n");
    for number in 1..=10_000 {
        write!(file, "2027-{number},Budi Santoso,\r\n").expect("a row");
    }
    let imported = instance
        .with_session(Method::POST, "/v1/candidate-records/import", &of_neighbor)
        .header(CONTENT_TYPE, "text/csv; charset=utf-8")
        .body(file)
        .send_checked()
        .await;
    assert_eq!(imported.status(), StatusCode::OK, "{}", imported.text());
    create_records(&instance, &session, &["2"]).await;

    let read = events(&instance, &session, "").await;
    let [first, second] = read.as_slice() else {
        panic!("the organisation has two events: {read:?}")
    };
    let block = |event: &Value| {
        let position = event["position"].as_str().expect("a position");
        provatia_api::base32_decode(position)
            .expect("a block of 128 bits")
            .as_u128()
    };
    // Encrypted positions differ in about half of their 128 bits, whatever
    // lies between them; the plain ones differ in the 14 that count 10,000.
    let differing = (block(first) ^ block(second)).count_ones();
    assert!((32..=96).contains(&differing), "{differing} bits differ");

    let of_another = events(&instance, &of_neighbor, "?limit=1").await;
    let position = of_another[0]["position"].as_str().expect("a position");
    for after in [position, "1", "not-a-position"] {
        let refused = read_after(&instance, &session, after).await;
        assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(refused.json::<Value>()["errors"][0]["field"], "after");
    }
}

/// The answer to a read of the events after `after`.
async fn read_after(instance: &Instance, session: &str, after: &str) -> Answer {
    read(instance, session, &format!("?after={after}")).await
}

/// The database's list of event types, which its check holds, is the
/// code's: an event of a type it lacks would fail the change that records
/// it.
#[tokio::test]
async fn the_log_stores_an_event_of_every_type() {
    let instance = Instance::start(KERNEL).await;
    let organization = instance.database.store_organization("Northfield").await;
    let mut transaction = organization_transaction(&instance.database.pool, organization)
        .await
        .expect("a transaction of the organisation");
    let types: Vec<&str> = EventType::ALL.into_iter().map(EventType::name).collect();

    let stored = sqlx::query(
        "INSERT INTO events (organization_id, type, actor, resource, state)
         SELECT $1, type, 'assessment_platform', 'resource', '{}' FROM unnest($2::text[]) AS type",
    )
    .bind(organization.uuid())
    .bind(&types)
    .execute(&mut *transaction)
    .await;

    let stored = stored.expect("every type is stored").rows_affected();
    assert_eq!(usize::try_from(stored).expect("a count"), types.len());
}
