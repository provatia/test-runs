//! Cohort scores: the scores an examination states over its completed
//! attempts, a standardised score or an ability, computed after it closes
//! and before its results are released, and written to the kernel as
//! external scores (`specs/platform/cohort-scoring`). The module owns the
//! table `cohort_computations`; an examination's row holds its settings.
//!
//! A computation is due when the examination closes, and from then on whenever
//! what the scores are computed from, or over whom, may have changed: when an
//! attempt that the close ended is completed here, a response to mark settles
//! or awaits a mark again, an entry is given a score from elsewhere or the
//! kernel has taken it, the kernel ends a rescoring or takes a corrected
//! score, the settings change, an entry that the last left out is reinstated,
//! or, while the scores are awaited, one is withdrawn or erased; and when a
//! request asks for one. From that moment the last computation counts no more, and
//! every result of the examination awaits the next
//! ([`HeldBack`](crate::examinations::HeldBack)). The queue's worker makes it,
//! as work of the kind [`Kind::CohortScores`], once the end of every attempt is
//! known, no response of the examination awaits a mark but those of cancelled
//! results and withdrawn entries, and no score from elsewhere is on its way to
//! the kernel: it reads the results, computes every score, and writes those the
//! results do not hold, or none when it refuses. A computation cut off half-way
//! is made again, and writes only what the first did not. One that ends after
//! another was made due is followed by that one, since it may have written over
//! the scores of a later one: the kernel takes them in the order they arrive.

pub mod computation;
pub(crate) mod endpoints;
pub mod estimates;
pub(crate) mod settings;

use std::collections::{BTreeMap, HashMap};
use std::pin::pin;

use futures_util::{StreamExt, TryStreamExt, stream};
use provatia_authoring::CohortScore;
use provatia_kernel_client::{
    AttemptId, AttemptResult, Client, DeliveryId, QtiValue, RequestError, ResultQuery, ScoredItem,
    SuppliedScore, TestId,
};
use serde_json::json;
use sqlx::PgConnection;
use time::OffsetDateTime;

use self::computation::{Bounds, Cohort, Completed, Refusal, Refused, Written};
use self::settings::structure_of;
use crate::examinations::entries::{ReadOutcomes, given_scores};
use crate::examinations::offered_test::scored_by;
use crate::examinations::{self, ExaminationState, entries};
use crate::id::{EntryId, ExaminationId};
use crate::kernel::{REQUESTS_AT_ONCE, Tenant, TenantError, every_page, supply_scores};
use crate::marking;
use crate::queue::{self, Kind};
use crate::results;

/// The scorer identifier of every cohort score the kernel takes.
pub(crate) const SCORER: &str = "cohort-scoring";

/// How long a computation holds its examination, past which a request may
/// ask for another: longer than the 50 seconds after which the queue cuts
/// its processing off.
const RUNNING_TIME: time::Duration = time::Duration::seconds(60);

/// The results a computation holds at once: with the scores of 160 items of
/// four outcomes, one takes a megabyte.
const RESULTS_AT_ONCE: usize = 20;

/// The attempts whose outcomes a computation keeps in one transaction, as many
/// as a page of the kernel's events names at most.
const KEPT_AT_ONCE: usize = 100;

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
    /// The last, where it has ended and none was due since.
    pub(crate) last: Option<LastComputation>,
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
             DO UPDATE SET running_until = NULL, ended_at = NULL, refusal = NULL,
                           refused_item = NULL, refused_attempt = NULL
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
/// one they were refused for. Scores that are written stay as they are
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
                             AND computation.ended_at IS NOT NULL
                             AND computation.refusal IS NULL)",
    )
    .bind(examinations)
    .fetch_all(&mut *transaction)
    .await?;
    make_due(transaction, &awaited).await
}

/// As [`make_due`], of `examination`, to which the withdrawn `entry` comes
/// back, unless its scores are of the same computation as those of the others:
/// the last to write any ended before the withdrawal. An entry without an
/// attempt, or whose result is cancelled, has none.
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
                    SELECT FROM cohort_computations
                    WHERE examination_id = $1 AND refusal IS NULL
                      AND ended_at < (SELECT max(occurred_at) FROM entry_withdrawals
                                      WHERE entry_id = $2))",
    )
    .bind(examination)
    .bind(entry)
    .fetch_one(&mut *transaction)
    .await?;
    if is_left_out {
        make_due(transaction, &[examination]).await?;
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
    /// The examination.
    examination: ExaminationId,
    /// Its delivery.
    delivery: DeliveryId,
    /// The test it offers, and the number of its version.
    test: (TestId, u32),
    /// Its cohort scores.
    scores: Vec<CohortScore>,
    /// Each completed attempt the scores cover, by attempt, with its entry
    /// and when it started.
    attempts: BTreeMap<AttemptId, (EntryId, OffsetDateTime)>,
    /// Until when it holds the examination, as stored, by which its end finds
    /// whether another was made due since.
    running_until: OffsetDateTime,
}

/// Makes the due computation of `examination`, of `tenant`: once it waits for
/// no attempt, every score is computed, and written where the result does not
/// hold it, or none when one is refused; then the computation ends, unless
/// another was made due meanwhile, which follows it.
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
            write(tenant, client, &started, written).await?;
            None
        }
        Err(refused) => Some(refused),
    };
    let mut transaction = tenant.begin().await?;
    examinations::lock(&mut transaction, examination).await?;
    let ended = sqlx::query(
        "UPDATE cohort_computations
         SET ended_at = now(), refusal = $2, refused_item = $3, refused_attempt = $4,
             running_until = NULL, due_at = NULL
         WHERE examination_id = $1 AND running_until = $5",
    )
    .bind(examination)
    .bind(refused.as_ref().map(|refused| refused.refusal))
    .bind(refused.as_ref().and_then(|refused| refused.item.as_deref()))
    .bind(
        refused
            .as_ref()
            .and_then(|refused| refused.attempt.as_ref().map(AttemptId::as_str)),
    )
    .bind(started.running_until)
    .execute(&mut *transaction)
    .await?;
    if ended.rows_affected() == 0 {
        // Another was made due since, or has held the examination.
        make_due(&mut transaction, &[examination]).await?;
    }
    results::resume(&mut transaction, examination).await?;
    transaction.commit().await?;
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
            "UPDATE cohort_computations SET due_at = NULL, running_until = NULL
             WHERE examination_id = $1",
        )
        .bind(examination)
        .execute(&mut *transaction)
        .await?;
        results::resume(&mut transaction, examination).await?;
        transaction.commit().await?;
        return Ok(None);
    };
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
        examination,
        delivery,
        test: scored_by(&found),
        scores: found.settings.cohort_scores,
        attempts: attempts
            .into_iter()
            .map(|attempt| (attempt.attempt, (attempt.entry, attempt.started_at)))
            .collect(),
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
) -> Result<(Cohort<'a>, Vec<Bounds>), RequestError> {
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
) -> Result<Vec<AttemptResult<Vec<ScoredItem>>>, RequestError> {
    every_page(|cursor| async move {
        let cursor = cursor.as_ref();
        let query = ResultQuery { attempts, cursor };
        client.list_result_scores(delivery, &query).await
    })
    .await
}

/// Writes `written` to the kernel as external scores, those of an attempt
/// together, as [`supply`] does, and keeps what the results of the attempts of
/// `started` then hold, as the follower does once it reads of their revisions,
/// which the end of the computation does not wait for.
async fn write(
    tenant: &Tenant,
    client: &Client,
    started: &Started,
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
            .filter_map(|read| started.attempts.get(read.attempt()))
            .map(|(entry, _)| *entry)
            .collect();
        let mut transaction = tenant.begin().await?;
        examinations::lock_shared(&mut transaction, started.examination).await?;
        entries::lock_each(&mut transaction, &entries).await?;
        let kept = entries::update_outcomes(&mut transaction, &read).await?;
        results::propagate(&mut transaction, &kept).await?;
        transaction.commit().await?;
    }
    Ok(())
}

/// Writes `written`, scores of one attempt, to the kernel as the external
/// scores of its test outcomes, and returns the result with them; `None` where
/// there are none, or the kernel holds the attempt no more.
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
    let revision = first.revision.to_be_bytes();
    supply_scores(client, first.attempt, &revision, (SCORER, None), &scores).await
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
/// Returns the kernel's error.
pub async fn write_abilities(
    client: &Client,
    examination: &examinations::Delivered,
    delivery: &DeliveryId,
    (attempt, entry): (&AttemptId, EntryId),
) -> Result<Option<AttemptResult<Vec<ScoredItem>>>, RequestError> {
    let scores = &examination.cohort_scores;
    if scores.is_empty() {
        return Ok(None);
    }
    let test = (examination.test.clone(), examination.scored_test_version);
    // Only a standardised score, which needs the cohort, reads when it started.
    let attempts = BTreeMap::from([(attempt.clone(), (entry, OffsetDateTime::UNIX_EPOCH))]);
    let (mut cohort, bounds) = read_cohort(client, (delivery, &test), scores, &attempts).await?;
    let written = cohort.compute(&bounds).unwrap_or_default();
    supply(client, &written).await
}
