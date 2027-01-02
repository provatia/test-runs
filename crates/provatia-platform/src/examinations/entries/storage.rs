//! Reading and changing entries, in the table `entries`.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::time::Duration;

use provatia_api::PageRequest;
use provatia_kernel_client::{AttemptId, CandidateId, DeliveryId};
use provatia_service::sealing::SealingKeys;
use sqlx::types::Json;
use sqlx::{PgConnection, QueryBuilder};
use time::OffsetDateTime;

use super::query::push_in_rooms;
use super::{Entry, EntryState, GivenScores, RoomEntries, to_release};
use crate::candidates;
use crate::examinations::access_codes::IssuedCode;
use crate::examinations::context::ContextValues;
use crate::examinations::settings::ExaminationTitle;
use crate::id::{CandidateRecordId, EntryId, ExaminationId, OrganizationId};
use crate::records::StaffActor;
use crate::score_reports;
use crate::staff::assignments::Room;

/// The columns of an [`Entry`], of the entry named `entry`. The attempts are
/// counted where `EXISTS` would do, since a count is read for each entry, by
/// its index, and an `EXISTS` may be planned as a scan of every attempt of
/// the organisation.
macro_rules! entry_columns {
    () => {
        "entry.entry_id, entry.examination_id, entry.candidate_record_id, entry.state,
         entry.attempt_id,
         (SELECT count(*) FROM entry_attempts AS attempt
          WHERE attempt.entry_id = entry.entry_id) AS attempts,
         (SELECT count(*) > 0 FROM entry_attempts AS attempt
          WHERE attempt.entry_id = entry.entry_id AND attempt.completed_at IS NULL)
             AS open_attempt,
         entry.released_at, entry.held_at, entry.held_by, entry.held_by_id, entry.hold_reason,
         entry.number, entry.additional_seconds, entry.context_values,
         entry.outcomes, entry.room, entry.created_at"
    };
}
pub(super) use entry_columns;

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
    let entries: Vec<EntryId> = records.iter().map(|_| EntryId::generate()).collect();
    let added: Vec<EntryId> = sqlx::query_scalar(
        "INSERT INTO entries
           (organization_id, entry_id, examination_id, candidate_record_id, room)
         SELECT $1, entry_id, $2, candidate_record_id, $5
         FROM unnest($3::uuid[], $4::uuid[]) AS named (candidate_record_id, entry_id)
         ON CONFLICT (organization_id, examination_id, candidate_record_id) DO NOTHING
         RETURNING entry_id",
    )
    .bind(organization)
    .bind(examination)
    .bind(records)
    .bind(&entries)
    .bind(room.map(Room::as_str))
    .fetch_all(&mut *transaction)
    .await?;
    sqlx::query_as(concat!(
        "SELECT ",
        entry_columns!(),
        " FROM entries AS entry WHERE entry.entry_id = ANY($1) ORDER BY entry.entry_id"
    ))
    .bind(&added)
    .fetch_all(transaction)
    .await
}

/// The entry `entry`, of the organisation `transaction` acts for, if it has
/// one, and its examination is not deleted.
///
/// # Errors
///
/// Returns the database's error.
pub async fn load(
    transaction: &mut PgConnection,
    entry: EntryId,
) -> Result<Option<Entry>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT ",
        entry_columns!(),
        " FROM entries AS entry JOIN examinations USING (organization_id, examination_id)
          WHERE entry.entry_id = $1"
    ))
    .bind(entry)
    .fetch_optional(transaction)
    .await
}

/// The entry `entry`, as [`load`] reads it, locked until `transaction`
/// ends, so that two requests change it one after the other. It is read by a
/// statement of its own once it is locked: a statement that waits for a row
/// reads other tables, as that of the entry's attempts, as they were before
/// it waited (PostgreSQL documentation, "13.2.1. Read Committed Isolation
/// Level").
pub(crate) async fn lock(
    transaction: &mut PgConnection,
    entry: EntryId,
) -> Result<Option<Entry>, sqlx::Error> {
    sqlx::query("SELECT FROM entries WHERE entry_id = $1 FOR UPDATE")
        .bind(entry)
        .execute(&mut *transaction)
        .await?;
    load(transaction, entry).await
}

/// Locks each of `entries`, of the organisation `transaction` acts for, as
/// [`lock`] does, in order of identifier.
pub(crate) async fn lock_each(
    transaction: &mut PgConnection,
    entries: &[EntryId],
) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT FROM entries WHERE entry_id = ANY($1) ORDER BY entry_id FOR UPDATE")
        .bind(entries)
        .execute(transaction)
        .await?;
    Ok(())
}

/// Locks each entry of `examination`, of the organisation `transaction` acts
/// for, whose candidate record has one of `references`, as [`lock`] does, in
/// order of identifier.
pub(crate) async fn lock_by_references(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    references: &[&str],
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "SELECT FROM entries AS entry
         JOIN candidate_records AS record USING (organization_id, candidate_record_id)
         WHERE entry.examination_id = $1 AND record.reference = ANY($2)
         ORDER BY entry.entry_id FOR UPDATE OF entry",
    )
    .bind(examination)
    .bind(references)
    .execute(transaction)
    .await?;
    Ok(())
}

/// The entries that [`lock_by_references`] locks, not locked.
pub(crate) async fn list_by_references(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    references: &[&str],
) -> Result<Vec<EntryId>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT entry.entry_id FROM entries AS entry
         JOIN candidate_records AS record USING (organization_id, candidate_record_id)
         WHERE entry.examination_id = $1 AND record.reference = ANY($2)",
    )
    .bind(examination)
    .bind(references)
    .fetch_all(transaction)
    .await
}

/// Those of `entries`, of the organisation `transaction` acts for, that are
/// not erased, and are not until the transaction ends.
pub(crate) async fn lock_existing(
    transaction: &mut PgConnection,
    entries: &[EntryId],
) -> Result<HashSet<EntryId>, sqlx::Error> {
    let held: Vec<_> = sqlx::query_scalar(
        "SELECT entry_id FROM entries WHERE entry_id = ANY($1) ORDER BY entry_id FOR KEY SHARE",
    )
    .bind(entries)
    .fetch_all(transaction)
    .await?;
    Ok(held.into_iter().collect())
}

/// Locks `entry`, of the organisation `transaction` acts for, against another
/// change until the transaction ends, and returns whether it is not erased.
/// What refers to it is stored meanwhile all the same.
pub(crate) async fn lock_present(
    transaction: &mut PgConnection,
    entry: EntryId,
) -> Result<bool, sqlx::Error> {
    let locked = sqlx::query("SELECT FROM entries WHERE entry_id = $1 FOR NO KEY UPDATE")
        .bind(entry)
        .execute(transaction)
        .await?;
    Ok(locked.rows_affected() == 1)
}

/// The entry of the candidate whose identifier in the kernel is `candidate`
/// in `examination`, of the organisation `transaction` acts for, if any.
pub(crate) async fn load_id_by_candidate(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    candidate: &CandidateId,
) -> Result<Option<EntryId>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT entry.entry_id FROM entries AS entry
         JOIN candidate_records AS record USING (organization_id, candidate_record_id)
         WHERE entry.examination_id = $1 AND record.candidate = $2",
    )
    .bind(examination)
    .bind(candidate.as_str())
    .fetch_optional(transaction)
    .await
}

/// Locks the entries of `examination`, of the organisation `transaction`
/// acts for, in `state` until the transaction ends, so that what is read of
/// them and of their attempts next stands as they are changed.
pub(crate) async fn lock_in_state(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    state: EntryState,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "SELECT FROM entries WHERE examination_id = $1 AND state = $2
         ORDER BY entry_id FOR UPDATE",
    )
    .bind(examination)
    .bind(state)
    .execute(transaction)
    .await?;
    Ok(())
}

/// The first `limit` entries of `examination`, of the organisation
/// `transaction` acts for, though it is deleted, in order of identifier.
pub(crate) async fn list_first(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    limit: i64,
) -> Result<Vec<EntryId>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT entry_id FROM entries WHERE examination_id = $1 ORDER BY entry_id LIMIT $2",
    )
    .bind(examination)
    .bind(limit)
    .fetch_all(transaction)
    .await
}

/// Deletes `entries`, of the organisation `transaction` acts for, with every
/// row that refers to one.
pub(crate) async fn delete(
    transaction: &mut PgConnection,
    entries: &[EntryId],
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM entries WHERE entry_id = ANY($1)")
        .bind(entries)
        .execute(transaction)
        .await?;
    Ok(())
}

/// The entry of `attempt`, of the organisation `transaction` acts for, if it
/// has one.
pub(crate) async fn load_by_attempt(
    transaction: &mut PgConnection,
    attempt: &AttemptId,
) -> Result<Option<Entry>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT ",
        entry_columns!(),
        " FROM entries AS entry
          JOIN entry_attempts AS admitted USING (organization_id, entry_id)
          WHERE admitted.attempt_id = $1"
    ))
    .bind(attempt.as_str())
    .fetch_optional(transaction)
    .await
}

/// The entry of each of `attempts`, of the organisation `transaction` acts
/// for, by attempt; an attempt of no entry is left out, and one whose
/// examination is deleted, though its rows are left.
pub(crate) async fn list_by_attempt(
    transaction: &mut PgConnection,
    attempts: &[AttemptId],
) -> Result<BTreeMap<AttemptId, Entry>, sqlx::Error> {
    let attempts: Vec<&str> = attempts.iter().map(AttemptId::as_str).collect();
    let admitted: Vec<(String, EntryId)> = sqlx::query_as(
        "SELECT attempt_id, entry_id FROM entry_attempts WHERE attempt_id = ANY($1)",
    )
    .bind(&attempts)
    .fetch_all(&mut *transaction)
    .await?;
    let named: Vec<EntryId> = admitted.iter().map(|(_, entry)| *entry).collect();
    let rows: Vec<Entry> = sqlx::query_as(concat!(
        "SELECT ",
        entry_columns!(),
        " FROM entries AS entry JOIN examinations USING (organization_id, examination_id)
          WHERE entry.entry_id = ANY($1)"
    ))
    .bind(&named)
    .fetch_all(transaction)
    .await?;
    let entries: HashMap<EntryId, Entry> =
        rows.into_iter().map(|entry| (entry.id, entry)).collect();
    Ok(admitted
        .into_iter()
        .filter_map(|(attempt, entry)| {
            let entry = entries.get(&entry)?.clone();
            Some((AttemptId::from(attempt), entry))
        })
        .collect())
}

/// The organisation and the entry whose access code has one of the keyed
/// digests `digests`, read with the directory role, since a code names no
/// organisation.
pub(crate) async fn load_by_access_code(
    directory: &mut PgConnection,
    digests: &[[u8; 32]],
) -> Result<Option<(OrganizationId, EntryId)>, sqlx::Error> {
    sqlx::query_as(
        "SELECT organization_id, entry_id FROM entries WHERE access_code_digest = ANY($1)",
    )
    .bind(digests)
    .fetch_optional(directory)
    .await
}

/// The sealed access code of each entry of `examination`, of the
/// organisation `transaction` acts for, that has one, in order of
/// identifier, but for an entry withdrawn, whose code is refused, for one
/// whose candidate has another reference than `reference`, and for one
/// outside `rooms`, when given: those of `page` and the first of the next.
/// The statement holds the conditions given alone, so that its plan is one
/// for them.
pub(crate) async fn list_access_codes(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    reference: Option<&str>,
    rooms: Option<&[String]>,
    page: PageRequest,
) -> Result<Vec<SealedAccessCode>, sqlx::Error> {
    let mut statement = QueryBuilder::new(
        "SELECT entry_id, candidate_record_id, number, room, access_code,
                (SELECT count(*) > 0 FROM entry_attempts AS attempt
                 WHERE attempt.entry_id = entries.entry_id AND attempt.completed_at IS NULL)
                    AS attempt_open
         FROM entries
         WHERE access_code IS NOT NULL AND state <> 'withdrawn' AND examination_id = ",
    );
    statement.push_bind(examination);
    if let Some(reference) = reference {
        candidates::push_of_reference(&mut statement, "candidate_record_id", reference);
    }
    push_in_rooms(&mut statement, rooms);
    if let Some(after) = page.after() {
        statement.push(" AND entry_id > ").push_bind(after);
    }
    statement
        .push(" ORDER BY entry_id LIMIT ")
        .push_bind(page.rows_to_fetch())
        .build_query_as()
        .fetch_all(transaction)
        .await
}

/// An entry's access code, sealed, as [`list_access_codes`] reads it.
#[derive(Debug, sqlx::FromRow)]
pub(crate) struct SealedAccessCode {
    #[sqlx(rename = "entry_id")]
    pub(crate) entry: EntryId,
    /// The candidate record it enters.
    #[sqlx(rename = "candidate_record_id")]
    pub(crate) candidate_record: CandidateRecordId,
    /// The entry's number.
    pub(crate) number: Option<i32>,
    /// The entry's room, if it has one.
    pub(crate) room: Option<String>,
    /// The access code, sealed.
    #[sqlx(rename = "access_code")]
    pub(crate) sealed: Vec<u8>,
    /// Whether an attempt of the entry is open.
    pub(crate) attempt_open: bool,
}

/// When the first results of `examination` were released, if any were.
pub(crate) async fn load_first_release(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<Option<OffsetDateTime>, sqlx::Error> {
    sqlx::query_scalar("SELECT min(released_at) FROM entries WHERE examination_id = $1")
        .bind(examination)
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
    let entries: Vec<EntryId> = codes.iter().map(|code| code.entry).collect();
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

/// The first `limit` entries after `after`, of the organisation `transaction`
/// acts for, whose access code none of `keys` opens.
pub(crate) async fn list_unopened(
    transaction: &mut PgConnection,
    keys: &SealingKeys,
    after: EntryId,
    limit: i64,
) -> Result<Vec<EntryId>, sqlx::Error> {
    let known: Vec<_> = keys.each().map(|key| key.id().to_vec()).collect();
    sqlx::query_scalar(
        "SELECT entry_id FROM entries
         WHERE entry_id > $1 AND substring(access_code FROM 1 FOR 8) <> ALL ($2)
         ORDER BY entry_id LIMIT $3",
    )
    .bind(after)
    .bind(known)
    .bind(limit)
    .fetch_all(transaction)
    .await
}

/// Those of `numbers` that entries of `examination`, of the organisation
/// `transaction` acts for, have.
pub(crate) async fn list_numbers(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    numbers: &[i32],
) -> Result<HashSet<i32>, sqlx::Error> {
    let taken: Vec<i32> = sqlx::query_scalar(
        "SELECT number FROM entries WHERE examination_id = $1 AND number = ANY($2)",
    )
    .bind(examination)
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
    let (entries, numbers): (Vec<EntryId>, Vec<i32>) = numbers.iter().copied().unzip();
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

/// What an entry gives its attempts and their results beside the examination's
/// settings.
#[derive(Debug, sqlx::FromRow)]
pub(crate) struct EntrySettings {
    #[sqlx(rename = "entry_id")]
    pub(crate) entry: EntryId,
    /// The seconds its attempt adds to each timed unit named.
    #[sqlx(json)]
    pub(crate) additional_seconds: BTreeMap<String, u32>,
    /// The values of context variables its attempts start with.
    #[sqlx(try_from = "String")]
    pub(crate) context_values: ContextValues,
    /// The scores from elsewhere it holds.
    #[sqlx(json)]
    pub(crate) outcomes: GivenScores,
}

/// The settings of each entry of `examination`, of the organisation
/// `transaction` acts for, that states additional seconds, context values,
/// or scores from elsewhere, in the order of their identifiers.
pub(crate) async fn list_settings(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<Vec<EntrySettings>, sqlx::Error> {
    sqlx::query_as(
        "SELECT entry_id, additional_seconds, context_values, outcomes FROM entries
         WHERE examination_id = $1
           AND (additional_seconds <> '{}' OR context_values <> '{}' OR outcomes <> '{}')
         ORDER BY entry_id",
    )
    .bind(examination)
    .fetch_all(transaction)
    .await
}

/// The examinations among `examinations`, of the organisation `transaction`
/// acts for, an attempt of an entry of which is open.
pub(crate) async fn list_with_open_attempt(
    transaction: &mut PgConnection,
    examinations: &[ExaminationId],
) -> Result<HashSet<ExaminationId>, sqlx::Error> {
    let open: Vec<_> = sqlx::query_scalar(
        "SELECT examination_id FROM unnest($1::uuid[]) AS named (examination_id)
         WHERE EXISTS (SELECT FROM entries AS entry
                       JOIN entry_attempts AS attempt USING (organization_id, entry_id)
                       WHERE entry.examination_id = named.examination_id
                         AND attempt.completed_at IS NULL)",
    )
    .bind(examinations)
    .fetch_all(transaction)
    .await?;
    Ok(open.into_iter().collect())
}

/// Moves each entry of `changes` that is in one of `from` to the state given
/// with it, and returns those it moved. The rows are locked in order of
/// identifier, so that of two transactions that move the same entries one
/// waits for the other.
pub(crate) async fn update_state(
    transaction: &mut PgConnection,
    changes: &[(EntryId, EntryState)],
    from: &[EntryState],
) -> Result<HashSet<EntryId>, sqlx::Error> {
    let (entries, states): (Vec<EntryId>, Vec<EntryState>) = changes.iter().copied().unzip();
    let held: Vec<_> = sqlx::query_scalar(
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
    .bind(from)
    .fetch_all(transaction)
    .await?;
    Ok(held.into_iter().collect())
}

/// Gives `entry` the seconds `seconds` adds to each timed unit.
pub(crate) async fn update_additional_seconds(
    transaction: &mut PgConnection,
    entry: EntryId,
    seconds: &BTreeMap<String, u32>,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE entries SET additional_seconds = $2 WHERE entry_id = $1")
        .bind(entry)
        .bind(Json(seconds))
        .execute(transaction)
        .await?;
    Ok(())
}

/// Holds the settings of `entry` for a start that asks the kernel, for
/// `holding` from now, after which the start is an unanswered one, or lets them
/// go for `None`.
pub(crate) async fn update_starting_until(
    transaction: &mut PgConnection,
    entry: EntryId,
    holding: Option<Duration>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE entries SET starting_until = now() + make_interval(secs => $2) WHERE entry_id = $1",
    )
    .bind(entry)
    .bind(holding.map(|holding| holding.as_secs_f64()))
    .execute(transaction)
    .await?;
    Ok(())
}

/// Those of `entries` whose settings a start holds, an unanswered one
/// included.
pub(crate) async fn list_starting(
    transaction: &mut PgConnection,
    entries: &[EntryId],
) -> Result<HashSet<EntryId>, sqlx::Error> {
    let starting: Vec<EntryId> = sqlx::query_scalar(
        "SELECT entry_id FROM entries WHERE entry_id = ANY($1) AND starting_until IS NOT NULL",
    )
    .bind(entries)
    .fetch_all(transaction)
    .await?;
    Ok(starting.into_iter().collect())
}

/// A start that ended without an answer of the kernel, which may have started
/// the attempt.
#[derive(Debug, sqlx::FromRow)]
pub(crate) struct UnansweredStart {
    /// The entry it was for.
    #[sqlx(rename = "entry_id")]
    entry: EntryId,
    /// The entry's candidate, in the kernel.
    #[sqlx(try_from = "String")]
    pub(crate) candidate: CandidateId,
    /// The delivery of the entry's examination.
    #[sqlx(rename = "delivery_id", try_from = "String")]
    pub(crate) delivery: DeliveryId,
    /// When it became one.
    starting_until: OffsetDateTime,
}

/// The unanswered starts of `entries`, of the organisation `transaction` acts
/// for.
pub(crate) async fn list_unanswered_starts(
    transaction: &mut PgConnection,
    entries: &[EntryId],
) -> Result<Vec<UnansweredStart>, sqlx::Error> {
    sqlx::query_as(
        "SELECT entry.entry_id, record.candidate, examination.delivery_id, entry.starting_until
         FROM entries AS entry
         JOIN candidate_records AS record USING (organization_id, candidate_record_id)
         JOIN examinations AS examination USING (organization_id, examination_id)
         WHERE entry.entry_id = ANY($1) AND entry.starting_until <= now()",
    )
    .bind(entries)
    .fetch_all(transaction)
    .await
}

/// Lets go of the settings that `start` holds, unless another start holds
/// them since.
pub(crate) async fn end_unanswered_start(
    transaction: &mut PgConnection,
    start: &UnansweredStart,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE entries SET starting_until = NULL WHERE entry_id = $1 AND starting_until = $2",
    )
    .bind(start.entry)
    .bind(start.starting_until)
    .execute(transaction)
    .await?;
    Ok(())
}

/// Gives each entry of `given` the room and the values of context variables
/// beside it, in the place of its own.
pub(crate) async fn update_settings(
    transaction: &mut PgConnection,
    given: &[(EntryId, Option<&str>, ContextValues)],
) -> Result<(), sqlx::Error> {
    if given.is_empty() {
        return Ok(());
    }
    let entries: Vec<EntryId> = given.iter().map(|(entry, ..)| *entry).collect();
    let rooms: Vec<Option<&str>> = given.iter().map(|(_, room, _)| *room).collect();
    let values: Vec<String> = (given.iter())
        .map(|(.., values)| values.to_json())
        .collect();
    sqlx::query(
        "UPDATE entries AS entry SET room = given.room, context_values = given.context_values
         FROM unnest($1::uuid[], $2::text[], $3::text[]) AS given (entry_id, room, context_values)
         WHERE entry.entry_id = given.entry_id",
    )
    .bind(&entries)
    .bind(&rooms)
    .bind(&values)
    .execute(transaction)
    .await?;
    Ok(())
}

/// Stores the additional time, the values of context variables, and the scores
/// from elsewhere that each of `stated`, which no attempt was started at, took
/// along from the entry beside it, of the examination titled `from`, and of
/// each score who gave it there, when, and why. A score given there since that
/// entry was read is not among them.
pub(crate) async fn update_stated(
    transaction: &mut PgConnection,
    from: &ExaminationTitle,
    stated: &[(&Entry, EntryId)],
) -> Result<(), sqlx::Error> {
    if stated.is_empty() {
        return Ok(());
    }
    let (entries, former): (Vec<EntryId>, Vec<EntryId>) =
        stated.iter().map(|(entry, from)| (entry.id, *from)).unzip();
    let seconds: Vec<_> = (stated.iter())
        .map(|(entry, _)| Json(&entry.additional_seconds))
        .collect();
    let values: Vec<String> = (stated.iter())
        .map(|(entry, _)| entry.context_values.to_json())
        .collect();
    let outcomes: Vec<_> = (stated.iter())
        .map(|(entry, _)| Json(&entry.outcomes))
        .collect();
    sqlx::query(
        "WITH stating AS (
             UPDATE entries AS entry
             SET additional_seconds = stated.additional_seconds,
                 context_values = stated.context_values, outcomes = stated.outcomes
             FROM unnest($1::uuid[], $2::uuid[], $3::jsonb[], $4::text[], $5::jsonb[])
                  AS stated (entry_id, former_id, additional_seconds, context_values, outcomes)
             WHERE entry.entry_id = stated.entry_id
             RETURNING entry.entry_id, stated.former_id, entry.outcomes
         )
         INSERT INTO entry_scores
           (organization_id, entry_id, outcome, value, given_by, reason, given_at,
            taken_along_from)
         SELECT DISTINCT ON (stating.entry_id, given.outcome)
                given.organization_id, stating.entry_id, given.outcome, given.value,
                given.given_by, given.reason, given.given_at, $6
         FROM stating JOIN entry_scores AS given ON given.entry_id = stating.former_id
         WHERE given.value = stating.outcomes -> given.outcome -> 'value'
         ORDER BY stating.entry_id, given.outcome, given.given_at DESC",
    )
    .bind(&entries)
    .bind(&former)
    .bind(&seconds)
    .bind(&values)
    .bind(&outcomes)
    .bind(from)
    .execute(transaction)
    .await?;
    Ok(())
}

/// Gives `entry` the values of context variables `values`.
pub(crate) async fn update_context_values(
    transaction: &mut PgConnection,
    entry: EntryId,
    values: &ContextValues,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE entries SET context_values = $2 WHERE entry_id = $1")
        .bind(entry)
        .bind(values.to_json())
        .execute(transaction)
        .await?;
    Ok(())
}

/// Marks each entry of `entries` released, by the actor `by`, or, when `None`,
/// by the assessment platform, which releases none that is held back, unless it
/// was released before, notes the time at an examination that is closed, queues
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
    // Whoever releases a result of a closed examination has locked that.
    let released: Vec<EntryId> = sqlx::query_scalar(
        "WITH held AS (
             SELECT entry_id FROM entries WHERE entry_id = ANY($1) AND released_at IS NULL
               AND (held_at IS NULL OR $3::uuid IS NOT NULL)
             ORDER BY entry_id FOR UPDATE
         ), released AS (
             UPDATE entries AS entry
             SET released_at = now(), released_by = $2, released_by_id = $3
             FROM held WHERE entry.entry_id = held.entry_id
             RETURNING entry.entry_id, entry.examination_id
         ), noted AS (
             UPDATE examinations SET last_released_at = now()
             WHERE state = 'closed' AND examination_id IN (SELECT examination_id FROM released)
         )
         SELECT entry_id FROM released",
    )
    .bind(entries)
    .bind(by.map_or("assessment_platform", StaffActor::kind))
    .bind(by.map(StaffActor::uuid))
    .fetch_all(&mut *transaction)
    .await?;
    score_reports::queue(transaction, &released).await?;
    Ok(released)
}

/// Holds the results of each of `entries` back for `by`, who may give `reason`,
/// unless they are held back already, and returns whether any was not.
pub(crate) async fn update_held(
    transaction: &mut PgConnection,
    entries: &[EntryId],
    by: StaffActor,
    reason: Option<&str>,
) -> Result<bool, sqlx::Error> {
    let held = sqlx::query(
        "UPDATE entries SET held_at = now(), held_by = $2, held_by_id = $3, hold_reason = $4
         WHERE entry_id = ANY($1) AND held_at IS NULL",
    )
    .bind(entries)
    .bind(by.kind())
    .bind(by.uuid())
    .bind(reason)
    .execute(transaction)
    .await?;
    Ok(held.rows_affected() > 0)
}

/// The entries of `examination`, of the organisation `transaction` acts for,
/// that are completed and neither released nor held back, and not every result
/// of which is cancelled.
pub(crate) async fn list_unreleased(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<Vec<EntryId>, sqlx::Error> {
    sqlx::query_scalar(concat!(
        "SELECT entry_id FROM entries WHERE examination_id = $1 AND ",
        to_release!(),
        " ORDER BY entry_id"
    ))
    .bind(examination)
    .fetch_all(transaction)
    .await
}

/// Who released the results of `entry`, `None` while they are not released
/// or when the assessment platform released them.
pub(crate) async fn load_releaser(
    transaction: &mut PgConnection,
    entry: EntryId,
) -> Result<Option<StaffActor>, sqlx::Error> {
    sqlx::query_as(
        "SELECT released_by AS actor, released_by_id AS actor_id FROM entries
         WHERE entry_id = $1 AND released_by_id IS NOT NULL",
    )
    .bind(entry)
    .fetch_optional(transaction)
    .await
}

/// Gives the entry `entry`, of the organisation `transaction` acts for,
/// `room`, or none, and returns whether that changed it.
pub(crate) async fn update_room(
    transaction: &mut PgConnection,
    entry: EntryId,
    room: Option<&Room>,
) -> Result<bool, sqlx::Error> {
    let updated = sqlx::query(
        "UPDATE entries SET room = $2 WHERE entry_id = $1 AND room IS DISTINCT FROM $2",
    )
    .bind(entry)
    .bind(room.map(Room::as_str))
    .execute(transaction)
    .await?;
    Ok(updated.rows_affected() > 0)
}

/// Whether an entry has no attempt, nor one that is starting, in SQL: a change
/// of rooms leaves any other in its room, whose report tells of its attempt.
macro_rules! has_not_begun {
    () => {
        "(attempt_id IS NULL AND coalesce(starting_until <= now(), true))"
    };
}

/// Locks the first `count` entries of `examination`, of the organisation
/// `transaction` acts for, in `room`, or in none, that a change of rooms gives
/// another, in the order in which they were entered, and returns them: fewer
/// when there are not as many.
pub(crate) async fn lock_first_in_room(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    room: Option<&Room>,
    count: i64,
) -> Result<Vec<EntryId>, sqlx::Error> {
    sqlx::query_scalar(concat!(
        "SELECT entry_id FROM entries
         WHERE examination_id = $1 AND room IS NOT DISTINCT FROM $2 AND state <> 'withdrawn'
           AND ",
        has_not_begun!(),
        " ORDER BY entry_id LIMIT $3 FOR UPDATE"
    ))
    .bind(examination)
    .bind(room.map(Room::as_str))
    .bind(count)
    .fetch_all(transaction)
    .await
}

/// Gives each of `entries`, of the organisation `transaction` acts for, the
/// room beside it in `rooms`.
pub(crate) async fn update_rooms(
    transaction: &mut PgConnection,
    entries: &[EntryId],
    rooms: &[&str],
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE entries AS entry SET room = given.room
         FROM unnest($1::uuid[], $2::text[]) AS given (entry_id, room)
         WHERE entry.entry_id = given.entry_id",
    )
    .bind(entries)
    .bind(rooms)
    .execute(transaction)
    .await?;
    Ok(())
}

/// Gives every entry of `examination`, of the organisation `transaction` acts
/// for, that is in the first room of one of `names` the second. The rows are
/// locked in order of identifier, as [`update_state`] locks them.
pub(crate) async fn rename_rooms(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    names: &[(&Room, &Room)],
) -> Result<(), sqlx::Error> {
    let (from, to): (Vec<&str>, Vec<&str>) =
        (names.iter().map(|(from, to)| (from.as_str(), to.as_str()))).unzip();
    sqlx::query(
        "WITH held AS (
             SELECT entry.entry_id, renamed.new_name
             FROM entries AS entry
             JOIN unnest($2::text[], $3::text[]) AS renamed (name, new_name) ON entry.room = renamed.name
             WHERE entry.examination_id = $1
             ORDER BY entry.entry_id FOR UPDATE OF entry
         )
         UPDATE entries AS entry SET room = held.new_name
         FROM held WHERE entry.entry_id = held.entry_id",
    )
    .bind(examination)
    .bind(from)
    .bind(to)
    .execute(transaction)
    .await?;
    Ok(())
}

/// How many entries of `examination`, of the organisation `transaction` acts
/// for, are in `room`, or in none, without those withdrawn.
pub(crate) async fn count_in_room(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    room: Option<&Room>,
) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT count(*) FROM entries
         WHERE examination_id = $1 AND room IS NOT DISTINCT FROM $2 AND state <> 'withdrawn'",
    )
    .bind(examination)
    .bind(room.map(Room::as_str))
    .fetch_one(transaction)
    .await
}

/// The entries of `examination`, of the organisation `transaction` acts for,
/// that are not withdrawn, by the room each is in, or none; those of `rooms`
/// alone when given.
pub(crate) async fn count_by_room(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    rooms: Option<&[String]>,
) -> Result<BTreeMap<Option<String>, RoomEntries>, sqlx::Error> {
    #[derive(sqlx::FromRow)]
    struct Counted {
        room: Option<String>,
        #[sqlx(flatten)]
        entries: RoomEntries,
    }
    let mut statement = QueryBuilder::new(concat!(
        "SELECT room, count(*) AS entries, count(*) FILTER (WHERE ",
        has_not_begun!(),
        ") AS without_attempt
         FROM entries WHERE state <> 'withdrawn' AND examination_id = "
    ));
    statement.push_bind(examination);
    push_in_rooms(&mut statement, rooms);
    statement.push(" GROUP BY room");
    let counted: Vec<Counted> = statement.build_query_as().fetch_all(transaction).await?;
    Ok((counted.into_iter())
        .map(|Counted { room, entries }| (room, entries))
        .collect())
}
