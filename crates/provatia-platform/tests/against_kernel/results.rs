//! Closing an examination on request, the results of a candidate record, and
//! results read while they change.

use std::time::Duration;

use provatia_kernel_client::{AttemptId, AttemptState, DeliveryState};
use provatia_platform::access::Role;
use provatia_platform::id::EntryId;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::instance::{SendChecked, wait_for_locks};
use crate::support::{Published, end, open_window, publish, read, send, taken_attempt, within};

/// The examination's state, as the database holds it.
async fn examination_state(published: &Published) -> String {
    sqlx::query_scalar("SELECT state FROM examinations")
        .fetch_one(&published.instance.database.pool)
        .await
        .expect("the examination")
}

/// Ends, with no item answered, the attempt of the one entry of
/// `examination`, after the candidate enters its access code and is
/// admitted.
async fn end_unanswered(published: &Published, examination: &str) {
    let (instance, session) = (&published.instance, &published.session);
    let codes = send(
        instance,
        session,
        (
            Method::GET,
            &format!("/v1/examinations/{examination}/access-codes"),
        ),
        None,
        StatusCode::OK,
    )
    .await;
    let code = &codes["data"][0];
    let entered = instance
        .request(Method::POST, "/v1/entry")
        .json(&json!({ "access_code": code["access_code"] }))
        .send_checked()
        .await;
    assert_eq!(entered.status(), StatusCode::CREATED);
    let entry_token = entered.json::<Value>()["entry_token"]
        .as_str()
        .expect("an entry token")
        .to_owned();
    let entry = code["entry"].as_str().expect("an entry");
    send(
        instance,
        session,
        (
            Method::POST,
            &format!("/v1/examinations/{examination}/entries/{entry}/admission"),
        ),
        None,
        StatusCode::OK,
    )
    .await;
    let (_, attempt) = taken_attempt(published, &entry_token).await;
    let attempt = attempt.as_str();
    published
        .kernel
        .terminate_attempt(&AttemptId::from(attempt.to_owned()), attempt)
        .await
        .expect("the attempt ends with a result");
}

/// platform/examinations#Closed on request
#[tokio::test]
async fn a_close_completes_the_attempts_in_progress_and_refuses_the_waiting_entry() {
    let published = Published::with_entries(3).await;
    let entries: Vec<EntryId> = published.codes.iter().map(|(entry, _)| *entry).collect();
    for entry in &entries[..2] {
        published.started(*entry).await;
    }
    published.enter(entries[2]).await;

    let closed = published.close().await;

    assert_eq!(closed.status(), StatusCode::OK);
    let closed: Value = closed.json();
    assert_eq!(closed["state"], "closed");
    assert_eq!(
        published.attempts(None).await,
        [AttemptState::Completed, AttemptState::Completed]
    );
    let delivery = published
        .kernel
        .get_delivery(&published.delivery)
        .await
        .expect("the delivery");
    assert_eq!(delivery.state, DeliveryState::Closed);
    let refused: String = sqlx::query_scalar("SELECT state FROM entries WHERE entry_id = $1")
        .bind(entries[2].uuid())
        .fetch_one(&published.instance.database.pool)
        .await
        .expect("the waiting entry");
    assert_eq!(refused, "absent");
}

/// platform/examinations#Publishing a closed examination
#[tokio::test]
async fn a_closed_examination_is_not_published_again() {
    let published = Published::with_entries(1).await;
    assert_eq!(published.close().await.status(), StatusCode::OK);

    let refused = publish(
        &published.instance,
        &published.session,
        &published.examination,
    )
    .await;

    assert_eq!(refused.status(), StatusCode::CONFLICT);
    let problem: Value = refused.json();
    assert_eq!(problem["code"], "examination_closed");
}

/// platform/audit#Failure while recording
#[tokio::test]
async fn a_close_repeated_after_a_failed_commit_closes_once() {
    let published = Published::with_entries(1).await;
    published.started(published.entry()).await;

    published
        .instance
        .database
        .fail_commits_writing("audit_records")
        .await;
    assert_eq!(
        published.close().await.status(),
        StatusCode::INTERNAL_SERVER_ERROR
    );
    assert_eq!(examination_state(&published).await, "published");
    published
        .instance
        .database
        .allow_commits_writing("audit_records")
        .await;
    let repeated = published.close().await;

    assert_eq!(repeated.status(), StatusCode::OK);
    assert_eq!(examination_state(&published).await, "closed");
    assert_eq!(published.attempts(None).await, [AttemptState::Completed]);
    let (records, events): (i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM audit_records WHERE action = 'examination.close'),
                (SELECT count(*) FROM events WHERE type = 'examination.closed')",
    )
    .fetch_one(&published.instance.database.pool)
    .await
    .expect("the records");
    assert_eq!((records, events), (1, 1));
}

/// platform/results#Candidate in two examinations
#[tokio::test]
async fn a_candidate_record_lists_its_attempts_in_each_examination() {
    let published = Published::with_entries(1).await;
    let record = published.entries().await[0]["candidate_record"].clone();
    let february = published
        .another_examination("Planets, February", &[&record])
        .await;
    let march = published
        .another_examination("Planets, March", &[&record])
        .await;
    for examination in [&february, &march] {
        let opened = publish(&published.instance, &published.session, examination).await;
        assert_eq!(opened.status(), StatusCode::OK);
    }
    for examination in [&published.examination, &february] {
        end_unanswered(&published, examination).await;
    }
    published.completed(2).await;
    let administrator = published
        .staff_session("ani@example.org", &[Role::Administrator])
        .await;
    let record = record.as_str().expect("an identifier");
    let path = format!("/v1/candidate-records/{record}/results");

    let listed = read(&published.instance, &administrator, &path).await;

    let results = listed["data"].as_array().expect("a page of results");
    let summary: Vec<Value> = results
        .iter()
        .map(|result| {
            let attempt = &result["attempts"][0];
            json!([
                result["examination"],
                result["examination_title"],
                result["reference"],
                result["attempts"].as_array().map(Vec::len),
                attempt["number"],
                attempt["status"],
                attempt["outcomes"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .find(|outcome| outcome["identifier"] == "SCORE")
                    .map(|outcome| &outcome["value"]),
            ])
        })
        .collect();
    let unanswered = json!({ "base": { "float": 0.0 } });
    let listed_as = |examination: &str, title: &str| {
        json!([examination, title, "2027-0001", 1, 1, "final", unanswered])
    };
    assert_eq!(
        summary,
        [
            listed_as(&published.examination, "Planets, January"),
            listed_as(&february, "Planets, February"),
        ],
        "the examination of no attempt is not listed"
    );
    let page = read(
        &published.instance,
        &administrator,
        &format!("{path}?limit=1"),
    )
    .await;
    assert_eq!(page["data"].as_array().map(Vec::len), Some(1));
    let next = page["next_cursor"].as_str().expect("another page follows");
    let rest = read(
        &published.instance,
        &administrator,
        &format!("{path}?limit=1&cursor={next}"),
    )
    .await;
    assert_eq!(rest["data"], json!([results[1]]));
}

/// An admission to a second attempt whose commit failed leaves an attempt
/// in the kernel that the entry was never admitted to, which the close
/// terminates: neither staff nor the candidate read it as theirs.
#[tokio::test]
async fn an_attempt_the_entry_was_not_admitted_to_is_no_result_of_it() {
    let published = Published::with_two_attempts().await;
    let changed = published
        .change(&json!({ "candidates_read": "score" }))
        .await;
    assert_eq!(changed.status(), StatusCode::OK);
    let entry = published.entry();
    let token = published.enter(entry).await;
    assert_eq!(published.admit(entry).await.status(), StatusCode::OK);
    let (candidate, attempt) = taken_attempt(&published, &token).await;
    end(&candidate, &attempt).await;
    published.completed(1).await;
    let second = published.enter(entry).await;
    assert_eq!(published.admit(entry).await.status(), StatusCode::OK);
    let database = &published.instance.database;
    database.fail_commits_writing("entry_attempts").await;
    let failed = published.start(&second).await;
    database.allow_commits_writing("entry_attempts").await;
    assert_eq!(failed.status(), StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(published.close().await.status(), StatusCode::OK);
    assert_eq!(published.attempts(None).await.len(), 2);
    let administrator = published
        .staff_session("ani@example.org", &[Role::Administrator])
        .await;

    let listed = read(
        &published.instance,
        &administrator,
        &format!("/v1/examinations/{}/results", published.examination),
    )
    .await;
    let released = published.release(&administrator, None).await;
    assert_eq!(released.status(), StatusCode::OK, "{}", released.text());
    let (_, token) = published.entered(entry).await;
    let read: Value = published
        .as_candidate(Method::GET, "/v1/entry/results", &token)
        .await
        .json();

    let attempts = listed["data"][0]["attempts"].as_array().expect("attempts");
    assert_eq!(attempts.len(), 1, "{attempts:?}");
    assert_eq!(attempts[0]["attempt"], attempt);
    let results = read["results"].as_array().expect("results");
    assert_eq!(results.len(), 1, "{results:?}");
    assert_eq!(results[0]["attempt"], attempt);
}

/// Staff read each attempt of an entry with its number, in the order the
/// candidate started them, and its times, and whether and when the results
/// were released, in the list, in the result of the attempt, which says by
/// whom as well, and in the export.
///
/// platform/results#Who released a result
#[tokio::test]
async fn two_attempts_are_numbered_in_their_order_and_their_release_is_told() {
    let published = Published::with_two_attempts().await;
    let entry = published.entry();
    let mut made = Vec::new();
    for _ in 0..2 {
        let token = published.enter(entry).await;
        assert_eq!(published.admit(entry).await.status(), StatusCode::OK);
        let (candidate, attempt) = taken_attempt(&published, &token).await;
        end(&candidate, &attempt).await;
        published.completed(1).await;
        made.push(attempt);
    }
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let administrator = published
        .staff_session("ani@example.org", &[Role::Administrator])
        .await;
    let results = format!("/v1/examinations/{}/results", published.examination);
    let read_as_administrator =
        async |path: &str| read(&published.instance, &administrator, path).await;
    let before = read_as_administrator(&results).await;
    assert!(before["data"][0].get("released_at").is_none(), "{before}");
    let of_attempt = format!("/v1/attempts/{}/result", made[1]);
    let unreleased = read_as_administrator(&of_attempt).await;
    assert!(unreleased.get("released_by").is_none(), "{unreleased}");

    let released = published.release(&administrator, None).await;

    assert_eq!(released.status(), StatusCode::OK);
    let listed = read_as_administrator(&results).await["data"][0].clone();
    let attempts = listed["attempts"].as_array().expect("the attempts");
    let numbered: Vec<(&Value, &Value)> = attempts
        .iter()
        .map(|attempt| (&attempt["number"], &attempt["attempt"]))
        .collect();
    assert_eq!(
        numbered,
        [(&json!(1), &json!(made[0])), (&json!(2), &json!(made[1]))]
    );
    let time = |value: &Value| {
        OffsetDateTime::parse(value.as_str().expect("a time"), &Rfc3339).expect("an RFC 3339 time")
    };
    let times: Vec<OffsetDateTime> = attempts
        .iter()
        .flat_map(|attempt| [&attempt["started_at"], &attempt["completed_at"]])
        .chain([&listed["released_at"]])
        .map(time)
        .collect();
    assert!(times.is_sorted(), "{times:?}");
    let another = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;
    let result = read(&published.instance, &another, &of_attempt).await;
    assert_eq!(result["released_at"], listed["released_at"]);
    let me = read_as_administrator("/v1/me").await;
    assert_eq!(result["released_by"], me["id"]);
    let exported = published
        .instance
        .with_session(Method::GET, &format!("{results}/export"), &administrator)
        .send_checked()
        .await;
    let released_at = listed["released_at"].as_str().expect("a time");
    let of_rows = exported.columns(["attempt", "released_at"]);
    assert_eq!(of_rows, [["1", released_at], ["2", released_at]]);
}

/// Each reading takes the candidate records after the entry and before who
/// released it and its rank: a lock on the records holds the reading there
/// until the release and the rank have committed.
///
/// platform/results#Release and rank during a reading
#[tokio::test]
async fn results_read_while_a_release_and_a_rank_commit_hold_neither() {
    let mut members = open_window();
    members["admitted_by"] = json!("automatic");
    members["rank"] = json!({ "outcomes": ["SCORE"], "shown_to_candidates": false });
    let files = provatia_service_testing::content::files();
    let published = Published::by_administrator((&files, 1), &members).await;
    let entry_token = published.enter(published.entry()).await;
    let (session, attempt) = taken_attempt(&published, &entry_token).await;
    end(&session, &attempt).await;
    let pool = &published.instance.database.pool;
    within(Duration::from_secs(30), || async {
        let ranked: i64 = sqlx::query_scalar("SELECT count(*) FROM entry_ranks")
            .fetch_one(pool)
            .await
            .expect("the ranks");
        ranked == 1
    })
    .await;
    let read = async |path: &str| {
        let answer = published
            .instance
            .with_session(Method::GET, path, &published.session)
            .send_checked()
            .await;
        assert_eq!(answer.status(), StatusCode::OK, "{}", answer.text());
        answer.text().to_owned()
    };

    let results = format!("/v1/examinations/{}/results", published.examination);
    let export = format!("{results}/export");
    let mut mixed = Vec::new();
    for path in [format!("/v1/attempts/{attempt}/result"), results, export] {
        let before = read(&path).await;
        let mut change = pool.begin().await.expect("a transaction");
        sqlx::query("LOCK TABLE candidate_records IN ACCESS EXCLUSIVE MODE")
            .execute(&mut *change)
            .await
            .expect("the candidate records are locked");

        let (during, ()) = tokio::join!(read(&path), async {
            wait_for_locks(pool, 1).await;
            for statement in [
                "UPDATE entries SET released_at = now(), released_by = 'staff_member',
                                    released_by_id = gen_random_uuid()",
                "UPDATE entry_ranks SET rank = rank + 1",
            ] {
                sqlx::query(statement)
                    .execute(&mut *change)
                    .await
                    .expect("the release and the rank");
            }
            change.commit().await.expect("the change commits");
        });

        assert_ne!(read(&path).await, before, "{path}");
        if during != before {
            mixed.push((path, before, during));
        }
    }
    assert!(mixed.is_empty(), "{mixed:#?}");
}
