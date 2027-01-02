//! Observing an examination whose attempts are open in the kernel.

use std::time::{Duration, Instant};

use provatia_kernel_client::AttemptId;
use provatia_platform::id::EntryId;
use provatia_test_cat_engine::{CLIENT_SECRET, Injection, Operation, TestCatEngine};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::left_out_outcomes::presented;
use crate::publications::{Draft, credentials};
use crate::release_at_completion::started;
use crate::support::{
    Published, adaptive_package, end, from_now, open_window, pass, sectioned, taken_attempt,
    timed_package, within,
};

/// Answers the choice of the item `I1` of `attempt` as its candidate, who
/// holds `token`.
async fn answer_first_item(token: &str, attempt: &str) {
    let view = provatia_kernel_testing::move_to_item(token, attempt, "I1").await;
    provatia_kernel_testing::send_as_candidate(
        token,
        Method::POST,
        &["v1", "attempts", attempt, "items", "I1", "responses"],
        Some(json!({
            "save": "save-1",
            "revision": view["revision"],
            "responses": { "RESPONSE": { "base": { "identifier": "A" } } },
        })),
    )
    .await;
}

/// platform/invigilation#Examination in progress
#[tokio::test]
async fn each_admitted_entry_is_observed_with_its_attempt_and_no_content() {
    let published = Published::of_package(&timed_package(1..=2, 3_000), 30).await;
    let admitted = &published.codes[..28];
    let waiting = published.codes[28].0;
    let mut first = None;
    for (entry, _) in admitted {
        let token = published.started(*entry).await;
        first.get_or_insert(token);
    }
    published.enter(waiting).await;
    let (token, attempt) = taken_attempt(&published, &first.expect("an entry")).await;
    answer_first_item(&token, &attempt).await;

    let observed = published.observe().await;

    let entries = observed["data"].as_array().expect("the entries");
    assert_eq!(entries.len(), 30);
    let in_state = |state: &str| -> Vec<&Value> {
        entries
            .iter()
            .filter(|entry| entry["state"] == state)
            .collect()
    };
    assert_eq!(in_state("waiting").len(), 1);
    assert_eq!(in_state("absent").len(), 1);
    assert_eq!(in_state("admitted").len(), 28);
    for entry in in_state("admitted") {
        let observed = &entry["attempt"];
        assert_eq!(observed["state"], "in_progress", "{entry}");
        let responded = u64::from(observed["id"] == attempt);
        assert_eq!(observed["items_responded"], responded, "{entry}");
        assert_eq!(observed["items_presented"], responded, "{entry}");
        assert_eq!(observed["remaining_times"][0]["identifier"], "timed");
        let left = observed["remaining_times"][0]["seconds"].as_f64();
        assert!(left.is_some_and(|left| left <= 3_000.0), "{entry}");
    }
    for entry in in_state("waiting").into_iter().chain(in_state("absent")) {
        assert_eq!(entry.get("attempt"), None, "{entry}");
    }
    let text = observed.to_string();
    for content in ["Question", "Test timed", "Yes", "title"] {
        assert!(!text.contains(content), "{content} in {text}");
    }
}

/// platform/invigilation#Those who stand one way
#[tokio::test]
async fn an_observation_of_those_suspended_lists_them_alone_and_counts_each_standing() {
    let published = Published::of_package(&timed_package(1..=2, 3_000), 30).await;
    let (started, waiting) = published.codes.split_at(29);
    for (entry, _) in started {
        published.started(*entry).await;
    }
    published.enter(waiting[0].0).await;
    let suspended = started[0].0;
    let answer = published
        .act(&format!("entries/{suspended}/suspension"))
        .await;
    assert_eq!(answer.status(), StatusCode::OK);
    let path = format!("/v1/examinations/{}/observation", published.examination);

    let observed = published
        .instance
        .read(&format!("{path}?standing=suspended"), &published.session)
        .await;
    let counts = published
        .instance
        .read(&format!("{path}/counts"), &published.session)
        .await;

    let observed = observed["data"].as_array().expect("the entries");
    assert_eq!(observed.len(), 1, "{observed:?}");
    assert_eq!(observed[0]["id"], suspended.to_string());
    assert_eq!(observed[0]["attempt"]["state"], "suspended");
    assert_eq!(
        counts,
        json!({
            "waiting": 1, "waiting_to_go_on": 0, "suspended": 1, "on_break": 0, "cut_off": 0, "awaiting_engine": 0, "writing": 28,
            "not_started": 0, "absent": 0, "still_to_come": 0, "refused": 0, "completed": 0, "may_start_again": 0,
            "may_cancel_result": 0, "withdrawn": 0,
            "examination_suspended": false, "cut_short": 0,
            "longest_remaining_seconds": counts["longest_remaining_seconds"],
            "timed_units": ["timed"],
        })
    );
    let longest = counts["longest_remaining_seconds"].as_f64();
    assert!(
        longest.is_some_and(|longest| longest > 2_900.0 && longest <= 3_000.0),
        "{counts}"
    );
}

/// platform/invigilation#Most time left at another computer
#[tokio::test]
async fn the_most_time_left_is_that_of_a_candidate_who_waits_at_another_computer() {
    let published = Published::of_package(&timed_package(1..=2, 3_000), 2).await;
    for (entry, _) in &published.codes {
        published.started(*entry).await;
    }
    let entry = published.entry();
    let path = format!("/v1/examinations/{}", published.examination);
    let granted = (published.instance)
        .post(
            &format!("{path}/entries/{entry}/time"),
            &published.session,
            &json!({ "seconds": 600 }),
        )
        .await;
    assert_eq!(granted.status(), StatusCode::OK, "{}", granted.text());
    published.enter(entry).await;

    let path = format!("{path}/observation/counts");
    let counts = published.instance.read(&path, &published.session).await;

    assert_eq!(counts["waiting"], 1, "{counts}");
    let longest = counts["longest_remaining_seconds"].as_f64();
    assert!(longest.is_some_and(|longest| longest > 3_500.0), "{counts}");
}

/// platform/invigilation#Attempt open at another computer
#[tokio::test]
async fn whoever_waits_with_an_attempt_open_is_counted_among_those_who_wait() {
    let published = Published::with_entries(3).await;
    let [writing, moving, new] = [0, 1, 2].map(|place: usize| published.codes[place].0);
    for entry in [writing, moving] {
        published.started(entry).await;
    }
    published.enter(moving).await;
    published.enter(new).await;

    let path = format!(
        "/v1/examinations/{}/observation/counts",
        published.examination
    );
    let counts = published.instance.read(&path, &published.session).await;

    let counted = ["waiting", "waiting_to_go_on", "writing"].map(|member| &counts[member]);
    assert_eq!(counted, [2, 1, 1], "{counts}");
}

/// platform/invigilation#CAT engine that fails
#[tokio::test]
async fn whoever_waits_for_an_engine_that_fails_stands_apart_from_those_who_write() {
    let engine = TestCatEngine::start().await;
    let draft = Draft::entering(&adaptive_package(&engine), 2).await;
    let published = draft
        .published_with(&credentials(&engine, CLIENT_SECRET))
        .await;
    let (_, token, attempt) = started(&published, 0).await;
    presented(&token, &attempt, "A1").await;
    let failure = Injection::Status(StatusCode::SERVICE_UNAVAILABLE);
    engine.inject_always(Operation::CreateSession, failure);
    let held = published.codes[1].0;
    published.started(held).await;
    let path = format!("/v1/examinations/{}/observation", published.examination);
    let read = async |of: &str| -> Value {
        let path = format!("{path}{of}");
        published.instance.read(&path, &published.session).await
    };

    within(Duration::from_secs(30), async || {
        read("/counts").await["awaiting_engine"] == 1
    })
    .await;

    assert_eq!(read("/counts").await["writing"], 1);
    let listed = read("?standing=awaiting_engine").await;
    let listed = listed["data"].as_array().expect("the entries");
    assert_eq!(listed.len(), 1, "{listed:?}");
    assert_eq!(listed[0]["id"], held.to_string());
    assert!(listed[0]["attempt"]["cat_engine_failed_at"].is_string());
    let others = read("?standing=writing").await;
    let others = others["data"].as_array().expect("the entries");
    assert_eq!(others.len(), 1, "{others:?}");
    assert_eq!(others[0]["id"], published.codes[0].0.to_string());
    assert_eq!(others[0]["attempt"].get("cat_engine_failed_at"), None);
}

/// The kernel's clock is not moved from here, so that the test takes the 90
/// seconds after which a candidate is cut off.
///
/// platform/invigilation#Network gone in the middle of an examination
/// platform/invigilation#Cut off in the record and the report
#[tokio::test]
async fn a_candidate_of_whom_nothing_is_heard_stands_apart_until_they_are_and_in_the_report() {
    let published = Published::of_package(&timed_package(1..=2, 3_000), 2).await;
    let (_, silent_token, silent) = started(&published, 0).await;
    let (_, token, attempt) = started(&published, 1).await;
    let (cut_off, connected) = (published.codes[0].0, published.codes[1].0);
    let path = format!("/v1/examinations/{}", published.examination);
    let read = async |of: &str| -> Value {
        let path = format!("{path}/{of}");
        published.instance.read(&path, &published.session).await
    };
    let ask = async |token: &str, attempt: &str| {
        let state = &["v1", "attempts", attempt, "state"];
        provatia_kernel_testing::send_as_candidate(token, Method::GET, state, None).await
    };
    let silences = |happenings: &Value, kind: &str| -> Vec<Value> {
        let happenings = happenings["happenings"].as_array().expect("the happenings");
        let of_kind = happenings
            .iter()
            .filter(|happening| happening["type"] == kind);
        of_kind.cloned().collect()
    };

    within(Duration::from_secs(150), async || {
        ask(&token, &attempt).await;
        read("observation/counts").await["cut_off"] == 1
    })
    .await;

    assert_eq!(read("observation/counts").await["writing"], 1);
    let listed = read("observation?standing=cut_off").await;
    let listed = listed["data"].as_array().expect("the entries");
    assert_eq!(listed.len(), 1, "{listed:?}");
    assert_eq!(listed[0]["id"], cut_off.to_string());
    let since = &listed[0]["attempt"]["last_heard_at"];
    assert!(since.is_string(), "{listed:?}");
    let others = read("observation?standing=writing").await;
    assert_eq!(others["data"][0]["id"], connected.to_string());
    assert_eq!(others["data"][0]["attempt"].get("last_heard_at"), None);

    ask(&silent_token, &silent).await;
    within(Duration::from_secs(30), async || {
        read("observation/counts").await["writing"] == 2
    })
    .await;
    let record = read(&format!("entries/{cut_off}/record")).await;
    let told = silences(&record, "reconnected");
    assert_eq!(told.len(), 1, "{record}");
    assert_eq!(told[0]["actor"], "candidate");
    assert_eq!(&told[0]["last_heard_at"], since);

    for (token, attempt) in [(&silent_token, &silent), (&token, &attempt)] {
        end(token, attempt).await;
    }
    assert_eq!(published.close().await.status(), StatusCode::OK);
    published.completed(2).await;
    let report = read("report").await;
    let reported = silences(&report, "attempt.cut_off");
    assert_eq!(reported.len(), 1, "{report}");
    assert_eq!(reported[0]["entry"], cut_off.to_string());
    assert_eq!(&reported[0]["occurred_at"], since);
    assert_eq!(reported[0]["ended_at"], told[0]["occurred_at"]);
    assert_eq!(reported[0]["ended_by"], "candidate");
    assert_eq!(read("incidents").await["data"], json!([]));
}

/// platform/invigilation#Started late before a common end
/// platform/invigilation#Time granted before a common end
#[tokio::test]
async fn nobody_has_more_time_left_than_until_the_end_of_the_examination() {
    let mut members = open_window();
    members["closes_at"] = json!(from_now(time::Duration::minutes(10)));
    members["ends_at"] = json!(from_now(time::Duration::minutes(20)));
    let without_limit = provatia_service_testing::content::files();
    for (files, limited) in [(timed_package(1..=2, 3_000), true), (without_limit, false)] {
        let published = Published::of_members((&files, 1), &members).await;
        let entry = published.entry();
        published.started(entry).await;
        let path = format!("/v1/examinations/{}", published.examination);
        if limited {
            let granted = published
                .instance
                .post(
                    &format!("{path}/entries/{entry}/time"),
                    &published.session,
                    &json!({ "seconds": 300 }),
                )
                .await;
            assert_eq!(granted.status(), StatusCode::OK, "{}", granted.text());
        }

        let read = async |of: &str| -> Value {
            let path = format!("{path}/{of}");
            published.instance.read(&path, &published.session).await
        };
        let listed = read("observation").await["data"][0]["attempt"].clone();
        let alone = read(&format!("entries/{entry}/observation")).await["attempt"].clone();
        let counts = read("observation/counts").await;
        // A test without a time limit loses none at the end.
        let cut_short = [&listed, &alone, &counts].map(|read| &read["cut_short"]);
        assert_eq!(
            json!(cut_short),
            json!([limited, limited, i64::from(limited)])
        );

        let mut times = vec![
            &listed["seconds_left"],
            &alone["seconds_left"],
            &counts["longest_remaining_seconds"],
        ];
        if limited {
            times.push(&listed["remaining_times"][0]["seconds"]);
        }
        for left in times {
            assert!(
                left.as_f64()
                    .is_some_and(|left| left > 1_100.0 && left <= 1_200.0),
                "{listed}, {alone}, {counts}"
            );
        }
    }
}

/// platform/invigilation#Admitted and not started
#[tokio::test]
async fn an_entry_admitted_and_not_started_is_not_counted_as_writing() {
    let published = Published::with_entries(2).await;
    for (entry, _) in &published.codes {
        published.enter(*entry).await;
    }
    let admitted = published.admit(published.codes[0].0).await;
    assert_eq!(admitted.status(), StatusCode::OK);

    let path = format!(
        "/v1/examinations/{}/observation/counts",
        published.examination
    );
    let counts = published.instance.read(&path, &published.session).await;

    assert_eq!(
        counts,
        json!({
            "waiting": 1, "waiting_to_go_on": 0, "suspended": 0, "on_break": 0, "cut_off": 0, "awaiting_engine": 0, "writing": 0, "not_started": 1,
            "absent": 0, "still_to_come": 0, "refused": 0, "completed": 0,
            "may_start_again": 0, "may_cancel_result": 0, "withdrawn": 0, "examination_suspended": false,
            "cut_short": 0, "timed_units": [],
        })
    );
}

/// platform/invigilation#Rooms one after the other
#[tokio::test]
async fn whoever_is_absent_is_still_to_come_while_the_hours_of_their_room_run() {
    let rooms = ["Lab 2", "Lab 3", "Lab 3", "Lab 4", ""];
    let hours = [("Lab 2", 0, 1), ("Lab 3", 1, 2)];
    let published = Published::in_rooms(&rooms, &hours).await;
    let path = format!(
        "/v1/examinations/{}/observation/counts",
        published.examination
    );
    let of_absent = async |query: &str| {
        let path = format!("{path}{query}");
        let counts = published.instance.read(&path, &published.session).await;
        [counts["absent"].clone(), counts["still_to_come"].clone()]
    };

    assert_eq!(of_absent("").await, [5, 3]);
    assert_eq!(of_absent("?room=Lab%203").await, [2, 0]);
    pass(&published.instance, time::Duration::hours(1)).await;
    assert_eq!(of_absent("").await, [5, 4]);
    assert_eq!(of_absent("?room=Lab%202").await, [1, 0]);
}

/// platform/invigilation#Second attempt left
#[tokio::test]
async fn whoever_has_an_attempt_left_may_start_again_while_their_code_is_accepted() {
    let mut members = open_window();
    members["attempt_limit"] = json!(2);
    let files = provatia_service_testing::content::files();
    let published = Published::of_members((&files, 3), &members).await;
    let [once, twice, terminated] = [0, 1, 2].map(|place: usize| published.codes[place].0);
    published.started(terminated).await;
    let answer = published
        .act(&format!("entries/{terminated}/termination"))
        .await;
    assert_eq!(answer.status(), StatusCode::OK, "{}", answer.text());
    for (entry, completed) in [(once, 2), (twice, 3), (twice, 3)] {
        let entered = published.started(entry).await;
        let (token, attempt) = taken_attempt(&published, &entered).await;
        end(&token, &attempt).await;
        published.completed(completed).await;
    }
    let path = format!(
        "/v1/examinations/{}/observation/counts",
        published.examination
    );
    let completed = async || {
        let counts = published.instance.read(&path, &published.session).await;
        [
            counts["completed"].clone(),
            counts["may_start_again"].clone(),
        ]
    };

    assert_eq!(completed().await, [3, 1]);
    pass(&published.instance, time::Duration::hours(4)).await;
    assert_eq!(completed().await, [3, 0]);
}

/// An invigilator who intervenes sees what it did at once, though the
/// attempts shown are those of the last reading for 2 seconds.
#[tokio::test]
async fn an_observation_shows_an_admission_and_an_intervention_at_once() {
    let published = Published::with_entries(2).await;
    let [first, second] = [published.codes[0].0, published.codes[1].0];
    let mut tokens = Vec::new();
    for entry in [first, second] {
        tokens.push(published.enter(entry).await);
    }
    let states = async || -> Vec<Value> {
        let observed = published.observe().await;
        let entries = observed["data"].as_array().expect("the entries");
        entries
            .iter()
            .map(|entry| entry["attempt"]["state"].clone())
            .collect()
    };

    assert_eq!(published.admit(first).await.status(), StatusCode::OK);
    assert_eq!(published.start(&tokens[0]).await.status(), StatusCode::OK);
    assert_eq!(states().await, [json!("in_progress"), Value::Null]);
    assert_eq!(published.admit(second).await.status(), StatusCode::OK);
    assert_eq!(published.start(&tokens[1]).await.status(), StatusCode::OK);
    assert_eq!(states().await, ["in_progress", "in_progress"]);
    let suspended = published.act(&format!("entries/{first}/suspension")).await;
    assert_eq!(suspended.status(), StatusCode::OK);
    assert_eq!(states().await, ["suspended", "in_progress"]);
}

/// platform/invigilation#Attempt suspended in the kernel
#[tokio::test]
async fn an_observation_shows_what_the_kernel_held_2_seconds_before_at_most() {
    let published = Published::with_entries(1).await;
    let entry = published.entry();
    published.started(entry).await;
    let observed = published.observe().await;
    let attempt = observed["data"][0]["attempt"]["id"]
        .as_str()
        .expect("an open attempt");
    published
        .kernel
        .suspend_attempt(
            &AttemptId::from(attempt.to_owned()),
            None,
            None,
            "suspend-1",
        )
        .await
        .expect("the attempt is suspended");
    let suspended = Instant::now();
    loop {
        let asked = suspended.elapsed();
        let observed = published.observe().await;
        if observed["data"][0]["attempt"]["state"] == "suspended" {
            break;
        }
        assert!(asked < Duration::from_secs(2), "{observed}");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

/// The screen of one entry asks for it alone.
#[tokio::test]
async fn an_entry_is_observed_alone_as_its_examination_lists_it() {
    let published = Published::of_package(&timed_package(1..=2, 3_000), 2).await;
    let [admitted, absent] = [published.codes[0].0, published.codes[1].0];
    published.started(admitted).await;
    let alone = async |entry: EntryId| {
        let path = format!(
            "/v1/examinations/{}/entries/{entry}/observation",
            published.examination
        );
        published.instance.read(&path, &published.session).await
    };

    let observed = published.observe().await;

    for (index, entry) in [admitted, absent].into_iter().enumerate() {
        let mut observed = observed["data"][index].clone();
        let mut alone = alone(entry).await;
        // The time left has run since.
        for seen in [&mut observed, &mut alone] {
            if let Some(attempt) = seen["attempt"].as_object_mut() {
                attempt.remove("seconds_left").expect("the time left");
                let left = attempt.remove("remaining_times").expect("the times");
                assert_eq!(left[0]["identifier"], "timed");
            }
        }
        assert_eq!(alone, observed);
    }
}

/// platform/invigilation#Attempt in a timed section
#[tokio::test]
async fn an_attempt_is_observed_with_the_time_left_in_the_test_and_in_its_section() {
    let files = sectioned(&timed_package(1..=2, 2_400), 600);
    let published = Published::of_package(&files, 1).await;
    let entry_token = published.started(published.entry()).await;
    let (token, attempt) = taken_attempt(&published, &entry_token).await;
    provatia_kernel_testing::move_to_item(&token, &attempt, "I1").await;

    let observed = published.observe().await;

    let times = observed["data"][0]["attempt"]["remaining_times"]
        .as_array()
        .expect("the times");
    let left = |unit: &str| {
        times
            .iter()
            .find(|time| time["identifier"] == unit)
            .and_then(|time| time["seconds"].as_f64())
            .expect("the unit's time")
    };
    assert_eq!(times.len(), 2, "{times:?}");
    assert!((2_340.0..=2_400.0).contains(&left("timed")), "{times:?}");
    assert!((540.0..=600.0).contains(&left("S1")), "{times:?}");
}
