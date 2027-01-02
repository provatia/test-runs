//! Transactions that change the same entry, its attempts, its reports, or
//! its examination at once: each takes its locks in one order, so that one
//! waits for the other, and the database ends neither as a deadlock.

use std::time::Duration;

use provatia_kernel_testing::recording::RecordingProxy;
use provatia_platform::access::Role;
use provatia_platform::database::organization_transaction;
use provatia_platform::examinations::closing;
use provatia_platform::id::ExaminationId;
use provatia_platform::score_reports::{self, keys};
use provatia_service::transactions::Transaction;
use provatia_service_testing::{content, database_now};
use reqwest::StatusCode;
use serde_json::{Value, json};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::cohort_scores::standardised;
use crate::instance::{Answer, sealing_key, wait_for_locks};
use crate::release_at_completion::started;
use crate::rescoring::{rescored_events, wrong_by_the_key};
use crate::score_reports::{issued, taken_and_ended, with_reports};
use crate::support::{
    Published, end, essay_package, essays_written, hold_next_page, open_window, within,
};

/// How long the queue's work may take: twice the time between its looks.
const QUEUE_DEADLINE: Duration = Duration::from_secs(30);

/// A transaction of the organisation of `published` that gives up on a lock
/// before the database looks for a deadlock, after a second, and ends the
/// other.
async fn impatient(published: &Published) -> Transaction {
    let pool = &published.instance.database.pool;
    let mut transaction = organization_transaction(pool, published.organization().await)
        .await
        .expect("a transaction");
    sqlx::query("SET LOCAL lock_timeout = '250ms'")
        .execute(&mut *transaction)
        .await
        .expect("the setting");
    transaction
}

/// Runs `statement` in `transaction`.
async fn run(transaction: &mut Transaction, statement: &'static str) {
    sqlx::query(statement)
        .execute(&mut **transaction)
        .await
        .expect(statement);
}

/// The planets examination of one entry, which reaches the kernel through
/// `proxy`.
async fn planets(proxy: &RecordingProxy) -> Published {
    Published::through(proxy.url().as_str(), &content::files(), 1).await
}

/// The follower learns at once of a completion and of the close, which the
/// request that closed the examination records.
#[tokio::test]
async fn a_close_is_recorded_as_the_follower_applies_it_with_a_completion() {
    let proxy = RecordingProxy::start().await;
    let published = planets(&proxy).await;
    let (_, token, attempt) = started(&published, 0).await;
    let page = hold_next_page(&proxy).await;
    // Ends the read that waits, so that the next holds both events.
    let of_no_entry = crate::following::attempt_of_no_entry(&published).await;
    published
        .kernel
        .terminate_attempt(&of_no_entry, "ended")
        .await
        .expect("the attempt ends");
    page.arrived().await;
    end(&token, &attempt).await;
    published
        .kernel
        .close_delivery(&published.delivery, "close")
        .await
        .expect("the delivery is closed");
    let mut closing = impatient(&published).await;
    run(&mut closing, "SELECT FROM examinations FOR NO KEY UPDATE").await;

    page.release();
    wait_for_locks(&published.instance.database.pool, 1).await;
    let examination: ExaminationId = published.examination.parse().expect("an identifier");
    let organization = published.organization().await;
    let closed = closing::record(&mut closing, organization, examination).await;

    assert!(closed.expect("the close is recorded").is_some());
    closing.commit().await.expect("the close commits");
    published.completed(1).await;
}

/// Another access code replaces the entry token as the start of its attempt is
/// recorded.
#[tokio::test]
async fn a_start_is_recorded_as_its_entry_token_is_replaced() {
    let proxy = RecordingProxy::start().await;
    let published = planets(&proxy).await;
    let entry_token = published.enter(published.entry()).await;
    let admitted = published.admit(published.entry()).await;
    assert_eq!(admitted.status(), StatusCode::OK, "{}", admitted.text());
    let answer = proxy.hold_answer("/attempts");

    let (started, ()) = tokio::join!(published.start(&entry_token), async {
        answer.arrived().await;
        let mut replacing = impatient(&published).await;
        run(&mut replacing, "SELECT FROM entries FOR UPDATE").await;
        answer.release();
        wait_for_locks(&published.instance.database.pool, 1).await;
        run(&mut replacing, "SELECT FROM entry_tokens FOR UPDATE").await;
        replacing.commit().await.expect("the replacement commits");
    });

    assert_eq!(started.status(), StatusCode::OK, "{}", started.text());
}

/// A request that holds an entry makes the cohort scores due as the
/// examination is closed, which refuses the entry.
#[tokio::test]
async fn an_examination_is_closed_as_an_entry_changes_its_cohort_scores() {
    let published = Published::by_administrator((&content::files(), 1), &open_window()).await;
    published.enter(published.entry()).await;
    let pool = &published.instance.database.pool;
    sqlx::query("UPDATE examinations SET cohort_scores = $1")
        .bind(json!([standardised(500.0)]))
        .execute(pool)
        .await
        .expect("the cohort scores");
    let mut changing = impatient(&published).await;
    run(&mut changing, "SELECT FROM entries FOR UPDATE").await;

    let (closed, ()) = tokio::join!(published.close(), async {
        wait_for_locks(pool, 1).await;
        run(
            &mut changing,
            "INSERT INTO cohort_computations (organization_id, examination_id)
             SELECT organization_id, examination_id FROM examinations",
        )
        .await;
        changing.rollback().await.expect("the change is withdrawn");
    });

    assert_eq!(closed.status(), StatusCode::OK, "{}", closed.text());
}

/// The candidate ends the attempt as a staff member moves the entry, which
/// completes it.
#[tokio::test]
async fn an_attempt_ends_as_its_entry_is_moved() {
    let proxy = RecordingProxy::start().await;
    let published = planets(&proxy).await;
    let (_, token, attempt) = started(&published, 0).await;
    let mut moving = impatient(&published).await;
    run(&mut moving, "SELECT FROM entries FOR UPDATE").await;

    end(&token, &attempt).await;
    wait_for_locks(&published.instance.database.pool, 1).await;
    run(
        &mut moving,
        "UPDATE entry_attempts SET completed_at = now()",
    )
    .await;

    moving.commit().await.expect("the move commits");
}

/// A staff member suspends an attempt while another change holds its entry.
/// The last one asked for decides who resumes it, so that the one let in last
/// is the last, though its transaction may have begun first.
#[tokio::test]
async fn a_suspension_is_asked_for_after_the_change_it_waited_for() {
    let proxy = RecordingProxy::start().await;
    let published = planets(&proxy).await;
    started(&published, 0).await;
    let pool = &published.instance.database.pool;
    let mut other = impatient(&published).await;
    run(&mut other, "SELECT FROM entries FOR NO KEY UPDATE").await;
    let suspension = format!("entries/{}/suspension", published.entry());

    let (suspended, let_in_at) = tokio::join!(published.act(&suspension), async {
        wait_for_locks(pool, 1).await;
        let let_in_at = database_now(pool).await;
        other.commit().await.expect("the other change commits");
        let_in_at
    });

    assert_eq!(suspended.status(), StatusCode::OK, "{}", suspended.text());
    let asked_at: OffsetDateTime = sqlx::query_scalar("SELECT asked_at FROM interventions")
        .fetch_one(pool)
        .await
        .expect("the suspension");
    assert!(asked_at > let_in_at, "{asked_at} is before {let_in_at}");
}

/// Two candidates of a closed examination keep a result after all at once,
/// each of which releases it, and so changes the examination.
#[tokio::test]
async fn a_result_is_kept_after_all_as_another_of_its_examination_is() {
    let kernel_url = provatia_kernel_testing::kernel_url();
    let (rescored, entry_token, attempt) = wrong_by_the_key(kernel_url.as_str()).await;
    let published = &rescored.published;
    published.final_results(1).await;
    let cancelled = published.choose(&entry_token, &attempt, "cancelled").await;
    assert_eq!(cancelled.status(), StatusCode::OK, "{}", cancelled.text());
    assert_eq!(published.close().await.status(), StatusCode::OK);
    rescored.correct_in_the_kernel().await;
    within(QUEUE_DEADLINE, async || {
        !rescored_events(published).await.is_empty()
    })
    .await;
    let (_, entry_token) = published.entered(published.codes[0].0).await;
    let mut other = impatient(published).await;
    run(&mut other, "SELECT FROM examinations FOR SHARE").await;

    let (kept, ()) = tokio::join!(published.choose(&entry_token, &attempt, "kept"), async {
        wait_for_locks(&published.instance.database.pool, 1).await;
        run(
            &mut other,
            "UPDATE examinations SET last_released_at = now()",
        )
        .await;
        other.commit().await.expect("the other is kept");
    });

    assert_eq!(kept.status(), StatusCode::OK, "{}", kept.text());
}

/// The candidate keeps the result of an earlier attempt as a staff member
/// moves the entry, which queues the check of its reports.
#[tokio::test]
async fn a_result_is_kept_as_its_entry_is_moved() {
    let mut members = with_reports();
    members["admitted_by"] = json!("invigilator");
    members["candidates_may_cancel"] = json!(true);
    let published = Published::by_administrator((&content::files(), 1), &members).await;
    let (entry_token, token, attempt) = started(&published, 0).await;
    end(&token, &attempt).await;
    published.completed(1).await;
    let mut moving = impatient(&published).await;
    run(&mut moving, "SELECT FROM entries FOR UPDATE").await;

    let (kept, ()) = tokio::join!(published.choose(&entry_token, &attempt, "kept"), async {
        wait_for_locks(&published.instance.database.pool, 1).await;
        score_reports::queue(&mut moving, &[published.entry()])
            .await
            .expect("the check is queued");
        moving.commit().await.expect("the move commits");
    });

    assert_eq!(kept.status(), StatusCode::OK, "{}", kept.text());
}

/// The path of the only candidate record of `published`.
async fn record_path(published: &Published) -> String {
    let record = published.entries().await[0]["candidate_record"].clone();
    format!(
        "/v1/candidate-records/{}",
        record.as_str().expect("an identifier")
    )
}

/// Corrects the name of the only candidate of `published`, which has the
/// queue replace the report.
async fn rename(published: &Published) {
    let path = record_path(published).await;
    let renamed = published
        .instance
        .patch(
            &path,
            &published.session,
            &json!({ "name": "Budi Santoso" }),
        )
        .await;
    assert_eq!(renamed.status(), StatusCode::OK, "{}", renamed.text());
}

/// Returns once the queue, which looks for work every 15 seconds, waits for a
/// lock in replacing the report of `published`.
async fn replacing(published: &Published) {
    within(QUEUE_DEADLINE, async || {
        sqlx::query_scalar(
            "SELECT EXISTS (SELECT FROM pg_stat_activity
                            WHERE datname = current_database() AND wait_event_type = 'Lock')",
        )
        .fetch_one(&published.instance.database.pool)
        .await
        .expect("the activity is read")
    })
    .await;
}

/// Returns once the queue has checked every report it was to, without a
/// failure.
async fn reports_checked(published: &Published) {
    within(QUEUE_DEADLINE, async || {
        let (due, failures): (i64, i64) = sqlx::query_as(
            "SELECT (SELECT count(*) FROM due_reports),
                    (SELECT coalesce(sum(failures), 0) FROM queued_work WHERE kind = 'reports')",
        )
        .fetch_one(&published.instance.database.pool)
        .await
        .expect("the queue");
        assert_eq!(failures, 0, "the queue's work failed");
        due == 0
    })
    .await;
}

/// The answer to the erasure of the only candidate of `published`, for an
/// administrator.
async fn erase(published: &Published, administrator: &str) -> Answer {
    published
        .instance
        .delete(&record_path(published).await, administrator)
        .await
}

/// A candidate is erased as a staff member moves their entry, which enters
/// the candidate record in another examination.
#[tokio::test]
async fn a_candidate_is_erased_as_their_entry_is_moved() {
    let published = Published::by_administrator((&content::files(), 1), &open_window()).await;
    let mut moving = impatient(&published).await;
    run(&mut moving, "SELECT FROM entries FOR UPDATE").await;

    let (erased, ()) = tokio::join!(erase(&published, &published.session), async {
        wait_for_locks(&published.instance.database.pool, 1).await;
        run(&mut moving, "SELECT FROM candidate_records FOR KEY SHARE").await;
        moving.commit().await.expect("the move commits");
    });

    assert_eq!(erased.status(), StatusCode::ACCEPTED, "{}", erased.text());
}

/// A candidate is erased as a list of the examination's candidates gives their
/// entry a room.
#[tokio::test]
async fn a_list_names_a_candidate_as_they_are_erased() {
    let published = Published::by_administrator((&content::files(), 1), &open_window()).await;
    let reference = published.entries().await[0]["reference"].clone();
    let list = json!({ "candidates": [{ "reference": reference, "room": "Lab 1" }] });
    let path = format!("/v1/examinations/{}/entries/import", published.examination);
    let mut erasing = impatient(&published).await;
    run(&mut erasing, "SELECT FROM entries FOR UPDATE").await;

    let import = published.instance.post(&path, &published.session, &list);
    let (listed, ()) = tokio::join!(import, async {
        wait_for_locks(&published.instance.database.pool, 1).await;
        run(&mut erasing, "SELECT FROM candidate_records FOR UPDATE").await;
        erasing.commit().await.expect("the erasure commits");
    });

    assert_eq!(listed.status(), StatusCode::OK, "{}", listed.text());
}

/// The examination of one written essay, which one marker marks, with cohort
/// scores, whose computation a close, an erasure, and a mark make due.
async fn essay_of_a_cohort() -> Published {
    let published = essays_written(1, &essay_package(), &json!({ "markers": 1 })).await;
    sqlx::query("UPDATE examinations SET cohort_scores = $1")
        .bind(json!([standardised(500.0)]))
        .execute(&published.instance.database.pool)
        .await
        .expect("the cohort scores");
    published
}

/// A candidate whose essay awaits its mark is erased as the examination is
/// closed, which ends the admission of its entries.
#[tokio::test]
async fn a_candidate_is_erased_as_their_examination_is_closed() {
    let published = essay_of_a_cohort().await;
    let administrator = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;
    let mut closing = impatient(&published).await;
    run(&mut closing, "SELECT FROM examinations FOR NO KEY UPDATE").await;

    let (erased, ()) = tokio::join!(erase(&published, &administrator), async {
        wait_for_locks(&published.instance.database.pool, 1).await;
        run(&mut closing, "SELECT FROM entries FOR UPDATE").await;
        closing.commit().await.expect("the close commits");
    });

    assert_eq!(erased.status(), StatusCode::ACCEPTED, "{}", erased.text());
}

/// An essay is marked as an erasure, which locks its entry, reaches it.
#[tokio::test]
async fn an_essay_is_marked_as_an_erasure_reaches_it() {
    let published = essay_of_a_cohort().await;
    let marker = published
        .staff_session("ani@example.org", &[Role::Marker])
        .await;
    let taken: Value = published.take(&marker).await.json();
    let response = taken["id"].as_str().expect("an identifier");
    let mut erasing = impatient(&published).await;
    run(&mut erasing, "SELECT FROM entries FOR UPDATE").await;

    let values = json!({ "SCORE": 4 });
    let (answered, ()) = tokio::join!(published.mark(&marker, response, &values), async {
        wait_for_locks(&published.instance.database.pool, 1).await;
        run(&mut erasing, "SELECT FROM responses FOR UPDATE").await;
        erasing.rollback().await.expect("the erasure is withdrawn");
    });

    assert_eq!(
        answered.status(),
        StatusCode::CREATED,
        "{}",
        answered.text()
    );
}

/// A mark is changed as an erasure, which locks its examination, reaches it.
#[tokio::test]
async fn a_mark_is_changed_as_an_erasure_reaches_its_response() {
    let published = essay_of_a_cohort().await;
    let marker = published
        .staff_session("ani@example.org", &[Role::Marker])
        .await;
    let taken: Value = published.take(&marker).await.json();
    let response = taken["id"].as_str().expect("an identifier");
    let given = published
        .mark(&marker, response, &json!({ "SCORE": 4 }))
        .await;
    assert_eq!(given.status(), StatusCode::CREATED, "{}", given.text());
    let mut erasing = impatient(&published).await;
    run(&mut erasing, "SELECT FROM examinations FOR NO KEY UPDATE").await;

    let values = json!({ "SCORE": 5 });
    let (changed, ()) = tokio::join!(published.change_mark(&marker, response, &values), async {
        wait_for_locks(&published.instance.database.pool, 1).await;
        run(&mut erasing, "SELECT FROM entries FOR UPDATE").await;
        run(&mut erasing, "SELECT FROM responses FOR UPDATE").await;
        erasing.rollback().await.expect("the erasure is withdrawn");
    });

    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
}

/// The candidate is erased as the queue replaces their report.
#[tokio::test]
async fn a_candidate_is_erased_as_their_report_is_replaced() {
    let published = Published::by_administrator((&content::files(), 1), &with_reports()).await;
    taken_and_ended(&published, 0).await;
    issued(&published, &published.session, published.entry()).await;
    reports_checked(&published).await;
    rename(&published).await;
    let mut erasing = impatient(&published).await;
    run(&mut erasing, "SELECT FROM entries FOR UPDATE").await;

    replacing(&published).await;
    run(&mut erasing, "DELETE FROM candidate_records").await;
    erasing.commit().await.expect("the erasure commits");

    reports_checked(&published).await;
    let reports: i64 = sqlx::query_scalar("SELECT count(*) FROM score_reports")
        .fetch_one(&published.instance.database.pool)
        .await
        .expect("the reports");
    assert_eq!(reports, 0);
}

/// An operator revokes the key of a report as the queue withdraws it and
/// issues another.
///
/// platform/score-reports#Key revoked after a leak
#[tokio::test]
async fn a_key_is_revoked_as_a_report_it_signed_is_replaced() {
    let published = Published::by_administrator((&content::files(), 1), &with_reports()).await;
    taken_and_ended(&published, 0).await;
    issued(&published, &published.session, published.entry()).await;
    reports_checked(&published).await;
    let pool = &published.instance.database.pool;
    let organization = published.organization().await;
    let leaked: Uuid = sqlx::query_scalar("SELECT report_key_id FROM report_keys")
        .fetch_one(pool)
        .await
        .expect("the report key");
    sqlx::query("UPDATE report_keys SET created_at = created_at - interval '1 hour'")
        .execute(pool)
        .await
        .expect("the key is older");
    let mut rotating = impatient(&published).await;
    let rotated_at = database_now(pool).await - time::Duration::minutes(2);
    let newer = keys::insert(&mut rotating, &sealing_key(), organization, rotated_at)
        .await
        .expect("a report key");
    rotating.commit().await.expect("the rotation commits");
    // Holds both back, each once it has taken what it locks before the key
    // that signs.
    let mut holding = impatient(&published).await;
    sqlx::query("SELECT FROM report_keys WHERE report_key_id = $1 FOR UPDATE")
        .bind(newer.id)
        .execute(&mut *holding)
        .await
        .expect("the key is locked");

    rename(&published).await;
    replacing(&published).await;
    let sealing = sealing_key();
    let (revoked, ()) = tokio::join!(keys::revoke(pool, &sealing, organization, leaked), async {
        wait_for_locks(pool, 2).await;
        holding.commit().await.expect("the key is free");
    });

    revoked.expect("the key is revoked");
    reports_checked(&published).await;
    let signed_by: Vec<Option<Uuid>> =
        sqlx::query_scalar("SELECT report_key_id FROM score_reports ORDER BY issued_at")
            .fetch_all(pool)
            .await
            .expect("the reports");
    assert_eq!(signed_by, [None, Some(newer.id)]);
}
