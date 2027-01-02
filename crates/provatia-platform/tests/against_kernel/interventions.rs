//! Interventions in the attempts of an examination, carried out by a
//! kernel.

use std::time::Duration;

use provatia_kernel_client::{AttemptId, AttemptState, TrailKind};
use provatia_kernel_testing::recording::{Held, RecordingProxy};
use provatia_platform::access::Role;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use tokio::time::sleep;
use uuid::Uuid;

use crate::instance::{Answer, SendChecked, wait_for_locks};
use crate::support::{
    MISCONDUCT, Published, Unserved, invigilator_of, numbered_package, open_window,
    refuse_the_overtaken, run_queue, sectioned, taken_attempt, timed_package,
};

/// The examination `published` with each of its entries admitted.
async fn each_admitted(published: Published) -> Published {
    for (entry, _) in &published.codes {
        published.started(*entry).await;
    }
    published
}

/// The examination of a test of one item limited to `seconds`, with its one
/// entry admitted and at the item, and the entry's path.
async fn one_at_its_item(seconds: u32) -> (Published, String) {
    let published = Published::of_package(&timed_package(1..=1, seconds), 1).await;
    let entry = published.entry();
    let entry_token = published.started(entry).await;
    let (token, attempt) = taken_attempt(&published, &entry_token).await;
    provatia_kernel_testing::move_to_item(&token, &attempt, "I1").await;
    (published, format!("entries/{entry}"))
}

/// The answer to the invigilator's grant of `grant` at `path` below the
/// examination.
async fn grant(published: &Published, path: &str, grant: &Value) -> Answer {
    published
        .instance
        .post(
            &format!("/v1/examinations/{}/{path}", published.examination),
            &published.session,
            grant,
        )
        .await
}

/// Each entry of the examination as its invigilator observes it.
async fn observed(published: &Published) -> Vec<Value> {
    let page = published
        .instance
        .read(
            &format!("/v1/examinations/{}/observation", published.examination),
            &published.session,
        )
        .await;
    page["data"].as_array().expect("the entries").clone()
}

/// The counts of the examination as its invigilator observes them.
async fn counts(published: &Published) -> Value {
    let examination = &published.examination;
    let path = format!("/v1/examinations/{examination}/observation/counts");
    published.instance.read(&path, &published.session).await
}

/// The entry at `path` below the examination, as its invigilator observes
/// it now.
pub(crate) async fn observed_entry(published: &Published, path: &str) -> Value {
    published
        .instance
        .read(
            &format!(
                "/v1/examinations/{}/{path}/observation",
                published.examination
            ),
            &published.session,
        )
        .await
}

/// The seconds left in the timed unit `unit` of the attempt of `entry`, as
/// an observation returns it.
fn left(entry: &Value, unit: &str) -> f64 {
    entry["attempt"]["remaining_times"]
        .as_array()
        .expect("the times")
        .iter()
        .find(|time| time["identifier"] == unit)
        .and_then(|time| time["seconds"].as_f64())
        .unwrap_or_else(|| panic!("the time of {unit} in {entry}"))
}

/// The number of audit records of `action`, each on an attempt of the
/// examination, with an actor of the kind `actor`.
async fn audited(published: &Published, action: &str, actor: &str) -> i64 {
    sqlx::query_scalar(
        "SELECT count(*) FROM audit_records
         JOIN entry_attempts ON attempt_id = resource
         WHERE action = $1 AND actor = $2",
    )
    .bind(action)
    .bind(actor)
    .fetch_one(&published.instance.database.pool)
    .await
    .expect("the audit records")
}

/// The type of each event of an attempt, in the log's order, each naming
/// the attempt and its entry.
async fn attempt_events(published: &Published) -> Vec<String> {
    sqlx::query_scalar(
        "SELECT event.type FROM events AS event
         JOIN entry_attempts AS attempt ON attempt.attempt_id = event.resource
              AND attempt.attempt_id = event.state->>'attempt'
         WHERE event.type LIKE 'attempt.%' ORDER BY event.sequence",
    )
    .fetch_all(&published.instance.database.pool)
    .await
    .expect("the events")
}

/// platform/invigilation#Candidate taken ill
#[tokio::test]
async fn a_suspended_attempt_goes_on_with_the_time_it_had() {
    let (published, entry) = one_at_its_item(1_800).await;

    let answered = published.act(&format!("{entry}/suspension")).await;
    let suspended = observed_entry(&published, &entry).await;
    // Time that the kernel would take off, whose clock the suite cannot move.
    sleep(Duration::from_secs(3)).await;
    let meanwhile = observed(&published).await;
    let again = published.act(&format!("{entry}/suspension")).await;
    let resumed = published.act(&format!("{entry}/resumption")).await;
    let running = published.act(&format!("{entry}/resumption")).await;

    assert_eq!(answered.status(), StatusCode::OK, "{}", answered.text());
    let answered: Value = answered.json();
    assert_eq!(
        format!("entries/{}", answered["id"].as_str().expect("an entry")),
        entry
    );
    assert_eq!(answered["attempt_open"], true);
    assert_eq!(suspended["attempt"]["state"], "suspended");
    assert_eq!(meanwhile[0]["attempt"], suspended["attempt"]);
    assert_eq!(resumed.status(), StatusCode::OK, "{}", resumed.text());
    let resumed = observed_entry(&published, &entry).await;
    assert_eq!(resumed["attempt"]["state"], "in_progress");
    let lost = left(&suspended, "timed") - left(&resumed, "timed");
    assert!((0.0..1.0).contains(&lost), "{lost} seconds were lost");
    assert_eq!(again.conflict(), "attempt_suspended");
    assert_eq!(running.conflict(), "attempt_not_suspended");
    assert_eq!(
        audited(&published, "attempt.suspend", "staff_member").await,
        1
    );
    assert_eq!(
        audited(&published, "attempt.resume", "staff_member").await,
        1
    );
    assert_eq!(
        attempt_events(&published).await,
        ["attempt.suspended", "attempt.resumed"]
    );
}

/// platform/invigilation#Fire alarm
/// platform/invigilation#Attempt suspended before the examination was
/// platform/events#Examination suspended
#[tokio::test]
async fn an_examination_is_suspended_and_resumed_but_for_one_suspended_before() {
    let files = timed_package(1..=1, 3_000);
    let published = each_admitted(Published::of_package(&files, 29).await).await;
    let before = published.entry();
    let earlier = published.act(&format!("entries/{before}/suspension")).await;
    assert_eq!(earlier.status(), StatusCode::OK);

    let me = published.instance.read("/v1/me", &published.session).await;

    let suspended: Value = published.act("suspension").await.json();
    let while_suspended = observed(&published).await;
    let resumed: Value = published.act("resumption").await.json();
    let after = observed(&published).await;

    assert_eq!(
        suspended,
        json!({ "changed": 28, "on_break": 0, "still_suspended": 0, "not_changed": [] })
    );
    assert_eq!(
        resumed,
        json!({
            "changed": 28,
            "on_break": 0,
            "still_suspended": 1,
            "not_changed": [],
            "closes_at": published.read().await["closes_at"],
        })
    );
    for (suspended, resumed) in while_suspended.iter().zip(&after) {
        assert_eq!(suspended["attempt"]["state"], "suspended");
        let by = &suspended["attempt"]["suspended_by"];
        assert_eq!(by["actor"], me["id"], "{by}");
        if suspended["id"] == before.to_string() {
            assert_eq!(by["extent"], "entry");
            assert_eq!(resumed["attempt"]["suspended_by"], *by);
            continue;
        }
        assert_eq!(by["extent"], "examination");
        assert_eq!(resumed["attempt"]["state"], "in_progress");
        assert_eq!(resumed["attempt"].get("suspended_by"), None);
        let lost = left(suspended, "timed") - left(resumed, "timed");
        assert!((0.0..10.0).contains(&lost), "{lost} seconds were lost");
    }
    let events = attempt_events(&published).await;
    assert_eq!(events.len(), 57);
    assert!(events[..29].iter().all(|kind| kind == "attempt.suspended"));
    assert!(events[29..].iter().all(|kind| kind == "attempt.resumed"));
    assert_eq!(
        audited(&published, "attempt.suspend", "staff_member").await,
        29
    );
    let again: Value = published.act("resumption").await.json();
    assert_eq!(
        (&again["changed"], &again["still_suspended"]),
        (&json!(1), &json!(0))
    );
}

/// The examination of a test of one item limited to 3,000 seconds,
/// conducted by an administrator, of four entries, the first two in the
/// room "Lab 2" and the others in "Lab 3", each with its attempt in
/// progress.
async fn in_two_rooms() -> Published {
    let files = timed_package(1..=1, 3_000);
    let published = Published::by_administrator((&files, 4), &open_window()).await;
    for (place, (entry, _)) in published.codes.iter().enumerate() {
        let room = if place < 2 { "Lab 2" } else { "Lab 3" };
        let given = published
            .instance
            .patch(
                &format!("/v1/examinations/{}/entries/{entry}", published.examination),
                &published.session,
                &json!({ "room": room }),
            )
            .await;
        assert_eq!(given.status(), StatusCode::OK, "{}", given.text());
    }
    each_admitted(published).await
}

/// The answer to the request of `session` at `path` below the examination
/// with `body`.
pub(crate) async fn act_with(
    published: &Published,
    session: &str,
    path: &str,
    body: &Value,
) -> Answer {
    published
        .instance
        .post(
            &format!("/v1/examinations/{}/{path}", published.examination),
            session,
            body,
        )
        .await
}

/// The room and the state of the attempt of each entry, as an observation
/// returns them, in order.
async fn states_by_room(published: &Published) -> Vec<String> {
    let mut states: Vec<String> = observed(published)
        .await
        .iter()
        .map(|entry| format!("{} {}", entry["room"], entry["attempt"]["state"]))
        .collect();
    states.sort();
    states
}

/// platform/invigilation#Fire alarm in one room
#[tokio::test]
async fn the_attempts_of_one_room_are_suspended_and_resumed_and_the_others_run() {
    let published = in_two_rooms().await;
    let lab_2 = json!({ "room": "Lab 2" });

    let suspended = act_with(&published, &published.session, "suspension", &lab_2).await;
    let while_suspended = states_by_room(&published).await;
    let counts = format!(
        "/v1/examinations/{}/observation/counts",
        published.examination
    );
    let of_room = format!("{counts}?room=Lab%202");
    let counted = published.instance.read(&of_room, &published.session).await;
    assert_eq!(
        (&counted["suspended"], &counted["writing"]),
        (&json!(2), &json!(0))
    );
    let resumed = act_with(&published, &published.session, "resumption", &lab_2).await;
    let after = states_by_room(&published).await;

    let two = json!({ "changed": 2, "on_break": 0, "still_suspended": 0, "not_changed": [] });
    assert_eq!(suspended.json::<Value>(), two, "{}", suspended.text());
    assert_eq!(
        while_suspended,
        [
            r#""Lab 2" "suspended""#,
            r#""Lab 2" "suspended""#,
            r#""Lab 3" "in_progress""#,
            r#""Lab 3" "in_progress""#,
        ]
    );
    assert_eq!(resumed.json::<Value>(), two, "{}", resumed.text());
    assert!(
        after
            .iter()
            .all(|state| state.ends_with(r#""in_progress""#)),
        "{after:?}"
    );
}

/// platform/invigilation#Room suspended for a cause of its own
#[tokio::test]
async fn a_room_and_an_attempt_suspended_by_themselves_stay_so_as_the_examination_is_resumed() {
    let published = in_two_rooms().await;
    let lab_2 = json!({ "room": "Lab 2" });
    let of_lab_3 = format!("entries/{}", published.codes[2].0);
    for (path, body) in [
        ("suspension", &lab_2),
        (format!("{of_lab_3}/suspension").as_str(), &json!({})),
        ("suspension", &json!({})),
    ] {
        let answered = act_with(&published, &published.session, path, body).await;
        assert_eq!(answered.status(), StatusCode::OK, "{}", answered.text());
    }

    let whole: Value = published.act("resumption").await.json();
    let after_whole = states_by_room(&published).await;
    let room = act_with(&published, &published.session, "resumption", &lab_2).await;
    let after_room = states_by_room(&published).await;

    assert_eq!(
        (&whole["changed"], &whole["still_suspended"]),
        (&json!(1), &json!(3))
    );
    assert_eq!(
        after_whole,
        [
            r#""Lab 2" "suspended""#,
            r#""Lab 2" "suspended""#,
            r#""Lab 3" "in_progress""#,
            r#""Lab 3" "suspended""#,
        ]
    );
    assert_eq!(room.json::<Value>()["changed"], 2);
    assert_eq!(after_room[..2], [r#""Lab 2" "in_progress""#; 2]);
    let held = observed_entry(&published, &of_lab_3).await;
    assert_eq!(held["attempt"]["suspended_by"]["extent"], "entry");
}

/// platform/invigilation#Candidate held apart during a fire alarm
#[tokio::test]
async fn an_attempt_suspended_by_itself_in_a_suspended_examination_stays_so() {
    let files = timed_package(1..=1, 3_000);
    let published = each_admitted(Published::of_package(&files, 2).await).await;
    let apart = format!("entries/{}", published.entry());
    published.act("suspension").await;

    let held = published.act(&format!("{apart}/suspension")).await;
    let again = published.act(&format!("{apart}/suspension")).await;
    let resumed: Value = published.act("resumption").await.json();

    assert_eq!(held.status(), StatusCode::OK, "{}", held.text());
    assert_eq!(again.conflict(), "attempt_suspended");
    assert_eq!(
        (&resumed["changed"], &resumed["still_suspended"]),
        (&json!(1), &json!(1))
    );
    let observed = observed_entry(&published, &apart).await;
    assert_eq!(observed["attempt"]["state"], "suspended");
    assert_eq!(
        audited(&published, "attempt.suspend", "staff_member").await,
        3
    );
    let events = attempt_events(&published).await;
    let suspended = events.iter().filter(|kind| *kind == "attempt.suspended");
    assert_eq!(suspended.count(), 2, "{events:?}");
}

/// The second of two who resume everyone at once asks as one that has read
/// that everyone was suspended.
///
/// platform/invigilation#Everyone resumed by two at once
#[tokio::test]
async fn an_attempt_suspended_by_itself_stays_so_as_two_resume_the_examination() {
    let files = timed_package(1..=1, 3_000);
    let published = each_admitted(Published::of_package(&files, 2).await).await;
    let apart = format!("entries/{}", published.entry());
    published.act(&format!("{apart}/suspension")).await;
    published.act("suspension").await;
    let body = json!({ "leave_narrower": true });
    let session = &published.session;

    let first: Value = act_with(&published, session, "resumption", &body)
        .await
        .json();
    let second: Value = act_with(&published, session, "resumption", &body)
        .await
        .json();

    assert_eq!(
        [&first, &second].map(|done| (&done["changed"], &done["still_suspended"])),
        [(&json!(1), &json!(1)), (&json!(0), &json!(1))]
    );
    let observed = observed_entry(&published, &apart).await;
    assert_eq!(observed["attempt"]["state"], "suspended");
}

/// platform/invigilation#Attempt suspended by itself as the examination is resumed
#[tokio::test]
async fn an_attempt_suspended_by_itself_as_the_examination_is_resumed_stays_so() {
    let proxy = RecordingProxy::start().await;
    let files = timed_package(1..=1, 3_000);
    let published = Published::through(proxy.url().as_str(), &files, 1).await;
    let published = each_admitted(published).await;
    let apart = format!("entries/{}", published.entry());
    published.act("suspension").await;
    let under_way = proxy.hold_change("/resumption");

    let (resumed, held) = tokio::join!(published.act("resumption"), async {
        under_way.arrived().await;
        let held = published.act(&format!("{apart}/suspension")).await;
        under_way.release();
        held
    });

    assert_eq!(held.status(), StatusCode::OK, "{}", held.text());
    let resumed: Value = resumed.json();
    assert_eq!(
        ["changed", "still_suspended", "not_changed"].map(|name| resumed[name].clone()),
        [json!(0), json!(1), json!([])]
    );
    let observed = observed_entry(&published, &apart).await;
    assert_eq!(observed["attempt"]["state"], "suspended");
    assert_eq!(observed["attempt"]["suspended_by"]["extent"], "entry");
}

/// The resumption has listed every attempt, and waits for the kernel's answer
/// on the first, as the last is suspended by itself.
///
/// platform/invigilation#Attempt suspended by itself before its turn to be resumed
#[tokio::test]
async fn an_attempt_suspended_by_itself_before_its_turn_is_not_resumed() {
    let proxy = RecordingProxy::start().await;
    let files = timed_package(1..=1, 3_000);
    // Twice as many as the kernel is asked for at once.
    let count = 16;
    let published = Published::through(proxy.url().as_str(), &files, count).await;
    let published = each_admitted(published).await;
    published.act("suspension").await;
    let first = proxy.hold_change("/resumption");

    let (resumed, apart) = tokio::join!(published.act("resumption"), async {
        first.arrived().await;
        let last = observed(&published).await.pop().expect("an entry");
        let apart = format!("entries/{}", last["id"].as_str().expect("its id"));
        let held = published.act(&format!("{apart}/suspension")).await;
        assert_eq!(held.status(), StatusCode::OK, "{}", held.text());
        first.release();
        apart
    });

    let resumed: Value = resumed.json();
    assert_eq!(
        (&resumed["changed"], &resumed["still_suspended"]),
        (&json!(count - 1), &json!(1))
    );
    let observed = observed_entry(&published, &apart).await;
    assert_eq!(observed["attempt"]["state"], "suspended");
}

/// The examination of `count` entries, all in the room "Lab 2", conducted by an
/// administrator on an instance that reaches the kernel through `proxy`.
pub(crate) async fn of_one_room(proxy: &RecordingProxy, count: usize) -> Published {
    let files = timed_package(1..=1, 3_000);
    let published = Published::as_staff(
        Unserved::new(proxy.url().as_str()).await,
        (&files, count),
        &open_window(),
        &[Role::Administrator],
    )
    .await;
    sqlx::query("UPDATE entries SET room = 'Lab 2'")
        .execute(&published.instance.database.pool)
        .await
        .expect("the room");
    published
}

/// The examination of [`of_one_room`], each attempt of it in progress.
pub(crate) async fn in_one_room(proxy: &RecordingProxy, count: usize) -> Published {
    each_admitted(of_one_room(proxy, count).await).await
}

/// Waits until `holds`, for 2 seconds at most.
pub(crate) async fn soon(holds: impl AsyncFn() -> bool) {
    for _ in 0..100 {
        if holds().await {
            break;
        }
        sleep(Duration::from_millis(20)).await;
    }
}

/// How many requests whose path ends in `path_end` `proxy` has passed on.
fn passed_on(proxy: &RecordingProxy, path_end: &str) -> usize {
    let recorded = proxy.recorded();
    let of = recorded.iter().filter(|sent| sent.path.ends_with(path_end));
    of.count()
}

/// What the resumption of `resumed` is answered, where the second staff member
/// of `second` suspends `suspended` after it has begun, and before it reaches
/// the first attempt.
async fn resumption_overtaken(
    (proxy, published): (&RecordingProxy, &Published),
    resumed: &Value,
    (second, suspended): (&str, &Value),
) -> Value {
    let listing = proxy.hold("/attempts");
    let (resumption, ()) = tokio::join!(
        act_with(published, &published.session, "resumption", resumed),
        async {
            listing.arrived().await;
            let suspension = act_with(published, second, "suspension", suspended).await;
            assert_eq!(suspension.status(), StatusCode::OK, "{}", suspension.text());
            assert_eq!(suspension.json::<Value>()["not_changed"], json!([]));
            listing.release();
        }
    );
    resumption.json()
}

/// What the suspension of `suspended`, of 12 attempts, is answered, and the
/// resumption that `resume` asks for while the kernel has yet to suspend one of
/// the first for it, and the last are not reached.
async fn suspension_overtaken(
    (proxy, published): (&RecordingProxy, &Published),
    suspended: &Value,
    resume: impl AsyncFnOnce() -> Answer,
) -> [Value; 2] {
    let first = proxy.hold_change("/suspension");
    let (suspension, resumption) = tokio::join!(
        act_with(published, &published.session, "suspension", suspended),
        async {
            first.arrived().await;
            soon(async || passed_on(proxy, "/suspension") >= 7).await;
            let resumed = resume().await;
            first.release();
            resumed
        }
    );
    [suspension.json(), resumption.json()]
}

/// The state of the attempt of each entry, with whom it is suspended, as an
/// observation returns them, in order.
async fn states(published: &Published) -> Vec<String> {
    let mut states: Vec<String> = observed(published)
        .await
        .iter()
        .map(|entry| {
            let attempt = &entry["attempt"];
            let extent = attempt["suspended_by"]["extent"].as_str();
            format!("{} {}", attempt["state"], extent.unwrap_or("-"))
        })
        .collect();
    states.sort();
    states
}

/// platform/invigilation#Fire alarm while everyone is resumed
#[tokio::test]
async fn a_later_suspension_holds_each_attempt_that_a_resumption_has_yet_to_reach() {
    let proxy = RecordingProxy::start().await;
    let published = in_one_room(&proxy, 3).await;
    let second = published
        .staff_session("budi@example.org", &[Role::Administrator])
        .await;
    published.act("suspension").await;

    let leaving = json!({ "leave_narrower": true });
    let of = (&proxy, &published);
    let resumed = resumption_overtaken(of, &leaving, (&second, &json!({}))).await;

    assert_eq!(
        (&resumed["changed"], &resumed["still_suspended"]),
        (&json!(0), &json!(3))
    );
    assert_eq!(states(&published).await, [r#""suspended" examination"#; 3]);
    let asked_last = published.instance.read("/v1/me", &second).await;
    for entry in observed(&published).await {
        assert_eq!(
            entry["attempt"]["suspended_by"]["actor"], asked_last["id"],
            "{entry}"
        );
    }
}

/// platform/invigilation#Everyone resumed while they are suspended
#[tokio::test]
async fn a_later_resumption_lets_each_attempt_go_on_that_a_suspension_has_yet_to_reach() {
    let proxy = RecordingProxy::start().await;
    let published = in_one_room(&proxy, 12).await;

    let of = (&proxy, &published);
    let resume = async || published.act("resumption").await;
    let [suspended, resumed] = suspension_overtaken(of, &json!({}), resume).await;

    assert_eq!(states(&published).await, [r#""in_progress" -"#; 12]);
    assert_eq!(
        (&resumed["changed"], &resumed["still_suspended"]),
        (&suspended["changed"], &json!(0))
    );
    for answer in [suspended, resumed] {
        assert_eq!(answer["not_changed"], json!([]), "{answer}");
    }
}

/// platform/invigilation#Room suspended while it is resumed
#[tokio::test]
async fn a_later_suspension_of_a_room_holds_each_attempt_of_it() {
    let lab_2 = json!({ "room": "Lab 2" });
    let proxy = RecordingProxy::start().await;
    let published = in_one_room(&proxy, 3).await;
    let of = (&proxy, &published);
    let session = published.session.as_str();
    let apart = format!("entries/{}/suspension", published.entry());

    act_with(&published, session, "suspension", &lab_2).await;
    let resumed = resumption_overtaken(of, &lab_2, (session, &lab_2)).await;
    assert_eq!(resumed["still_suspended"], 3);
    assert_eq!(states(&published).await, [r#""suspended" room"#; 3]);

    // One that is suspended by itself, which the resumption of the room
    // would resume where no other is suspended.
    act_with(&published, session, "resumption", &lab_2).await;
    act_with(&published, session, &apart, &json!({})).await;
    let resumed = resumption_overtaken(of, &lab_2, (session, &lab_2)).await;
    assert_eq!(resumed["still_suspended"], 3);
    assert_eq!(
        states(&published).await,
        [
            r#""suspended" entry"#,
            r#""suspended" room"#,
            r#""suspended" room"#
        ]
    );
}

/// platform/invigilation#Everyone suspended while a room is resumed
#[tokio::test]
async fn a_room_on_its_way_to_be_resumed_is_suspended_with_everyone_and_resumed_with_them() {
    let lab_2 = json!({ "room": "Lab 2" });
    let proxy = RecordingProxy::start().await;
    let published = in_one_room(&proxy, 3).await;
    let of = (&proxy, &published);
    let session = published.session.as_str();
    act_with(&published, session, "suspension", &lab_2).await;

    let resumed = resumption_overtaken(of, &lab_2, (session, &json!({}))).await;
    let held = states(&published).await;
    let everyone: Value = published.act("resumption").await.json();

    assert_eq!(resumed["still_suspended"], 3);
    assert_eq!(held, [r#""suspended" examination"#; 3]);
    assert_eq!(everyone["changed"], 3);
    assert_eq!(states(&published).await, [r#""in_progress" -"#; 3]);
}

/// platform/invigilation#Room resumed while it is suspended
#[tokio::test]
async fn a_later_resumption_reaches_a_room_that_is_being_suspended_unless_it_leaves_rooms() {
    let lab_2 = json!({ "room": "Lab 2" });
    for (resumed, left) in [
        (&lab_2, r#""in_progress" -"#),
        (&json!({}), r#""in_progress" -"#),
        (&json!({ "leave_narrower": true }), r#""suspended" room"#),
    ] {
        let proxy = RecordingProxy::start().await;
        let published = in_one_room(&proxy, 12).await;

        let session = &published.session;
        suspension_overtaken((&proxy, &published), &lab_2, async || {
            act_with(&published, session, "resumption", resumed).await
        })
        .await;

        assert_eq!(states(&published).await, [left; 12], "{resumed}");
    }
}

/// A resumption of the room under its new name, and one under its former,
/// after which it is renamed.
///
/// platform/invigilation#Room resumed while it is suspended
#[tokio::test]
async fn a_room_renamed_while_it_is_suspended_is_resumed_under_either_name() {
    let lab_2 = json!({ "room": "Lab 2" });
    let renaming = json!({ "rooms": [{ "name": "Lab 5", "renamed_from": "Lab 2" }] });
    for resumed in ["Lab 5", "Lab 2"] {
        let proxy = RecordingProxy::start().await;
        let published = in_one_room(&proxy, 12).await;
        let named = json!({ "rooms": [{ "name": "Lab 2" }] });
        published.change(&named).await.json_with(StatusCode::OK);
        let rename = async || published.change(&renaming).await.json_with(StatusCode::OK);

        suspension_overtaken((&proxy, &published), &lab_2, async || {
            if resumed == "Lab 5" {
                rename().await;
            }
            let listing = proxy.hold("/attempts");
            let of = json!({ "room": resumed });
            let resumption = act_with(&published, &published.session, "resumption", &of);
            let released = async {
                listing.arrived().await;
                if resumed == "Lab 2" {
                    rename().await;
                }
                listing.release();
            };
            tokio::join!(resumption, released).0
        })
        .await;

        assert_eq!(
            states(&published).await,
            [r#""in_progress" -"#; 12],
            "{resumed}"
        );
    }
}

/// A resumption that is beginning has the examination locked, and either finds
/// what an act of the suspension stored, or is seen by it.
///
/// platform/invigilation#Everyone resumed while they are suspended
#[tokio::test]
async fn a_suspension_waits_for_a_resumption_that_is_beginning() {
    let proxy = RecordingProxy::start().await;
    let published = in_one_room(&proxy, 12).await;
    let first = proxy.hold_change("/suspension");

    let (suspended, ()) = tokio::join!(published.act("suspension"), async {
        first.arrived().await;
        soon(async || passed_on(&proxy, "/suspension") >= 7).await;
        let pool = &published.instance.database.pool;
        let mut beginning = pool.begin().await.expect("a transaction");
        sqlx::query(
            "UPDATE examinations SET intervened_at =
                 intervened_at || jsonb_build_object('resumption', clock_timestamp())",
        )
        .execute(&mut *beginning)
        .await
        .expect("the beginning");
        first.release();
        sleep(Duration::from_millis(500)).await;
        beginning.commit().await.expect("the resumption begins");
    });

    let suspended = suspended.json::<Value>()["changed"].as_u64();
    let states = states(&published).await;
    let left = states
        .iter()
        .filter(|state| state.contains("in_progress"))
        .count();
    assert!(left >= 2, "{states:?}");
    assert_eq!(suspended, u64::try_from(12 - left).ok());
}

/// The examination was not suspended when the resumption was asked for, and is
/// once it begins.
///
/// platform/invigilation#Everyone resumed as their suspension begins
#[tokio::test]
async fn a_resumption_that_waits_for_a_suspension_to_begin_leaves_who_was_suspended_alone() {
    let proxy = RecordingProxy::start().await;
    let published = in_one_room(&proxy, 1).await;
    let pool = &published.instance.database.pool;
    suspend_alone(&published, &named(&published).await).await;
    let mut holding = pool.begin().await.expect("a transaction");
    sqlx::query("SELECT FROM examinations FOR UPDATE")
        .execute(&mut *holding)
        .await
        .expect("the examination is locked");

    let (suspended, resumed, ()) = tokio::join!(
        published.act("suspension"),
        async {
            wait_for_locks(pool, 1).await;
            published.act("resumption").await
        },
        async {
            wait_for_locks(pool, 1).await;
            sleep(Duration::from_millis(500)).await;
            holding.commit().await.expect("the lock goes");
        }
    );

    assert_eq!(suspended.status(), StatusCode::OK, "{}", suspended.text());
    assert_eq!(resumed.json::<Value>()["still_suspended"], 1);
    assert_eq!(states(&published).await, [r#""suspended" entry"#]);
}

/// The entity tag of an examination tells of what a change of it changes, so
/// that no act on its attempts refuses a change read before it.
#[tokio::test]
async fn a_room_suspended_and_resumed_leaves_the_tag_of_its_examination() {
    let published = in_two_rooms().await;
    let path = format!("/v1/examinations/{}", published.examination);
    let tag = async || published.instance.tag_of(&path, &published.session).await;
    let read = tag().await;

    for act in ["suspension", "resumption"] {
        let lab_2 = json!({ "room": "Lab 2" });
        act_with(&published, &published.session, act, &lab_2).await;
        assert_eq!(tag().await, read, "{act}");
    }
}

/// The kernel resumes the attempt at once, and has the suspension that was asked
/// for before that afterwards.
///
/// platform/invigilation#Everyone suspended once more, and then resumed
#[tokio::test]
async fn a_suspension_that_a_later_resumption_overtook_suspends_nobody() {
    let proxy = RecordingProxy::start().await;
    let published = in_one_room(&proxy, 1).await;
    published.act("suspension").await;
    let again = proxy.hold_change("/suspension");

    let (suspended, resumed) = tokio::join!(published.act("suspension"), async {
        again.arrived().await;
        let resumed = published.act("resumption").await;
        again.release();
        resumed
    });

    assert_eq!(resumed.json::<Value>()["changed"], 1);
    let suspended: Value = suspended.json();
    assert_eq!(
        (&suspended["changed"], &suspended["not_changed"]),
        (&json!(0), &json!([]))
    );
    assert_eq!(states(&published).await, [r#""in_progress" -"#]);
}

/// Everyone is resumed twice while the kernel has yet to have some of the first
/// resumption, and is then suspended.
///
/// platform/invigilation#Everyone resumed twice, and then suspended
#[tokio::test]
async fn a_late_resumption_resumes_nobody_through_a_later_suspension() {
    let proxy = RecordingProxy::start().await;
    let published = in_one_room(&proxy, 12).await;
    published.act("suspension").await;
    let late = proxy.hold_change("/resumption");

    let (resumed, suspended) = tokio::join!(published.act("resumption"), async {
        late.arrived().await;
        published.act("resumption").await;
        let suspended = published.act("suspension").await;
        late.release();
        suspended
    });

    assert_eq!(suspended.json::<Value>()["changed"], 12);
    assert_eq!(resumed.json::<Value>()["not_changed"], json!([]));
    assert_eq!(states(&published).await, [r#""suspended" examination"#; 12]);
}

/// The identifiers of the entries of `published`, in the order in which a
/// request over many acts on them.
async fn named(published: &Published) -> Vec<Value> {
    let entries = observed(published).await;
    entries.iter().map(|entry| entry["id"].clone()).collect()
}

/// Suspends each entry of `entries` by itself.
async fn suspend_alone(published: &Published, entries: &[Value]) {
    for entry in entries {
        let entry = entry.as_str().expect("its identifier");
        let held = published.act(&format!("entries/{entry}/suspension")).await;
        assert_eq!(held.status(), StatusCode::OK, "{}", held.text());
    }
}

/// The kernel has yet to resume the first 8, and the last is not asked for
/// before it does.
///
/// platform/invigilation#Everyone suspended while those named are resumed
#[tokio::test]
async fn a_later_suspension_of_everyone_holds_each_that_a_resumption_names() {
    let proxy = RecordingProxy::start().await;
    let published = in_one_room(&proxy, 9).await;
    let entries = named(&published).await;
    suspend_alone(&published, &entries).await;
    let under_way = proxy.hold_each_change("/resumption");

    let body = json!({ "entries": entries });
    let (resumed, suspended) = tokio::join!(
        act_with(&published, &published.session, "resumption", &body),
        async {
            under_way.arrived().await;
            let suspended = published.act("suspension").await;
            under_way.release();
            suspended
        }
    );

    assert_eq!(suspended.json::<Value>()["not_changed"], json!([]));
    let resumed: Value = resumed.json();
    assert_eq!(
        (&resumed["changed"], &resumed["still_suspended"]),
        (&json!(0), &json!(9))
    );
    let states = states(&published).await;
    let held = states.iter().filter(|state| state.contains("suspended"));
    assert_eq!(held.count(), 9, "{states:?}");
}

/// The kernel has yet to suspend the first 8, and the last is not asked for
/// before it does.
///
/// platform/invigilation#Those named resumed while everyone is suspended
#[tokio::test]
async fn a_suspension_of_everyone_leaves_those_that_a_later_resumption_named() {
    let proxy = RecordingProxy::start().await;
    let published = in_one_room(&proxy, 9).await;
    let entries = named(&published).await;
    suspend_alone(&published, &entries[8..]).await;
    let under_way = proxy.hold_each_change("/suspension");

    let body = json!({ "entries": [&entries[0], &entries[8]] });
    let (suspended, resumed) = tokio::join!(published.act("suspension"), async {
        under_way.arrived().await;
        soon(async || unrecorded(&published).await == 8).await;
        let resumed = act_with(&published, &published.session, "resumption", &body).await;
        under_way.release();
        resumed
    });

    assert_eq!(resumed.json::<Value>()["changed"], 1);
    assert_eq!(suspended.json::<Value>()["changed"], 7);
    let mut stands = [r#""suspended" examination"#; 9];
    stands[..2].fill(r#""in_progress" -"#);
    assert_eq!(states(&published).await, stands);
}

/// How many interventions the kernel has not answered for.
async fn unrecorded(published: &Published) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM interventions WHERE recorded_at IS NULL")
        .fetch_one(&published.instance.database.pool)
        .await
        .expect("the interventions")
}

/// The entry of another room is not one of the invigilator's.
///
/// platform/invigilation#Resumption of those named
#[tokio::test]
async fn a_resumption_resumes_those_it_names_alone_whoever_they_are_suspended_with() {
    let published = in_two_rooms().await;
    let entries = named(&published).await;
    let session = published.session.as_str();
    suspend_alone(&published, &entries[..1]).await;
    published.act("suspension").await;

    let body = json!({ "entries": [entries[0], entries[1]] });
    let resumed: Value = act_with(&published, session, "resumption", &body)
        .await
        .json();
    assert_eq!(
        (&resumed["changed"], &resumed["still_suspended"]),
        (&json!(2), &json!(0))
    );
    assert_eq!(
        states(&published).await,
        [
            r#""in_progress" -"#,
            r#""in_progress" -"#,
            r#""suspended" examination"#,
            r#""suspended" examination"#
        ]
    );
    assert_eq!(counts(&published).await["examination_suspended"], true);

    for beside in [
        json!({ "room": "Lab 2" }),
        json!({ "leave_narrower": false }),
    ] {
        let mut body = beside;
        body["entries"] = json!([entries[0]]);
        let refused = act_with(&published, session, "resumption", &body).await;
        assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    }
}

/// Nobody is suspended with everyone, so the resumption resumes whoever is
/// suspended with fewer, but for one who is suspended by themselves meanwhile.
///
/// platform/invigilation#Attempt suspended by itself as the examination is resumed
#[tokio::test]
async fn an_attempt_that_is_being_suspended_by_itself_stays_so_as_everyone_is_resumed() {
    let proxy = RecordingProxy::start().await;
    let published = in_one_room(&proxy, 2).await;
    let session = published.session.as_str();
    let apart = format!("entries/{}/suspension", published.entry());
    let lab_2 = json!({ "room": "Lab 2" });
    act_with(&published, session, "suspension", &lab_2).await;
    let under_way = proxy.hold_change("/suspension");

    let (held, ()) = tokio::join!(published.act(&apart), async {
        under_way.arrived().await;
        published.act("resumption").await;
        under_way.release();
    });

    assert_eq!(held.status(), StatusCode::OK, "{}", held.text());
    let is_held = [r#""in_progress" -"#, r#""suspended" entry"#];
    assert_eq!(states(&published).await, is_held);

    // Suspended before the resumption, which has begun, reaches it.
    act_with(&published, session, "resumption", &lab_2).await;
    act_with(&published, session, "suspension", &lab_2).await;
    let listing = proxy.hold("/attempts");
    let (_, held) = tokio::join!(published.act("resumption"), async {
        listing.arrived().await;
        let held = published.act(&apart).await;
        listing.release();
        held
    });

    assert_eq!(held.status(), StatusCode::OK, "{}", held.text());
    assert_eq!(states(&published).await, is_held);
}

/// platform/invigilation#Everyone resumed one by one
#[tokio::test]
async fn an_examination_stays_suspended_until_it_is_resumed_as_a_whole() {
    let published = Published::of_package(&timed_package(1..=1, 3_000), 2).await;
    let (writing, admitted) = (published.codes[0].0, published.codes[1].0);
    published.started(writing).await;
    let entry_token = published.enter(admitted).await;
    assert_eq!(published.admit(admitted).await.status(), StatusCode::OK);
    assert_eq!(published.act("suspension").await.status(), StatusCode::OK);

    let resumption = format!("entries/{writing}/resumption");
    let resumed = published.act(&resumption).await;

    assert_eq!(resumed.status(), StatusCode::OK, "{}", resumed.text());
    let counted = counts(&published).await;
    assert_eq!(
        (&counted["suspended"], &counted["examination_suspended"]),
        (&json!(0), &json!(true))
    );
    let refused = published.start(&entry_token).await;
    let refused = refused.json_with(StatusCode::CONFLICT);
    assert_eq!(refused["code"], "examination_suspended");
    assert_eq!(published.act("resumption").await.status(), StatusCode::OK);
    assert_eq!(counts(&published).await["examination_suspended"], false);
    let started = published.start(&entry_token).await;
    assert_eq!(started.status(), StatusCode::OK, "{}", started.text());
}

/// platform/invigilation#Suspended before anybody started
#[tokio::test]
async fn an_examination_suspended_while_nobody_writes_is_in_the_audit_trail() {
    let published = Published::with_entries(1).await;
    let administrator = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;

    for act in ["suspension", "suspension", "resumption"] {
        let answered = published.act(act).await;
        let answered: Value = answered.json_with(StatusCode::OK);
        assert_eq!(answered["changed"], 0, "{answered}");
    }

    let trail = format!("/v1/audit-records?resource={}", published.examination);
    let trail = published.instance.read(&trail, &administrator).await;
    let recorded: Vec<_> = (trail["data"].as_array().expect("the records").iter())
        .map(|record| (&record["action"], &record["actor"]))
        .collect();
    let (_, invigilator) = recorded
        .iter()
        .find(|(action, _)| *action == "examination.publish")
        .expect("the invigilator published it");
    let last = recorded[recorded.len() - 3..].iter();
    assert!(last.clone().all(|(_, actor)| actor == invigilator));
    // The resumption moves the end of admission.
    assert_eq!(
        last.map(|(action, _)| *action).collect::<Vec<_>>(),
        [
            "examination.suspend",
            "examination.resume",
            "examination.update"
        ]
    );
}

/// platform/assignments#Attempts of another room suspended
#[tokio::test]
async fn the_invigilator_of_a_room_suspends_the_attempts_of_hers_alone() {
    let published = in_two_rooms().await;
    let of_lab_2 = (published.examination.as_str(), "Lab 2");
    let sari = invigilator_of(&published.instance, &published.session, of_lab_2).await;

    let other = act_with(&published, &sari, "suspension", &json!({ "room": "Lab 3" })).await;
    let unnamed = act_with(&published, &sari, "suspension", &json!({})).await;

    assert_eq!(other.json::<Value>()["changed"], 0, "{}", other.text());
    assert_eq!(unnamed.json::<Value>()["changed"], 2, "{}", unnamed.text());
    assert_eq!(
        states_by_room(&published).await,
        [
            r#""Lab 2" "suspended""#,
            r#""Lab 2" "suspended""#,
            r#""Lab 3" "in_progress""#,
            r#""Lab 3" "in_progress""#,
        ]
    );
}

/// platform/invigilation#Ten minutes for one candidate
#[tokio::test]
async fn time_granted_to_one_attempt_is_added_to_its_test_once_for_its_key() {
    let (published, entry) = one_at_its_item(300).await;
    let path = format!("/v1/examinations/{}/{entry}/time", published.examination);
    let request = async || {
        published
            .instance
            .with_session(Method::POST, &path, &published.session)
            .header("Idempotency-Key", "ten-minutes")
            .json(&json!({ "seconds": 600 }))
            .send_checked()
            .await
    };

    let granted = request().await;
    let after_grant = observed_entry(&published, &entry).await;
    let repeated = request().await;
    let after_repeat = observed_entry(&published, &entry).await;

    assert_eq!(granted.status(), StatusCode::OK, "{}", granted.text());
    assert_eq!(repeated.json::<Value>(), granted.json::<Value>());
    let granted = left(&after_grant, "timed");
    assert!((840.0..=900.0).contains(&granted), "{granted}");
    let repeated = left(&after_repeat, "timed");
    assert!((840.0..=granted).contains(&repeated), "{repeated}");
    assert_eq!(
        audited(&published, "attempt.grant_time", "staff_member").await,
        1
    );
    let state: Value =
        sqlx::query_scalar("SELECT state FROM events WHERE type = 'attempt.time_granted'")
            .fetch_one(&published.instance.database.pool)
            .await
            .expect("the event");
    assert_eq!(state["unit"], "timed");
    assert_eq!(state["seconds"], 600);
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let report = published
        .instance
        .read(
            &format!("/v1/examinations/{}/report", published.examination),
            &published.session,
        )
        .await;
    let given: Vec<(&Value, &Value)> = report["happenings"]
        .as_array()
        .expect("happenings")
        .iter()
        .filter(|happening| happening["type"] == "attempt.time_granted")
        .map(|happening| (&happening["unit"], &happening["seconds"]))
        .collect();
    assert_eq!(given, [(&json!("timed"), &json!(600))]);
}

/// The kernel applies the section's limit as the grant asks for the attempt,
/// so the test waits for the time alone.
///
/// platform/invigilation#Section that has ended
#[tokio::test]
async fn time_for_a_section_that_has_ended_is_refused_and_each_entry_named() {
    let files = sectioned(&numbered_package("untimed", 1..=1), 2);
    let published = Published::of_package(&files, 1).await;
    let entry = published.entry();
    let entry_token = published.started(entry).await;
    let (token, attempt) = taken_attempt(&published, &entry_token).await;
    provatia_kernel_testing::move_to_item(&token, &attempt, "I1").await;
    let seen = observed_entry(&published, &format!("entries/{entry}")).await;
    sleep(Duration::from_secs_f64(left(&seen, "S1"))).await;

    let section = json!({ "seconds": 300, "unit": "S1" });
    let refused = grant(&published, &format!("entries/{entry}/time"), &section).await;
    let of_all = grant(&published, "time", &section).await;

    assert_eq!(refused.conflict(), "timed_unit_ended");
    assert_eq!(of_all.status(), StatusCode::OK, "{}", of_all.text());
    let report = of_all.json::<Value>();
    assert_eq!(
        (
            &report["changed"],
            &report["not_changed"][0]["entry"],
            &report["not_changed"][0]["reason"]
        ),
        (&json!(0), &json!(entry), &json!("timed_unit_ended")),
        "{report}"
    );
}

/// platform/invigilation#Network failure in the room
#[tokio::test]
async fn time_granted_to_an_examination_is_added_to_each_open_attempt() {
    let files = timed_package(1..=1, 3_000);
    let published = each_admitted(Published::of_package(&files, 28).await).await;

    let granted = grant(&published, "time", &json!({ "seconds": 300 })).await;

    assert_eq!(
        granted.json::<Value>(),
        json!({ "changed": 28, "on_break": 0, "still_suspended": 0, "not_changed": [] })
    );
    for entry in observed(&published).await {
        let left = left(&entry, "timed");
        assert!((3_240.0..=3_300.0).contains(&left), "{left}");
    }
}

/// platform/invigilation#Time for one room
#[tokio::test]
async fn time_granted_to_one_room_is_added_to_its_open_attempts_alone() {
    let published = in_two_rooms().await;

    let granted = grant(
        &published,
        "time",
        &json!({ "seconds": 300, "room": "Lab 3" }),
    )
    .await;

    assert_eq!(
        granted.json::<Value>(),
        json!({ "changed": 2, "on_break": 0, "still_suspended": 0, "not_changed": [] }),
        "{}",
        granted.text()
    );
    for entry in observed(&published).await {
        let left = left(&entry, "timed");
        let most = if entry["room"] == "Lab 3" {
            3_300.0
        } else {
            3_000.0
        };
        assert!(
            (most - 60.0..=most).contains(&left),
            "{left} in {}",
            entry["room"]
        );
    }
}

/// platform/invigilation#Time for a section
/// platform/invigilation#Identifier that names no unit
/// platform/invigilation#Test without a time limit
#[tokio::test]
async fn time_is_granted_to_a_timed_section_and_to_no_unit_without_a_limit() {
    let files = sectioned(&numbered_package("untimed", 1..=1), 120);
    let published = Published::of_package(&files, 1).await;
    let entry = published.entry();
    let entry_token = published.started(entry).await;
    let (token, attempt) = taken_attempt(&published, &entry_token).await;
    provatia_kernel_testing::move_to_item(&token, &attempt, "I1").await;
    let path = format!("entries/{entry}/time");

    let section = json!({ "seconds": 300, "unit": "S1" });
    let answered = grant(&published, &path, &section).await;

    assert_eq!(answered.status(), StatusCode::OK, "{}", answered.text());
    let seen = observed_entry(&published, &format!("entries/{entry}")).await;
    let granted = left(&seen, "S1");
    assert!((360.0..=420.0).contains(&granted), "{granted}");
    for refused in [
        json!({ "seconds": 300, "unit": "S9" }),
        json!({ "seconds": 600 }),
    ] {
        for path in [&path, "time"] {
            let answer = grant(&published, path, &refused).await;
            assert_eq!(answer.conflict(), "no_time_limit", "{refused} at {path}");
        }
    }
    for seconds in [0, 86_401] {
        let answer = grant(&published, &path, &json!({ "seconds": seconds })).await;
        assert_eq!(answer.status(), StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(answer.json::<Value>()["errors"][0]["field"], "/seconds");
    }
    assert_eq!(
        audited(&published, "attempt.grant_time", "staff_member").await,
        1
    );
    let stored: i64 = sqlx::query_scalar("SELECT count(*) FROM interventions")
        .fetch_one(&published.instance.database.pool)
        .await
        .expect("the interventions");
    assert_eq!(stored, 1, "what the kernel refused is not kept");
}

/// platform/invigilation#Candidate removed from the room
/// platform/events#Attempt terminated
/// platform/invigilation#Candidate asks why their attempt was ended
#[tokio::test]
async fn a_terminated_attempt_is_completed_with_the_responses_it_held() {
    let published = Published::of_package(&numbered_package("twenty", 1..=20), 1).await;
    let entry = published.entry();
    let entry_token = published.started(entry).await;
    let (token, attempt) = taken_attempt(&published, &entry_token).await;
    for number in 1..=12 {
        let item = format!("I{number}");
        let view = provatia_kernel_testing::move_to_item(&token, &attempt, &item).await;
        provatia_kernel_testing::send_as_candidate(
            &token,
            Method::POST,
            &["v1", "attempts", &attempt, "items", &item, "responses"],
            Some(json!({
                "save": format!("save-{number}"),
                "revision": view["revision"],
                "responses": { "RESPONSE": { "base": { "identifier": "A" } } },
            })),
        )
        .await;
    }

    let of_entry = format!("/v1/examinations/{}/entries/{entry}", published.examination);
    let without_reason = published
        .instance
        .post(
            &format!("{of_entry}/termination"),
            &published.session,
            &json!({}),
        )
        .await;
    assert_eq!(without_reason.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let terminated = published
        .instance
        .post(
            &format!("{of_entry}/termination"),
            &published.session,
            &json!({ "reason": format!("{MISCONDUCT}\n") }),
        )
        .await;

    assert_eq!(terminated.status(), StatusCode::OK, "{}", terminated.text());
    let terminated: Value = terminated.json();
    assert_eq!(terminated["id"], entry.to_string());
    assert_eq!(terminated["attempt"], attempt);
    assert_eq!(attempt_events(&published).await, ["attempt.terminated"]);
    published.completed(1).await;
    assert_eq!(published.entries().await[0]["state"], "completed");
    let administrator = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;
    let result = published
        .instance
        .read(&format!("/v1/attempts/{attempt}/result"), &administrator)
        .await;
    let responded = result["items"]
        .as_array()
        .expect("the items")
        .iter()
        .filter(|item| item["responses"]["RESPONSE"]["base"]["identifier"] == "A")
        .count();
    assert_eq!(responded, 12, "{result}");
    assert_eq!(
        audited(&published, "attempt.terminate", "staff_member").await,
        1
    );
    let again = published.act(&format!("entries/{entry}/termination")).await;
    assert_eq!(again.conflict(), "no_open_attempt");
    let closed = published.close().await;
    assert_eq!(closed.status(), StatusCode::OK, "{}", closed.text());
    let report = format!("/v1/examinations/{}/report", published.examination);
    for (path, kind) in [
        (format!("{of_entry}/record"), "terminated"),
        (report, "attempt.terminated"),
    ] {
        let told = published.instance.read(&path, &published.session).await;
        let happenings = told["happenings"].as_array().expect("the happenings");
        let reasons: Vec<&Value> = happenings
            .iter()
            .filter(|happening| happening["type"] == kind)
            .map(|happening| &happening["stated_reason"])
            .collect();
        assert_eq!(reasons, [MISCONDUCT], "{told}");
    }
}

/// Once the kernel stops, each attempt it was not asked for, or did not
/// answer for, is named with the reason.
#[tokio::test]
async fn attempts_the_kernel_does_not_suspend_are_named_with_the_reason() {
    let proxy = RecordingProxy::start().await;
    let files = timed_package(1..=1, 3_000);
    let published = Published::through(proxy.url().as_str(), &files, 12).await;
    let published = each_admitted(published).await;
    proxy.stop_after("/suspension", 2);

    let answered = published.act("suspension").await;

    assert_eq!(answered.status(), StatusCode::OK);
    let answered: Value = answered.json();
    assert_eq!(answered["changed"], 2);
    let left = answered["not_changed"].as_array().expect("the entries");
    assert_eq!(left.len(), 10);
    assert!(
        left.iter()
            .all(|entry| entry["reason"] == "kernel_unavailable")
    );
    let mut states = published.attempts(None).await;
    states.retain(|state| *state == AttemptState::Suspended);
    assert_eq!(states.len(), 2);
}

/// platform/api-conventions#Answer lost once
#[tokio::test]
async fn a_suspension_whose_answer_is_lost_once_is_answered_and_recorded_once() {
    let proxy = RecordingProxy::start().await;
    let files = timed_package(1..=1, 3_000);
    let published = each_admitted(Published::through(proxy.url().as_str(), &files, 1).await).await;
    let path = format!("entries/{}/suspension", published.entry());

    let held = proxy.hold_answer("/suspension");
    let (suspended, ()) = tokio::join!(published.act(&path), async {
        held.arrived().await;
        held.lose();
    });

    let suspended = suspended.json_with(StatusCode::OK);
    assert_eq!(suspended["id"], published.entry().to_string());
    assert_eq!(
        audited(&published, "attempt.suspend", "staff_member").await,
        1
    );
    let attempt = suspended["attempt"].as_str().expect("an attempt");
    let attempt = AttemptId::from(attempt.to_owned());
    let trail = published.kernel.list_trail(&attempt, None).await;
    let trail = trail.expect("the activity trail").data;
    let suspensions = trail
        .iter()
        .filter(|entry| entry.kind == TrailKind::Suspended);
    assert_eq!(suspensions.count(), 1);
}

/// A client gave up waiting for the first request, and repeated it.
#[tokio::test]
async fn a_suspension_is_recorded_though_the_request_it_repeats_is_refused() {
    let proxy = RecordingProxy::start().await;
    let files = timed_package(1..=1, 3_000);
    let published = each_admitted(Published::through(proxy.url().as_str(), &files, 1).await).await;
    let path = format!(
        "/v1/examinations/{}/entries/{}/suspension",
        published.examination,
        published.entry()
    );

    refuse_the_overtaken(&proxy, "/suspension", async || {
        published
            .instance
            .with_session(Method::POST, &path, &published.session)
            .header("Idempotency-Key", "candidate-taken-ill")
            .send_checked()
            .await
    })
    .await;

    assert_eq!(
        audited(&published, "attempt.suspend", "staff_member").await,
        1
    );
}

/// Has the invigilator's request at `path` below the examination answered
/// with a failure, since what `held` holds back is lost: the request to the
/// kernel, or its answer.
pub(crate) async fn lose(published: &Published, path: &str, held: &Held) {
    lose_what(published.act(path), held).await;
}

/// Has the request of staff `asked` answered with a failure, since what
/// `held` holds back is lost: the request to the kernel, or its answer.
pub(crate) async fn lose_what(asked: impl Future<Output = Answer>, held: &Held) {
    let (answered, ()) = tokio::join!(asked, async {
        held.arrived().await;
        refuse_as_lost(held);
    });
    assert_eq!(answered.status(), StatusCode::SERVICE_UNAVAILABLE);
}

/// Has what `held` holds back answered as where it is lost: the request to
/// the kernel, or its answer.
pub(crate) fn refuse_as_lost(held: &Held) {
    held.refuse_once(json!({
        "type": "about:blank", "title": "Internal Server Error", "status": 500,
        "code": "internal_error", "detail": "the request or its answer is lost",
    }));
}

/// Makes each intervention one asked for 5 minutes ago, which no test may
/// wait for, so that no request for it is at work, and runs the queue's work,
/// after which none is left. The kernel's activity trail then gives each a
/// time 5 minutes later, as where the kernel's clock is so far ahead.
pub(crate) async fn settle(published: &Published) {
    let pool = &published.instance.database.pool;
    sqlx::query("UPDATE interventions SET asked_at = asked_at - interval '5 minutes'")
        .execute(pool)
        .await
        .expect("the interventions asked for earlier");
    run_queue(published).await;
    let waiting: i64 =
        sqlx::query_scalar("SELECT count(*) FROM interventions WHERE recorded_at IS NULL")
            .fetch_one(pool)
            .await
            .expect("the interventions");
    assert_eq!(waiting, 0);
}

/// What the report of the closed examination says happened, in its order.
async fn reported(published: &Published) -> Vec<String> {
    let report = published
        .instance
        .read(
            &format!("/v1/examinations/{}/report", published.examination),
            &published.session,
        )
        .await;
    report["happenings"]
        .as_array()
        .expect("the happenings")
        .iter()
        .map(|happening| happening["type"].as_str().expect("a type").to_owned())
        .collect()
}

/// The records of a suspension could not be committed once the kernel had
/// suspended the attempt: the queue records it for who asked, and a repeat of
/// the request changes neither that nor when it happened.
#[tokio::test]
async fn an_intervention_whose_records_were_lost_is_recorded_by_the_queue() {
    let (published, entry) = one_at_its_item(3_000).await;
    let path = format!(
        "/v1/examinations/{}/{entry}/suspension",
        published.examination
    );
    let suspend = async || {
        published
            .instance
            .with_session(Method::POST, &path, &published.session)
            .header("Idempotency-Key", "candidate-taken-ill")
            .send_checked()
            .await
    };
    let database = &published.instance.database;
    database.fail_commits_writing("audit_records").await;
    let failed = suspend().await;
    database.allow_commits_writing("audit_records").await;
    assert_eq!(failed.status(), StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(
        audited(&published, "attempt.suspend", "staff_member").await,
        0
    );

    run_queue(&published).await;
    assert_eq!(
        audited(&published, "attempt.suspend", "staff_member").await,
        0,
        "its request may be at work"
    );
    settle(&published).await;

    assert_eq!(
        audited(&published, "attempt.suspend", "staff_member").await,
        1
    );
    assert_eq!(attempt_events(&published).await, ["attempt.suspended"]);

    let resumed = published.act(&format!("{entry}/resumption")).await;
    assert_eq!(resumed.status(), StatusCode::OK, "{}", resumed.text());
    let repeated = suspend().await;
    assert_eq!(repeated.status(), StatusCode::OK, "{}", repeated.text());
    assert_eq!(published.close().await.status(), StatusCode::OK);
    published.completed(1).await;
    // The close, and the attempt that it ended.
    assert_eq!(
        reported(&published).await,
        [
            "attempt.suspended",
            "attempt.resumed",
            "examination.closed",
            "examination.closed"
        ]
    );
}

/// The kernel suspends an attempt, and later terminates it, and both answers
/// are lost: the queue records each for who asked, and the report tells both
/// where they happened, beside a resumption recorded before them.
///
/// platform/invigilation#Suspension whose answer is lost
/// platform/events#Suspension recorded after the resumption
#[tokio::test]
async fn interventions_whose_kernel_answers_are_lost_are_recorded_by_the_queue() {
    let proxy = RecordingProxy::start().await;
    let files = timed_package(1..=1, 3_000);
    let published = each_admitted(Published::through(proxy.url().as_str(), &files, 1).await).await;
    let entry = format!("entries/{}", published.entry());

    let suspension = proxy.hold_answer("/suspension");
    lose(&published, &format!("{entry}/suspension"), &suspension).await;
    assert_eq!(published.attempts(None).await, [AttemptState::Suspended]);
    let resumed = published.act(&format!("{entry}/resumption")).await;
    assert_eq!(resumed.status(), StatusCode::OK, "{}", resumed.text());
    let termination = proxy.hold_answer("/termination");
    lose(&published, &format!("{entry}/termination"), &termination).await;
    settle(&published).await;

    for action in ["attempt.suspend", "attempt.terminate"] {
        assert_eq!(
            audited(&published, action, "staff_member").await,
            1,
            "{action}"
        );
    }
    let recorded = ["attempt.resumed", "attempt.suspended", "attempt.terminated"];
    assert_eq!(attempt_events(&published).await, recorded);
    let asked: Vec<String> = sqlx::query_scalar(
        "SELECT type FROM events
         WHERE type IN ('attempt.suspended', 'attempt.resumed') AND state ? 'asked_at'
         ORDER BY (state->>'asked_at')::timestamptz",
    )
    .fetch_all(&published.instance.database.pool)
    .await
    .expect("the events");
    assert_eq!(asked, ["attempt.suspended", "attempt.resumed"]);
    assert_eq!(published.close().await.status(), StatusCode::OK);
    assert_eq!(
        reported(&published).await,
        [
            "attempt.suspended",
            "attempt.resumed",
            "attempt.terminated",
            "examination.closed"
        ]
    );
}

/// An intervention the kernel never received is neither carried out later
/// nor recorded, though an earlier one of the same kind is.
#[tokio::test]
async fn an_intervention_the_kernel_did_not_carry_out_is_dropped() {
    let proxy = RecordingProxy::start().await;
    let files = timed_package(1..=1, 3_000);
    let published = each_admitted(Published::through(proxy.url().as_str(), &files, 1).await).await;
    let entry = format!("entries/{}", published.entry());
    for action in ["suspension", "resumption"] {
        let done = published.act(&format!("{entry}/{action}")).await;
        assert_eq!(done.status(), StatusCode::OK);
    }

    let suspension = proxy.hold("/suspension");
    lose(&published, &format!("{entry}/suspension"), &suspension).await;
    settle(&published).await;

    assert_eq!(
        audited(&published, "attempt.suspend", "staff_member").await,
        1
    );
    assert_eq!(published.attempts(None).await, [AttemptState::InProgress]);
}

/// The first was carried out, and the second, asked for nearest to the time
/// that the kernel gives it, never reached the kernel.
///
/// platform/invigilation#Suspended by one of two whose answers are lost
#[tokio::test]
async fn of_two_who_ask_for_the_same_the_one_the_kernel_heard_is_recorded() {
    let proxy = RecordingProxy::start().await;
    let files = timed_package(1..=1, 3_000);
    let published = Published::through(proxy.url().as_str(), &files, 1).await;
    let mut published = each_admitted(published).await;
    let path = format!("entries/{}/suspension", published.entry());
    let answer = proxy.hold_answer("/suspension");
    lose(&published, &path, &answer).await;
    published.session = published
        .staff_session("budi@example.org", &[Role::Invigilator])
        .await;
    let request = proxy.hold("/suspension");
    lose(&published, &path, &request).await;
    let pool = &published.instance.database.pool;
    let asked: Vec<Uuid> =
        sqlx::query_scalar("SELECT actor_id FROM interventions ORDER BY asked_at")
            .fetch_all(pool)
            .await
            .expect("who asked");
    assert_ne!(asked[0], asked[1]);

    settle(&published).await;

    let recorded: Vec<Uuid> =
        sqlx::query_scalar("SELECT actor_id FROM audit_records WHERE action = 'attempt.suspend'")
            .fetch_all(pool)
            .await
            .expect("who is recorded");
    assert_eq!(recorded, asked[..1]);
}

/// The close terminates each attempt still open with the same credential, and
/// is no measure for misconduct, whoever asked for one that the kernel never
/// received.
///
/// platform/invigilation#Termination that never reached the kernel
#[tokio::test]
async fn a_termination_the_kernel_never_received_is_not_the_one_of_the_close() {
    let proxy = RecordingProxy::start().await;
    let files = timed_package(1..=1, 3_000);
    let published = each_admitted(Published::through(proxy.url().as_str(), &files, 1).await).await;

    let termination = proxy.hold("/termination");
    let path = format!("entries/{}/termination", published.entry());
    lose(&published, &path, &termination).await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    published.completed(1).await;
    settle(&published).await;

    assert_eq!(
        audited(&published, "attempt.terminate", "staff_member").await,
        0
    );
    assert_eq!(reported(&published).await, ["examination.closed"; 2]);
    let terminated: i64 =
        sqlx::query_scalar("SELECT count(*) FROM interventions WHERE kind = 'termination'")
            .fetch_one(&published.instance.database.pool)
            .await
            .expect("the interventions");
    assert_eq!(terminated, 0, "a rank and a score report read them");
}
