//! The schedule of an examination's test parts, given to its delivery and
//! moved with it until an attempt starts, and the interventions of an
//! invigilator in a scheduled part, carried out by a kernel.

use std::time::{Duration, Instant};

use provatia_kernel_client::ScheduledPart;
use provatia_platform::access::Role;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use time::format_description::well_known::Rfc3339;
use time::{OffsetDateTime, UtcOffset};

use crate::instance::Answer;
use crate::support::{
    Published, examination_members, import_package, left, numbered_package, open_window, signed_in,
    taken_attempt, with_test_parts,
};

/// The offset of Western Indonesian Time, in which the times of SIMAK UI
/// are stated.
const WIB: UtcOffset = time::macros::offset!(+7);

/// A package of a test of the parts `math`, titled "Matematika Dasar", of
/// the items `I1` and `I2`, and `english`, titled "Bahasa Inggris", of the
/// item `I3`, both navigated in linear mode.
fn subtests() -> Vec<(String, Vec<u8>)> {
    let parts = r#"<qti-test-part identifier="math" title="Matematika Dasar" navigation-mode="linear" submission-mode="individual">
    <qti-assessment-section identifier="S1" title="Matematika Dasar" visible="true"><qti-assessment-item-ref identifier="I1" href="items/q1.xml"/><qti-assessment-item-ref identifier="I2" href="items/q2.xml"/></qti-assessment-section>
  </qti-test-part>
  <qti-test-part identifier="english" title="Bahasa Inggris" navigation-mode="linear" submission-mode="individual">
    <qti-assessment-section identifier="S2" title="Bahasa Inggris" visible="true"><qti-assessment-item-ref identifier="I3" href="items/q3.xml"/></qti-assessment-section>
  </qti-test-part>"#;
    with_test_parts(&numbered_package("simak", 1..=3), parts)
}

/// The time `minutes` from now, to the second, in WIB.
fn wib(minutes: i64) -> OffsetDateTime {
    (OffsetDateTime::now_utc() + time::Duration::minutes(minutes))
        .replace_nanosecond(0)
        .expect("0 nanoseconds is a valid time")
        .to_offset(WIB)
}

/// `time` as a request gives it.
fn rfc3339(time: OffsetDateTime) -> String {
    time.format(&Rfc3339).expect("an RFC 3339 time")
}

/// The schedule of `math` from `opens` to `turn` and `english` from `turn`
/// to `closes`, each a number of minutes from now, as a request gives it.
fn schedule(opens: i64, turn: i64, closes: i64) -> Value {
    let time = |minutes| rfc3339(wib(minutes));
    json!([
        { "test_part": "math", "opens_at": time(opens), "closes_at": time(turn) },
        { "test_part": "english", "opens_at": time(turn), "closes_at": time(closes) },
    ])
}

/// `schedule`, as the kernel's client reads a delivery's.
fn delivered(schedule: &Value) -> Vec<ScheduledPart> {
    serde_json::from_value(schedule.clone()).expect("a schedule")
}

/// `schedule` as the assessment platform writes it, each time in UTC.
fn written(schedule: &Value) -> Value {
    serde_json::to_value(
        delivered(schedule)
            .into_iter()
            .map(|part| ScheduledPart {
                opens_at: part.opens_at.to_offset(UtcOffset::UTC),
                closes_at: part.closes_at.to_offset(UtcOffset::UTC),
                ..part
            })
            .collect::<Vec<_>>(),
    )
    .expect("a schedule is written")
}

/// An examination of [`subtests`] with `entries` entries, open now, whose
/// parts have the schedule `schedule`, published.
async fn scheduled(schedule: &Value, entries: usize) -> Published {
    let mut members = open_window();
    members["part_schedule"] = schedule.clone();
    Published::of_members((&subtests(), entries), &members).await
}

/// The schedule of the delivery of `published`.
async fn delivery_schedule(published: &Published) -> Option<Vec<ScheduledPart>> {
    published
        .kernel
        .get_delivery(&published.delivery)
        .await
        .expect("the delivery")
        .part_schedule
}

/// The state of `attempt` as its candidate, who holds `token`, reads it.
async fn state(token: &str, attempt: &str) -> Value {
    provatia_kernel_testing::send_as_candidate(
        token,
        Method::GET,
        &["v1", "attempts", attempt, "state"],
        None,
    )
    .await
}

/// The seconds left in `unit` of the attempt of each entry of `published`,
/// as its invigilator observes them.
async fn observed(published: &Published, unit: &str) -> Vec<f64> {
    published.observe().await["data"]
        .as_array()
        .expect("the entries")
        .iter()
        .map(|entry| left(&entry["attempt"], unit))
        .collect()
}

/// platform/attempt-settings#Subtests of SIMAK UI
/// platform/examinations#Schedule given to the delivery
#[tokio::test]
async fn a_candidate_admitted_after_the_first_part_closed_begins_in_the_next() {
    // The candidate is admitted at 09:30 WIB: math has been open since
    // 08:30 and closed at 09:25, and english closes at 09:55.
    let given = schedule(-60, -5, 25);
    let published = scheduled(&given, 1).await;
    assert_eq!(published.read().await["part_schedule"], written(&given));
    assert_eq!(delivery_schedule(&published).await, Some(delivered(&given)));

    let entry_token = published.started(published.entry()).await;
    let (token, attempt) = taken_attempt(&published, &entry_token).await;

    let begun = state(&token, &attempt).await;
    assert_eq!(begun["position"], "I3", "{begun}");
    let left = left(&begun, "english");
    assert!((1_440.0..=1_500.0).contains(&left), "{left}");
    assert_eq!(
        begun["test_parts_closed_before_start"],
        json!([{ "identifier": "math", "title": "Matematika Dasar", "number": 1 }])
    );
}

/// platform/attempt-settings#Schedule changed after a start
#[tokio::test]
async fn the_schedule_of_an_examination_an_attempt_of_which_started_does_not_change() {
    let given = schedule(-1, 30, 60);
    let published = scheduled(&given, 1).await;
    published.started(published.entry()).await;

    let refused = published
        .change(&json!({ "part_schedule": schedule(-1, 40, 70) }))
        .await;

    assert_eq!(refused.status(), StatusCode::CONFLICT, "{}", refused.text());
    assert_eq!(refused.json::<Value>()["code"], "attempt_started");
    assert_eq!(published.read().await["part_schedule"], written(&given));
    assert_eq!(delivery_schedule(&published).await, Some(delivered(&given)));
}

/// platform/attempt-settings#Schedule of a part the test does not hold
#[tokio::test]
async fn a_schedule_of_a_part_the_test_does_not_hold_is_refused_naming_it() {
    let (instance, session, _) = signed_in(&[Role::Author, Role::Invigilator]).await;
    let imported: Value = import_package(&instance, &session, &subtests())
        .await
        .json();
    let mut members = examination_members(&imported["content"][0], &open_window());
    let mut physics = schedule(0, 30, 60);
    physics[0]["test_part"] = json!("physics");
    members["part_schedule"] = physics.clone();
    let created = instance.post("/v1/examinations", &session, &members).await;
    let fields = |answer: &Answer| {
        assert_eq!(
            answer.status(),
            StatusCode::UNPROCESSABLE_ENTITY,
            "{}",
            answer.text()
        );
        answer.json::<Value>()["errors"]
            .as_array()
            .expect("the errors")
            .iter()
            .map(|error| error["field"].clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(fields(&created), [json!("/part_schedule/0/test_part")]);

    members
        .as_object_mut()
        .expect("the members")
        .remove("part_schedule");
    let draft = instance
        .post("/v1/examinations", &session, &members)
        .await
        .json_with(StatusCode::CREATED);
    let changed = instance
        .patch(
            &format!("/v1/examinations/{}", draft["id"].as_str().expect("an id")),
            &session,
            &json!({ "part_schedule": physics }),
        )
        .await;
    assert_eq!(fields(&changed), [json!("/part_schedule/0/test_part")]);
}

/// platform/examinations#Examination moved to the next day
#[tokio::test]
async fn an_examination_moved_a_day_before_any_start_moves_its_delivery() {
    // Published yesterday for a window and parts of yesterday, which a
    // candidate who starts today could not take but for the move.
    let day = 24 * 60;
    let members = json!({
        "opens_at": rfc3339(wib(-day - 1)),
        "closes_at": rfc3339(wib(240)),
        "part_schedule": schedule(-day - 1, -day + 30, -day + 60),
    });
    let published = Published::of_members((&subtests(), 1), &members).await;

    let moved = schedule(-1, 30, 60);
    let changed = published
        .change(&json!({
            "opens_at": rfc3339(wib(-1)),
            "closes_at": rfc3339(wib(day + 240)),
            "part_schedule": moved,
        }))
        .await;

    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
    assert_eq!(changed.json::<Value>()["part_schedule"], written(&moved));
    assert_eq!(delivery_schedule(&published).await, Some(delivered(&moved)));
    let entry_token = published.started(published.entry()).await;
    let (token, attempt) = taken_attempt(&published, &entry_token).await;
    assert_eq!(state(&token, &attempt).await["position"], "I1");
}

/// platform/invigilation#Fire alarm
#[tokio::test]
async fn an_examination_suspended_in_a_scheduled_part_closes_it_later_by_the_suspension() {
    let published = scheduled(&schedule(-1, 10, 40), 2).await;
    for (entry, _) in &published.codes {
        published.started(*entry).await;
    }

    let suspended: Value = published.act("suspension").await.json();
    let before = observed(&published, "math").await;
    tokio::time::sleep(Duration::from_secs(1)).await;
    let resuming = Instant::now();
    let resumed: Value = published.act("resumption").await.json();
    let after = observed(&published, "math").await;
    let since = resuming.elapsed().as_secs_f64();

    assert_eq!(
        suspended,
        json!({ "changed": 2, "on_break": 0, "still_suspended": 0, "not_changed": [] })
    );
    assert_eq!(
        resumed,
        json!({
            "changed": 2,
            "on_break": 0,
            "still_suspended": 0,
            "not_changed": [],
            "closes_at": published.read().await["closes_at"],
        })
    );
    for (before, after) in before.iter().zip(&after) {
        let lost = before - after;
        assert!(
            (0.0..=since).contains(&lost),
            "{lost} seconds were lost, and {since} have passed since the resumption"
        );
    }
}

/// platform/invigilation#Network failure in the room
#[tokio::test]
async fn time_granted_in_a_scheduled_part_closes_it_later_by_the_time() {
    let published = scheduled(&schedule(-1, 10, 40), 2).await;
    for (entry, _) in &published.codes {
        published.started(*entry).await;
    }

    let granted = published
        .instance
        .post(
            &format!("/v1/examinations/{}/time", published.examination),
            &published.session,
            &json!({ "seconds": 300, "unit": "math" }),
        )
        .await;

    assert_eq!(
        granted.json::<Value>(),
        json!({ "changed": 2, "on_break": 0, "still_suspended": 0, "not_changed": [] })
    );
    for left in observed(&published, "math").await {
        assert!((840.0..=900.0).contains(&left), "{left}");
    }
}
