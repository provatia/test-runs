//! The deletion of a closed examination: with its entries here and its
//! delivery and results in the kernel, by an administrator alone, leaving
//! its audit records, and settled by the queue when its answer was lost.

use provatia_kernel_client::{AttemptId, AttemptState, KernelUrl, ProblemCode, RequestError};
use provatia_platform::access::Role;
use provatia_platform::examinations::deletion;
use provatia_platform::kernel::Kernel;
use reqwest::{Method, StatusCode};
use serde_json::Value;
use time::OffsetDateTime;

use crate::instance::{Answer, SendChecked, sealing_key};
use crate::support::{Published, read, send};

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
        .with_session(
            Method::DELETE,
            &format!("/v1/examinations/{}", published.examination),
            session,
        )
        .send_checked()
        .await
}

/// Admits every entry of `published`, whose candidates start their
/// attempts, and closes its examination, which completes them; returns the
/// attempts.
pub(crate) async fn admitted_and_closed(published: &Published) -> Vec<AttemptId> {
    for (entry, _) in &published.codes {
        published.started(*entry).await;
    }
    send(
        &published.instance,
        &published.session,
        (
            Method::POST,
            &format!("/v1/examinations/{}/close", published.examination),
        ),
        None,
        StatusCode::OK,
    )
    .await;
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
    sqlx::query("UPDATE kernel_requests SET asked_at = asked_at - interval '5 minutes'")
        .execute(pool)
        .await
        .expect("the deletions asked for earlier");
    let kernel =
        Kernel::new(KernelUrl::new(provatia_kernel_testing::kernel_url()).expect("a kernel URL"));
    deletion::delete_due(
        pool,
        &kernel,
        &sealing_key(),
        published.organization().await,
    )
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
            .with_session(
                Method::GET,
                &format!("/v1/examinations/{}{path}", published.examination),
                &administrator,
            )
            .send_checked()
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
    let kept = read(&published.instance, &administrator, &path).await;
    assert_eq!(kept["id"], candidate, "the candidate record stays");
    let trail = read(&published.instance, &administrator, "/v1/audit-records").await;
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

#[tokio::test]
async fn a_deletion_repeated_after_a_failed_commit_is_made_once() {
    let published = Published::with_entries(1).await;
    admitted_and_closed(&published).await;
    let administrator = administrator(&published).await;
    let database = &published.instance.database;
    database.fail_commits_writing("examinations").await;
    let failed = delete(&published, &administrator).await;
    database.allow_commits_writing("examinations").await;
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
    database.fail_commits_writing("examinations").await;
    let failed = delete(&published, &administrator).await;
    database.allow_commits_writing("examinations").await;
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
           (organization_id, kernel_request_id, examination_id, asked, actor, actor_id, asked_at)
         SELECT organization_id, gen_random_uuid(), examination_id, 'deletion', 'staff_member',
                gen_random_uuid(), $1
         FROM examinations",
    )
    .bind(OffsetDateTime::now_utc())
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
