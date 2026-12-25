//! The attempts of entries: which each has made, which is open, and what is
//! known of each once it is completed, in the table `entry_attempts`.

use std::collections::{BTreeSet, HashMap, HashSet};

use provatia_kernel_client::{AttemptId, DeliveryId, EventActor};
use sqlx::PgConnection;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::id::{CandidateRecordId, EntryId, ExaminationId, OrganizationId};
use crate::invigilation::interventions::terminated;

provatia_api::named_values! {
    /// What the candidate of a completed attempt chose to do with its result
    /// (`specs/platform/results` "Cancelling a result").
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Choice(
        "a choice of a result",
        "What the candidate of a completed attempt chose to do with its result: keep it, or \
         cancel it, so that it is never released."
    ) {
        /// The result is kept.
        Kept = "kept",
        /// The result is cancelled, and never released.
        Cancelled = "cancelled",
    }
}

provatia_api::named_values! {
    /// How an attempt ended, by the names of the kernel's `PositionChange`.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum AttemptEnd(
        "an end of an attempt",
        "How an attempt ended: its candidate ended it, its time elapsed, staff terminated it, or \
         its examination ended, was closed, or was left by a move."
    ) {
        /// Its candidate ended it.
        Ended = "ended",
        /// Its time elapsed.
        TimeLimitElapsed = "time_limit_elapsed",
        /// Staff terminated it.
        Terminated = "terminated",
        /// Its examination ended or was closed, or its entry was moved.
        DeliveryEnded = "delivery_ended",
    }
}

/// An attempt an entry was admitted to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdmittedAttempt {
    /// The attempt, in the kernel.
    pub id: AttemptId,
    /// When the kernel started it.
    pub started_at: OffsetDateTime,
    /// Whether the kernel's event that it is completed was applied.
    pub completed: bool,
    /// What its candidate chose to do with its result, if they chose.
    pub chosen: Option<Choice>,
    /// Whether a request terminated it, the measure for misconduct.
    pub terminated: bool,
    /// Whether an item of its result kept its score in a rescoring that
    /// could not score it again.
    pub not_rescored: bool,
}

impl AdmittedAttempt {
    /// Whether its result is cancelled.
    #[must_use]
    pub(crate) fn cancelled(&self) -> bool {
        self.chosen == Some(Choice::Cancelled)
    }
}

/// Every attempt the entries of `examination` were admitted to, of the
/// organisation `transaction` acts for.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn list_attempts(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<Vec<AttemptId>, sqlx::Error> {
    let attempts: Vec<String> = sqlx::query_scalar(
        "SELECT attempt.attempt_id FROM entry_attempts AS attempt
         JOIN entries AS entry USING (organization_id, entry_id)
         WHERE entry.examination_id = $1 ORDER BY attempt.attempt_id",
    )
    .bind(examination.uuid())
    .fetch_all(transaction)
    .await?;
    Ok(attempts.into_iter().map(AttemptId::from).collect())
}

/// A completed attempt of an entry.
#[derive(Debug, Clone)]
pub(crate) struct CompletedAttempt {
    /// The entry.
    pub entry: EntryId,
    /// The attempt, in the kernel.
    pub attempt: AttemptId,
    /// When the kernel started it.
    pub started_at: OffsetDateTime,
}

/// Every completed attempt the entries of `examination` that are not
/// withdrawn were admitted to, whose result is not cancelled, of the
/// organisation `transaction` acts for.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn list_completed_attempts(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<Vec<CompletedAttempt>, sqlx::Error> {
    let rows: Vec<(Uuid, String, OffsetDateTime)> = sqlx::query_as(
        "SELECT attempt.entry_id, attempt.attempt_id, attempt.started_at
         FROM entry_attempts AS attempt JOIN entries AS entry USING (organization_id, entry_id)
         WHERE entry.examination_id = $1 AND entry.state <> 'withdrawn'
           AND attempt.completed_at IS NOT NULL
           AND attempt.chosen IS DISTINCT FROM 'cancelled'",
    )
    .bind(examination.uuid())
    .fetch_all(transaction)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(entry, attempt, started_at)| CompletedAttempt {
            entry: EntryId::from(entry),
            attempt: AttemptId::from(attempt),
            started_at,
        })
        .collect())
}

/// The attempts each of `entries`, of the organisation `transaction` acts
/// for, was admitted to, in the order they started; an entry admitted to
/// none is left out.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn list_attempts_of_each(
    transaction: &mut PgConnection,
    entries: &[EntryId],
) -> Result<HashMap<EntryId, Vec<AdmittedAttempt>>, sqlx::Error> {
    let entries: Vec<Uuid> = entries.iter().map(|entry| entry.uuid()).collect();
    let rows: Vec<AttemptRow> = sqlx::query_as(concat!(
        "SELECT entry_id, attempt_id, started_at, completed_at IS NOT NULL, chosen, ",
        terminated!("attempts"),
        ", not_rescored FROM entry_attempts AS attempts WHERE entry_id = ANY($1)
         ORDER BY started_at, attempt_id"
    ))
    .bind(&entries)
    .fetch_all(transaction)
    .await?;
    Ok(by_entry(rows))
}

/// The attempts of `examination`, of the organisation `transaction` acts for,
/// that the archive of its results holds, those of no withdrawn entry and of
/// no cancelled result, each with its candidate's record: in the order of the
/// entries' identifiers, and those of one as they started.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn list_documented_attempts(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<Vec<(AttemptId, CandidateRecordId)>, sqlx::Error> {
    let rows: Vec<(String, Uuid)> = sqlx::query_as(
        "SELECT attempt.attempt_id, entry.candidate_record_id
         FROM entries AS entry JOIN entry_attempts AS attempt USING (organization_id, entry_id)
         WHERE entry.examination_id = $1 AND entry.state <> 'withdrawn'
           AND attempt.chosen IS DISTINCT FROM 'cancelled'
         ORDER BY entry.entry_id, attempt.started_at, attempt.attempt_id",
    )
    .bind(examination.uuid())
    .fetch_all(transaction)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(attempt, record)| (attempt.into(), record.into()))
        .collect())
}

/// The attempts each entry of `examination`, of the organisation
/// `transaction` acts for, was admitted to, in the order they started; an
/// entry admitted to none is left out.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn list_attempts_of_examination(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<HashMap<EntryId, Vec<AdmittedAttempt>>, sqlx::Error> {
    let rows: Vec<AttemptRow> = sqlx::query_as(concat!(
        "SELECT attempts.entry_id, attempts.attempt_id, attempts.started_at,
                attempts.completed_at IS NOT NULL, attempts.chosen, ",
        terminated!("attempts"),
        ", attempts.not_rescored
         FROM entries JOIN entry_attempts AS attempts USING (organization_id, entry_id)
         WHERE entries.examination_id = $1
         ORDER BY attempts.started_at, attempts.attempt_id"
    ))
    .bind(examination.uuid())
    .fetch_all(transaction)
    .await?;
    Ok(by_entry(rows))
}

/// An attempt of an entry: the entry, the attempt, when it started, whether
/// it is completed, what its candidate chose to do with its result, whether
/// a request terminated it, and whether an item of it was not rescored.
type AttemptRow = (
    Uuid,
    String,
    OffsetDateTime,
    bool,
    Option<String>,
    bool,
    bool,
);

/// The attempts `rows` hold, by entry in the order of `rows`.
fn by_entry(rows: Vec<AttemptRow>) -> HashMap<EntryId, Vec<AdmittedAttempt>> {
    let mut attempts: HashMap<EntryId, Vec<AdmittedAttempt>> = HashMap::new();
    for (entry, attempt, started_at, completed, chosen, terminated, not_rescored) in rows {
        attempts
            .entry(EntryId::from(entry))
            .or_default()
            .push(AdmittedAttempt {
                id: AttemptId::from(attempt),
                started_at,
                completed,
                chosen: chosen.map(|chosen| {
                    chosen
                        .parse()
                        .expect("the database holds a choice of a result")
                }),
                terminated,
                not_rescored,
            });
    }
    attempts
}

/// Whether an attempt of an entry of `examination`, of the organisation
/// `transaction` acts for, is open.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn load_open_attempt(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM entry_attempts
                        JOIN entries USING (organization_id, entry_id)
                        WHERE examination_id = $1 AND completed_at IS NULL)",
    )
    .bind(examination.uuid())
    .fetch_one(transaction)
    .await
}

/// The completion of an attempt: which, by whom, where that is known, and
/// when the kernel completed it.
pub(crate) type CompletedInKernel<'a> = (&'a AttemptId, Option<EventActor>, OffsetDateTime);

/// Records each of `completions`, and returns the attempts that were open.
/// What the kernel completed by itself from the end of the examination on,
/// it completed for that end, and before it for the time of the attempt.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn update_completed_at(
    transaction: &mut PgConnection,
    completions: &[CompletedInKernel<'_>],
) -> Result<BTreeSet<AttemptId>, sqlx::Error> {
    let attempts: Vec<&str> = completions.iter().map(|(id, ..)| id.as_str()).collect();
    let actors: Vec<Option<&str>> = completions
        .iter()
        .map(|(_, actor, _)| {
            actor.map(|actor| match actor {
                EventActor::Candidate => "candidate",
                EventActor::Credential => "request",
                EventActor::Kernel => "kernel",
            })
        })
        .collect();
    let times: Vec<OffsetDateTime> = completions.iter().map(|(.., at)| *at).collect();
    let completed: Vec<String> = sqlx::query_scalar(
        "UPDATE entry_attempts AS attempt SET completed_at = now(),
                completed_by = CASE completion.actor
                    WHEN 'kernel' THEN CASE WHEN examination.ends_at <= completion.at
                                            THEN 'examination_end' ELSE 'time_limit' END
                    ELSE completion.actor END
         FROM unnest($1::text[], $2::text[], $3::timestamptz[]) AS completion (attempt_id, actor, at),
              entries AS entry JOIN examinations AS examination
                  USING (organization_id, examination_id)
         WHERE attempt.attempt_id = completion.attempt_id AND attempt.completed_at IS NULL
           AND entry.organization_id = attempt.organization_id AND entry.entry_id = attempt.entry_id
         RETURNING attempt.attempt_id",
    )
    .bind(&attempts)
    .bind(&actors)
    .bind(&times)
    .fetch_all(transaction)
    .await?;
    Ok(completed.into_iter().map(AttemptId::from).collect())
}

/// How the last completed attempt of `entry` ended, where it completed one and
/// that is known.
///
/// # Errors
///
/// Returns the database's error.
///
/// # Panics
///
/// Panics if the query gives an end this release does not name.
pub(crate) async fn load_last_end(
    transaction: &mut PgConnection,
    entry: EntryId,
) -> Result<Option<AttemptEnd>, sqlx::Error> {
    let end: Option<Option<String>> = sqlx::query_scalar(concat!(
        "SELECT CASE completed_by
                WHEN 'candidate' THEN 'ended'
                WHEN 'time_limit' THEN 'time_limit_elapsed'
                WHEN 'examination_end' THEN 'delivery_ended'
                WHEN 'request' THEN CASE WHEN ",
        terminated!("attempts"),
        " THEN 'terminated' ELSE 'delivery_ended' END END
         FROM entry_attempts AS attempts WHERE entry_id = $1 AND completed_at IS NOT NULL
         ORDER BY started_at DESC, attempt_id DESC LIMIT 1"
    ))
    .bind(entry.uuid())
    .fetch_optional(transaction)
    .await?;
    Ok(end
        .flatten()
        .map(|end| end.parse().expect("the query gives an end of an attempt")))
}

/// Records that the result of each of `attempts` is final, and returns those
/// of which it was not recorded before.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn update_finalized_at(
    transaction: &mut PgConnection,
    attempts: &[&AttemptId],
) -> Result<BTreeSet<AttemptId>, sqlx::Error> {
    if attempts.is_empty() {
        return Ok(BTreeSet::new());
    }
    let attempts: Vec<&str> = attempts.iter().map(|attempt| attempt.as_str()).collect();
    let finalized: Vec<String> = sqlx::query_scalar(
        "UPDATE entry_attempts SET finalized_at = now()
         WHERE attempt_id = ANY($1) AND finalized_at IS NULL
         RETURNING attempt_id",
    )
    .bind(&attempts)
    .fetch_all(transaction)
    .await?;
    Ok(finalized.into_iter().map(AttemptId::from).collect())
}

/// What is kept of the result of an attempt as of a revision.
#[derive(Debug)]
pub(crate) struct ReadOutcomes {
    /// The revision, from 1.
    pub(crate) revision: u32,
    /// Whether the result is final.
    pub(crate) is_final: bool,
    /// The numeric value of each test outcome, by identifier, which a rank
    /// compares (`specs/platform/results` "Rank").
    pub(crate) numeric: HashMap<String, f64>,
    /// The test outcomes that await a score.
    pub(crate) awaiting: Vec<String>,
    /// Whether the processing of an item, or of the test, stopped before its
    /// end, so that its outcomes are no score of the responses.
    pub(crate) processing_stopped: bool,
    /// Whether an item kept its score in a rescoring that could not score
    /// it again.
    pub(crate) not_rescored: bool,
}

/// Keeps, for each of `read`, what was read of the result of an attempt,
/// unless a later revision is kept already. A result recorded to be final
/// that a rescoring left without a score is so no more.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn update_outcomes(
    transaction: &mut PgConnection,
    read: &[(&AttemptId, &ReadOutcomes)],
) -> Result<(), sqlx::Error> {
    if read.is_empty() {
        return Ok(());
    }
    let attempts: Vec<&str> = read.iter().map(|(attempt, _)| attempt.as_str()).collect();
    let revisions: Vec<i32> = read
        .iter()
        .map(|(_, read)| i32::try_from(read.revision).unwrap_or(i32::MAX))
        .collect();
    let numeric: Vec<sqlx::types::Json<&HashMap<String, f64>>> = read
        .iter()
        .map(|(_, read)| sqlx::types::Json(&read.numeric))
        .collect();
    let awaiting: Vec<sqlx::types::Json<&Vec<String>>> = read
        .iter()
        .map(|(_, read)| sqlx::types::Json(&read.awaiting))
        .collect();
    let not_rescored: Vec<bool> = read.iter().map(|(_, read)| read.not_rescored).collect();
    let stopped: Vec<bool> = read
        .iter()
        .map(|(_, read)| read.processing_stopped)
        .collect();
    let is_final: Vec<bool> = read.iter().map(|(_, read)| read.is_final).collect();
    // An attempt read twice in a page keeps its later revision; one read
    // earlier than what is kept leaves it.
    sqlx::query(
        "UPDATE entry_attempts
         SET result_revision = read.revision, numeric_outcomes = read.scores,
             awaiting_outcomes = ARRAY(SELECT jsonb_array_elements_text(read.awaiting)),
             not_rescored = read.not_rescored, processing_stopped = read.stopped,
             finalized_at = CASE WHEN read.is_final THEN finalized_at END
         FROM (SELECT DISTINCT ON (attempt_id) *
               FROM unnest($1::text[], $2::integer[], $3::jsonb[], $4::jsonb[], $5::boolean[],
                           $6::boolean[], $7::boolean[])
                    AS read (attempt_id, revision, scores, awaiting, not_rescored, stopped, is_final)
               ORDER BY attempt_id, revision DESC) AS read
         WHERE entry_attempts.attempt_id = read.attempt_id
           AND (entry_attempts.result_revision IS NULL
                OR entry_attempts.result_revision < read.revision)",
    )
    .bind(&attempts)
    .bind(&revisions)
    .bind(&numeric)
    .bind(&awaiting)
    .bind(&not_rescored)
    .bind(&stopped)
    .bind(&is_final)
    .execute(transaction)
    .await?;
    Ok(())
}

/// Records that the result of `attempt` awaits no score of its test's
/// `outcome` any more.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn remove_awaiting_outcome(
    transaction: &mut PgConnection,
    attempt: &AttemptId,
    outcome: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE entry_attempts SET awaiting_outcomes = array_remove(awaiting_outcomes, $2)
         WHERE attempt_id = $1",
    )
    .bind(attempt.as_str())
    .bind(outcome)
    .execute(transaction)
    .await?;
    Ok(())
}

/// The entries of `examination`, of the organisation `transaction` acts for,
/// with a result, not cancelled, that awaits a test outcome no cohort score
/// of the examination targets, or whose processing stopped.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn list_awaiting_outcomes(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<HashSet<EntryId>, sqlx::Error> {
    let entries: Vec<Uuid> = sqlx::query_scalar(
        "SELECT DISTINCT attempts.entry_id
         FROM examinations
              JOIN entries USING (organization_id, examination_id)
              JOIN entry_attempts AS attempts USING (organization_id, entry_id)
         WHERE examination_id = $1 AND attempts.chosen IS DISTINCT FROM 'cancelled'
           AND (attempts.processing_stopped
                OR EXISTS (SELECT FROM unnest(attempts.awaiting_outcomes) AS awaiting (outcome)
                           WHERE NOT EXISTS (
                               SELECT FROM jsonb_array_elements(examinations.cohort_scores) AS score
                               WHERE score ->> 'target' = awaiting.outcome)))",
    )
    .bind(examination.uuid())
    .fetch_all(transaction)
    .await?;
    Ok(entries.into_iter().map(EntryId::from).collect())
}

/// Whether a result, not cancelled, of `entry`, of the organisation
/// `transaction` acts for, awaits a cohort score of its examination.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn awaits_cohort_score(
    transaction: &mut PgConnection,
    entry: EntryId,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (
             SELECT FROM entries
                  JOIN examinations USING (organization_id, examination_id)
                  JOIN entry_attempts AS attempts USING (organization_id, entry_id),
                  jsonb_array_elements(examinations.cohort_scores) AS score
             WHERE entry_id = $1 AND attempts.chosen IS DISTINCT FROM 'cancelled'
               AND score ->> 'target' = ANY (attempts.awaiting_outcomes))",
    )
    .bind(entry.uuid())
    .fetch_one(transaction)
    .await
}

/// The attempts of the organisation `transaction` acts for whose result is
/// not recorded to be final, each with whether it is completed.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn list_unfinalized_attempts(
    transaction: &mut PgConnection,
) -> Result<Vec<(AttemptId, bool)>, sqlx::Error> {
    let rows: Vec<(String, bool)> = sqlx::query_as(
        "SELECT attempt_id, completed_at IS NOT NULL FROM entry_attempts
         WHERE finalized_at IS NULL ORDER BY attempt_id",
    )
    .fetch_all(transaction)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(attempt, completed)| (AttemptId::from(attempt), completed))
        .collect())
}

/// The revision kept of each result recorded to be final of the organisation
/// `transaction` acts for, by delivery and attempt; 0 of one of which none is
/// kept.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn list_kept_revisions(
    transaction: &mut PgConnection,
) -> Result<HashMap<DeliveryId, HashMap<AttemptId, u32>>, sqlx::Error> {
    let rows: Vec<(String, String, i32)> = sqlx::query_as(
        "SELECT delivery_id, entry_attempts.attempt_id, coalesce(result_revision, 0)
         FROM entry_attempts
         JOIN entries USING (organization_id, entry_id)
         JOIN examinations USING (organization_id, examination_id)
         WHERE finalized_at IS NOT NULL AND delivery_id IS NOT NULL",
    )
    .fetch_all(transaction)
    .await?;
    let mut kept: HashMap<DeliveryId, HashMap<AttemptId, u32>> = HashMap::new();
    for (delivery, attempt, revision) in rows {
        kept.entry(DeliveryId::from(delivery))
            .or_default()
            .insert(AttemptId::from(attempt), revision.unsigned_abs());
    }
    Ok(kept)
}

/// An attempt the kernel started.
#[derive(Debug, Clone, Copy)]
pub struct StartedAttempt<'a> {
    /// The attempt.
    pub id: &'a AttemptId,
    /// When the kernel started it.
    pub started_at: OffsetDateTime,
    /// Whether the PNP document it was started with grants breaks.
    pub grants_breaks: bool,
}

/// Records `attempt` as one of the admitted entry `entry`, unless it is one of its attempts already, and
/// the attempt the kernel started last as the entry's, since two starts may
/// be recorded in another order than the kernel's. Returns the attempts the
/// entry has made and whether `attempt` was new to it; `None` when the entry
/// is not admitted.
///
/// # Errors
///
/// Returns the database's error.
pub async fn insert_attempt(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    entry: EntryId,
    attempt: StartedAttempt<'_>,
) -> Result<Option<(i64, bool)>, sqlx::Error> {
    let started = sqlx::query(
        "UPDATE entries SET attempt_id = $2 WHERE entry_id = $1 AND state = 'admitted'",
    )
    .bind(entry.uuid())
    .bind(attempt.id.as_str())
    .execute(&mut *transaction)
    .await?;
    if started.rows_affected() == 0 {
        return Ok(None);
    }
    let inserted = sqlx::query(
        "INSERT INTO entry_attempts
           (organization_id, attempt_id, entry_id, started_at, grants_breaks)
         VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (organization_id, attempt_id) DO NOTHING",
    )
    .bind(organization.uuid())
    .bind(attempt.id.as_str())
    .bind(entry.uuid())
    .bind(attempt.started_at)
    .bind(attempt.grants_breaks)
    .execute(&mut *transaction)
    .await?
    .rows_affected()
        == 1;
    // Read once the entry is locked, by which another record of a start has
    // ended.
    let (attempts, last): (i64, String) = sqlx::query_as(
        "SELECT count(*), (array_agg(attempt_id ORDER BY started_at DESC))[1]
         FROM entry_attempts WHERE entry_id = $1",
    )
    .bind(entry.uuid())
    .fetch_one(&mut *transaction)
    .await?;
    if last != attempt.id.as_str() {
        sqlx::query("UPDATE entries SET attempt_id = $2 WHERE entry_id = $1")
            .bind(entry.uuid())
            .bind(&last)
            .execute(transaction)
            .await?;
    }
    Ok(Some((attempts, inserted)))
}

/// Those of `attempts`, of the organisation `transaction` acts for, that
/// were started with a PNP document that grants breaks.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn list_granting_breaks(
    transaction: &mut PgConnection,
    attempts: &[AttemptId],
) -> Result<BTreeSet<AttemptId>, sqlx::Error> {
    let attempts: Vec<&str> = attempts.iter().map(AttemptId::as_str).collect();
    let granting: Vec<String> = sqlx::query_scalar(
        "SELECT attempt_id FROM entry_attempts WHERE attempt_id = ANY($1) AND grants_breaks",
    )
    .bind(attempts)
    .fetch_all(transaction)
    .await?;
    Ok(granting.into_iter().map(AttemptId::from).collect())
}

/// Records `choice` as what the candidate of the attempt `attempt` chose to
/// do with its result.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn update_chosen(
    transaction: &mut PgConnection,
    attempt: &AttemptId,
    choice: Choice,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE entry_attempts SET chosen = $2, chosen_at = now() WHERE attempt_id = $1")
        .bind(attempt.as_str())
        .bind(choice.name())
        .execute(transaction)
        .await?;
    Ok(())
}
