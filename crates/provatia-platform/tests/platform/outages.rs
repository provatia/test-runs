//! Outages of the assessment platform: the hours that move once it serves
//! again, those that stay, and what it refuses before they have moved.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use axum::response::IntoResponse;
use axum::routing::get;
use axum::{Json, Router};
use provatia_kernel_testing::answer;
use provatia_platform::access::Role;
use provatia_platform::examinations::closing;
use provatia_service_testing::{LocalServer, pass_time};
use reqwest::StatusCode;
use reqwest::header::ETAG;
use serde_json::{Value, json};
use sqlx::PgPool;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::instance::{Instance, PlatformDatabase, Served, readiness_once};
use crate::kernel::DELIVERY;
use crate::support::{KERNEL, publish, published_on};

/// The end of the delivery that a stand-in kernel holds.
pub(crate) type HeldEnd = Arc<Mutex<Value>>;

/// A kernel that holds [`DELIVERY`] in the state `state`, which ends at `held`
/// until it is changed.
pub(crate) fn kernel_holding(held: &HeldEnd, state: &'static str) -> Router {
    let delivery = move |held: &HeldEnd, change: Option<Value>| {
        let mut ends_at = held.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(change) = change {
            *ends_at = change["ends_at"].clone();
        }
        let delivery = json!({ "id": DELIVERY, "state": state, "ends_at": *ends_at });
        ([(ETAG, "\"1\"")], Json(answer("Delivery", delivery))).into_response()
    };
    let (read, changed) = (Arc::clone(held), Arc::clone(held));
    Router::new().route(
        "/v1/deliveries/{delivery}",
        get(async move || delivery(&read, None))
            .patch(async move |Json(change): Json<Value>| delivery(&changed, Some(change))),
    )
}

/// Has the examinations of `pool` end half an hour after their admission does.
pub(crate) async fn state_ends(pool: &PgPool) {
    sqlx::query("UPDATE examinations SET ends_at = closes_at + interval '30 minutes'")
        .execute(pool)
        .await
        .expect("the ends are stated");
}

/// The time that `examination` holds at `pointer`.
fn time_at(examination: &Value, pointer: &str) -> OffsetDateTime {
    let time = examination.pointer(pointer).and_then(Value::as_str);
    let time = time.unwrap_or_else(|| panic!("{pointer} of {examination}"));
    OffsetDateTime::parse(time, &Rfc3339).expect("an RFC 3339 time")
}

/// platform/outages#Outage during an examination
/// platform/outages#Room that has not opened
/// platform/outages#Restart
#[tokio::test]
async fn an_examination_that_an_outage_met_ends_later_by_its_length_in_the_kernel_too() {
    let database = PlatformDatabase::create_with_clock_off("0 s").await;
    let (organization, examination, _) = publish(&database, 1).await;
    state_ends(&database.pool).await;
    sqlx::query(
        "UPDATE examinations SET rooms = jsonb_build_array(
             jsonb_build_object('name', 'Aula', 'opens_at', opens_at,
                                'closes_at', opens_at + interval '40 minutes'),
             jsonb_build_object('name', 'Library', 'opens_at', opens_at + interval '45 minutes',
                                'closes_at', closes_at))",
    )
    .execute(&database.pool)
    .await
    .expect("the hours of the rooms are stated");
    let held = HeldEnd::default();
    let kernel = LocalServer::start(std::future::ready(kernel_holding(&held, "open"))).await;
    let kernel = kernel.url().as_str();
    let instance = Instance::on(database, kernel).await;
    let session = instance
        .staff_session(organization, "rina@example.org", &[Role::Administrator])
        .await;
    let path = format!("/v1/examinations/{examination}");
    let first = instance.read(&path, &session).await;
    *held.lock().expect("the delivery") = first["ends_at"].clone();

    let database = instance.into_database();
    pass_time(&database.pool, Duration::from_secs(8)).await;
    let instance = Instance::on(database, kernel).await;
    let restarted = instance.read(&path, &session).await;
    let database = instance.into_database();
    pass_time(&database.pool, Duration::from_mins(20)).await;
    let instance = Instance::on(database, kernel).await;
    let after = instance.read(&path, &session).await;

    assert_eq!(restarted, first);
    let moved = |pointer: &str| time_at(&after, pointer) - time_at(&first, pointer);
    let outage = moved("/closes_at");
    let expected = time::Duration::minutes(20)..time::Duration::minutes(21);
    assert!(expected.contains(&outage), "{outage}");
    for (pointer, by) in [
        ("/opens_at", time::Duration::ZERO),
        ("/ends_at", outage),
        ("/rooms/0/opens_at", time::Duration::ZERO),
        ("/rooms/0/closes_at", outage),
        ("/rooms/1/opens_at", time::Duration::ZERO),
        ("/rooms/1/closes_at", time::Duration::ZERO),
    ] {
        assert_eq!(moved(pointer), by, "{pointer}");
    }
    tokio::time::timeout(Duration::from_secs(30), async {
        while *held.lock().expect("the delivery") != after["ends_at"] {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("the kernel is given the end");
    let recorded: Vec<(String, String)> = sqlx::query_as("SELECT type, actor FROM events")
        .fetch_all(&instance.database.pool)
        .await
        .expect("the events");
    let changed = ("examination.changed", "assessment_platform");
    assert_eq!(
        recorded,
        [changed].map(|(kind, by)| (kind.to_owned(), by.to_owned()))
    );
}

/// platform/invigilation#Outage in a suspension
#[tokio::test]
async fn an_outage_in_a_suspension_leaves_whoever_had_not_started_no_less_time() {
    let database = PlatformDatabase::create_with_clock_off("0 s").await;
    let (organization, examination, _) = publish(&database, 1).await;
    sqlx::query("UPDATE examinations SET closes_at = now() + interval '30 minutes'")
        .execute(&database.pool)
        .await
        .expect("the examination closes soon");
    let kernel = Router::new().route(
        "/v1/deliveries/{delivery}/attempts",
        get(async || Json(answer("Page_AttemptSummary", json!({ "data": [] })))),
    );
    let kernel = LocalServer::start(std::future::ready(kernel)).await;
    let kernel = kernel.url().as_str();
    let instance = Instance::on(database, kernel).await;
    let session = instance
        .staff_session(organization, "rina@example.org", &[Role::Administrator])
        .await;
    let path = format!("/v1/examinations/{examination}");
    let first = instance.read(&path, &session).await;
    let suspended = instance
        .post(&format!("{path}/suspension"), &session, None)
        .await;
    assert_eq!(suspended.status(), StatusCode::OK, "{}", suspended.text());

    let database = instance.into_database();
    pass_time(&database.pool, Duration::from_mins(20)).await;
    let instance = Instance::on(database, kernel).await;
    let resumed = instance
        .post(&format!("{path}/resumption"), &session, None)
        .await;

    // It moves by the outage, and then by the suspension, which was as long.
    let resumed: Value = resumed.json_with(StatusCode::OK);
    let moved = time_at(&resumed, "/closes_at") - time_at(&first, "/closes_at");
    let expected = time::Duration::minutes(40)..time::Duration::minutes(42);
    assert!(expected.contains(&moved), "{moved}");
}

/// platform/outages#Restarts one after the other
#[tokio::test]
async fn the_hours_move_after_each_restart_that_soon_follows_another() {
    let database = PlatformDatabase::create_with_clock_off("0 s").await;
    publish(&database, 1).await;
    let mut instance = Instance::on(database, KERNEL).await;
    let mut closes = Vec::new();
    for restarts in 0..=3 {
        if restarts > 0 {
            let database = instance.into_database();
            pass_time(&database.pool, Duration::from_secs(8)).await;
            instance = Instance::on(database, KERNEL).await;
        }
        let read = sqlx::query_scalar::<_, OffsetDateTime>("SELECT closes_at FROM examinations");
        closes.push(
            read.fetch_one(&instance.database.pool)
                .await
                .expect("the examination"),
        );
    }

    let moved: Vec<_> = closes.windows(2).map(|pair| pair[1] - pair[0]).collect();
    let outage = time::Duration::seconds(8)..time::Duration::seconds(15);
    assert_eq!(moved[0], time::Duration::ZERO);
    assert!(
        moved[1..].iter().all(|by| outage.contains(by)),
        "moved by {moved:?}"
    );
}

/// platform/outages#Database's clock set forward
#[tokio::test]
async fn a_clock_set_forward_while_an_instance_serves_is_an_outage_whose_log_names_it() {
    let database = PlatformDatabase::create_with_clock_off("0 s").await;
    publish(&database, 1).await;
    let closes = async || {
        sqlx::query_scalar::<_, OffsetDateTime>("SELECT closes_at FROM examinations")
            .fetch_one(&database.pool)
            .await
            .expect("the examination")
    };
    sqlx::query("UPDATE examinations SET closes_at = now() + interval '30 minutes'")
        .execute(&database.pool)
        .await
        .expect("the examination closes soon");
    let first = closes().await;
    let executable = env!("CARGO_BIN_EXE_provatia-platform");
    let served = Served::start(&database, executable, KERNEL, &[]).await;

    pass_time(&database.pool, Duration::from_hours(1)).await;

    let warning = served
        .logged(|record| record.get("examinations_moved").is_some())
        .await;
    assert_eq!(warning["level"], "warning");
    assert_eq!(warning["examinations_moved"], 1);
    let message = warning["message"].as_str().expect("a message");
    assert!(message.contains("clock was set forward"), "{message}");
    let moved = closes().await - first;
    let expected = time::Duration::hours(1)..time::Duration::minutes(61);
    assert!(expected.contains(&moved), "{moved}");
}

/// platform/outages#Full disk of the database
#[tokio::test]
async fn an_examination_moves_by_the_time_in_which_the_database_had_no_room() {
    let database = PlatformDatabase::create_with_clock_off("0 s").await;
    let (instance, organization, examination, entries) =
        published_on(Instance::on(database, KERNEL).await, 1).await;
    let (_, access_code) = &entries[0];
    let session = instance
        .staff_session(organization, "rina@example.org", &[Role::Administrator])
        .await;
    let path = format!("/v1/examinations/{examination}");
    let first = instance.read(&path, &session).await;

    instance.database.leave_room(false).await;

    assert_eq!(
        readiness_once(instance.url(), StatusCode::SERVICE_UNAVAILABLE).await,
        Some(StatusCode::SERVICE_UNAVAILABLE)
    );
    pass_time(&instance.database.pool, Duration::from_mins(20)).await;
    let refused = instance.enter(access_code).await;
    assert_eq!(
        refused.json_with(StatusCode::SERVICE_UNAVAILABLE)["code"],
        "temporarily_unavailable"
    );

    instance.database.leave_room(true).await;

    assert_eq!(
        readiness_once(instance.url(), StatusCode::OK).await,
        Some(StatusCode::OK)
    );
    let after = instance.read(&path, &session).await;
    let moved = time_at(&after, "/closes_at") - time_at(&first, "/closes_at");
    let expected = time::Duration::minutes(20)..time::Duration::minutes(21);
    assert!(expected.contains(&moved), "{moved}");
}

/// Reads an examination that ends in the kernel, where its delivery is `state`,
/// when it did, before and after an outage of the platform of 20 minutes once
/// every change of its end is settled, one of its staff included that the
/// kernel never got.
async fn around_an_outage(state: &'static str) -> [Value; 2] {
    let database = PlatformDatabase::create_with_clock_off("0 s").await;
    let (organization, examination, _) = publish(&database, 1).await;
    state_ends(&database.pool).await;
    let held = HeldEnd::default();
    let kernel = LocalServer::start(std::future::ready(kernel_holding(&held, state))).await;
    let kernel = kernel.url().as_str();
    let instance = Instance::on(database, kernel).await;
    let session = instance
        .staff_session(organization, "rina@example.org", &[Role::Administrator])
        .await;
    let path = format!("/v1/examinations/{examination}");
    let first = instance.read(&path, &session).await;
    *held.lock().expect("the delivery") = first["ends_at"].clone();
    sqlx::query(
        "INSERT INTO kernel_requests
           (organization_id, kernel_request_id, examination_id, asked, actor, actor_id, due_at)
         SELECT organization_id, '00000000-0000-7000-8000-000000000001', examination_id, 'end',
                'staff_member', (SELECT staff_member_id FROM staff_members), now()
         FROM examinations",
    )
    .execute(&instance.database.pool)
    .await
    .expect("a change is asked for");

    let database = instance.into_database();
    pass_time(&database.pool, Duration::from_mins(20)).await;
    let instance = Instance::on(database, kernel).await;
    tokio::time::timeout(Duration::from_secs(30), async {
        while sqlx::query("SELECT FROM kernel_requests")
            .fetch_optional(&instance.database.pool)
            .await
            .expect("the requests")
            .is_some()
        {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("every request is settled");
    let after = instance.read(&path, &session).await;
    assert_eq!(*held.lock().expect("the delivery"), after["ends_at"]);
    [first, after]
}

/// platform/outages#Change of the end lost before an outage
#[tokio::test]
async fn a_change_of_the_end_that_never_reached_the_kernel_takes_no_hour_of_an_outage_back() {
    let [first, after] = around_an_outage("open").await;

    let moved = |pointer: &str| time_at(&after, pointer) - time_at(&first, pointer);
    assert!(moved("/closes_at") >= time::Duration::minutes(20));
    assert_eq!(moved("/ends_at"), moved("/closes_at"));
}

/// platform/outages#Examination that ended while the kernel served
#[tokio::test]
async fn an_examination_whose_delivery_closed_during_an_outage_takes_the_end_it_had() {
    let [first, after] = around_an_outage("closed").await;

    assert_eq!(after["ends_at"], first["ends_at"]);
    assert!(time_at(&after, "/closes_at") <= time_at(&after, "/ends_at"));
}

/// platform/outages#Server started after the examination opened
#[tokio::test]
async fn an_outage_that_began_before_an_examination_opened_takes_only_its_own_hours() {
    let database = PlatformDatabase::create_with_clock_off("0 s").await;
    let (organization, examination, _) = publish(&database, 1).await;
    sqlx::query(
        "UPDATE examinations SET opens_at = now() + interval '14 hours',
                                 closes_at = now() + interval '16 hours',
                                 ends_at = now() + interval '16 hours 30 minutes'",
    )
    .execute(&database.pool)
    .await
    .expect("the examination opens tomorrow");
    let path = format!("/v1/examinations/{examination}");
    let read = async |instance: &Instance, by: &str| {
        let session = instance
            .staff_session(organization, by, &[Role::Administrator])
            .await;
        instance.read(&path, &session).await
    };
    let instance = Instance::on(database, KERNEL).await;
    let first = read(&instance, "rina@example.org").await;

    // The server is off for the night, and on again 10 minutes late.
    let database = instance.into_database();
    pass_time(&database.pool, Duration::from_mins(14 * 60 + 10)).await;
    let instance = Instance::on(database, KERNEL).await;
    let after = read(&instance, "sari@example.org").await;

    let moved = |pointer: &str| time_at(&after, pointer) - time_at(&first, pointer);
    let missed = time::Duration::minutes(10)..time::Duration::minutes(11);
    for pointer in ["/closes_at", "/ends_at"] {
        let by = moved(pointer);
        assert!(missed.contains(&by), "{pointer} moved by {by}");
    }
}

/// Nobody is refused for an hour that is about to move, and no examination
/// closed.
///
/// platform/outages#Code entered before the outage is recorded
#[tokio::test]
async fn nothing_is_decided_by_an_hour_until_an_outage_is_recorded() {
    let instance = Instance::start_with_test_clock(KERNEL).await;
    let (instance, organization, _, entries) = published_on(instance, 1).await;
    let pool = &instance.database.pool;
    let (_, access_code) = &entries[0];
    sqlx::raw_sql(
        "INSERT INTO serving VALUES (true, now() - interval '1 second');
         UPDATE examinations SET closes_at = now() - interval '1 second'",
    )
    .execute(pool)
    .await
    .expect("the last note is too old");

    let refused = instance.enter(access_code).await;
    let closed = closing::close_due(&instance.database.tenant(organization, KERNEL).await).await;
    sqlx::raw_sql(
        "UPDATE serving SET serves_until = now() + interval '1 hour';
         UPDATE examinations SET closes_at = now() + interval '1 hour'",
    )
    .execute(pool)
    .await
    .expect("the outage is recorded");
    let entered = instance.enter(access_code).await;

    assert_eq!(
        refused.status(),
        StatusCode::SERVICE_UNAVAILABLE,
        "{}",
        refused.text()
    );
    assert_eq!(refused.json::<Value>()["code"], "temporarily_unavailable");
    closed.expect_err("no examination is closed");
    assert_eq!(entered.status(), StatusCode::CREATED, "{}", entered.text());
}
