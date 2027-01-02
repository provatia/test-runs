//! The end of admission and the close of an examination: after its
//! `closes_at` once no attempt is open, when the kernel closes its delivery
//! at `ends_at`, whatever instances run, and when a request asks for it and
//! fails before it is recorded.

use std::time::Duration;

use provatia_kernel_client::{AttemptState, DeliveryState};
use provatia_kernel_testing::recording::RecordingProxy;
use provatia_platform::access::Role;
use provatia_platform::id::EntryId;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use sqlx::PgPool;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::instance::{PlatformDatabase, Served};
use crate::moves::{make_up, move_entry};
use crate::support::{
    EXECUTABLE, Published, access_codes, end, examination_with_entries, from_now, open_window,
    pass, publish, run_queue, the_attempt, timed_package, within,
};

/// How soon after it is due an examination is closed, and its waiting
/// entries refused (`specs/platform/examinations` "End of admission" and
/// "Closing").
const CLOSE_DEADLINE: Duration = Duration::from_secs(60);

/// The state of the examination of `pool`.
async fn examination_state(pool: &PgPool) -> String {
    sqlx::query_scalar("SELECT state FROM examinations")
        .fetch_one(pool)
        .await
        .expect("the examination")
}

/// The state of `entry`.
async fn entry_state(pool: &PgPool, entry: EntryId) -> String {
    sqlx::query_scalar("SELECT state FROM entries WHERE entry_id = $1")
        .bind(entry.uuid())
        .fetch_one(pool)
        .await
        .expect("the entry")
}

/// Returns once the examination of `pool` is closed, which it must be
/// within [`CLOSE_DEADLINE`].
async fn once_closed(pool: &PgPool) {
    within(CLOSE_DEADLINE, || async {
        examination_state(pool).await == "closed"
    })
    .await;
}

/// The actor of each event of the type `kind`.
async fn actors_of(pool: &PgPool, kind: &str) -> Vec<String> {
    sqlx::query_scalar("SELECT actor FROM events WHERE type = $1")
        .bind(kind)
        .fetch_all(pool)
        .await
        .expect("the events")
}

/// The actor of each audit record of a close.
async fn closes_audited(pool: &PgPool) -> Vec<String> {
    sqlx::query_scalar("SELECT actor FROM audit_records WHERE action = 'examination.close'")
        .fetch_all(pool)
        .await
        .expect("the audit records")
}

/// The candidate session token and the attempt of `entry`, entered and
/// admitted.
async fn admitted(published: &Published, entry: EntryId) -> (String, String, String) {
    let entry_token = published.enter(entry).await;
    assert_eq!(published.admit(entry).await.status(), StatusCode::OK);
    let access: Value = published
        .as_candidate(Method::POST, "/v1/entry/attempts", &entry_token)
        .await
        .json();
    let held = |name: &str| access[name].as_str().expect("a text").to_owned();
    (
        held("candidate_session_token"),
        held("attempt"),
        entry_token,
    )
}

/// Sets the end of the examination, and of its admission, `seconds` from
/// now.
async fn end_in(published: &Published, seconds: i64) {
    let end = from_now(time::Duration::seconds(seconds));
    let ending = published
        .change(&json!({ "closes_at": end, "ends_at": end }))
        .await;
    assert_eq!(ending.status(), StatusCode::OK, "{}", ending.text());
}

/// The revision of the first item's session, as the candidate of the
/// candidate session token `token` reads it.
async fn revision(token: &str, attempt: &str) -> Value {
    let item = provatia_kernel_testing::send_as_candidate(
        token,
        Method::GET,
        &["v1", "attempts", attempt, "item"],
        None,
    )
    .await;
    assert_eq!(item["item"], "I1", "{item}");
    item["revision"].clone()
}

/// The status of the kernel's answer to a candidate's save of a response
/// to the first item, read at `revision`, with the candidate session token
/// `token`.
async fn save(token: &str, attempt: &str, revision: &Value) -> StatusCode {
    let url = provatia_kernel_testing::kernel_url()
        .join(&format!("/v1/attempts/{attempt}/items/I1/responses"))
        .expect("a path");
    provatia_service_testing::http_client()
        .post(url)
        .bearer_auth(token)
        .json(&json!({
            "save": "choice-1",
            "revision": revision,
            "responses": { "RESPONSE": { "base": { "identifier": "ChoiceA" } } },
        }))
        .send()
        .await
        .expect("the kernel answers")
        .status()
}

/// Returns once the kernel has closed the delivery at its end.
async fn once_ended(published: &Published) {
    within(Duration::from_secs(30), || async {
        let delivery = published.kernel.get_delivery(&published.delivery).await;
        delivery.expect("the delivery").state == DeliveryState::Closed
    })
    .await;
}

/// platform/examinations#Waiting at the end of admission
/// platform/admission#End of admission while the page asks nothing
#[tokio::test]
async fn an_entry_that_waits_at_the_end_of_admission_is_refused() {
    let published = Published::with_entries(1).await;
    let entry = published.entry();
    let token = published.enter(entry).await;
    let pool = &published.instance.database.pool;

    pass(&published.instance, time::Duration::hours(4)).await;

    let waiting = published
        .as_candidate(Method::GET, "/v1/entry?seen=waiting&wait=55", &token)
        .await;
    let waiting: Value = waiting.json();
    assert_eq!(waiting["ended"], "refused");
    assert_eq!(waiting["admission_closed"], true);
    assert_eq!(entry_state(pool, entry).await, "refused");
    assert_eq!(
        actors_of(pool, "entry.refused").await,
        ["assessment_platform"]
    );
    once_closed(pool).await;
    let later = published
        .as_candidate(Method::GET, "/v1/entry", &token)
        .await;
    assert_eq!(later.status(), StatusCode::OK, "{}", later.text());
    assert_eq!(later.json::<Value>(), waiting);
    assert_eq!(published.attempts(None).await, []);
    let delivery = published.kernel.get_delivery(&published.delivery).await;
    assert_eq!(delivery.expect("the delivery").state, DeliveryState::Closed);
    assert_eq!(closes_audited(pool).await, [] as [&str; 0]);
}

/// The hours of two rooms, the first of which closes before the second.
const HOURS: [(&str, i64, i64); 2] = [("Lab 2", 0, 1), ("Lab 3", 0, 2)];

/// platform/admission#End of a room's hours
#[tokio::test]
async fn the_end_of_a_rooms_hours_ends_its_admission_alone() {
    let rooms = ["Lab 2", "Lab 2", "Lab 2", "Lab 3", "Lab 3"];
    let published = Published::in_rooms(&rooms, &HOURS).await;
    let pool = &published.instance.database.pool;
    let [waiting, admitted, taking, elsewhere, let_in] =
        [0, 1, 2, 3, 4].map(|place| published.codes[place].0);
    let token = published.enter(waiting).await;
    let start = published.enter(admitted).await;
    published.enter(elsewhere).await;
    let last = published.enter(let_in).await;
    for entry in [admitted, let_in] {
        assert_eq!(published.admit(entry).await.status(), StatusCode::OK);
    }
    published.started(taking).await;

    pass(&published.instance, time::Duration::hours(1)).await;

    let late = published.admit(waiting).await;
    assert_eq!(late.status(), StatusCode::CONFLICT, "{}", late.text());
    let refused = published
        .as_candidate(Method::GET, "/v1/entry?seen=waiting&wait=55", &token)
        .await;
    let refused: Value = refused.json();
    assert_eq!(
        [&refused["ended"], &refused["admission_closed"]],
        [&json!("refused"), &json!(true)]
    );
    assert_eq!(
        published.start(&start).await.status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(entry_state(pool, admitted).await, "absent");
    assert_eq!(entry_state(pool, taking).await, "admitted");
    assert_eq!(entry_state(pool, elsewhere).await, "waiting");
    assert_eq!(entry_state(pool, let_in).await, "admitted");
    assert_eq!(published.attempts(None).await, [AttemptState::InProgress]);

    // The hours of the last room end while nobody writes, and the examination
    // goes on to an end of its own.
    let ended = published
        .act(&format!("entries/{taking}/termination"))
        .await;
    assert_eq!(ended.status(), StatusCode::OK, "{}", ended.text());
    published.completed(1).await;
    pass(&published.instance, time::Duration::hours(1)).await;
    let followed = published
        .as_candidate(Method::GET, "/v1/entry?seen=admitted&wait=55", &last)
        .await;
    assert_eq!(followed.json::<Value>()["ended"], "refused");
    let closes: i64 = sqlx::query_scalar("SELECT count(*) FROM kernel_requests")
        .fetch_one(pool)
        .await
        .expect("the requests");
    assert_eq!(closes, 0);
    assert_eq!(examination_state(pool).await, "published");
}

/// Its report is there once whoever began in the room has finished, and what
/// was signed of it outlives the close of the whole.
///
/// platform/invigilation#Session that is over while another writes
/// platform/invigilation#Room signed while another writes
#[tokio::test]
async fn a_room_is_signed_once_whoever_began_there_has_finished() {
    let published = Published::in_rooms(&["Lab 2", "Lab 3"], &HOURS).await;
    let taking = published.entry();
    published.started(taking).await;
    pass(&published.instance, time::Duration::hours(1)).await;
    let report = format!("/v1/examinations/{}/report", published.examination);
    let sign = async || {
        (published.instance)
            .sign_report(&published.examination, &published.session, Some("Lab 2"))
            .await
    };

    let early = sign().await;
    assert_eq!(early.status(), StatusCode::CONFLICT, "{}", early.text());
    assert_eq!(early.json::<Value>()["code"], "room_not_finished");
    let ended = published
        .act(&format!("entries/{taking}/termination"))
        .await;
    assert_eq!(ended.status(), StatusCode::OK, "{}", ended.text());
    published.completed(1).await;
    let signed = sign().await;

    assert_eq!(signed.status(), StatusCode::OK, "{}", signed.text());
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let whole = (published.instance).read(&report, &published.session).await;
    assert_eq!(whole["attendance"].as_array().map(Vec::len), Some(2));
    assert_eq!(whole["signatures"][0]["room"], "Lab 2");
    assert_eq!(whole["signatures"][0]["current"], true);
}

/// platform/admission#Admission after the end of admission
#[tokio::test]
async fn an_entry_without_an_attempt_is_not_admitted_after_the_end_of_admission() {
    let published = Published::with_entries(2).await;
    let (waiting, late) = (published.codes[0].0, published.codes[1].0);
    published.enter(waiting).await;
    pass(
        &published.instance,
        time::Duration::hours(4) + time::Duration::seconds(1),
    )
    .await;

    let refused = published.admit(waiting).await;
    published.enter(late).await;

    assert_eq!(refused.status(), StatusCode::CONFLICT);
    assert_eq!(refused.json::<Value>()["code"], "admission_closed");
    assert_eq!(published.attempts(None).await, []);
    assert_eq!(
        entry_state(&published.instance.database.pool, late).await,
        "absent",
        "an access code entered after the end leaves the entry as it is"
    );
}

/// platform/admission#Admitted and never started
/// platform/examinations#Admitted at the end of admission
#[tokio::test]
async fn an_entry_admitted_and_not_started_at_the_end_of_admission_is_absent() {
    let published = Published::with_entries(1).await;
    let entry = published.entry();
    let token = published.enter(entry).await;
    assert_eq!(published.admit(entry).await.status(), StatusCode::OK);
    let pool = &published.instance.database.pool;

    pass(&published.instance, time::Duration::hours(4)).await;

    let followed = published
        .as_candidate(Method::GET, "/v1/entry?seen=admitted&wait=55", &token)
        .await;
    let followed: Value = followed.json();
    assert_eq!(followed["ended"], "refused");
    assert_eq!(followed["admission_closed"], true);
    assert_eq!(entry_state(pool, entry).await, "absent");
    let refused = published.start(&token).await;
    assert_eq!(refused.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(published.attempts(None).await, []);
    assert_eq!(
        actors_of(pool, "entry.refused").await,
        ["assessment_platform"]
    );
    once_closed(pool).await;
}

/// platform/examinations#Closed on request
/// platform/examinations#Closed before its time
/// platform/candidate-interface#Examination closed before its hour
/// platform/admission#Close before the end of the attempt is learnt
#[tokio::test]
async fn a_close_on_request_ends_the_attempts_and_lets_in_no_one_who_waits_or_has_not_started() {
    let published = Published::with_entries(4).await;
    let pool = &published.instance.database.pool;
    let entries: Vec<EntryId> = published.codes.iter().map(|(entry, _)| *entry).collect();
    let (_, _, ended) = admitted(&published, entries[0]).await;
    admitted(&published, entries[1]).await;
    published.enter(entries[2]).await;
    let unstarted = published.enter(entries[3]).await;
    assert_eq!(published.admit(entries[3]).await.status(), StatusCode::OK);
    let follow = published.as_candidate(Method::GET, "/v1/entry?seen=admitted&wait=55", &ended);
    let get = async |path: &str| -> Value {
        let answer = published.instance.get(path, &published.session).await;
        answer.json()
    };
    let open = get(&format!("/v1/examinations/{}", published.examination)).await;

    let (followed, closed) = tokio::join!(follow, published.close());

    assert_eq!(closed.status(), StatusCode::OK, "{}", closed.text());
    let followed: Value = followed.json();
    assert_eq!(followed["state"], "completed", "{followed}");
    assert_eq!(followed["attempt_end"], "delivery_ended");
    let closed: Value = closed.json();
    assert_eq!(open.get("closed_at"), None);
    assert_eq!(closed["closes_at"], open["closes_at"]);
    let time = |at: &Value| OffsetDateTime::parse(at.as_str().expect("a time"), &Rfc3339);
    let closed_at = time(&closed["closed_at"]).expect("a time");
    assert!(closed_at < time(&closed["closes_at"]).expect("a time"));
    let listed = get("/v1/examinations?state=closed").await;
    assert_eq!(listed["data"][0]["closed_at"], closed["closed_at"]);
    let read = (published
        .as_candidate(Method::GET, "/v1/entry", &ended)
        .await)
        .json::<Value>();
    for member in ["closes_at", "examination_closes_at"] {
        assert_eq!(read[member], closed["closed_at"], "{member}");
    }

    assert_eq!(examination_state(pool).await, "closed");
    let delivery = published.kernel.get_delivery(&published.delivery).await;
    assert_eq!(delivery.expect("the delivery").state, DeliveryState::Closed);
    assert_eq!(
        published.attempts(None).await,
        [AttemptState::Completed, AttemptState::Completed]
    );
    assert_eq!(entry_state(pool, entries[2]).await, "refused");
    assert_eq!(entry_state(pool, entries[3]).await, "absent");
    assert_eq!(
        published.start(&unstarted).await.status(),
        StatusCode::UNAUTHORIZED
    );
}

/// platform/examinations#Additional time past the end of admission: 250
/// minutes after its start, with 240 minutes and 15 more, the attempt has 5
/// left.
#[tokio::test]
async fn an_attempt_with_additional_time_goes_on_after_the_end_of_admission() {
    let published = Published::of_package(&timed_package(1..=1, 14_400), 1).await;
    let entry = published.entry();
    let record = published.entries().await[0]["candidate_record"].clone();
    let additional = r#"<access-for-all-pnp xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0"><additional-testing-time><fixed-minutes>15</fixed-minutes></additional-testing-time></access-for-all-pnp>"#;
    let supported = published
        .instance
        .patch(
            &format!(
                "/v1/candidate-records/{}",
                record.as_str().expect("an identifier")
            ),
            &published.session,
            &json!({ "pnp_document": additional }),
        )
        .await;
    assert_eq!(supported.status(), StatusCode::OK, "{}", supported.text());
    let (token, attempt, _) = admitted(&published, entry).await;

    pass(&published.instance, time::Duration::minutes(250)).await;
    run_queue(&published).await;

    assert_eq!(
        examination_state(&published.instance.database.pool).await,
        "published"
    );
    let state = provatia_kernel_testing::send_as_candidate(
        &token,
        Method::GET,
        &["v1", "attempts", &attempt, "state"],
        None,
    )
    .await;
    assert_eq!(state["state"], "in_progress");
    let remaining = state["remaining_times"][0]["seconds"]
        .as_f64()
        .expect("the seconds remaining");
    let after_250_minutes = remaining - 250.0 * 60.0;
    assert!(
        (4.0 * 60.0..=5.0 * 60.0).contains(&after_250_minutes),
        "{state}"
    );
}

/// platform/examinations#Attempt in progress at the end of admission
#[tokio::test]
async fn an_examination_with_an_attempt_in_progress_is_closed_once_it_is_completed() {
    let published = Published::with_entries(2).await;
    let pool = &published.instance.database.pool;
    let (token, attempt, _) = admitted(&published, published.entry()).await;
    pass(&published.instance, time::Duration::hours(5)).await;

    run_queue(&published).await;

    assert_eq!(examination_state(pool).await, "published");
    assert_eq!(published.attempts(None).await, [AttemptState::InProgress]);
    provatia_kernel_testing::send_as_candidate(
        &token,
        Method::POST,
        &["v1", "attempts", &attempt, "end"],
        None,
    )
    .await;
    once_closed(pool).await;
    assert_eq!(entry_state(pool, published.entry()).await, "completed");
    assert_eq!(
        actors_of(pool, "examination.closed").await,
        ["assessment_platform"]
    );
}

/// platform/examinations#Attempt in progress at the end
/// platform/examinations#Waiting entry at the end
/// platform/events#Close at the end
#[tokio::test]
async fn an_examination_is_closed_once_the_kernel_ends_its_delivery() {
    let published = Published::with_entries(2).await;
    let pool = &published.instance.database.pool;
    let (token, attempt, entry_token) = admitted(&published, published.entry()).await;
    let waiting = published.codes[1].0;
    let waiting_token = published.enter(waiting).await;
    let read = revision(&token, &attempt).await;
    end_in(&published, 4).await;
    let follow = published.as_candidate(
        Method::GET,
        "/v1/entry?seen=waiting&wait=55",
        &waiting_token,
    );
    let ended = async {
        once_ended(&published).await;
        save(&token, &attempt, &read).await
    };

    let (followed, saved) = tokio::join!(follow, ended);

    assert!(
        [StatusCode::CONFLICT, StatusCode::UNAUTHORIZED].contains(&saved),
        "{saved}"
    );
    assert_eq!(followed.json::<Value>()["ended"], "refused");
    once_closed(pool).await;
    within(CLOSE_DEADLINE, || async {
        published.attempts(None).await == [AttemptState::Completed]
            && entry_state(pool, published.entry()).await == "completed"
    })
    .await;
    assert_eq!(published.attempt_end(&entry_token).await, "delivery_ended");
    published
        .kernel
        .get_result(&provatia_kernel_client::AttemptId::from(attempt))
        .await
        .expect("the attempt has a result");
    assert_eq!(
        actors_of(pool, "examination.closed").await,
        ["assessment_platform"]
    );
    assert_eq!(closes_audited(pool).await, [] as [&str; 0]);
}

/// platform/examinations#Delivery deleted by another client
/// platform/results-release#Delivery deleted before the release
#[tokio::test]
async fn an_examination_is_closed_once_another_client_deletes_its_delivery_and_is_released_then() {
    let published = Published::with_entries(2).await;
    let pool = &published.instance.database.pool;
    let administrator = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;
    let (token, attempt, _) = admitted(&published, published.entry()).await;
    end(&token, &attempt).await;
    published.final_results(1).await;
    let waiting = published.codes[1].0;
    published.enter(waiting).await;

    published
        .kernel
        .delete_delivery(&published.delivery)
        .await
        .expect("the delivery is deleted");

    once_closed(pool).await;
    assert_eq!(entry_state(pool, published.entry()).await, "completed");
    assert_eq!(entry_state(pool, waiting).await, "refused");
    let results = format!("/v1/examinations/{}/results", published.examination);
    let read = published.instance.read(&results, &administrator).await;
    assert_eq!(read["data"][0]["attempts"], json!([]), "{read}");
    for _ in 0..2 {
        let release = format!("/v1/examinations/{}/release", published.examination);
        let released = published
            .instance
            .post(&release, &administrator, None)
            .await;
        assert_eq!(
            released.json_with(StatusCode::OK),
            json!({ "released": [published.entry()], "not_released": [] })
        );
    }
}

/// platform/examinations#Assessment platform's clock ahead of the kernel's
#[tokio::test]
async fn an_end_only_the_assessment_platforms_clock_has_reached_ends_nothing() {
    let published = Published::with_entries(1).await;
    let (token, attempt, _) = admitted(&published, published.entry()).await;
    end_in(&published, 120).await;

    pass(&published.instance, time::Duration::seconds(140)).await;
    run_queue(&published).await;

    assert_eq!(
        examination_state(&published.instance.database.pool).await,
        "published"
    );
    assert_eq!(published.attempts(None).await, [AttemptState::InProgress]);
    let read = revision(&token, &attempt).await;
    assert_eq!(save(&token, &attempt, &read).await, StatusCode::OK);
}

/// A served instance on `database`.
async fn served(database: &PlatformDatabase) -> Served {
    let kernel = provatia_kernel_testing::kernel_url();
    Served::start(database, EXECUTABLE, kernel.as_str(), &[]).await
}

/// platform/examinations#Assessment platform stopped across the end
#[tokio::test]
async fn an_examination_that_ended_while_no_instance_ran_is_closed_once_one_starts() {
    let published = Published::with_entries(1).await;
    admitted(&published, published.entry()).await;
    end_in(&published, 4).await;
    let Published {
        instance,
        kernel,
        delivery,
        ..
    } = published;
    let database = instance.into_database();
    within(CLOSE_DEADLINE, || async {
        let attempts = kernel
            .list_attempts(&delivery, &provatia_kernel_client::AttemptQuery::default())
            .await
            .expect("the attempts");
        attempts.data[0].state == AttemptState::Completed
    })
    .await;
    assert_eq!(examination_state(&database.pool).await, "published");

    let _instance = served(&database).await;

    once_closed(&database.pool).await;
}

/// Makes each close asked for one asked for 5 minutes ago, which no test
/// may wait for.
async fn settle_now(published: &Published) {
    sqlx::query("UPDATE kernel_requests SET due_at = due_at - interval '5 minutes'")
        .execute(&published.instance.database.pool)
        .await
        .expect("the closes asked for earlier");
    run_queue(published).await;
}

/// A close whose commit failed once the kernel had closed the delivery,
/// and which is not repeated, is recorded with who asked for it; until
/// then, the examination takes no other window.
#[tokio::test]
async fn a_close_that_is_not_repeated_is_recorded_by_the_queue() {
    let published = Published::with_entries(2).await;
    let database = &published.instance.database;
    admitted(&published, published.entry()).await;
    published.enter(published.codes[1].0).await;
    database.fail_commits_writing("examinations").await;
    let failed = published.close().await;
    database.allow_commits_writing("examinations").await;
    assert_eq!(failed.status(), StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(examination_state(&database.pool).await, "published");

    let extended = published
        .change(&json!({ "closes_at": from_now(time::Duration::hours(6)) }))
        .await;
    assert_eq!(extended.json::<Value>()["code"], "examination_closed");
    let admission = published.admit(published.codes[1].0).await;
    assert_eq!(admission.json::<Value>()["code"], "admission_closed");
    settle_now(&published).await;

    assert_eq!(examination_state(&database.pool).await, "closed");
    assert_eq!(closes_audited(&database.pool).await, ["staff_member"]);
    assert_eq!(
        actors_of(&database.pool, "examination.closed").await,
        ["staff_member"]
    );
    assert_eq!(published.attempts(None).await, [AttemptState::Completed]);
}

/// platform/admission#Start after a close is asked for: a close the kernel
/// never received changed nothing, so it is not carried out later, and the
/// examination takes another window and starts again.
#[tokio::test]
async fn a_close_the_kernel_did_not_carry_out_is_dropped() {
    let published = Published::with_entries(1).await;
    let pool = &published.instance.database.pool;
    let entry_token = published.enter(published.entry()).await;
    let admission = published.admit(published.entry()).await;
    assert_eq!(admission.status(), StatusCode::OK);
    // A request lost on its way to the kernel, which no request can stage.
    sqlx::query(
        "INSERT INTO kernel_requests
           (organization_id, kernel_request_id, examination_id, asked, actor, actor_id, due_at)
         SELECT organization_id, gen_random_uuid(), examination_id, 'close', 'staff_member',
                gen_random_uuid(), now() + interval '2 minutes'
         FROM examinations",
    )
    .execute(pool)
    .await
    .expect("the close asked for");

    let refused = published.start(&entry_token).await;
    assert_eq!(refused.status(), StatusCode::CONFLICT);
    assert_eq!(refused.json::<Value>()["code"], "admission_closed");
    assert_eq!(published.attempts(None).await, []);
    run_queue(&published).await;
    let waiting: i64 = sqlx::query_scalar("SELECT count(*) FROM kernel_requests")
        .fetch_one(pool)
        .await
        .expect("the closes");
    assert_eq!(waiting, 1, "its request may be at work");
    settle_now(&published).await;

    assert_eq!(examination_state(pool).await, "published");
    let extended = published
        .change(&json!({ "closes_at": from_now(time::Duration::hours(6)) }))
        .await;
    assert_eq!(extended.status(), StatusCode::OK);
    let started = published.start(&entry_token).await;
    assert_eq!(started.status(), StatusCode::OK, "{}", started.text());
}

/// A start whose commit failed leaves an attempt no entry names, which the
/// close terminates.
#[tokio::test]
async fn an_attempt_no_entry_started_ends_with_the_close() {
    let published = Published::with_entries(1).await;
    let database = &published.instance.database;
    let entry = published.entry();
    let entry_token = published.enter(entry).await;
    assert_eq!(published.admit(entry).await.status(), StatusCode::OK);
    database.fail_commits_writing("entry_attempts").await;
    let failed = published.start(&entry_token).await;
    database.allow_commits_writing("entry_attempts").await;
    assert_eq!(failed.status(), StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(published.attempts(None).await, [AttemptState::InProgress]);
    pass(&published.instance, time::Duration::hours(5)).await;

    run_queue(&published).await;

    assert_eq!(examination_state(&database.pool).await, "closed");
    assert_eq!(entry_state(&database.pool, entry).await, "absent");
    assert_eq!(published.attempts(None).await, [AttemptState::Completed]);
}

/// An entry that waits with its attempt open, as on a second computer, is
/// admitted to it after the end of admission, and completed with it at the
/// close.
///
/// platform/admission#Computer fails after the end of admission
#[tokio::test]
async fn an_entry_with_an_open_attempt_is_readmitted_after_the_end_of_admission() {
    let published = Published::with_entries(1).await;
    let pool = &published.instance.database.pool;
    let entry = published.entry();
    let (_, attempt, _) = admitted(&published, entry).await;
    pass(&published.instance, time::Duration::hours(5)).await;

    published.enter(entry).await;
    run_queue(&published).await;
    assert_eq!(entry_state(pool, entry).await, "waiting");
    let readmitted = published.admit(entry).await;

    assert_eq!(readmitted.status(), StatusCode::OK);
    let readmitted: Value = readmitted.json();
    assert_eq!(readmitted["attempt"], attempt);
    assert_eq!(readmitted["attempt_count"], 1);
    published.enter(entry).await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    assert_eq!(entry_state(pool, entry).await, "completed");
    assert_eq!(actors_of(pool, "entry.refused").await, [] as [&str; 0]);
    assert_eq!(actors_of(pool, "entry.completed").await.len(), 1);
}

/// An examination whose admission has ended waits for its last attempt
/// without a row in the queue, and the completion of the attempt queues its
/// close.
#[tokio::test]
async fn the_completion_of_the_last_attempt_queues_the_close() {
    let published = Published::with_entries(1).await;
    let pool = &published.instance.database.pool;
    published.started(published.entry()).await;
    let attempt = the_attempt(&published).await;

    pass(&published.instance, time::Duration::hours(5)).await;
    within(CLOSE_DEADLINE, || async {
        let queued: i64 =
            sqlx::query_scalar("SELECT count(*) FROM queued_work WHERE kind = 'closes'")
                .fetch_one(pool)
                .await
                .expect("the queue");
        queued == 0
    })
    .await;
    assert_eq!(examination_state(pool).await, "published");
    published
        .kernel
        .terminate_attempt(&attempt, "terminate")
        .await
        .expect("the attempt ends");

    once_closed(pool).await;
}

/// A termination the kernel is slow to answer holds back none of the next.
#[tokio::test]
async fn the_open_attempts_are_terminated_several_at_once() {
    let proxy = RecordingProxy::start().await;
    let files = provatia_service_testing::content::files();
    let published = Published::through(proxy.url().as_str(), &files, 3).await;
    for (entry, _) in &published.codes {
        published.started(*entry).await;
    }
    let held = proxy.hold("/termination");

    let others_completed = async {
        held.arrived().await;
        within(Duration::from_secs(30), || async {
            let states = published.attempts(None).await;
            let completed = |state: &&AttemptState| **state == AttemptState::Completed;
            states.iter().filter(completed).count() == 2
        })
        .await;
        held.release();
    };
    let (closed, ()) = tokio::join!(published.close(), others_completed);

    assert_eq!(closed.status(), StatusCode::OK);
    assert_eq!(published.attempts(None).await, [AttemptState::Completed; 3]);
}

/// platform/entries#Moved into an examination being closed
#[tokio::test]
async fn a_candidate_who_writes_is_not_moved_into_an_examination_whose_close_failed_half_way() {
    let proxy = RecordingProxy::start().await;
    let files = timed_package(1..=1, 3_000);
    let mut published = Published::through(proxy.url().as_str(), &files, 1).await;
    published.started(published.entry()).await;
    let (instance, session) = (&published.instance, &published.session);
    let other = examination_with_entries(instance, session, (&files, 1), &open_window()).await;
    publish(instance, session, &other)
        .await
        .json_with(StatusCode::OK);
    published.codes = access_codes(instance, session, &other).await;
    let closing = std::mem::replace(&mut published.examination, other);
    published.started(published.entry()).await;
    let entry = published.entry().to_string();
    let (instance, session) = (&published.instance, &published.session);
    let path = format!("/v1/examinations/{closing}");
    proxy.stop_after("/close", 1);
    let failed = instance.post(&format!("{path}/close"), session, None).await;
    assert_eq!(failed.status(), StatusCode::SERVICE_UNAVAILABLE);
    proxy.restart();

    let refused = move_entry(&published, session, (&entry, &closing), "Ill").await;

    let refused = refused.json_with(StatusCode::CONFLICT);
    assert_eq!(refused["code"], "examination_closed");
    settle_now(&published).await;
    let kept = published.entries().await;
    assert_eq!(kept[0]["attempt_open"], true, "{kept:?}");
    let closed = instance.read(&path, session).await;
    assert_eq!(
        (&closed["state"], &closed["entries"]),
        (&json!("closed"), &json!(1))
    );
}

/// platform/entries#List given to an examination being closed
/// platform/entries#Closed as the rooms change
/// platform/entries#Moved out of an examination being closed
#[tokio::test]
async fn an_examination_being_closed_takes_no_list_and_no_room_and_lets_its_candidate_go() {
    let proxy = RecordingProxy::start().await;
    let files = timed_package(1..=1, 3_000);
    let published = Published::through(proxy.url().as_str(), &files, 2).await;
    let (entry, apart) = (published.codes[0].0, published.codes[1].0);
    published.started(entry).await;
    let make_up = make_up(&published).await;
    let (instance, session) = (&published.instance, &published.session);
    let kartini = json!({ "name": "Kartini", "reference": "P009" });
    let wati = json!({ "name": "Wati", "reference": "P010" });
    let wati = instance.post("/v1/candidate-records", session, &wati).await;
    let wati = wati.json_with(StatusCode::CREATED)["id"].clone();
    let path = format!("/v1/examinations/{}", published.examination);
    let of_apart = format!("{path}/entries/{apart}");
    let terminated = proxy.hold_change("/termination");

    let (closed, (refused, moved)) = tokio::join!(published.close(), async {
        terminated.arrived().await;
        let list = json!({ "candidates": [kartini] });
        let added = json!({ "candidate_records": [wati] });
        let rooms = json!({ "from": null, "to": [{ "room": "Lab 3", "entries": 1 }] });
        let refused = [
            instance
                .post(&format!("{path}/entries/import"), session, &list)
                .await,
            instance
                .post(&format!("{path}/entries"), session, &added)
                .await,
            instance.change_rooms(&path, session, &rooms).await,
            instance
                .patch(&of_apart, session, &json!({ "room": "Lab 3" }))
                .await,
        ];
        let entry = entry.to_string();
        let moved = move_entry(&published, session, (&entry, &make_up), "Ill").await;
        terminated.release();
        (refused, moved)
    });

    assert_eq!(closed.json_with(StatusCode::OK)["state"], "closed");
    let refused = refused.map(|refused| refused.json_with(StatusCode::CONFLICT)["code"].clone());
    assert_eq!(refused, ["examination_closed"; 4]);
    assert_eq!(moved.json_with(StatusCode::OK)["added"]["state"], "absent");
    let held = published.entries().await;
    let held: Vec<_> = (held.iter())
        .map(|entry| (&entry["state"], &entry["room"]))
        .collect();
    let none = &Value::Null;
    assert_eq!(
        held,
        [(&json!("withdrawn"), none), (&json!("absent"), none)]
    );
    let found = instance
        .read("/v1/candidate-records?reference=P009", session)
        .await;
    assert_eq!(found["data"], json!([]), "the list registers nobody");
}
