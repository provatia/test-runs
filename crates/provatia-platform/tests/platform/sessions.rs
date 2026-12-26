//! Signing in with a password and a one-time password, the staff session
//! and its cookie, how long it lasts, signing out, and the refusal of a
//! changing request with a staff session from another origin, and of a
//! request from another staff member's screen.

use provatia_platform::access::Role;
use provatia_platform::staff::passwords::{HashError, Hashing};
use provatia_platform::staff::sessions::{self, Credentials, REFUSAL_TIME, SignInError};
use provatia_platform::staff::totp;
use provatia_service_testing::end_waiting_connections;
use reqwest::header::{COOKIE, SET_COOKIE, WWW_AUTHENTICATE};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::instance::{
    Answer, Instance, PASSWORD, SendChecked, clear_of_step_end, sealing_key, session_of,
    wait_for_locks,
};
use crate::support::{KERNEL, enrolled_administrator, move_codes_back};

/// The status of reading one's own staff member with `session`.
pub(crate) async fn me_status(instance: &Instance, session: &str) -> StatusCode {
    instance.get("/v1/me", session).await.status()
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

/// platform/sign-in#Code of the previous time step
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

/// platform/sign-in#Code of two time steps earlier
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

/// platform/sign-in#Code used twice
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
        .post("/v1/sign-out", &session_of(&first), None)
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
/// platform/sign-in#Code used twice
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

/// platform/sign-in#Wrong password and unknown email address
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

/// platform/sign-in#Cookie of a new staff session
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

/// platform/sign-in#Inactivity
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

/// platform/sign-in#Requests less than an hour apart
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

/// platform/sign-in#Whole working day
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

/// services/api-conventions#Challenge of a staff session
#[tokio::test]
async fn a_signed_out_session_is_refused() {
    let instance = Instance::start(KERNEL).await;
    let enrolled = enrolled_administrator(&instance, "ani@example.org").await;
    let session = instance.signed_in(&enrolled).await;
    let signed_out = instance.post("/v1/sign-out", &session, None).await;
    assert_eq!(signed_out.status(), StatusCode::NO_CONTENT);
    assert!(
        signed_out.headers()[SET_COOKIE]
            .to_str()
            .is_ok_and(|cookie| cookie.contains("Max-Age=0")),
        "the cookie is removed"
    );
    let refused = instance.get("/v1/me", &session).await;
    assert_eq!(refused.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(
        refused.headers()[WWW_AUTHENTICATE],
        r#"Cookie realm="staff_session""#
    );
}

/// platform/sign-in#Two sign-outs at once
#[tokio::test]
async fn two_sign_outs_of_a_session_at_once_leave_one_record() {
    let instance = Instance::start(KERNEL).await;
    let ani = enrolled_administrator(&instance, "ani@example.org").await;
    let session = instance.signed_in(&ani).await;
    let pool = &instance.database.pool;
    let mut held = pool.begin().await.expect("a transaction");
    sqlx::query("SELECT FROM staff_sessions FOR UPDATE")
        .execute(&mut *held)
        .await
        .expect("the staff session is locked");

    let sign_out = || instance.post("/v1/sign-out", &session, None);
    let (first, second, ()) = tokio::join!(sign_out(), sign_out(), async {
        wait_for_locks(pool, 2).await;
        held.commit().await.expect("the lock is given back");
    });

    assert_eq!(first.status(), StatusCode::NO_CONTENT);
    assert_eq!(second.status(), StatusCode::NO_CONTENT);
    let recorded: i64 =
        sqlx::query_scalar("SELECT count(*) FROM audit_records WHERE action = 'staff.sign_out'")
            .fetch_one(pool)
            .await
            .expect("the audit trail");
    assert_eq!(recorded, 1);
}

/// platform/sign-in#Second sign-in from a browser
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

/// The code is used up by then, so that a repeat would be refused.
#[tokio::test]
async fn a_sign_in_is_answered_though_the_former_session_cannot_be_ended() {
    let instance = Instance::start(KERNEL).await;
    let ani = enrolled_administrator(&instance, "ani@example.org").await;
    let former = instance.signed_in(&ani).await;
    move_codes_back(&instance, "ani@example.org").await;
    let pool = &instance.database.pool;
    let mut held = pool.begin().await.expect("a transaction");
    sqlx::query("SELECT FROM staff_sessions FOR UPDATE")
        .execute(&mut *held)
        .await
        .expect("the staff session is locked");

    let (accepted, ()) = tokio::join!(
        instance
            .request(Method::POST, "/v1/sign-in")
            .header(COOKIE, format!("__Host-provatia-staff-session={former}"))
            .json(&json!({
                "email_address": "ani@example.org", "password": PASSWORD, "code": ani.code(0),
            }))
            .send_checked(),
        end_waiting_connections(pool, 1)
    );

    assert_eq!(accepted.status(), StatusCode::NO_CONTENT);
    assert_eq!(
        me_status(&instance, &session_of(&accepted)).await,
        StatusCode::OK
    );
}

/// platform/sign-in#Screen of the staff member before
#[tokio::test]
async fn a_request_of_one_staff_members_screen_is_refused_with_the_session_of_another() {
    let instance = Instance::start(KERNEL).await;
    let organization = instance.database.store_organization("Northfield").await;
    let ani = instance
        .staff_session(organization, "ani@example.org", &[Role::Administrator])
        .await;
    let budi = instance
        .staff_session(organization, "budi@example.org", &[Role::Administrator])
        .await;
    let read = instance.read("/v1/me", &ani).await;
    let id_of_ani = read["id"].as_str().expect("an identifier");
    let create = async |session: &str, shown_to: &str| {
        instance
            .with_session(Method::POST, "/v1/candidate-records", session)
            .header("Provatia-Staff-Member", shown_to)
            .header("Idempotency-Key", "create-wayan")
            .json(&json!({ "name": "Wayan Putra", "reference": "2027-0051" }))
            .send_checked()
            .await
    };
    let recorded = async || {
        let recorded: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM audit_records WHERE action = 'candidate.create'",
        )
        .fetch_one(&instance.database.pool)
        .await
        .expect("the audit trail");
        recorded
    };

    for shown_to in [id_of_ani, "", "Ani Wulandari"] {
        let (status, refused) = refusal(&create(&budi, shown_to).await);
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{shown_to:?}");
        assert_eq!(refused["code"], "unauthenticated");
    }
    assert_eq!(recorded().await, 0);

    // Under her own session the same request is carried out, and once.
    let created = create(&ani, id_of_ani).await;
    assert_eq!(created.status(), StatusCode::CREATED);
    let again = create(&ani, id_of_ani).await;
    assert_eq!(again.json::<Value>()["id"], created.json::<Value>()["id"]);
    assert_eq!(recorded().await, 1);
}

/// platform/sign-in#Time of a refused sign-in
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

/// platform/sign-in#Sign-ins sent faster than they are checked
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
