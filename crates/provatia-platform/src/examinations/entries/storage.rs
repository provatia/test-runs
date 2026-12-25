//! Reading and changing entries, in the table `entries`.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::time::Duration;

use provatia_api::PageRequest;
use provatia_kernel_client::{AttemptId, CandidateId};
use sqlx::PgConnection;
use time::OffsetDateTime;
use uuid::Uuid;

use super::{Entry, EntryState};
use crate::examinations::access_codes::IssuedCode;
use crate::examinations::context::ContextValues;
use crate::id::{CandidateRecordId, EntryId, ExaminationId, OrganizationId};
use crate::records::StaffActor;
use crate::score_reports;
use crate::staff::assignments::Room;

/// The columns of an entry, as [`Entry::from`] reads them.
pub(super) type Row = (
    Uuid,
    Uuid,
    Uuid,
    String,
    Option<String>,
    i64,
    bool,
    Option<OffsetDateTime>,
    Option<i32>,
    sqlx::types::Json<BTreeMap<String, u32>>,
    String,
    Option<String>,
    OffsetDateTime,
);

/// The columns of [`Row`], in its order, of the entry named `entry`. The
/// attempts are counted where `EXISTS` would do, since a count is read for
/// each entry, by its index, and an `EXISTS` may be planned as a scan of
/// every attempt of the organisation.
macro_rules! entry_columns {
    () => {
        "entry.entry_id, entry.examination_id, entry.candidate_record_id, entry.state,
         entry.attempt_id,
         (SELECT count(*) FROM entry_attempts AS attempt
          WHERE attempt.entry_id = entry.entry_id),
         (SELECT count(*) > 0 FROM entry_attempts AS attempt
          WHERE attempt.entry_id = entry.entry_id AND attempt.completed_at IS NULL),
         entry.released_at, entry.number, entry.additional_seconds, entry.context_values,
         entry.room, entry.created_at"
    };
}
pub(super) use entry_columns;

impl From<Row> for Entry {
    fn from(
        (
            id,
            examination,
            candidate_record,
            state,
            attempt,
            attempts,
            open_attempt,
            released_at,
            number,
            additional_seconds,
            context_values,
            room,
            created_at,
        ): Row,
    ) -> Self {
        Self {
            id: EntryId::from(id),
            examination: ExaminationId::from(examination),
            candidate_record: CandidateRecordId::from(candidate_record),
            state: state
                .parse()
                .expect("the database holds a state of an entry"),
            attempt: attempt.map(AttemptId::from),
            attempts,
            open_attempt,
            released_at,
            number,
            additional_seconds: additional_seconds.0,
            context_values: ContextValues::from_json(&context_values)
                .expect("the database holds values of context variables"),
            room,
            created_at,
        }
    }
}

/// Enters each of `records` in the examination `examination`, of the
/// organisation `transaction` acts for, that it is not already entered
/// in, in `room`, if given, and returns the entries added. A candidate
/// record entered already keeps its entry.
///
/// # Errors
///
/// Returns the database's error, a record the organisation does not hold
/// included.
pub async fn insert(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    examination: ExaminationId,
    records: &[CandidateRecordId],
    room: Option<&Room>,
) -> Result<Vec<Entry>, sqlx::Error> {
    let records: Vec<Uuid> = records.iter().map(|record| record.uuid()).collect();
    let entries: Vec<Uuid> = records.iter().map(|_| EntryId::generate().uuid()).collect();
    let added: Vec<Uuid> = sqlx::query_scalar(
        "INSERT INTO entries
           (organization_id, entry_id, examination_id, candidate_record_id, room)
         SELECT $1, entry_id, $2, candidate_record_id, $5
         FROM unnest($3::uuid[], $4::uuid[]) AS named (candidate_record_id, entry_id)
         ON CONFLICT (organization_id, examination_id, candidate_record_id) DO NOTHING
         RETURNING entry_id",
    )
    .bind(organization.uuid())
    .bind(examination.uuid())
    .bind(&records)
    .bind(&entries)
    .bind(room.map(Room::as_str))
    .fetch_all(&mut *transaction)
    .await?;
    let rows: Vec<Row> = sqlx::query_as(concat!(
        "SELECT ",
        entry_columns!(),
        " FROM entries AS entry WHERE entry.entry_id = ANY($1) ORDER BY entry.entry_id"
    ))
    .bind(&added)
    .fetch_all(transaction)
    .await?;
    Ok(rows.into_iter().map(Entry::from).collect())
}

/// The entry `entry`, of the organisation `transaction` acts for, if it has
/// one.
///
/// # Errors
///
/// Returns the database's error.
pub async fn load(
    transaction: &mut PgConnection,
    entry: EntryId,
) -> Result<Option<Entry>, sqlx::Error> {
    let row: Option<Row> = sqlx::query_as(concat!(
        "SELECT ",
        entry_columns!(),
        " FROM entries AS entry WHERE entry.entry_id = $1"
    ))
    .bind(entry.uuid())
    .fetch_optional(transaction)
    .await?;
    Ok(row.map(Entry::from))
}

/// The entry `entry`, as [`load`] reads it, locked until `transaction`
/// ends, so that two requests change it one after the other. It is read by a
/// statement of its own once it is locked: a statement that waits for a row
/// reads other tables, as that of the entry's attempts, as they were before
/// it waited (PostgreSQL documentation, "13.2.1. Read Committed Isolation
/// Level").
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn lock(
    transaction: &mut PgConnection,
    entry: EntryId,
) -> Result<Option<Entry>, sqlx::Error> {
    sqlx::query("SELECT FROM entries WHERE entry_id = $1 FOR UPDATE")
        .bind(entry.uuid())
        .execute(&mut *transaction)
        .await?;
    load(transaction, entry).await
}

/// Locks each of `entries`, of the organisation `transaction` acts for, as
/// [`lock`] does, in order of identifier.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn lock_each(
    transaction: &mut PgConnection,
    entries: &[EntryId],
) -> Result<(), sqlx::Error> {
    let entries: Vec<Uuid> = entries.iter().map(|entry| entry.uuid()).collect();
    sqlx::query("SELECT FROM entries WHERE entry_id = ANY($1) ORDER BY entry_id FOR UPDATE")
        .bind(&entries)
        .execute(transaction)
        .await?;
    Ok(())
}

/// Those of `entries`, of the organisation `transaction` acts for, that are
/// not erased, and are not until the transaction ends.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn lock_existing(
    transaction: &mut PgConnection,
    entries: &[EntryId],
) -> Result<HashSet<EntryId>, sqlx::Error> {
    let entries: Vec<Uuid> = entries.iter().map(|entry| entry.uuid()).collect();
    let held: Vec<Uuid> = sqlx::query_scalar(
        "SELECT entry_id FROM entries WHERE entry_id = ANY($1) ORDER BY entry_id FOR KEY SHARE",
    )
    .bind(&entries)
    .fetch_all(transaction)
    .await?;
    Ok(held.into_iter().map(EntryId::from).collect())
}

/// The entry of the candidate whose identifier in the kernel is `candidate`
/// in `examination`, of the organisation `transaction` acts for, if any.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn load_id_by_candidate(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    candidate: &CandidateId,
) -> Result<Option<EntryId>, sqlx::Error> {
    let entry: Option<Uuid> = sqlx::query_scalar(
        "SELECT entry.entry_id FROM entries AS entry
         JOIN candidate_records AS record USING (organization_id, candidate_record_id)
         WHERE entry.examination_id = $1 AND record.candidate = $2",
    )
    .bind(examination.uuid())
    .bind(candidate.as_str())
    .fetch_optional(transaction)
    .await?;
    Ok(entry.map(EntryId::from))
}

/// Locks the entries of `examination`, of the organisation `transaction`
/// acts for, in `state` until the transaction ends, so that what is read of
/// them and of their attempts next stands as they are changed.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn lock_in_state(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    state: EntryState,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "SELECT FROM entries WHERE examination_id = $1 AND state = $2
         ORDER BY entry_id FOR UPDATE",
    )
    .bind(examination.uuid())
    .bind(state.name())
    .execute(transaction)
    .await?;
    Ok(())
}

/// Deletes the entry `entry`, of the organisation `transaction` acts for.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn delete(
    transaction: &mut PgConnection,
    entry: EntryId,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM entries WHERE entry_id = $1")
        .bind(entry.uuid())
        .execute(transaction)
        .await?;
    Ok(())
}

/// The entry admitted to `attempt` at some time, of the organisation
/// `transaction` acts for, if it has one.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn load_by_attempt(
    transaction: &mut PgConnection,
    attempt: &AttemptId,
) -> Result<Option<Entry>, sqlx::Error> {
    let row: Option<Row> = sqlx::query_as(concat!(
        "SELECT ",
        entry_columns!(),
        " FROM entries AS entry
          JOIN entry_attempts AS admitted USING (organization_id, entry_id)
          WHERE admitted.attempt_id = $1"
    ))
    .bind(attempt.as_str())
    .fetch_optional(transaction)
    .await?;
    Ok(row.map(Entry::from))
}

/// The entry admitted at some time to each of `attempts`, of the
/// organisation `transaction` acts for, by attempt; an attempt of no entry is
/// left out.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn list_by_attempt(
    transaction: &mut PgConnection,
    attempts: &[AttemptId],
) -> Result<BTreeMap<AttemptId, Entry>, sqlx::Error> {
    let attempts: Vec<&str> = attempts.iter().map(AttemptId::as_str).collect();
    let admitted: Vec<(String, Uuid)> = sqlx::query_as(
        "SELECT attempt_id, entry_id FROM entry_attempts WHERE attempt_id = ANY($1)",
    )
    .bind(&attempts)
    .fetch_all(&mut *transaction)
    .await?;
    let named: Vec<Uuid> = admitted.iter().map(|(_, entry)| *entry).collect();
    let rows: Vec<Row> = sqlx::query_as(concat!(
        "SELECT ",
        entry_columns!(),
        " FROM entries AS entry WHERE entry.entry_id = ANY($1)"
    ))
    .bind(&named)
    .fetch_all(transaction)
    .await?;
    let entries: HashMap<EntryId, Entry> = rows
        .into_iter()
        .map(Entry::from)
        .map(|entry| (entry.id, entry))
        .collect();
    Ok(admitted
        .into_iter()
        .filter_map(|(attempt, entry)| {
            let entry = entries.get(&EntryId::from(entry))?.clone();
            Some((AttemptId::from(attempt), entry))
        })
        .collect())
}

/// The organisation and the entry whose access code has one of the keyed
/// digests `digests`, read with the directory role, since a code names no
/// organisation.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn load_by_access_code(
    directory: &mut PgConnection,
    digests: &[[u8; 32]],
) -> Result<Option<(OrganizationId, EntryId)>, sqlx::Error> {
    let found: Option<(Uuid, Uuid)> = sqlx::query_as(
        "SELECT organization_id, entry_id FROM entries WHERE access_code_digest = ANY($1)",
    )
    .bind(digests)
    .fetch_optional(directory)
    .await?;
    Ok(found
        .map(|(organization, entry)| (OrganizationId::from(organization), EntryId::from(entry))))
}

/// The sealed access code of each entry of `examination`, of the
/// organisation `transaction` acts for, that has one, in order of
/// identifier, but for an entry withdrawn, whose code is refused, and for
/// one outside `rooms`, when given: those of `page` and the first of the
/// next, or every one without it.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn list_access_codes(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    rooms: Option<&[String]>,
    page: Option<PageRequest>,
) -> Result<Vec<SealedAccessCode>, sqlx::Error> {
    let rows: Vec<AccessCodeRow> = sqlx::query_as(
        "SELECT entry_id, candidate_record_id, number, room, access_code FROM entries
         WHERE examination_id = $1 AND access_code IS NOT NULL AND state <> 'withdrawn'
           AND ($2::uuid IS NULL OR entry_id > $2)
           AND ($4::text[] IS NULL OR room = ANY($4))
         ORDER BY entry_id LIMIT $3",
    )
    .bind(examination.uuid())
    .bind(page.and_then(PageRequest::after))
    .bind(page.map(PageRequest::rows_to_fetch))
    .bind(rooms)
    .fetch_all(transaction)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(entry, record, number, room, sealed)| SealedAccessCode {
            entry: EntryId::from(entry),
            candidate_record: CandidateRecordId::from(record),
            number,
            room,
            sealed,
        })
        .collect())
}

/// The columns of an entry's sealed access code: the entry, its candidate
/// record, its number, its room, and the code.
type AccessCodeRow = (Uuid, Uuid, Option<i32>, Option<String>, Vec<u8>);

/// An entry's access code, sealed, as [`list_access_codes`] reads it.
#[derive(Debug)]
pub(crate) struct SealedAccessCode {
    /// The entry.
    pub entry: EntryId,
    /// The candidate record it enters.
    pub candidate_record: CandidateRecordId,
    /// The entry's number.
    pub number: Option<i32>,
    /// The entry's room, if it has one.
    pub room: Option<String>,
    /// The access code, sealed.
    pub sealed: Vec<u8>,
}

/// When the first results of `examination` were released, if any were.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn load_first_release(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<Option<OffsetDateTime>, sqlx::Error> {
    sqlx::query_scalar("SELECT min(released_at) FROM entries WHERE examination_id = $1")
        .bind(examination.uuid())
        .fetch_one(transaction)
        .await
}

/// Stores each of `codes` as its entry's access code.
///
/// # Errors
///
/// Returns the database's error, a code another entry of the installation
/// holds included, which the 60 bits of a code make a chance of about one
/// in 10^10 for a publication of 10,000 entries among 10,000 others.
pub async fn update_access_code(
    transaction: &mut PgConnection,
    codes: &[IssuedCode],
) -> Result<(), sqlx::Error> {
    let entries: Vec<Uuid> = codes.iter().map(|code| code.entry.uuid()).collect();
    let sealed: Vec<&[u8]> = codes.iter().map(|code| code.sealed.as_slice()).collect();
    let digests: Vec<&[u8]> = codes.iter().map(|code| code.digest.as_slice()).collect();
    sqlx::query(
        "UPDATE entries AS entry
         SET access_code = code.sealed, access_code_digest = code.digest
         FROM unnest($1::uuid[], $2::bytea[], $3::bytea[]) AS code (entry_id, sealed, digest)
         WHERE entry.entry_id = code.entry_id",
    )
    .bind(&entries)
    .bind(&sealed)
    .bind(&digests)
    .execute(transaction)
    .await?;
    Ok(())
}

/// Those of `numbers` that entries of `examination`, of the organisation
/// `transaction` acts for, have.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn list_numbers(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    numbers: &[i32],
) -> Result<HashSet<i32>, sqlx::Error> {
    let taken: Vec<i32> = sqlx::query_scalar(
        "SELECT number FROM entries WHERE examination_id = $1 AND number = ANY($2)",
    )
    .bind(examination.uuid())
    .bind(numbers)
    .fetch_all(transaction)
    .await?;
    Ok(taken.into_iter().collect())
}

/// Gives each entry of `numbers` the number beside it.
///
/// # Errors
///
/// Returns the database's error, a number another entry of the examination
/// holds included.
pub async fn update_numbers(
    transaction: &mut PgConnection,
    numbers: &[(EntryId, i32)],
) -> Result<(), sqlx::Error> {
    let (entries, numbers): (Vec<Uuid>, Vec<i32>) = numbers
        .iter()
        .map(|(entry, number)| (entry.uuid(), *number))
        .unzip();
    sqlx::query(
        "UPDATE entries AS entry SET number = given.number
         FROM unnest($1::uuid[], $2::integer[]) AS given (entry_id, number)
         WHERE entry.entry_id = given.entry_id",
    )
    .bind(&entries)
    .bind(&numbers)
    .execute(transaction)
    .await?;
    Ok(())
}

/// What an entry gives its attempts beside the examination's settings.
#[derive(Debug)]
pub(crate) struct EntrySettings {
    /// The entry.
    pub entry: EntryId,
    /// The seconds its attempt adds to each timed unit named.
    pub additional_seconds: BTreeMap<String, u32>,
    /// The values of context variables its attempts start with.
    pub context_values: ContextValues,
}

/// The columns of [`EntrySettings`], as the database holds them.
type SettingsRow = (Uuid, sqlx::types::Json<BTreeMap<String, u32>>, String);

/// The settings of each entry of `examination`, of the organisation
/// `transaction` acts for, that states additional seconds or context
/// values, in the order of their identifiers.
///
/// # Errors
///
/// Returns the database's error.
///
/// # Panics
///
/// Panics if the database holds context values that do not read.
pub(crate) async fn list_settings(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<Vec<EntrySettings>, sqlx::Error> {
    let rows: Vec<SettingsRow> = sqlx::query_as(
        "SELECT entry_id, additional_seconds, context_values FROM entries
         WHERE examination_id = $1 AND (additional_seconds <> '{}' OR context_values <> '{}')
         ORDER BY entry_id",
    )
    .bind(examination.uuid())
    .fetch_all(transaction)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(entry, seconds, values)| EntrySettings {
            entry: EntryId::from(entry),
            additional_seconds: seconds.0,
            context_values: ContextValues::from_json(&values)
                .expect("the database holds values of context variables"),
        })
        .collect())
}

/// The examinations among `examinations`, of the organisation `transaction`
/// acts for, an attempt of an entry of which is open.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn list_with_open_attempt(
    transaction: &mut PgConnection,
    examinations: &[ExaminationId],
) -> Result<HashSet<ExaminationId>, sqlx::Error> {
    let examinations: Vec<Uuid> = examinations.iter().map(|named| named.uuid()).collect();
    let open: Vec<Uuid> = sqlx::query_scalar(
        "SELECT examination_id FROM unnest($1::uuid[]) AS named (examination_id)
         WHERE EXISTS (SELECT FROM entries AS entry
                       JOIN entry_attempts AS attempt USING (organization_id, entry_id)
                       WHERE entry.examination_id = named.examination_id
                         AND attempt.completed_at IS NULL)",
    )
    .bind(&examinations)
    .fetch_all(transaction)
    .await?;
    Ok(open.into_iter().map(ExaminationId::from).collect())
}

/// Moves each entry of `changes` that is in one of `from` to the state given
/// with it, and returns those it moved. The rows are locked in order of
/// identifier, so that of two transactions that move the same entries one
/// waits for the other.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn update_state(
    transaction: &mut PgConnection,
    changes: &[(EntryId, EntryState)],
    from: &[EntryState],
) -> Result<HashSet<EntryId>, sqlx::Error> {
    let (entries, states): (Vec<Uuid>, Vec<&str>) = changes
        .iter()
        .map(|(entry, to)| (entry.uuid(), to.name()))
        .unzip();
    let from: Vec<&str> = from.iter().map(|state| state.name()).collect();
    let moved: Vec<Uuid> = sqlx::query_scalar(
        "WITH held AS (
             SELECT entry_id FROM entries WHERE entry_id = ANY($1) AND state = ANY($3)
             ORDER BY entry_id FOR UPDATE
         )
         UPDATE entries AS entry SET state = moved.state
         FROM held JOIN unnest($1::uuid[], $2::text[]) AS moved (entry_id, state) USING (entry_id)
         WHERE entry.entry_id = held.entry_id
         RETURNING entry.entry_id",
    )
    .bind(&entries)
    .bind(&states)
    .bind(&from)
    .fetch_all(transaction)
    .await?;
    Ok(moved.into_iter().map(EntryId::from).collect())
}

/// Gives `entry` the seconds `seconds` adds to each timed unit, and returns
/// whether they differ from those it had.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn update_additional_seconds(
    transaction: &mut PgConnection,
    entry: EntryId,
    seconds: &BTreeMap<String, u32>,
) -> Result<bool, sqlx::Error> {
    let changed = sqlx::query(
        "UPDATE entries SET additional_seconds = $2
         WHERE entry_id = $1 AND additional_seconds IS DISTINCT FROM $2",
    )
    .bind(entry.uuid())
    .bind(sqlx::types::Json(seconds))
    .execute(transaction)
    .await?;
    Ok(changed.rows_affected() == 1)
}

/// Holds the additional seconds of `entry` for a start, for `holding` from
/// now, or lets them go for `None`.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn update_starting_until(
    transaction: &mut PgConnection,
    entry: EntryId,
    holding: Option<Duration>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE entries SET starting_until = now() + make_interval(secs => $2) WHERE entry_id = $1",
    )
    .bind(entry.uuid())
    .bind(holding.map(|holding| holding.as_secs_f64()))
    .execute(transaction)
    .await?;
    Ok(())
}

/// Whether a start of `entry` holds its additional seconds now.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn load_starting(
    transaction: &mut PgConnection,
    entry: EntryId,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT coalesce(starting_until > now(), false) FROM entries WHERE entry_id = $1",
    )
    .bind(entry.uuid())
    .fetch_one(transaction)
    .await
}

/// Gives `entry` the values of context variables `values`, and returns
/// whether they differ from those it had.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn update_context_values(
    transaction: &mut PgConnection,
    entry: EntryId,
    values: &ContextValues,
) -> Result<bool, sqlx::Error> {
    let changed = sqlx::query(
        "UPDATE entries SET context_values = $2
         WHERE entry_id = $1 AND context_values IS DISTINCT FROM $2",
    )
    .bind(entry.uuid())
    .bind(values.to_json())
    .execute(transaction)
    .await?;
    Ok(changed.rows_affected() == 1)
}

/// Marks each entry of `entries` released, by the actor `by`, or by the
/// assessment platform when `None`, unless it was released before, queues
/// the check of their score reports, and returns those it released.
///
/// # Errors
///
/// Returns the database's error.
pub async fn update_released(
    transaction: &mut PgConnection,
    entries: &[EntryId],
    by: Option<StaffActor>,
) -> Result<Vec<EntryId>, sqlx::Error> {
    if entries.is_empty() {
        return Ok(Vec::new());
    }
    let entries: Vec<Uuid> = entries.iter().map(|entry| entry.uuid()).collect();
    let released: Vec<Uuid> = sqlx::query_scalar(
        "WITH held AS (
             SELECT entry_id FROM entries WHERE entry_id = ANY($1) AND released_at IS NULL
             ORDER BY entry_id FOR UPDATE
         )
         UPDATE entries AS entry
         SET released_at = now(), released_by = $2, released_by_id = $3
         FROM held WHERE entry.entry_id = held.entry_id
         RETURNING entry.entry_id",
    )
    .bind(&entries)
    .bind(by.map_or("assessment_platform", StaffActor::kind))
    .bind(by.map(StaffActor::uuid))
    .fetch_all(&mut *transaction)
    .await?;
    let released: Vec<EntryId> = released.into_iter().map(EntryId::from).collect();
    score_reports::queue(transaction, &released).await?;
    Ok(released)
}

/// The entries of `examination`, of the organisation `transaction` acts for,
/// that are not withdrawn nor released and have a completed attempt whose
/// result is not cancelled.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn list_unreleased_kept(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<Vec<EntryId>, sqlx::Error> {
    let entries: Vec<Uuid> = sqlx::query_scalar(
        "SELECT entry_id FROM entries AS entry
         WHERE examination_id = $1 AND state <> 'withdrawn' AND released_at IS NULL
           AND EXISTS (SELECT FROM entry_attempts AS attempt
                       WHERE attempt.entry_id = entry.entry_id
                         AND attempt.completed_at IS NOT NULL
                         AND attempt.chosen IS DISTINCT FROM 'cancelled')
         ORDER BY entry_id",
    )
    .bind(examination.uuid())
    .fetch_all(transaction)
    .await?;
    Ok(entries.into_iter().map(EntryId::from).collect())
}

/// Who released the results of `entry`, `None` while they are not released
/// or when the assessment platform released them.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn load_releaser(
    transaction: &mut PgConnection,
    entry: EntryId,
) -> Result<Option<StaffActor>, sqlx::Error> {
    let releaser: Option<(String, Uuid)> = sqlx::query_as(
        "SELECT released_by, released_by_id FROM entries
         WHERE entry_id = $1 AND released_by_id IS NOT NULL",
    )
    .bind(entry.uuid())
    .fetch_optional(transaction)
    .await?;
    releaser
        .map(|(kind, id)| StaffActor::read(&kind, id))
        .transpose()
}

/// Gives the entry `entry`, of the organisation `transaction` acts for,
/// `room`, or none, and returns whether that changed it.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn update_room(
    transaction: &mut PgConnection,
    entry: EntryId,
    room: Option<&Room>,
) -> Result<bool, sqlx::Error> {
    let updated = sqlx::query(
        "UPDATE entries SET room = $2 WHERE entry_id = $1 AND room IS DISTINCT FROM $2",
    )
    .bind(entry.uuid())
    .bind(room.map(Room::as_str))
    .execute(transaction)
    .await?;
    Ok(updated.rows_affected() > 0)
}

/// The candidate record of each entry of `examination`, of the organisation
/// `transaction` acts for.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn list_candidate_records(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<Vec<CandidateRecordId>, sqlx::Error> {
    let records: Vec<Uuid> =
        sqlx::query_scalar("SELECT candidate_record_id FROM entries WHERE examination_id = $1")
            .bind(examination.uuid())
            .fetch_all(transaction)
            .await?;
    Ok(records.into_iter().map(CandidateRecordId::from).collect())
}

/// The rooms of the entries of `examination`, of the organisation
/// `transaction` acts for, in order of their names, of those in `rooms`
/// alone when given.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn list_rooms(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    rooms: Option<&[String]>,
) -> Result<Vec<String>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT DISTINCT room FROM entries
         WHERE examination_id = $1 AND room IS NOT NULL
           AND ($2::text[] IS NULL OR room = ANY($2))
         ORDER BY room",
    )
    .bind(examination.uuid())
    .bind(rooms)
    .fetch_all(transaction)
    .await
}
