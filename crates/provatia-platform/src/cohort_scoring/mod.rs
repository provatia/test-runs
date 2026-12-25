//! Cohort scores: the scores an examination states over its completed
//! attempts, a standardised score or an ability, computed after it closes
//! and before its results are released, and written to the kernel as
//! external scores (design decision "Scores over a cohort are written as
//! external scores", `specs/platform/cohort-scoring`). The module owns the
//! table `cohort_computations`; an examination's row holds its settings.
//!
//! A computation is due when the examination closes, when the last of its
//! responses to mark settles or goes with an entry withdrawn, when an entry
//! that awaits its scores is reinstated, when the kernel ends its rescoring
//! or takes a corrected score, when its cohort scores change after the
//! close, and when a request asks for one. The queue's worker makes it, as
//! work of the kind [`Kind::CohortScores`], once no response of the
//! examination awaits a mark but those of cancelled results and withdrawn
//! entries: it reads the results, computes every score, and writes those the
//! results do not hold, or none when it refuses. A computation cut off
//! half-way is made again, and writes only what the first did not.

pub mod computation;
pub(crate) mod endpoints;
pub mod estimates;
pub mod settings;

use std::collections::{BTreeMap, HashMap};

use futures_util::{StreamExt, TryStreamExt, stream};
use provatia_kernel_client::{
    AttemptId, Client, DeliveryId, OutcomeScore, ProblemCode, QtiValue, ResultQuery, SupplyScores,
    TestId,
};
use provatia_service::sealing::SealingKeys;
use serde_json::json;
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;
use uuid::Uuid;

use self::computation::{Bounds, Completed, Refused, Written};
use self::settings::{CohortScore, structure_of};
use crate::database::organization_transaction;
use crate::examinations::{self, ExaminationState, entries};
use crate::id::{EntryId, ExaminationId, OrganizationId};
use crate::kernel::{
    ATTEMPTS_A_REQUEST, Kernel, REQUESTS_AT_ONCE, SCORES_A_REQUEST, TenantError, unless_refused,
};
use crate::marking;
use crate::queue::{self, Kind};

/// The scorer identifier of every cohort score the kernel takes.
pub const SCORER: &str = "cohort-scoring";

/// How long a computation holds its examination, past which a request may
/// ask for another: longer than the 50 seconds after which the queue cuts
/// its processing off.
const RUNNING_TIME: time::Duration = time::Duration::seconds(60);

/// The last computation of an examination's cohort scores.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LastComputation {
    /// When it ended.
    pub ended_at: OffsetDateTime,
    /// Why it wrote no score, if it was refused.
    pub refused: Option<Refused>,
}

/// Where the cohort scores of an examination stand.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Standing {
    /// Whether a computation is due or at work.
    pub due: bool,
    /// Whether one is at work.
    pub running: bool,
    /// The last that ended since its settings last changed, if one has.
    pub last: Option<LastComputation>,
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
    let at = OffsetDateTime::now_utc();
    let examinations: Vec<Uuid> = examinations.iter().map(|named| named.uuid()).collect();
    // A computation at work ends due no more only while `due_at` is the
    // time it was due at as it started: one made due meanwhile, which may
    // read what that one did not, changes it.
    let made: Vec<i32> = sqlx::query_scalar(
        "INSERT INTO cohort_computations (organization_id, examination_id, due_at)
         SELECT organization_id, examination_id, $2 FROM examinations
         WHERE examination_id = ANY($1) AND state = 'closed' AND cohort_scores <> '[]'
         ON CONFLICT (organization_id, examination_id)
         DO UPDATE SET due_at = EXCLUDED.due_at
         RETURNING 1",
    )
    .bind(&examinations)
    .bind(at)
    .fetch_all(&mut *transaction)
    .await?;
    if !made.is_empty() {
        queue::insert(transaction, Kind::CohortScores, at).await?;
    }
    Ok(())
}

/// As [`make_due`], for every examination of the organisation `transaction`
/// acts for.
///
/// # Errors
///
/// Returns the database's error.
pub async fn make_each_due(transaction: &mut PgConnection) -> Result<(), sqlx::Error> {
    let examinations: Vec<Uuid> = sqlx::query_scalar(
        "SELECT examination_id FROM examinations
         WHERE state = 'closed' AND cohort_scores <> '[]' ORDER BY examination_id",
    )
    .fetch_all(&mut *transaction)
    .await?;
    let examinations: Vec<ExaminationId> =
        examinations.into_iter().map(ExaminationId::from).collect();
    make_due(transaction, &examinations).await
}

/// Forgets the computations of the cohort scores of `examination`, whose
/// settings changed, or which left an entry reinstated since out, so that its
/// results await them again, and makes one due now when it is closed.
///
/// # Errors
///
/// Returns the database's error.
pub async fn restart(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM cohort_computations WHERE examination_id = $1")
        .bind(examination.uuid())
        .execute(&mut *transaction)
        .await?;
    make_due(transaction, &[examination]).await
}

/// Locks `examination` when it has cohort scores, and returns whether it has,
/// before a response to mark of it is settled or erased: of the last two at
/// once, the later sees the earlier.
///
/// # Errors
///
/// Returns the database's error.
pub async fn lock_scored(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<bool, sqlx::Error> {
    let scored: Option<i32> = sqlx::query_scalar(
        "SELECT 1 FROM examinations WHERE examination_id = $1 AND cohort_scores <> '[]'
         FOR NO KEY UPDATE",
    )
    .bind(examination.uuid())
    .fetch_optional(transaction)
    .await?;
    Ok(scored.is_some())
}

/// Makes due, now, a computation of `examination`, one of whose responses to
/// mark settled in `transaction`, which has called [`lock_scored`] before it
/// locked the response, when no attempt the scores cover awaits a mark.
///
/// # Errors
///
/// Returns the database's error.
pub async fn make_due_after_settlement(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<(), sqlx::Error> {
    if lock_scored(transaction, examination).await?
        && !awaits_marks(transaction, examination).await?
    {
        make_due(transaction, &[examination]).await?;
    }
    Ok(())
}

/// Whether an attempt the cohort scores of `examination` cover awaits a
/// mark, which a computation waits for.
async fn awaits_marks(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<bool, sqlx::Error> {
    let first = marking::list_attempts_awaiting_marks(transaction, examination, Some(1)).await?;
    Ok(!first.is_empty())
}

/// When the first computation of the organisation `transaction` acts for
/// is due, or `None` when none is.
///
/// # Errors
///
/// Returns the database's error.
pub async fn load_due(
    transaction: &mut PgConnection,
) -> Result<Option<OffsetDateTime>, sqlx::Error> {
    sqlx::query_scalar("SELECT min(due_at) FROM cohort_computations")
        .fetch_one(transaction)
        .await
}

/// Where the cohort scores of each of `examinations`, of the organisation
/// `transaction` acts for, stand; one never computed nor due is left out.
///
/// # Errors
///
/// Returns the database's error.
///
/// # Panics
///
/// Panics if the database holds a refusal this release does not name.
pub async fn list(
    transaction: &mut PgConnection,
    examinations: &[ExaminationId],
) -> Result<HashMap<ExaminationId, Standing>, sqlx::Error> {
    let examinations: Vec<Uuid> = examinations.iter().map(|named| named.uuid()).collect();
    let rows: Vec<StandingRow> = sqlx::query_as(
        "SELECT examination_id, due_at, running_until, ended_at, refusal, refused_item,
                refused_attempt
         FROM cohort_computations WHERE examination_id = ANY($1)",
    )
    .bind(&examinations)
    .fetch_all(transaction)
    .await?;
    let now = OffsetDateTime::now_utc();
    Ok(rows
        .into_iter()
        .map(|row| (ExaminationId::from(row.examination_id), row.standing(now)))
        .collect())
}

/// Whether the results of `examination`, of the organisation `transaction`
/// acts for, await its cohort scores: it states some, and no computation
/// has written them since they were last changed.
///
/// # Errors
///
/// Returns the database's error.
pub async fn load_awaited(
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
    .bind(examination.uuid())
    .fetch_optional(transaction)
    .await
    .map(|awaited| awaited.unwrap_or(false))
}

/// A computation as the database holds it.
#[derive(sqlx::FromRow)]
struct StandingRow {
    examination_id: Uuid,
    due_at: Option<OffsetDateTime>,
    running_until: Option<OffsetDateTime>,
    ended_at: Option<OffsetDateTime>,
    refusal: Option<String>,
    refused_item: Option<String>,
    refused_attempt: Option<String>,
}

impl StandingRow {
    /// Where the computations stand at `now`.
    fn standing(self, now: OffsetDateTime) -> Standing {
        let running = self.running_until.is_some_and(|until| until > now);
        Standing {
            due: self.due_at.is_some() || running,
            running,
            last: self.ended_at.map(|ended_at| LastComputation {
                ended_at,
                refused: self.refusal.map(|refusal| Refused {
                    refusal: refusal
                        .parse()
                        .expect("the database holds a refusal of cohort scores"),
                    item: self.refused_item,
                    attempt: self.refused_attempt.map(AttemptId::from),
                }),
            }),
        }
    }
}

/// Makes each computation of `organization` that is due, with a client of
/// its tenant from `kernel`, whose API credential opens with `key`. One the
/// kernel refuses to answer for is logged, and stays due for the next run.
///
/// # Errors
///
/// Returns the failure of the database, of the credential, or of the
/// kernel itself, which would fail every computation; a computation that
/// fails stays due.
pub async fn compute_due(
    pool: &PgPool,
    kernel: &Kernel,
    key: &SealingKeys,
    organization: OrganizationId,
) -> Result<(), TenantError> {
    let mut transaction = organization_transaction(pool, organization).await?;
    let due: Vec<Uuid> = sqlx::query_scalar(
        "SELECT examination_id FROM cohort_computations WHERE due_at <= $1
         ORDER BY due_at",
    )
    .bind(OffsetDateTime::now_utc())
    .fetch_all(&mut *transaction)
    .await?;
    transaction.commit().await?;
    if due.is_empty() {
        return Ok(());
    }
    let client = kernel.client(pool, key, organization).await?;
    for examination in due.into_iter().map(ExaminationId::from) {
        let done = compute(pool, &client, organization, examination).await;
        unless_refused(
            done,
            "the kernel refused a computation of cohort scores, which the next run tries again",
            ("examination", json!(examination.to_string())),
        )?;
    }
    Ok(())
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
    /// When the computation was due, as it started.
    due_at: OffsetDateTime,
    /// Until when it holds the examination, as stored, by which its end
    /// finds its own row: a change of the cohort scores replaces the row.
    running_until: OffsetDateTime,
}

/// Makes the due computation of `examination`, of `organization`, with
/// `client`: once no attempt the scores cover awaits a mark, every score is computed,
/// and written where the result does not hold it, or none when one is
/// refused; then the computation ends, due no more unless another was asked
/// for meanwhile.
async fn compute(
    pool: &PgPool,
    client: &Client,
    organization: OrganizationId,
    examination: ExaminationId,
) -> Result<(), TenantError> {
    let Some(started) = start(pool, organization, examination).await? else {
        return Ok(());
    };
    let attempts = read_results(client, &started).await?;
    let structure = if started.scores.iter().any(|score| score.items_of.is_some()) {
        let (test, version) = &started.test;
        structure_of(client, (test, *version)).await?
    } else {
        None
    };
    let bounds = bounds(client, &started.test, &started.scores).await?;
    let computed = computation::compute(&started.scores, &attempts, structure.as_ref(), &bounds);
    let refused = match computed {
        Ok(written) => {
            write(client, written).await?;
            None
        }
        Err(refused) => Some(refused),
    };
    let mut transaction = organization_transaction(pool, organization).await?;
    // A row replaced meanwhile awaits the scores as they now stand.
    sqlx::query(
        "UPDATE cohort_computations
         SET ended_at = $2, refusal = $3, refused_item = $4, refused_attempt = $5,
             running_until = NULL,
             due_at = CASE WHEN due_at = $6 THEN NULL ELSE due_at END
         WHERE examination_id = $1 AND running_until = $7",
    )
    .bind(examination.uuid())
    .bind(OffsetDateTime::now_utc())
    .bind(refused.as_ref().map(|refused| refused.refusal.name()))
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
    transaction.commit().await?;
    Ok(())
}

/// Starts the due computation of `examination`, of `organization`, and
/// returns what it reads; `None`, and due no more, when the examination is
/// no longer closed with cohort scores, or an attempt they cover awaits a
/// mark, whose settlement makes it due again.
async fn start(
    pool: &PgPool,
    organization: OrganizationId,
    examination: ExaminationId,
) -> Result<Option<Started>, sqlx::Error> {
    let mut transaction = organization_transaction(pool, organization).await?;
    let due_at: Option<OffsetDateTime> = sqlx::query_scalar(
        "SELECT due_at FROM cohort_computations WHERE examination_id = $1 FOR UPDATE",
    )
    .bind(examination.uuid())
    .fetch_optional(&mut *transaction)
    .await?
    .flatten();
    let Some(due_at) = due_at else {
        return Ok(None);
    };
    let found = examinations::load(&mut transaction, examination).await?;
    let awaits_marks = awaits_marks(&mut transaction, examination).await?;
    let ready = found.filter(|found| {
        found.state == ExaminationState::Closed && !found.cohort_scores.is_empty() && !awaits_marks
    });
    let Some((found, delivery)) =
        ready.and_then(|found| found.delivery.clone().map(|delivery| (found, delivery)))
    else {
        sqlx::query("UPDATE cohort_computations SET due_at = NULL WHERE examination_id = $1")
            .bind(examination.uuid())
            .execute(&mut *transaction)
            .await?;
        transaction.commit().await?;
        return Ok(None);
    };
    let attempts = entries::list_completed_attempts(&mut transaction, examination).await?;
    let running_until: OffsetDateTime = sqlx::query_scalar(
        "UPDATE cohort_computations SET running_until = $2 WHERE examination_id = $1
         RETURNING running_until",
    )
    .bind(examination.uuid())
    .bind(OffsetDateTime::now_utc() + RUNNING_TIME)
    .fetch_one(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(Some(Started {
        delivery,
        test: (
            TestId::from(found.test.to_string()),
            u32::try_from(found.test_version).expect("a test version is positive"),
        ),
        scores: found.cohort_scores,
        attempts: attempts
            .into_iter()
            .map(|attempt| (attempt.attempt, (attempt.entry, attempt.started_at)))
            .collect(),
        due_at,
        running_until,
    }))
}

/// The results of the completed attempts of `started`, with the scores of
/// their items, read as many as a request may name at a time; one the
/// kernel holds no more is left out.
async fn read_results(
    client: &Client,
    started: &Started,
) -> Result<Vec<Completed>, provatia_kernel_client::RequestError> {
    let named: Vec<AttemptId> = started.attempts.keys().cloned().collect();
    let mut completed = Vec::with_capacity(named.len());
    for attempts in named.chunks(ATTEMPTS_A_REQUEST) {
        let mut cursor = None;
        loop {
            let query = ResultQuery {
                attempts,
                cursor: cursor.as_ref(),
            };
            let page = client.list_result_scores(&started.delivery, &query).await?;
            completed.extend(page.data.into_iter().filter_map(|result| {
                let (entry, started_at) = *started.attempts.get(&result.attempt)?;
                Some(Completed {
                    entry,
                    started_at,
                    result,
                })
            }));
            cursor = page.next_cursor;
            if cursor.is_none() {
                break;
            }
        }
    }
    completed.sort_by(|one, other| one.result.attempt.cmp(&other.result.attempt));
    Ok(completed)
}

/// The bounds the target of each of `scores` declares, at its position, as
/// the description of the test `test` gives them.
async fn bounds(
    client: &Client,
    (test, version): &(TestId, u32),
    scores: &[CohortScore],
) -> Result<Vec<Bounds>, provatia_kernel_client::RequestError> {
    let described = client.describe_test_version(test, *version).await?;
    Ok(scores
        .iter()
        .map(|score| {
            described
                .outcome(score.target.as_str())
                .map_or((None, None), |outcome| (outcome.minimum, outcome.maximum))
        })
        .collect())
}

/// Writes `written` to the kernel as external scores, those of an attempt
/// together, as [`supply`] does.
async fn write(
    client: &Client,
    mut written: Vec<Written<'_>>,
) -> Result<(), provatia_kernel_client::RequestError> {
    written.sort_by_key(|written| written.attempt);
    let supplied: Vec<_> = written
        .chunk_by(|one, other| one.attempt == other.attempt)
        .flat_map(|of_attempt| of_attempt.chunks(SCORES_A_REQUEST))
        .map(|together| supply(client, together))
        .collect();
    stream::iter(supplied)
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
/// reports.
///
/// # Errors
///
/// Returns the kernel's error.
pub async fn write_abilities(
    client: &Client,
    examination: &examinations::Delivered,
    delivery: &DeliveryId,
    (attempt, entry): (&AttemptId, EntryId),
) -> Result<(), provatia_kernel_client::RequestError> {
    let scores = &examination.cohort_scores;
    if scores.is_empty() {
        return Ok(());
    }
    let query = ResultQuery {
        attempts: std::slice::from_ref(attempt),
        cursor: None,
    };
    let page = client.list_result_scores(delivery, &query).await?;
    let attempts: Vec<Completed> = page
        .data
        .into_iter()
        .map(|result| Completed {
            entry,
            // Only a standardised score, which needs the cohort, reads it.
            started_at: OffsetDateTime::UNIX_EPOCH,
            result,
        })
        .collect();
    if attempts.is_empty() {
        return Ok(());
    }
    let test = (examination.test.clone(), examination.test_version);
    let structure = if scores.iter().any(|score| score.items_of.is_some()) {
        structure_of(client, (&test.0, test.1)).await?
    } else {
        None
    };
    let bounds = bounds(client, &test, scores).await?;
    match computation::compute(scores, &attempts, structure.as_ref(), &bounds) {
        Ok(written) => write(client, written).await,
        Err(_) => Ok(()),
    }
}
