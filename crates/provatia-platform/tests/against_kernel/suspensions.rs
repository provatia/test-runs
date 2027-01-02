//! An examination suspended as a whole while its admission would end, as for a
//! fire alarm: whoever had not started starts once it is resumed.

use std::time::Duration;

use provatia_platform::access::Role;
use reqwest::StatusCode;
use serde_json::{Value, json};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::support::{Published, from_now, open_window, pass, timed_package, within, work_done};

/// The time that `value` holds at `pointer`.
fn time_at(value: &Value, pointer: &str) -> OffsetDateTime {
    let time = value.pointer(pointer).and_then(Value::as_str);
    let time = time.unwrap_or_else(|| panic!("{pointer} of {value}"));
    OffsetDateTime::parse(time, &Rfc3339).expect("an RFC 3339 time")
}

/// Checks that `moved` is `minutes`, but for the seconds the test took.
fn assert_minutes(moved: time::Duration, minutes: i64) {
    let expected = time::Duration::minutes(minutes)..time::Duration::minutes(minutes + 1);
    assert!(expected.contains(&moved), "{moved} for {minutes} minutes");
}

/// Passes `minutes`, and has the queue end every admission that ends by then.
async fn pass_minutes(published: &Published, minutes: i64) {
    pass(&published.instance, time::Duration::minutes(minutes)).await;
    work_done(&published.instance, "closes").await;
}

/// The body of the examination's request `act`, which succeeds.
async fn done(published: &Published, act: &str) -> Value {
    published.act(act).await.json_with(StatusCode::OK)
}

/// platform/invigilation#Fire alarm at the end of admission
#[tokio::test]
async fn whoever_had_not_started_before_a_suspension_starts_after_it() {
    let published = Published::of_package(&timed_package(1..=1, 3_000), 4).await;
    let [begun, admitted, waiting, coming] = [0, 1, 2, 3].map(|place| published.codes[place].0);
    published.started(begun).await;
    let at_start = published.enter(admitted).await;
    assert_eq!(published.admit(admitted).await.status(), StatusCode::OK);
    let at_door = published.enter(waiting).await;
    pass(&published.instance, time::Duration::minutes(230)).await;
    done(&published, "suspension").await;

    pass_minutes(&published, 20).await;

    let counts = format!(
        "/v1/examinations/{}/observation/counts",
        published.examination
    );
    let counts = (published.instance.read(&counts, &published.session)).await;
    let count = ["waiting", "not_started", "still_to_come"].map(|count| counts[count].clone());
    assert_eq!(count, [json!(1), json!(1), json!(1)], "{counts}");
    let late = published.enter(coming).await;
    for entry in [waiting, coming] {
        let let_in = published.admit(entry).await;
        assert_eq!(let_in.status(), StatusCode::OK, "{}", let_in.text());
    }
    let refused = published.start(&late).await;
    let refused = refused.json_with(StatusCode::CONFLICT);
    assert_eq!(refused["code"], "examination_suspended");
    let before = published.read().await;

    // The queue looks for admissions that have ended as it is resumed.
    let (resumed, ()) = tokio::join!(
        done(&published, "resumption"),
        work_done(&published.instance, "closes")
    );

    let after = published.read().await;
    assert_minutes(
        time_at(&after, "/closes_at") - time_at(&before, "/closes_at"),
        20,
    );
    assert_eq!(resumed["closes_at"], after["closes_at"]);
    for token in [&at_start, &at_door, &late] {
        let started = published.start(token).await;
        assert_eq!(started.status(), StatusCode::OK, "{}", started.text());
    }
    let administrator = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;
    let trail = format!("/v1/audit-records?resource={}", published.examination);
    let trail = published.instance.read(&trail, &administrator).await;
    let [.., resumption, change] = trail["data"].as_array().expect("the records").as_slice() else {
        panic!("too few records: {trail}");
    };
    assert_eq!(resumption["action"], "examination.resume");
    assert_eq!(change["action"], "examination.update");
    assert_eq!(change["actor"], resumption["actor"]);
    assert_eq!(
        change["changes"],
        json!([{
            "field": "/closes_at",
            "before": before["closes_at"],
            "after": after["closes_at"],
        }])
    );
}

/// platform/invigilation#Suspension that nobody ends
#[tokio::test]
async fn an_examination_that_nobody_resumes_closes_a_day_after_its_admission() {
    let published = Published::with_entries(2).await;
    let (admitted, coming) = (published.codes[0].0, published.codes[1].0);
    let token = published.enter(admitted).await;
    assert_eq!(published.admit(admitted).await.status(), StatusCode::OK);
    done(&published, "suspension").await;

    pass_minutes(&published, (4 + 23) * 60).await;

    assert_eq!(published.read().await["state"], "published");
    published.enter(coming).await;
    pass(&published.instance, time::Duration::hours(1)).await;
    within(Duration::from_secs(60), || async {
        published.read().await["state"] == "closed"
    })
    .await;
    let refused = published.start(&token).await;
    assert_eq!(refused.status(), StatusCode::UNAUTHORIZED);
}

/// platform/attempt-settings#Additional time in a suspension
#[tokio::test]
async fn whoever_may_start_after_a_suspension_is_told_among_those_cut_short() {
    let mut members = open_window();
    members["ends_at"] = json!(from_now(time::Duration::hours(5)));
    let content = timed_package(1..=1, 3_000);
    let published = Published::by_administrator((&content, 1), &members).await;
    let (instance, session) = (&published.instance, &published.session);
    let entry = format!(
        "/v1/examinations/{}/entries/{}",
        published.examination,
        published.entry()
    );
    let given = json!({ "additional_seconds": { "timed": 1_500 } });
    let given = instance.patch(&entry, session, &given).await;
    let given = given.json_with(StatusCode::OK);
    let record = given["candidate_record"].as_str().expect("the record");
    pass(instance, time::Duration::minutes(230)).await;
    done(&published, "suspension").await;

    pass_minutes(&published, 20).await;

    let held = published.read().await;
    assert_eq!(held["cut_short"]["entries"], 1, "{held}");
    assert_minutes(
        time_at(&held, "/cut_short/finishes_at") - time_at(&held, "/closes_at"),
        20 + 75,
    );
    let times = format!("/v1/candidate-records/{record}/additional-times");
    let times = instance.read(&times, session).await;
    assert_eq!(times["data"][0]["cut_short_at"], held["ends_at"], "{times}");
}

/// The queue comes back to a suspended examination as its held admission ends:
/// due before, it would look again and again, and find nothing to end.
#[tokio::test]
async fn the_queue_looks_for_the_end_of_a_held_admission_as_it_comes() {
    let published = Published::with_entries(1).await;
    let pool = &published.instance.database.pool;
    let due = || async {
        let due = sqlx::query_scalar("SELECT due_at FROM queued_work WHERE kind = 'closes'");
        due.fetch_one(pool).await.expect("the end is queued")
    };
    let at_work = time::Duration::seconds(10);
    done(&published, "suspension").await;

    pass_minutes(&published, 4 * 60 + 1).await;

    let closes_at = time_at(&published.read().await, "/closes_at");
    assert!(closes_at < OffsetDateTime::now_utc());
    let held: OffsetDateTime = due().await;
    assert_eq!(held, closes_at + time::Duration::hours(24) + at_work);

    let ends_at = closes_at + time::Duration::hours(6);
    let given = json!({ "ends_at": ends_at.format(&Rfc3339).expect("a time") });
    let changed = published.change(&given).await;
    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
    work_done(&published.instance, "closes").await;
    assert_eq!(due().await, ends_at + at_work);
}

/// platform/invigilation#Rooms in a suspension
#[tokio::test]
async fn a_suspension_moves_the_hours_of_the_rooms_that_were_open_in_it() {
    let hours = [("Aula", 0, 1), ("Hall", 0, 2), ("Library", 2, 3)];
    let published = Published::in_rooms(&["Aula", "Hall", "Library", "Lab 4"], &hours).await;
    let [of_aula, of_hall, ..] = [0, 1].map(|place| published.codes[place].1.clone());
    pass_minutes(&published, 60).await;
    done(&published, "suspension").await;

    pass_minutes(&published, 90).await;

    for (code, is_closed) in [(&of_aula, true), (&of_hall, false)] {
        let entered = published.instance.enter(code).await;
        let entered = entered.json_with(StatusCode::CREATED);
        assert_eq!(entered["candidate_entry"]["admission_closed"], is_closed);
    }
    let before = published.read().await;
    done(&published, "resumption").await;
    let after = published.read().await;
    let moved = |pointer: &str| time_at(&after, pointer) - time_at(&before, pointer);
    assert_minutes(moved("/closes_at"), 90);
    let rooms = before["rooms"].as_array().expect("the rooms");
    for (index, room) in rooms.iter().enumerate() {
        let by = match room["name"].as_str() {
            Some("Aula") => 0,
            Some("Hall") => 90,
            Some("Library") => 30,
            _ => continue,
        };
        assert_minutes(moved(&format!("/rooms/{index}/closes_at")), by);
    }
}

/// platform/invigilation#Second suspension
#[tokio::test]
async fn each_suspension_moves_the_hour_that_staff_state_meanwhile() {
    let published = Published::with_entries(1).await;
    let token = published.enter(published.entry()).await;
    assert_eq!(
        published.admit(published.entry()).await.status(),
        StatusCode::OK
    );
    let stated = published.read().await;
    pass(&published.instance, time::Duration::minutes(235)).await;
    for minutes in [10, 15] {
        done(&published, "suspension").await;
        pass_minutes(&published, minutes).await;
        done(&published, "resumption").await;
    }
    let twice = published.read().await;
    let passed = time::Duration::minutes(235 + 25);
    assert_minutes(
        time_at(&twice, "/closes_at") + passed - time_at(&stated, "/closes_at"),
        25,
    );

    done(&published, "suspension").await;
    let given = from_now(time::Duration::minutes(30));
    let changed = published.change(&json!({ "closes_at": given })).await;
    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
    pass_minutes(&published, 40).await;
    let resumed = done(&published, "resumption").await;

    let given = json!({ "closes_at": given });
    let passed = time::Duration::minutes(40);
    assert_minutes(
        time_at(&resumed, "/closes_at") + passed - time_at(&given, "/closes_at"),
        40,
    );
    let start = published.start(&token).await;
    assert_eq!(start.status(), StatusCode::OK, "{}", start.text());
}
