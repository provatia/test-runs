//! Which entries a list holds, and how many: by examination, candidate
//! record, state, room, name, and standing.

use std::collections::HashMap;
use std::slice;

use provatia_api::PageRequest;
use provatia_kernel_client::AttemptId;
use sqlx::{PgConnection, Postgres, QueryBuilder};
use time::OffsetDateTime;
use uuid::Uuid;

use super::storage::{Row, entry_columns};
use super::{Entry, EntryStanding, EntryState};
use crate::candidates;
use crate::id::{CandidateRecordId, EntryId, ExaminationId};

/// Which entries a list holds: those of an examination, or those of a
/// candidate record in every examination.
#[derive(Debug, Clone, Copy, Default)]
pub struct EntryQuery<'a> {
    /// Only entries of this examination, if given.
    pub examination: Option<ExaminationId>,
    /// Only these entries, if given.
    pub entries: Option<&'a [EntryId]>,
    /// Only entries of these candidate records, if given.
    pub candidate_records: Option<&'a [CandidateRecordId]>,
    /// Only entries in this state, if given.
    pub state: Option<EntryState>,
    /// Only entries whose candidate started an attempt at least once.
    pub admitted_once: bool,
    /// Only entries with a result, not cancelled, an item of which was not
    /// rescored, or only the others, if given.
    pub not_rescored: Option<bool>,
    /// Only entries in one of these rooms, if given.
    pub rooms: Option<&'a [String]>,
    /// Only entries whose candidate's name or reference starts with this
    /// text, compared without regard to case, if given.
    pub starting: Option<&'a str>,
    /// Only entries that stand so, if given, with the attempts the kernel
    /// holds suspended.
    pub standing: Option<(EntryStanding, &'a [AttemptId])>,
    /// The page, or every entry when `None`.
    pub page: Option<PageRequest>,
}

impl<'a> EntryQuery<'a> {
    /// Every entry of `examination`.
    #[must_use]
    pub(crate) fn of(examination: ExaminationId) -> Self {
        Self {
            examination: Some(examination),
            ..Self::default()
        }
    }

    /// Every entry of the candidate record `record`.
    #[must_use]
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
///
/// # Errors
///
/// Returns the database's error.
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
            .push_bind(examination.uuid());
    }
    if let Some(entries) = query.entries {
        let entries: Vec<Uuid> = entries.iter().map(|entry| entry.uuid()).collect();
        statement
            .push(" AND entry.entry_id = ANY(")
            .push_bind(entries)
            .push(")");
    }
    if let Some(records) = query.candidate_records {
        let records: Vec<Uuid> = records.iter().map(|record| record.uuid()).collect();
        statement
            .push(" AND entry.candidate_record_id = ANY(")
            .push_bind(records)
            .push(")");
    }
    if let Some(state) = query.state {
        statement
            .push(" AND entry.state = ")
            .push_bind(state.name());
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
    if let Some(starting) = query.starting {
        statement.push(
            " AND entry.candidate_record_id IN (
                  SELECT record.candidate_record_id FROM candidate_records AS record WHERE true",
        );
        candidates::push_starting(&mut statement, starting);
        statement.push(")");
    }
    if let Some((standing, suspended)) = query.standing {
        push_standing(&mut statement, standing, suspended);
    }
    if let Some(after) = query.page.and_then(PageRequest::after) {
        statement.push(" AND entry.entry_id > ").push_bind(after);
    }
    statement.push(" ORDER BY entry.entry_id");
    if let Some(page) = query.page {
        statement.push(" LIMIT ").push_bind(page.rows_to_fetch());
    }
    let rows: Vec<Row> = statement.build_query_as().fetch_all(transaction).await?;
    Ok(rows.into_iter().map(Entry::from).collect())
}

/// The entries of `examination`, of the organisation `transaction` acts for,
/// whose candidates started an attempt, in the order of the candidates'
/// references, each with when its results were released, if they were, and
/// whether it is withdrawn.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn list_attempted_by_reference(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<Vec<(EntryId, Option<OffsetDateTime>, bool)>, sqlx::Error> {
    let entries: Vec<(Uuid, Option<OffsetDateTime>, bool)> = sqlx::query_as(
        "SELECT entry.entry_id, entry.released_at, entry.state = 'withdrawn'
         FROM entries AS entry
             JOIN candidate_records AS record USING (organization_id, candidate_record_id)
         WHERE entry.examination_id = $1
           AND EXISTS (SELECT FROM entry_attempts AS attempt WHERE attempt.entry_id = entry.entry_id)
         ORDER BY record.reference COLLATE \"C\"",
    )
    .bind(examination.uuid())
    .fetch_all(transaction)
    .await?;
    Ok(entries
        .into_iter()
        .map(|(entry, released_at, withdrawn)| (entry.into(), released_at, withdrawn))
        .collect())
}

/// The condition, after `AND`, that the entry named `entry` stands as
/// `standing`, when the kernel holds the attempts `suspended` so: on a break
/// for [`EntryStanding::OnBreak`], for another reason for
/// [`EntryStanding::Suspended`], and for either for
/// [`EntryStanding::Writing`].
fn push_standing(
    statement: &mut QueryBuilder<Postgres>,
    standing: EntryStanding,
    suspended: &[AttemptId],
) {
    let suspended: Vec<String> = suspended.iter().map(ToString::to_string).collect();
    let state = match standing {
        EntryStanding::Waiting => EntryState::Waiting,
        EntryStanding::Absent => EntryState::Absent,
        EntryStanding::Completed => EntryState::Completed,
        EntryStanding::Withdrawn => EntryState::Withdrawn,
        EntryStanding::Suspended
        | EntryStanding::OnBreak
        | EntryStanding::Writing
        | EntryStanding::NotStarted => EntryState::Admitted,
    };
    statement
        .push(" AND entry.state = ")
        .push_bind(state.name());
    match standing {
        EntryStanding::Suspended | EntryStanding::OnBreak => {
            statement
                .push(
                    " AND entry.entry_id IN (
                         SELECT attempt.entry_id FROM entry_attempts AS attempt
                         WHERE attempt.completed_at IS NULL AND attempt.attempt_id = ANY(",
                )
                .push_bind(suspended)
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
                .push_bind(suspended)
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
        | EntryStanding::Completed
        | EntryStanding::Withdrawn => {}
    }
}

/// The entries of an examination that await something of the staff.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct AwaitingEntries {
    /// Those that wait for admission.
    pub waiting: i64,
    /// Those whose attempts are completed, not every one with its result
    /// cancelled, and whose results are not released.
    pub unreleased: i64,
}

/// The entries of each of `examinations`, of the organisation `transaction`
/// acts for, that await something of the staff; an examination of none is
/// left out.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn count_awaiting(
    transaction: &mut PgConnection,
    examinations: &[ExaminationId],
) -> Result<HashMap<ExaminationId, AwaitingEntries>, sqlx::Error> {
    let examinations: Vec<Uuid> = examinations.iter().map(|named| named.uuid()).collect();
    // The entry's attempts are read once, through their index: an OR of two
    // subqueries would be read as a hash of every attempt of the
    // organisation.
    let rows: Vec<(Uuid, i64, i64)> = sqlx::query_as(
        "SELECT examination_id, count(*) FILTER (WHERE state = 'waiting'),
                count(*) FILTER (WHERE state = 'completed' AND (
                    SELECT NOT coalesce(bool_or(chosen = 'cancelled'), false)
                           OR coalesce(bool_or(completed_at IS NOT NULL
                                               AND chosen IS DISTINCT FROM 'cancelled'),
                                       false)
                    FROM entry_attempts AS attempt
                    WHERE attempt.organization_id = entries.organization_id
                      AND attempt.entry_id = entries.entry_id))
         FROM entries
         WHERE examination_id = ANY($1)
           AND (state = 'waiting' OR state = 'completed' AND released_at IS NULL)
         GROUP BY examination_id",
    )
    .bind(&examinations)
    .fetch_all(transaction)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(examination, waiting, unreleased)| {
            let counted = AwaitingEntries {
                waiting,
                unreleased,
            };
            (ExaminationId::from(examination), counted)
        })
        .collect())
}

/// How many entries the examination `examination`, of the organisation
/// `transaction` acts for, has that are not withdrawn.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn count(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT count(*) FROM entries WHERE examination_id = $1 AND state <> 'withdrawn'",
    )
    .bind(examination.uuid())
    .fetch_one(transaction)
    .await
}
