//! A staff member's own operations: reading their staff member with its
//! roles and scopes, setting their locale, and changing their password.

use provatia_platform::access::Role;
use provatia_platform::database::organization_transaction;
use provatia_platform::staff::passwords::{HashError, Hashing};
use provatia_platform::staff::sessions::{self, Credentials, SignInError, SignedIn};
use provatia_platform::staff::{self, totp};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::instance::{
    Answer, Instance, PASSWORD, SendChecked, clear_of_step_end, sealing_key, session_of,
};
use crate::support::{
    KERNEL, audit_trail, enrolled_administrator, move_codes_back, staff_member_id,
};

/// The answer to a change of the password of the staff session `session`
/// to `password`, given `current_password` and `code`.
async fn change_password(
    instance: &Instance,
    session: &str,
    current_password: &str,
    password: &str,
    code: &str,
) -> Answer {
    instance
        .with_session(Method::POST, "/v1/me/password", session)
        .json(&json!({
            "current_password": current_password,
            "password": password,
            "code": code,
        }))
        .send_checked()
        .await
}

/// The status of reading one's own staff member with `session`.
async fn me_status(instance: &Instance, session: &str) -> StatusCode {
    instance
        .with_session(Method::GET, "/v1/me", session)
        .send_checked()
        .await
        .status()
}

/// The staff member with `email_address`, as a staff session of theirs names
/// them.
async fn signed_in_as(instance: &Instance, email_address: &str) -> SignedIn {
    let (organization, staff_member) = staff::load_by_email_address(
        &instance.database.pool,
        &email_address.parse().expect("an email address"),
    )
    .await
    .expect("the directory is read")
    .expect("the staff member");
    SignedIn {
        organization,
        staff_member,
    }
}

#[tokio::test]
async fn a_staff_member_chooses_their_locale_and_removes_the_choice() {
    let instance = Instance::start(KERNEL).await;
    let enrolled = enrolled_administrator(&instance, "ani@example.org").await;
    let session = instance.signed_in(&enrolled).await;
    let mut answers = Vec::new();
    for locale in [json!("id"), json!("id"), json!("fr"), Value::Null] {
        answers.push(
            instance
                .patch("/v1/me", &session, &json!({ "locale": locale }))
                .await,
        );
    }
    let [chosen, repeated, refused, removed] = <[Answer; 4]>::try_from(answers).expect("4 answers");

    assert_eq!(chosen.status(), StatusCode::OK);
    let me: Value = chosen.json();
    assert_eq!(me["locale"], "id");
    assert_eq!(repeated.status(), StatusCode::OK);
    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(removed.status(), StatusCode::OK);
    let me: Value = removed.json();
    assert_eq!(me["locale"], Value::Null);
    let set = audit_trail(&instance)
        .await
        .into_iter()
        .filter(|(_, action, _)| action == "staff.set_locale")
        .count();
    assert_eq!(set, 2, "the choice and its removal, and not the repeat");
}

/// platform/access#Marker reads their own roles
/// platform/access#Marker sets a locale
#[tokio::test]
async fn a_marker_reads_their_own_roles_and_sets_their_locale() {
    let instance = Instance::start(KERNEL).await;
    let organization = instance.database.store_organization("Northfield").await;
    let session = instance
        .staff_session(organization, "ani@example.org", &[Role::Marker])
        .await;

    let me: Value = instance
        .with_session(Method::GET, "/v1/me", &session)
        .send_checked()
        .await
        .json();
    let set = instance
        .patch("/v1/me", &session, &json!({ "locale": "id" }))
        .await;

    assert_eq!(me["roles"], json!(["marker"]));
    assert_eq!(me["scopes"], json!(["marks:write"]));
    assert_eq!(me["locale"], Value::Null);
    assert_eq!(set.status(), StatusCode::OK);
    assert_eq!(set.json::<Value>()["locale"], "id");
}

/// platform/staff#Second browser
#[tokio::test]
async fn a_password_changed_on_one_browser_ends_the_session_of_the_other() {
    let instance = Instance::start(KERNEL).await;
    let enrolled = enrolled_administrator(&instance, "ani@example.org").await;
    let first = instance.signed_in(&enrolled).await;
    move_codes_back(&instance, "ani@example.org").await;
    let second = instance.signed_in(&enrolled).await;
    move_codes_back(&instance, "ani@example.org").await;

    let changed = change_password(
        &instance,
        &first,
        PASSWORD,
        "tujuh belas huruf baru",
        &enrolled.code(0),
    )
    .await;

    assert_eq!(changed.status(), StatusCode::NO_CONTENT);
    assert_eq!(
        me_status(&instance, &session_of(&changed)).await,
        StatusCode::OK
    );
    assert_eq!(
        me_status(&instance, &first).await,
        StatusCode::UNAUTHORIZED,
        "the cookie from before the change"
    );
    assert_eq!(
        me_status(&instance, &second).await,
        StatusCode::UNAUTHORIZED
    );
    let ani = staff_member_id(&instance, "ani@example.org").await;
    assert_eq!(
        audit_trail(&instance).await.last(),
        Some(&(
            "staff_member".to_owned(),
            "staff.change_password".to_owned(),
            ani
        ))
    );
    move_codes_back(&instance, "ani@example.org").await;
    let old = instance
        .sign_in("ani@example.org", PASSWORD, &enrolled.code(0))
        .await;
    assert_eq!(old.status(), StatusCode::UNAUTHORIZED);
    let new = instance
        .sign_in(
            "ani@example.org",
            "tujuh belas huruf baru",
            &enrolled.code(0),
        )
        .await;
    assert_eq!(new.status(), StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn a_wrong_current_password_and_a_wrong_code_are_refused_alike_and_change_nothing() {
    let instance = Instance::start(KERNEL).await;
    let enrolled = enrolled_administrator(&instance, "ani@example.org").await;
    let session = instance.signed_in(&enrolled).await;
    move_codes_back(&instance, "ani@example.org").await;
    let before = audit_trail(&instance).await;

    let wrong_password = change_password(
        &instance,
        &session,
        "not the password set",
        "tujuh belas huruf baru",
        &enrolled.code(0),
    )
    .await;
    let wrong_code = change_password(
        &instance,
        &session,
        PASSWORD,
        "tujuh belas huruf baru",
        "000000",
    )
    .await;

    let refusals =
        [wrong_password, wrong_code].map(|answer| (answer.status(), answer.json::<Value>()));
    assert_eq!(refusals[0].0, StatusCode::FORBIDDEN);
    assert_eq!(refusals[0].1["code"], "reauthentication_failed");
    assert_eq!(
        refusals[0], refusals[1],
        "neither answer says which was wrong"
    );
    let ani = staff_member_id(&instance, "ani@example.org").await;
    let failed = (
        "staff_member".to_owned(),
        "staff.sign_in_failed".to_owned(),
        ani,
    );
    assert_eq!(
        audit_trail(&instance).await,
        [before, vec![failed.clone(), failed]].concat()
    );
    let signed_in = instance
        .sign_in("ani@example.org", PASSWORD, &enrolled.code(0))
        .await;
    assert_eq!(signed_in.status(), StatusCode::NO_CONTENT);
}

/// platform/staff#Guesses through a staff session
#[tokio::test]
async fn ten_wrong_current_passwords_have_the_right_one_refused_as_a_sign_in_is() {
    let instance = Instance::start(KERNEL).await;
    let enrolled = enrolled_administrator(&instance, "ani@example.org").await;
    let session = instance.signed_in(&enrolled).await;
    move_codes_back(&instance, "ani@example.org").await;
    let change = async |current: &str| {
        let code = enrolled.code(0);
        change_password(
            &instance,
            &session,
            current,
            "tujuh belas huruf baru",
            &code,
        )
        .await
        .status()
    };
    for _ in 0..10 {
        assert_eq!(change("not the password set").await, StatusCode::FORBIDDEN);
    }

    assert_eq!(change(PASSWORD).await, StatusCode::FORBIDDEN);
    let signed_in = instance
        .sign_in("ani@example.org", PASSWORD, &enrolled.code(0))
        .await;
    assert_eq!(signed_in.status(), StatusCode::UNAUTHORIZED);

    // Sign-ins are refused for 15 minutes, longer than a test may wait.
    sqlx::query("UPDATE sign_in_counts SET sign_ins_refused_until = now() - interval '1 second'")
        .execute(&instance.database.pool)
        .await
        .expect("the 15 minutes pass");
    assert_eq!(change(PASSWORD).await, StatusCode::NO_CONTENT);
    let failures: i32 = sqlx::query_scalar("SELECT max(failed_sign_ins) FROM sign_in_counts")
        .fetch_one(&instance.database.pool)
        .await
        .expect("the counts");
    assert_eq!(failures, 0, "the count starts again");
}

/// The change waits for the only turn first, and another password for the
/// turn after it, which it keeps.
#[tokio::test]
async fn a_change_without_a_turn_for_its_second_hash_counts_as_no_failure() {
    let instance = Instance::start(KERNEL).await;
    let enrolled = enrolled_administrator(&instance, "ani@example.org").await;
    let member = signed_in_as(&instance, "ani@example.org").await;
    let hashing = Hashing::new(1);
    let held = hashing.turn().await.expect("the only turn");
    let (key, code) = (sealing_key(), enrolled.code(0));
    let credentials = Credentials {
        password: PASSWORD,
        code: &code,
        device_cookie: None,
    };

    let (refused, _next) = tokio::join!(
        sessions::check_password_change(
            &instance.database.pool,
            &key,
            &hashing,
            member,
            &credentials,
            totp::step_at(provatia_service_testing::seconds_since_epoch()),
            "tujuh belas huruf baru".parse().expect("a password"),
        ),
        async { tokio::join!(hashing.turn(), async { drop(held) }).0 },
    );

    assert!(
        matches!(refused, Err(SignInError::Hash(HashError::Busy))),
        "{refused:?}"
    );
    let failures: Option<i32> =
        sqlx::query_scalar("SELECT max(failed_sign_ins) FROM sign_in_counts")
            .fetch_one(&instance.database.pool)
            .await
            .expect("the counts");
    assert_eq!(failures.unwrap_or_default(), 0);
}

#[tokio::test]
async fn a_code_used_for_a_change_is_refused_for_the_next() {
    let instance = Instance::start(KERNEL).await;
    let enrolled = enrolled_administrator(&instance, "ani@example.org").await;
    let session = instance.signed_in(&enrolled).await;
    move_codes_back(&instance, "ani@example.org").await;
    clear_of_step_end().await;
    let code = enrolled.code(0);

    let changed = change_password(
        &instance,
        &session,
        PASSWORD,
        "tujuh belas huruf baru",
        &code,
    )
    .await;
    let again = change_password(
        &instance,
        &session_of(&changed),
        "tujuh belas huruf baru",
        "delapan belas huruf lagi",
        &code,
    )
    .await;

    assert_eq!(changed.status(), StatusCode::NO_CONTENT);
    assert_eq!(again.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn a_new_password_that_is_the_email_address_is_refused_as_too_common() {
    let instance = Instance::start(KERNEL).await;
    let enrolled = enrolled_administrator(&instance, "ani.wijaya@example.org").await;
    let session = instance.signed_in(&enrolled).await;
    move_codes_back(&instance, "ani.wijaya@example.org").await;

    let refused = change_password(
        &instance,
        &session,
        PASSWORD,
        "Ani.Wijaya@Example.org",
        &enrolled.code(0),
    )
    .await;

    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(refused.json::<Value>()["code"], "password_too_common");
}

/// A sign-in or a change checked against the password a change of password
/// then replaced records no code, so that it keeps no staff session.
#[tokio::test]
async fn a_check_against_a_replaced_password_records_no_code() {
    let instance = Instance::start(KERNEL).await;
    let enrolled = enrolled_administrator(&instance, "ani@example.org").await;
    let session = instance.signed_in(&enrolled).await;
    move_codes_back(&instance, "ani@example.org").await;
    let member = signed_in_as(&instance, "ani@example.org").await;
    clear_of_step_end().await;
    let checked = sessions::reauthenticate(
        &instance.database.pool,
        &sealing_key(),
        &Hashing::default(),
        member,
        &Credentials {
            password: PASSWORD,
            code: &enrolled.code(0),
            device_cookie: None,
        },
        totp::step_at(provatia_service_testing::seconds_since_epoch()),
    )
    .await
    .expect("the password and the code of the current step");

    let changed = change_password(
        &instance,
        &session,
        PASSWORD,
        "tujuh belas huruf baru",
        &enrolled.code(1),
    )
    .await;
    assert_eq!(changed.status(), StatusCode::NO_CONTENT);
    let mut transaction = organization_transaction(&instance.database.pool, member.organization)
        .await
        .expect("a transaction of the organisation");
    let (kept, _) = sessions::authenticate(&instance.database.pool, &session_of(&changed))
        .await
        .expect("the staff session is read")
        .expect("the staff session");
    let late = sessions::change_password(
        &mut transaction,
        member.organization,
        &checked,
        "a hash",
        kept,
    )
    .await;

    assert!(matches!(late, Err(SignInError::Failed)), "{late:?}");
}
