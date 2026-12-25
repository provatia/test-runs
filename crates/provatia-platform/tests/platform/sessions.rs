//! Signing in with a password and a one-time password, the staff session
//! and its cookie, how long it lasts, signing out, and the refusal of a
//! changing request with a staff session from another origin.

use provatia_platform::access::Role;
use provatia_platform::staff::passwords::{HashError, Hashing};
use provatia_platform::staff::sessions::{self, Credentials, REFUSAL_TIME, SignInError};
use provatia_platform::staff::totp;
use reqwest::header::{COOKIE, SET_COOKIE, WWW_AUTHENTICATE};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::instance::{
    Answer, Instance, PASSWORD, SendChecked, clear_of_step_end, sealing_key, session_of,
    wait_for_locks,
};
use crate::support::{KERNEL, enrolled_administrator, move_codes_back, published_entries};

/// The status of reading one's own staff member with `session`.
async fn me_status(instance: &Instance, session: &str) -> StatusCode {
    instance
        .with_session(Method::GET, "/v1/me", session)
        .send_checked()
        .await
        .status()
}

/// Moves the staff sessions of the database of `instance` back in time:
/// their start to `started` ago and their last request to `last_request`
/// ago, each a PostgreSQL interval, longer than a test may wait.
async fn move_back(instance: &Instance, started: &str, last_request: &str) {
    sqlx::query(
        "UPDATE staff_sessions
         SET started_at = now() - $1::interval, last_request_at = now() - $2::interval",
    )
    .bind(started)
    .bind(last_request)
    .execute(&instance.database.pool)
    .await
    .expect("the staff sessions moved back");
}

/// The code and the body of a refused answer.
fn refusal(answer: &Answer) -> (StatusCode, Value) {
    let status = answer.status();
    (status, answer.json())
}

/// platform/staff#Code of the previous time step
#[tokio::test]
async fn a_code_of_the_previous_time_step_signs_in() {
    let instance = Instance::start(KERNEL).await;
    let enrolled = enrolled_administrator(&instance, "ani@example.org").await;
    clear_of_step_end().await;
    let answer = instance
        .sign_in(&enrolled.email_address, PASSWORD, &enrolled.code(1))
        .await;
    assert_eq!(answer.status(), StatusCode::NO_CONTENT);
}

/// platform/staff#Code of two time steps earlier
#[tokio::test]
async fn a_code_of_two_time_steps_earlier_is_refused() {
    let instance = Instance::start(KERNEL).await;
    let enrolled = enrolled_administrator(&instance, "ani@example.org").await;
    let answer = instance
        .sign_in(&enrolled.email_address, PASSWORD, &enrolled.code(2))
        .await;
    let (status, problem) = refusal(&answer);
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(problem["code"], "sign_in_failed");
}

/// platform/staff#Code used twice
#[tokio::test]
async fn a_code_used_for_a_sign_in_is_refused_for_the_next() {
    let instance = Instance::start(KERNEL).await;
    let enrolled = enrolled_administrator(&instance, "ani@example.org").await;
    let code = enrolled.code(0);
    let first = instance
        .sign_in(&enrolled.email_address, PASSWORD, &code)
        .await;
    assert_eq!(first.status(), StatusCode::NO_CONTENT);
    let signed_out = instance
        .with_session(Method::POST, "/v1/sign-out", &session_of(&first))
        .send_checked()
        .await;
    assert_eq!(signed_out.status(), StatusCode::NO_CONTENT);

    let second = instance
        .sign_in(&enrolled.email_address, PASSWORD, &code)
        .await;
    assert_eq!(second.status(), StatusCode::UNAUTHORIZED);
}

/// The staff member is held locked until each has checked the code and waits
/// to record it as used.
///
/// platform/staff#Code used twice
#[tokio::test]
async fn a_code_used_for_sign_ins_at_once_is_accepted_for_one() {
    let instance = Instance::start(KERNEL).await;
    let enrolled = enrolled_administrator(&instance, "ani@example.org").await;
    clear_of_step_end().await;
    let code = enrolled.code(0);
    let sign_in = || instance.sign_in(&enrolled.email_address, PASSWORD, &code);

    let pool = &instance.database.pool;
    let mut held = pool.begin().await.expect("a transaction");
    sqlx::query("SELECT FROM staff_members WHERE email_address = $1 FOR UPDATE")
        .bind(&enrolled.email_address)
        .execute(&mut *held)
        .await
        .expect("the staff member locked");

    let (first, second, third, ()) = tokio::join!(sign_in(), sign_in(), sign_in(), async {
        wait_for_locks(pool, 3).await;
        held.rollback().await.expect("the staff member let go");
    });

    let mut answers = [first.status(), second.status(), third.status()];
    answers.sort();
    assert_eq!(
        answers,
        [
            StatusCode::NO_CONTENT,
            StatusCode::UNAUTHORIZED,
            StatusCode::UNAUTHORIZED
        ]
    );
}

/// platform/staff#Wrong password and unknown email address
#[tokio::test]
async fn a_wrong_password_and_an_unknown_address_are_refused_alike() {
    let instance = Instance::start(KERNEL).await;
    let enrolled = enrolled_administrator(&instance, "ani@example.org").await;

    let wrong_password = instance
        .sign_in(
            "ani@example.org",
            "not the password of ani",
            &enrolled.code(0),
        )
        .await;
    let unknown = instance
        .sign_in("nobody@example.org", PASSWORD, &enrolled.code(0))
        .await;

    let (wrong_status, wrong_problem) = refusal(&wrong_password);
    let (unknown_status, unknown_problem) = refusal(&unknown);
    assert_eq!(wrong_status, StatusCode::UNAUTHORIZED);
    assert_eq!(wrong_problem["code"], "sign_in_failed");
    assert_eq!(wrong_problem, unknown_problem);
    assert_eq!(unknown_status, wrong_status);
}

/// platform/staff#Cookie of a new staff session
#[tokio::test]
async fn a_sign_in_sets_a_host_cookie_that_scripts_and_other_sites_do_not_get() {
    let instance = Instance::start(KERNEL).await;
    let enrolled = enrolled_administrator(&instance, "ani@example.org").await;
    let answer = instance
        .sign_in(&enrolled.email_address, PASSWORD, &enrolled.code(0))
        .await;

    let cookie = answer.headers()[SET_COOKIE]
        .to_str()
        .expect("a cookie")
        .to_owned();
    let attributes: Vec<&str> = cookie.split("; ").skip(1).collect();
    assert!(cookie.starts_with("__Host-"), "{cookie}");
    for attribute in ["Secure", "HttpOnly", "SameSite=Strict", "Path=/"] {
        assert!(attributes.contains(&attribute), "{cookie}");
    }
    assert!(!cookie.contains("Domain"), "{cookie}");
    assert_eq!(
        me_status(&instance, &session_of(&answer)).await,
        StatusCode::OK
    );
}

/// platform/staff#Inactivity
#[tokio::test]
async fn a_request_61_minutes_after_the_previous_one_is_refused() {
    let instance = Instance::start(KERNEL).await;
    let enrolled = enrolled_administrator(&instance, "ani@example.org").await;
    let session = instance.signed_in(&enrolled).await;

    move_back(&instance, "3 hours", "61 minutes").await;
    assert_eq!(
        me_status(&instance, &session).await,
        StatusCode::UNAUTHORIZED
    );
}

/// platform/staff#Requests less than an hour apart
#[tokio::test]
async fn a_request_58_minutes_after_the_previous_one_begins_the_hour_again() {
    let instance = Instance::start(KERNEL).await;
    let enrolled = enrolled_administrator(&instance, "ani@example.org").await;
    let session = instance.signed_in(&enrolled).await;

    // The time recorded is up to a minute before the request it stands for.
    for _ in 0..2 {
        // 59 minutes pass, longer than a test may wait.
        sqlx::query(
            "UPDATE staff_sessions SET last_request_at = last_request_at - interval '59 minutes'",
        )
        .execute(&instance.database.pool)
        .await
        .expect("the request recorded 59 minutes ago");
        assert_eq!(me_status(&instance, &session).await, StatusCode::OK);
    }
}

/// platform/staff#Whole working day
#[tokio::test]
async fn a_request_12_hours_and_1_minute_after_the_sign_in_is_refused() {
    let instance = Instance::start(KERNEL).await;
    let enrolled = enrolled_administrator(&instance, "ani@example.org").await;
    let session = instance.signed_in(&enrolled).await;

    move_back(&instance, "11 hours 59 minutes", "10 minutes").await;
    assert_eq!(
        me_status(&instance, &session).await,
        StatusCode::OK,
        "the request at 19:59, 10 minutes after the previous one"
    );
    move_back(&instance, "12 hours 1 minute", "10 minutes").await;
    assert_eq!(
        me_status(&instance, &session).await,
        StatusCode::UNAUTHORIZED,
        "the request at 20:01, 10 minutes after the previous one"
    );
}

/// platform/api-conventions#Challenge of a staff session
#[tokio::test]
async fn a_signed_out_session_is_refused() {
    let instance = Instance::start(KERNEL).await;
    let enrolled = enrolled_administrator(&instance, "ani@example.org").await;
    let session = instance.signed_in(&enrolled).await;
    let signed_out = instance
        .with_session(Method::POST, "/v1/sign-out", &session)
        .send_checked()
        .await;
    assert_eq!(signed_out.status(), StatusCode::NO_CONTENT);
    assert!(
        signed_out.headers()[SET_COOKIE]
            .to_str()
            .is_ok_and(|cookie| cookie.contains("Max-Age=0")),
        "the cookie is removed"
    );
    let refused = instance
        .with_session(Method::GET, "/v1/me", &session)
        .send_checked()
        .await;
    assert_eq!(refused.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(
        refused.headers()[WWW_AUTHENTICATE],
        r#"Cookie realm="staff_session""#
    );
}

/// platform/staff#Second sign-in from a browser
#[tokio::test]
async fn a_sign_in_ends_the_session_its_browser_held() {
    let instance = Instance::start(KERNEL).await;
    let ani = enrolled_administrator(&instance, "ani@example.org").await;
    let budi = enrolled_administrator(&instance, "budi@example.org").await;
    let former = instance.signed_in(&ani).await;

    let sign_in = async |code: &str| {
        instance
            .request(Method::POST, "/v1/sign-in")
            .header(COOKIE, format!("__Host-provatia-staff-session={former}"))
            .json(
                &json!({ "email_address": "budi@example.org", "password": PASSWORD, "code": code }),
            )
            .send_checked()
            .await
    };
    let refused = sign_in("no code").await;
    assert_eq!(refused.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(me_status(&instance, &former).await, StatusCode::OK);

    let accepted = sign_in(&budi.code(0)).await;
    assert_eq!(accepted.status(), StatusCode::NO_CONTENT);
    assert_eq!(
        me_status(&instance, &former).await,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        me_status(&instance, &session_of(&accepted)).await,
        StatusCode::OK
    );
    let signed_out: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM audit_records JOIN staff_members USING (organization_id)
         WHERE action = 'staff.sign_out' AND email_address = 'ani@example.org'",
    )
    .fetch_one(&instance.database.pool)
    .await
    .expect("the audit trail");
    assert_eq!(signed_out, 1);
}

/// platform/api-conventions#Form on another site
#[tokio::test]
async fn a_close_posted_from_another_site_is_refused_and_the_examination_unchanged() {
    let (instance, organization, _, _) = published_entries(KERNEL, 1).await;
    let session = instance
        .staff_session(organization, "rina@example.org", &[Role::Administrator])
        .await;
    let listed: Value = instance
        .with_session(Method::GET, "/v1/examinations", &session)
        .send_checked()
        .await
        .json();
    let examination = listed["data"][0]["id"].as_str().expect("an examination");

    for origin in ["https://elsewhere.example", "null"] {
        let posted = instance
            .request_from_origin(
                Method::POST,
                &format!("/v1/examinations/{examination}/close"),
                &session,
                origin,
            )
            .send_checked()
            .await;

        let (status, problem) = refusal(&posted);
        assert_eq!(status, StatusCode::FORBIDDEN, "{origin}");
        assert_eq!(problem["code"], "cross_origin_request");
    }
    let after: Value = instance
        .with_session(
            Method::GET,
            &format!("/v1/examinations/{examination}"),
            &session,
        )
        .send_checked()
        .await
        .json();
    assert_eq!(after["state"], "published");
}

/// platform/staff#Time of a refused sign-in
#[tokio::test]
async fn a_refused_sign_in_takes_its_least_time_whatever_the_address() {
    let instance = Instance::start(KERNEL).await;
    enrolled_administrator(&instance, "ani@example.org").await;
    for email_address in ["ani@example.org", "nobody@example.org", "no address"] {
        let began = std::time::Instant::now();
        let refused = instance
            .sign_in(email_address, "not the password of ani", "000000")
            .await;
        assert_eq!(refused.status(), StatusCode::UNAUTHORIZED);
        assert!(began.elapsed() >= REFUSAL_TIME, "{email_address}");
    }
}

/// platform/staff#Sign-ins sent faster than they are checked
#[tokio::test]
async fn a_sign_in_without_a_turn_is_given_up_and_counts_as_no_failure() {
    let instance = Instance::start(KERNEL).await;
    let enrolled = enrolled_administrator(&instance, "ani@example.org").await;
    move_codes_back(&instance, "ani@example.org").await;
    let hashing = Hashing::new(1);
    let code = enrolled.code(0);
    let sign_in = async || {
        sessions::sign_in(
            &instance.database.pool,
            &sealing_key(),
            &hashing,
            "ani@example.org",
            &Credentials {
                password: PASSWORD,
                code: &code,
                device_cookie: None,
            },
            totp::step_at(provatia_service_testing::seconds_since_epoch()),
            None,
        )
        .await
    };

    let others = hashing.turn().await.expect("the only turn");
    let refused = sign_in().await;
    assert!(
        matches!(refused, Err(SignInError::Hash(HashError::Busy))),
        "{refused:?}"
    );
    let failed: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM sign_in_counts WHERE device_cookie_digest IS NULL",
    )
    .fetch_one(&instance.database.pool)
    .await
    .expect("the counts");
    assert_eq!(failed, 0);

    drop(others);
    sign_in().await.expect("a sign-in with a turn");
}
