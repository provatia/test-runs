//! Cohort scores: the scores an examination states over its completed
//! attempts, a standardised score or an ability, computed after it closes
//! and before its results are released, and written to the kernel as
//! external scores (design decision "Scores over a cohort are written as
//! external scores", `specs/platform/cohort-scoring`). The module owns the
//! table `cohort_computations`; an examination's row holds its settings.
//!
//! A computation is due when the examination closes, when an attempt that the
//! close ended is completed here, when the last of its responses to mark
//! settles or goes with an entry withdrawn, when an entry that awaits its
//! scores is reinstated, when the kernel ends its rescoring or takes a
//! corrected score, when its cohort scores change after the close, and when a
//! request asks for one. The queue's worker makes it, as work of the kind
//! [`Kind::CohortScores`], once the end of every attempt is known, and no
//! response of the examination awaits a mark but those of cancelled results
//! and withdrawn entries: it reads the results, computes every score, and
//! writes those the results do not hold, or none when it refuses. A
//! computation cut off half-way is made again, and writes only what the first
//! did not. One that ends after a change replaced its row is followed by
//! another, since it may have written over the scores of a later one: the
//! kernel takes them in the order they arrive.

pub mod computation;
pub(crate) mod endpoints;
pub mod estimates;
pub(crate) mod settings;

use std::collections::{BTreeMap, HashMap};

use futures_util::{StreamExt, TryStreamExt, stream};
use provatia_authoring::CohortScore;
use provatia_kernel_client::{
    AttemptId, AttemptResult, Client, DeliveryId, OutcomeScore, ProblemCode, QtiValue, ResultQuery,
    ScoredItem, SupplyScores, TestId,
};
use serde_json::json;
use sqlx::PgConnection;
use time::OffsetDateTime;

use self::computation::{Bounds, Cohort, Completed, Refusal, Refused, Written};
use self::settings::structure_of;
use crate::examinations::entries::ReadOutcomes;
use crate::examinations::offered_test::scored_by;
use crate::examinations::{self, ExaminationState, entries};
use crate::id::{EntryId, ExaminationId};
use crate::kernel::{REQUESTS_AT_ONCE, SCORES_A_REQUEST, Tenant, TenantError};
use crate::marking;
use crate::queue::{self, Kind};
use crate::results::rescoring_changes;

/// The scorer identifier of every cohort score the kernel takes.
pub(crate) const SCORER: &str = "cohort-scoring";

/// How long a computation holds its examination, past which a request may
/// ask for another: longer than the 50 seconds after which the queue cuts
/// its processing off.
const RUNNING_TIME: time::Duration = time::Duration::seconds(60);

/// The results a computation holds at once: with the scores of 160 items of
/// four outcomes, one takes a megabyte.
const RESULTS_AT_ONCE: usize = 20;

/// The last computation of an examination's cohort scores.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LastComputation {
    /// When it ended.
    pub(crate) ended_at: OffsetDateTime,
    /// Why it wrote no score, if it was refused.
    pub(crate) refused: Option<Refused>,
}

/// Where the cohort scores of an examination stand.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Standing {
    /// Whether a computation is due or at work.
    pub(crate) due: bool,
    /// Whether one is at work.
    pub(crate) running: bool,
    /// The last that ended since its settings last changed, if one has.
    pub(crate) last: Option<LastComputation>,
}

/// Makes a computation of the cohort scores of each of `examinations`, of
/// the organisation `transaction` acts for, due now, where it is closed and
/// states cohort scores, and queues it.
///
/// # Errors
///
/// Returns the database's error.
pub async fn make_due(
    transaction: &mut PgConnection,
    examinations: &[ExaminationId],
) -> Result<(), sqlx::Error> {
    // A computation at work ends due no more only while `due_at` is the
    // time it was due at as it started: one made due meanwhile, which may
    // read what that one did not, changes it.
    let made: Vec<OffsetDateTime> = sqlx::query_scalar(
        "INSERT INTO cohort_computations (organization_id, examination_id, due_at)
         SELECT organization_id, examination_id, clock_timestamp() FROM examinations
         WHERE examination_id = ANY($1) AND state = 'closed' AND cohort_scores <> '[]'
         ON CONFLICT (organization_id, examination_id)
         DO UPDATE SET due_at = EXCLUDED.due_at
         RETURNING due_at",
    )
    .bind(examinations)
    .fetch_all(&mut *transaction)
    .await?;
    if let Some(due_at) = made.into_iter().min() {
        queue::insert(transaction, Kind::CohortScores, due_at).await?;
    }
    Ok(())
}

/// Forgets the computations of the cohort scores of `examination`, whose
/// settings changed, or which left out an entry reinstated or an attempt
/// completed since, so that its results await them again, and makes one due
/// now when it is closed and still states some.
///
/// # Errors
///
/// Returns the database's error.
pub async fn restart(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM cohort_computations WHERE examination_id = $1")
        .bind(examination)
        .execute(&mut *transaction)
        .await?;
    make_due(transaction, &[examination]).await?;
    rescoring_changes::end_computed(transaction, examination).await
}

/// Locks `examination` when it has cohort scores, and returns whether it has,
/// before a response to mark of it is settled or erased, as the follower does
/// before it completes an attempt: of the last two at once, the later sees
/// the earlier.
pub(crate) async fn lock_scored(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<bool, sqlx::Error> {
    let scored: Option<i32> = sqlx::query_scalar(
        "SELECT 1 FROM examinations WHERE examination_id = $1 AND cohort_scores <> '[]'
         FOR NO KEY UPDATE",
    )
    .bind(examination)
    .fetch_optional(transaction)
    .await?;
    Ok(scored.is_some())
}

/// Makes due, now, a computation of `examination`, one of whose responses to
/// mark settled in `transaction`, which has called [`lock_scored`] before it
/// locked the response, when it was the last that the scores waited for.
///
/// # Errors
///
/// Returns the database's error.
pub async fn make_due_after_settlement(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<(), sqlx::Error> {
    if lock_scored(transaction, examination).await?
        && !awaits_attempts(transaction, examination).await?
    {
        make_due(transaction, &[examination]).await?;
    }
    Ok(())
}

/// Whether a computation of the cohort scores of `examination` waits for an
/// attempt of it: one whose end is not known here, though the close ended it
/// in the kernel, or one that awaits a mark.
async fn awaits_attempts(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<bool, sqlx::Error> {
    if entries::load_open_attempt(transaction, examination).await? {
        return Ok(true);
    }
    let first = marking::list_attempts_awaiting_marks(transaction, examination, Some(1)).await?;
    Ok(!first.is_empty())
}

/// When the first computation of the organisation `transaction` acts for
/// is due, or `None` when none is.
pub(crate) async fn load_due(
    transaction: &mut PgConnection,
) -> Result<Option<OffsetDateTime>, sqlx::Error> {
    sqlx::query_scalar("SELECT min(due_at) FROM cohort_computations")
        .fetch_one(transaction)
        .await
}

/// Where the cohort scores of each of `examinations`, of the organisation
/// `transaction` acts for, stand; one never computed nor due is left out.
pub(crate) async fn list(
    transaction: &mut PgConnection,
    examinations: &[ExaminationId],
) -> Result<HashMap<ExaminationId, Standing>, sqlx::Error> {
    let rows: Vec<StandingRow> = sqlx::query_as(
        "SELECT examination_id, due_at IS NOT NULL AS due,
                coalesce(running_until > now(), false) AS running, ended_at, refusal,
                refused_item, refused_attempt
         FROM cohort_computations WHERE examination_id = ANY($1)",
    )
    .bind(examinations)
    .fetch_all(transaction)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| (row.examination_id, row.into()))
        .collect())
}

/// Whether the results of `examination`, of the organisation `transaction`
/// acts for, await its cohort scores: it states some, and no computation
/// has written them since they were last changed.
pub(crate) async fn load_awaited(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT cohort_scores <> '[]' AND NOT EXISTS (
             SELECT FROM cohort_computations AS computation
             WHERE computation.examination_id = examination.examination_id
               AND computation.ended_at IS NOT NULL AND computation.refusal IS NULL)
         FROM examinations AS examination WHERE examination_id = $1",
    )
    .bind(examination)
    .fetch_optional(transaction)
    .await
    .map(|awaited| awaited.unwrap_or(false))
}

/// A computation as the database holds it.
#[derive(sqlx::FromRow)]
struct StandingRow {
    examination_id: ExaminationId,
    due: bool,
    running: bool,
    ended_at: Option<OffsetDateTime>,
    refusal: Option<Refusal>,
    refused_item: Option<String>,
    refused_attempt: Option<String>,
}

impl From<StandingRow> for Standing {
    fn from(row: StandingRow) -> Self {
        Self {
            due: row.due || row.running,
            running: row.running,
            last: row.ended_at.map(|ended_at| LastComputation {
                ended_at,
                refused: row.refusal.map(|refusal| Refused {
                    refusal,
                    item: row.refused_item,
                    attempt: row.refused_attempt.map(AttemptId::from),
                }),
            }),
        }
    }
}

/// Makes each computation of `tenant` that is due. One that fails stays due.
///
/// # Errors
///
/// As [`Tenant::each`].
pub async fn compute_due(tenant: &Tenant) -> Result<(), TenantError> {
    let due: Vec<ExaminationId> = tenant
        .read(async |transaction| {
            sqlx::query_scalar(
                "SELECT examination_id FROM cohort_computations WHERE due_at <= now()
                 ORDER BY due_at",
            )
            .fetch_all(transaction)
            .await
        })
        .await?;
    tenant
        .each(Kind::CohortScores, due, ToString::to_string, compute)
        .await
}

/// What a computation reads of an examination before it asks the kernel.
struct Started {
    /// The examination's delivery.
    delivery: DeliveryId,
    /// The test it offers, and the number of its version.
    test: (TestId, u32),
    /// Its cohort scores.
    scores: Vec<CohortScore>,
    /// Each completed attempt the scores cover, by attempt, with its entry
    /// and when it started.
    attempts: BTreeMap<AttemptId, (EntryId, OffsetDateTime)>,
    /// Whether a rescoring that has ended is compared as it ends
    /// ([`rescoring_changes`]).
    ends_rescoring: bool,
    /// When the computation was due, as it started.
    due_at: OffsetDateTime,
    /// Until when it holds the examination, as stored, by which its end
    /// finds its own row.
    running_until: OffsetDateTime,
}

/// Makes the due computation of `examination`, of `tenant`: once it waits for
/// no attempt, every score is computed, and written where the result does not
/// hold it, or none when one is refused; then the computation ends, due no
/// more unless another was asked for meanwhile.
async fn compute(tenant: &Tenant, examination: &ExaminationId) -> Result<(), TenantError> {
    let examination = *examination;
    let Some(started) = start(tenant, examination).await? else {
        return Ok(());
    };
    let client = tenant.client().await?;
    let of_test = (&started.delivery, &started.test);
    let (mut cohort, bounds) =
        read_cohort(client, of_test, &started.scores, &started.attempts).await?;
    let refused = match cohort.compute(&bounds) {
        Ok(written) => {
            write(client, written).await?;
            None
        }
        Err(refused) => Some(refused),
    };
    if started.ends_rescoring {
        keep_outcomes(tenant, client, &started).await?;
    }
    let mut transaction = tenant.begin().await?;
    let ended = sqlx::query(
        "UPDATE cohort_computations
         SET ended_at = now(), refusal = $2, refused_item = $3, refused_attempt = $4,
             running_until = NULL,
             due_at = CASE WHEN due_at = $5 THEN NULL ELSE due_at END
         WHERE examination_id = $1 AND running_until = $6",
    )
    .bind(examination)
    .bind(refused.as_ref().map(|refused| refused.refusal))
    .bind(refused.as_ref().and_then(|refused| refused.item.as_deref()))
    .bind(
        refused
            .as_ref()
            .and_then(|refused| refused.attempt.as_ref().map(AttemptId::as_str)),
    )
    .bind(started.due_at)
    .bind(started.running_until)
    .execute(&mut *transaction)
    .await?;
    if ended.rows_affected() == 0 {
        // The row was replaced, or another computation has held it since.
        restart(&mut transaction, examination).await?;
    } else {
        rescoring_changes::end_computed(&mut transaction, examination).await?;
    }
    transaction.commit().await?;
    Ok(())
}

/// Keeps what the results of the attempts of `started`, of `tenant`, hold once
/// their cohort scores are written, as the follower does once it reads of
/// their revisions, which a comparison does not wait for.
async fn keep_outcomes(
    tenant: &Tenant,
    client: &Client,
    started: &Started,
) -> Result<(), TenantError> {
    let named: Vec<AttemptId> = started.attempts.keys().cloned().collect();
    for together in named.chunks(RESULTS_AT_ONCE) {
        let results = read_results(client, &started.delivery, together).await?;
        let read: Vec<(&AttemptId, ReadOutcomes)> = results
            .iter()
            .map(|result| (&result.attempt, result.into()))
            .collect();
        let entries: Vec<EntryId> = read
            .iter()
            .filter_map(|(attempt, _)| started.attempts.get(*attempt))
            .map(|(entry, _)| *entry)
            .collect();
        let read: Vec<(&AttemptId, &ReadOutcomes)> = read
            .iter()
            .map(|(attempt, read)| (*attempt, read))
            .collect();
        let mut transaction = tenant.begin().await?;
        entries::lock_each(&mut transaction, &entries).await?;
        entries::update_outcomes(&mut transaction, &read).await?;
        transaction.commit().await?;
    }
    Ok(())
}

/// Starts the due computation of `examination`, of `tenant`, and returns what
/// it reads; `None`, and due no more, when the examination is no longer closed
/// with cohort scores, or while it waits for an attempt, whose completion or
/// last settlement makes it due again.
async fn start(
    tenant: &Tenant,
    examination: ExaminationId,
) -> Result<Option<Started>, sqlx::Error> {
    let mut transaction = tenant.begin().await?;
    let due_at: Option<OffsetDateTime> = sqlx::query_scalar(
        "SELECT due_at FROM cohort_computations WHERE examination_id = $1 FOR UPDATE",
    )
    .bind(examination)
    .fetch_optional(&mut *transaction)
    .await?
    .flatten();
    let Some(due_at) = due_at else {
        return Ok(None);
    };
    let found = examinations::load(&mut transaction, examination).await?;
    let waits = awaits_attempts(&mut transaction, examination).await?;
    let ready = found.filter(|found| {
        found.state == ExaminationState::Closed
            && !found.settings.cohort_scores.is_empty()
            && !waits
    });
    let Some((found, delivery)) =
        ready.and_then(|found| found.delivery.clone().map(|delivery| (found, delivery)))
    else {
        sqlx::query("UPDATE cohort_computations SET due_at = NULL WHERE examination_id = $1")
            .bind(examination)
            .execute(&mut *transaction)
            .await?;
        rescoring_changes::end_computed(&mut transaction, examination).await?;
        transaction.commit().await?;
        return Ok(None);
    };
    let ends_rescoring = rescoring_changes::load_awaiting(&mut transaction, examination).await?;
    let attempts = entries::list_completed_attempts(&mut transaction, examination).await?;
    let running_until: OffsetDateTime = sqlx::query_scalar(
        "UPDATE cohort_computations SET running_until = now() + make_interval(secs => $2)
         WHERE examination_id = $1
         RETURNING running_until",
    )
    .bind(examination)
    .bind(RUNNING_TIME.as_seconds_f64())
    .fetch_one(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(Some(Started {
        delivery,
        test: scored_by(&found),
        scores: found.settings.cohort_scores,
        attempts: attempts
            .into_iter()
            .map(|attempt| (attempt.attempt, (attempt.entry, attempt.started_at)))
            .collect(),
        ends_rescoring,
        due_at,
        running_until,
    }))
}

/// What `scores` read of the results of `attempts`, each with its entry and
/// when it started, of the delivery of the version of the test that `of_test`
/// names, and the bounds that the target of each score declares, at its
/// position. An attempt that the kernel holds no more is left out.
async fn read_cohort<'a>(
    client: &Client,
    of_test: (&DeliveryId, &(TestId, u32)),
    scores: &'a [CohortScore],
    attempts: &BTreeMap<AttemptId, (EntryId, OffsetDateTime)>,
) -> Result<(Cohort<'a>, Vec<Bounds>), provatia_kernel_client::RequestError> {
    let (delivery, (test, version)) = of_test;
    let structure = if scores.iter().any(|score| score.items_of.is_some()) {
        structure_of(client, (test, *version)).await?
    } else {
        None
    };
    let mut cohort = Cohort::new(scores, structure.as_ref());
    let named: Vec<AttemptId> = attempts.keys().cloned().collect();
    for together in named.chunks(RESULTS_AT_ONCE) {
        for result in read_results(client, delivery, together).await? {
            if let Some(&(entry, started_at)) = attempts.get(&result.attempt) {
                cohort.add(Completed {
                    entry,
                    started_at,
                    result,
                });
            }
        }
    }
    let described = client.describe_content_version(test, *version).await?;
    let bounds = scores
        .iter()
        .map(|score| {
            described
                .outcome(score.target.as_str())
                .map_or((None, None), |outcome| (outcome.minimum, outcome.maximum))
        })
        .collect();
    Ok((cohort, bounds))
}

/// The results of `attempts`, at most [`RESULTS_AT_ONCE`], of `delivery`,
/// without one that the kernel holds no more.
async fn read_results(
    client: &Client,
    delivery: &DeliveryId,
    attempts: &[AttemptId],
) -> Result<Vec<AttemptResult<Vec<ScoredItem>>>, provatia_kernel_client::RequestError> {
    let mut results = Vec::with_capacity(attempts.len());
    let mut cursor = None;
    loop {
        let query = ResultQuery {
            attempts,
            cursor: cursor.as_ref(),
        };
        let page = client.list_result_scores(delivery, &query).await?;
        results.extend(page.data);
        cursor = page.next_cursor;
        if cursor.is_none() {
            return Ok(results);
        }
    }
}

/// Writes `written` to the kernel as external scores, those of an attempt
/// together, as [`supply`] does.
async fn write(
    client: &Client,
    mut written: Vec<Written<'_>>,
) -> Result<(), provatia_kernel_client::RequestError> {
    written.sort_by_key(|written| written.attempt);
    let supplied: Vec<&[Written<'_>]> = written
        .chunk_by(|one, other| one.attempt == other.attempt)
        .flat_map(|of_attempt| of_attempt.chunks(SCORES_A_REQUEST))
        .collect();
    // By place: a stream whose closure takes a borrowed slice is not `Send`.
    stream::iter(0..supplied.len())
        .map(|place| supply(client, supplied[place]))
        .buffer_unordered(REQUESTS_AT_ONCE)
        .try_collect()
        .await
}

/// Writes `written`, scores of one attempt, to the kernel as the external
/// scores of its test outcomes, in one request, under an idempotency key of
/// the attempt's revision, the outcomes, and their values, so that one
/// repeated after its answer was lost is taken once.
async fn supply(
    client: &Client,
    written: &[Written<'_>],
) -> Result<(), provatia_kernel_client::RequestError> {
    let Some(first) = written.first() else {
        return Ok(());
    };
    let values: Vec<QtiValue> = written
        .iter()
        .map(|written| {
            QtiValue(json!({ "base": written.value.map(|value| json!({ "float": value })) }))
        })
        .collect();
    let scores: Vec<OutcomeScore<'_>> = written
        .iter()
        .zip(&values)
        .map(|(written, value)| OutcomeScore {
            key: None,
            outcome: written.outcome,
            value,
        })
        .collect();
    let key = provatia_api::fingerprint(
        "write cohort scores",
        &[
            first.attempt.as_str().as_bytes(),
            &first.revision.to_be_bytes(),
            json!(scores).to_string().as_bytes(),
        ],
    );
    let key = format!("{SCORER}-{}", base16ct::lower::encode_string(&key));
    let supplied = SupplyScores {
        scorer: SCORER,
        explanation: None,
        scores: &scores,
    };
    match client
        .supply_external_scores(first.attempt, &supplied, &key)
        .await
    {
        // The attempt was erased in the kernel since its result was read,
        // and has no score to take.
        Err(error) if error.is_refused_with(&ProblemCode::NotFound) => Ok(()),
        supplied => supplied.map(|_| ()),
    }
}

/// Computes and writes the abilities of `examination`, whose results are
/// released as each attempt is completed, for its completed `attempt` alone,
/// whose responses await no mark (`specs/platform/cohort-scoring`
/// "Abilities at completion"): an ability needs no other attempt. It writes
/// none that the result holds already, and none when the computation is
/// refused, which the computation of the whole examination after its close
/// reports. It returns whether it wrote any.
///
/// # Errors
///
/// Returns the kernel's error.
pub async fn write_abilities(
    client: &Client,
    examination: &examinations::Delivered,
    delivery: &DeliveryId,
    (attempt, entry): (&AttemptId, EntryId),
) -> Result<bool, provatia_kernel_client::RequestError> {
    let scores = &examination.cohort_scores;
    if scores.is_empty() {
        return Ok(false);
    }
    let test = (examination.test.clone(), examination.scored_test_version);
    // Only a standardised score, which needs the cohort, reads when it started.
    let attempts = BTreeMap::from([(attempt.clone(), (entry, OffsetDateTime::UNIX_EPOCH))]);
    let (mut cohort, bounds) = read_cohort(client, (delivery, &test), scores, &attempts).await?;
    match cohort.compute(&bounds) {
        Ok(written) => {
            let writes = !written.is_empty();
            write(client, written).await?;
            Ok(writes)
        }
        Err(_) => Ok(false),
    }
}
