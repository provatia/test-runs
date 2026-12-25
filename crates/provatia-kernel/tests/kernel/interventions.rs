//! A client's interventions in an attempt: suspending and resuming it,
//! granting time, and terminating it, with the trail they leave and the
//! waiting requests they wake, and a start that returns a suspended
//! attempt.

use std::time::{Duration, Instant};

use reqwest::StatusCode;
use serde_json::{Value, json};
use time::OffsetDateTime;

use provatia_service_testing::LoggedStatement;

use crate::support::documents::timed_planets;
use crate::support::{
    CANDIDATE, CandidateAttempt, Checked, Tenant, WAIT_SECONDS, attempt_uuid, choice, intervene,
    seconds_left,
};

/// The scopes of a client that also follows the event log.
const OBSERVING: [&str; 7] = [
    "content:read",
    "content:write",
    "deliveries:write",
    "attempts:read",
    "attempts:write",
    "results:read",
    "events:read",
];

/// The attempt after the intervention `action`, which must succeed.
async fn intervened(attempt: &CandidateAttempt, action: &str) -> Value {
    let response = intervene(&attempt.tenant.client, &attempt.id, action, None).await;
    assert_eq!(response.status, StatusCode::OK, "{}", response.text());
    response.json()
}

/// An attempt of the planets test, which allows 30 minutes, whose first item
/// the candidate retrieves.
async fn timed() -> CandidateAttempt {
    let attempt = CandidateAttempt::start_of_package(&timed_planets(
        r#"<qti-time-limits max-time="1800"/>"#,
        "",
    ))
    .await;
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    attempt
}

/// kernel/attempts#Incident during an examination
/// kernel/candidate-session#Time while suspended
#[tokio::test]
async fn a_suspended_attempt_resumes_with_the_time_it_had_left() {
    let attempt = timed().await;
    let suspended = intervened(&attempt, "suspension").await;
    assert_eq!(suspended["state"], "suspended");
    let left = seconds_left(&suspended, "planets");
    assert!((1_700.0..1_800.0).contains(&left), "{suspended}");
    // A deadline would complete the attempt once its 30 minutes passed,
    // longer than a test may wait, so the test reads that none is kept.
    let database = attempt.tenant.database();
    let deadlines: i64 = sqlx::query_scalar("SELECT count(*) FROM attempt_deadlines")
        .fetch_one(&database)
        .await
        .expect("the deadlines are counted");
    assert_eq!(
        deadlines, 0,
        "no time runs out while the attempt is suspended"
    );

    // The kernel's clock runs on while the attempt stands still.
    // The passage of time is the scenario's condition, so the test sleeps.
    tokio::time::sleep(Duration::from_secs(1)).await;
    let read = attempt
        .tenant
        .client
        .get(&format!("/v1/attempts/{}", attempt.id))
        .await
        .json();
    assert_eq!(
        seconds_left(&read, "planets"),
        left,
        "a suspended attempt's time stands still"
    );

    let resuming = Instant::now();
    let resumed = intervened(&attempt, "resumption").await;
    let since = resuming.elapsed().as_secs_f64();
    assert_eq!(resumed["state"], "in_progress");
    let after = seconds_left(&resumed, "planets");
    assert!(
        after <= left && left - after <= since + 0.001,
        "the attempt resumes with {left} s left, not {after} s"
    );
    let view = attempt.item().await;
    assert_eq!(
        (view.status, &view.json()["item"]),
        (StatusCode::OK, &json!("I1"))
    );
    assert!(seconds_left(&view.json(), "planets") <= after);
}

/// kernel/attempts#Candidate save while suspended
#[tokio::test]
async fn a_suspended_attempt_refuses_every_candidate_request_but_reading_its_state() {
    let attempt = CandidateAttempt::start().await;
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    let saved = attempt.save("I1", "save-1", 0, "ChoiceA").await;
    assert_eq!(saved.status, StatusCode::OK);
    intervened(&attempt, "suspension").await;
    // No answer to the candidate shows a suspended attempt's item sessions,
    // so the test reads them.
    let before = sqlx::query_scalar::<_, Value>(
        "SELECT to_jsonb(item_sessions) FROM item_sessions WHERE attempt_id = $1",
    )
    .bind(attempt_uuid(&attempt.id))
    .fetch_all(&attempt.tenant.database())
    .await
    .expect("the item sessions are read");

    for refused in [
        attempt.save("I1", "save-2", 1, "ChoiceB").await,
        attempt.item().await,
        attempt.move_from("I1", "next").await,
        attempt.submit("I1", 1).await,
        attempt.end().await,
    ] {
        assert_eq!(
            (refused.status, refused.code()),
            (StatusCode::CONFLICT, json!("attempt_suspended")),
            "{}",
            refused.text()
        );
    }
    let after = sqlx::query_scalar::<_, Value>(
        "SELECT to_jsonb(item_sessions) FROM item_sessions WHERE attempt_id = $1",
    )
    .bind(attempt_uuid(&attempt.id))
    .fetch_all(&attempt.tenant.database())
    .await
    .expect("the item sessions are read");
    assert_eq!(after, before, "the refused requests change nothing");
    let state = attempt.follow(None, 0).await;
    assert_eq!(state["state"], "suspended");
    let repeated = attempt.save("I1", "save-1", 0, "ChoiceA").await;
    assert_eq!(
        repeated.status,
        StatusCode::OK,
        "a save applied before the suspension is acknowledged again"
    );
}

/// kernel/attempts#Resuming a completed attempt
#[tokio::test]
async fn an_attempt_is_suspended_only_in_progress_and_resumed_only_suspended() {
    let attempt = CandidateAttempt::start().await;
    let refused = intervene(&attempt.tenant.client, &attempt.id, "resumption", None).await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::CONFLICT, json!("attempt_not_suspended"))
    );
    intervened(&attempt, "suspension").await;
    let refused = intervene(&attempt.tenant.client, &attempt.id, "suspension", None).await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::CONFLICT, json!("attempt_suspended"))
    );
    intervened(&attempt, "resumption").await;
    assert_eq!(attempt.end().await.status, StatusCode::OK);
    for action in ["resumption", "suspension"] {
        let refused = intervene(&attempt.tenant.client, &attempt.id, action, None).await;
        assert_eq!(
            (refused.status, refused.code()),
            (StatusCode::CONFLICT, json!("attempt_not_in_progress")),
            "{action}"
        );
    }
}

/// Suspension and resumption are recorded as events naming the credential
/// that asked for them.
#[tokio::test]
async fn suspension_and_resumption_are_events_of_the_credential() {
    let attempt = CandidateAttempt::start_with(Tenant::new(&OBSERVING).await).await;
    intervened(&attempt, "suspension").await;
    intervened(&attempt, "resumption").await;
    let client = &attempt.tenant.client;
    let events = client
        .events("attempt.suspended,attempt.resumed", |events| {
            events.len() == 2
        })
        .await;
    let recorded: Vec<(&Value, &Value, &Value, &Value)> = events
        .iter()
        .map(|event| {
            (
                &event["type"],
                &event["actor"]["kind"],
                &event["resource"]["id"],
                &event["state"]["state"],
            )
        })
        .collect();
    assert_eq!(
        recorded,
        [
            (
                &json!("attempt.suspended"),
                &json!("credential"),
                &json!(attempt.id),
                &json!("suspended")
            ),
            (
                &json!("attempt.resumed"),
                &json!("credential"),
                &json!(attempt.id),
                &json!("in_progress")
            ),
        ]
    );
}

/// Grants `seconds` to the timed unit `unit` of `attempt`.
async fn grant(attempt: &CandidateAttempt, unit: &str, seconds: i64) -> Checked {
    attempt
        .tenant
        .client
        .post_json(
            &format!("/v1/attempts/{}/time", attempt.id),
            &json!({ "unit": unit, "seconds": seconds }),
            None,
        )
        .await
}

/// The version, test session, and timers stored for `attempt`, which a
/// refused grant leaves as they were. Every answer reports the time left
/// as the clock runs it down, so the test reads the record.
async fn stored_record(attempt: &CandidateAttempt) -> (i32, Value, Value) {
    sqlx::query_as("SELECT version, test_session, timers FROM attempts WHERE attempt_id = $1")
        .bind(attempt_uuid(&attempt.id))
        .fetch_one(&attempt.tenant.database())
        .await
        .expect("the record is read")
}

/// kernel/attempts#Extra time for one candidate
#[tokio::test]
async fn time_granted_to_the_test_increases_the_time_it_has_left() {
    let attempt = timed().await;
    let before = seconds_left(&attempt.follow(None, 0).await, "planets");
    let granted = grant(&attempt, "planets", 600).await;
    assert_eq!(granted.status, StatusCode::OK, "{}", granted.text());
    let after = seconds_left(&granted.json(), "planets");
    assert!(
        (599.0..=600.0).contains(&(after - before)),
        "{before} s left became {after} s"
    );
    let followed = seconds_left(&attempt.follow(None, 0).await, "planets");
    assert!(
        followed > before + 590.0,
        "the candidate is told {followed} s"
    );

    intervened(&attempt, "suspension").await;
    let suspended = grant(&attempt, "planets", 60).await;
    assert_eq!(
        suspended.status,
        StatusCode::OK,
        "a suspended attempt is granted time"
    );
    let resumed = intervened(&attempt, "resumption").await;
    assert!(
        seconds_left(&resumed, "planets") > after + 50.0,
        "{resumed}"
    );
}

/// Time is granted only to a timed unit of the test with a maximum time,
/// and only while the attempt is open; a refusal changes nothing.
#[tokio::test]
async fn time_granted_to_a_unit_without_a_maximum_or_to_a_completed_attempt_is_refused() {
    let attempt = timed().await;
    let before = stored_record(&attempt).await;
    for unit in ["S1", "I1", "P1", "nowhere"] {
        let refused = grant(&attempt, unit, 60).await;
        assert_eq!(
            (
                refused.status,
                refused.code(),
                &refused.json()["errors"][0]["field"]
            ),
            (
                StatusCode::UNPROCESSABLE_ENTITY,
                json!("invalid_request"),
                &json!("/unit")
            ),
            "{unit}"
        );
    }
    for seconds in [0, 86_401] {
        let invalid = grant(&attempt, "planets", seconds).await;
        assert_eq!(
            (invalid.status, &invalid.json()["errors"][0]["field"]),
            (StatusCode::UNPROCESSABLE_ENTITY, &json!("/seconds")),
            "{seconds} s"
        );
    }
    assert_eq!(stored_record(&attempt).await, before);
    assert_eq!(attempt.end().await.status, StatusCode::OK);
    let refused = grant(&attempt, "planets", 60).await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::CONFLICT, json!("attempt_not_in_progress"))
    );
}

/// The section `S1` holds every item of the test, and its time ends while
/// the candidate is at the first.
///
/// kernel/attempts#Grant to a section that has ended
#[tokio::test]
async fn time_granted_to_a_section_that_has_ended_is_refused() {
    let attempt = CandidateAttempt::start_of_package(&timed_planets(
        "",
        r#"<qti-time-limits max-time="3"/>"#,
    ))
    .await;
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    let granted = grant(&attempt, "S1", 1).await;
    assert_eq!(granted.status, StatusCode::OK, "{}", granted.text());
    let seen = attempt.follow(None, 0).await["version"].as_i64();
    let ended = attempt.follow(seen, WAIT_SECONDS).await;
    assert_eq!(ended["remaining_times"][0]["seconds"], 0.0, "{ended}");
    let before = stored_record(&attempt).await;
    let refused = grant(&attempt, "S1", 600).await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::CONFLICT, json!("timed_unit_ended"))
    );
    assert_eq!(stored_record(&attempt).await, before);
}

/// A grant after which the test's time would end past the end of the year
/// 9999, the latest moment the kernel's clock names, is refused, and the
/// attempt is left as it was; the grants before it, each of a day, add up.
/// The test counts from the grant with the time left in it once the
/// candidate is in it, and with its whole maximum time before.
///
/// kernel/attempts#Grant past the clock's range
#[tokio::test]
async fn a_grant_that_would_end_the_time_past_the_clocks_range_is_refused() {
    let latest =
        OffsetDateTime::from_unix_timestamp(253_402_300_799).expect("the end of the year 9999");
    for entered in [true, false] {
        // The test's time ends two and a half days before that moment, so two
        // grants of a day fit and a third does not.
        let max_time = (latest - OffsetDateTime::now_utc()).whole_seconds() - 216_000;
        let attempt = CandidateAttempt::start_of_package(&timed_planets(
            &format!(r#"<qti-time-limits max-time="{max_time}"/>"#),
            "",
        ))
        .await;
        if entered {
            assert_eq!(attempt.item().await.status, StatusCode::OK);
        }
        for _ in 0..2 {
            let granted = grant(&attempt, "planets", 86_400).await;
            assert_eq!(granted.status, StatusCode::OK, "{}", granted.text());
        }
        let before = stored_record(&attempt).await;
        let refused = grant(&attempt, "planets", 86_400).await;
        assert_eq!(
            (
                refused.status,
                refused.code(),
                &refused.json()["errors"][0]["field"]
            ),
            (
                StatusCode::UNPROCESSABLE_ENTITY,
                json!("invalid_request"),
                &json!("/seconds")
            ),
            "entered: {entered}"
        );
        assert_eq!(stored_record(&attempt).await, before, "entered: {entered}");
    }
}

/// kernel/attempts#Termination by a client
/// kernel/events#Termination by a client
#[tokio::test]
async fn a_terminated_attempt_is_completed_with_the_responses_recorded_so_far() {
    let attempt = CandidateAttempt::start_with(Tenant::new(&OBSERVING).await).await;
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    let saved = attempt.save("I1", "save-1", 0, "ChoiceB").await;
    assert_eq!(saved.status, StatusCode::OK);
    intervened(&attempt, "suspension").await;
    let terminated = intervened(&attempt, "termination").await;
    assert_eq!(terminated["state"], "completed");
    let state = attempt.follow(None, 0).await;
    assert_eq!(
        (&state["state"], &state["position_change"]),
        (&json!("completed"), &json!("terminated"))
    );
    let client = &attempt.tenant.client;
    let result = client
        .get(&format!("/v1/attempts/{}/result", attempt.id))
        .await
        .json();
    assert_eq!(
        (
            &result["items"][0]["responses"],
            &result["test_outcomes"]["SCORE"]
        ),
        (&choice("ChoiceB"), &json!({ "base": { "float": 1.0 } })),
        "the response recorded is processed, though the item was never submitted"
    );
    let completed = client
        .events("attempt.completed", |events| !events.is_empty())
        .await;
    assert_eq!(completed[0]["actor"]["kind"], "credential");
    assert!(completed[0]["actor"]["credential"].is_string());

    let refused = intervene(&attempt.tenant.client, &attempt.id, "termination", None).await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::CONFLICT, json!("attempt_not_in_progress"))
    );
    let save = attempt.save("I1", "save-2", 2, "ChoiceA").await;
    assert_eq!(save.code(), json!("attempt_not_in_progress"));
}

/// The version `state`, the attempt as the candidate follows it, reports.
fn version(state: &Value) -> i64 {
    state["version"]
        .as_i64()
        .unwrap_or_else(|| panic!("{state} has a version"))
}

/// kernel/candidate-session#Suspension while a request waits
/// kernel/candidate-session#State changed before the wait
/// kernel/candidate-session#Request without a wait
#[tokio::test]
async fn suspension_and_resumption_each_advance_the_version_and_wake_the_waiting_request() {
    let attempt = CandidateAttempt::start_logging_statements().await;
    let seen = version(&attempt.follow(None, 0).await);
    let started = Instant::now();
    let (waited, suspended) = tokio::join!(attempt.follow(Some(seen), WAIT_SECONDS), async {
        attempt.state_read(2).await;
        intervened(&attempt, "suspension").await
    });
    assert_eq!(suspended["state"], "suspended");
    assert_eq!(
        (&waited["state"], version(&waited)),
        (&json!("suspended"), seen + 1)
    );
    assert!(
        started.elapsed() < Duration::from_secs(WAIT_SECONDS),
        "the suspension woke the request"
    );

    let started = Instant::now();
    let stale = attempt.follow(Some(seen), WAIT_SECONDS).await;
    assert_eq!(
        (&stale["state"], version(&stale)),
        (&json!("suspended"), seen + 1)
    );
    assert!(
        started.elapsed() < Duration::from_secs(WAIT_SECONDS),
        "a request stating an earlier version returns at once"
    );
    let unwaited = attempt.follow(None, 0).await;
    assert_eq!(version(&unwaited), seen + 1);

    let (waited, _) = tokio::join!(attempt.follow(Some(seen + 1), WAIT_SECONDS), async {
        attempt.state_read(6).await;
        intervened(&attempt, "resumption").await
    });
    assert_eq!(
        (&waited["state"], version(&waited)),
        (&json!("in_progress"), seen + 2)
    );
}

/// kernel/candidate-session#Time granted
/// kernel/candidate-session#Version after granted time
#[tokio::test]
async fn time_granted_advances_the_version_and_wakes_the_waiting_request() {
    let attempt = CandidateAttempt::start_logging_statements_of(&timed_planets(
        r#"<qti-time-limits max-time="1800"/>"#,
        "",
    ))
    .await;
    let before = attempt.follow(None, 0).await;
    let seen = version(&before);
    let started = Instant::now();
    let (waited, granted) = tokio::join!(attempt.follow(Some(seen), WAIT_SECONDS), async {
        attempt.state_read(2).await;
        grant(&attempt, "planets", 600).await
    });
    assert_eq!(granted.status, StatusCode::OK);
    assert_eq!(version(&waited), seen + 1);
    assert!(
        seconds_left(&waited, "planets") > seconds_left(&before, "planets") + 590.0,
        "{waited} reports the time granted"
    );
    assert!(
        started.elapsed() < Duration::from_secs(WAIT_SECONDS),
        "the time granted woke the request"
    );
}

/// kernel/attempts#Reconstructing an attempt
#[tokio::test]
async fn the_trail_records_each_intervention_with_the_credential_that_made_it() {
    let attempt = timed().await;
    let saved = attempt.save("I1", "save-1", 0, "ChoiceB").await;
    assert_eq!(saved.status, StatusCode::OK);
    intervened(&attempt, "suspension").await;
    intervened(&attempt, "resumption").await;
    assert_eq!(grant(&attempt, "planets", 60).await.status, StatusCode::OK);
    intervened(&attempt, "termination").await;

    let trail = attempt.trail(50).await;
    let actions: Vec<(&str, &Value, Option<&Value>, Option<&Value>)> = trail
        .iter()
        .map(|entry| {
            (
                entry["kind"].as_str().expect("an entry has a kind"),
                &entry["actor"]["kind"],
                entry.get("unit"),
                entry.get("seconds"),
            )
        })
        .collect();
    let (candidate, client) = (json!("candidate"), json!("credential"));
    let (unit, seconds) = (json!("planets"), json!(60));
    assert_eq!(
        actions,
        [
            ("item_viewed", &candidate, None, None),
            ("response_saved", &candidate, None, None),
            ("suspended", &client, None, None),
            ("resumed", &client, None, None),
            ("time_granted", &client, Some(&unit), Some(&seconds)),
            ("terminated", &client, None, None),
            ("attempt_completed", &client, None, None),
        ]
    );
    let credentials: Vec<&Value> = trail[2..]
        .iter()
        .map(|entry| &entry["actor"]["credential"])
        .collect();
    assert!(
        credentials
            .iter()
            .all(|credential| *credential == credentials[0]
                && credential.as_str().is_some_and(|id| id.starts_with("crd_"))),
        "{credentials:?}"
    );
}

/// kernel/attempts#Existing suspended attempt
#[tokio::test]
async fn a_start_for_a_candidate_with_a_suspended_attempt_returns_it_still_suspended() {
    let attempt = CandidateAttempt::start().await;
    intervened(&attempt, "suspension").await;
    let returned = attempt
        .tenant
        .client
        .post_attempt(&attempt.delivery, CANDIDATE, None)
        .await;
    assert_eq!(returned.status, StatusCode::OK);
    let returned = returned.json();
    assert_eq!(
        (&returned["attempt"]["id"], &returned["attempt"]["state"]),
        (&json!(attempt.id), &json!("suspended"))
    );
    assert!(
        returned["candidate_session_token"]["token"].is_string(),
        "{returned}"
    );
}

/// services/api-conventions#Repeated suspension
#[tokio::test]
async fn a_repeated_suspension_returns_the_attempt_as_it_stands_and_suspends_nothing() {
    let attempt = CandidateAttempt::start().await;
    let first = intervene(
        &attempt.tenant.client,
        &attempt.id,
        "suspension",
        Some("suspend-1"),
    )
    .await;
    assert_eq!(first.json()["state"], "suspended");
    intervened(&attempt, "resumption").await;
    let repeated = intervene(
        &attempt.tenant.client,
        &attempt.id,
        "suspension",
        Some("suspend-1"),
    )
    .await;
    assert_eq!(
        (repeated.status, &repeated.json()["state"]),
        (StatusCode::OK, &json!("in_progress"))
    );
}

/// Suspending and resuming an attempt restore only the item the candidate
/// is at, in a test of any length.
#[tokio::test]
async fn suspension_and_resumption_restore_only_the_current_item() {
    let attempt = CandidateAttempt::start_logging_statements_of(&timed_planets(
        r#"<qti-time-limits max-time="1800"/>"#,
        "",
    ))
    .await;
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    intervened(&attempt, "suspension").await;
    intervened(&attempt, "resumption").await;
    // The plan indexes each read of the plan binds as `$2`.
    let indexes = |statements: &[LoggedStatement]| -> Vec<String> {
        statements
            .iter()
            .filter(|statement| statement.message.contains("FROM attempt_plans"))
            .filter_map(|statement| {
                let (_, indexes) = statement.detail.split_once("$2 = '")?;
                Some(indexes.split('\'').next()?.to_owned())
            })
            .collect()
    };
    let statements = attempt
        .tenant
        .statements_once(|statements| indexes(statements).len() == 3)
        .await;
    assert_eq!(
        indexes(&statements),
        ["{0}", "{0}", "{0}"],
        "the item view, the suspension, and the resumption"
    );
}
