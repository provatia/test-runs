//! Starts with a start code against a kernel: no attempt starts before
//! the coordinator's release, nor with a code that is not of the current
//! period or the one before, and a readmission needs none.

use provatia_platform::access::Role;
use reqwest::header::AUTHORIZATION;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::instance::{Answer, SendChecked};
use crate::support::{self, Published, open_window};

/// An examination of 1 entry whose start code changes every 15 minutes,
/// published, with a coordinator.
async fn with_start_code() -> (Published, String) {
    let mut members = open_window();
    members["start_code_minutes"] = json!(15);
    let published =
        Published::of_members((&provatia_service_testing::content::files(), 1), &members).await;
    let coordinator = published
        .staff_session("dewi@example.org", &[Role::Coordinator])
        .await;
    (published, coordinator)
}

/// The answer to the start with `token` and the start code `code`, if any.
async fn start(published: &Published, token: &str, code: Option<&str>) -> Answer {
    let request = published
        .instance
        .request(Method::POST, "/v1/entry/attempts")
        .header(AUTHORIZATION, format!("Bearer {token}"));
    match code {
        Some(code) => request.json(&json!({ "start_code": code })),
        None => request,
    }
    .send_checked()
    .await
}

/// The code the coordinator with `session` releases.
async fn released(published: &Published, session: &str) -> String {
    let released = published
        .instance
        .post(
            &format!("/v1/examinations/{}/start-code", published.examination),
            session,
            None,
        )
        .await;
    assert_eq!(released.status(), StatusCode::OK, "{}", released.text());
    released.json::<Value>()["code"]
        .as_str()
        .expect("a code")
        .to_owned()
}

/// Moves the release `minutes` earlier, as that time passing would, which
/// no test may wait for.
async fn pass(published: &Published, minutes: i32) {
    sqlx::query("UPDATE start_codes SET released_at = released_at - make_interval(mins => $1)")
        .bind(minutes)
        .execute(&published.instance.database.pool)
        .await
        .expect("the release moved");
}

/// The attempts the kernel holds of the examination.
async fn attempts(published: &Published) -> usize {
    published.attempts(None).await.len()
}

/// platform/admission#Start before the release
/// platform/admission#Code of two periods before
/// platform/admission#Code announced in the room
/// platform/admission#Start with a start code
#[tokio::test]
async fn an_attempt_starts_with_the_code_of_this_period_or_the_last_and_with_no_other() {
    let (published, coordinator) = with_start_code().await;
    let entry = published.entry();
    let token = published.enter(entry).await;
    assert_eq!(published.admit(entry).await.status(), StatusCode::OK);

    let before = start(&published, &token, Some("K7M2QX")).await;
    let announced = released(&published, &coordinator).await;
    let mistyped = format!(
        "{}{}",
        &announced[..5],
        if announced.ends_with('0') { "1" } else { "0" }
    );
    let wrong = start(&published, &token, Some(&mistyped)).await;
    let without = start(&published, &token, None).await;
    pass(&published, 31).await;
    let two_periods_before = start(&published, &token, Some(&announced)).await;
    let attempts_refused = attempts(&published).await;
    pass(&published, -16).await;
    let changed_a_minute_ago = start(&published, &token, Some(&announced.to_lowercase())).await;

    assert_eq!(before.status(), StatusCode::CONFLICT);
    assert_eq!(before.json::<Value>()["code"], "start_code_not_released");
    for refused in [&wrong, &without, &two_periods_before] {
        assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(refused.json::<Value>()["code"], "start_code_wrong");
    }
    assert_eq!(attempts_refused, 0);
    assert_eq!(
        changed_a_minute_ago.status(),
        StatusCode::OK,
        "{}",
        changed_a_minute_ago.text()
    );
    assert_eq!(attempts(&published).await, 1);
}

/// platform/admission#Release in a suspension across the end of admission
#[tokio::test]
async fn a_code_released_in_a_suspension_past_the_end_of_admission_starts_an_attempt_after_it() {
    let (published, coordinator) = with_start_code().await;
    let entry = published.entry();
    let token = published.enter(entry).await;
    assert_eq!(published.admit(entry).await.status(), StatusCode::OK);
    assert_eq!(published.act("suspension").await.status(), StatusCode::OK);
    support::pass(&published.instance, time::Duration::minutes(250)).await;

    let code = released(&published, &coordinator).await;

    assert_eq!(published.act("resumption").await.status(), StatusCode::OK);
    let started = start(&published, &token, Some(&code)).await;
    assert_eq!(started.status(), StatusCode::OK, "{}", started.text());
}

/// platform/admission#Computer changed during the attempt
#[tokio::test]
async fn a_readmission_to_an_open_attempt_asks_no_code() {
    let (published, coordinator) = with_start_code().await;
    let entry = published.entry();
    let token = published.enter(entry).await;
    assert_eq!(published.admit(entry).await.status(), StatusCode::OK);
    let code = released(&published, &coordinator).await;
    let first = start(&published, &token, Some(&code)).await;
    assert_eq!(first.status(), StatusCode::OK, "{}", first.text());
    pass(&published, 60).await;

    let second = published.enter(entry).await;
    let readmitted = published.admit(entry).await;
    let continued = start(&published, &second, None).await;

    assert_eq!(readmitted.status(), StatusCode::OK, "{}", readmitted.text());
    assert_eq!(continued.status(), StatusCode::OK, "{}", continued.text());
    assert_eq!(
        continued.json::<Value>()["attempt"],
        first.json::<Value>()["attempt"]
    );
    assert_eq!(attempts(&published).await, 1);
}
