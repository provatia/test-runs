//! What the last rescoring of an examination that ended changed
//! (`specs/platform/rescoring` "What a rescoring changed"): each result whose
//! score, or by which the rank of its entry, is not what it was when the
//! rescoring was asked for. What stands is copied before the kernel is asked
//! ([`begin`]), and compared once, when the follower has taken in the end
//! ([`end`]) and the results count again: at once, or when their cohort scores
//! are computed, or a further rescoring is refused ([`end_held_back`]).
//! Rescorings of which one is asked for before another has ended are compared
//! as one (design decision "What a rescoring changed is compared once, as it
//! ends").
//!
//! Each holds the ranks of the examination against every change of them, and
//! an entry that leaves its examination, or whose candidate is erased, takes
//! its rows with it in the transaction that waits for them
//! ([`delete_by_entry`]). The module owns the tables `rescoring_comparisons`,
//! `results_before_rescoring`, and `rescoring_changes`.

use std::collections::{BTreeMap, HashMap};

use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use provatia_api::{Page, PageQuery, PageRequest};
use provatia_kernel_client::{
    self as kernel_client, BaseType, Client, ContentDescription, RequestError,
};
use serde::Serialize;
use serde_json::{Value, json};
use sqlx::PgConnection;
use sqlx::types::Json as Stored;
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::candidate::outcomes_for_candidates;
use super::corrected_content::CorrectedKind;
use super::endpoints::published_or_closed;
use super::ranks;
use super::revisions::OutcomeChange;
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::kernel;
use crate::api::path_id::PathId;
use crate::api::problem::{ApiError, KernelProblems};
use crate::database::organization_transaction;
use crate::examinations::entries::{self, AdmittedAttempt, Choice, counts};
use crate::examinations::offered_test::described_scoring;
use crate::examinations::{Examination, held_back};
use crate::id::{AttemptId, EntryId, ExaminationId, ItemId, OrganizationId, RescoringId};
use crate::records::StaffActor;
use crate::state::ApiState;

/// The outcome of a test that every list of results shows as its score.
const SCORE: &str = "SCORE";

/// The outcomes of the test `described` whose values are the scores of a
/// result, in order: its `SCORE`, if it declares one, and each that its
/// candidates read.
fn scores_of(described: &ContentDescription) -> Vec<(&str, Option<String>)> {
    let read = outcomes_for_candidates(described);
    let label_of = |identifier: &str| {
        let (_, label) = read.iter().find(|(read, _)| read.as_str() == identifier)?;
        Some(label.clone())
    };
    let score = described
        .outcome(SCORE)
        .map(|_| (SCORE, label_of(SCORE).flatten()));
    let others = described.outcomes.iter().filter_map(|outcome| {
        let identifier = outcome.identifier.as_str();
        (identifier != SCORE).then_some((identifier, label_of(identifier)?))
    });
    score.into_iter().chain(others).collect()
}

/// The identifiers of the outcomes of the test `described` whose values are
/// the scores of a result.
pub(crate) fn score_identifiers(described: &ContentDescription) -> Vec<String> {
    scores_of(described)
        .into_iter()
        .map(|(identifier, _)| identifier.to_owned())
        .collect()
}

/// The numeric outcomes that the kernel holds of the result of `attempt`, a row
/// of `entry_attempts`, by the mark it has while another is on its way, as they
/// are compared: while a cohort score of its `entry` is due, all but the cohort
/// scores of the `examination`, which the kernel holds as they were.
macro_rules! held_outcomes {
    () => {
        "CASE WHEN entry.cohort_scores_due_at IS NULL THEN attempt.numeric_outcomes
              ELSE attempt.numeric_outcomes - ARRAY(
                  SELECT score ->> 'target'
                  FROM jsonb_array_elements(examination.cohort_scores) AS score) END"
    };
}

/// Copies what the results of `examination`, of the organisation
/// `transaction` acts for, hold, for `rescoring`, which it is about to store
/// and the kernel is not asked for yet. What was copied for another stays while
/// that one has not ended, or is not compared yet.
///
/// # Errors
///
/// Returns the database's error.
pub(super) async fn begin(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    rescoring: RescoringId,
) -> Result<(), sqlx::Error> {
    ranks::lock(transaction, examination).await?;
    let is_first: bool = sqlx::query_scalar(
        "INSERT INTO rescoring_comparisons AS comparison (organization_id, examination_id, held_for)
         VALUES (provatia_current_organization(), $1, ARRAY[$2]::uuid[])
         ON CONFLICT (organization_id, examination_id) DO UPDATE
         SET held_for = CASE WHEN comparison.to_compare IS NOT NULL OR EXISTS (
                 SELECT FROM rescorings
                 WHERE rescoring_id = ANY (comparison.held_for)
                   AND rescoring_id <> ALL (comparison.rescorings))
             THEN comparison.held_for || excluded.held_for ELSE excluded.held_for END
         RETURNING cardinality(held_for) = 1",
    )
    .bind(examination)
    .bind(rescoring)
    .fetch_one(&mut *transaction)
    .await?;
    if !is_first {
        return Ok(());
    }
    ranks::update_due(transaction, examination).await?;
    delete_held(transaction, examination).await?;
    // What a result does not hold here it gets by the rescoring where its
    // processing stopped, or its cohort score is being computed, and by
    // somebody's score where it awaits one. One that is cancelled gets no
    // cohort score, and one that does not count has no rank, whatever the
    // rescoring does.
    sqlx::query(concat!(
        "INSERT INTO results_before_rescoring (organization_id, examination_id, attempt_id,
                                               entry_id, numeric_outcomes, awaited_score,
                                               counted, rank)
         SELECT attempt.organization_id, entry.examination_id, attempt.attempt_id,
                attempt.entry_id, ",
        held_outcomes!(),
        ",
                NOT attempt.processing_stopped
                AND (attempt.finalized_at IS NULL
                     OR entry.cohort_scores_due_at IS NOT NULL
                        AND (entry.cohort_scores_due_at = 'infinity'
                             OR attempt.chosen IS NOT DISTINCT FROM 'cancelled')),
                ",
        counts!("attempt"),
        ", ranked.rank
         FROM examinations AS examination
         JOIN entries AS entry USING (organization_id, examination_id)
         JOIN entry_attempts AS attempt USING (organization_id, entry_id)
         LEFT JOIN entry_ranks AS ranked
                ON ranked.organization_id = attempt.organization_id
               AND ranked.entry_id = attempt.entry_id
               AND ranked.attempt_id = attempt.attempt_id
         WHERE examination.examination_id = $1 AND entry.state <> 'withdrawn'"
    ))
    .bind(examination)
    .execute(transaction)
    .await?;
    Ok(())
}

/// Records that the last rescoring of `examination`, of the organisation
/// `transaction` acts for, has ended, and that the values of `outcomes`, and the
/// ranks, of its results are to be compared with what [`begin`] copied, once the
/// results count ([`end_held_back`]).
///
/// # Errors
///
/// Returns the database's error.
pub async fn end(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    outcomes: &[String],
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE rescoring_comparisons AS comparison
         SET to_compare = $2,
             rescorings = ARRAY(SELECT rescoring_id FROM rescorings
                                WHERE rescoring_id = ANY (comparison.held_for))
         WHERE examination_id = $1",
    )
    .bind(examination)
    .bind(outcomes)
    .execute(transaction)
    .await?;
    Ok(())
}

/// Makes the comparison that [`end`] left, if it did, now that `transaction`
/// may have the results of `examination` count.
pub(super) async fn end_held_back(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<(), sqlx::Error> {
    let is_left: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM rescoring_comparisons
                        WHERE examination_id = $1 AND to_compare IS NOT NULL)",
    )
    .bind(examination)
    .fetch_one(&mut *transaction)
    .await?;
    if is_left {
        ranks::update(transaction, examination).await?;
        compare(transaction, examination).await?;
    }
    Ok(())
}

/// What became of a pass between `scores_before` and `scores_after`: -1 where
/// the result does not pass the test any more, 1 where it now does, and 0. It is
/// the outcome that the interfaces call "Passed", a truth value kept as 0 or 1.
macro_rules! pass_gained {
    () => {
        "(coalesce((scores_after -> 'PASS')::numeric = 1, false)::integer
          - coalesce((scores_before -> 'PASS')::numeric = 1, false)::integer)"
    };
}

/// Compares the results of `examination`, whose ranks `transaction` has
/// computed, and keeps what differs in the place of what the rescoring before
/// changed. It waits while no result counts, as by a further rescoring, or by
/// cohort scores that are awaited, without which each score and rank would be
/// said to have gone. A rescoring that nothing was copied for, as one that
/// another client of the kernel asked for, leaves nothing to say.
async fn compare(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<(), sqlx::Error> {
    // Of two asked for since the results were copied, the kernel may say of
    // each that it has ended: what stood before the first is held until the
    // next is asked for.
    let ended: Option<(Vec<String>, bool, bool)> = sqlx::query_as(concat!(
        "SELECT to_compare, cardinality(rescorings) > 0,
                (SELECT count(*) > 1 FROM rescorings AS asked
                 WHERE asked.rescoring_id = ANY (comparison.held_for))
         FROM rescoring_comparisons AS comparison
         JOIN examinations AS examination USING (organization_id, examination_id)
         WHERE examination_id = $1 AND to_compare IS NOT NULL AND ",
        held_back!("examination"),
        " IS NULL"
    ))
    .bind(examination)
    .fetch_optional(&mut *transaction)
    .await?;
    let Some((outcomes, is_asked_for, is_held)) = ended else {
        return Ok(());
    };
    if !is_asked_for {
        sqlx::query("DELETE FROM rescoring_comparisons WHERE examination_id = $1")
            .bind(examination)
            .execute(transaction)
            .await?;
        return Ok(());
    }
    let (scores, ranks, lost, gained) =
        replace_changes(transaction, examination, &outcomes).await?;
    sqlx::query(
        "UPDATE rescoring_comparisons
         SET ended_at = now(), scores_changed = $2, ranks_changed = $3, passes_lost = $4,
             passes_gained = $5, no_longer_listed = 0, to_compare = NULL,
             held_for = CASE WHEN $6 THEN held_for ELSE '{}' END
         WHERE examination_id = $1",
    )
    .bind(examination)
    .bind(i32::try_from(scores).unwrap_or(i32::MAX))
    .bind(i32::try_from(ranks).unwrap_or(i32::MAX))
    .bind(i32::try_from(lost).unwrap_or(i32::MAX))
    .bind(i32::try_from(gained).unwrap_or(i32::MAX))
    .bind(is_held)
    .execute(&mut *transaction)
    .await?;
    if !is_held {
        delete_held(transaction, examination).await?;
    }
    Ok(())
}

/// Puts what differs of the results of `examination` in the place of what the
/// rescoring before changed, by the values of `outcomes` and the ranks. Returns
/// how many scores and how many ranks differ, how many results do not pass the
/// test any more, and how many now do.
async fn replace_changes(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    outcomes: &[String],
) -> Result<(i64, i64, i64, i64), sqlx::Error> {
    sqlx::query("DELETE FROM rescoring_changes WHERE examination_id = $1")
        .bind(examination)
        .execute(&mut *transaction)
        .await?;
    // A float that stands for the same decimal is the same score, as
    // `decimals::settled` has it. The difference with a missing rank or score
    // is NULL, which stands first in a descending order. Where a result that
    // the kernel holds as final does not count, as while its mark is being
    // changed, that is not the rescoring's doing: neither its rank nor a cohort
    // score that is due is said to have gone. No more is the rank of an entry
    // that is ranked by another attempt since, or by a result that did not
    // count before.
    sqlx::query_as(concat!(
        "WITH compared AS (
             SELECT held.attempt_id, held.entry_id,
                    (SELECT jsonb_object_agg(key, round(value::numeric, 8))
                     FROM jsonb_each(held.numeric_outcomes)
                     WHERE key = ANY($2)
                       AND (attempt.finalized_at IS NOT NULL AND attempt.numeric_outcomes ? key
                            AND NOT coalesce(stands.numeric_outcomes ? key, false)) IS NOT TRUE
                    ) AS scores_before,
                    (SELECT jsonb_object_agg(key, round(value::numeric, 8))
                     FROM jsonb_each(stands.numeric_outcomes)
                     WHERE key = ANY($2)
                       AND (NOT held.awaited_score OR held.numeric_outcomes ? key)) AS scores_after,
                    CASE WHEN stands.is_ranked
                              AND coalesce(ranked.attempt_id, held.attempt_id) = held.attempt_id
                         THEN held.rank END AS rank_before,
                    CASE WHEN stands.is_ranked AND ranked.attempt_id = held.attempt_id
                         THEN ranked.rank END AS rank_after
             FROM results_before_rescoring AS held
             JOIN entry_attempts AS attempt USING (organization_id, entry_id, attempt_id)
             JOIN entries AS entry USING (organization_id, examination_id, entry_id)
             JOIN examinations AS examination USING (organization_id, examination_id)
             LEFT JOIN entry_ranks AS ranked USING (organization_id, entry_id)
             CROSS JOIN LATERAL (
                 SELECT ",
        held_outcomes!(),
        ", held.counted AND NOT held.awaited_score AND (attempt.finalized_at IS NULL OR ",
        counts!("attempt"),
        ")) AS stands (numeric_outcomes, is_ranked)
             WHERE held.examination_id = $1),
         changed AS (
             INSERT INTO rescoring_changes (organization_id, examination_id, position, attempt_id,
                                            entry_id, scores_before, scores_after, rank_before,
                                            rank_after)
             SELECT provatia_current_organization(), $1,
                    row_number() OVER (
                        ORDER BY abs(",
        pass_gained!(),
        ") DESC, ",
        pass_gained!(),
        ",
                                 rank_before - rank_after DESC,
                                 (scores_after -> 'SCORE')::numeric
                                 - (scores_before -> 'SCORE')::numeric DESC,
                                 attempt_id),
                    attempt_id, entry_id, scores_before, scores_after, rank_before, rank_after
             FROM compared
             WHERE (scores_before, rank_before) IS DISTINCT FROM (scores_after, rank_after)
             RETURNING scores_before IS DISTINCT FROM scores_after AS score,
                       rank_before IS DISTINCT FROM rank_after AS rank, ",
        pass_gained!(),
        " AS pass)
         SELECT count(*) FILTER (WHERE score), count(*) FILTER (WHERE rank),
                count(*) FILTER (WHERE pass = -1), count(*) FILTER (WHERE pass = 1)
         FROM changed"
    ))
    .bind(examination)
    .bind(outcomes)
    .fetch_one(transaction)
    .await
}

/// Deletes what was copied of the results of `examination`.
async fn delete_held(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM results_before_rescoring WHERE examination_id = $1")
        .bind(examination)
        .execute(transaction)
        .await?;
    Ok(())
}

/// Deletes what is kept here of `entries`, which `transaction` withdrew or
/// deleted, once it holds the ranks of their examinations
/// ([`ranks::make_due`]): a comparison at work has then ended, and a later one
/// finds the entries gone.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn delete_by_entry(
    transaction: &mut PgConnection,
    entries: &[EntryId],
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "WITH held AS (DELETE FROM results_before_rescoring WHERE entry_id = ANY($1)),
              gone AS (DELETE FROM rescoring_changes WHERE entry_id = ANY($1)
                       RETURNING examination_id)
         UPDATE rescoring_comparisons AS comparison
         SET no_longer_listed = no_longer_listed + changes
         FROM (SELECT examination_id, count(*) AS changes FROM gone GROUP BY examination_id)
              AS leaving
         WHERE comparison.examination_id = leaving.examination_id",
    )
    .bind(entries)
    .execute(transaction)
    .await?;
    Ok(())
}

/// The rank that each of `entries`, of the organisation `transaction` acts
/// for, had before the last rescoring, by its entry, where that changed it.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn ranks_before(
    transaction: &mut PgConnection,
    entries: &[EntryId],
) -> Result<HashMap<EntryId, i32>, sqlx::Error> {
    let ranks: Vec<(EntryId, i32)> = sqlx::query_as(
        "SELECT entry_id, rank_before FROM rescoring_changes
         WHERE entry_id = ANY($1) AND rank_before IS DISTINCT FROM rank_after
           AND rank_before IS NOT NULL",
    )
    .bind(entries)
    .fetch_all(transaction)
    .await?;
    Ok(ranks.into_iter().collect())
}

/// The last rescoring of an examination that ended, or those of which one was
/// asked for before another had ended, and how much they changed.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct EndedRescoring {
    /// What it was rescored with, in the order asked for.
    rescored_with: Vec<RescoredWith>,
    /// When the assessment platform took in what changed.
    #[serde(with = "time::serde::rfc3339")]
    ended_at: OffsetDateTime,
    /// How many results held another score at the end than when it was asked
    /// for: the value of `SCORE`, or of an outcome candidates read.
    #[schema(minimum = 0)]
    scores_changed: i32,
    /// How many entries had another rank, or got or lost one.
    #[schema(minimum = 0)]
    ranks_changed: i32,
    /// How many results passed the test when it was asked for and not at the
    /// end: the value of `PASS`, where candidates read it.
    #[schema(minimum = 0)]
    passes_lost: i32,
    /// How many passed at the end and not when it was asked for.
    #[schema(minimum = 0)]
    passes_gained: i32,
    /// How many of the results counted here are no longer listed with what
    /// changed, their entry withdrawn or their candidate erased since.
    #[schema(minimum = 0)]
    no_longer_listed: i32,
}

/// What an examination was rescored with: a version of an item or of its test,
/// or the points of an item, which it gave everyone given the item.
#[derive(Debug, Serialize, ToSchema)]
struct RescoredWith {
    /// The identifier of the item or of the test.
    id: String,
    /// Which of the two it is.
    kind: CorrectedKind,
    /// The title of the version, or of the latest version of an item that was
    /// annulled.
    title: String,
    /// The number of the version; absent where the item was annulled.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false, minimum = 1)]
    version: Option<u32>,
    /// Why, as who asked for it wrote it.
    reason: String,
    /// When it was asked for.
    #[serde(with = "time::serde::rfc3339")]
    asked_at: OffsetDateTime,
    /// The staff member or the platform credential that asked for it.
    #[schema(value_type = String)]
    asked_by: StaffActor,
}

/// A rescoring that ended, with what it changed and who asked for it, as the
/// database holds them.
#[derive(sqlx::FromRow)]
struct EndedRow {
    ended_at: OffsetDateTime,
    scores_changed: i32,
    ranks_changed: i32,
    passes_lost: i32,
    passes_gained: i32,
    no_longer_listed: i32,
    content_id: String,
    version: Option<i32>,
    reason: String,
    asked_at: OffsetDateTime,
    #[sqlx(flatten)]
    asked_by: StaffActor,
}

/// The last rescoring of `examination`, of `organization`, that ended, once
/// what it changed is known, with the titles as the kernel holds them, read with
/// `client`. `None` where the scopes `held` do not read results.
pub(crate) async fn load_ended(
    (state, client): (&ApiState, Option<&Client>),
    organization: OrganizationId,
    held: &[Scope],
    examination: &Examination,
) -> Result<Option<EndedRescoring>, ApiError> {
    let states = examination.rescorings_ended.is_some() && held.contains(&Scope::ResultsRead);
    let Some(client) = client.filter(|_| states) else {
        return Ok(None);
    };
    let mut transaction = organization_transaction(state.pool(), organization).await?;
    let rows: Vec<EndedRow> = sqlx::query_as(
        "SELECT comparison.ended_at, comparison.scores_changed, comparison.ranks_changed,
                comparison.passes_lost, comparison.passes_gained, comparison.no_longer_listed,
                asked.content_id, asked.version, asked.reason, asked.asked_at, asked.actor,
                asked.actor_id
         FROM rescoring_comparisons AS comparison
         JOIN rescorings AS asked ON asked.organization_id = comparison.organization_id
                                 AND asked.rescoring_id = ANY (comparison.rescorings)
         WHERE comparison.examination_id = $1 AND comparison.ended_at IS NOT NULL
           AND comparison.to_compare IS NULL
         ORDER BY asked.asked_at, asked.rescoring_id",
    )
    .bind(examination.id)
    .fetch_all(&mut *transaction)
    .await?;
    transaction.commit().await?;
    let mut ended: Option<EndedRescoring> = None;
    for row in rows {
        let with = RescoredWith::named((state, client), organization, &row)
            .await
            .map_err(|error| kernel::failure(&error))?;
        ended
            .get_or_insert_with(|| EndedRescoring {
                rescored_with: Vec::new(),
                ended_at: row.ended_at,
                scores_changed: row.scores_changed,
                ranks_changed: row.ranks_changed,
                passes_lost: row.passes_lost,
                passes_gained: row.passes_gained,
                no_longer_listed: row.no_longer_listed,
            })
            .rescored_with
            .push(with);
    }
    Ok(ended)
}

impl RescoredWith {
    /// What `row`, of `organization`, names, with its title: that of an
    /// annulment, which names no version, is read each time.
    async fn named(
        (state, client): (&ApiState, &Client),
        organization: OrganizationId,
        row: &EndedRow,
    ) -> Result<Self, RequestError> {
        let version = row
            .version
            .map(|version| u32::try_from(version).expect("a version is positive"));
        let id = row.content_id.clone();
        let is_item = id.parse::<ItemId>().is_ok();
        let item = kernel_client::ItemId::from(id.clone());
        let descriptions = &state.descriptions;
        let title = match version {
            None => client.get_content(&item).await?.title,
            Some(version) if is_item => {
                let of = (&item, version);
                let described = descriptions.of_item(client, organization, of).await?;
                described.title.clone()
            }
            Some(version) => {
                let of = (&kernel_client::TestId::from(id.clone()), version);
                let described = descriptions.of_test(client, organization, of).await?;
                described.title.clone()
            }
        };
        Ok(Self {
            id,
            kind: if is_item {
                CorrectedKind::Item
            } else {
                CorrectedKind::Test
            },
            title,
            version,
            reason: row.reason.clone(),
            asked_at: row.asked_at,
            asked_by: row.asked_by,
        })
    }
}

/// A result whose score, or by which the rank of its entry, a rescoring
/// changed.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct RescoringChange {
    /// The entry.
    entry: EntryId,
    /// The candidate's name.
    name: String,
    /// The candidate's reference.
    reference: String,
    /// The attempt whose result it is.
    #[schema(value_type = AttemptId)]
    attempt: String,
    /// The attempt's number, from 1, where the entry made several.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false, minimum = 1)]
    attempt_number: Option<usize>,
    /// Whether the candidate has cancelled the result, which stays so unless
    /// they keep it after all.
    cancelled: bool,
    /// Each score that the result held before or after, whether it changed or
    /// not: `SCORE` first, and then the outcomes candidates read.
    scores: Vec<OutcomeChange>,
    /// The rank of the entry, where it changed and the entry is or was ranked
    /// by this attempt.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    rank: Option<RankChange>,
    /// Whether the assessment platform holds another of these scores now, or
    /// another rank where it is given, than after the rescoring. While the
    /// examination is rescored or its cohort scores are computed, no result
    /// has a score, and this says it of each score taken in so far.
    changed_since: bool,
}

/// The rank of an entry before and after a rescoring.
#[derive(Debug, Serialize, ToSchema)]
struct RankChange {
    /// The rank before; absent where the entry had none.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false, minimum = 1)]
    before: Option<i32>,
    /// The rank after; absent where the entry has none any more.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false, minimum = 1)]
    after: Option<i32>,
}

/// The scores of a result, by the identifier of the outcome.
type Scores = Stored<BTreeMap<String, f64>>;

/// A change with its candidate, as the database holds them.
#[derive(sqlx::FromRow)]
struct ChangeRow {
    position: i32,
    entry_id: EntryId,
    name: String,
    reference: String,
    attempt_id: String,
    scores_before: Option<Scores>,
    scores_after: Option<Scores>,
    rank_before: Option<i32>,
    rank_after: Option<i32>,
    changed_since: bool,
}

impl ChangeRow {
    /// The change, of an entry that made the attempts `made`, in a test of
    /// which `described` declares the outcomes.
    fn shown(self, made: &[AdmittedAttempt], described: &ContentDescription) -> RescoringChange {
        let held = |scores: &Option<Scores>, identifier: &str| {
            let value = *scores.as_ref()?.0.get(identifier)?;
            Some(in_binding(value, described.outcome(identifier)?.base_type))
        };
        let scores = scores_of(described)
            .into_iter()
            .map(|(identifier, label)| OutcomeChange {
                identifier: identifier.to_owned(),
                label,
                before: held(&self.scores_before, identifier),
                after: held(&self.scores_after, identifier),
            })
            .filter(|score| score.before.is_some() || score.after.is_some())
            .collect();
        let index = made
            .iter()
            .position(|attempt| attempt.id.as_str() == self.attempt_id);
        RescoringChange {
            entry: self.entry_id,
            name: self.name,
            reference: self.reference,
            attempt: self.attempt_id,
            attempt_number: index.filter(|_| made.len() > 1).map(|index| index + 1),
            cancelled: index.is_some_and(|index| made[index].chosen == Some(Choice::Cancelled)),
            scores,
            rank: (self.rank_before != self.rank_after).then_some(RankChange {
                before: self.rank_before,
                after: self.rank_after,
            }),
            changed_since: self.changed_since,
        }
    }
}

/// `value`, as `entry_attempts` keeps that of an outcome of the type
/// `base_type`, in the JSON binding of QTI values.
fn in_binding(value: f64, base_type: Option<BaseType>) -> Value {
    match base_type {
        Some(BaseType::Boolean) => json!({ "base": { "boolean": value != 0.0 } }),
        #[expect(
            clippy::cast_possible_truncation,
            reason = "it was kept from an integer"
        )]
        Some(BaseType::Integer) => json!({ "base": { "integer": value as i64 } }),
        _ => json!({ "base": { "float": value } }),
    }
}

#[utoipa::path(
    get,
    path = "/examinations/{examination}/rescoring/changes",
    operation_id = "list_rescoring_changes",
    tag = "results",
    summary = "List what the last rescoring changed",
    description = "Each result of a published or closed examination whose score, or by which the rank of its entry, \
                   was not at the end of the rescoring that ended last what it was when it was asked for, a page at a \
                   time, first those that passed the test, as `PASS` has it, and do not any more, and then those that \
                   pass now and did not. Within each, and after them, come first those without a rank before or \
                   after, of which those without a `SCORE` before or after lead, and then from the greatest rise in \
                   rank to the greatest fall. Each has its scores and its \
                   rank before and after. A mark corrected while the rescoring ran is among the changes, and a result \
                   whose corrected mark was not settled at the end is compared by the mark it had. Rescorings of which \
                   one was asked for before another had ended, or before the cohort scores were computed after it, are \
                   compared as one. The list is empty before a rescoring has ended, and once a program that is not the \
                   assessment platform has the kernel rescore the delivery; while the results await their cohort \
                   scores after one, it is that of the rescoring before. An entry withdrawn since, and one whose \
                   candidate is erased, are left out.",
    params(("examination" = ExaminationId, Path, description = "The examination"), PageQuery),
    responses(
        (status = 200, description = "A page of the changes", body = Page<RescoringChange>),
        (status = 409, description = "The examination is a draft: `examination_not_published`"),
        KernelProblems,
    ),
    security(("staff_session" = ["results:read"]), ("platform_credential" = ["results:read"])),
)]
pub(crate) async fn list(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    PathId(examination): PathId<ExaminationId>,
    page: Result<Query<PageQuery>, QueryRejection>,
) -> Result<Json<Page<RescoringChange>>, ApiError> {
    let page = page?.0.validate()?;
    let organization = authenticated.organization();
    let read = (examination, Scope::ResultsRead);
    let (mut transaction, found, _) =
        published_or_closed(&state, organization, authenticated.actor(), read).await?;
    let rows = list_page(&mut transaction, examination, page).await?;
    let page = page.page(rows, |row| u128::from(row.position.unsigned_abs()));
    let entries: Vec<EntryId> = page.data.iter().map(|row| row.entry_id).collect();
    let made: HashMap<EntryId, Vec<AdmittedAttempt>> =
        entries::list_attempts_of_each(&mut transaction, &entries).await?;
    let client = kernel::client_in(&state, &mut transaction, organization).await?;
    transaction.commit().await?;
    let described = described_scoring(&state, &client, organization, &found)
        .await
        .map_err(|error| kernel::failure(&error))?;
    let shown = |row: ChangeRow| {
        let made = made.get(&row.entry_id).map_or(&[][..], Vec::as_slice);
        row.shown(made, &described)
    };
    Ok(Json(Page {
        data: page.data.into_iter().map(shown).collect(),
        next_cursor: page.next_cursor,
    }))
}

/// The changes of `examination`, of the organisation `transaction` acts for,
/// that `page` asks for, in their order, and one more when another page
/// follows.
async fn list_page(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    page: PageRequest,
) -> Result<Vec<ChangeRow>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT change.position, change.entry_id, record.name, record.reference,
                change.attempt_id, change.scores_before, change.scores_after, change.rank_before,
                change.rank_after,
                EXISTS (SELECT
                        FROM jsonb_object_keys(coalesce(change.scores_before, '{}')
                                               || coalesce(change.scores_after, '{}')) AS score
                        WHERE round((stands.numeric_outcomes ->> score)::numeric, 8)
                              IS DISTINCT FROM (change.scores_after ->> score)::numeric)
                OR change.rank_before IS DISTINCT FROM change.rank_after
                   AND ranked.rank IS DISTINCT FROM change.rank_after AS changed_since
         FROM rescoring_changes AS change
         JOIN examinations AS examination USING (organization_id, examination_id)
         JOIN entries AS entry USING (organization_id, examination_id, entry_id)
         JOIN candidate_records AS record USING (organization_id, candidate_record_id)
         LEFT JOIN entry_attempts AS attempt
                ON attempt.organization_id = change.organization_id
               AND attempt.attempt_id = change.attempt_id
         LEFT JOIN entry_ranks AS ranked
                ON ranked.organization_id = change.organization_id
               AND ranked.entry_id = change.entry_id
               AND ranked.attempt_id = change.attempt_id
         CROSS JOIN LATERAL (SELECT ",
        held_outcomes!(),
        ") AS stands (numeric_outcomes)
         WHERE change.examination_id = $1 AND change.position > $2
         ORDER BY change.position LIMIT $3",
    ))
    .bind(examination)
    .bind(page.after_sequence().unwrap_or_default())
    .bind(page.rows_to_fetch())
    .fetch_all(transaction)
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_score_is_given_in_the_type_its_outcome_declares() {
        let given = |base_type| in_binding(1.0, Some(base_type));
        assert_eq!(
            given(BaseType::Integer),
            json!({ "base": { "integer": 1 } })
        );
        assert_eq!(
            given(BaseType::Boolean),
            json!({ "base": { "boolean": true } })
        );
        assert_eq!(given(BaseType::Float), json!({ "base": { "float": 1.0 } }));
    }
}
