//! The deletion of a closed examination: with its entries here and its
//! delivery and results in the kernel, by an administrator alone, leaving
//! its audit records, and settled by the queue when its answer was lost.

use provatia_kernel_client::{AttemptId, AttemptState, ProblemCode, RequestError};
use provatia_kernel_testing::recording::RecordingProxy;
use provatia_platform::access::Role;
use provatia_platform::examinations::deletion;
use reqwest::header::IF_MATCH;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::instance::{Answer, SendChecked, wait_for_locks};
use crate::rescoring::Rescored;
use crate::support::Published;

/// An administrator's staff session in the organisation of `published`.
async fn administrator(published: &Published) -> String {
    published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await
}

/// The answer to the deletion of the examination of `published` with
/// `session`.
async fn delete(published: &Published, session: &str) -> Answer {
    published
        .instance
        .delete(
            &format!("/v1/examinations/{}", published.examination),
            session,
        )
        .await
}

/// Admits every entry of `published`, whose candidates start their
/// attempts, and closes its examination, which completes them; returns the
/// attempts.
pub(crate) async fn admitted_and_closed(published: &Published) -> Vec<AttemptId> {
    for (entry, _) in &published.codes {
        published.started(*entry).await;
    }
    published
        .instance
        .post(
            &format!("/v1/examinations/{}/close", published.examination),
            &published.session,
            None,
        )
        .await
        .json_with(StatusCode::OK);
    let attempts: Vec<String> = sqlx::query_scalar("SELECT attempt_id FROM entry_attempts")
        .fetch_all(&published.instance.database.pool)
        .await
        .expect("the attempts");
    attempts.into_iter().map(AttemptId::from).collect()
}

/// The code the kernel refuses a request with.
pub(crate) fn refused<T: std::fmt::Debug>(answer: Result<T, RequestError>) -> ProblemCode {
    match answer {
        Err(RequestError::Problem(problem)) => problem.code,
        other => panic!("the kernel refuses the request, not {other:?}"),
    }
}

/// The rows the assessment platform holds of examinations, entries, entry
/// tokens, attempts, and requests to the kernel.
async fn rows(published: &Published) -> i64 {
    sqlx::query_scalar(
        "SELECT (SELECT count(*) FROM examinations) + (SELECT count(*) FROM entries)
              + (SELECT count(*) FROM entry_tokens) + (SELECT count(*) FROM entry_attempts)
              + (SELECT count(*) FROM kernel_requests)",
    )
    .fetch_one(&published.instance.database.pool)
    .await
    .expect("the rows")
}

/// The actor of each audit record of a deletion, and the events of one.
async fn recorded(published: &Published) -> (Vec<String>, i64) {
    let pool = &published.instance.database.pool;
    let audited = sqlx::query_scalar(
        "SELECT actor FROM audit_records WHERE action = 'examination.delete' AND resource = $1",
    )
    .bind(&published.examination)
    .fetch_all(pool)
    .await
    .expect("the audit records");
    let events =
        sqlx::query_scalar("SELECT count(*) FROM events WHERE type = 'examination.deleted'")
            .fetch_one(pool)
            .await
            .expect("the events");
    (audited, events)
}

/// Settles the deletions left unsettled, as the queue does, once each was
/// asked for long enough ago, which no test may wait for.
async fn settle(published: &Published) {
    let pool = &published.instance.database.pool;
    sqlx::query("UPDATE kernel_requests SET due_at = due_at - interval '5 minutes'")
        .execute(pool)
        .await
        .expect("the deletions asked for earlier");
    deletion::delete_due(&published.tenant().await)
        .await
        .expect("the deletions are settled");
}

/// platform/examinations#Closed examination
/// platform/examinations#Closed examination and an invigilator
/// platform/audit#Deleted examination
/// platform/candidates#Examination deleted at a request
#[tokio::test]
async fn an_administrator_deletes_a_closed_examination_and_its_results_and_the_trail_stays() {
    let published = Published::with_entries(30).await;
    let attempts = admitted_and_closed(&published).await;
    assert_eq!(attempts.len(), 30);
    published
        .kernel
        .get_result(&attempts[0])
        .await
        .expect("the attempt has a result");
    let administrator = administrator(&published).await;
    published.completed(30).await;
    let records: Vec<Value> = published.entries().await;
    let released = published.release(&administrator, None).await;
    assert_eq!(
        released.json::<Value>()["released"]
            .as_array()
            .map(Vec::len),
        Some(30)
    );

    let by_invigilator = delete(&published, &published.session).await;
    let deleted = delete(&published, &administrator).await;

    assert_eq!(by_invigilator.status(), StatusCode::FORBIDDEN);
    let problem: Value = by_invigilator.json();
    assert_eq!(problem["code"], "missing_scope");
    assert!(
        problem["detail"]
            .as_str()
            .is_some_and(|detail| detail.contains("records:delete")),
        "{problem}"
    );
    assert_eq!(deleted.status(), StatusCode::NO_CONTENT);
    for path in ["", "/entries"] {
        let gone = published
            .instance
            .get(
                &format!("/v1/examinations/{}{path}", published.examination),
                &administrator,
            )
            .await;
        assert_eq!(gone.status(), StatusCode::NOT_FOUND, "{path}");
    }
    assert_eq!(rows(&published).await, 0);
    assert_eq!(
        refused(published.kernel.get_delivery(&published.delivery).await),
        ProblemCode::NotFound
    );
    for attempt in &attempts {
        assert_eq!(
            refused(published.kernel.get_result(attempt).await),
            ProblemCode::NotFound
        );
    }
    let candidate = records[0]["candidate_record"].as_str().expect("a record");
    let path = format!("/v1/candidate-records/{candidate}");
    let kept = published.instance.read(&path, &administrator).await;
    assert_eq!(kept["id"], candidate, "the candidate record stays");
    let trail = published
        .instance
        .read("/v1/audit-records", &administrator)
        .await;
    let count = |action: &str| {
        trail["data"]
            .as_array()
            .expect("the audit records")
            .iter()
            .filter(|record| record["action"] == action)
            .count()
    };
    assert_eq!(
        [
            count("examination.publish"),
            count("entry.admit"),
            count("results.release"),
            count("examination.delete"),
        ],
        [1, 30, 1, 1]
    );
    assert_eq!(
        delete(&published, &administrator).await.status(),
        StatusCode::NOT_FOUND
    );
}

/// platform/examinations#Closed examination changed as it is deleted
#[tokio::test]
async fn a_closed_examination_changed_once_its_results_are_deleted_is_deleted_with_them() {
    let proxy = RecordingProxy::start().await;
    let files = provatia_service_testing::content::files();
    let published = Published::through(proxy.url().as_str(), &files, 1).await;
    admitted_and_closed(&published).await;
    let administrator = administrator(&published).await;
    let instance = &published.instance;
    let path = format!("/v1/examinations/{}", published.examination);
    let read = instance.tag_of(&path, &administrator).await.expect("a tag");
    let answered = proxy.hold_answer(published.delivery.as_str());
    let deletion = instance
        .with_session(Method::DELETE, &path, &administrator)
        .header(IF_MATCH, read);
    let (deleted, ()) = tokio::join!(deletion.send_checked(), async {
        answered.arrived().await;
        let change = json!({ "title": "Planets 2" });
        let changed = published.change(&change).await;
        assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
        answered.release();
    });

    assert_eq!(deleted.status(), StatusCode::NO_CONTENT);
    assert_eq!(rows(&published).await, 0);
    assert_eq!(
        recorded(&published).await,
        (vec!["staff_member".to_owned()], 1)
    );
}

/// platform/examinations#Release overtaken by a deletion
#[tokio::test]
async fn a_release_that_a_deletion_overtakes_is_told_that_the_examination_is_gone() {
    let proxy = RecordingProxy::start().await;
    let files = provatia_service_testing::content::files();
    let published = Published::through(proxy.url().as_str(), &files, 1).await;
    admitted_and_closed(&published).await;
    let administrator = administrator(&published).await;
    let asked = proxy.hold_change(published.delivery.as_str());

    let (released, deleted) = tokio::join!(published.release(&administrator, None), async {
        asked.arrived().await;
        let deleted = delete(&published, &administrator).await;
        asked.release();
        deleted
    });

    assert_eq!(deleted.status(), StatusCode::NO_CONTENT);
    assert_eq!(
        released.json_with(StatusCode::NOT_FOUND)["code"],
        "not_found"
    );
}

/// One asked for before its examination is gone, and one that waits until it
/// is. What was rescored before is read meanwhile.
///
/// platform/examinations#Rescoring overtaken by a deletion
#[tokio::test]
async fn a_rescoring_that_a_deletion_overtakes_is_told_that_the_examination_is_gone() {
    let proxy = RecordingProxy::start().await;
    let files = provatia_service_testing::content::files();
    let published = Published::through(proxy.url().as_str(), &files, 2).await;
    let rescored = Rescored::of(published).await;
    rescored.correct_in_the_kernel().await;
    let corrected = rescored
        .version_with("ChoiceB</qti-value>", "ChoiceC</qti-value>")
        .await;
    let Rescored {
        published,
        administrator,
    } = &rescored;
    let answered = proxy.hold_answer(published.delivery.as_str());
    let pool = &published.instance.database.pool;

    let (deleted, ()) = tokio::join!(delete(published, administrator), async {
        answered.arrived().await;
        let refused = rescored.rescore(&corrected, "in-the-middle").await;
        assert_eq!(
            refused.json_with(StatusCode::NOT_FOUND)["code"],
            "not_found"
        );
        assert_eq!(rescored.examination().await["state"], "closed");
        let mut gone = pool.begin().await.expect("a transaction");
        sqlx::query("DELETE FROM examinations")
            .execute(&mut *gone)
            .await
            .expect("the examination deleted");
        let (refused, ()) = tokio::join!(rescored.rescore(&corrected, "at-the-end"), async {
            wait_for_locks(pool, 1).await;
            gone.commit().await.expect("the deletion commits");
        });
        assert_eq!(
            refused.json_with(StatusCode::NOT_FOUND)["code"],
            "not_found"
        );
        answered.release();
    });

    assert_eq!(deleted.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_deletion_repeated_after_a_failed_commit_is_made_once() {
    let published = Published::with_entries(1).await;
    admitted_and_closed(&published).await;
    let administrator = administrator(&published).await;
    let database = &published.instance.database;
    database.fail_commits_writing("examination_deletions").await;
    let failed = delete(&published, &administrator).await;
    database
        .allow_commits_writing("examination_deletions")
        .await;
    assert_eq!(failed.status(), StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(recorded(&published).await, (Vec::new(), 0));

    let repeated = delete(&published, &administrator).await;

    assert_eq!(repeated.status(), StatusCode::NO_CONTENT);
    assert_eq!(rows(&published).await, 0);
    assert_eq!(
        recorded(&published).await,
        (vec!["staff_member".to_owned()], 1)
    );
}

#[tokio::test]
async fn a_deletion_that_is_not_repeated_is_recorded_once_the_delivery_is_gone() {
    let published = Published::with_entries(1).await;
    admitted_and_closed(&published).await;
    let administrator = administrator(&published).await;
    let database = &published.instance.database;
    database.fail_commits_writing("examination_deletions").await;
    let failed = delete(&published, &administrator).await;
    database
        .allow_commits_writing("examination_deletions")
        .await;
    assert_eq!(failed.status(), StatusCode::INTERNAL_SERVER_ERROR);
    assert_ne!(rows(&published).await, 0);

    settle(&published).await;

    assert_eq!(rows(&published).await, 0);
    assert_eq!(
        recorded(&published).await,
        (vec!["staff_member".to_owned()], 1)
    );
}

/// A deletion the kernel never received changed nothing, so the
/// examination stays.
#[tokio::test]
async fn a_deletion_the_kernel_did_not_carry_out_is_dropped() {
    let published = Published::with_entries(1).await;
    admitted_and_closed(&published).await;
    // A request lost on its way to the kernel, which no request can stage.
    sqlx::query(
        "INSERT INTO kernel_requests
           (organization_id, kernel_request_id, examination_id, asked, actor, actor_id, due_at)
         SELECT organization_id, gen_random_uuid(), examination_id, 'deletion', 'staff_member',
                gen_random_uuid(), now() + interval '2 minutes'
         FROM examinations",
    )
    .execute(&published.instance.database.pool)
    .await
    .expect("the deletion asked for");

    settle(&published).await;

    assert_eq!(published.read().await["state"], "closed");
    assert_eq!(published.attempts(None).await, [AttemptState::Completed]);
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM kernel_requests")
        .fetch_one(&published.instance.database.pool)
        .await
        .expect("the deletions");
    assert_eq!(left, 0);
}
