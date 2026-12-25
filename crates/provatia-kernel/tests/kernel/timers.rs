//! The kernel's time: the time left in each active timed unit, which every
//! response to the candidate reports, and the time limits applied when the
//! attempt is next accessed.

use std::time::Duration;

use provatia_qti_runtime::{ItemSession, ItemState};
use reqwest::StatusCode;
use serde_json::{Value, json};
use time::OffsetDateTime;

use crate::candidate::stored_session;
use crate::support::documents::{timed_planets, timed_section_planets};
use crate::support::{
    CandidateAttempt, Checked, SCOPES, Tenant, attempt_uuid, choice, poll, seconds_left,
};

/// The time limit of a test that acts before it elapses: 6 seconds, of
/// which starting the attempt and presenting an item took up to 1.5 at a
/// load of 29 on 10 processors.
const SHORT_LIMIT: &str = r#"<qti-time-limits max-time="6"/>"#;

/// Waits until the maximum time of the timed unit `unit` has elapsed, of
/// which `view` reports what was left. It sends no request, which would
/// apply an elapsed one. The passage of time is the condition of each test
/// that calls it.
async fn elapsed(view: &Checked, unit: &str) {
    assert_eq!(view.status, StatusCode::OK, "{}", view.text());
    let left = Duration::from_secs_f64(seconds_left(&view.json(), unit));
    tokio::time::sleep(left + Duration::from_millis(10)).await;
}

/// Keeps every deadline worker from the deadline of `attempt` for an hour,
/// as the claim of an instance that stopped while it held the deadline
/// would, so that only the candidate's next request applies its limits.
/// Called as soon as the attempt starts, it holds the deadline well before
/// [`SHORT_LIMIT`] elapses.
async fn hold_deadline(attempt: &CandidateAttempt) {
    let held = sqlx::query(
        "UPDATE attempt_deadlines SET claimed_until = $2 + interval '1 hour' WHERE attempt_id = $1",
    )
    .bind(attempt_uuid(&attempt.id))
    .bind(OffsetDateTime::now_utc())
    .execute(&attempt.tenant.database())
    .await
    .expect("the deadline is held");
    assert_eq!(held.rows_affected(), 1, "the attempt has a deadline");
}

/// The session stored for the planets test's first item.
async fn first_item_session(attempt: &CandidateAttempt) -> ItemSession {
    let text = String::from_utf8(provatia_service_testing::content::file("items/item-1.xml"))
        .expect("the item is UTF-8");
    stored_session(attempt, &text).await
}

/// kernel/candidate-session#Instance whose computer's clock is wrong
#[tokio::test]
async fn an_attempt_has_the_databases_time_whatever_the_instances_clock_says() {
    for shift in ["1 hour", "-1 hour"] {
        let attempt = CandidateAttempt::start_of(
            Tenant::with_clock_off(&SCOPES, shift).await,
            &timed_planets(r#"<qti-time-limits max-time="1200"/>"#, ""),
        )
        .await;
        let database = attempt.tenant.database();
        attempt.item().await;
        let saved = attempt.save("I1", "save-1", 0, "ChoiceB").await;
        assert_eq!(saved.status, StatusCode::OK, "{shift}: {}", saved.text());

        let left = seconds_left(&attempt.follow(None, 0).await, "planets");
        assert!(
            (1_190.0..=1_200.0).contains(&left),
            "{shift}: {left} s left"
        );
        let due_in: f64 = sqlx::query_scalar(
            "SELECT extract(epoch FROM due_at - clock_timestamp())::float8 FROM attempt_deadlines",
        )
        .fetch_one(&database)
        .await
        .expect("the attempt has a deadline");
        assert!(
            (1_190.0..=1_200.0).contains(&due_in),
            "{shift}: due in {due_in} s"
        );
        let trail_is_the_databases: bool = sqlx::query_scalar(
            "SELECT bool_and(trail.occurred_at BETWEEN attempt.created_at AND clock_timestamp())
             FROM attempt_trail trail JOIN attempts attempt USING (tenant_id, attempt_id)",
        )
        .fetch_one(&database)
        .await
        .expect("the trail is read");
        assert!(
            trail_is_the_databases,
            "{shift}: the trail has another time"
        );
    }
}

/// kernel/candidate-session#Time left in each timed unit
#[tokio::test]
async fn every_response_reports_the_time_left_in_each_timed_unit() {
    let attempt = CandidateAttempt::start_of_package(&timed_planets(
        r#"<qti-time-limits max-time="1200"/>"#,
        r#"<qti-time-limits max-time="600"/>"#,
    ))
    .await;
    let view = attempt.item().await.json();
    assert_eq!(
        view["remaining_times"]
            .as_array()
            .expect("the view reports the times left")
            .iter()
            .map(|time| &time["identifier"])
            .collect::<Vec<_>>(),
        ["planets", "S1"],
        "the test and the section have a maximum time, the part and the item none"
    );
    let (test, section) = (seconds_left(&view, "planets"), seconds_left(&view, "S1"));
    assert!((1_190.0..=1_200.0).contains(&test), "{view}");
    assert!((590.0..=600.0).contains(&section), "{view}");
    let saved = attempt.save("I1", "save-1", 0, "ChoiceB").await.json();
    let followed = attempt.follow(None, 0).await;
    for later in [&saved, &followed] {
        assert!(seconds_left(later, "planets") <= test, "{later}");
        assert!(seconds_left(later, "S1") <= section, "{later}");
        assert!(seconds_left(later, "S1") > 590.0, "{later}");
    }
}

/// The planets package, whose test allows 20 minutes and whose section `S1`,
/// titled "Warm-up" and visible as `visible` says, allows 10.
fn warm_up(visible: bool) -> Vec<(String, Vec<u8>)> {
    timed_section_planets(
        r#"<qti-time-limits max-time="1200"/>"#,
        &format!(r#"title="Warm-up" visible="{visible}""#),
        r#"<qti-time-limits max-time="600"/>"#,
    )
}

/// The kind, the identifier, and the title of each timed unit `body` reports,
/// in its order.
fn units(body: &Value) -> Vec<(&Value, &Value, &Value)> {
    body["remaining_times"]
        .as_array()
        .unwrap_or_else(|| panic!("{body} reports the times left"))
        .iter()
        .map(|time| (&time["unit"], &time["identifier"], &time["title"]))
        .collect()
}

/// kernel/candidate-session#Timed unit named by its title
#[tokio::test]
async fn each_timed_unit_the_candidate_is_told_of_carries_its_title() {
    let attempt = CandidateAttempt::start_of_package(&warm_up(true)).await;
    let view = attempt.item().await.json();
    assert_eq!(
        units(&view),
        [
            (&json!("test"), &json!("planets"), &json!("Planets")),
            (&json!("section"), &json!("S1"), &json!("Warm-up")),
        ],
        "the test comes first, and the part, which has no maximum time, is left out"
    );
}

/// kernel/candidate-session#Invisible section
#[tokio::test]
async fn the_candidate_is_told_no_time_of_an_invisible_section_and_a_client_is() {
    let attempt = CandidateAttempt::start_of_package(&warm_up(false)).await;
    let view = attempt.item().await.json();
    let followed = attempt.follow(None, 0).await;
    for told in [&view, &followed] {
        assert_eq!(
            units(told),
            [(&json!("test"), &json!("planets"), &json!("Planets"))],
            "{told}"
        );
    }
    let observed = attempt
        .tenant
        .client
        .get(&format!("/v1/attempts/{}", attempt.id))
        .await;
    assert_eq!(observed.status, StatusCode::OK, "{}", observed.text());
    assert_eq!(
        units(&observed.json()),
        [
            (&json!("test"), &json!("planets"), &json!("Planets")),
            (&json!("section"), &json!("S1"), &json!("Warm-up")),
        ],
        "a client grants time to any unit, so it is told of every one"
    );
}

/// kernel/candidate-session#Response after the limit
#[tokio::test]
async fn a_response_after_the_sections_maximum_time_is_refused() {
    let attempt = CandidateAttempt::start_of_package(&timed_planets("", SHORT_LIMIT)).await;
    let view = attempt.item().await;
    elapsed(&view, "S1").await;
    let late = attempt.save("I1", "save-1", 0, "ChoiceB").await;
    assert_eq!(
        (late.status, late.code()),
        (StatusCode::CONFLICT, json!("item_not_open"))
    );
    assert_eq!(
        attempt.item().await.json()["responses"],
        json!({ "RESPONSE": { "base": null } }),
        "the response is not recorded"
    );
}

/// kernel/candidate-session#Late submission allowed
#[tokio::test]
async fn a_response_after_the_maximum_time_of_a_section_allowing_late_submission_is_recorded() {
    let attempt = CandidateAttempt::start_of_package(&timed_planets(
        "",
        r#"<qti-time-limits max-time="6" allow-late-submission="true"/>"#,
    ))
    .await;
    let view = attempt.item().await;
    elapsed(&view, "S1").await;
    let late = attempt.save("I1", "save-1", 0, "ChoiceB").await;
    assert_eq!(late.status, StatusCode::OK, "{}", late.text());
    assert_eq!(late.json()["responses"], choice("ChoiceB"));
}

/// kernel/candidate-session#Section ended by the next request
#[tokio::test]
async fn a_sections_time_limit_that_has_elapsed_is_applied_when_the_attempt_is_next_accessed() {
    let attempt = CandidateAttempt::start_of_package(&timed_planets("", SHORT_LIMIT)).await;
    hold_deadline(&attempt).await;
    let view = attempt.item().await;
    assert_eq!(
        first_item_session(&attempt).await.state(),
        ItemState::Interacting
    );
    elapsed(&view, "S1").await;
    assert_eq!(
        first_item_session(&attempt).await.state(),
        ItemState::Interacting,
        "no worker has ended the section"
    );
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    assert_eq!(
        first_item_session(&attempt).await.state(),
        ItemState::Closed
    );
}

/// kernel/candidate-session#Request refused after the test's time
#[tokio::test]
async fn a_save_refused_after_the_tests_time_leaves_the_attempt_completed() {
    let attempt = CandidateAttempt::start_of_package(&timed_planets(SHORT_LIMIT, "")).await;
    let view = attempt.item().await;
    hold_deadline(&attempt).await;
    elapsed(&view, "planets").await;
    let stored: String = sqlx::query_scalar("SELECT state FROM attempts WHERE attempt_id = $1")
        .bind(attempt_uuid(&attempt.id))
        .fetch_one(&attempt.tenant.database())
        .await
        .expect("the attempt is read");
    assert_eq!(stored, "in_progress", "no worker has completed it");
    let refused = attempt.save("I1", "save-1", 0, "ChoiceB").await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::CONFLICT, json!("attempt_not_in_progress"))
    );
    assert_eq!(attempt.follow(None, 0).await["state"], "completed");
    let result = attempt
        .tenant
        .client
        .get(&format!("/v1/attempts/{}/result", attempt.id))
        .await;
    assert_eq!(result.status, StatusCode::OK, "{}", result.text());
}

/// kernel/candidate-session#Maximum time past the clock's range
#[tokio::test]
async fn a_maximum_time_past_the_clocks_range_never_elapses() {
    let attempt = CandidateAttempt::start_of_package(&timed_planets(
        r#"<qti-time-limits max-time="1e12"/>"#,
        "",
    ))
    .await;
    let view = attempt.item().await;
    assert_eq!(view.status, StatusCode::OK, "{}", view.text());
    assert!(seconds_left(&view.json(), "planets") > 999_999_999_000.0);
    let saved = attempt.save("I1", "save-1", 0, "ChoiceB").await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
    assert_eq!(saved.json()["responses"], choice("ChoiceB"));
    let deadlines: i64 =
        sqlx::query_scalar("SELECT count(*) FROM attempt_deadlines WHERE attempt_id = $1")
            .bind(attempt_uuid(&attempt.id))
            .fetch_one(&attempt.tenant.database())
            .await
            .expect("the deadlines are counted");
    assert_eq!(deadlines, 0, "the attempt has no deadline");
}

/// kernel/attempts#Time limit of a unit that allows late submission
#[tokio::test]
async fn the_trail_records_no_elapsed_time_limit_of_a_unit_that_allows_late_submission() {
    let attempt = CandidateAttempt::start_of_package(&timed_planets(
        SHORT_LIMIT,
        r#"<qti-time-limits max-time="1" allow-late-submission="true"/>"#,
    ))
    .await;
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    let completed = poll(
        async || attempt.follow(None, 0).await,
        |state| state["state"] == "completed",
    )
    .await;
    assert_eq!(completed["state"], "completed", "the test's time elapses");
    let elapsed: Vec<Value> = attempt
        .trail(50)
        .await
        .iter()
        .filter(|entry| entry["kind"] == "time_limit_elapsed")
        .map(|entry| entry["unit"].clone())
        .collect();
    assert_eq!(elapsed, [json!("planets")]);
}

/// kernel/candidate-session#Delivery that warns at one minute
#[tokio::test]
async fn every_answer_to_the_candidate_carries_the_warning_minutes_of_the_delivery() {
    let attempt = CandidateAttempt::start_of_package_delivered_with(
        &provatia_service_testing::content::files(),
        &json!({ "time_warning_minutes": 1 }),
    )
    .await;
    assert_eq!(
        attempt.item().await.json()["time_warning_minutes"],
        json!(1)
    );
    let saved = attempt.save("I1", "save-1", 0, "ChoiceB").await;
    assert_eq!(saved.json()["time_warning_minutes"], json!(1));
    assert_eq!(
        attempt.follow(None, 0).await["time_warning_minutes"],
        json!(1)
    );
}

/// kernel/candidate-session#Delivery that states no warning
#[tokio::test]
async fn the_item_view_of_a_delivery_that_states_no_warning_carries_5_minutes() {
    let attempt = CandidateAttempt::start().await;
    assert_eq!(
        attempt.item().await.json()["time_warning_minutes"],
        json!(5)
    );
}
