//! Deliveries whose test parts open and close at scheduled times. The
//! times are those of the kernel's clock, a few seconds from the setting
//! of the schedule, so that the deadline worker, a waiting request, and a
//! start meet each opening and close; the runtime's tests check the
//! arithmetic of the closes at the scenarios' own times.

use std::sync::Arc;
use std::time::Duration;

use reqwest::StatusCode;
use serde_json::{Value, json};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::deliveries::{create, deliveries, imported, members_named};
use crate::delivery_ends::assert_seconds_until;
use crate::large_tests::start_beside;
use crate::support::documents::{ITEM_TYPE, TEST_TYPE, item, item_ref, package};
use crate::support::operations::EVERY_SCOPE;
use crate::support::{
    CANDIDATE, CandidateAttempt, POLL_DEADLINE, Tenant, TenantClient, attempt_uuid, kernel_time,
    poll_within, seconds_left,
};

/// The seconds from the setting of a schedule at which `math` closes and
/// `english` opens, where a test meets the turn. The attempt's start and
/// a request of it took at most 0.3 s at a load of 28 on 10 processors.
const TURN_SECONDS: i64 = 3;

/// A package of a test of the parts `math`, titled "Matematika Dasar", of
/// the items `I1` and `I2`, and `english`, titled "Bahasa Inggris", of the
/// item `I3`, both navigated in linear mode.
fn subtests() -> Vec<(String, Vec<u8>)> {
    let part = |identifier: &str, title: &str, references: &str| {
        format!(
            r#"<qti-test-part identifier="{identifier}" title="{title}" navigation-mode="linear" submission-mode="individual">
    <qti-assessment-section identifier="S-{identifier}" title="{title}" visible="true">{references}</qti-assessment-section>
  </qti-test-part>"#
        )
    };
    let test = format!(
        r#"<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="subtests" title="Subtests">
  {}
  {}
</qti-assessment-test>"#,
        part(
            "math",
            "Matematika Dasar",
            &(item_ref("I1", "items/q1.xml") + &item_ref("I2", "items/q2.xml")),
        ),
        part("english", "Bahasa Inggris", &item_ref("I3", "items/q3.xml")),
    );
    package(&[
        (TEST_TYPE, "test.xml".to_owned(), test),
        (
            ITEM_TYPE,
            "items/q1.xml".to_owned(),
            item("q1", "Red planet", None),
        ),
        (
            ITEM_TYPE,
            "items/q2.xml".to_owned(),
            item("q2", "Red planet", None),
        ),
        (
            ITEM_TYPE,
            "items/q3.xml".to_owned(),
            item("q3", "Red planet", None),
        ),
    ])
}

/// The time `seconds` after `now`, as RFC 3339.
fn after(now: OffsetDateTime, seconds: i64) -> String {
    (now + time::Duration::seconds(seconds))
        .format(&Rfc3339)
        .expect("the time formats")
}

/// The schedule of `math` from `opens` to `turn` and `english` from `turn`
/// to `closes`, each a number of seconds after `now`.
fn schedule(now: OffsetDateTime, opens: i64, turn: i64, closes: i64) -> Value {
    schedule_of(["math", "english"], now, [opens, turn, closes])
}

/// The schedule of `first` from `opens` to `turn` and `second` from `turn` to
/// `closes`, each a number of seconds after `now`.
pub(crate) fn schedule_of(
    [first, second]: [&str; 2],
    now: OffsetDateTime,
    [opens, turn, closes]: [i64; 3],
) -> Value {
    let turn = after(now, turn);
    json!([
        { "test_part": first, "opens_at": after(now, opens), "closes_at": turn },
        { "test_part": second, "opens_at": turn, "closes_at": after(now, closes) },
    ])
}

/// An attempt of a delivery of [`subtests`], and the time from which its
/// [`schedule`] counts `opens`, `turn`, and `closes`. The schedule is set
/// after the import and the delivery, so that the seconds before the turn
/// are spent on the attempt alone, however slow the import.
pub(crate) async fn scheduled(
    opens: i64,
    turn: i64,
    closes: i64,
) -> (CandidateAttempt, OffsetDateTime) {
    let tenant = Tenant::new(&EVERY_SCOPE).await;
    let tomorrow = schedule(OffsetDateTime::now_utc(), 86_400, 86_460, 86_520);
    let (_, delivery) = tenant
        .client
        .deliver_with(&subtests(), &json!({ "part_schedule": tomorrow }))
        .await;
    let now = kernel_time(&tenant.database()).await;
    let moved = json!({ "part_schedule": schedule(now, opens, turn, closes) });
    let moved = tenant
        .client
        .merge_patch(&format!("/v1/deliveries/{delivery}"), &moved)
        .await;
    assert_eq!(moved.status, StatusCode::OK, "{}", moved.text());
    let attempt = CandidateAttempt::start_through(Arc::new(tenant), &delivery, CANDIDATE).await;
    (attempt, now)
}

/// kernel/content-repository#Delivery whose test is being read
#[tokio::test]
async fn a_change_of_schedule_that_reads_the_test_keeps_no_start_waiting() {
    let tenant = Tenant::new(&EVERY_SCOPE).await;
    let from = |seconds: i64| {
        let now = OffsetDateTime::now_utc();
        json!({ "part_schedule": schedule(now, seconds, seconds + 60, seconds + 120) })
    };
    let (_, delivery) = tenant.client.deliver_with(&subtests(), &from(86_400)).await;
    // An instance that has not read the test yet.
    let server = tenant.serve_again().await;
    let client = TenantClient::new(server.url(), tenant.client.credential().to_owned()).await;
    let path = format!("/v1/deliveries/{delivery}");
    let later = from(90_000);
    let changed = start_beside(&tenant, &delivery, client.merge_patch(&path, &later)).await;
    assert_eq!(changed.status, StatusCode::CONFLICT, "{}", changed.text());
    assert_eq!(changed.json()["code"], "attempt_started");
}

/// kernel/deliveries#Part left out of the schedule
/// kernel/deliveries#Parts that overlap
#[tokio::test]
async fn a_schedule_that_breaks_a_rule_is_refused_naming_the_member() {
    let (tenant, test) = imported(&subtests()).await;
    let entry = |part: &str, opens: &str, closes: &str| {
        let time = |time: &str| format!("2027-03-14T{time}:00Z");
        json!({ "test_part": part, "opens_at": time(opens), "closes_at": time(closes) })
    };
    let math = entry("math", "01:30", "02:25");
    let now = OffsetDateTime::now_utc();
    let hours_of_unknown_parts = |count: i64| -> Value {
        (0..count)
            .map(|hour| {
                json!({
                    "test_part": format!("part-{hour}"),
                    "opens_at": after(now, hour * 3_600),
                    "closes_at": after(now, (hour + 1) * 3_600),
                })
            })
            .collect()
    };
    for (given, named) in [
        (json!([math]), "/part_schedule"),
        (
            json!([
                entry("english", "01:30", "02:25"),
                entry("math", "02:25", "02:55")
            ]),
            "/part_schedule",
        ),
        (
            json!([math, entry("english", "02:20", "02:55")]),
            "/part_schedule/1/opens_at",
        ),
        (
            json!([math, entry("english", "02:25", "02:25")]),
            "/part_schedule/1/closes_at",
        ),
        (hours_of_unknown_parts(100), "/part_schedule/0/test_part"),
        (hours_of_unknown_parts(101), "/part_schedule"),
    ] {
        let refused = create(&tenant, &test, &json!({ "part_schedule": given })).await;
        assert_eq!(members_named(&refused), [named]);
    }
    assert_eq!(deliveries(&tenant).await, json!({ "data": [] }));
}

/// kernel/deliveries#Subtests on the clock
/// kernel/deliveries#Examination moved to the next day
/// kernel/deliveries#Schedule changed after a start
#[tokio::test]
async fn a_schedule_changes_until_an_attempt_starts() {
    let tenant = Tenant::new(&EVERY_SCOPE).await;
    let now = kernel_time(&tenant.database()).await;
    let tomorrow = schedule(now, 86_400 - 60, 86_400 + 60, 86_400 + 120);
    let (_, delivery) = tenant
        .client
        .deliver_with(&subtests(), &json!({ "part_schedule": tomorrow }))
        .await;
    let path = format!("/v1/deliveries/{delivery}");
    let created = tenant.client.get(&path).await;
    assert_eq!(created.json()["part_schedule"], tomorrow);
    // Moved by a day, to now.
    let moved = schedule(now, -60, 60, 120);
    let updated = tenant
        .client
        .merge_patch(&path, &json!({ "part_schedule": moved }))
        .await;
    assert_eq!(updated.status, StatusCode::OK, "{}", updated.text());
    assert_eq!(updated.json()["part_schedule"], moved);
    let attempt = CandidateAttempt::start_through(Arc::new(tenant), &delivery, CANDIDATE).await;
    assert_eq!(
        attempt.follow(None, 0).await["position"],
        "I1",
        "the attempt begins in math"
    );
    let refused = attempt
        .tenant
        .client
        .merge_patch(&path, &json!({ "part_schedule": tomorrow }))
        .await;
    assert_eq!(refused.status, StatusCode::CONFLICT, "{}", refused.text());
    assert_eq!(refused.json()["code"], "attempt_started");
    let kept = attempt.tenant.client.get(&path).await;
    assert_eq!(kept.json()["part_schedule"], moved);
}

/// kernel/candidate-session#Part ended before the next opens
#[tokio::test]
async fn an_attempt_awaits_the_next_part_and_a_waiting_request_returns_as_it_opens() {
    let (attempt, _) = scheduled(-1, TURN_SECONDS, 60).await;
    let ended = attempt.move_from("I1", "end_test_part").await;
    assert_eq!(ended.status, StatusCode::OK, "{}", ended.text());
    let state = attempt.follow(None, 0).await;
    assert_eq!(
        (
            &state["awaiting_test_part"]["identifier"],
            &state["awaiting_test_part"]["title"],
            &state["awaiting_test_part"]["number"]
        ),
        (&json!("english"), &json!("Bahasa Inggris"), &json!(2))
    );
    assert!(
        state["awaiting_test_part"]["opens_at"].is_string(),
        "{state}"
    );
    assert_eq!(state.get("position"), None, "no item of english is given");
    let item = attempt.item().await;
    assert_eq!(item.status, StatusCode::CONFLICT, "{}", item.text());
    assert_eq!(item.json()["code"], "awaiting_opening");
    let version = state["version"].as_i64();
    let opened = poll_within(
        Duration::from_secs(TURN_SECONDS.unsigned_abs()) + POLL_DEADLINE,
        async || attempt.follow(version, 10).await,
        |state| state["version"].as_i64() != version,
    )
    .await;
    assert_eq!(
        (
            &opened["position"],
            &opened["position_change"],
            opened.get("awaiting_test_part")
        ),
        (&json!("I3"), &json!("test_part_opened"), None)
    );
}

/// kernel/candidate-session#Attempt started before the first part opens
#[tokio::test]
async fn an_attempt_started_before_the_first_part_opens_awaits_it() {
    let (attempt, now) = scheduled(30, 60, 90).await;
    let database = attempt.tenant.database();
    let sent = kernel_time(&database).await;
    let state = attempt.follow(None, 0).await;
    let received = kernel_time(&database).await;
    assert_eq!(state["awaiting_test_part"]["identifier"], "math");
    assert_seconds_until(
        &state["seconds_until_opening"],
        now + Duration::from_secs(30),
        (sent, received),
    );
}

/// kernel/candidate-session#Candidate disconnected at the close
#[tokio::test]
async fn a_part_closes_for_a_candidate_who_sends_nothing_with_the_responses_saved() {
    let (attempt, _) = scheduled(-1, TURN_SECONDS, 60).await;
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    let saved = attempt.save("I1", "save-1", 0, "ChoiceB").await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
    // A request would end math itself once it has closed, so only the
    // stored position shows that the kernel ended it while nobody asked.
    let database = attempt.tenant.database();
    let stored = poll_within(
        Duration::from_secs(TURN_SECONDS.unsigned_abs()) + POLL_DEADLINE,
        async || -> Option<i32> {
            sqlx::query_scalar("SELECT position FROM attempts WHERE attempt_id = $1")
                .bind(attempt_uuid(&attempt.id))
                .fetch_one(&database)
                .await
                .expect("the attempt is read")
        },
        |position| *position == Some(2),
    )
    .await;
    assert_eq!(stored, Some(2), "the kernel ends math at its close");
    assert_eq!(attempt.follow(None, 0).await["position"], "I3");
    let ended = attempt.end().await;
    assert_eq!(ended.status, StatusCode::OK, "{}", ended.text());
    let result = attempt
        .tenant
        .client
        .get(&format!("/v1/attempts/{}/result", attempt.id))
        .await
        .json();
    let first = result["items"]
        .as_array()
        .expect("the result lists its items")
        .iter()
        .find(|item| item["key"] == "I1")
        .expect("the result holds I1");
    assert_eq!(
        first["responses"]["RESPONSE"]["base"]["identifier"],
        "ChoiceB"
    );
}

/// kernel/candidate-session#Candidate who missed a part
/// kernel/candidate-session#Test part closed before the attempt started
/// kernel/candidate-session#Timed test part named by its place
#[tokio::test]
async fn an_attempt_started_after_a_part_closed_begins_in_the_next_and_names_the_part() {
    let (attempt, now) = scheduled(-60, -1, 60).await;
    let database = attempt.tenant.database();
    let sent = kernel_time(&database).await;
    let state = attempt.follow(None, 0).await;
    let received = kernel_time(&database).await;
    assert_eq!(state["position"], "I3");
    assert_eq!(
        state["test_parts_closed_before_start"],
        json!([{ "identifier": "math", "title": "Matematika Dasar", "number": 1 }])
    );
    let time = &state["remaining_times"][0];
    assert_eq!(
        (&time["unit"], &time["identifier"], &time["number"]),
        (&json!("test_part"), &json!("english"), &json!(2)),
        "{state}"
    );
    assert_seconds_until(
        &json!(seconds_left(&state, "english")),
        now + Duration::from_secs(60),
        (sent, received),
    );
    let view = attempt.item().await.json();
    assert_eq!(
        (&view["number"], &view["test_part_last_number"]),
        (&json!(3), &json!(3)),
        "the two questions missed are counted"
    );
    let ended = attempt.end().await;
    assert_eq!(ended.status, StatusCode::OK, "{}", ended.text());
    let result = attempt
        .tenant
        .client
        .get(&format!("/v1/attempts/{}/result", attempt.id))
        .await
        .json();
    let keys: Vec<&Value> = result["items"]
        .as_array()
        .expect("the result lists its items")
        .iter()
        .map(|item| &item["key"])
        .collect();
    assert!(
        !keys.contains(&&json!("I1")) && !keys.contains(&&json!("I2")),
        "no item of math holds a response: {result}"
    );
}

/// kernel/candidate-session#Start after the last part closed
#[tokio::test]
async fn no_attempt_starts_after_the_last_part_closed() {
    let tenant = Tenant::new(&EVERY_SCOPE).await;
    let now = kernel_time(&tenant.database()).await;
    let (_, delivery) = tenant
        .client
        .deliver_with(
            &subtests(),
            &json!({ "part_schedule": schedule(now, -60, -30, -1) }),
        )
        .await;
    let refused = tenant.client.post_attempt(&delivery, CANDIDATE, None).await;
    assert_eq!(refused.status, StatusCode::CONFLICT, "{}", refused.text());
    assert_eq!(refused.json()["code"], "delivery_closed");
    let attempts = tenant
        .client
        .get(&format!("/v1/deliveries/{delivery}/attempts"))
        .await;
    assert_eq!(attempts.json()["data"], json!([]));
}
