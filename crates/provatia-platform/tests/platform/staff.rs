//! The first administrator, created by command with an invitation link,
//! the password set and the enrolment in two-step verification made
//! through the link, and the reset link the operator's command issues.

use provatia_platform::staff::totp::{self, DIGITS};
use provatia_service_testing::http_client;
use reqwest::header::{COOKIE, SET_COOKIE, WWW_AUTHENTICATE};
use reqwest::{Method, StatusCode, Url};
use serde_json::{Value, json};

use crate::instance::{
    Instance, PASSWORD, PUBLIC_URL, SendChecked, code_now, disclosed, session_of,
};
use crate::support::{
    KERNEL, audit_trail, create_administrator, enrolled_administrator, invitation,
    reset_by_command, staff_member_id, stored_hash,
};

/// The two-step verification secret stored for the staff member with
/// `email_address`, sealed.
async fn stored_totp_secret(instance: &Instance, email_address: &str) -> Option<Vec<u8>> {
    sqlx::query_scalar("SELECT totp_secret FROM staff_members WHERE email_address = $1")
        .bind(email_address)
        .fetch_one(&instance.database.pool)
        .await
        .expect("the staff member")
}

#[tokio::test]
async fn the_command_prints_an_invitation_link_of_an_administrator() {
    let instance = Instance::start(KERNEL).await;
    let organization = instance.database.store_organization("Northfield").await;
    let output = create_administrator(&instance, organization, "rina@example.org");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        stdout.starts_with(&format!("{PUBLIC_URL}invitation#{organization}_")),
        "{stdout}"
    );
    let roles: Vec<String> = sqlx::query_scalar(
        "SELECT roles FROM staff_members WHERE email_address = 'rina@example.org'",
    )
    .fetch_one(&instance.database.pool)
    .await
    .expect("the staff member's roles");
    assert_eq!(roles, ["administrator"]);

    let again = create_administrator(&instance, organization, "Rina@Example.org");
    assert_eq!(again.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&again.stderr)
            .contains("another staff member has the email address"),
        "an address in use, whatever its case"
    );
}

/// platform/sign-in#Password of 14 characters
#[tokio::test]
async fn a_password_of_15_characters_is_set_and_one_of_14_refused_naming_the_length() {
    let instance = Instance::start(KERNEL).await;
    let first = invitation(&instance, "ani@example.org").await;
    let second = invitation(&instance, "budi@example.org").await;

    let accepted = instance.set_password(&first, "correct-horse-b").await;
    let refused = instance.set_password(&second, "correct-horse-").await;

    assert_eq!(accepted.status(), StatusCode::NO_CONTENT);
    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let problem: Value = refused.json();
    assert_eq!(problem["code"], "invalid_request");
    assert_eq!(
        problem["errors"],
        json!([{ "field": "/password", "detail": "has 15 to 128 characters" }])
    );
    assert!(stored_hash(&instance, "budi@example.org").await.is_none());
}

/// platform/sign-in#Accented letter typed on another keyboard
#[tokio::test]
async fn a_password_is_accepted_however_the_keyboard_writes_its_accented_letter() {
    let instance = Instance::start(KERNEL).await;
    let secret = invitation(&instance, "ani@example.org").await;
    let set = instance.set_password(&secret, "kucing-oranye-\u{e9}").await;
    assert_eq!(set.status(), StatusCode::NO_CONTENT);
    let totp_secret = disclosed(&instance.start_enrollment(&secret).await.json());
    let confirmed = instance
        .confirm_enrollment(&secret, &code_now(&totp_secret))
        .await;
    assert!(confirmed.status().is_success(), "{}", confirmed.text());
    // So that the code of this step may sign in as well.
    sqlx::query("UPDATE staff_members SET totp_last_step = totp_last_step - 2")
        .execute(&instance.database.pool)
        .await
        .expect("the step moved back");

    let signed_in = instance
        .sign_in(
            "ani@example.org",
            "kucing-oranye-e\u{301}",
            &code_now(&totp_secret),
        )
        .await;

    assert!(signed_in.status().is_success(), "{}", signed_in.text());
}

/// platform/sign-in#Email address as the password
#[tokio::test]
async fn the_email_address_in_another_case_is_refused_as_too_common() {
    let instance = Instance::start(KERNEL).await;
    let secret = invitation(&instance, "ani.wijaya@example.org").await;
    let before = audit_trail(&instance).await;

    let refused = instance
        .set_password(&secret, "Ani.Wijaya@example.org")
        .await;

    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(refused.json::<Value>()["code"], "password_too_common");
    assert!(
        stored_hash(&instance, "ani.wijaya@example.org")
            .await
            .is_none()
    );
    assert_eq!(audit_trail(&instance).await, before);
}

/// platform/sign-in#Names as the password
#[tokio::test]
async fn a_password_made_of_the_organisations_name_and_ones_own_is_refused() {
    let instance = Instance::start(KERNEL).await;
    let secret = invitation(&instance, "ani.wijaya@example.org").await;

    let refused = instance.set_password(&secret, "northfield-ani-2027").await;
    let accepted = instance
        .set_password(&secret, "northfield kucing oranye")
        .await;

    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(refused.json::<Value>()["code"], "password_too_common");
    assert_eq!(accepted.status(), StatusCode::NO_CONTENT);
}

/// platform/sign-in#Password without digits or capitals
/// platform/sign-in#Stored password
#[tokio::test]
async fn a_password_is_stored_as_an_argon2id_hash_of_its_parameters() {
    let instance = Instance::start(KERNEL).await;
    let secret = invitation(&instance, "ani@example.org").await;
    let answer = instance
        .set_password(&secret, "lima belas huruf saja")
        .await;
    assert_eq!(answer.status(), StatusCode::NO_CONTENT);

    let hash = stored_hash(&instance, "ani@example.org")
        .await
        .expect("a password hash");
    assert!(
        hash.starts_with("$argon2id$v=19$m=19456,t=2,p=1$"),
        "{hash}"
    );
    assert!(!hash.contains("lima belas huruf saja"));
    let digests: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM sign_in_links WHERE secret_digest = sha256($1::bytea)",
    )
    .bind(secret.as_bytes())
    .fetch_one(&instance.database.pool)
    .await
    .expect("the link's digest");
    assert_eq!(digests, 1, "the link is stored as its digest");
}

#[tokio::test]
async fn a_password_without_a_link_is_refused() {
    let instance = Instance::start(KERNEL).await;
    let answer = http_client()
        .post(
            instance
                .url()
                .join("/v1/sign-in-link/password")
                .expect("a path"),
        )
        .json(&json!({ "password": "lima belas huruf saja" }))
        .send_checked()
        .await;
    assert_eq!(answer.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(
        answer.headers()[WWW_AUTHENTICATE],
        r#"Bearer realm="sign_in_link""#
    );
}

/// platform/sign-in#Enrolment confirmed by a code
#[tokio::test]
async fn an_enrollment_confirmed_by_a_code_completes_and_discloses_the_secret_once() {
    let instance = Instance::start(KERNEL).await;
    let secret = invitation(&instance, "ani@example.org").await;
    let password = instance
        .set_password(&secret, "lima belas huruf saja")
        .await;
    assert_eq!(password.status(), StatusCode::NO_CONTENT);

    let started = instance.start_enrollment(&secret).await;
    assert_eq!(started.status(), StatusCode::OK);
    let enrollment: Value = started.json();
    let key_uri = enrollment["key_uri"].as_str().expect("a key URI");
    assert!(
        key_uri.starts_with("otpauth://totp/Provatia:ani@example.org?secret="),
        "{key_uri}"
    );
    let totp_secret = disclosed(&enrollment);

    let confirmed = instance
        .confirm_enrollment(&secret, &code_now(&totp_secret))
        .await;
    assert_eq!(confirmed.status(), StatusCode::NO_CONTENT);
    let stored = stored_totp_secret(&instance, "ani@example.org")
        .await
        .expect("the enrolled secret");
    assert!(
        !stored
            .windows(totp_secret.as_bytes().len())
            .any(|window| window == totp_secret.as_bytes()),
        "the secret is stored sealed"
    );
    let again = instance.start_enrollment(&secret).await;
    assert_eq!(
        again.status(),
        StatusCode::UNAUTHORIZED,
        "the link is used up"
    );
}

/// platform/sign-in#First screen after the set-up
/// platform/sign-in#Enrolment confirmed a second time
#[tokio::test]
async fn an_enrollment_signs_its_staff_member_in_once() {
    let instance = Instance::start(KERNEL).await;
    let secret = invitation(&instance, "ani@example.org").await;
    instance.set_password(&secret, PASSWORD).await;
    let enrollment: Value = instance.start_enrollment(&secret).await.json();
    assert_eq!(enrollment["organization_name"], "Northfield");
    assert_eq!(enrollment["roles"], json!(["administrator"]));
    let code = code_now(&disclosed(&enrollment));

    let confirmed = instance.confirm_enrollment(&secret, &code).await;
    let again = instance.confirm_enrollment(&secret, &code).await;

    let me = instance.read("/v1/me", &session_of(&confirmed)).await;
    assert_eq!(me["email_address"], "ani@example.org");
    let actions: Vec<String> = audit_trail(&instance)
        .await
        .into_iter()
        .map(|(_, action, _)| action)
        .collect();
    assert_eq!(
        actions[actions.len() - 2..],
        ["staff.enroll", "staff.sign_in"]
    );
    assert_eq!(again.status(), StatusCode::UNAUTHORIZED);
    assert!(!again.headers().contains_key(SET_COOKIE));
}

/// platform/sign-in#Colleague set up on the same computer
#[tokio::test]
async fn an_enrollment_ends_the_session_its_browser_held() {
    let instance = Instance::start(KERNEL).await;
    let rina = enrolled_administrator(&instance, "rina@example.org").await;
    let former = instance.signed_in(&rina).await;
    let secret = invitation(&instance, "ani@example.org").await;
    instance.set_password(&secret, PASSWORD).await;
    let totp_secret = disclosed(&instance.start_enrollment(&secret).await.json());

    let confirm = async |code: &str| {
        instance
            .request(Method::POST, "/v1/sign-in-link/enrollment/confirmation")
            .bearer_auth(&secret)
            .header(COOKIE, format!("__Host-provatia-staff-session={former}"))
            .json(&json!({ "code": code }))
            .send_checked()
            .await
    };
    let refused = confirm("no code").await;
    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        instance.get("/v1/me", &former).await.status(),
        StatusCode::OK
    );

    let confirmed = confirm(&code_now(&totp_secret)).await;
    assert_eq!(confirmed.status(), StatusCode::NO_CONTENT);
    assert_eq!(
        instance.get("/v1/me", &former).await.status(),
        StatusCode::UNAUTHORIZED
    );
    let signed_out = audit_trail(&instance)
        .await
        .iter()
        .filter(|(_, action, _)| action == "staff.sign_out")
        .count();
    assert_eq!(signed_out, 1);
}

/// platform/sign-in#Code of the enrolment used again
#[tokio::test]
async fn the_code_that_confirmed_an_enrollment_signs_nobody_in() {
    let instance = Instance::start(KERNEL).await;
    let secret = invitation(&instance, "ani@example.org").await;
    let password = "lima belas huruf saja";
    instance.set_password(&secret, password).await;
    let totp_secret = disclosed(&instance.start_enrollment(&secret).await.json());
    let code = code_now(&totp_secret);
    let confirmed = instance.confirm_enrollment(&secret, &code).await;
    assert_eq!(confirmed.status(), StatusCode::NO_CONTENT);
    let repeated = instance.sign_in("ani@example.org", password, &code).await;
    assert_eq!(repeated.status(), StatusCode::UNAUTHORIZED);
}

/// platform/sign-in#Enrolment without a correct code
#[tokio::test]
async fn an_enrollment_with_another_code_does_not_complete() {
    let instance = Instance::start(KERNEL).await;
    let secret = invitation(&instance, "ani@example.org").await;
    instance
        .set_password(&secret, "lima belas huruf saja")
        .await;
    let enrollment: Value = instance.start_enrollment(&secret).await.json();
    let totp_secret = disclosed(&enrollment);
    let step = totp::step_at(provatia_service_testing::seconds_since_epoch());
    let given = [step, step - 1].map(|step| totp_secret.code(step, DIGITS));
    let other = (0..1_000_000)
        .find(|code| !given.contains(code))
        .expect("another code");

    let refused = instance
        .confirm_enrollment(&secret, &format!("{other:06}"))
        .await;
    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let problem: Value = refused.json();
    assert_eq!(problem["errors"][0]["field"], "/code");
    assert!(
        stored_totp_secret(&instance, "ani@example.org")
            .await
            .is_none()
    );
    let signed_in = instance
        .sign_in("ani@example.org", PASSWORD, &format!("{other:06}"))
        .await;
    assert_eq!(signed_in.status(), StatusCode::UNAUTHORIZED);
    let confirmed = instance
        .confirm_enrollment(&secret, &code_now(&totp_secret))
        .await;
    assert_eq!(
        confirmed.status(),
        StatusCode::NO_CONTENT,
        "the link is still usable"
    );
}

#[tokio::test]
async fn an_enrollment_follows_the_password_and_a_confirmation_the_enrollment() {
    let instance = Instance::start(KERNEL).await;
    let secret = invitation(&instance, "ani@example.org").await;

    let early_enrollment = instance.start_enrollment(&secret).await;
    let early_confirmation = instance.confirm_enrollment(&secret, "123456").await;
    instance
        .set_password(&secret, "lima belas huruf saja")
        .await;
    let unstarted = instance.confirm_enrollment(&secret, "123456").await;

    assert_eq!(early_enrollment.status(), StatusCode::CONFLICT);
    let problem: Value = early_enrollment.json();
    assert_eq!(problem["code"], "password_not_set");
    for answer in [early_confirmation, unstarted] {
        assert_eq!(answer.status(), StatusCode::CONFLICT);
        let problem: Value = answer.json();
        assert_eq!(problem["code"], "enrollment_not_started");
    }
}

/// platform/staff#New organisation
#[tokio::test]
async fn the_first_administrator_signs_in_through_the_printed_link() {
    let instance = Instance::start(KERNEL).await;
    let enrolled = enrolled_administrator(&instance, "rina@example.org").await;

    let session = instance.signed_in(&enrolled).await;
    let me: Value = instance.get("/v1/me", &session).await.json();
    assert_eq!(me["email_address"], "rina@example.org");
    assert_eq!(me["roles"], json!(["administrator"]));
}

/// platform/staff#Only administrator locked out
#[tokio::test]
async fn the_command_prints_a_reset_link_with_which_the_only_administrator_signs_in_again() {
    let instance = Instance::start(KERNEL).await;
    enrolled_administrator(&instance, "rina@example.org").await;

    let output = reset_by_command(&instance, "Rina@Example.org");

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let link = Url::parse(String::from_utf8_lossy(&output.stdout).trim()).expect("a reset link");
    assert_eq!(
        link.as_str().split('#').next(),
        Some(format!("{PUBLIC_URL}reset").as_str())
    );
    let rina = staff_member_id(&instance, "rina@example.org").await;
    assert_eq!(
        audit_trail(&instance).await.last(),
        Some(&("operator".to_owned(), "staff.reset".to_owned(), rina))
    );
    let enrolled = instance
        .enroll(
            link.fragment().expect("the link's secret"),
            "rina@example.org",
        )
        .await;
    let session = instance.signed_in(&enrolled).await;
    let me = instance.get("/v1/me", &session).await;
    assert_eq!(me.status(), StatusCode::OK);
}

#[tokio::test]
async fn the_reset_command_refuses_an_address_no_staff_member_has() {
    let instance = Instance::start(KERNEL).await;

    let output = reset_by_command(&instance, "nobody@example.org");

    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr)
            .contains("no staff member has the email address nobody@example.org"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}
