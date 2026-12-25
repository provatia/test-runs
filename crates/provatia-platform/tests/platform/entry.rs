//! Entering with an access code and following the entry with its entry
//! token, on an examination published without a kernel: its delivery is
//! named and never asked for.

use std::time::{Duration, Instant};

use provatia_platform::access::Role;
use reqwest::header::AUTHORIZATION;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::instance::{Answer, Instance, SendChecked};
use crate::support::{KERNEL, published_entries};

/// The answer to entering `code`.
async fn enter(instance: &Instance, code: &str) -> Answer {
    instance
        .request(Method::POST, "/v1/entry")
        .json(&json!({ "access_code": code }))
        .send_checked()
        .await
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
/// platform/results#Told before the release
#[tokio::test]
async fn an_access_code_accepted_makes_the_entry_wait_and_gives_an_entry_token() {
    let (instance, _, _, entries) = published_entries(KERNEL, 1).await;
    let (entry, code) = entries[0].clone();

    let entered = enter(&instance, &code).await;

    assert_eq!(entered.status(), StatusCode::CREATED);
    let entered: Value = entered.json();
    assert_eq!(
        entered["candidate_entry"],
        json!({
            "state": "waiting",
            "attempt_open": false,
            "examination_state": "published",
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
    let listed: Value = instance
        .with_session(Method::GET, "/v1/candidate-records", &session)
        .send_checked()
        .await
        .json();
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

/// platform/admission#Wait longer than allowed
#[tokio::test]
async fn a_wait_of_56_seconds_is_refused_naming_wait() {
    let (instance, _, _, entries) = published_entries(KERNEL, 1).await;
    let (_, code) = entries[0].clone();
    let token = entry_token(&instance, &code).await;
    let refused = follow(&instance, &token, "?seen=waiting&wait=56").await;
    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let problem: Value = refused.json();
    assert_eq!(problem["errors"][0]["field"], "wait");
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

/// A change committed and notified by another instance wakes the request
/// waiting for it, which reads the entry again.
#[tokio::test]
async fn a_change_another_instance_notifies_wakes_the_waiting_request() {
    let (instance, _, _, entries) = published_entries(KERNEL, 1).await;
    let (entry, code) = entries[0].clone();
    let token = entry_token(&instance, &code).await;
    let started = Instant::now();
    let waiting = follow(&instance, &token, "?seen=waiting&wait=30");
    let other_instance = async {
        tokio::time::sleep(Duration::from_millis(500)).await;
        // An admission asks a kernel, which this suite runs without.
        sqlx::query("UPDATE entries SET state = 'admitted' WHERE entry_id = $1")
            .bind(entry.uuid())
            .execute(&instance.database.pool)
            .await
            .expect("the entry admitted");
        sqlx::query("SELECT pg_notify('provatia_entry', $1)")
            .bind(entry.uuid().to_string())
            .execute(&instance.database.pool)
            .await
            .expect("the change notified");
    };
    let (followed, ()) = tokio::join!(waiting, other_instance);
    let followed: Value = followed.json();
    assert_eq!(followed["state"], "admitted");
    assert!(started.elapsed() < Duration::from_secs(10));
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
    let waiting = follow(&instance, &first, "?seen=waiting&wait=30");
    let entering = async {
        tokio::time::sleep(Duration::from_millis(500)).await;
        entry_token(&instance, &code).await
    };

    let started = Instant::now();
    let (ended, second) = tokio::join!(waiting, entering);

    assert_eq!(ended.json::<Value>()["ended"], "replaced");
    assert!(started.elapsed() < Duration::from_secs(20));
    let later: Value = follow(&instance, &first, "").await.json();
    assert_eq!(later["ended"], "replaced");
    let followed: Value = follow(&instance, &second, "").await.json();
    assert_eq!(followed["state"], "waiting");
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

/// platform/admission#Attempt limit reached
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

    assert_eq!(refusal, "attempt_limit_reached");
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
