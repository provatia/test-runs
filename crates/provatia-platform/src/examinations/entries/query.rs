//! Which entries a list holds, and how many: by examination, candidate
//! record, state, room, reference, name, and standing.

use std::collections::{HashMap, HashSet};
use std::slice;

use provatia_api::PageRequest;
use provatia_kernel_client::AttemptId;
use sqlx::{PgConnection, Postgres, QueryBuilder};
use time::OffsetDateTime;

use super::storage::entry_columns;
use super::{Entry, EntryStanding, EntryState, is_final};
use crate::candidates;
use crate::examinations::context::ContextValues;
use crate::id::{CandidateRecordId, EntryId, ExaminationId, StaffMemberId};
use crate::staff::assignments;

/// Which entries a list holds: those of an examination, or those of a
/// candidate record in every examination.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct EntryQuery<'a> {
    /// Only entries of this examination, if given.
    pub(crate) examination: Option<ExaminationId>,
    /// Only these entries, if given.
    pub(crate) entries: Option<&'a [EntryId]>,
    /// Only entries of these candidate records, if given.
    pub(crate) candidate_records: Option<&'a [CandidateRecordId]>,
    /// Only entries in this state, if given.
    pub(crate) state: Option<EntryState>,
    /// Only entries whose candidate started an attempt at least once.
    pub(crate) admitted_once: bool,
    /// Only entries with a result, not cancelled, an item of which was not
    /// rescored, or only the others, if given.
    pub(crate) not_rescored: Option<bool>,
    /// Only entries in one of these rooms, if given.
    pub(crate) rooms: Option<&'a [String]>,
    /// Only entries, not withdrawn, that hold no score from elsewhere for the
    /// test outcome of this identifier, if given.
    pub(crate) without_outcome: Option<&'a str>,
    /// Only entries of the candidate with this reference, if given.
    pub(crate) reference: Option<&'a str>,
    /// Only entries of candidates whose entry in this other examination, in
    /// one of these rooms, if given, is absent or refused, if given.
    pub(crate) absent_from: Option<(ExaminationId, Option<&'a [String]>)>,
    /// Only entries whose candidate's name or reference starts with this
    /// text, compared without regard to case, if given.
    pub(crate) starting: Option<&'a str>,
    /// Only entries that stand so, if given, with the attempts the kernel
    /// holds suspended.
    pub(crate) standing: Option<(EntryStanding, &'a [AttemptId])>,
    /// The page, or every entry when `None`.
    pub(crate) page: Option<PageRequest>,
}

impl<'a> EntryQuery<'a> {
    /// Every entry of `examination`.
    pub(crate) fn of(examination: ExaminationId) -> Self {
        Self {
            examination: Some(examination),
            ..Self::default()
        }
    }

    /// Every entry of the candidate record `record`.
    pub(crate) fn of_record(record: &'a CandidateRecordId) -> Self {
        Self {
            candidate_records: Some(slice::from_ref(record)),
            ..Self::default()
        }
    }
}

/// The entries `query` asks for, in order of identifier; with a page, one
/// more than the page holds when another follows. The statement holds the
/// conditions given alone, so that its plan is one for them.
pub(crate) async fn list(
    transaction: &mut PgConnection,
    query: &EntryQuery<'_>,
) -> Result<Vec<Entry>, sqlx::Error> {
    let mut statement = QueryBuilder::new(concat!(
        "SELECT ",
        entry_columns!(),
        " FROM entries AS entry WHERE true"
    ));
    if let Some(examination) = query.examination {
        statement
            .push(" AND entry.examination_id = ")
            .push_bind(examination);
    }
    if let Some(entries) = query.entries {
        statement
            .push(" AND entry.entry_id = ANY(")
            .push_bind(entries)
            .push(")");
    }
    if let Some(records) = query.candidate_records {
        statement
            .push(" AND entry.candidate_record_id = ANY(")
            .push_bind(records)
            .push(")");
    }
    if let Some(state) = query.state {
        statement.push(" AND entry.state = ").push_bind(state);
    }
    if query.admitted_once {
        statement.push(
            " AND EXISTS (SELECT FROM entry_attempts AS attempt
                          WHERE attempt.entry_id = entry.entry_id)",
        );
    }
    if let Some(not_rescored) = query.not_rescored {
        statement
            .push(
                " AND EXISTS (SELECT FROM entry_attempts AS attempt
                              WHERE attempt.entry_id = entry.entry_id AND attempt.not_rescored
                                AND attempt.chosen IS DISTINCT FROM 'cancelled') = ",
            )
            .push_bind(not_rescored);
    }
    if let Some(rooms) = query.rooms {
        statement
            .push(" AND entry.room = ANY(")
            .push_bind(rooms)
            .push(")");
    }
    if let Some(outcome) = query.without_outcome {
        statement
            .push(" AND entry.state <> 'withdrawn' AND NOT entry.outcomes ? ")
            .push_bind(outcome);
    }
    if let Some(reference) = query.reference {
        candidates::push_of_reference(&mut statement, "entry.candidate_record_id", reference);
    }
    if let Some((from, rooms)) = query.absent_from {
        statement
            .push(
                " AND EXISTS (SELECT FROM entries AS missed
                              WHERE missed.candidate_record_id = entry.candidate_record_id
                                AND missed.state IN ('absent', 'refused')
                                AND missed.examination_id = ",
            )
            .push_bind(from);
        if let Some(rooms) = rooms {
            statement
                .push(" AND missed.room = ANY(")
                .push_bind(rooms)
                .push(")");
        }
        statement.push(")");
    }
    if let Some(starting) = query.starting {
        statement.push(
            " AND entry.candidate_record_id IN (
                  SELECT record.candidate_record_id FROM candidate_records AS record WHERE true",
        );
        candidates::push_starting(&mut statement, starting);
        statement.push(")");
    }
    if let Some((standing, held_up)) = query.standing {
        push_standing(&mut statement, standing, held_up);
    }
    if let Some(after) = query.page.and_then(PageRequest::after) {
        statement.push(" AND entry.entry_id > ").push_bind(after);
    }
    statement.push(" ORDER BY entry.entry_id");
    if let Some(page) = query.page {
        statement.push(" LIMIT ").push_bind(page.rows_to_fetch());
    }
    statement.build_query_as().fetch_all(transaction).await
}

/// An entry whose results are exported.
#[derive(Debug, sqlx::FromRow)]
pub(crate) struct ExportedEntry {
    /// The entry.
    #[sqlx(rename = "entry_id")]
    pub(crate) id: EntryId,
    /// When its results were released, if they were.
    pub(crate) released_at: Option<OffsetDateTime>,
    /// Its state.
    pub(crate) state: EntryState,
    /// Whether its candidate started an attempt.
    pub(crate) attempted: bool,
}

/// The entries of `examination`, of the organisation `transaction` acts for,
/// whose candidates started an attempt, and, `with_unattempted`, those of the
/// others that are not withdrawn, in the order of the candidates' references.
pub(crate) async fn list_exported(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    with_unattempted: bool,
) -> Result<Vec<ExportedEntry>, sqlx::Error> {
    sqlx::query_as(
        "SELECT entry.entry_id, entry.released_at, entry.state,
                entry.attempt_id IS NOT NULL AS attempted
         FROM entries AS entry
             JOIN candidate_records AS record USING (organization_id, candidate_record_id)
         WHERE entry.examination_id = $1
           AND (entry.attempt_id IS NOT NULL OR ($2 AND entry.state <> 'withdrawn'))
         ORDER BY record.reference COLLATE \"C\"",
    )
    .bind(examination)
    .bind(with_unattempted)
    .fetch_all(transaction)
    .await
}

/// The condition, after `AND`, that the entry named `entry` stands as
/// `standing`, when the kernel holds the attempts `held_up` so; for
/// [`EntryStanding::Writing`], those of every other standing of an open
/// attempt.
fn push_standing(
    statement: &mut QueryBuilder<Postgres>,
    standing: EntryStanding,
    held_up: &[AttemptId],
) {
    let held_up: Vec<String> = held_up.iter().map(ToString::to_string).collect();
    let state = match standing {
        EntryStanding::Waiting => EntryState::Waiting,
        EntryStanding::Absent => EntryState::Absent,
        EntryStanding::Refused => EntryState::Refused,
        EntryStanding::Completed => EntryState::Completed,
        EntryStanding::Withdrawn => EntryState::Withdrawn,
        EntryStanding::Suspended
        | EntryStanding::OnBreak
        | EntryStanding::CutOff
        | EntryStanding::AwaitingEngine
        | EntryStanding::Writing
        | EntryStanding::NotStarted => EntryState::Admitted,
    };
    statement.push(" AND entry.state = ").push_bind(state);
    match standing {
        EntryStanding::Suspended
        | EntryStanding::OnBreak
        | EntryStanding::CutOff
        | EntryStanding::AwaitingEngine => {
            statement
                .push(
                    " AND entry.entry_id IN (
                         SELECT attempt.entry_id FROM entry_attempts AS attempt
                         WHERE attempt.completed_at IS NULL AND attempt.attempt_id = ANY(",
                )
                .push_bind(held_up)
                .push("))");
        }
        EntryStanding::Writing => {
            statement
                .push(
                    " AND EXISTS (SELECT FROM entry_attempts AS attempt
                                  WHERE attempt.entry_id = entry.entry_id
                                    AND attempt.completed_at IS NULL
                                    AND attempt.attempt_id <> ALL(",
                )
                .push_bind(held_up)
                .push("))");
        }
        EntryStanding::NotStarted => {
            statement.push(
                " AND NOT EXISTS (SELECT FROM entry_attempts AS attempt
                                  WHERE attempt.entry_id = entry.entry_id
                                    AND attempt.completed_at IS NULL)",
            );
        }
        EntryStanding::Waiting
        | EntryStanding::Absent
        | EntryStanding::Refused
        | EntryStanding::Completed
        | EntryStanding::Withdrawn => {}
    }
}

/// The entries of an examination that await something of the staff.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct AwaitingEntries {
    /// Those that wait for admission.
    pub(crate) waiting: i64,
    /// Those whose attempts are completed, not every one with its result
    /// cancelled, and whose results are neither released nor held back.
    pub(crate) unreleased: i64,
    /// Those of them with a result, not cancelled, that is not final.
    pub(crate) not_final: i64,
}

/// The condition on an entry, of the table `entries`, that it is completed and
/// not released, and not every result of it is cancelled. Its attempts are
/// read once, through their index: an OR of two subqueries would be read as a
/// hash of every attempt of the organisation.
macro_rules! unreleased {
    () => {
        "entries.state = 'completed' AND entries.released_at IS NULL
         AND (SELECT NOT coalesce(bool_or(chosen = 'cancelled'), false)
                     OR coalesce(bool_or(completed_at IS NOT NULL
                                         AND chosen IS DISTINCT FROM 'cancelled'), false)
              FROM entry_attempts AS attempt
              WHERE attempt.organization_id = entries.organization_id
                AND attempt.entry_id = entries.entry_id)"
    };
}
pub(crate) use unreleased;

/// The condition on an entry, of the table `entries`, that its results are to
/// be released: as [`unreleased`], and nobody holds them back.
macro_rules! to_release {
    () => {
        concat!(
            "entries.held_at IS NULL AND ",
            $crate::examinations::entries::unreleased!()
        )
    };
}
pub(crate) use to_release;

/// The entries of each of `examinations`, of the organisation `transaction`
/// acts for, that await something of the staff, and an admission only where
/// the assignments of `bound`, when given, cover them; an examination of none
/// is left out.
pub(crate) async fn count_awaiting(
    transaction: &mut PgConnection,
    bound: Option<StaffMemberId>,
    examinations: &[ExaminationId],
) -> Result<HashMap<ExaminationId, AwaitingEntries>, sqlx::Error> {
    let mut statement =
        QueryBuilder::new("SELECT examination_id, count(*) FILTER (WHERE state = 'waiting'");
    if let Some(staff_member) = bound {
        statement.push(" AND ");
        assignments::push_covered(&mut statement, "entries", staff_member);
    }
    statement
        .push(concat!(
            "), count(*) FILTER (WHERE ",
            to_release!(),
            "), count(*) FILTER (WHERE ",
            to_release!(),
            " AND EXISTS (SELECT FROM entry_attempts AS attempt
                          WHERE attempt.organization_id = entries.organization_id
                            AND attempt.entry_id = entries.entry_id
                            AND attempt.completed_at IS NOT NULL
                            AND attempt.chosen IS DISTINCT FROM 'cancelled'
                            AND NOT ",
            is_final!("attempt"),
            "))
             FROM entries
             WHERE (state = 'waiting' OR state = 'completed' AND released_at IS NULL)
               AND examination_id = ANY("
        ))
        .push_bind(examinations)
        .push(") GROUP BY examination_id");
    let rows: Vec<(ExaminationId, i64, i64, i64)> =
        statement.build_query_as().fetch_all(transaction).await?;
    Ok(rows
        .into_iter()
        .map(|(examination, waiting, unreleased, not_final)| {
            let counted = AwaitingEntries {
                waiting,
                unreleased,
                not_final,
            };
            (examination, counted)
        })
        .collect())
}

/// Those of `examinations`, of the organisation `transaction` acts for, an
/// access code of which was accepted for an entry that is not withdrawn.
pub(crate) async fn list_used(
    transaction: &mut PgConnection,
    examinations: &[ExaminationId],
) -> Result<HashSet<ExaminationId>, sqlx::Error> {
    let used: Vec<ExaminationId> = sqlx::query_scalar(
        "SELECT examination_id FROM unnest($1::uuid[]) AS listed (examination_id)
         WHERE EXISTS (SELECT FROM entries
                       WHERE entries.examination_id = listed.examination_id
                         AND entries.state IN ('waiting', 'admitted', 'refused',
                                                 'completed'))",
    )
    .bind(examinations)
    .fetch_all(transaction)
    .await?;
    Ok(used.into_iter().collect())
}

/// How many entries of the examination `examination`, of the organisation
/// `transaction` acts for, in `rooms` alone when given, are of candidates who
/// are absent or were refused.
pub(crate) async fn count_not_taken(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    rooms: Option<&[String]>,
) -> Result<i64, sqlx::Error> {
    let mut statement = QueryBuilder::new(
        "SELECT count(*) FROM entries WHERE state IN ('absent', 'refused') AND examination_id = ",
    );
    statement.push_bind(examination);
    push_in_rooms(&mut statement, rooms);
    statement.build_query_scalar().fetch_one(transaction).await
}

/// Adds to `statement` the condition that an entry is in one of `rooms`, when
/// given; without, the statement holds none, so that its plan is one for the
/// whole examination.
pub(super) fn push_in_rooms(statement: &mut QueryBuilder<Postgres>, rooms: Option<&[String]>) {
    if let Some(rooms) = rooms {
        statement
            .push(" AND room = ANY(")
            .push_bind(rooms)
            .push(")");
    }
}

/// How many entries of `examination`, of the organisation `transaction` acts
/// for, that are not withdrawn hold no score from elsewhere for each of
/// `outcomes`, in their order.
pub(crate) async fn count_without(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    outcomes: &[&str],
) -> Result<Vec<i64>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT (SELECT count(*) FROM entries
                 WHERE examination_id = $1 AND state <> 'withdrawn' AND NOT outcomes ? outcome)
         FROM unnest($2::text[]) WITH ORDINALITY AS needed (outcome, place)
         ORDER BY place",
    )
    .bind(examination)
    .bind(outcomes)
    .fetch_all(transaction)
    .await
}

/// How many entries of `examination`, of the organisation `transaction` acts
/// for, that are not withdrawn take how many of `parts`, each the context
/// variable that names those chosen and the part's identifier: each number of
/// parts with its entries, the greatest first. An entry without a value of
/// its own takes that of `values`, the examination's.
pub(crate) async fn count_by_parts(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    values: &ContextValues,
    parts: &[(&str, &str)],
) -> Result<Vec<(i64, i64)>, sqlx::Error> {
    let (variables, identifiers): (Vec<&str>, Vec<&str>) = parts.iter().copied().unzip();
    sqlx::query_as(
        "SELECT taken, count(*)
         FROM (SELECT (SELECT count(*)
                       FROM unnest($3::text[], $4::text[]) AS part (variable, identifier)
                       WHERE ($2::jsonb || entry.context_values::jsonb)
                                 #> ARRAY[part.variable, 'list', 'identifier']
                             ? part.identifier) AS taken
               FROM entries AS entry
               WHERE entry.examination_id = $1 AND entry.state <> 'withdrawn') AS entered
         GROUP BY taken ORDER BY taken DESC",
    )
    .bind(examination)
    .bind(values.to_json())
    .bind(&variables)
    .bind(&identifiers)
    .fetch_all(transaction)
    .await
}
