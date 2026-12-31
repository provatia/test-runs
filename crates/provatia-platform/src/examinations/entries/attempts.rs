//! The attempts of entries: which each has made, which is open, and what is
//! known of each once it is completed, in the table `entry_attempts`.

use std::collections::{BTreeSet, HashMap};

use provatia_api::fingerprint;
use provatia_kernel_client::{
    AttemptId, AttemptResult, DeliveryId, QtiIdentifier, ResultStatus, ScoredItem, Silence,
};
use sqlx::PgConnection;
use time::OffsetDateTime;

use crate::examinations::held_back;
use crate::id::{EntryId, ExaminationId, OrganizationId};
use crate::invigilation::interventions::terminated;
use crate::queue::{self, Kind};
use crate::results::ranks;

provatia_api::named_values! {
    /// What the candidate of a completed attempt chose to do with its result
    /// (`specs/platform/results-release` "Cancelling a result").
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) enum Choice(
        "a choice of a result",
        "What the candidate of a completed attempt chose to do with its result."
    ) {
        /// The result is kept.
        Kept = "kept",
        /// The result is cancelled, and is not released.
        Cancelled = "cancelled",
    }
}

provatia_api::named_values! {
    /// How an attempt ended, by the names of the kernel's `PositionChange`
    /// (`specs/platform/candidate-interface` "End of the attempt").
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) enum AttemptEnd("an end of an attempt", "How an attempt ended.") {
        /// Its candidate ended it.
        Ended = "ended",
        /// Its time elapsed.
        TimeLimitElapsed = "time_limit_elapsed",
        /// Staff terminated it.
        Terminated = "terminated",
        /// Its examination ended or was closed, or its entry was moved.
        DeliveryEnded = "delivery_ended",
        /// The CAT engine of its last section gave no more items.
        SectionEnded = "section_ended",
        /// The CAT engine of its last section failed for too long.
        SectionCutShort = "section_cut_short",
    }
}

impl AttemptEnd {
    /// `end` as the kernel gives it, unless this release does not know it.
    pub(crate) fn of_kernel(end: provatia_kernel_client::AttemptEnd) -> Option<Self> {
        use provatia_kernel_client::AttemptEnd as End;
        match end {
            End::Ended => Some(Self::Ended),
            End::TimeLimitElapsed => Some(Self::TimeLimitElapsed),
            End::Terminated => Some(Self::Terminated),
            End::DeliveryEnded => Some(Self::DeliveryEnded),
            End::SectionEnded => Some(Self::SectionEnded),
            End::SectionCutShort => Some(Self::SectionCutShort),
            _ => None,
        }
    }
}

/// The condition that the entry of an attempt named `$attempt`, a row of
/// `entry_attempts`, was given a score that is on its way to the kernel
/// ([`given_scores`](super::given_scores)).
macro_rules! awaits_given {
    ($attempt:literal) => {
        concat!(
            "EXISTS (SELECT FROM entries AS given WHERE given.entry_id = ",
            $attempt,
            ".entry_id AND given.outcomes_due_at IS NOT NULL)"
        )
    };
}

/// The condition that the cohort scores of the entry of an attempt named
/// `$attempt`, a row of `entry_attempts`, are to be computed again by the scale
/// that stands, and that `$when` holds of when they are due
/// ([`standing_scale`](crate::cohort_scoring::standing_scale)).
macro_rules! awaits_scale {
    ($attempt:literal, $when:literal) => {
        concat!(
            "EXISTS (SELECT FROM entries AS scaled WHERE scaled.entry_id = ",
            $attempt,
            ".entry_id AND scaled.cohort_scores_due_at ",
            $when,
            ")"
        )
    };
}

/// The condition that what the kernel holds of the result of an attempt named
/// `$attempt`, a row of `entry_attempts`, counts: no response of it is reopened
/// ([`reopened`](crate::marking::reopened)), nor its entry given a score that
/// the kernel has yet to take, nor due another cohort score.
macro_rules! counts {
    ($attempt:literal) => {
        concat!(
            "(NOT EXISTS (
                 SELECT FROM responses AS response WHERE response.attempt_id = ",
            $attempt,
            ".attempt_id AND ",
            crate::marking::reopened!(),
            ") AND NOT ",
            crate::examinations::entries::awaits_given!($attempt),
            " AND NOT ",
            crate::examinations::entries::awaits_scale!($attempt, "IS NOT NULL"),
            ")"
        )
    };
}

/// The condition that the result of an attempt named `$attempt`, a row of
/// `entry_attempts`, is final: the kernel said so, and what it holds counts.
macro_rules! is_final {
    ($attempt:literal) => {
        concat!(
            "(",
            $attempt,
            ".finalized_at IS NOT NULL AND ",
            crate::examinations::entries::counts!($attempt),
            ")"
        )
    };
}
pub(crate) use {awaits_given, awaits_scale, counts, is_final};

/// An attempt an entry was admitted to.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each holds of an attempt or not, apart from the others"
)]
pub(crate) struct AdmittedAttempt {
    /// The attempt, in the kernel.
    #[sqlx(rename = "attempt_id", try_from = "String")]
    pub(crate) id: AttemptId,
    /// When the kernel started it.
    pub(crate) started_at: OffsetDateTime,
    /// Whether the kernel's event that it is completed was applied.
    pub(crate) completed: bool,
    /// What its candidate chose to do with its result, if they chose.
    pub(crate) chosen: Option<Choice>,
    /// Whether its result is cancelled and holds other scores than those it was
    /// cancelled on, so that its candidate may choose again.
    pub(crate) reopened: bool,
    /// Whether a request terminated it, the measure for misconduct.
    pub(crate) terminated: bool,
    /// Whether its result, or an item of it, kept its score in a rescoring
    /// that could not score it again.
    pub(crate) not_rescored: bool,
    /// What its result waits for.
    #[sqlx(flatten)]
    pub(crate) unsettled: Unsettled,
}

/// What the result of an attempt waits for, as the assessment platform holds
/// it ([`Standing`](crate::results::Standing)).
#[derive(Debug, Clone, Default, PartialEq, Eq, sqlx::FromRow)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each says one thing it waits for, apart from the others"
)]
pub(crate) struct Unsettled {
    /// Whether a response to mark of it is not settled.
    pub(crate) awaits_mark: bool,
    /// The key of each item whose response is reopened
    /// ([`reopened`](crate::marking::reopened)), so that the score the kernel
    /// holds of it does not count.
    pub(crate) reopened_items: Vec<String>,
    /// The test outcomes it awaited when it was last read.
    pub(crate) awaiting_outcomes: Vec<String>,
    /// Whether its entry was given a score from elsewhere that is on its way
    /// to the kernel, so that the result holds another, or none.
    pub(crate) awaits_given: bool,
    /// Whether the cohort scores of its entry are to be computed again by the
    /// scale that stands, so that those it holds count no more.
    pub(crate) awaits_scale: bool,
    /// Whether it lacked, when it was last read, what nobody is asked to
    /// score: the processing of an item, or of the test, had stopped before its
    /// end, or the kernel could not read an answer that the test scores.
    pub(crate) processing_stopped: bool,
}

impl AdmittedAttempt {
    /// Whether its result is cancelled.
    pub(crate) fn cancelled(&self) -> bool {
        self.chosen == Some(Choice::Cancelled)
    }
}

/// Every attempt the entries of `examination` were admitted to whose completion
/// the follower of the kernel's events has yet to apply, of the organisation
/// `transaction` acts for: one that is open, and one that a move has recorded
/// as completed before the kernel completes it, of which no result is kept yet.
pub(crate) async fn list_unfollowed_attempts(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<Vec<AttemptId>, sqlx::Error> {
    let attempts: Vec<String> = sqlx::query_scalar(
        "SELECT attempt.attempt_id FROM entry_attempts AS attempt
         JOIN entries AS entry USING (organization_id, entry_id)
         WHERE entry.examination_id = $1
           AND (attempt.completed_at IS NULL OR attempt.result_revision IS NULL)
         ORDER BY attempt.attempt_id",
    )
    .bind(examination)
    .fetch_all(transaction)
    .await?;
    Ok(attempts.into_iter().map(AttemptId::from).collect())
}

/// A completed attempt of an entry.
#[derive(Debug, Clone, sqlx::FromRow)]
pub(crate) struct CompletedAttempt {
    /// The entry.
    #[sqlx(rename = "entry_id")]
    pub(crate) entry: EntryId,
    /// The attempt, in the kernel.
    #[sqlx(rename = "attempt_id", try_from = "String")]
    pub(crate) attempt: AttemptId,
    /// When the kernel started it.
    pub(crate) started_at: OffsetDateTime,
    /// Whether a request terminated it, the measure for misconduct.
    pub(crate) terminated: bool,
    /// Whether the entry's results are released.
    pub(crate) released: bool,
}

/// Every completed attempt the entries of `examination` that are not
/// withdrawn, or `entry` alone, were admitted to, whose result is not
/// cancelled, of the organisation `transaction` acts for.
pub(crate) async fn list_completed_attempts(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    entry: Option<EntryId>,
) -> Result<Vec<CompletedAttempt>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT attempt.entry_id, attempt.attempt_id, attempt.started_at, ",
        terminated!("attempt"),
        " AS terminated, entry.released_at IS NOT NULL AS released
         FROM entry_attempts AS attempt JOIN entries AS entry USING (organization_id, entry_id)
         WHERE entry.examination_id = $1 AND entry.state <> 'withdrawn'
           AND attempt.completed_at IS NOT NULL
           AND attempt.chosen IS DISTINCT FROM 'cancelled'
           AND ($2 IS NULL OR entry.entry_id = $2)",
    ))
    .bind(examination)
    .bind(entry)
    .fetch_all(transaction)
    .await
}

/// The columns of an [`AdmittedAttempt`] of the attempt named `$attempt`, a row
/// of `entry_attempts`.
macro_rules! admitted_columns {
    ($attempt:literal) => {
        concat!(
            $attempt,
            ".attempt_id, ",
            $attempt,
            ".started_at, ",
            $attempt,
            ".completed_at IS NOT NULL AS completed, ",
            $attempt,
            ".chosen, ",
            // Compared to 8 decimals, as `decimals::settled` has it. One that
            // awaits a score holds no value.
            $attempt,
            ".chosen = 'cancelled' AND EXISTS (
                 SELECT FROM jsonb_each_text(",
            $attempt,
            ".cancelled_values) AS read (outcome, value)
                 WHERE read.outcome <> ALL (",
            $attempt,
            ".awaiting_outcomes)
                   AND round(read.value::numeric, 8)
                       <> round((",
            $attempt,
            ".numeric_outcomes ->> read.outcome)::numeric, 8)) AS reopened, ",
            crate::invigilation::interventions::terminated!($attempt),
            " AS terminated, ",
            $attempt,
            ".not_rescored, ",
            $attempt,
            ".awaiting_outcomes, ",
            $attempt,
            ".processing_stopped, ",
            crate::examinations::entries::awaits_given!($attempt),
            " AS awaits_given, ",
            crate::examinations::entries::awaits_scale!($attempt, "IS NOT NULL"),
            " AS awaits_scale,
             EXISTS (SELECT FROM responses AS response
                     WHERE response.attempt_id = ",
            $attempt,
            ".attempt_id AND response.state <> 'settled') AS awaits_mark,
             ARRAY(SELECT response.item_key FROM responses AS response
                   WHERE response.attempt_id = ",
            $attempt,
            ".attempt_id AND ",
            crate::marking::reopened!(),
            ") AS reopened_items"
        )
    };
}
pub(crate) use admitted_columns;

/// The attempts `entry`, of the organisation `transaction` acts for, was
/// admitted to, in the order they started.
pub(crate) async fn list_attempts_of(
    transaction: &mut PgConnection,
    entry: EntryId,
) -> Result<Vec<AdmittedAttempt>, sqlx::Error> {
    let mut attempts = list_attempts_of_each(transaction, &[entry]).await?;
    Ok(attempts.remove(&entry).unwrap_or_default())
}

/// An attempt and its entry.
#[derive(sqlx::FromRow)]
struct AttemptOfEntry {
    #[sqlx(rename = "entry_id")]
    entry: EntryId,
    #[sqlx(flatten)]
    attempt: AdmittedAttempt,
}

/// The attempts each of `entries`, of the organisation `transaction` acts
/// for, was admitted to, in the order they started; an entry admitted to
/// none is left out.
pub(crate) async fn list_attempts_of_each(
    transaction: &mut PgConnection,
    entries: &[EntryId],
) -> Result<HashMap<EntryId, Vec<AdmittedAttempt>>, sqlx::Error> {
    let rows: Vec<AttemptOfEntry> = sqlx::query_as(concat!(
        "SELECT entry_id, ",
        admitted_columns!("attempts"),
        " FROM entry_attempts AS attempts WHERE entry_id = ANY($1)
         ORDER BY started_at, attempt_id"
    ))
    .bind(entries)
    .fetch_all(transaction)
    .await?;
    let mut attempts: HashMap<EntryId, Vec<AdmittedAttempt>> = HashMap::new();
    for AttemptOfEntry { entry, attempt } in rows {
        attempts.entry(entry).or_default().push(attempt);
    }
    Ok(attempts)
}

/// An attempt whose answers are written once it is completed, and whose it is.
#[derive(Debug, sqlx::FromRow)]
pub(crate) struct AnsweredAttempt {
    /// The attempt.
    #[sqlx(flatten)]
    pub(crate) attempt: AdmittedAttempt,
    /// Its place among those of its entry, from 1.
    pub(crate) number: i64,
    /// The candidate's reference.
    pub(crate) reference: String,
    /// The candidate's name.
    pub(crate) name: String,
}

/// The attempts of `examination`, of the organisation `transaction` acts for,
/// but those of a withdrawn entry and those whose result is cancelled: in the
/// order of the candidates' references, and those of one as they started. One
/// in progress is among them, as the kernel may have completed it since.
pub(crate) async fn list_answered_attempts(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<Vec<AnsweredAttempt>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT record.reference, record.name, attempt.number, ",
        admitted_columns!("attempt"),
        " FROM entries AS entry
             JOIN candidate_records AS record USING (organization_id, candidate_record_id)
             CROSS JOIN LATERAL (
                 SELECT made.*, row_number() OVER (ORDER BY started_at, attempt_id) AS number
                 FROM entry_attempts AS made WHERE made.entry_id = entry.entry_id) AS attempt
         WHERE entry.examination_id = $1 AND entry.state <> 'withdrawn'
           AND attempt.chosen IS DISTINCT FROM 'cancelled'
         ORDER BY record.reference COLLATE \"C\", attempt.number"
    ))
    .bind(examination)
    .fetch_all(transaction)
    .await
}

/// Whether an attempt of an entry of `examination`, of the organisation
/// `transaction` acts for, has started.
pub(crate) async fn load_any_started(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM entry_attempts
                        JOIN entries USING (organization_id, entry_id)
                        WHERE examination_id = $1)",
    )
    .bind(examination)
    .fetch_one(transaction)
    .await
}

/// Whether an attempt of an entry of `examination`, of the organisation
/// `transaction` acts for, is open.
pub(crate) async fn load_open_attempt(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM entry_attempts
                        JOIN entries USING (organization_id, entry_id)
                        WHERE examination_id = $1 AND completed_at IS NULL)",
    )
    .bind(examination)
    .fetch_one(transaction)
    .await
}

/// The completion of an attempt: which, how it ended, and when, the last two
/// where they are known.
type CompletedAs<'a> = (&'a AttemptId, Option<AttemptEnd>, Option<OffsetDateTime>);

/// Records each of `completions`, one without a time as of now, and returns the
/// attempts that were open.
pub(crate) async fn update_completed_at(
    transaction: &mut PgConnection,
    completions: &[CompletedAs<'_>],
) -> Result<BTreeSet<AttemptId>, sqlx::Error> {
    let attempts: Vec<&str> = completions.iter().map(|(id, ..)| id.as_str()).collect();
    let ends: Vec<Option<AttemptEnd>> = completions.iter().map(|(_, end, _)| *end).collect();
    let times: Vec<Option<OffsetDateTime>> = completions.iter().map(|(.., at)| *at).collect();
    let completed: Vec<String> = sqlx::query_scalar(
        "UPDATE entry_attempts AS attempt SET completed_at = coalesce(completion.at, now()),
                attempt_end = completion.attempt_end
         FROM unnest($1::text[], $2::text[], $3::timestamptz[])
              AS completion (attempt_id, attempt_end, at)
         WHERE attempt.attempt_id = completion.attempt_id AND attempt.completed_at IS NULL
         RETURNING attempt.attempt_id",
    )
    .bind(&attempts)
    .bind(&ends)
    .bind(&times)
    .fetch_all(transaction)
    .await?;
    Ok(completed.into_iter().map(AttemptId::from).collect())
}

/// Keeps the times in which nothing was heard of the candidate of each of
/// `told`.
pub(crate) async fn update_silences(
    transaction: &mut PgConnection,
    told: &[(&AttemptId, &[Silence])],
) -> Result<(), sqlx::Error> {
    let (attempts, silences): (Vec<&str>, Vec<_>) = told
        .iter()
        .filter(|(_, silences)| !silences.is_empty())
        .map(|(attempt, silences)| (attempt.as_str(), sqlx::types::Json(silences)))
        .unzip();
    if attempts.is_empty() {
        return Ok(());
    }
    sqlx::query(
        "UPDATE entry_attempts AS attempt SET silences = told.silences
         FROM unnest($1::text[], $2::jsonb[]) AS told (attempt_id, silences)
         WHERE attempt.attempt_id = told.attempt_id",
    )
    .bind(attempts)
    .bind(silences)
    .execute(transaction)
    .await?;
    Ok(())
}

/// The times in which nothing was heard of the candidates of `entries` in
/// their completed attempts, in no order.
pub(crate) async fn list_silences(
    transaction: &mut PgConnection,
    entries: &[EntryId],
) -> Result<Vec<(EntryId, AttemptId, Silence)>, sqlx::Error> {
    let rows: Vec<(EntryId, String, sqlx::types::Json<Silence>)> = sqlx::query_as(
        "SELECT entry_id, attempt_id, silence
         FROM entry_attempts, jsonb_array_elements(silences) AS silence
         WHERE entry_id = ANY($1)",
    )
    .bind(entries)
    .fetch_all(transaction)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(entry, attempt, silence)| (entry, AttemptId::from(attempt), silence.0))
        .collect())
}

/// How the last completed attempt of `entry` ended, where it completed one and
/// that is known. The close of an examination terminates its attempts too, and
/// is told as the end of the examination.
pub(crate) async fn load_last_end(
    transaction: &mut PgConnection,
    entry: EntryId,
) -> Result<Option<AttemptEnd>, sqlx::Error> {
    let end: Option<Option<AttemptEnd>> = sqlx::query_scalar(concat!(
        "SELECT CASE WHEN attempt_end = 'terminated' AND NOT ",
        terminated!("attempts"),
        " THEN 'delivery_ended' ELSE attempt_end END
         FROM entry_attempts AS attempts WHERE entry_id = $1 AND completed_at IS NOT NULL
         ORDER BY started_at DESC, attempt_id DESC LIMIT 1"
    ))
    .bind(entry)
    .fetch_optional(transaction)
    .await?;
    Ok(end.flatten())
}

/// The attempts of `entries` that a close on request ended, each with its
/// entry and its end, in no order: a request completed it that was no
/// intervention, neither for misconduct nor for a move.
pub(crate) async fn list_ended_by_close(
    transaction: &mut PgConnection,
    entries: &[EntryId],
) -> Result<Vec<(EntryId, AttemptId, OffsetDateTime)>, sqlx::Error> {
    let ended: Vec<(EntryId, String, OffsetDateTime)> = sqlx::query_as(
        "SELECT entry_id, attempt_id, completed_at FROM entry_attempts AS attempt
         WHERE entry_id = ANY($1) AND attempt_end = 'terminated' AND NOT EXISTS (
             SELECT FROM interventions AS asked
             WHERE asked.entry_id = attempt.entry_id AND asked.attempt_id = attempt.attempt_id
               AND asked.kind = 'termination')",
    )
    .bind(entries)
    .fetch_all(transaction)
    .await?;
    Ok(ended
        .into_iter()
        .map(|(entry, attempt, at)| (entry, AttemptId::from(attempt), at))
        .collect())
}

/// What is kept of the result of an attempt as of a revision.
#[derive(Debug)]
pub(crate) struct ReadOutcomes {
    /// The attempt.
    attempt: AttemptId,
    /// The revision, from 1.
    revision: u32,
    /// Whether the result is final.
    is_final: bool,
    /// The numeric value of each test outcome that rests on no score still
    /// awaited, by identifier, which a rank compares (`specs/platform/ranks`
    /// "Rank").
    numeric: HashMap<String, f64>,
    /// A digest of every outcome of the test and of its items.
    digest: Vec<u8>,
    /// The test outcomes that await a score.
    awaiting: Vec<String>,
    /// Whether its outcomes are no score of the responses though it may await
    /// none: the processing of an item, or of the test, stopped before its end,
    /// or the kernel could not read an answer that the test scores.
    processing_stopped: bool,
    /// Whether a rescoring left a score as it was: that of an item it could
    /// not score again, or one that a CAT engine computed.
    scores_left: bool,
    /// The sections that a failure of their CAT engine cut short.
    sections_cut_short: Vec<String>,
}

impl ReadOutcomes {
    /// The attempt.
    pub(crate) fn attempt(&self) -> &AttemptId {
        &self.attempt
    }
}

impl From<&AttemptResult<Vec<ScoredItem>>> for ReadOutcomes {
    fn from(result: &AttemptResult<Vec<ScoredItem>>) -> Self {
        let items: Vec<_> = (result.items.iter())
            .map(|item| (&item.key, &item.outcomes))
            .collect();
        let outcomes = (&result.test_outcomes, items, &result.unopened_items);
        let outcomes = serde_json::to_vec(&outcomes).expect("outcomes are written as JSON");
        let mut numeric = ranks::numeric_outcomes(&result.test_outcomes);
        for unsettled in &result.unsettled_outcomes {
            numeric.remove(unsettled.as_str());
        }
        let is_final = result.status == ResultStatus::Final;
        let of_items = result.items.iter().map(|item| &item.awaiting_scores);
        let mut awaited = of_items.chain([&result.awaiting_scores]);
        Self {
            attempt: result.attempt.clone(),
            revision: result.revision,
            is_final,
            numeric,
            digest: fingerprint("outcomes of a result", &[&outcomes]),
            awaiting: names(&result.awaiting_scores),
            processing_stopped: result.outcome_processing_stopped
                || (result.items.iter()).any(|item| item.stopped_processing.is_some())
                || !is_final && awaited.all(Vec::is_empty),
            scores_left: !result.outdated_outcomes.is_empty()
                || result.items.iter().any(|item| item.left_out.is_some()),
            sections_cut_short: names(&result.sections_cut_short),
        }
    }
}

/// `identifiers`, as text.
fn names(identifiers: &[QtiIdentifier]) -> Vec<String> {
    identifiers
        .iter()
        .map(|identifier| identifier.as_str().to_owned())
        .collect()
}

/// Keeps each of `read`, unless a later revision of its result is kept already,
/// and returns the examination and the entry of each result of which it did. An
/// entry that holds another score from elsewhere than the result is due to send
/// its own ([`given_scores`](super::given_scores)).
///
/// Whoever has the kernel take a score of a result keeps what the kernel
/// answers, in the transaction that says so, and the follower what it reads
/// after each of its events, whichever comes first.
pub(crate) async fn update_outcomes(
    transaction: &mut PgConnection,
    read: &[&ReadOutcomes],
) -> Result<Vec<(ExaminationId, EntryId)>, sqlx::Error> {
    if read.is_empty() {
        return Ok(Vec::new());
    }
    let attempts: Vec<&str> = read.iter().map(|read| read.attempt.as_str()).collect();
    let revisions: Vec<i32> = read
        .iter()
        .map(|read| i32::try_from(read.revision).unwrap_or(i32::MAX))
        .collect();
    let numeric: Vec<sqlx::types::Json<&HashMap<String, f64>>> = read
        .iter()
        .map(|read| sqlx::types::Json(&read.numeric))
        .collect();
    let awaiting: Vec<sqlx::types::Json<&Vec<String>>> = read
        .iter()
        .map(|read| sqlx::types::Json(&read.awaiting))
        .collect();
    let scores_left: Vec<bool> = read.iter().map(|read| read.scores_left).collect();
    let stopped: Vec<bool> = read.iter().map(|read| read.processing_stopped).collect();
    let is_final: Vec<bool> = read.iter().map(|read| read.is_final).collect();
    let cut_short: Vec<sqlx::types::Json<&Vec<String>>> = read
        .iter()
        .map(|read| sqlx::types::Json(&read.sections_cut_short))
        .collect();
    let digests: Vec<&[u8]> = read.iter().map(|read| read.digest.as_slice()).collect();
    // An attempt read twice in a page keeps its later revision; one read
    // earlier than what is kept leaves it.
    let kept: Vec<(ExaminationId, EntryId, Option<OffsetDateTime>)> = sqlx::query_as(
        "WITH kept AS (
             UPDATE entry_attempts
             SET result_revision = read.revision, numeric_outcomes = read.scores,
                 awaiting_outcomes = ARRAY(SELECT jsonb_array_elements_text(read.awaiting)),
                 scores_left = read.scores_left, processing_stopped = read.stopped,
                 sections_cut_short = ARRAY(SELECT jsonb_array_elements_text(read.cut_short)),
                 finalized_at = CASE WHEN read.is_final THEN coalesce(finalized_at, now()) END,
                 outcomes_digest = read.digest
             FROM (SELECT DISTINCT ON (attempt_id) *
                   FROM unnest($1::text[], $2::integer[], $3::jsonb[], $4::jsonb[], $5::boolean[],
                               $6::boolean[], $7::boolean[], $8::jsonb[], $9::bytea[])
                        AS read (attempt_id, revision, scores, awaiting, scores_left, stopped,
                                 is_final, cut_short, digest)
                   ORDER BY attempt_id, revision DESC) AS read
             WHERE entry_attempts.attempt_id = read.attempt_id
               AND (entry_attempts.result_revision IS NULL
                    OR entry_attempts.result_revision < read.revision)
             RETURNING entry_id, scores, awaiting
         ), due AS (
             UPDATE entries AS entry SET outcomes_due_at = now()
             FROM kept
             WHERE entry.entry_id = kept.entry_id
               AND EXISTS (SELECT FROM jsonb_each(entry.outcomes) AS given (outcome, score)
                           WHERE kept.awaiting ? outcome
                              OR kept.scores -> outcome IS DISTINCT FROM
                                 coalesce(score #> '{value,base,float}',
                                          score #> '{value,base,integer}'))
             RETURNING entry.entry_id, entry.outcomes_due_at
         )
         SELECT DISTINCT examination_id, entry_id, due.outcomes_due_at
         FROM kept JOIN entries USING (entry_id) LEFT JOIN due USING (entry_id)",
    )
    .bind(&attempts)
    .bind(&revisions)
    .bind(&numeric)
    .bind(&awaiting)
    .bind(&scores_left)
    .bind(&stopped)
    .bind(&is_final)
    .bind(&cut_short)
    .bind(&digests)
    .fetch_all(&mut *transaction)
    .await?;
    if let Some(due_at) = kept.iter().find_map(|(.., due_at)| *due_at) {
        queue::insert(transaction, Kind::GivenScores, due_at).await?;
    }
    Ok(kept
        .into_iter()
        .map(|(examination, entry, _)| (examination, entry))
        .collect())
}

/// A result of which the event log is to say what has become of it.
#[derive(Debug, sqlx::FromRow)]
pub(crate) struct ToldResult {
    /// The organisation whose log it is.
    #[sqlx(rename = "organization_id")]
    pub(crate) organization: OrganizationId,
    /// The examination of its entry.
    #[sqlx(rename = "examination_id")]
    pub(crate) examination: ExaminationId,
    /// Its entry.
    #[sqlx(rename = "entry_id")]
    pub(crate) entry: EntryId,
    /// Its attempt.
    #[sqlx(rename = "attempt_id")]
    pub(crate) attempt: String,
    /// The revision of it that is kept, from 1.
    #[sqlx(rename = "result_revision")]
    pub(crate) revision: i32,
    /// Whether the log's last word of it was that it is final: it holds other
    /// outcomes since, or awaits a score again. It is final otherwise, for the
    /// first time or again.
    pub(crate) was_final: bool,
}

/// The statement of [`update_told`], for the entries `entry` that `$which`
/// selects.
macro_rules! telling {
    ($which:literal) => {
        concat!(
            "WITH examined AS MATERIALIZED (
                 SELECT examination_id, ",
            held_back!("examination"),
            " AS held_back
                 FROM examinations AS examination WHERE examination_id = ANY($1)
             ), standing AS (
                 SELECT attempt.attempt_id, entry.examination_id,
                        attempt.told_digest IS NOT NULL AS was_final,
                        CASE WHEN examined.held_back IS NULL AND ",
            is_final!("attempt"),
            " THEN attempt.outcomes_digest END AS digest
                 FROM examined
                      JOIN entries AS entry USING (examination_id)
                      JOIN entry_attempts AS attempt USING (organization_id, entry_id)
                 WHERE ",
            $which,
            "(examined.held_back IS NULL OR examined.held_back = 'cohort_scores')
                   AND attempt.chosen IS DISTINCT FROM 'cancelled'
                   AND NOT ",
            crate::examinations::entries::awaits_given!("attempt"),
            " AND NOT ",
            crate::examinations::entries::awaits_scale!("attempt", "< 'infinity'"),
            "
                   AND NOT EXISTS (SELECT FROM responses AS response
                                   WHERE response.attempt_id = attempt.attempt_id
                                     AND response.state = 'settling')
             ), told AS (
                 UPDATE entry_attempts AS attempt SET told_digest = standing.digest
                 FROM standing
                 WHERE attempt.attempt_id = standing.attempt_id
                   AND attempt.told_digest IS DISTINCT FROM standing.digest
                 RETURNING attempt.organization_id, standing.examination_id, attempt.entry_id,
                           attempt.attempt_id, attempt.result_revision, standing.was_final
             )
             SELECT * FROM told ORDER BY attempt_id"
        )
    };
}

/// Compares where the result of each completed attempt of `entries`, or of every
/// entry where they are `None`, of `examinations` stands with what the event log
/// last said of it, and returns those of which it is to say something else,
/// recorded as said (`specs/platform/events` "Events of final results"). It
/// leaves out a result that is to stand otherwise by itself, since its
/// examination is rescored, its cohort scores are computed, or a score of it is
/// on its way to the kernel or due by the scale that stands; and one that is
/// cancelled, of which that was the last word.
pub(crate) async fn update_told(
    transaction: &mut PgConnection,
    examinations: &[ExaminationId],
    entries: Option<&[EntryId]>,
) -> Result<Vec<ToldResult>, sqlx::Error> {
    let statement = match entries {
        Some(_) => telling!("entry.entry_id = ANY($2) AND "),
        None => telling!(""),
    };
    let query = sqlx::query_as(statement).bind(examinations);
    let query = match entries {
        Some(entries) => query.bind(entries),
        None => query,
    };
    query.fetch_all(transaction).await
}

/// Records that the last rescoring of `examination` skipped `skipped`, and no
/// other attempt.
pub(crate) async fn update_skipped(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    skipped: &[AttemptId],
) -> Result<(), sqlx::Error> {
    let skipped: Vec<&str> = skipped.iter().map(AttemptId::as_str).collect();
    sqlx::query(
        "UPDATE entry_attempts AS attempt SET skipped = NOT attempt.skipped
         FROM entries
         WHERE entries.entry_id = attempt.entry_id AND entries.examination_id = $1
           AND attempt.skipped <> (attempt.attempt_id = ANY($2))",
    )
    .bind(examination)
    .bind(skipped)
    .execute(transaction)
    .await?;
    Ok(())
}

/// The attempts of the organisation `transaction` acts for whose result is
/// not recorded to be final, each with whether it is completed.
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

/// Records `attempt` as one of the admitted entry `entry`, unless it is one
/// of its attempts already, and the attempt the kernel started last as the
/// entry's, since two starts may be recorded in another order than the
/// kernel's. Returns the attempts the entry has made and whether `attempt`
/// was new to it; `None` when the entry is not admitted.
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
    .bind(entry)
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
    .bind(organization)
    .bind(attempt.id.as_str())
    .bind(entry)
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
    .bind(entry)
    .fetch_one(&mut *transaction)
    .await?;
    if last != attempt.id.as_str() {
        sqlx::query("UPDATE entries SET attempt_id = $2 WHERE entry_id = $1")
            .bind(entry)
            .bind(&last)
            .execute(transaction)
            .await?;
    }
    Ok(Some((attempts, inserted)))
}

/// Those of `attempts`, of the organisation `transaction` acts for, that
/// were started with a PNP document that grants breaks.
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
/// do with its result, whose scores are `scores`, by identifier. One kept after
/// it was cancelled, of which that was the event log's last word, is told of
/// anew once it is final ([`update_told`]).
pub(crate) async fn update_chosen(
    transaction: &mut PgConnection,
    attempt: &AttemptId,
    choice: Choice,
    scores: &HashMap<String, f64>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE entry_attempts
         SET chosen = $2, cancelled_values = CASE WHEN $2 = 'cancelled' THEN $3::jsonb END,
             told_digest = CASE WHEN chosen = 'cancelled' THEN NULL ELSE told_digest END
         WHERE attempt_id = $1",
    )
    .bind(attempt.as_str())
    .bind(choice)
    .bind(sqlx::types::Json(scores))
    .execute(transaction)
    .await?;
    Ok(())
}
