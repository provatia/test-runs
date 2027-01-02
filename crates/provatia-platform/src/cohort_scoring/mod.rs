//! Cohort scores: the scores an examination states over its completed attempts,
//! a standardised score or an ability, computed after it closes and before its
//! results are released, and written to the kernel as external scores
//! (`specs/platform/cohort-scoring`). An ability of an examination that
//! releases its results at completion is written as its attempt is completed as
//! well ([`write_abilities`]). The module owns the table `cohort_computations`;
//! an examination's row holds its settings, and [`scales`] what its results
//! counted by before.
//!
//! A computation is due when the examination closes, and from then on whenever
//! what the scores are computed from, or over whom, may have changed: when an
//! attempt that the close ended is completed here, a response to mark settles
//! or awaits a mark again, an entry is given a score from elsewhere or the
//! kernel has taken it, the kernel ends a rescoring or takes a corrected score,
//! the settings change, a candidate keeps a result that they had cancelled, a
//! termination is lifted or was not carried out after all, an entry that the
//! last left out is reinstated, or, while the scores are awaited, one is
//! withdrawn or erased; and when a request asks for one. From that moment the
//! last computation counts no more, and every result that staff release awaits
//! the next ([`HeldBack`](crate::examinations::HeldBack)). Once a result is
//! released, what changes the scores of one entry has its own cohort scores
//! alone computed again, by the scale that stands ([`standing_scale`]).
//!
//! The queue's worker makes a computation, as work of the kind
//! [`Kind::CohortScores`], once the end of every attempt is known, no response
//! of the examination awaits a mark but those of cancelled results and
//! withdrawn entries, and no score from elsewhere is on its way to the kernel:
//! it reads the results, computes every score, and writes those the results do
//! not hold, or none when it refuses. A computation cut off half-way is made
//! again, and writes only what the first did not, as is one of which a result
//! has gained a revision since it was read: the kernel takes a score on the
//! revision it was computed from alone. One that ends after another was made
//! due is followed by that one.

pub(crate) mod ability_items;
pub mod computation;
pub(crate) mod endpoints;
pub mod estimates;
pub(crate) mod scales;
pub(crate) mod settings;
pub(crate) mod standing_scale;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::pin::pin;
use std::time::Duration;

use futures_util::{StreamExt, TryStreamExt, stream};
use provatia_authoring::{CohortScore, Method};
use provatia_kernel_client::{
    AttemptId, AttemptResult, Client, DeliveryId, QtiValue, RequestError, ResultQuery, ScoredItem,
    SuppliedScore, TestId,
};
use provatia_qti::Identifier;
use serde::Serialize;
use serde_json::json;
use sqlx::PgConnection;
use sqlx::types::Json;
use time::OffsetDateTime;
use utoipa::ToSchema;

use self::computation::{Bounds, Cohort, Completed, Items, Refusal, Refused, Spreads, Written};
use self::settings::structure_of;
use crate::examinations::entries::{CompletedAttempt, ReadOutcomes, given_scores};
use crate::examinations::offered_test::scored_by;
use crate::examinations::{self, Examination, ExaminationState, entries};
use crate::id::{EntryId, ExaminationId};
use crate::kernel::{REQUESTS_AT_ONCE, Tenant, TenantError, every_page, if_held, supply_scores};
use crate::marking;
use crate::queue::{self, Kind};
use crate::results;

/// The scorer identifier of every cohort score the kernel takes.
pub(crate) const SCORER: &str = "cohort-scoring";

/// Each attempt that a computation covers.
type Attempts = BTreeMap<AttemptId, CompletedAttempt>;

/// How long a computation may take, since one cut off begins again with the
/// first result. That of 5,000 attempts took 26 seconds on one CPU, which
/// makes 9 minutes for 100,000. Chosen.
pub(crate) const LONGEST_COMPUTATION: Duration = Duration::from_mins(30);

/// The results a computation holds at once: with the scores of 160 items of
/// four outcomes, one takes a megabyte.
const RESULTS_AT_ONCE: usize = 20;

/// The attempts whose outcomes a computation keeps in one transaction, as many
/// as a page of the kernel's events names at most.
const KEPT_AT_ONCE: usize = 100;

/// The last computation of an examination's cohort scores.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct LastComputation {
    /// When it ended.
    pub(crate) ended_at: OffsetDateTime,
    /// Why it wrote no score, if it was refused.
    pub(crate) refused: Option<Refused>,
    /// How many entries, none withdrawn, hold a bound of an outcome in the
    /// place of a score beyond it.
    pub(crate) bounded: i64,
    /// What each standardised score compares with.
    pub(crate) compared: Vec<Compared>,
}

/// The candidates that a standardised score compares, and how its source
/// spreads over them.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
#[schema(as = ComparedScore)]
pub(crate) struct Compared {
    /// The test outcome that holds the score.
    #[schema(value_type = String)]
    pub(crate) target: Identifier,
    /// How many candidates its scale was computed over, each by the last
    /// attempt that it covers.
    pub(crate) candidates: u32,
    /// The mean of the outcome it standardises over them; absent, as the
    /// standard deviation is, where they all have the same, and each has the
    /// mean of the scale.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    source_mean: Option<f64>,
    /// The standard deviation of that outcome, which divides by the number of
    /// candidates.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    source_standard_deviation: Option<f64>,
}

impl Compared {
    /// What each standardised score of `scores` compares with by the scale
    /// `spreads`, which holds one of each.
    fn list(scores: &[CohortScore], spreads: Spreads) -> Vec<Self> {
        let of_each = scores.iter().zip(spreads);
        of_each
            .filter_map(|(score, spread)| {
                let spread = spread?;
                let (source_mean, source_standard_deviation) = spread.mean_and_deviation.unzip();
                Some(Self {
                    target: score.target.clone(),
                    candidates: spread.candidates,
                    source_mean,
                    source_standard_deviation,
                })
            })
            .collect()
    }
}

/// Where the cohort scores of an examination stand.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Standing {
    /// Whether a computation is due or at work.
    pub(crate) due: bool,
    /// Whether one over all is at work.
    pub(crate) running: bool,
    /// The last over all, where it has ended and none is due, of one entry
    /// included.
    pub(crate) last: Option<LastComputation>,
    /// Why the scores of an entry that the last left out, or that changed
    /// since, were refused, while those of the last stand.
    pub(crate) refused_since: Option<Refused>,
}

impl Standing {
    /// Why cohort scores are refused, of every entry or of one.
    pub(crate) fn refused(&self) -> Option<&Refused> {
        let last = self.last.as_ref().and_then(|last| last.refused.as_ref());
        last.or(self.refused_since.as_ref())
    }
}

/// Makes a computation of the cohort scores of each of `examinations`, of
/// the organisation `transaction` acts for, due now, where it is closed and
/// states cohort scores: the last counts no more, nor does one at work. Where
/// the scores wait for an attempt, and waited before, whoever ends the wait
/// makes one due.
///
/// It is called after every lock of an examination, an entry, an attempt, or a
/// response that the transaction takes, and before it queues the check of a
/// report (`docs/platform.md`, "Locks").
///
/// # Errors
///
/// Returns the database's error.
pub async fn make_due(
    transaction: &mut PgConnection,
    examinations: &[ExaminationId],
) -> Result<(), sqlx::Error> {
    // Their rows are locked before what they wait for is read, so that of the
    // last two marks at once the later finds the other given.
    let scored: Vec<(ExaminationId, bool)> = sqlx::query_as(
        "WITH waited AS (
             SELECT examination_id FROM cohort_computations
             WHERE examination_id = ANY($1) AND due_at IS NULL AND ended_at IS NULL
         ), scored AS (
             INSERT INTO cohort_computations (organization_id, examination_id)
             SELECT organization_id, examination_id FROM examinations
             WHERE examination_id = ANY($1) AND state = 'closed' AND cohort_scores <> '[]'
             ORDER BY examination_id
             ON CONFLICT (organization_id, examination_id)
             DO UPDATE SET started_at = NULL, ended_at = NULL, refusal = NULL,
                           refused_attempt = NULL, scale = NULL
             RETURNING examination_id
         )
         SELECT examination_id, examination_id IN (SELECT examination_id FROM waited)
         FROM scored",
    )
    .bind(examinations)
    .fetch_all(&mut *transaction)
    .await?;
    for (examination, waited) in scored {
        let is_due = !waited || !awaits_attempts(transaction, examination).await?;
        let due_at: Option<OffsetDateTime> = sqlx::query_scalar(
            "UPDATE cohort_computations SET due_at = CASE WHEN $2 THEN clock_timestamp() END
             WHERE examination_id = $1 RETURNING due_at",
        )
        .bind(examination)
        .bind(is_due)
        .fetch_one(&mut *transaction)
        .await?;
        if let Some(due_at) = due_at {
            queue::insert(transaction, Kind::CohortScores, due_at).await?;
        }
    }
    Ok(())
}

/// As [`make_due`], of each of `examinations` whose cohort scores no
/// computation has written since it was last made due: an entry that counts no
/// more, withdrawn or erased, may have been the last they waited for, or the
/// one they were refused for. Scores that are written stay as they are, and a
/// computation of its own that was refused is told of no more
/// (`specs/platform/cohort-scoring` "Cohort scores after a withdrawal").
///
/// # Errors
///
/// Returns the database's error.
pub async fn make_awaited_due(
    transaction: &mut PgConnection,
    examinations: &[ExaminationId],
) -> Result<(), sqlx::Error> {
    let awaited: Vec<ExaminationId> = sqlx::query_scalar(
        "SELECT examination_id FROM unnest($1::uuid[]) AS named (examination_id)
         WHERE NOT EXISTS (SELECT FROM cohort_computations AS computation
                           WHERE computation.examination_id = named.examination_id
                             AND computation.scale IS NOT NULL)",
    )
    .bind(examinations)
    .fetch_all(&mut *transaction)
    .await?;
    make_due(transaction, &awaited).await?;
    standing_scale::forget_refusal(transaction, examinations).await
}

/// As [`standing_scale::make_due_of`], of the withdrawn `entry`, which comes
/// back to `examination`, unless its scores are of the same computation as
/// those of the others: the last to write any ended before the withdrawal. An
/// entry without an attempt, or whose result is cancelled, has none.
pub(crate) async fn make_due_with(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    entry: EntryId,
) -> Result<(), sqlx::Error> {
    let is_left_out: bool = sqlx::query_scalar(
        "SELECT EXISTS (
                    SELECT FROM entry_attempts
                    WHERE entry_id = $2 AND chosen IS DISTINCT FROM 'cancelled')
            AND NOT EXISTS (
                    SELECT FROM cohort_computations JOIN entries USING (organization_id, examination_id)
                    WHERE examination_id = $1 AND entry_id = $2
                      AND scale IS NOT NULL AND cohort_scores_due_at IS NULL
                      AND ended_at < (SELECT max(occurred_at) FROM entry_withdrawals
                                      WHERE entry_id = $2))",
    )
    .bind(examination)
    .bind(entry)
    .fetch_one(&mut *transaction)
    .await?;
    if is_left_out {
        standing_scale::make_due_of(transaction, &[(examination, entry)]).await?;
    }
    Ok(())
}

/// As [`make_due`], of `examination`, whose cohort scores were changed, perhaps
/// to none, of which nothing is kept.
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
    results::resume(transaction, examination).await
}

/// Whether a computation of the cohort scores of `examination` waits for an
/// attempt of it: one whose end is not known here, though the close ended it
/// in the kernel, one that awaits a mark, or one whose entry was given a score
/// that is on its way to the kernel.
async fn awaits_attempts(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<bool, sqlx::Error> {
    if entries::load_open_attempt(transaction, examination).await?
        || given_scores::load_any_due(transaction, examination).await?
    {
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
    let first: Option<OffsetDateTime> =
        sqlx::query_scalar("SELECT min(due_at) FROM cohort_computations")
            .fetch_one(&mut *transaction)
            .await?;
    let first_entry = standing_scale::load_due(transaction).await?;
    Ok(first.into_iter().chain(first_entry).min())
}

/// Where the cohort scores of each of `examinations`, of the organisation
/// `transaction` acts for, stand; one never computed nor due is left out.
pub(crate) async fn list(
    transaction: &mut PgConnection,
    examinations: &[ExaminationId],
) -> Result<HashMap<ExaminationId, Standing>, sqlx::Error> {
    let rows: Vec<StandingRow> = sqlx::query_as(
        "SELECT examination_id, examination.cohort_scores,
                due_at IS NOT NULL OR EXISTS (
                    SELECT FROM entries AS entry
                    WHERE entry.examination_id = computation.examination_id
                      AND computation.scale IS NOT NULL
                      AND entry.cohort_scores_due_at < 'infinity') AS due,
                started_at IS NOT NULL AND EXISTS (
                    SELECT FROM queued_work
                    WHERE kind = 'cohort_scores' AND claimed_until > now()) AS running,
                ended_at,
                scale, refusal, refused_attempt,
                (SELECT count(*) FROM entries AS entry
                 WHERE entry.examination_id = computation.examination_id
                   AND entry.cohort_score_bounded AND entry.state <> 'withdrawn') AS bounded
         FROM cohort_computations AS computation
              JOIN examinations AS examination USING (organization_id, examination_id)
         WHERE examination_id = ANY($1)",
    )
    .bind(examinations)
    .fetch_all(transaction)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| (row.examination_id, row.into()))
        .collect())
}

/// What each standardised score of the results of `examination` compares with,
/// by the scale that stands, also while the score of an entry is computed by
/// it; none where none stands.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn list_compared(
    transaction: &mut PgConnection,
    examination: &Examination,
) -> Result<Vec<Compared>, sqlx::Error> {
    let scores = &examination.settings.cohort_scores;
    if !(scores.iter()).any(|score| score.method == Method::Standardised) {
        return Ok(Vec::new());
    }
    let scale: Option<Json<Spreads>> = sqlx::query_scalar(
        "SELECT scale FROM cohort_computations
         WHERE examination_id = $1 AND scale IS NOT NULL",
    )
    .bind(examination.id)
    .fetch_optional(transaction)
    .await?;
    Ok(scale.map_or_default(|scale| Compared::list(scores, scale.0)))
}

/// A computation as the database holds it, with the cohort scores of its
/// examination.
#[derive(sqlx::FromRow)]
struct StandingRow {
    examination_id: ExaminationId,
    cohort_scores: Json<Vec<CohortScore>>,
    due: bool,
    running: bool,
    ended_at: Option<OffsetDateTime>,
    /// The scale of the scores that it wrote, if it did, so that a refusal is
    /// of one entry that it left out, or that changed since.
    scale: Option<Json<Spreads>>,
    refusal: Option<Refusal>,
    refused_attempt: Option<String>,
    bounded: i64,
}

impl From<StandingRow> for Standing {
    fn from(row: StandingRow) -> Self {
        let due = row.due || row.running;
        let refused = row.refusal.map(|refusal| Refused {
            refusal,
            attempt: row.refused_attempt.map(AttemptId::from),
        });
        let (refused, refused_since) = if row.scale.is_some() {
            (None, refused)
        } else {
            (refused, None)
        };
        let ended_at = row.ended_at.filter(|_| !due);
        let bounded = row.scale.as_ref().map_or(0, |_| row.bounded);
        let spreads = row.scale.map_or_default(|scale| scale.0);
        let compared = Compared::list(&row.cohort_scores.0, spreads);
        Self {
            due,
            running: row.running,
            last: ended_at.map(|ended_at| LastComputation {
                ended_at,
                refused,
                bounded,
                compared,
            }),
            refused_since,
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
        .await?;
    standing_scale::compute_due(tenant).await
}

/// What a computation reads of an examination before it asks the kernel.
struct Started {
    /// The delivery of the examination.
    delivery: DeliveryId,
    /// The test it offers, and the number of its version.
    test: (TestId, u32),
    /// Its cohort scores.
    scores: Vec<CohortScore>,
    /// The completed attempts the scores cover.
    attempts: Attempts,
    /// Whether a result of it is released, so that nobody waits for another.
    is_released: bool,
    /// When it started, by which its end finds whether another was made due
    /// since.
    at: OffsetDateTime,
}

/// Makes the due computation of `examination`, of `tenant`: once it waits for
/// no attempt, every score is computed, and written where the result does not
/// hold it, or none when one is refused; then the computation ends, unless
/// another was made due meanwhile, which follows it. Once a result is released,
/// an entry that one would be refused for waits alone instead, unless it is
/// released itself or holds a cohort score, so that no scale leaves out a score
/// that the last counted ([`standing_scale`]).
async fn compute(tenant: &Tenant, examination: &ExaminationId) -> Result<(), TenantError> {
    let examination = *examination;
    let Some(started) = start(tenant, examination).await? else {
        return Ok(());
    };
    let client = tenant.client().await?;
    let of_test = (&started.delivery, &started.test);
    let (mut cohort, bounds) = read_cohort(
        (tenant, client),
        of_test,
        &started.scores,
        &started.attempts,
    )
    .await?;
    let may_wait =
        |attempt: &AttemptId| (started.attempts.get(attempt)).is_some_and(|made| !made.released);
    let left_out = (started.is_released)
        .then(|| cohort.leave_out_refused(may_wait))
        .flatten();
    let (waiting, waited_for) = left_out.unzip();
    let (scale, bounded, refused) = match cohort.compute(&bounds, None) {
        Ok(computed) => {
            let of = (examination, &started.attempts);
            write(tenant, client, of, computed.written).await?;
            (Some(Json(computed.scale)), computed.bounded, waited_for)
        }
        Err(refused) => (None, BTreeSet::new(), Some(refused)),
    };
    let mut transaction = tenant.begin().await?;
    examinations::lock(&mut transaction, examination).await?;
    let ended = sqlx::query(
        "UPDATE cohort_computations
         SET ended_at = now(), refusal = $2, refused_attempt = $3, scale = $4,
             started_at = NULL, due_at = NULL
         WHERE examination_id = $1 AND started_at = $5",
    )
    .bind(examination)
    .bind(refused.as_ref().map(|refused| refused.refusal))
    .bind(
        refused
            .as_ref()
            .and_then(|refused| refused.attempt.as_ref().map(AttemptId::as_str)),
    )
    .bind(scale)
    .bind(started.at)
    .execute(&mut *transaction)
    .await?;
    if ended.rows_affected() == 0 {
        // Another was made due since, or has held the examination.
        make_due(&mut transaction, &[examination]).await?;
    } else {
        scales::insert(&mut transaction, examination, started.is_released).await?;
        let waiting = waiting.unwrap_or_default();
        standing_scale::replace(&mut transaction, examination, &waiting).await?;
        let bounded: Vec<EntryId> = bounded.into_iter().collect();
        sqlx::query(
            "UPDATE entries SET cohort_score_bounded = NOT cohort_score_bounded
             WHERE examination_id = $1 AND cohort_score_bounded <> (entry_id = ANY($2))",
        )
        .bind(examination)
        .bind(bounded)
        .execute(&mut *transaction)
        .await?;
    }
    results::resume(&mut transaction, examination).await?;
    transaction.commit().await?;
    Ok(())
}

/// Starts the due computation of `examination`, of `tenant`, and returns what
/// it reads; `None`, and due no more, when the examination is no longer closed
/// with cohort scores, or while it waits for an attempt, whose completion, last
/// settlement, or score from elsewhere makes it due again.
async fn start(
    tenant: &Tenant,
    examination: ExaminationId,
) -> Result<Option<Started>, sqlx::Error> {
    let mut transaction = tenant.begin().await?;
    let found = examinations::lock(&mut transaction, examination).await?;
    let is_due: Option<bool> = sqlx::query_scalar(
        "SELECT due_at IS NOT NULL FROM cohort_computations WHERE examination_id = $1 FOR UPDATE",
    )
    .bind(examination)
    .fetch_optional(&mut *transaction)
    .await?;
    if is_due != Some(true) {
        return Ok(None);
    }
    let waits = awaits_attempts(&mut transaction, examination).await?;
    let ready = found.filter(|found| {
        found.state == ExaminationState::Closed
            && !found.settings.cohort_scores.is_empty()
            && !waits
    });
    let Some((found, delivery)) =
        ready.and_then(|found| found.delivery.clone().map(|delivery| (found, delivery)))
    else {
        sqlx::query(
            "UPDATE cohort_computations SET due_at = NULL, started_at = NULL
             WHERE examination_id = $1",
        )
        .bind(examination)
        .execute(&mut *transaction)
        .await?;
        results::resume(&mut transaction, examination).await?;
        transaction.commit().await?;
        return Ok(None);
    };
    let attempts = entries::list_completed_attempts(&mut transaction, examination, None).await?;
    let released_at = entries::load_first_release(&mut transaction, examination).await?;
    let at: OffsetDateTime = sqlx::query_scalar(
        "UPDATE cohort_computations SET started_at = now()
         WHERE examination_id = $1
         RETURNING started_at",
    )
    .bind(examination)
    .fetch_one(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(Some(Started {
        delivery,
        test: scored_by(&found),
        scores: found.settings.cohort_scores,
        attempts: by_attempt(attempts),
        is_released: released_at.is_some(),
        at,
    }))
}

fn by_attempt(attempts: Vec<CompletedAttempt>) -> Attempts {
    let attempts = attempts.into_iter();
    attempts
        .map(|attempt| (attempt.attempt.clone(), attempt))
        .collect()
}

/// What `scores` read of the results of `attempts`, of the delivery of the
/// version of the test that `of_test` names, and the bounds that the target of
/// each score declares, at its position. An attempt that the kernel holds no
/// more is left out.
async fn read_cohort<'a>(
    (tenant, client): (&Tenant, &Client),
    of_test: (&DeliveryId, &(TestId, u32)),
    scores: &'a [CohortScore],
    attempts: &Attempts,
) -> Result<(Cohort<'a>, Vec<Bounds>), RequestError> {
    let (delivery, (test, version)) = of_test;
    let structure = if scores.iter().any(|score| score.items_of.is_some()) {
        structure_of(client, (test, *version)).await?
    } else {
        None
    };
    let mut cohort = Cohort::new(scores, structure.as_ref());
    let has_ability = scores.iter().any(|score| score.method == Method::Irt2pl);
    let mut items = Items::default();
    let named: Vec<AttemptId> = attempts.keys().cloned().collect();
    for together in named.chunks(RESULTS_AT_ONCE) {
        let results = read_results(client, delivery, together).await?;
        if has_ability {
            items
                .add_of((tenant, client), (test, *version), &results)
                .await?;
        }
        for result in results {
            if let Some(attempt) = attempts.get(&result.attempt) {
                let completed = Completed {
                    entry: attempt.entry,
                    started_at: attempt.started_at,
                    terminated: attempt.terminated,
                    result,
                };
                cohort.add(completed, &items);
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
) -> Result<Vec<AttemptResult<Vec<ScoredItem>>>, RequestError> {
    let held = every_page(|cursor| async move {
        let cursor = cursor.as_ref();
        let query = ResultQuery { attempts, cursor };
        client.list_result_scores(delivery, &query).await
    });
    Ok(if_held(held.await)?.unwrap_or_default())
}

/// Writes `written` to the kernel as external scores, those of an attempt
/// together, as [`supply`] does, and keeps what the results of `attempts`, of
/// `examination`, then hold, as the follower does once it reads of their
/// revisions, which the end of the computation does not wait for.
async fn write(
    tenant: &Tenant,
    client: &Client,
    (examination, attempts): (ExaminationId, &Attempts),
    mut written: Vec<Written<'_>>,
) -> Result<(), TenantError> {
    written.sort_by_key(|written| written.attempt);
    let supplied: Vec<&[Written<'_>]> = written
        .chunk_by(|one, other| one.attempt == other.attempt)
        .collect();
    // By place: a stream whose closure takes a borrowed slice is not `Send`.
    let mut read = pin!(
        stream::iter(0..supplied.len())
            .map(async |place| {
                let result = supply(client, supplied[place]).await?;
                Ok::<_, RequestError>(result.as_ref().map(ReadOutcomes::from))
            })
            .buffer_unordered(REQUESTS_AT_ONCE)
            .try_chunks(KEPT_AT_ONCE)
    );
    while let Some(read) = read.next().await {
        let read = read.map_err(|failed| failed.1)?;
        let read: Vec<&ReadOutcomes> = read.iter().flatten().collect();
        let entries: Vec<EntryId> = read
            .iter()
            .filter_map(|read| attempts.get(read.attempt()))
            .map(|attempt| attempt.entry)
            .collect();
        let mut transaction = tenant.begin().await?;
        examinations::lock_shared(&mut transaction, examination).await?;
        entries::lock_each(&mut transaction, &entries).await?;
        let kept = entries::update_outcomes(&mut transaction, &read).await?;
        results::propagate(&mut transaction, &kept).await?;
        transaction.commit().await?;
    }
    Ok(())
}

/// Writes `written`, scores of one attempt, to the kernel as the external
/// scores of its test outcomes, and returns the result with them; `None` where
/// there are none, or the kernel holds the attempt no more. It refuses them, and
/// whoever computed them does so again, where the result has gained a revision
/// since it was read.
async fn supply(
    client: &Client,
    written: &[Written<'_>],
) -> Result<Option<AttemptResult<Vec<ScoredItem>>>, RequestError> {
    let Some(first) = written.first() else {
        return Ok(None);
    };
    let scores: Vec<SuppliedScore> = written
        .iter()
        .map(|written| SuppliedScore {
            key: None,
            outcome: written.outcome.to_owned().into(),
            value: QtiValue(
                json!({ "base": written.value.map(|value| json!({ "float": value })) }),
            ),
        })
        .collect();
    let (cause, by) = (first.read.as_bytes(), (SCORER, None));
    let read = Some(first.read);
    supply_scores(client, first.attempt, cause, by, &scores, read).await
}

/// Computes and writes the abilities of `examination`, whose results are
/// released as each attempt is completed, for its completed `attempt` alone,
/// whose responses await no mark (`specs/platform/cohort-scoring`
/// "Abilities at completion"): an ability needs no other attempt. It writes
/// none that the result holds already, and none when the computation is
/// refused, which the computation of the whole examination after its close
/// reports. It returns the result with those it wrote, `None` where it wrote
/// none.
///
/// # Errors
///
/// Returns the kernel's error, or that its credential cannot be read.
pub async fn write_abilities(
    tenant: &Tenant,
    examination: &examinations::Delivered,
    delivery: &DeliveryId,
    (attempt, entry): (&AttemptId, EntryId),
) -> Result<Option<AttemptResult<Vec<ScoredItem>>>, TenantError> {
    let scores = &examination.cohort_scores;
    if scores.is_empty() {
        return Ok(None);
    }
    let client = tenant.client().await?;
    let test = (examination.test.clone(), examination.scored_test_version);
    // Only a standardised score, which needs the cohort, reads more of it than
    // its entry.
    let attempts = by_attempt(vec![CompletedAttempt {
        entry,
        attempt: attempt.clone(),
        started_at: OffsetDateTime::UNIX_EPOCH,
        terminated: false,
        released: false,
    }]);
    let (mut cohort, bounds) =
        read_cohort((tenant, client), (delivery, &test), scores, &attempts).await?;
    let computed = cohort.compute(&bounds, None).unwrap_or_default();
    Ok(supply(client, &computed.written).await?)
}
