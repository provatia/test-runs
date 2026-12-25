//! Deliveries whose test parts open and close at scheduled times. The
//! times are those of the kernel's clock, a few seconds from the setting
//! of the schedule, so that the deadline worker, a waiting request, and a
//! start meet each opening and close; the runtime's tests check the
//! arithmetic of the closes at the scenarios' own times.

use std::sync::Arc;
use std::time::{Duration, Instant};

use reqwest::StatusCode;
use serde_json::{Value, json};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::support::documents::{ITEM_TYPE, TEST_TYPE, item, item_ref, package};
use crate::support::operations::EVERY_SCOPE;
use crate::support::{
    CANDIDATE, CandidateAttempt, Checked, POLL_DEADLINE, Tenant, attempt_uuid, intervene,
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

/// The time `seconds` from now, by the clock the kernel shares, as RFC 3339.
fn from_now(seconds: i64) -> String {
    (OffsetDateTime::now_utc() + time::Duration::seconds(seconds))
        .format(&Rfc3339)
        .expect("the time formats")
}

/// The schedule of `math` from `math.0` to `math.1` and of `english` from
/// `english.0` to `english.1`.
fn schedule(math: (&str, &str), english: (&str, &str)) -> Value {
    json!([
        { "test_part": "math", "opens_at": math.0, "closes_at": math.1 },
        { "test_part": "english", "opens_at": english.0, "closes_at": english.1 },
    ])
}

/// The schedule of `math` from `opens` to `turn` and `english` from `turn`
/// to `closes`, each a number of seconds from now.
fn scheduled_now(opens: i64, turn: i64, closes: i64) -> Value {
    let (opens, turn, closes) = (from_now(opens), from_now(turn), from_now(closes));
    schedule((&opens, &turn), (&turn, &closes))
}

/// Asserts that `reported` is the seconds left, to the millisecond, until
/// `seconds` after `since`, as read at a time between `since` and now. A
/// fixed margin would not do: what a test does before its reading took
/// from 1.3 s to 5.9 s as the load rose from 6 to 29 on 10 processors.
#[track_caller]
fn assert_counted_down(reported: f64, seconds: f64, since: Instant) {
    let least = seconds - since.elapsed().as_secs_f64() - 0.001;
    assert!(
        (least..=seconds + 0.001).contains(&reported),
        "{reported} s left, out of {least} to {seconds}"
    );
}

/// A delivery of [`subtests`] by `tenant`, and the instant from which its
/// schedule is [`scheduled_now`] of `opens`, `turn`, and `closes`. The
/// schedule is set after the import and the delivery, so that the seconds
/// before the turn are spent on the attempt alone, however slow the import.
async fn delivered(tenant: &Tenant, opens: i64, turn: i64, closes: i64) -> (String, Instant) {
    let tomorrow = scheduled_now(86_400, 86_460, 86_520);
    let (_, delivery) = tenant
        .client
        .deliver_with(&subtests(), &json!({ "part_schedule": tomorrow }))
        .await;
    let since = Instant::now();
    let now = json!({ "part_schedule": scheduled_now(opens, turn, closes) });
    let moved = tenant
        .client
        .merge_patch(&format!("/v1/deliveries/{delivery}"), &now)
        .await;
    assert_eq!(moved.status, StatusCode::OK, "{}", moved.text());
    (delivery, since)
}

/// An attempt of a delivery of [`delivered`], and the instant from which
/// its schedule holds.
pub(crate) async fn scheduled(opens: i64, turn: i64, closes: i64) -> (CandidateAttempt, Instant) {
    let tenant = Tenant::new(&EVERY_SCOPE).await;
    let (delivery, since) = delivered(&tenant, opens, turn, closes).await;
    let attempt = CandidateAttempt::start_through(Arc::new(tenant), &delivery, CANDIDATE).await;
    (attempt, since)
}

/// The answer to a request to create a delivery of [`subtests`] with the
/// schedule `schedule`, by `tenant`.
async fn create(tenant: &Tenant, schedule: &Value) -> Checked {
    let import = tenant.client.import(&subtests()).await;
    assert_eq!(import.status, StatusCode::CREATED, "{}", import.text());
    let test = import.json()["tests"][0]["id"].clone();
    tenant
        .client
        .post_json(
            "/v1/deliveries",
            &json!({ "test": test, "test_version": 1, "part_schedule": schedule }),
            None,
        )
        .await
}

/// kernel/deliveries#Subtests on the clock
#[tokio::test]
async fn a_delivery_carries_the_schedule_of_its_test_parts() {
    let given = schedule(
        ("2027-03-14T01:30:00Z", "2027-03-14T02:25:00Z"),
        ("2027-03-14T02:25:00Z", "2027-03-14T02:55:00Z"),
    );
    let tenant = Tenant::new(&EVERY_SCOPE).await;
    let created = create(&tenant, &given).await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.text());
    let id = created.json()["id"]
        .as_str()
        .expect("an identifier")
        .to_owned();
    let retrieved = tenant.client.get(&format!("/v1/deliveries/{id}")).await;
    assert_eq!(retrieved.json()["part_schedule"], given);
    let listed = tenant.client.get("/v1/deliveries").await.json();
    assert_eq!(listed["data"][0]["part_schedule"], given);
}

/// kernel/deliveries#Part left out of the schedule
/// kernel/deliveries#Parts that overlap
#[tokio::test]
async fn a_schedule_that_leaves_out_a_part_or_overlaps_creates_no_delivery() {
    let tenant = Tenant::new(&EVERY_SCOPE).await;
    let math_alone = json!([{
        "test_part": "math",
        "opens_at": "2027-03-14T01:30:00Z",
        "closes_at": "2027-03-14T02:25:00Z",
    }]);
    let overlapping = schedule(
        ("2027-03-14T01:30:00Z", "2027-03-14T02:25:00Z"),
        ("2027-03-14T02:20:00Z", "2027-03-14T02:55:00Z"),
    );
    let mut named = Vec::new();
    for given in [math_alone, overlapping] {
        let refused = create(&tenant, &given).await;
        assert_eq!(
            refused.status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{}",
            refused.text()
        );
        named.push(refused.json()["errors"][0]["field"].clone());
    }
    assert_eq!(
        named,
        [json!("/part_schedule"), json!("/part_schedule/1/opens_at")]
    );
    let listed = tenant.client.get("/v1/deliveries").await.json();
    assert_eq!(listed["data"], json!([]), "no delivery is created");
}

/// kernel/deliveries#Examination moved to the next day
/// kernel/deliveries#Schedule changed after a start
#[tokio::test]
async fn a_schedule_changes_until_an_attempt_starts() {
    let tenant = Tenant::new(&EVERY_SCOPE).await;
    let tomorrow = scheduled_now(86_400 - 60, 86_400 + 60, 86_400 + 120);
    let created = create(&tenant, &tomorrow).await;
    let delivery = created.json()["id"]
        .as_str()
        .expect("an identifier")
        .to_owned();
    // Moved by a day, to now.
    let moved = scheduled_now(-60, 60, 120);
    let path = format!("/v1/deliveries/{delivery}");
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
            &state["awaiting_test_part"]["title"]
        ),
        (&json!("english"), &json!("Bahasa Inggris"))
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
    let (attempt, since) = scheduled(30, 60, 90).await;
    let state = attempt.follow(None, 0).await;
    assert_eq!(state["awaiting_test_part"]["identifier"], "math");
    let until = state["seconds_until_opening"]
        .as_f64()
        .expect("the time until the opening is given");
    assert_counted_down(until, 30.0, since);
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

/// kernel/candidate-session#Suspended across the close
#[tokio::test]
async fn a_part_suspended_across_its_close_continues_with_the_time_it_had() {
    let (attempt, _) = scheduled(-1, TURN_SECONDS, 60).await;
    let close = OffsetDateTime::now_utc() + time::Duration::seconds(TURN_SECONDS);
    let suspended = intervene(&attempt.tenant.client, &attempt.id, "suspension", None).await;
    assert_eq!(suspended.status, StatusCode::OK, "{}", suspended.text());
    let before = seconds_left(&attempt.follow(None, 0).await, "math");
    poll_within(
        Duration::from_secs(TURN_SECONDS.unsigned_abs()) + POLL_DEADLINE,
        async || OffsetDateTime::now_utc(),
        |now| *now > close,
    )
    .await;
    let resumption = Instant::now();
    let resumed = intervene(&attempt.tenant.client, &attempt.id, "resumption", None).await;
    assert_eq!(resumed.status, StatusCode::OK, "{}", resumed.text());
    let state = attempt.follow(None, 0).await;
    assert_eq!(
        state["position"], "I1",
        "the attempt is still in math past its close"
    );
    assert_counted_down(seconds_left(&state, "math"), before, resumption);
}

/// kernel/candidate-session#Time granted in a scheduled part
#[tokio::test]
async fn time_granted_to_a_scheduled_part_is_added_to_the_time_until_its_close() {
    let (attempt, since) = scheduled(-1, 60, 120).await;
    let granted = attempt
        .tenant
        .client
        .post_json(
            &format!("/v1/attempts/{}/time", attempt.id),
            &json!({ "unit": "math", "seconds": 600 }),
            None,
        )
        .await;
    assert_eq!(granted.status, StatusCode::OK, "{}", granted.text());
    assert_counted_down(
        seconds_left(&attempt.follow(None, 0).await, "math"),
        660.0,
        since,
    );
}

/// kernel/candidate-session#Additional testing time
#[tokio::test]
async fn additional_time_extends_a_scheduled_part_by_its_share_of_the_part() {
    let tenant = Tenant::new(&EVERY_SCOPE).await;
    let (delivery, since) = delivered(&tenant, 0, 60, 120).await;
    let (id, token) = tenant
        .client
        .start_attempt_with(
            &delivery,
            &json!({ "candidate": CANDIDATE, "additional_seconds": { "math": 30 } }),
        )
        .await;
    let attempt = CandidateAttempt {
        tenant: Arc::new(tenant),
        delivery,
        id,
        token,
    };
    assert_counted_down(
        seconds_left(&attempt.follow(None, 0).await, "math"),
        90.0,
        since,
    );
}

/// kernel/candidate-session#Candidate late for the first part
#[tokio::test]
async fn an_attempt_started_late_has_the_time_until_the_close() {
    let (attempt, since) = scheduled(-60, 30, 90).await;
    let state = attempt.follow(None, 0).await;
    assert_eq!(state["position"], "I1");
    assert_counted_down(seconds_left(&state, "math"), 30.0, since);
}

/// kernel/candidate-session#Candidate who missed a part
/// kernel/candidate-session#Test part closed before the attempt started
#[tokio::test]
async fn an_attempt_started_after_a_part_closed_begins_in_the_next_and_names_the_part() {
    let (attempt, since) = scheduled(-60, -1, 60).await;
    let state = attempt.follow(None, 0).await;
    assert_eq!(state["position"], "I3");
    assert_eq!(
        state["test_parts_closed_before_start"],
        json!([{ "identifier": "math", "title": "Matematika Dasar" }])
    );
    assert_counted_down(seconds_left(&state, "english"), 60.0, since);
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
    let (_, delivery) = tenant
        .client
        .deliver_with(
            &subtests(),
            &json!({ "part_schedule": scheduled_now(-60, -30, -1) }),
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
