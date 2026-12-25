//! Moves against a kernel: an entry moved to a make-up examination with its
//! reason, its open attempt completed by the move with no termination, the
//! refusals of a move, of the moved entry's access code and reinstatement,
//! and the report of the examination, signed by its staff.

use provatia_kernel_client::AttemptState;
use provatia_kernel_testing::recording::RecordingProxy;
use provatia_platform::access::Role;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use time::OffsetDateTime;

use std::time::Duration;

use crate::instance::{Answer, SendChecked, wait_for_locks};
use crate::support::{
    Published, access_codes, end, examination_members, from_now, open_window, publish, run_queue,
    taken_attempt, within,
};

/// The answer to moving the entry `entry` of `published` to `to` for
/// `reason`, with the staff session `session`.
pub(crate) async fn move_entry(
    published: &Published,
    session: &str,
    (entry, to): (&str, &str),
    reason: &str,
) -> Answer {
    published
        .instance
        .post(
            &format!(
                "/v1/examinations/{}/entries/{entry}/move",
                published.examination
            ),
            session,
            &json!({ "examination": to, "reason": reason }),
        )
        .await
}

/// The make-up examination of `published`, a draft of its test without
/// entries, titled "TKA susulan".
pub(crate) async fn make_up(published: &Published) -> String {
    let this = published
        .instance
        .read(
            &format!("/v1/examinations/{}", published.examination),
            &published.session,
        )
        .await;
    let test = json!({ "id": this["test"], "version": this["test_version"] });
    let mut members = examination_members(&test, &open_window());
    members["title"] = json!("TKA susulan");
    let created = published
        .instance
        .post("/v1/examinations", &published.session, &members)
        .await
        .json_with(StatusCode::CREATED);
    created["id"].as_str().expect("an identifier").to_owned()
}

/// The happenings of the record of `entry`, of `examination`.
async fn record_of(published: &Published, examination: &str, entry: &str) -> Vec<Value> {
    let record = published
        .instance
        .read(
            &format!("/v1/examinations/{examination}/entries/{entry}/record"),
            &published.session,
        )
        .await;
    record["happenings"].as_array().expect("happenings").clone()
}

/// platform/entries#Candidate taken ill
/// platform/entries#Moving an entry whose attempt is open
/// platform/entries#Moving an entry to another examination
/// platform/invigilation#Entry moved to a make-up examination
/// platform/entries#Entry moved to a make-up examination
/// platform/entries#Entry moved twice
/// platform/admission#Code of a moved entry
#[tokio::test]
async fn a_candidate_taken_ill_is_moved_with_the_reason_and_the_attempt_completed_with_no_termination()
 {
    let published = Published::with_entries(1).await;
    let entry = published.entry();
    let token = published.started(entry).await;
    let make_up = make_up(&published).await;
    let entry = entry.to_string();

    let moved = move_entry(
        &published,
        &published.session,
        (&entry, &make_up),
        "Taken ill, 09:20",
    )
    .await;

    assert_eq!(moved.status(), StatusCode::OK, "{}", moved.text());
    let told: Value = published
        .as_candidate(Method::GET, "/v1/entry", &token)
        .await
        .json();
    assert_eq!(told["ended"], "completed");
    assert_eq!(told["attempt_end"], "delivery_ended");
    let moved: Value = moved.json();
    assert_eq!(moved["withdrawn"]["state"], "withdrawn");
    assert_eq!(moved["added"]["attempt_count"], 0);
    let added = moved["added"]["id"].as_str().expect("the entry added");
    let attempts = published.attempts(None).await;
    assert_eq!(attempts.len(), 1);
    assert_eq!(attempts[0], AttemptState::Completed);
    for (examination, of) in [
        (published.examination.as_str(), entry.as_str()),
        (make_up.as_str(), added),
    ] {
        let happenings = record_of(&published, examination, of).await;
        let listed: Vec<&Value> = happenings
            .iter()
            .filter(|happening| happening["type"] == "entry.moved")
            .collect();
        assert_eq!(listed.len(), 1, "{happenings:?}");
        assert_eq!(listed[0]["moved"]["reason"], "Taken ill, 09:20");
        assert!(listed[0]["attempt"].is_string(), "{happenings:?}");
        assert!(
            listed[0]["actor"]
                .as_str()
                .is_some_and(|actor| actor.starts_with("stf_"))
        );
        assert!(
            happenings
                .iter()
                .all(|happening| happening["type"] != "terminated"),
            "{happenings:?}"
        );
    }
    let (_, code) = published
        .codes
        .iter()
        .find(|(listed, _)| listed.to_string() == entry)
        .expect("the code");
    let administrator = published
        .staff_session("wati@example.org", &[Role::Administrator])
        .await;
    let opens_at = from_now(time::Duration::hours(1));
    let hours = json!({
        "room": "Lab 2",
        "opens_at": opens_at,
        "closes_at": from_now(time::Duration::hours(2)),
    });
    let there = format!("/v1/examinations/{make_up}");
    let of_added = format!("{there}/entries/{added}");
    for (path, change) in [
        (&there, json!({ "room_hours": [hours] })),
        (&of_added, json!({ "room": "Lab 2" })),
    ] {
        let given = published
            .instance
            .patch(path, &administrator, &change)
            .await;
        assert_eq!(given.status(), StatusCode::OK, "{}", given.text());
    }
    let entered = published.instance.enter(&code).await;
    assert_eq!(entered.status(), StatusCode::CONFLICT, "{}", entered.text());
    let refused: Value = entered.json();
    assert_eq!(refused["code"], "entry_moved");
    assert_eq!(refused["examination_title"], "TKA susulan");
    assert_eq!(refused["opens_at"], opens_at);
    assert!(!entered.text().contains(code.as_str()));
    let reinstated = published
        .act(&format!("entries/{entry}/reinstatement"))
        .await;
    assert_eq!(reinstated.status(), StatusCode::CONFLICT);
    assert_eq!(reinstated.json::<Value>()["code"], "entry_moved");
    let other = self::make_up(&published).await;
    let moved_again = move_entry(&published, &published.session, (&entry, &other), "Ill").await;
    assert_eq!(moved_again.status(), StatusCode::CONFLICT);
    assert_eq!(moved_again.json::<Value>()["code"], "entry_moved");
    let entered_there = published
        .instance
        .read(
            &format!("/v1/examinations/{other}/entries"),
            &published.session,
        )
        .await;
    assert_eq!(entered_there["data"], json!([]));
}

/// platform/entries#Make-up examination deleted
/// platform/entries#Entry moved again
#[tokio::test]
async fn a_move_outlives_the_entry_it_added_and_is_never_read_as_a_termination() {
    let published = Published::with_entries(1).await;
    published.started(published.entry()).await;
    let entry = published.entry().to_string();
    let (instance, session) = (&published.instance, &published.session);
    let first = make_up(&published).await;
    let moved = move_entry(&published, session, (&entry, &first), "Taken ill, 09:20").await;
    assert_eq!(moved.status(), StatusCode::OK, "{}", moved.text());

    let deleted = instance
        .delete(&format!("/v1/examinations/{first}"), session)
        .await;

    assert_eq!(
        deleted.status(),
        StatusCode::NO_CONTENT,
        "{}",
        deleted.text()
    );
    let happenings = record_of(&published, &published.examination, &entry).await;
    let recorded: Vec<&Value> = happenings
        .iter()
        .filter(|happening| happening["type"] == "entry.moved")
        .collect();
    assert_eq!(recorded.len(), 1, "{happenings:?}");
    assert_eq!(recorded[0]["moved"]["reason"], "Taken ill, 09:20");
    assert_eq!(recorded[0]["moved"]["to_title"], "TKA susulan");
    assert_eq!(recorded[0]["moved"]["to_entry"], Value::Null);
    assert!(
        happenings
            .iter()
            .all(|happening| happening["type"] != "terminated"),
        "{happenings:?}"
    );

    // The entry is no longer another's, so it takes its place again, and may
    // be moved to the examination it was meant for.
    let reinstated = published
        .act(&format!("entries/{entry}/reinstatement"))
        .await;
    assert_eq!(reinstated.status(), StatusCode::OK, "{}", reinstated.text());
    let second = make_up(&published).await;
    let again = move_entry(&published, session, (&entry, &second), "Right one").await;
    assert_eq!(again.status(), StatusCode::OK, "{}", again.text());
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let report = instance
        .read(
            &format!("/v1/examinations/{}/report", published.examination),
            session,
        )
        .await;
    let listed: Vec<(&Value, &Value)> = report["happenings"]
        .as_array()
        .expect("happenings")
        .iter()
        .map(|happening| (&happening["type"], &happening["moved"]["reason"]))
        .collect();
    assert_eq!(
        listed,
        [
            (&json!("entry.moved"), &json!("Taken ill, 09:20")),
            (&json!("entry.reinstated"), &Value::Null),
            (&json!("entry.moved"), &json!("Right one")),
        ]
    );
    let attendance = report["attendance"].as_array().expect("an attendance list");
    assert_eq!(attendance.len(), 1, "{attendance:?}");
    assert_eq!(attendance[0]["moved_to"]["examination"], json!(second));
    let terminations: i64 =
        sqlx::query_scalar("SELECT count(*) FROM audit_records WHERE action = 'attempt.terminate'")
            .fetch_one(&instance.database.pool)
            .await
            .expect("the audit records");
    assert_eq!(terminations, 0);
}

/// platform/score-reports#Attempt completed by a move that was undone
#[tokio::test]
async fn an_attempt_a_move_completed_is_reported_once_its_entry_is_reinstated() {
    let mut members = open_window();
    members["candidates_read"] = json!("score");
    members["score_reports"] = json!(true);
    let published =
        Published::by_administrator((&provatia_service_testing::content::files(), 1), &members)
            .await;
    published.started(published.entry()).await;
    let entry = published.entry().to_string();
    let (instance, session) = (&published.instance, &published.session);
    let make_up = make_up(&published).await;
    let moved: Value = move_entry(&published, session, (&entry, &make_up), "Ill")
        .await
        .json();
    let added = moved["added"]["id"].as_str().expect("the entry added");
    let deleted = instance
        .delete(
            &format!("/v1/examinations/{make_up}/entries/{added}"),
            session,
        )
        .await;
    assert_eq!(deleted.status(), StatusCode::NO_CONTENT);
    let reinstated = published
        .act(&format!("entries/{entry}/reinstatement"))
        .await;
    assert_eq!(reinstated.status(), StatusCode::OK, "{}", reinstated.text());
    assert_eq!(published.close().await.status(), StatusCode::OK);
    within(Duration::from_secs(30), || async {
        published.release(session, None).await.status() == StatusCode::OK
    })
    .await;

    within(Duration::from_secs(60), || async {
        let issued: i64 = sqlx::query_scalar("SELECT count(*) FROM score_reports")
            .fetch_one(&instance.database.pool)
            .await
            .expect("the reports");
        issued == 1
    })
    .await;
}

/// platform/entries#Moving an entry to another examination
#[tokio::test]
async fn a_credential_that_writes_examinations_alone_moves_an_entry_whose_attempt_is_open() {
    let published = Published::with_entries(1).await;
    published.started(published.entry()).await;
    let make_up = make_up(&published).await;
    let administrator = published
        .staff_session("rina.halim@example.org", &[Role::Administrator])
        .await;
    let issued = published
        .instance
        .platform_credential(&administrator, &["examinations:write"])
        .await;

    let moved = published
        .instance
        .request(
            Method::POST,
            &format!(
                "/v1/examinations/{}/entries/{}/move",
                published.examination,
                published.entry()
            ),
        )
        .bearer_auth(issued["secret"].as_str().expect("a secret"))
        .json(&json!({ "examination": make_up, "reason": "Taken ill" }))
        .send_checked()
        .await;

    assert_eq!(moved.status(), StatusCode::OK, "{}", moved.text());
    assert_eq!(published.attempts(None).await, [AttemptState::Completed]);
}

/// platform/entries#Moving an entry whose attempt is open
#[tokio::test]
async fn a_move_that_is_not_recorded_leaves_the_attempt_in_progress() {
    let published = Published::with_entries(1).await;
    published.started(published.entry()).await;
    let make_up = make_up(&published).await;
    let entry = published.entry().to_string();
    let database = &published.instance.database;
    database.fail_commits_writing("entry_moves").await;

    let failed = move_entry(&published, &published.session, (&entry, &make_up), "Ill").await;

    assert_eq!(failed.status(), StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(published.attempts(None).await, [AttemptState::InProgress]);
    database.allow_commits_writing("entry_moves").await;
    let moved = move_entry(&published, &published.session, (&entry, &make_up), "Ill").await;
    assert_eq!(moved.status(), StatusCode::OK, "{}", moved.text());
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let report = published
        .instance
        .read(
            &format!("/v1/examinations/{}/report", published.examination),
            &published.session,
        )
        .await;
    let kinds: Vec<&Value> = report["happenings"]
        .as_array()
        .expect("happenings")
        .iter()
        .map(|happening| &happening["type"])
        .collect();
    assert_eq!(kinds, ["entry.moved"]);
}

/// platform/entries#Kernel unreachable at the move
#[tokio::test]
async fn an_entry_moved_while_the_kernel_is_unreachable_has_its_attempt_completed_later() {
    let proxy = RecordingProxy::start().await;
    let files = provatia_service_testing::content::files();
    let published = Published::through(proxy.url().as_str(), &files, 1).await;
    published.started(published.entry()).await;
    let make_up = make_up(&published).await;
    let entry = published.entry().to_string();
    proxy.stop_after("/never", 0);

    let moved = move_entry(&published, &published.session, (&entry, &make_up), "Ill").await;

    assert_eq!(moved.status(), StatusCode::OK, "{}", moved.text());
    proxy.restart();
    assert_eq!(published.attempts(None).await, [AttemptState::InProgress]);
    sqlx::query("UPDATE interventions SET asked_at = $1 - interval '121 seconds'")
        .bind(OffsetDateTime::now_utc())
        .execute(&published.instance.database.pool)
        .await
        .expect("the completion asked for earlier");
    run_queue(&published).await;
    assert_eq!(published.attempts(None).await, [AttemptState::Completed]);
    let recorded: bool = sqlx::query_scalar("SELECT recorded_at IS NOT NULL FROM interventions")
        .fetch_one(&published.instance.database.pool)
        .await
        .expect("the completion");
    assert!(recorded);
}

/// platform/entries#Move refused
#[tokio::test]
async fn a_move_into_an_unknown_examination_names_the_member() {
    let published = Published::with_entries(1).await;
    let entry = published.entry().to_string();

    let refused = move_entry(
        &published,
        &published.session,
        (&entry, &published.examination),
        "Ill",
    )
    .await;

    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        refused.json::<Value>()["errors"][0]["field"],
        "/examination"
    );
}

/// platform/invigilation#Second signature of one staff member
#[tokio::test]
async fn two_signatures_of_one_staff_member_at_once_leave_one() {
    let published = Published::with_entries(1).await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let pool = &published.instance.database.pool;
    // Both read the report before either writes its signature.
    let mut writing = pool.begin().await.expect("a transaction");
    sqlx::query("LOCK TABLE report_signatures IN SHARE MODE")
        .execute(&mut *writing)
        .await
        .expect("the lock");
    let release = async {
        wait_for_locks(pool, 2).await;
        writing.commit().await.expect("the lock released");
    };

    let (first, second, ()) = tokio::join!(
        sign(&published, &published.session),
        sign(&published, &published.session),
        release
    );

    assert_eq!(first.status(), StatusCode::OK);
    assert_eq!(second.status(), StatusCode::OK);
    let signatures: i64 = sqlx::query_scalar("SELECT count(*) FROM report_signatures")
        .fetch_one(pool)
        .await
        .expect("the signatures");
    assert_eq!(signatures, 1);
}

/// platform/admission#Code entered again after a termination
/// platform/admission#Terminated by mistake
#[tokio::test]
async fn whoever_was_terminated_makes_no_other_attempt_but_in_another_examination() {
    let published = Published::with_two_attempts().await;
    let (instance, session) = (&published.instance, &published.session);
    let entry = published.entry();
    published.started(entry).await;
    let terminated = published.act(&format!("entries/{entry}/termination")).await;
    assert_eq!(terminated.status(), StatusCode::OK, "{}", terminated.text());
    published.completed(1).await;

    let refused = instance.enter(&published.codes[0].1).await;

    assert_eq!(refused.status(), StatusCode::CONFLICT, "{}", refused.text());
    assert_eq!(refused.json::<Value>()["code"], "attempt_terminated");
    let held = &published.entries().await[0];
    assert_eq!(held["state"], "completed");
    assert_eq!(held["attempt_count"], 1);
    let make_up = make_up(&published).await;
    let mistake = "The telephone was not theirs";
    let moved = move_entry(&published, session, (&entry.to_string(), &make_up), mistake).await;
    assert_eq!(moved.status(), StatusCode::OK, "{}", moved.text());
    let shown = publish(instance, session, &make_up).await;
    assert_eq!(shown.status(), StatusCode::OK, "{}", shown.text());
    let (_, code) = &access_codes(instance, session, &make_up).await[0];
    let entered = instance.enter(code).await;
    assert_eq!(entered.status(), StatusCode::CREATED, "{}", entered.text());
    let entered: Value = entered.json();
    assert_eq!(entered["candidate_entry"]["state"], "waiting");
}

/// platform/entries#Entry waiting to be moved
/// platform/entries#Candidate already in the other examination
/// platform/entries#Move refused
#[tokio::test]
async fn a_move_is_refused_for_a_waiting_entry_and_into_an_examination_of_the_record() {
    let published = Published::with_entries(2).await;
    let entries = published.entries().await;
    let (first, second) = (&entries[0], &entries[1]);
    let make_up = published
        .another_examination("TKA susulan", &[&second["candidate_record"]])
        .await;
    let waiting = first["id"].as_str().expect("an entry");
    published.enter(waiting.parse().expect("an entry")).await;
    let taking = second["id"].as_str().expect("an entry");
    published.started(taking.parse().expect("an entry")).await;

    let of_waiting = move_entry(&published, &published.session, (waiting, &make_up), "Late").await;
    let into_own = move_entry(&published, &published.session, (taking, &make_up), "Ill").await;

    assert_eq!(of_waiting.status(), StatusCode::CONFLICT);
    assert_eq!(of_waiting.json::<Value>()["code"], "entry_waiting");
    assert_eq!(into_own.status(), StatusCode::CONFLICT);
    assert_eq!(into_own.json::<Value>()["code"], "entry_exists");
    let entered_there = published
        .instance
        .read(
            &format!("/v1/examinations/{make_up}/entries"),
            &published.session,
        )
        .await;
    assert_eq!(entered_there["data"].as_array().map(Vec::len), Some(1));
    let attempts = published.attempts(None).await;
    assert_eq!(attempts[0], AttemptState::InProgress);
}

/// Records the incident `text` of `entry` of `published`.
async fn record_incident(published: &Published, entry: &str, text: &str) {
    published
        .instance
        .post(
            &format!(
                "/v1/examinations/{}/entries/{entry}/incidents",
                published.examination
            ),
            &published.session,
            &json!({ "text": text }),
        )
        .await
        .json_with(StatusCode::CREATED);
}

/// The answer to the signature of the report of `published` with `session`.
pub(crate) async fn sign(published: &Published, session: &str) -> Answer {
    published
        .instance
        .post(
            &format!(
                "/v1/examinations/{}/report/signatures",
                published.examination
            ),
            session,
            None,
        )
        .await
}

/// platform/invigilation#Report before the close
/// platform/invigilation#Report signed by the invigilator and the coordinator
/// platform/invigilation#Second signature of one staff member
/// platform/invigilation#Signed again after a change
/// platform/invigilation#Incident recorded after the signatures
/// platform/invigilation#Examination of 40 candidates
/// platform/invigilation#Attendance list
/// platform/invigilation#Signing the report
/// platform/invigilation#Signatures of the report
/// platform/invigilation#Report of an examination
/// platform/results-release#Entry moved before the release
#[tokio::test]
async fn a_closed_examination_s_report_lists_its_entries_and_events_and_holds_each_signature() {
    let published = Published::with_entries(3).await;
    let entries = published.entries().await;
    let ids: Vec<&str> = entries
        .iter()
        .map(|entry| entry["id"].as_str().expect("an entry"))
        .collect();
    for id in &ids[..2] {
        published.started(id.parse().expect("an entry")).await;
    }
    let make_up = make_up(&published).await;
    let moved = move_entry(
        &published,
        &published.session,
        (ids[1], &make_up),
        "Taken ill",
    )
    .await;
    assert_eq!(moved.status(), StatusCode::OK, "{}", moved.text());
    let before = published
        .instance
        .get(
            &format!("/v1/examinations/{}/report", published.examination),
            &published.session,
        )
        .await;
    assert_eq!(before.status(), StatusCode::CONFLICT);
    assert_eq!(before.json::<Value>()["code"], "examination_not_closed");
    record_incident(&published, ids[0], "Fire alarm at 09:10").await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    published.completed(1).await;
    let coordinator = published
        .staff_session("dewi@example.org", &[Role::Coordinator])
        .await;

    let first = sign(&published, &published.session).await;
    sign(&published, &coordinator).await;
    let again: Value = sign(&published, &published.session).await.json();

    assert_eq!(first.status(), StatusCode::OK, "{}", first.text());
    let attendance = again["attendance"].as_array().expect("an attendance list");
    assert_eq!(attendance.len(), 3);
    let states: Vec<&Value> = attendance
        .iter()
        .map(|attended| &attended["state"])
        .collect();
    assert!(states.contains(&&json!("completed")) && states.contains(&&json!("absent")));
    let moved = attendance
        .iter()
        .find(|attended| attended["entry"] == ids[1])
        .expect("the moved entry");
    assert_eq!(moved["state"], "withdrawn");
    assert_eq!(moved["moved_to"]["title"], "TKA susulan");
    assert!(moved["name"].is_string() && moved["attempts"][0]["started_at"].is_string());
    let kinds: Vec<&str> = again["happenings"]
        .as_array()
        .expect("happenings")
        .iter()
        .filter_map(|happening| happening["type"].as_str())
        .collect();
    assert!(kinds.contains(&"entry.moved") && kinds.contains(&"incident.recorded"));
    assert!(!kinds.contains(&"attempt.terminated"), "{kinds:?}");
    let signatures = again["signatures"].as_array().expect("signatures");
    assert_eq!(signatures.len(), 2, "{signatures:?}");
    assert!(
        signatures
            .iter()
            .all(|signature| signature["current"] == true)
    );

    record_incident(&published, ids[2], "A phone found under a desk").await;
    let changed: Value = published
        .instance
        .read(
            &format!("/v1/examinations/{}/report", published.examination),
            &published.session,
        )
        .await;
    assert!(
        changed["signatures"]
            .as_array()
            .expect("signatures")
            .iter()
            .all(|signature| signature["current"] == false)
    );
    let signed_again: Value = sign(&published, &published.session).await.json();
    let currents: Vec<&Value> = signed_again["signatures"]
        .as_array()
        .expect("signatures")
        .iter()
        .map(|signature| &signature["current"])
        .collect();
    assert_eq!(currents, [&json!(false), &json!(false), &json!(true)]);

    let administrator = published
        .staff_session("rina.halim@example.org", &[Role::Administrator])
        .await;
    let released = published.release(&administrator, None).await;
    assert_eq!(released.status(), StatusCode::OK, "{}", released.text());
    assert!(!released.text().contains(ids[1]));
}

/// platform/invigilation#Signature by a platform credential
/// platform/invigilation#Report read by a proctoring service
#[tokio::test]
async fn a_platform_credential_reads_the_report_without_names_and_signs_none() {
    let published = Published::with_entries(1).await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let administrator = published
        .staff_session("rina.halim@example.org", &[Role::Administrator])
        .await;
    let issued = published
        .instance
        .platform_credential(&administrator, &["invigilation:read", "invigilation:write"])
        .await;
    let credential = issued["secret"].as_str().expect("a secret");
    let by_credential = published
        .instance
        .request(
            Method::POST,
            &format!(
                "/v1/examinations/{}/report/signatures",
                published.examination
            ),
        )
        .bearer_auth(credential)
        .send_checked()
        .await;
    assert_eq!(by_credential.status(), StatusCode::FORBIDDEN);
    assert_eq!(
        by_credential.json::<Value>()["code"],
        "staff_member_required"
    );
    let read_by_credential: Value = published
        .instance
        .request(
            Method::GET,
            &format!("/v1/examinations/{}/report", published.examination),
        )
        .bearer_auth(credential)
        .send_checked()
        .await
        .json();
    let unnamed = &read_by_credential["attendance"][0];
    assert!(unnamed.get("name").is_none() && unnamed.get("reference").is_none());
    assert!(unnamed["number"].is_number());
}

/// How many entries of `published` are ranked, once the results of `count`
/// entries are final.
async fn ranked(published: &Published) -> Vec<Value> {
    let listed = published
        .instance
        .read(
            &format!("/v1/examinations/{}/results", published.examination),
            &published.session,
        )
        .await;
    listed["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|results| results.get("rank").cloned())
        .collect()
}

/// platform/ranks#Withdrawn entry left out
/// platform/entries#Candidate moved to the make-up examination
/// platform/ranks#Rank
#[tokio::test]
async fn a_moved_entry_is_ranked_no_more_and_the_others_are_ranked_without_it() {
    let mut members = open_window();
    members["candidates_read"] = json!("score");
    members["rank"] = json!({ "outcomes": ["SCORE"], "shown_to_candidates": false });
    let published =
        Published::by_administrator((&provatia_service_testing::content::files(), 2), &members)
            .await;
    for (entry, _) in &published.codes {
        let token = published.started(*entry).await;
        let (session, attempt) = taken_attempt(&published, &token).await;
        end(&session, &attempt).await;
    }
    published.final_results(2).await;
    published.compute_ranks().await;
    assert_eq!(ranked(&published).await.len(), 2);
    let make_up = make_up(&published).await;
    // Published with an entry of another candidate, so that the entry the
    // move adds is given its access code.
    let instance = &published.instance;
    let session = &published.session;
    let other = instance
        .post(
            "/v1/candidate-records",
            session,
            &json!({ "name": "Eko Prasetyo", "reference": "2027-0100" }),
        )
        .await
        .json_with(StatusCode::CREATED);
    instance
        .post(
            &format!("/v1/examinations/{make_up}/entries"),
            session,
            &json!({ "candidate_records": [other["id"]] }),
        )
        .await
        .json_with(StatusCode::OK);
    let publication = format!("/v1/examinations/{make_up}/publication");
    instance
        .post(&publication, session, None)
        .await
        .json_with(StatusCode::OK);
    let entry = published.codes[0].0.to_string();

    let moved = move_entry(&published, session, (&entry, &make_up), "Power cut").await;

    assert_eq!(moved.status(), StatusCode::OK, "{}", moved.text());
    assert_eq!(ranked(&published).await.len(), 1);
    published.compute_ranks().await;
    let left = ranked(&published).await;
    assert_eq!(left.len(), 1);
    assert_eq!(left[0]["rank"], 1);
    assert_eq!(left[0]["ranked"], 1);
    let added = &moved.json::<Value>()["added"];
    let entered = instance.enter(&added["access_code"]).await;
    assert_eq!(entered.status(), StatusCode::CREATED, "{}", entered.text());
}
