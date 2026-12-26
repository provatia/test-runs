//! Confirming who one is before a change of who signs in, and seeing and
//! ending one's own staff sessions.

use provatia_platform::access::Role;
use reqwest::header::{CONTENT_TYPE, USER_AGENT};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::instance::{Answer, Enrolled, Instance, PASSWORD, SendChecked, session_of};
use crate::support::{
    KERNEL, audit_trail, enrolled_administrator, move_codes_back, staff_member_id,
    transaction_of_the_organization,
};

/// The administrator of the tests.
const ANI: &str = "ani@example.org";

/// An instance with Ani, an administrator, and a staff session of theirs whose
/// sign-in is an hour old and whose last request is new.
async fn an_hour_after_the_sign_in() -> (Instance, Enrolled, String) {
    let instance = Instance::start(KERNEL).await;
    let ani = enrolled_administrator(&instance, ANI).await;
    move_confirmations_back(&instance, "1 hour").await;
    let session = ani.session.clone();
    (instance, ani, session)
}

/// A staff session of Budi, a marker of Ani's organisation.
async fn colleague(instance: &Instance) -> String {
    let (_, organization) = transaction_of_the_organization(instance).await;
    instance
        .staff_session(organization, "budi@example.org", &[Role::Marker])
        .await
}

/// Moves the last confirmation of every staff session `by` a PostgreSQL
/// interval back in time, longer than a test may wait.
async fn move_confirmations_back(instance: &Instance, by: &str) {
    sqlx::query("UPDATE staff_sessions SET confirmed_at = confirmed_at - $1::interval")
        .bind(by)
        .execute(&instance.database.pool)
        .await
        .expect("the confirmations moved back");
}

/// The answer to a confirmation in `session` with `password` and `code`.
async fn confirm(instance: &Instance, session: &str, password: &str, code: &str) -> Answer {
    instance
        .post(
            "/v1/me/confirmation",
            session,
            &json!({ "password": password, "code": code }),
        )
        .await
}

/// The secret of `session` after `enrolled` confirmed who they are in it.
async fn confirmed(instance: &Instance, session: &str, enrolled: &Enrolled) -> String {
    let answer = confirm(instance, session, PASSWORD, &enrolled.code(0)).await;
    assert_eq!(answer.status(), StatusCode::NO_CONTENT, "{}", answer.text());
    move_codes_back(instance, &enrolled.email_address).await;
    session_of(&answer)
}

/// The answer to the creation of a staff member with `email_address`.
async fn create(instance: &Instance, session: &str, email_address: &str) -> Answer {
    instance
        .post(
            "/v1/staff-members",
            session,
            &json!({
                "email_address": email_address,
                "display_name": "Budi Santoso",
                "roles": ["marker"],
            }),
        )
        .await
}

/// The staff sessions `session` lists.
async fn sessions(instance: &Instance, session: &str) -> Vec<Value> {
    let listed = instance.get("/v1/me/staff-sessions", session).await;
    assert_eq!(listed.status(), StatusCode::OK);
    let page: Value = listed.json();
    page["data"].as_array().expect("a page").clone()
}

fn assert_confirmation_required(answer: &Answer) {
    assert_eq!(answer.status(), StatusCode::FORBIDDEN);
    assert_eq!(answer.json::<Value>()["code"], "confirmation_required");
}

/// platform/sign-in#Ten colleagues added
#[tokio::test]
async fn ten_staff_members_are_created_after_one_confirmation() {
    let (instance, ani, session) = an_hour_after_the_sign_in().await;
    let refused = create(&instance, &session, "budi-0@example.org").await;
    assert_confirmation_required(&refused);
    let import = async |session: &str| {
        instance
            .with_session(Method::POST, "/v1/staff-members/import", session)
            .header(CONTENT_TYPE, "text/csv")
            .body(
                "name,email_address,roles,examination,room\n\
                 Citra Dewi,citra@example.org,marker,,\nDian,dian@example.org,marker,,\n",
            )
            .send_checked()
            .await
    };
    assert_confirmation_required(&import(&session).await);

    let session = confirmed(&instance, &session, &ani).await;
    move_confirmations_back(&instance, "9 minutes 30 seconds").await;
    for number in 0..10 {
        let created = create(&instance, &session, &format!("budi-{number}@example.org")).await;
        assert_eq!(created.status(), StatusCode::CREATED, "{}", created.text());
    }
    let imported = import(&session).await;
    assert_eq!(imported.columns(["invitation_link"]).len(), 2);
}

/// platform/sign-in#Confirmation of 10 minutes ago
#[tokio::test]
async fn a_credential_is_issued_10_minutes_after_a_confirmation_only_once_confirmed_again() {
    let (instance, ani, session) = an_hour_after_the_sign_in().await;
    let session = confirmed(&instance, &session, &ani).await;
    move_confirmations_back(&instance, "10 minutes 1 second").await;
    let issue = async |session: &str| {
        instance
            .with_session(Method::POST, "/v1/platform-credentials", session)
            .header("Idempotency-Key", "proctoring-2027")
            .json(&json!({ "name": "Proctoring", "scopes": ["events:read"] }))
            .send_checked()
            .await
    };

    assert_confirmation_required(&issue(&session).await);
    let listed = instance.get("/v1/platform-credentials", &session).await;
    assert_eq!(listed.json::<Value>()["data"], json!([]));

    let session = confirmed(&instance, &session, &ani).await;
    let issued = issue(&session).await;
    assert_eq!(issued.status(), StatusCode::CREATED, "{}", issued.text());
    assert!(issued.json::<Value>()["secret"].is_string());
}

/// platform/sign-in#Confirmation in another browser
#[tokio::test]
async fn a_confirmation_in_one_browser_confirms_nothing_in_another() {
    let (instance, ani, first) = an_hour_after_the_sign_in().await;
    let second = instance.signed_in(&ani).await;
    move_codes_back(&instance, ANI).await;
    move_confirmations_back(&instance, "1 hour").await;
    let budi = colleague(&instance).await;
    let reset = format!(
        "/v1/staff-members/{}/reset",
        staff_member_id(&instance, "budi@example.org").await
    );

    let first = confirmed(&instance, &first, &ani).await;

    let refused = instance.post(&reset, &second, None).await;
    assert_confirmation_required(&refused);
    let me = instance.get("/v1/me", &budi).await;
    assert_eq!(me.status(), StatusCode::OK);
    let made = instance.post(&reset, &first, None).await;
    assert_eq!(made.status(), StatusCode::OK, "{}", made.text());
}

/// platform/sign-in#Unattended screen
#[tokio::test]
async fn a_colleague_is_made_no_administrator_from_an_unattended_screen() {
    let (instance, _, session) = an_hour_after_the_sign_in().await;
    colleague(&instance).await;
    let path = format!(
        "/v1/staff-members/{}",
        staff_member_id(&instance, "budi@example.org").await
    );
    let before = audit_trail(&instance).await;

    for change in [
        json!({ "roles": ["administrator"] }),
        json!({ "email_address": "somebody@example.org" }),
    ] {
        assert_confirmation_required(&instance.patch(&path, &session, &change).await);
    }
    let wrong = confirm(&instance, &session, "not the password set", "000000").await;

    assert_eq!(wrong.status(), StatusCode::FORBIDDEN);
    assert_eq!(wrong.json::<Value>()["code"], "reauthentication_failed");
    let budi: Value = instance.get(&path, &session).await.json();
    assert_eq!(budi["roles"], json!(["marker"]));
    assert_eq!(budi["email_address"], "budi@example.org");
    let failed = (
        "staff_member".to_owned(),
        "staff.sign_in_failed".to_owned(),
        staff_member_id(&instance, ANI).await,
    );
    assert_eq!(
        audit_trail(&instance).await,
        [before, vec![failed]].concat()
    );
}

/// platform/sign-in#Deactivated colleague activated
#[tokio::test]
async fn a_deactivated_colleague_is_activated_only_after_a_confirmation() {
    let (instance, ani, session) = an_hour_after_the_sign_in().await;
    let budi = colleague(&instance).await;
    let id = staff_member_id(&instance, "budi@example.org").await;
    let path = format!("/v1/staff-members/{id}");
    let activation = format!("{path}/activation");
    let active = instance.post(&activation, &session, None).await;
    assert_eq!(active.status(), StatusCode::OK, "it activates nobody");

    let deactivated = instance
        .post(&format!("{path}/deactivation"), &session, None)
        .await;
    let refused = instance.post(&activation, &session, None).await;

    assert_eq!(deactivated.status(), StatusCode::OK);
    assert_confirmation_required(&refused);
    let still: Value = instance.get(&path, &session).await.json();
    assert_eq!(still["active"], false);
    let me = instance.get("/v1/me", &budi).await;
    assert_eq!(me.status(), StatusCode::UNAUTHORIZED);
    let session = confirmed(&instance, &session, &ani).await;
    let activated = instance.post(&activation, &session, None).await;
    assert_eq!(activated.json::<Value>()["active"], true);
}

/// platform/sign-in#Colleague renamed
#[tokio::test]
async fn a_name_is_changed_beside_the_roles_a_colleague_has_without_a_confirmation() {
    let (instance, _, session) = an_hour_after_the_sign_in().await;
    let path = format!(
        "/v1/staff-members/{}",
        staff_member_id(&instance, ANI).await
    );

    let renamed = instance
        .patch(
            &path,
            &session,
            &json!({
                "display_name": "Ani Wijaya",
                "email_address": ANI,
                "roles": ["administrator"],
            }),
        )
        .await;

    assert_eq!(renamed.status(), StatusCode::OK, "{}", renamed.text());
}

/// platform/sign-in#Cookie taken before a confirmation
#[tokio::test]
async fn a_cookie_taken_before_a_confirmation_is_refused_after_it() {
    let (instance, ani, taken) = an_hour_after_the_sign_in().await;
    let session = confirmed(&instance, &taken, &ani).await;

    let as_thief = create(&instance, &taken, "somebody@example.org").await;

    assert_eq!(as_thief.status(), StatusCode::UNAUTHORIZED);
    let me = instance.get("/v1/me", &session).await;
    assert_eq!(me.status(), StatusCode::OK);
    assert_eq!(sessions(&instance, &session).await.len(), 1);
}

/// platform/sign-in#Session left open on another computer
#[tokio::test]
async fn a_staff_member_ends_their_session_on_another_computer() {
    let instance = Instance::start(KERNEL).await;
    let ani = enrolled_administrator(&instance, ANI).await;
    let shared = instance
        .request(Method::POST, "/v1/sign-in")
        .header(USER_AGENT, "x".repeat(600))
        .json(&json!({ "email_address": ANI, "password": PASSWORD, "code": ani.code(0) }))
        .send_checked()
        .await;
    let shared = session_of(&shared);
    let own = ani.session.clone();
    move_codes_back(&instance, ANI).await;

    let listed = sessions(&instance, &own).await;
    let current: Vec<&Value> = listed.iter().map(|session| &session["current"]).collect();
    assert_eq!(current, [&json!(true), &json!(false)]);
    assert_eq!(listed[1]["user_agent"], "x".repeat(512));
    let path = format!(
        "/v1/me/staff-sessions/{}",
        listed[1]["id"].as_str().expect("an identifier")
    );
    move_confirmations_back(&instance, "1 hour").await;
    assert_confirmation_required(&instance.delete(&path, &own).await);

    let own = confirmed(&instance, &own, &ani).await;
    let ended = instance.delete(&path, &own).await;
    assert_eq!(ended.status(), StatusCode::NO_CONTENT);
    let again = instance.delete(&path, &own).await;
    assert_eq!(again.status(), StatusCode::NOT_FOUND);
    let next = instance.get("/v1/me", &shared).await;
    assert_eq!(next.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(sessions(&instance, &own).await.len(), 1);
    let actions: Vec<String> = audit_trail(&instance)
        .await
        .into_iter()
        .map(|(_, action, _)| action)
        .collect();
    assert_eq!(
        actions[actions.len() - 2..],
        ["staff.confirm", "staff.end_session"]
    );
}

/// platform/sign-in#Session of a colleague
#[tokio::test]
async fn a_staff_member_neither_sees_nor_ends_the_session_of_a_colleague() {
    let instance = Instance::start(KERNEL).await;
    let session = enrolled_administrator(&instance, ANI).await.session;
    let budi = colleague(&instance).await;
    let of_ani = sessions(&instance, &session).await;
    assert_eq!(of_ani.len(), 1);
    assert_eq!(sessions(&instance, &budi).await.len(), 1);

    let path = format!(
        "/v1/me/staff-sessions/{}",
        of_ani[0]["id"].as_str().expect("an identifier")
    );
    let refused = instance.delete(&path, &budi).await;
    let others = instance
        .post("/v1/me/staff-sessions/end-others", &budi, None)
        .await;

    assert_eq!(refused.status(), StatusCode::NOT_FOUND);
    assert_eq!(others.json::<Value>(), json!({ "ended": 0 }));
    let me = instance.get("/v1/me", &session).await;
    assert_eq!(me.status(), StatusCode::OK);
}

/// platform/sign-in#Every other session ended
#[tokio::test]
async fn a_staff_member_ends_every_other_session_of_theirs_at_once() {
    let instance = Instance::start(KERNEL).await;
    let ani = enrolled_administrator(&instance, ANI).await;
    let mut signed_in = vec![ani.session.clone()];
    for _ in 0..2 {
        signed_in.push(instance.signed_in(&ani).await);
        move_codes_back(&instance, ANI).await;
    }
    let end = async || {
        instance
            .post("/v1/me/staff-sessions/end-others", &signed_in[1], None)
            .await
    };
    move_confirmations_back(&instance, "1 hour").await;
    assert_confirmation_required(&end().await);
    move_confirmations_back(&instance, "-1 hour").await;

    assert_eq!(end().await.json::<Value>(), json!({ "ended": 2 }));
    assert_eq!(end().await.json::<Value>(), json!({ "ended": 0 }));

    let mut answers = Vec::new();
    for session in &signed_in {
        let me = instance.get("/v1/me", session).await;
        answers.push(me.status().as_u16());
    }
    assert_eq!(answers, [401, 200, 401]);
    let recorded = audit_trail(&instance)
        .await
        .iter()
        .filter(|(_, action, _)| action == "staff.end_session")
        .count();
    assert_eq!(recorded, 2);
}
