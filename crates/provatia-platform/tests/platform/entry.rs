//! Entering with an access code and following the entry with its entry
//! token, on an examination published without a kernel: its delivery is
//! named and never asked for.

use std::time::{Duration, Instant};

use provatia_platform::access::Role;
use reqwest::header::AUTHORIZATION;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use tokio::time::timeout;
use uuid::Uuid;

use crate::instance::waiting::told_of;
use crate::instance::{Answer, Instance, SendChecked, wait_for_locks};
use crate::support::{KERNEL, published_entries};

/// The answer to entering `code`.
async fn enter(instance: &Instance, code: &str) -> Answer {
    instance.enter(&code).await
}

/// The answer to following the entry of `token` with `query`.
async fn follow(instance: &Instance, token: &str, query: &str) -> Answer {
    instance
        .request(Method::GET, &format!("/v1/entry{query}"))
        .header(AUTHORIZATION, format!("Bearer {token}"))
        .send_checked()
        .await
}

/// The entry token of an accepted access code.
async fn entry_token(instance: &Instance, code: &str) -> String {
    let entered = enter(instance, code).await;
    assert_eq!(entered.status(), StatusCode::CREATED);
    let entered: Value = entered.json();
    entered["entry_token"]
        .as_str()
        .expect("an entry token")
        .to_owned()
}

/// platform/admission#Code accepted
/// platform/admission#Organisation of the examination
/// platform/admission#Kernel that does not describe the test
/// platform/results-release#Told before the release
#[tokio::test]
async fn an_access_code_accepted_makes_the_entry_wait_and_gives_an_entry_token() {
    let (instance, _, _, entries) = published_entries(KERNEL, 1).await;
    let (entry, code) = entries[0].clone();

    let entered = enter(&instance, &code).await;

    assert_eq!(entered.status(), StatusCode::CREATED);
    let entered: Value = entered.json();
    let closes_at: OffsetDateTime = sqlx::query_scalar("SELECT closes_at FROM examinations")
        .fetch_one(&instance.database.pool)
        .await
        .expect("the examination");
    let closes_at = closes_at.format(&Rfc3339).expect("an RFC 3339 time");
    assert_eq!(
        entered["candidate_entry"],
        json!({
            "state": "waiting",
            "attempt_open": false,
            "examination_state": "published",
            "examination_suspended": false,
            "admission_closed": false,
            "results_readable": false,
            "candidates_read": "score",
            "admitted_by": "invigilator",
            "device_check": "none",
            "results_released": "by_staff",
            "candidates_may_cancel": false,
            "start_code": false,
            "safe_exam_browser": false,
            "name": "Budi Santoso",
            "reference": "2027-0042",
            "entry_number": 1,
            "organization_name": "Northfield",
            "examination_title": "Planets, January",
            "interface_languages": [],
            "closes_at": closes_at,
            "examination_closes_at": closes_at,
            "part_schedule": [],
            "attempts": 0,
            "attempt_limit": 1,
            "test_described": false,
            "to_pass": [],
        })
    );
    let token = entered["entry_token"].as_str().expect("an entry token");
    let followed: Value = follow(&instance, token, "").await.json();
    assert_eq!(followed, entered["candidate_entry"]);
    let events: Vec<(String, String, Option<Uuid>, String)> = sqlx::query_as(
        "SELECT type, actor, actor_id, resource FROM events WHERE type LIKE 'entry.%'",
    )
    .fetch_all(&instance.database.pool)
    .await
    .expect("the events");
    assert_eq!(
        events,
        [(
            "entry.waiting".to_owned(),
            "candidate".to_owned(),
            None,
            entry.to_string()
        )]
    );
}

#[tokio::test]
async fn an_entry_names_the_interface_languages_of_its_pnp_document_in_order() {
    let (instance, organization, _, entries) = published_entries(KERNEL, 1).await;
    let (_, code) = entries[0].clone();
    let document = r#"<access-for-all-pnp xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0">
             <language-of-interface xml:lang="jv"/>
             <sign-language xml:lang="ase"/>
             <language-of-interface xml:lang=""/>
             <language-of-interface xml:lang="id"/>
           </access-for-all-pnp>"#;
    let session = instance
        .staff_session(organization, "rina@example.org", &[Role::Invigilator])
        .await;
    let listed: Value = instance.get("/v1/candidate-records", &session).await.json();
    let record = listed["data"][0]["id"]
        .as_str()
        .expect("the candidate record");
    let changed = instance
        .patch(
            &format!("/v1/candidate-records/{record}"),
            &session,
            &json!({ "pnp_document": document }),
        )
        .await;
    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());

    let entered: Value = enter(&instance, &code).await.json();

    assert_eq!(
        entered["candidate_entry"]["interface_languages"],
        json!(["jv", "id"]),
        "a document's languages, without the empty one and another support's"
    );
}

/// platform/admission#Expired entry token
#[tokio::test]
async fn an_entry_token_used_12_hours_and_1_second_after_its_issue_is_refused() {
    let (instance, _, _, entries) = published_entries(KERNEL, 1).await;
    let (_, code) = entries[0].clone();
    let token = entry_token(&instance, &code).await;
    // An entry token expires after 12 hours, longer than a test may wait.
    sqlx::query("UPDATE entry_tokens SET expires_at = expires_at - interval '12 hours 1 second'")
        .execute(&instance.database.pool)
        .await
        .expect("the token issued earlier");

    let refused = follow(&instance, &token, "").await;

    assert_eq!(refused.status(), StatusCode::UNAUTHORIZED);
    let problem: Value = refused.json();
    assert_eq!(problem["code"], "unauthenticated");
}

/// platform/admission#Entry token on a staff endpoint
/// platform/api-conventions#Entry token on a staff endpoint
#[tokio::test]
async fn an_entry_token_lists_neither_examinations_nor_the_entries_of_its_own() {
    let (instance, _, examination, entries) = published_entries(KERNEL, 1).await;
    let (_, code) = entries[0].clone();
    let token = entry_token(&instance, &code).await;
    for path in [
        "/v1/examinations".to_owned(),
        format!("/v1/examinations/{examination}/entries"),
    ] {
        let refused = instance
            .request(Method::GET, &path)
            .header(AUTHORIZATION, format!("Bearer {token}"))
            .send_checked()
            .await;
        assert_eq!(refused.status(), StatusCode::UNAUTHORIZED, "{path}");
    }
}

#[tokio::test]
async fn a_waiting_request_returns_at_once_for_a_state_it_has_not_seen() {
    let (instance, _, _, entries) = published_entries(KERNEL, 1).await;
    let (_, code) = entries[0].clone();
    let token = entry_token(&instance, &code).await;
    let started = Instant::now();
    let followed: Value = follow(&instance, &token, "?seen=absent&wait=30")
        .await
        .json();
    assert_eq!(followed["state"], "waiting");
    assert!(started.elapsed() < Duration::from_secs(5));
}

#[tokio::test]
async fn a_waiting_request_returns_the_state_unchanged_once_its_wait_elapses() {
    let (instance, _, _, entries) = published_entries(KERNEL, 1).await;
    let (_, code) = entries[0].clone();
    let token = entry_token(&instance, &code).await;
    let started = Instant::now();
    let followed: Value = follow(&instance, &token, "?seen=waiting&wait=1")
        .await
        .json();
    assert_eq!(followed["state"], "waiting");
    assert!(started.elapsed() >= Duration::from_secs(1));
}

/// A candidate's change is no request of a staff session, a platform
/// credential, or the operator, so no audit record describes it.
#[tokio::test]
async fn an_accepted_access_code_leaves_no_audit_record() {
    let (instance, _, _, entries) = published_entries(KERNEL, 1).await;
    let (_, code) = entries[0].clone();
    entry_token(&instance, &code).await;
    let records: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM audit_records WHERE action <> 'organization.create'",
    )
    .fetch_one(&instance.database.pool)
    .await
    .expect("the audit records");
    assert_eq!(records, 0);
}

/// The code of the conflict that entering `code` is refused with, and its
/// problem.
async fn refused(instance: &Instance, code: &str) -> (String, Value) {
    let refused = enter(instance, code).await;
    assert_eq!(refused.status(), StatusCode::CONFLICT);
    let problem: Value = refused.json();
    (
        problem["code"].as_str().expect("a code").to_owned(),
        problem,
    )
}

/// Runs `statement` on the database of `instance`.
async fn run(instance: &Instance, statement: &'static str) {
    sqlx::query(statement)
        .execute(&instance.database.pool)
        .await
        .expect("the statement runs");
}

/// The states of the entries, the entry tokens, and the events `entry.%`.
async fn held(instance: &Instance) -> (Vec<String>, i64, i64) {
    let states = sqlx::query_scalar("SELECT state FROM entries ORDER BY entry_id")
        .fetch_all(&instance.database.pool)
        .await
        .expect("the entries");
    let (tokens, events) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM entry_tokens),
                (SELECT count(*) FROM events WHERE type LIKE 'entry.%')",
    )
    .fetch_one(&instance.database.pool)
    .await
    .expect("the tokens and the events");
    (states, tokens, events)
}

/// platform/admission#Code entered again while waiting
#[tokio::test]
async fn a_code_entered_again_ends_the_entry_token_that_waited() {
    let (instance, _, _, entries) = published_entries(KERNEL, 1).await;
    let (_, code) = entries[0].clone();
    let first = entry_token(&instance, &code).await;

    let (ended, second) = told_of(
        &instance.database.pool,
        follow(&instance, &first, "?seen=waiting&wait=30"),
        entry_token(&instance, &code),
    )
    .await;

    assert_eq!(ended.json::<Value>()["ended"], "replaced");
    let later: Value = follow(&instance, &first, "").await.json();
    assert_eq!(later["ended"], "replaced");
    let followed: Value = follow(&instance, &second, "").await.json();
    assert_eq!(followed["state"], "waiting");
}

/// The statement that ends the token tells no request of it, as one that
/// commits just before the request listens.
///
/// platform/admission#Code entered again while waiting
#[tokio::test]
async fn a_token_replaced_as_its_page_begins_to_wait_is_told_of_at_once() {
    let (instance, _, _, entries) = published_entries(KERNEL, 1).await;
    let token = entry_token(&instance, &entries[0].1).await;
    let mut replacing = (instance.database.pool.begin().await).expect("a transaction");
    sqlx::query("LOCK TABLE entries IN ACCESS EXCLUSIVE MODE")
        .execute(&mut *replacing)
        .await
        .expect("the entries held");

    let followed = follow(&instance, &token, "?seen=waiting&wait=55");
    let (told, ()) = tokio::join!(timeout(Duration::from_secs(30), followed), async {
        // It has read the token, and waits for the entry.
        wait_for_locks(&instance.database.pool, 1).await;
        sqlx::query("UPDATE entry_tokens SET standing = 'replaced'")
            .execute(&mut *replacing)
            .await
            .expect("the token replaced");
        replacing.commit().await.expect("the entries are let go");
    });

    let told = told.expect("an answer before the wait ends");
    assert_eq!(told.json::<Value>()["ended"], "replaced");
}

/// platform/admission#Before the opening
#[tokio::test]
async fn a_code_entered_before_the_opening_is_refused_with_the_opening_time() {
    let (instance, organization, examination, entries) = published_entries(KERNEL, 1).await;
    let session = instance
        .staff_session(organization, "rina@example.org", &[Role::Invigilator])
        .await;
    let window = json!({ "opens_at": "2047-01-11T08:00:00Z", "closes_at": "2047-01-11T12:00:00Z" });
    let changed = instance
        .patch(
            &format!("/v1/examinations/{examination}"),
            &session,
            &window,
        )
        .await;
    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());

    let (code, problem) = refused(&instance, &entries[0].1).await;

    assert_eq!(code, "examination_not_open");
    assert_eq!(problem["opens_at"], "2047-01-11T08:00:00Z");
    assert_eq!(held(&instance).await, (vec!["absent".to_owned()], 0, 0));
}

/// The time `minutes` from now, to the second, as the API writes it.
fn minutes_from_now(minutes: i64) -> String {
    (OffsetDateTime::now_utc() + time::Duration::minutes(minutes))
        .replace_nanosecond(0)
        .expect("0 nanoseconds is a valid time")
        .format(&Rfc3339)
        .expect("an RFC 3339 time")
}

/// platform/admission#Room that opens later
/// platform/admission#Hours moved
#[tokio::test]
async fn a_code_before_the_hours_of_its_room_is_refused_with_them_and_the_room() {
    let (instance, organization, examination, entries) = published_entries(KERNEL, 2).await;
    let administrator = instance
        .staff_session(organization, "dewi@example.org", &[Role::Administrator])
        .await;
    let path = format!("/v1/examinations/{examination}");
    for ((entry, _), room) in entries.iter().zip(["Lab 2", "Lab 3"]) {
        let given = instance
            .patch(
                &format!("{path}/entries/{entry}"),
                &administrator,
                &json!({ "room": room }),
            )
            .await;
        assert_eq!(given.status(), StatusCode::OK, "{}", given.text());
    }
    let read: Value = instance.get(&path, &administrator).await.json();
    // One is admitted while the room has the examination's hours.
    let token = entry_token(&instance, &entries[0].1).await;
    let admission = format!("{path}/entries/{}/admission", entries[0].0);
    let admitted = instance.post(&admission, &administrator, None).await;
    assert_eq!(admitted.status(), StatusCode::OK, "{}", admitted.text());

    for from in [30, 40] {
        let hours = json!([
            { "name": "Lab 2", "opens_at": minutes_from_now(from), "closes_at": read["closes_at"] },
        ]);
        let changed = instance
            .patch(&path, &administrator, &json!({ "rooms": hours }))
            .await;
        assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
        assert_eq!(
            changed.json::<Value>()["rooms"][0]["opens_at"],
            hours[0]["opens_at"]
        );

        let (code, problem) = refused(&instance, &entries[0].1).await;

        assert_eq!(code, "examination_not_open");
        assert_eq!(problem["opens_at"], hours[0]["opens_at"]);
        assert_eq!(problem["room"], "Lab 2");
        let start = instance
            .request(Method::POST, "/v1/entry/attempts")
            .bearer_auth(&token)
            .send_checked()
            .await;
        assert_eq!(start.json::<Value>(), problem);
    }
    let of_lab_3 = enter(&instance, &entries[1].1).await;
    assert_eq!(of_lab_3.status(), StatusCode::CREATED);
}

/// platform/admission#Attempt limit reached
/// platform/admission#Second room after an attempt
#[tokio::test]
async fn a_code_of_an_entry_that_has_made_its_attempts_is_refused_until_the_end_of_admission() {
    let (instance, _, _, entries) = published_entries(KERNEL, 1).await;
    let (_, code) = entries[0].clone();
    // An attempt is made in a kernel, which this suite runs without.
    run(&instance, "UPDATE entries SET state = 'completed'").await;
    run(
        &instance,
        "INSERT INTO entry_attempts
             (organization_id, attempt_id, entry_id, started_at, completed_at)
         SELECT organization_id, 'att_01m92pkxv0e2gsdxbq5m1vj0hw', entry_id, now(), now() FROM entries",
    )
    .await;

    let (refusal, _) = refused(&instance, &code).await;
    run(&instance, "UPDATE entries SET room = 'Lab 3'").await;
    let (in_a_second_room, _) = refused(&instance, &code).await;

    assert_eq!(refusal, "attempt_limit_reached");
    assert_eq!(in_a_second_room, "attempt_limit_reached");
    assert_eq!(held(&instance).await, (vec!["completed".to_owned()], 0, 0));
    // Publishing with another attempt limit asks a kernel, which this suite runs without.
    run(&instance, "UPDATE examinations SET attempt_limit = 2").await;
    assert_eq!(enter(&instance, &code).await.status(), StatusCode::CREATED);
    // Time ends the admission: through the API, the worker would ask the absent kernel to close.
    run(
        &instance,
        "UPDATE examinations SET attempt_limit = 1,
                                 opens_at = opens_at - interval '1 hour 1 second',
                                 closes_at = closes_at - interval '1 hour 1 second'",
    )
    .await;
    assert_eq!(
        enter(&instance, &code).await.status(),
        StatusCode::CREATED,
        "after the end of admission the candidate reads the entry"
    );
}

/// platform/admission#Code entered again under automatic admission
#[tokio::test]
async fn a_code_of_an_entry_whose_last_attempt_staff_terminated_admits_to_no_other() {
    let (instance, _, _, entries) = published_entries(KERNEL, 1).await;
    // An attempt is made and terminated in a kernel, which this suite runs without.
    for statement in [
        "UPDATE entries SET state = 'completed'",
        "INSERT INTO entry_attempts
             (organization_id, attempt_id, entry_id, started_at, completed_at)
         SELECT organization_id, 'att_01m92pkxv0e2gsdxbq5m1vj0hw', entry_id, now(), now() FROM entries",
        "INSERT INTO interventions
             (organization_id, intervention_id, entry_id, attempt_id, kind, actor, actor_id,
              stated_reason, kernel_key, asked_at)
         SELECT organization_id, gen_random_uuid(), entry_id, 'att_01m92pkxv0e2gsdxbq5m1vj0hw',
                'termination', 'staff_member', gen_random_uuid(), 'A second telephone',
                'termination', now() FROM entries",
        "UPDATE examinations SET attempt_limit = 2, admission = 'automatic'",
    ] {
        run(&instance, statement).await;
    }

    let (refusal, _) = refused(&instance, &entries[0].1).await;

    assert_eq!(refusal, "attempt_terminated");
    assert_eq!(held(&instance).await, (vec!["completed".to_owned()], 0, 0));
}

/// A rescoring gave a cancelled result another score, or has the score awaited
/// again, which counts as 0 until then.
///
/// platform/results-release#Attempt left after a cancelled result
/// platform/results-release#Cancelled on a score that is awaited again
#[tokio::test]
async fn a_cancelled_result_is_offered_again_on_another_score_and_keeps_nobody_from_an_attempt() {
    let (instance, _, _, entries) = published_entries(KERNEL, 1).await;
    // An attempt is made and rescored in a kernel, which this suite runs without.
    for statement in [
        "UPDATE examinations SET candidates_read = 'score', candidates_may_cancel = true",
        "UPDATE entries SET state = 'completed'",
        r#"INSERT INTO entry_attempts
             (organization_id, attempt_id, entry_id, started_at, completed_at, result_revision,
              numeric_outcomes, outcomes_digest, chosen, cancelled_values)
         SELECT organization_id, 'att_01m92pkxv0e2gsdxbq5m1vj0hw', entry_id, now(), now(), 2,
                '{ "READING": 0 }', '', 'cancelled', '{ "READING": 5 }' FROM entries"#,
    ] {
        run(&instance, statement).await;
    }
    let entered = async || {
        let entered = enter(&instance, &entries[0].1).await;
        assert_eq!(entered.status(), StatusCode::CREATED, "{}", entered.text());
        let entry = entered.json::<Value>()["candidate_entry"].clone();
        (entry["state"].clone(), entry["result_choice"].clone())
    };

    let with_no_attempt_left = entered().await;
    run(&instance, "UPDATE examinations SET attempt_limit = 2").await;
    let with_one_left = entered().await;
    run(
        &instance,
        "UPDATE entry_attempts SET awaiting_outcomes = '{READING}', numeric_outcomes = '{}'",
    )
    .await;
    let awaiting = entered().await;

    assert_eq!(
        with_no_attempt_left,
        (json!("completed"), json!("reopened"))
    );
    assert_eq!(with_one_left, (json!("waiting"), json!("reopened")));
    assert_eq!(awaiting, (json!("waiting"), json!("cancelled")));
}

/// platform/admission#Candidate arrives late
#[tokio::test]
async fn a_code_entered_after_the_end_of_admission_leaves_the_entry_and_reads_it() {
    let (instance, _, _, entries) = published_entries(KERNEL, 1).await;
    // Time ends the admission: through the API, the worker would ask the absent kernel to close.
    run(
        &instance,
        "UPDATE examinations SET opens_at = opens_at - interval '65 minutes',
                                 closes_at = closes_at - interval '65 minutes'",
    )
    .await;

    let entered = enter(&instance, &entries[0].1).await;

    assert_eq!(entered.status(), StatusCode::CREATED);
    let entered: Value = entered.json();
    assert_eq!(entered["candidate_entry"]["state"], "absent");
    assert_eq!(entered["candidate_entry"]["admission_closed"], true);
    assert_eq!(entered["candidate_entry"]["results_readable"], false);
    let token = entered["entry_token"].as_str().expect("an entry token");
    assert_eq!(follow(&instance, token, "").await.status(), StatusCode::OK);
    let untaken = instance
        .request(Method::POST, "/v1/entry/candidate-session-tokens")
        .header(AUTHORIZATION, format!("Bearer {token}"))
        .send_checked()
        .await;
    assert_eq!(untaken.status(), StatusCode::CONFLICT);
    assert_eq!(untaken.json::<Value>()["code"], "entry_not_admitted");
    let (states, _, events) = held(&instance).await;
    assert_eq!((states, events), (vec!["absent".to_owned()], 0));
}
