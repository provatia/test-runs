//! The staff members of an organisation, created, listed, retrieved,
//! changed, reset, deactivated, and activated by an administrator, the
//! removal of the name of one who left, the links a creation and a reset
//! disclose, and the refusal of a change that leaves no administrator who
//! can sign in.

use provatia_platform::access::Role;
use provatia_platform::database::organization_transaction;
use provatia_platform::staff::totp::{self, DIGITS};
use provatia_platform::staff::{self, ChangeError, StaffMemberChange};
use reqwest::header::{SET_COOKIE, WWW_AUTHENTICATE};
use reqwest::{StatusCode, Url};
use serde_json::{Value, json};

use crate::examinations::draft;
use crate::instance::{
    Answer, Instance, PASSWORD, PUBLIC_URL, clear_of_step_end, code_now, disclosed, wait_for_locks,
};
use crate::support::{
    KERNEL, audit_trail, move_codes_back, signed_in, staff_member_id, stored_hash,
    transaction_of_the_organization,
};

/// The answer to the creation by the staff session `session` of the staff
/// member `email_address`, an invigilator.
async fn create(instance: &Instance, session: &str, email_address: &str) -> Answer {
    instance
        .post(
            "/v1/staff-members",
            session,
            &json!({
                "email_address": email_address,
                "display_name": "Ani Wijaya",
                "roles": ["invigilator"],
            }),
        )
        .await
}

/// The secret of `link`, a sign-in link of the staff interface's page
/// `page`.
fn link_secret(link: &Value, page: &str) -> String {
    let link = Url::parse(link.as_str().expect("a link")).expect("a URL");
    assert_eq!(
        link.as_str().split('#').next(),
        Some(format!("{PUBLIC_URL}{page}").as_str())
    );
    link.fragment().expect("the link's secret").to_owned()
}

/// The secret of the invitation link a creation answered with.
fn invitation_secret(created: &Value) -> String {
    link_secret(&created["invitation_link"], "invitation")
}

/// The answer to `action`, `deactivation` or `activation`, of the staff member
/// `staff_member` by the staff session `session`.
async fn act(instance: &Instance, session: &str, staff_member: &str, action: &str) -> Answer {
    instance
        .post(
            &format!("/v1/staff-members/{staff_member}/{action}"),
            session,
            None,
        )
        .await
}

/// The answer to the removal of the name of `staff_member` by the staff
/// session `session`.
async fn remove_name(instance: &Instance, session: &str, staff_member: &str) -> Answer {
    instance
        .delete(&format!("/v1/staff-members/{staff_member}/name"), session)
        .await
}

/// The staff member `staff_member`, as the staff session `session` of an
/// administrator reads them.
async fn retrieved(instance: &Instance, session: &str, staff_member: &str) -> Value {
    instance
        .get(&format!("/v1/staff-members/{staff_member}"), session)
        .await
        .json()
}

/// The identifier of `ani@example.org`, invited and deactivated by the staff
/// session `session` of an administrator.
async fn deactivated(instance: &Instance, session: &str) -> String {
    let created: Value = create(instance, session, "ani@example.org").await.json();
    let ani = created["staff_member"]["id"]
        .as_str()
        .expect("an identifier")
        .to_owned();
    let deactivated = act(instance, session, &ani, "deactivation").await;
    assert_eq!(deactivated.status(), StatusCode::OK);
    ani
}

/// The answer to the change of the roles of `staff_member` to `roles` by
/// the staff session `session`.
async fn change_roles(
    instance: &Instance,
    session: &str,
    staff_member: &str,
    roles: Value,
) -> Answer {
    instance
        .patch(
            &format!("/v1/staff-members/{staff_member}"),
            session,
            &json!({ "roles": roles }),
        )
        .await
}

#[tokio::test]
async fn an_administrator_creates_lists_retrieves_and_changes_a_staff_member() {
    let (instance, session) = signed_in(&[Role::Administrator]).await;

    let created = create(&instance, &session, "ani@example.org").await;
    assert_eq!(created.status(), StatusCode::CREATED);
    let created: Value = created.json();
    let ani = created["staff_member"]["id"]
        .as_str()
        .expect("an identifier")
        .to_owned();
    assert_eq!(created["staff_member"]["email_address"], "ani@example.org");
    assert_eq!(created["staff_member"]["roles"], json!(["invigilator"]));
    assert_eq!(created["staff_member"]["enrolled"], false);
    invitation_secret(&created);

    let listed: Value = instance.get("/v1/staff-members", &session).await.json();
    let mut emails: Vec<&str> = listed["data"]
        .as_array()
        .expect("a page")
        .iter()
        .filter_map(|member| member["email_address"].as_str())
        .collect();
    emails.sort_unstable();
    assert_eq!(emails, ["ani@example.org", "rina@example.org"]);
    let retrieved: Value = instance
        .get(&format!("/v1/staff-members/{ani}"), &session)
        .await
        .json();
    assert_eq!(retrieved, created["staff_member"]);

    let changed = instance
        .patch(
            &format!("/v1/staff-members/{ani}"),
            &session,
            &json!({ "display_name": "Ani W.", "roles": ["invigilator", "marker"] }),
        )
        .await;
    assert_eq!(changed.status(), StatusCode::OK);
    let changed: Value = changed.json();
    assert_eq!(changed["display_name"], "Ani W.");
    assert_eq!(changed["roles"], json!(["invigilator", "marker"]));
    assert_eq!(changed["email_address"], "ani@example.org");

    let trail = audit_trail(&instance).await;
    let by_rina: Vec<(&str, &str)> = trail
        .iter()
        .filter(|(actor, _, _)| actor == "staff_member")
        .filter(|(_, _, resource)| *resource == ani)
        .map(|(_, action, resource)| (action.as_str(), resource.as_str()))
        .collect();
    assert_eq!(
        by_rina,
        [
            ("staff.create", ani.as_str()),
            ("staff.update", ani.as_str())
        ]
    );
}

/// platform/audit#Administrator for an hour
#[tokio::test]
async fn the_trail_tells_a_staff_members_roles_before_and_after_and_nothing_else_of_them() {
    let (instance, session) = signed_in(&[Role::Administrator]).await;
    let created: Value = create(&instance, &session, "ani@example.org").await.json();
    let ani = created["staff_member"]["id"].as_str().expect("an id");
    let path = format!("/v1/staff-members/{ani}");
    let before = instance.read(&path, &session).await["roles"].clone();
    let raised = json!(["administrator", "invigilator"]);
    let examination = draft(&instance, &session).await;
    let assignments = json!([{ "examination": examination, "room": null }]);

    for change in [
        json!({ "roles": raised }),
        json!({ "roles": before }),
        json!({ "display_name": "Ani W.", "assignments": assignments }),
    ] {
        let changed = instance.patch(&path, &session, &change).await;
        assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
    }

    let trail = format!("/v1/audit-records?action=staff.update&resource={ani}");
    let trail = instance.read(&trail, &session).await;
    let trail = trail["data"].as_array().expect("records");
    let changes: Vec<&Value> = trail.iter().map(|record| &record["changes"]).collect();
    assert_eq!(
        changes,
        [
            &json!([{ "field": "/roles", "before": before, "after": raised }]),
            &json!([{ "field": "/roles", "before": raised, "after": before }]),
            &json!([{ "field": "/assignments" }, { "field": "/display_name" }]),
        ]
    );
}

/// platform/staff#Search by email address and by name
#[tokio::test]
async fn staff_members_are_listed_by_the_start_of_their_name_or_address_a_page_at_a_time() {
    let (instance, session) = signed_in(&[Role::Administrator]).await;
    for (display_name, email_address) in [
        ("Sari Dewi", "s.dewi@example.org"),
        ("Budi Santoso", "sari.b@example.org"),
        ("Ani Sari", "ani@example.org"),
    ] {
        let created = instance
            .post(
                "/v1/staff-members",
                &session,
                &json!({
                    "email_address": email_address,
                    "display_name": display_name,
                    "roles": ["marker"],
                }),
            )
            .await;
        assert_eq!(created.status(), StatusCode::CREATED, "{}", created.text());
    }
    let list = async |page: &str| {
        let path = format!("/v1/staff-members?starts_with=SARI{page}");
        instance.get(&path, &session).await.json::<Value>()
    };

    let whole = list("").await;
    let first = list("&limit=1").await;
    let cursor = first["next_cursor"].as_str().expect("a second page");
    let second = list(&format!("&limit=1&cursor={cursor}")).await;

    let names = |page: &Value| -> Vec<Value> {
        let members = page["data"].as_array().expect("a page");
        members
            .iter()
            .map(|member| member["display_name"].clone())
            .collect()
    };
    assert_eq!(names(&whole), ["Sari Dewi", "Budi Santoso"]);
    assert_eq!(names(&first), ["Sari Dewi"]);
    assert_eq!(names(&second), ["Budi Santoso"]);
    assert_eq!(second["next_cursor"], Value::Null);
}

#[tokio::test]
async fn a_patch_that_gives_what_is_held_changes_nothing_and_leaves_no_record() {
    let (instance, session) = signed_in(&[Role::Administrator]).await;
    let created: Value = create(&instance, &session, "ani@example.org").await.json();
    let ani = created["staff_member"]["id"]
        .as_str()
        .expect("an identifier");
    let before = audit_trail(&instance).await;

    for patch in [
        json!({}),
        json!({
            "display_name": created["staff_member"]["display_name"],
            "roles": created["staff_member"]["roles"],
        }),
    ] {
        let answer = instance
            .patch(&format!("/v1/staff-members/{ani}"), &session, &patch)
            .await;

        assert_eq!(answer.status(), StatusCode::OK);
        assert_eq!(answer.json::<Value>(), created["staff_member"]);
        assert_eq!(audit_trail(&instance).await, before, "{patch}");
    }
}

#[tokio::test]
async fn roles_that_are_empty_repeated_or_unknown_are_refused() {
    let (instance, session) = signed_in(&[Role::Administrator]).await;
    for roles in [json!([]), json!(["marker", "marker"]), json!(["owner"])] {
        let answer = instance
            .post(
                "/v1/staff-members",
                &session,
                &json!({
                    "email_address": "ani@example.org",
                    "display_name": "Ani Wijaya",
                    "roles": roles,
                }),
            )
            .await;
        assert_eq!(answer.status(), StatusCode::UNPROCESSABLE_ENTITY, "{roles}");
    }
}

#[tokio::test]
async fn a_creation_by_a_staff_member_holding_no_administrator_role_leaves_no_record() {
    let instance = Instance::start(KERNEL).await;
    let organization = instance.database.store_organization("Northfield").await;
    let session = instance
        .staff_session(organization, "rina@example.org", &Role::ALL[1..])
        .await;
    let before = audit_trail(&instance).await;

    let answer = create(&instance, &session, "ani@example.org").await;

    assert_eq!(answer.status(), StatusCode::FORBIDDEN);
    assert_eq!(answer.json::<Value>()["code"], "administrator_required");
    assert_eq!(audit_trail(&instance).await, before);
}

/// platform/staff#Email address in use
#[tokio::test]
async fn an_email_address_another_organization_has_in_another_case_is_refused() {
    let (instance, session) = signed_in(&[Role::Administrator]).await;
    let other = instance.database.store_organization("Southfield").await;
    instance
        .invite(other, "ani@example.org", &[Role::Marker])
        .await;
    let before = audit_trail(&instance).await;

    let answer = create(&instance, &session, "Ani@Example.org").await;

    assert_eq!(answer.status(), StatusCode::CONFLICT);
    assert_eq!(answer.json::<Value>()["code"], "email_address_in_use");
    assert_eq!(audit_trail(&instance).await, before);
}

/// platform/api-conventions#Email address with a soft hyphen
#[tokio::test]
async fn an_email_address_with_a_character_that_is_not_seen_is_the_one_it_looks_like() {
    let (instance, session) = signed_in(&[Role::Administrator]).await;

    let answer = create(&instance, &session, "rina@ex\u{AD}ample.org").await;

    assert_eq!(answer.status(), StatusCode::CONFLICT, "{}", answer.text());
    assert_eq!(answer.json::<Value>()["code"], "email_address_in_use");
    let found = "/v1/staff-members?starts_with=rina@ex%C2%AD";
    let found = instance.read(found, &session).await;
    assert_eq!(found["data"][0]["email_address"], "rina@example.org");
}

/// platform/staff#Email address changed
#[tokio::test]
async fn a_changed_email_address_ends_the_sessions_and_signs_in_with_the_same_password() {
    let (instance, session) = signed_in(&[Role::Administrator]).await;
    let (_, organization) = transaction_of_the_organization(&instance).await;
    let invitation = instance
        .invite(organization, "ani@example.org", &[Role::Marker])
        .await;
    let mut ani = instance.enroll(&invitation, "ani@example.org").await;
    let signed_in = instance.signed_in(&ani).await;
    let id = staff_member_id(&instance, "ani@example.org").await;
    let path = format!("/v1/staff-members/{id}");
    let me = async || instance.get("/v1/me", &signed_in).await.status();
    assert_eq!(me().await, StatusCode::OK);

    let in_use = json!({ "email_address": "Rina@Example.org", "display_name": "Ani W." });
    let in_use = instance.patch(&path, &session, &in_use).await;
    assert_eq!(in_use.status(), StatusCode::CONFLICT, "{}", in_use.text());
    assert_eq!(in_use.json::<Value>()["code"], "email_address_in_use");
    assert_eq!(me().await, StatusCode::OK, "a refusal ends no session");
    let address = json!({ "email_address": "ani.w@example.org" });
    let changed = instance.patch(&path, &session, &address).await;
    let repeated = instance.patch(&path, &session, &address).await;

    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
    assert_eq!(
        changed.json::<Value>()["email_address"],
        "ani.w@example.org"
    );
    assert_eq!(changed.json::<Value>()["display_name"], "Rina Halim");
    assert_eq!(repeated.status(), StatusCode::OK);
    assert_eq!(me().await, StatusCode::UNAUTHORIZED);
    let actions: Vec<String> = audit_trail(&instance)
        .await
        .into_iter()
        .filter(|(_, action, resource)| *resource == id && action != "staff.create")
        .map(|(_, action, _)| action)
        .filter(|action| ["staff.update", "staff.change_email_address"].contains(&action.as_str()))
        .collect();
    assert_eq!(actions, ["staff.change_email_address"]);
    move_codes_back(&instance, "ani.w@example.org").await;
    let earlier = instance
        .sign_in("ani@example.org", PASSWORD, &ani.code(0))
        .await;
    assert_eq!(earlier.status(), StatusCode::UNAUTHORIZED);
    ani.email_address = "ani.w@example.org".to_owned();
    instance.signed_in(&ani).await;
}

/// platform/staff#Sign-in under way as the address changes
#[tokio::test]
async fn a_sign_in_that_a_change_of_its_address_overtakes_is_refused() {
    let (instance, session) = signed_in(&[Role::Administrator]).await;
    let (_, organization) = transaction_of_the_organization(&instance).await;
    let invitation = instance
        .invite(organization, "ani@example.org", &[Role::Marker])
        .await;
    let ani = instance.enroll(&invitation, "ani@example.org").await;
    move_codes_back(&instance, "ani@example.org").await;
    let id = staff_member_id(&instance, "ani@example.org").await;
    let pool = &instance.database.pool;
    // The change waits for the staff member first. The sign-in, which found
    // them by the address they still have, waits behind it.
    let mut held = pool.begin().await.expect("a transaction");
    sqlx::query(
        "SELECT FROM staff_members WHERE email_address = 'ani@example.org' FOR NO KEY UPDATE",
    )
    .execute(&mut *held)
    .await
    .expect("the staff member is locked");

    let path = format!("/v1/staff-members/{id}");
    let address = json!({ "email_address": "ani.w@example.org" });
    let code = ani.code(0);
    let (changed, (overtaken, ())) =
        tokio::join!(instance.patch(&path, &session, &address), async {
            wait_for_locks(pool, 1).await;
            tokio::join!(
                instance.sign_in("ani@example.org", PASSWORD, &code),
                async {
                    wait_for_locks(pool, 2).await;
                    held.commit().await.expect("the lock is given back");
                }
            )
        });

    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
    assert_eq!(overtaken.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(overtaken.json::<Value>()["code"], "sign_in_failed");
}

/// platform/staff#Address mistyped in an invitation
#[tokio::test]
async fn an_invitation_to_a_mistyped_address_is_refused_once_the_address_is_changed() {
    let (instance, session) = signed_in(&[Role::Administrator]).await;
    let created: Value = create(&instance, &session, "nai@example.org").await.json();
    let secret = invitation_secret(&created);
    let id = created["staff_member"]["id"].as_str().expect("one");
    let path = format!("/v1/staff-members/{id}");

    let changed = instance
        .patch(
            &path,
            &session,
            &json!({ "email_address": "ani@example.org" }),
        )
        .await;

    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
    assert_eq!(changed.json::<Value>()["sign_in_link"], Value::Null);
    let refused = instance.set_password(&secret, PASSWORD).await;
    assert_eq!(refused.status(), StatusCode::UNAUTHORIZED);
    let reset: Value = instance
        .post(&format!("{path}/reset"), &session, None)
        .await
        .json();
    let secret = link_secret(&reset["reset_link"], "reset");
    let enrolled = instance.enroll(&secret, "ani@example.org").await;
    instance.signed_in(&enrolled).await;
}

/// platform/staff#Invitation used
#[tokio::test]
async fn an_invitation_used_2_hours_later_signs_in_and_is_refused_again() {
    let (instance, session) = signed_in(&[Role::Administrator]).await;
    let created: Value = create(&instance, &session, "ani@example.org").await.json();
    let secret = invitation_secret(&created);
    // Two hours pass, longer than a test may wait.
    sqlx::query(
        "UPDATE sign_in_links SET expires_at = expires_at - interval '2 hours'
         WHERE staff_member_id = (
           SELECT staff_member_id FROM staff_members WHERE email_address = 'ani@example.org'
         )",
    )
    .execute(&instance.database.pool)
    .await
    .expect("the invitation issued 2 hours ago");
    instance
        .set_password(&secret, "lima belas huruf saja")
        .await;
    let enrollment: Value = instance.start_enrollment(&secret).await.json();
    let totp_secret = disclosed(&enrollment);
    clear_of_step_end().await;
    let step = totp::step_at(provatia_service_testing::seconds_since_epoch());
    let confirmed = instance
        .confirm_enrollment(
            &secret,
            &format!("{:06}", totp_secret.code(step - 1, DIGITS)),
        )
        .await;
    assert_eq!(confirmed.status(), StatusCode::NO_CONTENT);

    let answer = instance
        .sign_in(
            "ani@example.org",
            "lima belas huruf saja",
            &code_now(&totp_secret),
        )
        .await;
    assert_eq!(answer.status(), StatusCode::NO_CONTENT);
    let again = instance
        .set_password(&secret, "another password of ours")
        .await;
    assert_eq!(again.status(), StatusCode::UNAUTHORIZED);
}

/// platform/staff#Invitation expired
#[tokio::test]
async fn an_invitation_used_72_hours_and_1_minute_after_it_was_issued_is_refused() {
    let (instance, session) = signed_in(&[Role::Administrator]).await;
    let created: Value = create(&instance, &session, "ani@example.org").await.json();
    let secret = invitation_secret(&created);
    // An invitation expires after 72 hours, longer than a test may wait.
    sqlx::query(
        "UPDATE sign_in_links SET expires_at = expires_at - interval '72 hours 1 minute'
         WHERE staff_member_id = (
           SELECT staff_member_id FROM staff_members WHERE email_address = 'ani@example.org'
         )",
    )
    .execute(&instance.database.pool)
    .await
    .expect("the invitation issued 72 hours and 1 minute ago");

    let answer = instance
        .set_password(&secret, "lima belas huruf saja")
        .await;
    assert_eq!(answer.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(
        answer.headers()[WWW_AUTHENTICATE],
        r#"Bearer realm="sign_in_link", error="invalid_token""#
    );
    assert!(stored_hash(&instance, "ani@example.org").await.is_none());
}

/// Each locks the staff member first, so that neither is ended for the other.
#[tokio::test]
async fn a_link_used_while_a_reset_takes_it_back_waits_and_is_refused() {
    let (instance, session) = signed_in(&[Role::Administrator]).await;
    let created: Value = create(&instance, &session, "ani@example.org").await.json();
    let secret = invitation_secret(&created);
    let id = created["staff_member"]["id"].as_str().expect("an id");
    let pool = &instance.database.pool;
    // The reset has changed the staff member, and waits before the link.
    let mut counts = pool.begin().await.expect("a transaction");
    sqlx::query("LOCK TABLE sign_in_counts IN ACCESS EXCLUSIVE MODE")
        .execute(&mut *counts)
        .await
        .expect("the counts are locked");

    let path = format!("/v1/staff-members/{id}/reset");
    let (reset, (used, ())) = tokio::join!(instance.post(&path, &session, None), async {
        wait_for_locks(pool, 1).await;
        tokio::join!(
            instance.set_password(&secret, "lima belas huruf saja"),
            async {
                wait_for_locks(pool, 2).await;
                counts.commit().await.expect("the lock is given back");
            }
        )
    });

    assert_eq!(reset.status(), StatusCode::OK, "{}", reset.text());
    assert_eq!(used.status(), StatusCode::UNAUTHORIZED, "{}", used.text());
}

/// platform/staff#Administrator with another telephone
#[tokio::test]
async fn an_administrator_resets_their_own_sign_in_and_enrols_again() {
    let (instance, session) = signed_in(&[Role::Administrator]).await;
    let me: Value = instance.get("/v1/me", &session).await.json();
    let id = me["id"].as_str().expect("an identifier");
    let address = me["email_address"].as_str().expect("an address");

    let reset = instance
        .post(&format!("/v1/staff-members/{id}/reset"), &session, None)
        .await;

    assert_eq!(reset.status(), StatusCode::OK);
    let ended = instance.get("/v1/me", &session).await;
    assert_eq!(ended.status(), StatusCode::UNAUTHORIZED);
    let secret = link_secret(&reset.json::<Value>()["reset_link"], "reset");
    let enrolled = instance.enroll(&secret, address).await;
    instance.signed_in(&enrolled).await;
}

/// platform/staff#Lost authenticator
#[tokio::test]
async fn a_reset_link_used_within_24_hours_enrolls_a_new_secret_and_the_old_one_fails() {
    let (instance, session) = signed_in(&[Role::Administrator]).await;
    let created: Value = create(&instance, &session, "ani@example.org").await.json();
    let ani = created["staff_member"]["id"]
        .as_str()
        .expect("an identifier")
        .to_owned();
    let enrolled = instance
        .enroll(&invitation_secret(&created), "ani@example.org")
        .await;
    let ani_session = instance.signed_in(&enrolled).await;

    let reset = instance
        .post(&format!("/v1/staff-members/{ani}/reset"), &session, None)
        .await;

    assert_eq!(reset.status(), StatusCode::OK);
    let secret = link_secret(&reset.json::<Value>()["reset_link"], "reset");
    assert_eq!(
        audit_trail(&instance).await.last(),
        Some(&(
            "staff_member".to_owned(),
            "staff.reset".to_owned(),
            ani.clone()
        ))
    );
    let ended = instance.get("/v1/me", &ani_session).await;
    assert_eq!(
        ended.status(),
        StatusCode::UNAUTHORIZED,
        "the reset ends her session"
    );
    move_codes_back(&instance, "ani@example.org").await;
    let before_use = instance
        .sign_in("ani@example.org", PASSWORD, &enrolled.code(0))
        .await;
    assert_eq!(
        before_use.status(),
        StatusCode::UNAUTHORIZED,
        "sign-ins wait for the link"
    );
    let validity: bool = sqlx::query_scalar(
        "SELECT expires_at - now() BETWEEN interval '23 hours 59 minutes' AND interval '24 hours'
         FROM sign_in_links",
    )
    .fetch_one(&instance.database.pool)
    .await
    .expect("the reset link");
    assert!(validity, "the link is usable for 24 hours");
    // 23 hours pass, longer than a test may wait.
    sqlx::query("UPDATE sign_in_links SET expires_at = expires_at - interval '23 hours'")
        .execute(&instance.database.pool)
        .await
        .expect("the link issued 23 hours ago");

    let password = instance
        .set_password(&secret, "tujuh belas huruf baru")
        .await;
    assert_eq!(password.status(), StatusCode::NO_CONTENT);
    let enrollment: Value = instance.start_enrollment(&secret).await.json();
    let new_secret = disclosed(&enrollment);
    let confirmed = instance
        .confirm_enrollment(&secret, &code_now(&new_secret))
        .await;
    assert_eq!(confirmed.status(), StatusCode::NO_CONTENT);
    move_codes_back(&instance, "ani@example.org").await;

    let with_old_secret = instance
        .sign_in(
            "ani@example.org",
            "tujuh belas huruf baru",
            &enrolled.code(0),
        )
        .await;
    assert_eq!(with_old_secret.status(), StatusCode::UNAUTHORIZED);
    let with_new_secret = instance
        .sign_in(
            "ani@example.org",
            "tujuh belas huruf baru",
            &code_now(&new_secret),
        )
        .await;
    assert_eq!(with_new_secret.status(), StatusCode::NO_CONTENT);
}

/// platform/staff#Removing the last administrator's role
#[tokio::test]
async fn the_only_administrator_removing_their_own_role_is_refused() {
    let (instance, session) = signed_in(&[Role::Administrator]).await;
    let rina = staff_member_id(&instance, "rina@example.org").await;
    let before = audit_trail(&instance).await;

    let demoted = change_roles(&instance, &session, &rina, json!(["marker"])).await;
    let deactivated = act(&instance, &session, &rina, "deactivation").await;

    for refused in [demoted, deactivated] {
        assert_eq!(refused.status(), StatusCode::CONFLICT);
        assert_eq!(refused.json::<Value>()["code"], "last_administrator");
    }
    assert_eq!(audit_trail(&instance).await, before);
    let me: Value = instance.get("/v1/me", &session).await.json();
    assert_eq!(me["roles"], json!(["administrator"]));
}

/// platform/staff#Administrator who has not enrolled
#[tokio::test]
async fn an_administrator_leaves_once_another_has_enrolled() {
    let (instance, session) = signed_in(&[Role::Administrator]).await;
    let created: Value = instance
        .post(
            "/v1/staff-members",
            &session,
            &json!({
                "email_address": "dewi@example.org",
                "display_name": "Dewi Lestari",
                "roles": ["administrator"],
            }),
        )
        .await
        .json();
    assert_eq!(created["staff_member"]["active"], true);
    let rina = staff_member_id(&instance, "rina@example.org").await;

    let demoted = change_roles(&instance, &session, &rina, json!(["marker"])).await;
    let deactivated = act(&instance, &session, &rina, "deactivation").await;

    for refused in [demoted, deactivated] {
        assert_eq!(refused.status(), StatusCode::CONFLICT);
        assert_eq!(refused.json::<Value>()["code"], "last_administrator");
    }
    instance
        .enroll(&invitation_secret(&created), "dewi@example.org")
        .await;
    let deactivated = act(&instance, &session, &rina, "deactivation").await;
    assert_eq!(deactivated.status(), StatusCode::OK);
    assert_eq!(deactivated.json::<Value>()["active"], false);
}

#[tokio::test]
async fn a_deactivation_ends_the_invitation_and_its_answer_says_so() {
    let (instance, session) = signed_in(&[Role::Administrator]).await;
    let created: Value = create(&instance, &session, "ani@example.org").await.json();
    let member = &created["staff_member"];
    assert_eq!(member["sign_in_link"]["kind"], "invitation");
    let ani = member["id"].as_str().expect("an identifier");

    let deactivated = act(&instance, &session, ani, "deactivation").await;

    assert_eq!(deactivated.json::<Value>()["sign_in_link"], Value::Null);
    let secret = invitation_secret(&created);
    let refused = instance.set_password(&secret, PASSWORD).await;
    assert_eq!(refused.status(), StatusCode::UNAUTHORIZED);
}

/// platform/sign-in#Deactivated staff member
#[tokio::test]
async fn a_deactivated_staff_member_is_signed_out_refused_as_a_wrong_password_and_still_named() {
    let (instance, session) = signed_in(&[Role::Administrator]).await;
    let created: Value = create(&instance, &session, "ani@example.org").await.json();
    let ani = created["staff_member"]["id"]
        .as_str()
        .expect("an identifier")
        .to_owned();
    let enrolled = instance
        .enroll(&invitation_secret(&created), "ani@example.org")
        .await;
    let ani_session = instance.signed_in(&enrolled).await;

    let deactivated = act(&instance, &session, &ani, "deactivation").await;

    assert_eq!(deactivated.status(), StatusCode::OK);
    assert_eq!(deactivated.json::<Value>()["active"], false);
    let next = instance.get("/v1/me", &ani_session).await;
    assert_eq!(next.status(), StatusCode::UNAUTHORIZED);
    move_codes_back(&instance, "ani@example.org").await;
    let refused = instance
        .sign_in("ani@example.org", PASSWORD, &enrolled.code(0))
        .await;
    let wrong_password = instance
        .sign_in(
            "ani@example.org",
            "not the password of ani",
            &enrolled.code(0),
        )
        .await;
    assert_eq!(refused.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(refused.json::<Value>()["code"], "sign_in_failed");
    assert_eq!(refused.json::<Value>(), wrong_password.json::<Value>());
    let trail = audit_trail(&instance).await;
    assert!(
        trail.contains(&(
            "staff_member".to_owned(),
            "staff.create".to_owned(),
            ani.clone()
        )),
        "the records that name her still do: {trail:?}"
    );
    assert!(trail.contains(&(
        "staff_member".to_owned(),
        "staff.deactivate".to_owned(),
        ani.clone()
    )));

    let again = act(&instance, &session, &ani, "deactivation").await;
    assert_eq!(again.status(), StatusCode::OK);
    assert_eq!(
        audit_trail(&instance).await,
        trail,
        "a repeat changes nothing"
    );
    let activated = act(&instance, &session, &ani, "activation").await;
    assert_eq!(activated.json::<Value>()["active"], true);
    let signed_in = instance
        .sign_in("ani@example.org", PASSWORD, &enrolled.code(0))
        .await;
    assert_eq!(signed_in.status(), StatusCode::NO_CONTENT);
    assert!(audit_trail(&instance).await.contains(&(
        "staff_member".to_owned(),
        "staff.activate".to_owned(),
        ani
    )));
}

/// platform/sign-in#Set-up before the activation
#[tokio::test]
async fn a_deactivated_staff_member_who_enrolls_signs_in_once_activated() {
    let (instance, session) = signed_in(&[Role::Administrator]).await;
    let ani = deactivated(&instance, &session).await;
    let reset: Value = act(&instance, &session, &ani, "reset").await.json();
    let secret = link_secret(&reset["reset_link"], "reset");
    instance.set_password(&secret, PASSWORD).await;
    let totp_secret = disclosed(&instance.start_enrollment(&secret).await.json());

    let confirmed = instance
        .confirm_enrollment(&secret, &code_now(&totp_secret))
        .await;

    assert_eq!(confirmed.status(), StatusCode::NO_CONTENT);
    let cookies: Vec<_> = confirmed.headers().get_all(SET_COOKIE).iter().collect();
    assert_eq!(cookies.len(), 1, "a device cookie alone: {cookies:?}");
    act(&instance, &session, &ani, "activation").await;
    move_codes_back(&instance, "ani@example.org").await;
    let signed_in = instance
        .sign_in("ani@example.org", PASSWORD, &code_now(&totp_secret))
        .await;
    assert_eq!(signed_in.status(), StatusCode::NO_CONTENT);
}

/// platform/staff#Name of an invigilator at work
#[tokio::test]
async fn an_active_staff_member_keeps_their_name() {
    let (instance, session) = signed_in(&[Role::Administrator]).await;
    let created: Value = create(&instance, &session, "ani@example.org").await.json();
    let member = &created["staff_member"];
    let ani = member["id"].as_str().expect("an identifier");
    let trail = audit_trail(&instance).await;

    let refused = remove_name(&instance, &session, ani).await;

    assert_eq!(refused.status(), StatusCode::CONFLICT);
    assert_eq!(refused.json::<Value>()["code"], "staff_member_active");
    assert_eq!(&retrieved(&instance, &session, ani).await, member);
    assert_eq!(audit_trail(&instance).await, trail);
}

/// platform/staff#Former staff member activated
/// platform/staff#Name removed twice
#[tokio::test]
async fn a_former_staff_member_is_changed_no_more_and_their_link_is_refused() {
    let (instance, session) = signed_in(&[Role::Administrator]).await;
    let ani = deactivated(&instance, &session).await;
    let reset: Value = act(&instance, &session, &ani, "reset").await.json();
    let link = link_secret(&reset["reset_link"], "reset");

    let first = remove_name(&instance, &session, &ani).await;
    let second = remove_name(&instance, &session, &ani).await;

    assert_eq!(first.status(), StatusCode::OK, "{}", first.text());
    assert_eq!(second.status(), StatusCode::OK, "{}", second.text());
    let former: Value = first.json();
    assert_eq!(former["display_name"], Value::Null);
    assert_eq!(former["email_address"], Value::Null);
    assert_eq!(former["active"], false);
    assert_eq!(former["sign_in_link"], Value::Null);
    assert_eq!(second.json::<Value>(), former);
    let password = instance.set_password(&link, PASSWORD).await;
    assert_eq!(password.status(), StatusCode::UNAUTHORIZED);
    let trail = audit_trail(&instance).await;
    let removals = trail
        .iter()
        .filter(|(_, action, resource)| action == "staff.remove_name" && *resource == ani);
    assert_eq!(removals.count(), 1, "{trail:?}");

    let named = instance
        .patch(
            &format!("/v1/staff-members/{ani}"),
            &session,
            &json!({ "display_name": "Ani Wijaya", "email_address": "ani@example.org" }),
        )
        .await;
    for refused in [
        named,
        act(&instance, &session, &ani, "reset").await,
        act(&instance, &session, &ani, "activation").await,
    ] {
        assert_eq!(refused.status(), StatusCode::CONFLICT);
        assert_eq!(refused.json::<Value>()["code"], "former_staff_member");
    }
    assert_eq!(retrieved(&instance, &session, &ani).await, former);
    assert_eq!(audit_trail(&instance).await, trail);
}

/// platform/staff#Address given to someone else
#[tokio::test]
async fn a_removed_address_is_given_to_another_staff_member() {
    let (instance, session) = signed_in(&[Role::Administrator]).await;
    let earlier = deactivated(&instance, &session).await;
    let in_use = create(&instance, &session, "ani@example.org").await;
    assert_eq!(in_use.json::<Value>()["code"], "email_address_in_use");
    remove_name(&instance, &session, &earlier).await;
    let of_earlier = async || {
        let mut trail = audit_trail(&instance).await;
        trail.retain(|(_, _, resource)| *resource == earlier);
        trail
    };
    let trail = of_earlier().await;

    let created = create(&instance, &session, "ani@example.org").await;

    assert_eq!(created.status(), StatusCode::CREATED, "{}", created.text());
    let created: Value = created.json();
    assert_ne!(created["staff_member"]["id"], json!(earlier));
    assert_eq!(of_earlier().await, trail);
}

/// platform/staff#Removed and activated at once
///
/// The one that comes second waits for the first's lock, and once the first
/// commits, is refused.
#[tokio::test]
async fn a_removal_and_an_activation_at_once_leave_one_of_them_whole() {
    for removal_first in [true, false] {
        let (instance, session) = signed_in(&[Role::Administrator]).await;
        let ani = deactivated(&instance, &session).await;
        let (mut first, organization) = transaction_of_the_organization(&instance).await;
        let id = ani.parse().expect("an identifier");
        let pool = &instance.database.pool;
        let changed = if removal_first {
            staff::remove_name(&mut first, organization, id)
                .await
                .expect("the removal")
        } else {
            staff::update_deactivated(&mut first, organization, id, false)
                .await
                .expect("the activation")
        };
        assert!(changed.is_some_and(|(_, changed)| changed));

        let second = async {
            if removal_first {
                act(&instance, &session, &ani, "activation").await
            } else {
                remove_name(&instance, &session, &ani).await
            }
        };
        let (refused, ()) = tokio::join!(second, async {
            wait_for_locks(pool, 1).await;
            first.commit().await.expect("the first commits");
        });

        assert_eq!(refused.status(), StatusCode::CONFLICT);
        let member = retrieved(&instance, &session, &ani).await;
        let (code, name) = if removal_first {
            ("former_staff_member", Value::Null)
        } else {
            ("staff_member_active", json!("Ani Wijaya"))
        };
        assert_eq!(refused.json::<Value>()["code"], code);
        assert_eq!(member["display_name"], name);
        assert_eq!(member["active"], json!(!removal_first));
    }
}

/// Two administrators each removing the other's administrator role at once
/// leave the organisation one: the second change waits for the first's
/// lock, and once the first commits, finds no other active administrator.
#[tokio::test]
async fn two_administrators_demoting_each_other_at_once_leave_one() {
    let instance = Instance::start(KERNEL).await;
    let organization = instance.database.store_organization("Northfield").await;
    for email_address in ["rina@example.org", "dewi@example.org"] {
        instance
            .staff_session(organization, email_address, &[Role::Administrator])
            .await;
    }
    let rina = staff_member_id(&instance, "rina@example.org").await;
    let dewi = staff_member_id(&instance, "dewi@example.org").await;
    let pool = instance.database.pool.clone();
    let markers = [Role::Marker];
    let demotion = StaffMemberChange {
        display_name: None,
        roles: Some(&markers),
        assignments: None,
    };

    let mut first = organization_transaction(&pool, organization)
        .await
        .expect("a transaction of the organisation");
    staff::update(
        &mut first,
        organization,
        rina.parse().expect("an identifier"),
        &demotion,
    )
    .await
    .expect("the first demotion leaves Dewi")
    .expect("Rina");
    let second = tokio::spawn(async move {
        let mut second = organization_transaction(&pool, organization)
            .await
            .expect("a transaction of the organisation");
        let markers = [Role::Marker];
        let demotion = StaffMemberChange {
            display_name: None,
            roles: Some(&markers),
            assignments: None,
        };
        staff::update(
            &mut second,
            organization,
            dewi.parse().expect("an identifier"),
            &demotion,
        )
        .await
        .map(|_| ())
    });
    wait_for_locks(&instance.database.pool, 1).await;
    first.commit().await.expect("the first demotion commits");

    let refused = second.await.expect("the second demotion runs");
    assert!(
        matches!(refused, Err(ChangeError::LastAdministrator)),
        "{refused:?}"
    );
}
