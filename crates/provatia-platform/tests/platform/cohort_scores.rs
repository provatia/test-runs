//! A request to compute an examination's cohort scores again, refused
//! while an attempt awaits a mark or a computation is at work, and for an
//! examination that states none.

use provatia_kernel_client::AttemptId;
use provatia_platform::access::Role;
use provatia_platform::cohort_scoring;
use provatia_platform::database::organization_transaction;
use provatia_platform::id::{CandidateRecordId, EntryId, ExaminationId, ResponseToMarkId};
use provatia_platform::marking::{self, NewResponse, ResponseState};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::instance::{Answer, Instance, SendChecked, wait_for_locks};
use crate::support::{KERNEL, published_entries, transaction_of_the_organization};

/// The attempt of each entry, as a kernel would name it.
const ATTEMPTS: [&str; 2] = [
    "att_01m92pkxv0e2gsdxbq5m1vj0h1",
    "att_01m92pkxv0e2gsdxbq5m1vj0h2",
];

/// An examination of 2 entries, closed with a cohort score, each of whose
/// entries has a response to mark that is not settled, with an
/// administrator's session; no kernel is asked.
async fn closed_awaiting_marks() -> (Instance, String, String) {
    let (instance, organization, examination, entries) = published_entries(KERNEL, 2).await;
    let pool = &instance.database.pool;
    let mut transaction = organization_transaction(pool, organization)
        .await
        .expect("a transaction of the organisation");
    sqlx::query(
        r#"UPDATE examinations SET state = 'closed', cohort_scores = '[{"method": "standardised",
             "source": "SCORE", "mean": 500, "standard_deviation": 100, "target": "PU_STD"}]'"#,
    )
    .execute(&mut *transaction)
    .await
    .expect("the examination is closed");
    let attempts = ATTEMPTS.map(|attempt| AttemptId::from(attempt.to_owned()));
    let outcomes = ["SCORE".to_owned()];
    let responses: Vec<NewResponse<'_>> = entries
        .iter()
        .zip(&attempts)
        .map(|((entry, _), attempt)| NewResponse {
            examination,
            entry: *entry,
            attempt,
            key: "ESSAY",
            title: "Red planet, essay",
            number: None,
            outcomes: &outcomes,
        })
        .collect();
    marking::insert(&mut transaction, organization, &responses)
        .await
        .expect("the responses to mark");
    transaction.commit().await.expect("the work is stored");
    let session = instance
        .staff_session(organization, "rina@example.org", &[Role::Administrator])
        .await;
    (instance, session, examination.to_string())
}

/// The answer to a request, with `session`, to compute the cohort scores of
/// `examination` again.
async fn compute(instance: &Instance, session: &str, examination: &str) -> Answer {
    instance
        .post(
            &format!("/v1/examinations/{examination}/cohort-scoring"),
            session,
            Some(&json!({ "reason": "The marks came late" })),
        )
        .await
}

// platform/cohort-scoring#Results awaiting marks
#[tokio::test]
async fn cohort_scores_are_not_computed_again_while_an_attempt_awaits_a_mark() {
    let (instance, session, examination) = closed_awaiting_marks().await;
    // The one is marked, and the kernel does not hold its scores yet.
    sqlx::query(
        "UPDATE responses SET state = 'settling', scores_due_at = now() WHERE attempt_id = $1",
    )
    .bind(ATTEMPTS[0])
    .execute(&instance.database.pool)
    .await
    .expect("the scores of one wait");
    let refused = compute(&instance, &session, &examination).await;
    let problem: Value = refused.json();
    assert_eq!(
        (refused.status(), &problem["code"], &problem["attempts"]),
        (
            StatusCode::CONFLICT,
            &json!("result_not_final"),
            &json!(ATTEMPTS)
        )
    );
    let due: i64 = sqlx::query_scalar("SELECT count(*) FROM cohort_computations")
        .fetch_one(&instance.database.pool)
        .await
        .expect("the computations");
    assert_eq!(due, 0, "no computation is due");
}

#[tokio::test]
async fn cohort_scores_are_computed_again_once_no_worker_holds_their_computation() {
    let (instance, session, examination) = closed_awaiting_marks().await;
    let pool = &instance.database.pool;
    sqlx::query("UPDATE responses SET state = 'settled'")
        .execute(pool)
        .await
        .expect("the responses are settled");
    for statement in [
        "INSERT INTO cohort_computations (organization_id, examination_id, due_at, started_at)
         SELECT organization_id, examination_id, now(), now() FROM examinations",
        "INSERT INTO queued_work (organization_id, kind, due_at, claimed_until)
         SELECT organization_id, 'cohort_scores', now(), now() + interval '1 minute'
         FROM examinations",
    ] {
        let stored = sqlx::query(statement).execute(pool).await;
        stored.expect("a computation at work");
    }
    let refused = compute(&instance, &session, &examination).await;
    let problem: Value = refused.json();
    assert_eq!(
        (refused.status(), &problem["code"]),
        (StatusCode::CONFLICT, &json!("cohort_scoring_in_progress"))
    );

    sqlx::query("UPDATE queued_work SET claimed_until = NULL WHERE kind = 'cohort_scores'")
        .execute(pool)
        .await
        .expect("the computation failed");
    let asked = compute(&instance, &session, &examination).await;
    assert_eq!(asked.status(), StatusCode::ACCEPTED, "{}", asked.text());
    let computing: Value = asked.json();
    assert_eq!(computing, json!({ "computing": true, "scales": [] }));
    let due: i64 =
        sqlx::query_scalar("SELECT count(*) FROM cohort_computations WHERE started_at IS NULL")
            .fetch_one(pool)
            .await
            .expect("the computation");
    assert_eq!(due, 1, "the one that failed may still write its scores");
}

/// services/api-conventions#Key reused with a different body
#[tokio::test]
async fn a_key_that_asked_for_one_reason_is_refused_for_another() {
    let (instance, session, examination) = closed_awaiting_marks().await;
    sqlx::query("UPDATE responses SET state = 'settled'")
        .execute(&instance.database.pool)
        .await
        .expect("the responses are settled");
    let path = format!("/v1/examinations/{examination}/cohort-scoring");
    let ask = async |reason: &str| {
        instance
            .with_session(Method::POST, &path, &session)
            .header("Idempotency-Key", "compute-again")
            .json(&json!({ "reason": reason }))
            .send_checked()
            .await
    };
    ask("The marks came late")
        .await
        .json_with(StatusCode::ACCEPTED);

    let other = ask("Two candidates were withdrawn").await;

    let refused = other.json_with(StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(refused["code"], "idempotency_key_reused");
}

// platform/cohort-scoring#Nothing to compute
#[tokio::test]
async fn cohort_scores_are_not_computed_for_an_examination_that_states_none() {
    let (instance, session, examination) = closed_awaiting_marks().await;
    let pool = &instance.database.pool;
    sqlx::query("UPDATE responses SET state = 'settled'")
        .execute(pool)
        .await
        .expect("the responses are settled");
    sqlx::query("UPDATE examinations SET cohort_scores = '[]'")
        .execute(pool)
        .await
        .expect("the examination states no cohort scores");
    let refused = compute(&instance, &session, &examination).await;
    let problem: Value = refused.json();
    assert_eq!(
        (refused.status(), &problem["code"]),
        (StatusCode::CONFLICT, &json!("no_cohort_scores"))
    );
}

/// Settles `response`, of `examination`, in `transaction`, as the mark that
/// settles it does.
async fn settle(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    response: ResponseToMarkId,
) {
    marking::update_state(transaction, response, ResponseState::Settled)
        .await
        .expect("the response is settled");
    cohort_scoring::make_due(transaction, &[examination])
        .await
        .expect("the computation");
}

/// Neither of the last two marks, recorded at once, sees the other's
/// response settled, unless the second waits for the first.
///
/// platform/cohort-scoring#Essays marked after the close
#[tokio::test]
async fn a_computation_is_due_once_the_last_two_responses_are_settled_at_once() {
    let (instance, _, examination) = closed_awaiting_marks().await;
    let pool = &instance.database.pool;
    let examination: ExaminationId = examination.parse().expect("an identifier");
    let responses: Vec<Uuid> = sqlx::query_scalar("SELECT response_id FROM responses")
        .fetch_all(pool)
        .await
        .expect("the responses");
    let [first, second] = responses[..] else {
        panic!("two responses await a mark");
    };
    sqlx::query(
        "INSERT INTO cohort_computations (organization_id, examination_id)
         SELECT organization_id, examination_id FROM examinations",
    )
    .execute(pool)
    .await
    .expect("the computation waits for both");
    // The requests that record two marks cannot be timed to meet.
    let (mut earlier, organization) = transaction_of_the_organization(&instance).await;
    settle(&mut earlier, examination, first.into()).await;
    let mut later = Box::pin(async {
        let mut later = organization_transaction(pool, organization)
            .await
            .expect("a transaction of the organisation");
        settle(&mut later, examination, second.into()).await;
        later.commit().await.expect("the second is settled");
    });

    let ended = tokio::select! {
        () = &mut later => true,
        () = wait_for_locks(pool, 1) => false,
    };
    earlier.commit().await.expect("the first is settled");
    if !ended {
        later.await;
    }

    let due: i64 =
        sqlx::query_scalar("SELECT count(*) FROM cohort_computations WHERE due_at IS NOT NULL")
            .fetch_one(pool)
            .await
            .expect("the computations");
    assert_eq!(due, 1);
}

/// platform/cohort-scoring#Essays marked after the close
#[tokio::test]
async fn a_computation_is_due_once_the_last_response_to_mark_is_erased_with_its_candidate() {
    let (instance, session, _) = closed_awaiting_marks().await;
    let pool = &instance.database.pool;
    let (unmarked, marked): (Uuid, Uuid) = {
        let entries: Vec<Uuid> =
            sqlx::query_scalar("SELECT candidate_record_id FROM entries ORDER BY entry_id")
                .fetch_all(pool)
                .await
                .expect("the entries");
        (entries[0], entries[1])
    };
    sqlx::query(
        "UPDATE responses SET state = 'settled'
         WHERE entry_id = (SELECT entry_id FROM entries WHERE candidate_record_id = $1)",
    )
    .bind(marked)
    .execute(pool)
    .await
    .expect("the response is settled");
    let erase = async |record: Uuid| -> i64 {
        let record = CandidateRecordId::from(record);
        let path = format!("/v1/candidate-records/{record}");
        let erased = instance.delete(&path, &session).await;
        assert_eq!(erased.status(), StatusCode::ACCEPTED, "{}", erased.text());
        // A computation due then ends, having written every score.
        let ended = "WITH ended AS (UPDATE cohort_computations
                                    SET due_at = NULL, ended_at = now(), scale = '[]'
                                    WHERE due_at IS NOT NULL RETURNING 1)
                     SELECT count(*) FROM ended";
        sqlx::query_scalar(ended)
            .fetch_one(pool)
            .await
            .expect("the computations")
    };

    assert_eq!(erase(unmarked).await, 1);
    assert_eq!(erase(marked).await, 0, "the scores of the others stand");
}

/// The first computation awaits the marks of two entries: the one is
/// settled, and the withdrawal of the other leaves none to await.
///
/// platform/cohort-scoring#Last essay of a withdrawn entry
/// platform/cohort-scoring#Reinstated after a computation without it
#[tokio::test]
async fn a_reinstatement_makes_a_computation_due_only_where_the_last_left_the_entry_out() {
    let (instance, session, examination) = closed_awaiting_marks().await;
    let pool = &instance.database.pool;
    let entry: Uuid = sqlx::query_scalar(
        "UPDATE responses SET state = 'settled' WHERE attempt_id = $1 RETURNING entry_id",
    )
    .bind(ATTEMPTS[0])
    .fetch_one(pool)
    .await
    .expect("the response is settled");
    // The attempt of each entry, which a kernel would make.
    sqlx::query(
        "WITH made AS (
             UPDATE entries SET state = 'completed', attempt_id = responses.attempt_id
             FROM responses WHERE responses.entry_id = entries.entry_id
             RETURNING entries.organization_id, entries.entry_id, entries.attempt_id)
         INSERT INTO entry_attempts (organization_id, attempt_id, entry_id, started_at,
                                     completed_at)
         SELECT organization_id, attempt_id, entry_id, now(), now() FROM made",
    )
    .execute(pool)
    .await
    .expect("the attempts");
    let marked = EntryId::from(entry);
    let awaiting: Uuid = sqlx::query_scalar("SELECT entry_id FROM entries WHERE entry_id <> $1")
        .bind(entry)
        .fetch_one(pool)
        .await
        .expect("the other entry");
    let awaiting = EntryId::from(awaiting);
    let act = async |entry: EntryId, action: &str| {
        let path = format!("/v1/examinations/{examination}/entries/{entry}/{action}");
        let made = instance
            .post(
                &path,
                &session,
                &json!({ "reason": "Another person in the recording" }),
            )
            .await;
        assert_eq!(made.status(), StatusCode::OK, "{}", made.text());
    };
    // Whether a computation is due, and whether one has written the scores.
    let stands = async || -> Option<(bool, bool)> {
        sqlx::query_as("SELECT due_at IS NOT NULL, ended_at IS NOT NULL FROM cohort_computations")
            .fetch_optional(pool)
            .await
            .expect("the computation")
    };

    let set = async |statement: &'static str| {
        sqlx::query(statement).execute(pool).await.expect(statement);
    };
    let write_scores =
        "UPDATE cohort_computations SET due_at = NULL, ended_at = now(), scale = '[]'";

    act(awaiting, "withdrawal").await;
    assert_eq!(stands().await, Some((true, false)));

    // The scores are written over the entry that is left.
    set(write_scores).await;
    act(marked, "withdrawal").await;
    act(marked, "reinstatement").await;
    assert_eq!(
        stands().await,
        Some((false, true)),
        "it counted in the last"
    );

    act(awaiting, "reinstatement").await;
    assert_eq!(stands().await, Some((true, false)), "the last left it out");

    set(write_scores).await;
    act(awaiting, "withdrawal").await;
    set(write_scores).await;
    set("UPDATE entry_attempts SET chosen = 'cancelled'").await;
    act(awaiting, "reinstatement").await;
    assert_eq!(
        stands().await,
        Some((false, true)),
        "a cancelled one counts in none"
    );
}

/// The second attempt of the entry held back lacks its source, as one whose
/// cancelled result is kept after all may; the scale that stands counted the
/// first.
///
/// platform/cohort-scoring#Interview of a result held back is taken back
#[tokio::test]
async fn no_new_scale_leaves_out_an_entry_held_back_whose_other_attempt_counted() {
    let (instance, session, examination) = closed_awaiting_marks().await;
    let pool = &instance.database.pool;
    let later = "att_01m92pkxv0e2gsdxbq5m1vj0h3";
    sqlx::query(
        "WITH settled AS (
             UPDATE responses SET state = 'settled'
             RETURNING organization_id, entry_id, attempt_id
         ), made AS (
             UPDATE entries SET state = 'completed', attempt_id = settled.attempt_id,
                    released_at = CASE WHEN settled.attempt_id = $1[1] THEN now() END,
                    released_by = CASE WHEN settled.attempt_id = $1[1] THEN 'assessment_platform' END,
                    cohort_scores_due_at = CASE WHEN settled.attempt_id = $1[2]
                                                THEN 'infinity'::timestamptz END
             FROM settled WHERE settled.entry_id = entries.entry_id
         )
         INSERT INTO entry_attempts (organization_id, attempt_id, entry_id, started_at, completed_at,
                                     result_revision, numeric_outcomes, outcomes_digest)
         SELECT organization_id, attempt_id, entry_id, now(), now(), 1,
                '{\"SCORE\": 4, \"PU_STD\": 500}'::jsonb, '\\x00'::bytea
         FROM settled
         UNION ALL
         SELECT organization_id, $2, entry_id, now(), now(), 1, '{}'::jsonb, '\\x00'::bytea
         FROM settled WHERE attempt_id = $1[2]",
    )
    .bind(ATTEMPTS)
    .bind(later)
    .execute(pool)
    .await
    .expect("the attempts");
    sqlx::query(
        "INSERT INTO cohort_computations (organization_id, examination_id, ended_at, scale)
         SELECT organization_id, examination_id, now(), '[]' FROM examinations
         ON CONFLICT (organization_id, examination_id)
         DO UPDATE SET due_at = NULL, ended_at = now(), scale = '[]'",
    )
    .execute(pool)
    .await
    .expect("the scale stands");

    let refused = compute(&instance, &session, &examination).await;
    let problem = refused.json_with(StatusCode::CONFLICT);
    assert_eq!(problem["code"], "source_missing", "{problem}");
    assert_eq!(problem["attempts"], json!([later]), "{problem}");

    // An entry that the scale did not count waits alone.
    sqlx::query(
        "UPDATE entry_attempts SET numeric_outcomes = '{\"SCORE\": 4}' WHERE attempt_id = $1",
    )
    .bind(ATTEMPTS[1])
    .execute(pool)
    .await
    .expect("the first attempt holds no cohort score");
    let accepted = compute(&instance, &session, &examination).await;
    assert_eq!(
        accepted.status(),
        StatusCode::ACCEPTED,
        "{}",
        accepted.text()
    );
}
