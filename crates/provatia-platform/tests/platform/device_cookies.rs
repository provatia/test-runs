//! Device cookies, and the counts of failed sign-ins they keep apart: the
//! browsers that present no device cookie of a staff member share one
//! count, refused for 15 minutes after every tenth failure in a row and
//! from the hundredth until a reset, and each device cookie has its own.

use provatia_platform::access::Role;
use provatia_platform::database::organization_transaction;
use provatia_platform::id::StaffMemberId;
use provatia_platform::staff::device_cookies;
use reqwest::header::{COOKIE, SET_COOKIE};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use tokio::task::JoinSet;

use crate::instance::{Answer, Enrolled, Instance, PASSWORD, SendChecked, wait_for_locks};
use crate::support::{KERNEL, enrolled_administrator, move_codes_back, staff_member_id};

/// The name of the device cookie.
const DEVICE_COOKIE: &str = "__Host-provatia-device";

/// The answer to a sign-in for `email_address` with `password` and `code`,
/// from a browser that presents `device_cookie`, if any.
async fn sign_in(
    instance: &Instance,
    email_address: &str,
    password: &str,
    code: &str,
    device_cookie: Option<&str>,
) -> Answer {
    let request = instance
        .request(Method::POST, "/v1/sign-in")
        .json(&json!({ "email_address": email_address, "password": password, "code": code }));
    match device_cookie {
        Some(secret) => request.header(COOKIE, format!("{DEVICE_COOKIE}={secret}")),
        None => request,
    }
    .send_checked()
    .await
}

/// The `Set-Cookie` value of the device cookie an answer gives.
fn device_cookie_header(answer: &Answer) -> String {
    answer
        .headers()
        .get_all(SET_COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .find(|value| value.starts_with(&format!("{DEVICE_COOKIE}=")))
        .expect("a device cookie")
        .to_owned()
}

/// The secret of the device cookie an answer gives.
fn device_cookie_of(answer: &Answer) -> String {
    let header = device_cookie_header(answer);
    let (_, value) = header
        .split(';')
        .next()
        .and_then(|pair| pair.split_once('='))
        .expect("a cookie's name and value");
    value.to_owned()
}

/// Fails 10 sign-ins for `enrolled` with a wrong password, from a browser
/// that presents `device_cookie`, if any.
async fn fail_ten(instance: &Instance, enrolled: &Enrolled, device_cookie: Option<&str>) {
    for _ in 0..10 {
        let failed = sign_in(
            instance,
            &enrolled.email_address,
            "not the password of ani",
            &enrolled.code(0),
            device_cookie,
        )
        .await;
        assert_eq!(failed.status(), StatusCode::UNAUTHORIZED);
    }
}

/// The problem a refused sign-in answers with.
fn problem(answer: &Answer) -> Value {
    assert_eq!(answer.status(), StatusCode::UNAUTHORIZED);
    answer.json()
}

/// The failures in a row that `statement` reads of one count on the
/// database of `instance`.
async fn failures(instance: &Instance, statement: &'static str) -> i32 {
    sqlx::query_scalar(statement)
        .fetch_one(&instance.database.pool)
        .await
        .expect("the count")
}

/// Lets `minutes` minutes pass on the clock of the refusals of sign-ins on
/// the database of `instance`, longer than a test may wait.
async fn pass_minutes(instance: &Instance, minutes: i32) {
    sqlx::query(
        "UPDATE sign_in_counts
         SET sign_ins_refused_until = sign_ins_refused_until - make_interval(mins => $1)",
    )
    .bind(minutes)
    .execute(&instance.database.pool)
    .await
    .expect("the time passes");
}

/// The secret of the invitation of a marker with `email_address`, created
/// by the administrator of `session`.
async fn invited(instance: &Instance, session: &str, email_address: &str) -> String {
    let created: Value = instance
        .with_session(Method::POST, "/v1/staff-members", session)
        .json(&json!({
            "email_address": email_address,
            "display_name": "Ani Wijaya",
            "roles": ["marker"],
        }))
        .send_checked()
        .await
        .json();
    let link = created["invitation_link"].as_str().expect("a link");
    link.split_once('#').expect("a secret").1.to_owned()
}

/// platform/staff#Device cookie without a staff session
#[tokio::test]
async fn a_device_cookie_authorizes_no_request() {
    let instance = Instance::start(KERNEL).await;
    let enrolled = enrolled_administrator(&instance, "ani@example.org").await;
    let signed_in = sign_in(
        &instance,
        "ani@example.org",
        PASSWORD,
        &enrolled.code(0),
        None,
    )
    .await;
    assert_eq!(signed_in.status(), StatusCode::NO_CONTENT);
    let header = device_cookie_header(&signed_in);
    for attribute in [
        "Max-Age=7776000",
        "Path=/",
        "Secure",
        "HttpOnly",
        "SameSite=Strict",
    ] {
        assert!(
            header.split("; ").any(|part| part == attribute),
            "{attribute}: {header}"
        );
    }

    let listed = instance
        .request(Method::GET, "/v1/examinations")
        .header(
            COOKIE,
            format!("{DEVICE_COOKIE}={}", device_cookie_of(&signed_in)),
        )
        .send_checked()
        .await;

    assert_eq!(listed.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(listed.json::<Value>()["code"], "unauthenticated");
}

/// platform/staff#Eleventh attempt
#[tokio::test]
async fn the_eleventh_sign_in_is_refused_as_a_wrong_password_until_15_minutes_pass() {
    let instance = Instance::start(KERNEL).await;
    let enrolled = enrolled_administrator(&instance, "ani@example.org").await;
    fail_ten(&instance, &enrolled, None).await;

    let eleventh = sign_in(
        &instance,
        "ani@example.org",
        PASSWORD,
        &enrolled.code(0),
        None,
    )
    .await;
    let wrong = sign_in(
        &instance,
        "ani@example.org",
        "not the password",
        &enrolled.code(0),
        None,
    )
    .await;

    assert_eq!(
        problem(&eleventh),
        problem(&wrong),
        "refused as a wrong password is"
    );
    assert_eq!(
        failures(
            &instance,
            "SELECT failed_sign_ins FROM sign_in_counts WHERE device_cookie_digest IS NULL"
        )
        .await,
        10,
        "a refused sign-in adds nothing"
    );
    pass_minutes(&instance, 14).await;
    let at_14_minutes = sign_in(
        &instance,
        "ani@example.org",
        PASSWORD,
        &enrolled.code(0),
        None,
    )
    .await;
    assert_eq!(at_14_minutes.status(), StatusCode::UNAUTHORIZED);
    pass_minutes(&instance, 1).await;
    let at_15_minutes = sign_in(
        &instance,
        "ani@example.org",
        PASSWORD,
        &enrolled.code(0),
        None,
    )
    .await;
    assert_eq!(at_15_minutes.status(), StatusCode::NO_CONTENT);
}

/// platform/staff#Failures from elsewhere on the day of an examination
#[tokio::test]
async fn failures_from_browsers_without_a_device_cookie_leave_the_staff_members_browser() {
    let instance = Instance::start(KERNEL).await;
    let enrolled = enrolled_administrator(&instance, "ani@example.org").await;
    let yesterday = sign_in(
        &instance,
        "ani@example.org",
        PASSWORD,
        &enrolled.code(0),
        None,
    )
    .await;
    assert_eq!(yesterday.status(), StatusCode::NO_CONTENT);
    let her_browser = device_cookie_of(&yesterday);
    move_codes_back(&instance, "ani@example.org").await;
    fail_ten(&instance, &enrolled, None).await;

    let from_her_browser = sign_in(
        &instance,
        "ani@example.org",
        PASSWORD,
        &enrolled.code(0),
        Some(&her_browser),
    )
    .await;

    assert_eq!(from_her_browser.status(), StatusCode::NO_CONTENT);
    assert_ne!(
        device_cookie_of(&from_her_browser),
        her_browser,
        "each sign-in gives a new device cookie"
    );
}

#[tokio::test]
async fn failures_from_a_device_cookie_refuse_it_alone() {
    let instance = Instance::start(KERNEL).await;
    let enrolled = enrolled_administrator(&instance, "ani@example.org").await;
    let signed_in = sign_in(
        &instance,
        "ani@example.org",
        PASSWORD,
        &enrolled.code(0),
        None,
    )
    .await;
    let her_browser = device_cookie_of(&signed_in);
    move_codes_back(&instance, "ani@example.org").await;
    fail_ten(&instance, &enrolled, Some(&her_browser)).await;

    let from_her_browser = sign_in(
        &instance,
        "ani@example.org",
        PASSWORD,
        &enrolled.code(0),
        Some(&her_browser),
    )
    .await;
    let without_a_cookie = sign_in(
        &instance,
        "ani@example.org",
        PASSWORD,
        &enrolled.code(0),
        None,
    )
    .await;

    assert_eq!(from_her_browser.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(
        failures(
            &instance,
            "SELECT max(failed_sign_ins) FROM sign_in_counts WHERE device_cookie_digest IS NOT NULL"
        )
        .await,
        10
    );
    assert_eq!(without_a_cookie.status(), StatusCode::NO_CONTENT);
}

/// A burst of sign-ins sent together takes its places in the count one at
/// a time, so that no more are checked than the count allows before its
/// refusal.
#[tokio::test]
async fn a_burst_of_sign_ins_takes_no_more_places_than_the_count_allows() {
    let instance = Instance::start(KERNEL).await;
    let organization = instance.database.store_organization("Northfield").await;
    instance
        .invite(organization, "ani@example.org", &[Role::Marker])
        .await;
    let ani: StaffMemberId = staff_member_id(&instance, "ani@example.org")
        .await
        .parse()
        .expect("an identifier");

    let mut burst = JoinSet::new();
    for _ in 0..15 {
        let pool = instance.database.pool.clone();
        burst.spawn(async move {
            let mut transaction = organization_transaction(&pool, organization)
                .await
                .expect("a transaction of the organisation");
            let place =
                device_cookies::update_failed_sign_ins(&mut transaction, organization, ani, None)
                    .await
                    .expect("the count is read");
            transaction.commit().await.expect("the place is kept");
            matches!(place, device_cookies::Counted::Taken(_))
        });
    }
    let taken = burst
        .join_all()
        .await
        .into_iter()
        .filter(|taken| *taken)
        .count();

    assert_eq!(taken, 10);
    assert_eq!(
        failures(
            &instance,
            "SELECT failed_sign_ins FROM sign_in_counts WHERE device_cookie_digest IS NULL"
        )
        .await,
        10
    );
}

/// A sign-in that waits for the count while an accepted one ends it takes
/// the first place of the next.
#[tokio::test]
async fn a_sign_in_beside_an_accepted_one_starts_the_count_again() {
    let instance = Instance::start(KERNEL).await;
    let enrolled = enrolled_administrator(&instance, "ani@example.org").await;
    let pool = &instance.database.pool;
    fail_ten(&instance, &enrolled, None).await;
    pass_minutes(&instance, 15).await;
    let mut accepted = pool.begin().await.expect("a transaction");
    sqlx::query("SELECT FROM sign_in_counts WHERE device_cookie_digest IS NULL FOR UPDATE")
        .execute(&mut *accepted)
        .await
        .expect("the count locked");

    let code = enrolled.code(0);
    let (refused, ()) = tokio::join!(
        sign_in(
            &instance,
            "ani@example.org",
            "not the password of ani",
            &code,
            None
        ),
        async {
            wait_for_locks(pool, 1).await;
            sqlx::query("DELETE FROM sign_in_counts WHERE device_cookie_digest IS NULL")
                .execute(&mut *accepted)
                .await
                .expect("the count ended");
            accepted.commit().await.expect("the end committed");
        },
    );

    assert_eq!(problem(&refused)["code"], "sign_in_failed");
    let count = "SELECT failed_sign_ins FROM sign_in_counts WHERE device_cookie_digest IS NULL";
    assert_eq!(failures(&instance, count).await, 1);
}

/// platform/staff#Hundredth failure
#[tokio::test]
async fn the_hundredth_failure_refuses_sign_ins_until_a_reset() {
    let instance = Instance::start(KERNEL).await;
    let enrolled = enrolled_administrator(&instance, "rina@example.org").await;
    let session = instance.signed_in(&enrolled).await;
    let ani = instance
        .enroll(
            &invited(&instance, &session, "ani@example.org").await,
            "ani@example.org",
        )
        .await;
    // Through the API, 99 failures wait 15 minutes after each 10, longer than a test may wait.
    sqlx::query(
        "INSERT INTO sign_in_counts (organization_id, staff_member_id, failed_sign_ins)
         SELECT organization_id, staff_member_id, 99 FROM staff_members WHERE email_address = $1",
    )
    .bind("ani@example.org")
    .execute(&instance.database.pool)
    .await
    .expect("the 99 failures before");

    let hundredth = sign_in(
        &instance,
        "ani@example.org",
        "not the password",
        &ani.code(0),
        None,
    )
    .await;
    assert_eq!(hundredth.status(), StatusCode::UNAUTHORIZED);
    pass_minutes(&instance, 15).await;
    let later = sign_in(&instance, "ani@example.org", PASSWORD, &ani.code(0), None).await;
    assert_eq!(
        later.status(),
        StatusCode::UNAUTHORIZED,
        "15 minutes do not end it"
    );

    let ani_id = staff_member_id(&instance, "ani@example.org").await;
    let reset: Value = instance
        .with_session(
            Method::POST,
            &format!("/v1/staff-members/{ani_id}/reset"),
            &session,
        )
        .send_checked()
        .await
        .json();
    let link = reset["reset_link"].as_str().expect("a reset link");
    let enrolled_again = instance
        .enroll(link.split_once('#').expect("a secret").1, "ani@example.org")
        .await;
    let after_reset = sign_in(
        &instance,
        "ani@example.org",
        PASSWORD,
        &enrolled_again.code(0),
        None,
    )
    .await;
    assert_eq!(after_reset.status(), StatusCode::NO_CONTENT);
}

/// platform/staff#Lost computer
#[tokio::test]
async fn a_device_cookie_a_reset_ended_is_counted_with_the_browsers_that_present_none() {
    let instance = Instance::start(KERNEL).await;
    let enrolled = enrolled_administrator(&instance, "rina@example.org").await;
    let session = instance.signed_in(&enrolled).await;
    let invitation = invited(&instance, &session, "ani@example.org").await;
    let ani = instance.enroll(&invitation, "ani@example.org").await;
    let signed_in = sign_in(&instance, "ani@example.org", PASSWORD, &ani.code(0), None).await;
    let stolen = device_cookie_of(&signed_in);
    let ani_id = staff_member_id(&instance, "ani@example.org").await;

    let reset: Value = instance
        .with_session(
            Method::POST,
            &format!("/v1/staff-members/{ani_id}/reset"),
            &session,
        )
        .send_checked()
        .await
        .json();
    let link = reset["reset_link"].as_str().expect("a reset link");
    let secret = link.split_once('#').expect("a secret").1;
    let password_set = instance.set_password(secret, PASSWORD).await;
    assert_eq!(password_set.status(), StatusCode::NO_CONTENT);
    let enrollment: Value = instance.start_enrollment(secret).await.json();
    let totp_secret = crate::instance::disclosed(&enrollment);
    let confirmed = instance
        .confirm_enrollment(secret, &crate::instance::code_now(&totp_secret))
        .await;
    let her_new_browser = device_cookie_of(&confirmed);
    move_codes_back(&instance, "ani@example.org").await;
    let again = Enrolled {
        email_address: "ani@example.org".to_owned(),
        totp_secret,
    };
    fail_ten(&instance, &again, Some(&stolen)).await;

    let without_a_cookie =
        sign_in(&instance, "ani@example.org", PASSWORD, &again.code(0), None).await;
    let from_her_new_browser = sign_in(
        &instance,
        "ani@example.org",
        PASSWORD,
        &again.code(0),
        Some(&her_new_browser),
    )
    .await;

    assert_eq!(without_a_cookie.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(from_her_new_browser.status(), StatusCode::NO_CONTENT);
}
