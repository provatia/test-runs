//! The scale that stands (`specs/platform/cohort-scoring` "Scale of the first
//! release"). Once a result of an examination is released, a change of one
//! entry's scores leaves the scale of the last computation as it is, and has
//! the cohort scores of that entry alone computed again, by that scale. So
//! nobody's score moves because of another's.
//!
//! The module owns the column `cohort_scores_due_at` of an entry. While it is
//! set, no cohort score of the entry's results counts. It is `infinity` while
//! the entry waits for a mark, for a score on its way to the kernel, or, being
//! withdrawn, for its reinstatement, whose end makes it due again, and once its
//! computation was refused, alone or among all. A computation over all takes the
//! place of its own.

use std::collections::BTreeSet;

use provatia_authoring::CohortScore;
use provatia_kernel_client::{AttemptId, DeliveryId, TestId};
use sqlx::PgConnection;
use sqlx::types::Json;
use time::OffsetDateTime;

use super::Attempts;
use super::computation::{Refusal, Refused, Spreads};
use crate::examinations::offered_test::scored_by;
use crate::examinations::{self, entries};
use crate::id::{EntryId, ExaminationId};
use crate::kernel::{Tenant, TenantError};
use crate::queue::{self, Kind};
use crate::results;

/// Makes a computation of the cohort scores of each entry of `changed`, whose
/// scores have changed, due now: of its own alone where the scale of its
/// examination stands, and otherwise of everybody's, as
/// [`make_due`](super::make_due) does. `transaction` holds each examination
/// against its change, and each entry, and calls it where it would call that.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn make_due_of(
    transaction: &mut PgConnection,
    changed: &[(ExaminationId, EntryId)],
) -> Result<(), sqlx::Error> {
    let (mut examinations, entries): (BTreeSet<ExaminationId>, Vec<EntryId>) =
        changed.iter().copied().unzip();
    let due: Vec<(ExaminationId, OffsetDateTime)> = sqlx::query_as(
        "UPDATE entries AS entry SET cohort_scores_due_at = clock_timestamp()
         FROM examinations AS examination
              JOIN cohort_computations AS computation USING (organization_id, examination_id)
         WHERE entry.entry_id = ANY($1) AND entry.examination_id = examination.examination_id
           AND examination.results_released = 'by_staff' AND computation.scale IS NOT NULL
           AND EXISTS (SELECT FROM entries AS released
                       WHERE released.examination_id = examination.examination_id
                         AND released.released_at IS NOT NULL)
         RETURNING entry.examination_id, entry.cohort_scores_due_at",
    )
    .bind(entries)
    .fetch_all(&mut *transaction)
    .await?;
    if let Some(due_at) = due.iter().map(|(_, due_at)| *due_at).min() {
        queue::insert(transaction, Kind::CohortScores, due_at).await?;
        let alone: Vec<ExaminationId> = due.iter().map(|(examination, _)| *examination).collect();
        forget_refusal(transaction, &alone).await?;
        examinations.retain(|examination| !alone.contains(examination));
    }
    let examinations: Vec<ExaminationId> = examinations.into_iter().collect();
    super::make_due(transaction, &examinations).await
}

/// Has a computation over all of `examination`, which `transaction` has
/// locked, take the place of those of single entries. Each of `left_out`, which
/// it was refused for, waits.
pub(super) async fn replace(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    left_out: &[EntryId],
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE entries
         SET cohort_scores_due_at = CASE WHEN entry_id = ANY($2) THEN 'infinity'::timestamptz END
         WHERE examination_id = $1
           AND (cohort_scores_due_at IS NOT NULL OR entry_id = ANY($2))",
    )
    .bind(examination)
    .bind(left_out)
    .execute(transaction)
    .await?;
    Ok(())
}

/// The attempts of entries of `examination`, none withdrawn, that are released
/// or hold a cohort score, and whose cohort scores count no more for want of
/// the outcome that one standardises, as once a score from elsewhere was taken
/// back: a new scale would leave them out, and move the released scores of all
/// others. While no scale stands, there is none, since no score counts that
/// could move. One that awaits a mark is left out: a computation over all waits
/// for it.
pub(super) async fn list_without_source(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<Vec<AttemptId>, sqlx::Error> {
    let attempts: Vec<String> = sqlx::query_scalar(
        "SELECT attempt.attempt_id
         FROM examinations AS examination
              JOIN cohort_computations AS computation USING (organization_id, examination_id)
              JOIN entries AS entry USING (organization_id, examination_id)
              JOIN entry_attempts AS attempt USING (organization_id, entry_id)
         WHERE examination.examination_id = $1 AND computation.scale IS NOT NULL
           AND entry.state <> 'withdrawn' AND entry.cohort_scores_due_at IS NOT NULL
           AND (entry.released_at IS NOT NULL
                OR EXISTS (SELECT FROM entry_attempts AS counted,
                                       jsonb_array_elements(examination.cohort_scores) AS score
                           WHERE counted.entry_id = entry.entry_id
                             AND counted.chosen IS DISTINCT FROM 'cancelled'
                             AND counted.numeric_outcomes ? (score ->> 'target')
                             AND score ->> 'target' <> ALL (counted.awaiting_outcomes)))
           AND attempt.completed_at IS NOT NULL
           AND attempt.chosen IS DISTINCT FROM 'cancelled'
           AND NOT EXISTS (SELECT FROM responses AS response
                           WHERE response.attempt_id = attempt.attempt_id
                             AND response.state <> 'settled')
           AND EXISTS (SELECT FROM jsonb_array_elements(examination.cohort_scores) AS score
                       WHERE score ->> 'method' = 'standardised'
                         AND NOT attempt.numeric_outcomes ? (score ->> 'source'))
         ORDER BY attempt.attempt_id",
    )
    .bind(examination)
    .fetch_all(transaction)
    .await?;
    Ok(attempts.into_iter().map(AttemptId::from).collect())
}

/// The entries that are due, and since when: of an examination whose scale is
/// being computed again, none.
macro_rules! due_entries {
    () => {
        "FROM entries AS entry
              JOIN cohort_computations AS computation USING (organization_id, examination_id)
         WHERE entry.cohort_scores_due_at < 'infinity' AND computation.scale IS NOT NULL"
    };
}

/// When the first entry of the organisation `transaction` acts for is due, or
/// `None` when none is.
pub(super) async fn load_due(
    transaction: &mut PgConnection,
) -> Result<Option<OffsetDateTime>, sqlx::Error> {
    sqlx::query_scalar(concat!(
        "SELECT min(entry.cohort_scores_due_at) ",
        due_entries!()
    ))
    .fetch_one(transaction)
    .await
}

/// Makes the computation of each entry of `tenant` that is due.
///
/// # Errors
///
/// As [`Tenant::each`].
pub(super) async fn compute_due(tenant: &Tenant) -> Result<(), TenantError> {
    let due: Vec<EntryId> = tenant
        .read(async |transaction| {
            sqlx::query_scalar(concat!(
                "SELECT entry.entry_id ",
                due_entries!(),
                " AND entry.cohort_scores_due_at <= now()
                 ORDER BY entry.cohort_scores_due_at, entry.entry_id"
            ))
            .fetch_all(transaction)
            .await
        })
        .await?;
    tenant
        .each(Kind::CohortScores, due, ToString::to_string, compute)
        .await
}

/// What the computation of an entry reads before it asks the kernel.
struct Started {
    examination: ExaminationId,
    delivery: DeliveryId,
    /// The test it offers, and the number of the version that scores it.
    test: (TestId, u32),
    scores: Vec<CohortScore>,
    /// Each completed attempt of the entry that counts, and when it started.
    attempts: Attempts,
    /// The scale that stands, and as the database writes it.
    scale: (Spreads, String),
    /// Since when it is due, by which its end finds whether it is due anew.
    due_at: OffsetDateTime,
}

/// Computes the cohort scores of `entry`, of `tenant`, by the scale that
/// stands, and writes those that its results do not hold.
async fn compute(tenant: &Tenant, entry: &EntryId) -> Result<(), TenantError> {
    let entry = *entry;
    let Some(started) = start(tenant, entry).await? else {
        return Ok(());
    };
    let client = tenant.client().await?;
    let of_test = (&started.delivery, &started.test);
    let (mut cohort, bounds) = super::read_cohort(
        (tenant, client),
        of_test,
        &started.scores,
        &started.attempts,
    )
    .await?;
    let ended = match cohort.compute(&bounds, Some(&started.scale.0)) {
        Ok(computed) => {
            let of = (started.examination, &started.attempts);
            super::write(tenant, client, of, computed.written).await?;
            Ok(!computed.bounded.is_empty())
        }
        // Its attempts are cancelled or erased since.
        Err(refused) if refused.refusal == Refusal::NoCompletedAttempts => Ok(false),
        Err(refused) => Err(Refused {
            attempt: (refused.attempt).or_else(|| started.attempts.keys().next().cloned()),
            ..refused
        }),
    };
    end(tenant, entry, &started, ended).await
}

/// Starts the due computation of `entry`, of `tenant`, and returns what it
/// reads; `None` where it is due no more, or waits.
async fn start(tenant: &Tenant, entry: EntryId) -> Result<Option<Started>, sqlx::Error> {
    let mut transaction = tenant.begin().await?;
    let examination: Option<ExaminationId> =
        sqlx::query_scalar("SELECT examination_id FROM entries WHERE entry_id = $1")
            .bind(entry)
            .fetch_optional(&mut *transaction)
            .await?;
    let Some(examination) = examination else {
        return Ok(None);
    };
    let found = examinations::lock_shared(&mut transaction, examination).await?;
    entries::lock_each(&mut transaction, &[entry]).await?;
    let due: Option<(OffsetDateTime, bool, Json<Spreads>, String)> = sqlx::query_as(concat!(
        "SELECT entry.cohort_scores_due_at,
                entry.state = 'withdrawn' OR entry.outcomes_due_at IS NOT NULL OR EXISTS (
                    SELECT FROM entry_attempts AS made
                         JOIN responses AS response USING (organization_id, attempt_id)
                    WHERE made.entry_id = entry.entry_id AND response.state <> 'settled'
                      AND made.chosen IS DISTINCT FROM 'cancelled'),
                computation.scale, computation.scale::text ",
        due_entries!(),
        " AND entry.entry_id = $1"
    ))
    .bind(entry)
    .fetch_optional(&mut *transaction)
    .await?;
    let (Some(found), Some((due_at, waits, Json(spreads), scale))) = (found, due) else {
        return Ok(None);
    };
    let Some(delivery) = found.delivery.clone().filter(|_| !waits) else {
        sqlx::query("UPDATE entries SET cohort_scores_due_at = 'infinity' WHERE entry_id = $1")
            .bind(entry)
            .execute(&mut *transaction)
            .await?;
        results::propagate(&mut transaction, &[(examination, entry)]).await?;
        transaction.commit().await?;
        return Ok(None);
    };
    let attempts =
        entries::list_completed_attempts(&mut transaction, examination, Some(entry)).await?;
    transaction.commit().await?;
    Ok(Some(Started {
        examination,
        delivery,
        test: scored_by(&found),
        scores: found.settings.cohort_scores,
        attempts: super::by_attempt(attempts),
        scale: (spreads, scale),
        due_at,
    }))
}

/// Ends the computation of `entry` that `started`, which wrote its scores, one
/// of them bounded or none, or was refused. Where another scale is computed or
/// due since, one over all follows, since this one may have written over a
/// score of the later scale.
async fn end(
    tenant: &Tenant,
    entry: EntryId,
    started: &Started,
    ended: Result<bool, Refused>,
) -> Result<(), TenantError> {
    let examination = started.examination;
    let mut transaction = tenant.begin().await?;
    examinations::lock_shared(&mut transaction, examination).await?;
    entries::lock_each(&mut transaction, &[entry]).await?;
    let stands: Option<bool> = sqlx::query_scalar(
        "SELECT scale::text IS NOT DISTINCT FROM $2 FROM cohort_computations
         WHERE examination_id = $1",
    )
    .bind(examination)
    .bind(&started.scale.1)
    .fetch_optional(&mut *transaction)
    .await?;
    if stands != Some(true) {
        super::make_due(&mut transaction, &[examination]).await?;
        transaction.commit().await?;
        return Ok(());
    }
    let counts: Option<bool> = sqlx::query_scalar(
        "UPDATE entries
         SET cohort_scores_due_at = CASE WHEN $3 IS NULL THEN 'infinity'::timestamptz END,
             cohort_score_bounded = coalesce($3, cohort_score_bounded)
         WHERE entry_id = $1 AND cohort_scores_due_at = $2
         RETURNING state <> 'withdrawn'",
    )
    .bind(entry)
    .bind(started.due_at)
    .bind(ended.as_ref().ok())
    .fetch_optional(&mut *transaction)
    .await?;
    // One that is due anew, erased, or withdrawn since waits for nothing that
    // staff could give.
    if let (Err(refused), Some(true)) = (&ended, counts) {
        sqlx::query(
            "UPDATE cohort_computations
             SET refusal = $2, refused_attempt = $3
             WHERE examination_id = $1",
        )
        .bind(examination)
        .bind(refused.refusal)
        .bind(refused.attempt.as_ref().map(AttemptId::as_str))
        .execute(&mut *transaction)
        .await?;
    }
    results::propagate(&mut transaction, &[(examination, entry)]).await?;
    transaction.commit().await?;
    Ok(())
}

/// Forgets why the last computation of an entry of one of `examinations` was
/// refused, once the entry is due again, or counts no more. Another entry of it
/// whose own was refused is computed again, which says why.
///
/// # Errors
///
/// Returns the database's error.
pub(super) async fn forget_refusal(
    transaction: &mut PgConnection,
    examinations: &[ExaminationId],
) -> Result<(), sqlx::Error> {
    let due: Option<OffsetDateTime> = sqlx::query_scalar(
        "WITH forgotten AS (
             UPDATE cohort_computations AS computation
             SET refusal = NULL, refused_attempt = NULL
             WHERE examination_id = ANY($1) AND scale IS NOT NULL AND refusal IS NOT NULL
               AND NOT EXISTS (
                   SELECT FROM entry_attempts AS attempt
                        JOIN entries AS entry USING (organization_id, entry_id)
                   WHERE attempt.attempt_id = computation.refused_attempt
                     AND entry.cohort_scores_due_at = 'infinity' AND entry.state <> 'withdrawn')
             RETURNING examination_id
         ), due AS (
             UPDATE entries SET cohort_scores_due_at = clock_timestamp()
             WHERE examination_id IN (SELECT examination_id FROM forgotten)
               AND cohort_scores_due_at = 'infinity' AND state <> 'withdrawn'
             RETURNING cohort_scores_due_at
         )
         SELECT min(cohort_scores_due_at) FROM due",
    )
    .bind(examinations)
    .fetch_one(&mut *transaction)
    .await?;
    match due {
        Some(due_at) => queue::insert(transaction, Kind::CohortScores, due_at).await,
        None => Ok(()),
    }
}
