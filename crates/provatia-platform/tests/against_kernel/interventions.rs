//! Interventions in the attempts of an examination, carried out by a
//! kernel.

use std::time::Duration;

use provatia_kernel_client::AttemptState;
use provatia_kernel_testing::recording::RecordingProxy;
use provatia_platform::access::Role;
use provatia_platform::id::{EntryId, StaffMemberId};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use time::OffsetDateTime;

use crate::instance::{Answer, SendChecked};
use crate::support::{
    Published, numbered_package, open_window, read, run_queue, sectioned, taken_attempt,
    timed_package,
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
        .with_session(
            Method::POST,
            &format!("/v1/examinations/{}/{path}", published.examination),
            &published.session,
        )
        .json(grant)
        .send_checked()
        .await
}

/// Each entry of the examination as its invigilator observes it.
async fn observed(published: &Published) -> Vec<Value> {
    let page = read(
        &published.instance,
        &published.session,
        &format!("/v1/examinations/{}/observation", published.examination),
    )
    .await;
    page["data"].as_array().expect("the entries").clone()
}

/// The entry at `path` below the examination, as its invigilator observes
/// it now.
async fn observed_entry(published: &Published, path: &str) -> Value {
    read(
        &published.instance,
        &published.session,
        &format!(
            "/v1/examinations/{}/{path}/observation",
            published.examination
        ),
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

/// The code of the conflict `answer` refuses with.
fn conflict(answer: &Answer) -> String {
    assert_eq!(answer.status(), StatusCode::CONFLICT, "{}", answer.text());
    answer.json::<Value>()["code"]
        .as_str()
        .expect("a code")
        .to_owned()
}

/// platform/invigilation#Candidate taken ill
#[tokio::test]
async fn a_suspended_attempt_goes_on_with_the_time_it_had() {
    let (published, entry) = one_at_its_item(1_800).await;

    let answered = published.act(&format!("{entry}/suspension")).await;
    let suspended = observed_entry(&published, &entry).await;
    tokio::time::sleep(Duration::from_secs(3)).await;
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
    assert_eq!(conflict(&again), "attempt_suspended");
    assert_eq!(conflict(&running), "attempt_not_suspended");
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
async fn every_attempt_of_an_examination_is_suspended_and_resumed_one_suspended_before_included() {
    let files = timed_package(1..=1, 3_000);
    let published = each_admitted(Published::of_package(&files, 29).await).await;
    let before = published.entry();
    let earlier = published.act(&format!("entries/{before}/suspension")).await;
    assert_eq!(earlier.status(), StatusCode::OK);

    let suspended: Value = published.act("suspension").await.json();
    let while_suspended = observed(&published).await;
    let resumed: Value = published.act("resumption").await.json();
    let after = observed(&published).await;

    assert_eq!(suspended, json!({ "changed": 28, "not_changed": [] }));
    assert_eq!(resumed, json!({ "changed": 29, "not_changed": [] }));
    for (suspended, resumed) in while_suspended.iter().zip(&after) {
        assert_eq!(suspended["attempt"]["state"], "suspended");
        assert_eq!(resumed["attempt"]["state"], "in_progress");
        let lost = left(suspended, "timed") - left(resumed, "timed");
        assert!((0.0..10.0).contains(&lost), "{lost} seconds were lost");
    }
    let events = attempt_events(&published).await;
    assert_eq!(events.len(), 58);
    assert!(events[..29].iter().all(|kind| kind == "attempt.suspended"));
    assert!(events[29..].iter().all(|kind| kind == "attempt.resumed"));
    assert_eq!(
        audited(&published, "attempt.suspend", "staff_member").await,
        29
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
async fn act_with(published: &Published, session: &str, path: &str, body: &Value) -> Answer {
    published
        .instance
        .with_session(
            Method::POST,
            &format!("/v1/examinations/{}/{path}", published.examination),
            session,
        )
        .json(body)
        .send_checked()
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
    let counted = read(&published.instance, &published.session, &of_room).await;
    assert_eq!(
        (&counted["suspended"], &counted["writing"]),
        (&json!(2), &json!(0))
    );
    let resumed = act_with(&published, &published.session, "resumption", &lab_2).await;
    let after = states_by_room(&published).await;

    let two = json!({ "changed": 2, "not_changed": [] });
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

/// platform/access#Attempts of another room suspended
#[tokio::test]
async fn the_invigilator_of_a_room_suspends_the_attempts_of_hers_alone() {
    let published = in_two_rooms().await;
    let sari = published
        .staff_session("sari@example.org", &[Role::Invigilator])
        .await;
    let member: uuid::Uuid = sqlx::query_scalar(
        "SELECT staff_member_id FROM staff_members WHERE email_address = 'sari@example.org'",
    )
    .fetch_one(&published.instance.database.pool)
    .await
    .expect("the staff member");
    let assignments = json!([{ "examination": published.examination, "room": "Lab 2" }]);
    let assigned = published
        .instance
        .patch(
            &format!("/v1/staff-members/{}", StaffMemberId::from(member)),
            &published.session,
            &json!({ "assignments": assignments }),
        )
        .await;
    assert_eq!(assigned.status(), StatusCode::OK, "{}", assigned.text());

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
    let report = read(
        &published.instance,
        &published.session,
        &format!("/v1/examinations/{}/report", published.examination),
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
    tokio::time::sleep(Duration::from_secs_f64(left(&seen, "S1"))).await;

    let section = json!({ "seconds": 300, "unit": "S1" });
    let refused = grant(&published, &format!("entries/{entry}/time"), &section).await;
    let of_all = grant(&published, "time", &section).await;

    assert_eq!(conflict(&refused), "timed_unit_ended");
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
        json!({ "changed": 28, "not_changed": [] })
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
        json!({ "changed": 2, "not_changed": [] }),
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
            assert_eq!(conflict(&answer), "no_time_limit", "{refused} at {path}");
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

    let terminated = published.act(&format!("entries/{entry}/termination")).await;

    assert_eq!(terminated.status(), StatusCode::OK, "{}", terminated.text());
    let terminated: Value = terminated.json();
    assert_eq!(terminated["id"], entry.to_string());
    assert_eq!(terminated["attempt"], attempt);
    published.completed(1).await;
    assert_eq!(published.entries().await[0]["state"], "completed");
    let administrator = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;
    let result = read(
        &published.instance,
        &administrator,
        &format!("/v1/attempts/{attempt}/result"),
    )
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
    assert_eq!(conflict(&again), "no_open_attempt");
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

/// Makes each intervention not recorded one asked for just under 2 minutes
/// ago, which no test may wait for, so that its request is no longer at
/// work a few seconds later, and runs the queue's work, after which none is
/// left.
async fn settle(published: &Published) {
    let pool = &published.instance.database.pool;
    sqlx::query(
        "UPDATE interventions SET asked_at = $1 - interval '117 seconds'
         WHERE recorded_at IS NULL",
    )
    .bind(OffsetDateTime::now_utc())
    .execute(pool)
    .await
    .expect("the interventions asked for earlier");
    tokio::time::sleep(Duration::from_secs(4)).await;
    run_queue(published).await;
    let waiting: i64 =
        sqlx::query_scalar("SELECT count(*) FROM interventions WHERE recorded_at IS NULL")
            .fetch_one(pool)
            .await
            .expect("the interventions");
    assert_eq!(waiting, 0);
}

/// The records of a suspension could not be committed once the kernel had
/// suspended the attempt: the queue records it for who asked.
#[tokio::test]
async fn an_intervention_whose_records_were_lost_is_recorded_by_the_queue() {
    let (published, entry) = one_at_its_item(3_000).await;
    let database = &published.instance.database;
    database.fail_commits_writing("audit_records").await;
    let failed = published.act(&format!("{entry}/suspension")).await;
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
}

/// The kernel suspends the attempt and its answer is lost: the queue
/// records it for who asked.
#[tokio::test]
async fn a_suspension_whose_kernel_answer_is_lost_is_recorded_by_the_queue() {
    let proxy = RecordingProxy::start().await;
    let files = timed_package(1..=1, 3_000);
    let published = each_admitted(Published::through(proxy.url().as_str(), &files, 1).await).await;
    let suspension = format!("entries/{}/suspension", published.entry());
    let answer = proxy.hold_answer("/suspension");
    let (lost, ()) = tokio::join!(published.act(&suspension), async {
        answer.arrived().await;
        answer.refuse(json!({
            "type": "about:blank", "title": "Internal Server Error", "status": 500,
            "code": "internal_error", "detail": "the answer is lost",
        }));
    });
    assert!(lost.status().is_server_error(), "{}", lost.text());
    assert_eq!(published.attempts(None).await, [AttemptState::Suspended]);

    settle(&published).await;

    assert_eq!(
        audited(&published, "attempt.suspend", "staff_member").await,
        1
    );
    assert_eq!(attempt_events(&published).await, ["attempt.suspended"]);
}

/// An intervention the kernel never received is neither carried out later
/// nor recorded, though an earlier one of the same kind is.
#[tokio::test]
async fn an_intervention_the_kernel_did_not_carry_out_is_dropped() {
    let (published, entry) = one_at_its_item(3_000).await;
    for action in ["suspension", "resumption"] {
        let done = published.act(&format!("{entry}/{action}")).await;
        assert_eq!(done.status(), StatusCode::OK);
    }
    let pool = &published.instance.database.pool;
    // A request lost on its way to the kernel, which no request can stage.
    sqlx::query(
        "INSERT INTO interventions
           (organization_id, intervention_id, entry_id, attempt_id, kind, actor, actor_id,
            kernel_key, asked_at)
         SELECT organization_id, gen_random_uuid(), entry_id, attempt_id, kind, actor, actor_id,
                'never-received', $1
         FROM interventions WHERE kind = 'suspension'",
    )
    .bind(OffsetDateTime::now_utc())
    .execute(pool)
    .await
    .expect("the suspension asked for");

    settle(&published).await;

    assert_eq!(
        audited(&published, "attempt.suspend", "staff_member").await,
        1
    );
    assert_eq!(published.attempts(None).await, [AttemptState::InProgress]);
}

/// Every intervention in a closed examination is refused.
#[tokio::test]
async fn no_attempt_of_a_closed_examination_is_intervened_in() {
    let published = each_admitted(Published::with_entries(1).await).await;
    let entry: EntryId = published.entry();
    assert_eq!(published.close().await.status(), StatusCode::OK);

    for (path, body) in [
        ("suspension", json!({})),
        ("resumption", json!({})),
        ("time", json!({ "seconds": 60 })),
    ] {
        for path in [path.to_owned(), format!("entries/{entry}/{path}")] {
            let refused = grant(&published, &path, &body).await;
            assert_eq!(conflict(&refused), "examination_closed", "{path}");
        }
    }
    let refused = published.act(&format!("entries/{entry}/termination")).await;
    assert_eq!(conflict(&refused), "examination_closed");
}
