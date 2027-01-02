//! Candidate records: a candidate's name and reference, the candidate
//! identifier of their attempts in the kernel, which is random so that the
//! kernel holds no part of either, the PNP document their attempts start
//! with, and, where the organisation holds them, their photo.

pub(crate) mod endpoints;
pub mod erasures;
pub(crate) mod export;
pub mod groups;
pub(crate) mod import;
pub mod photos;

use std::collections::{HashMap, HashSet};
use std::slice;
use std::str::FromStr;

use provatia_api::PageRequest;
use provatia_kernel_client::CandidateId;
use provatia_qti::DocumentError;
use provatia_qti::pnp::{AdditionalTime, AdditionalTimeError, PnpDocument};
use sqlx::{PgConnection, Postgres, QueryBuilder};
use thiserror::Error;
use time::OffsetDateTime;

use crate::api;
use crate::id::{CandidateRecordId, EntryId, GroupId, OrganizationId, StaffMemberId};
use crate::text::{CellError, cell, plain};

/// The characters a candidate's name holds at most.
const MAX_NAME_CHARACTERS: usize = 200;
/// The characters a candidate's reference holds at most.
const MAX_REFERENCE_CHARACTERS: usize = 100;
/// The random bytes of a candidate identifier: 128 bits.
const CANDIDATE_BYTES: usize = 16;
/// The bytes of UTF-8 a PNP document holds at most, the kernel's bound
/// (`specs/kernel/accommodations` "PNP document for an attempt").
pub(crate) const MAX_PNP_DOCUMENT_BYTES: usize = 65_536;

/// A candidate's name: 1 to 200 characters, none a control character,
/// which an exported file writes in a cell, so not starting as a formula.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CandidateName(String);

impl CandidateName {
    /// The name's text.
    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

impl FromStr for CandidateName {
    type Err = CellError;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        cell(name, MAX_NAME_CHARACTERS).map(Self)
    }
}

/// A candidate's reference, such as a registration number, as [`plain`] text:
/// 1 to 100 characters, none a control character, unique within its
/// organisation, which an exported file writes in a cell, so not starting as a
/// formula.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CandidateReference(String);

impl CandidateReference {
    /// The reference's text.
    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

impl FromStr for CandidateReference {
    type Err = CellError;

    fn from_str(reference: &str) -> Result<Self, Self::Err> {
        cell(&plain(reference), MAX_REFERENCE_CHARACTERS).map(Self)
    }
}

/// A PNP document in the QTI 3 profile of AccessForAll PNP 3.0, of at most
/// [`MAX_PNP_DOCUMENT_BYTES`], as its text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PnpDocumentText(String);

impl PnpDocumentText {
    /// `text`, once it reads as a PNP document; the bound on its length is
    /// checked where it is received.
    ///
    /// # Errors
    ///
    /// Returns each violation of the profile, with its place, and refuses
    /// additional testing time that adds none, with which the kernel
    /// starts no attempt.
    pub(crate) fn read(text: String) -> Result<Self, PnpDocumentError> {
        AdditionalTime::declared(&PnpDocument::read(&text)?)?;
        Ok(Self(text))
    }

    /// The document's text.
    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

/// Why a text is no PNP document an attempt can start with.
#[derive(Debug, Error)]
pub(crate) enum PnpDocumentError {
    /// It violates the profile.
    #[error(transparent)]
    Profile(#[from] DocumentError),
    /// The additional testing time it declares adds none.
    #[error(transparent)]
    AdditionalTime(#[from] AdditionalTimeError),
}

/// A candidate record, without its PNP document, which
/// [`load_pnp_documents`] reads where it is needed.
#[derive(Debug, sqlx::FromRow)]
pub struct CandidateRecord {
    /// Its identifier.
    #[sqlx(rename = "candidate_record_id")]
    pub id: CandidateRecordId,
    /// The candidate's name.
    pub(crate) name: String,
    /// The candidate's reference.
    pub(crate) reference: String,
    /// The candidate identifier of the candidate's attempts in the kernel.
    #[sqlx(try_from = "String")]
    pub(crate) candidate: CandidateId,
    pub(crate) created_at: OffsetDateTime,
}

/// The columns of a [`CandidateRecord`].
macro_rules! candidate_record_columns {
    () => {
        "candidate_record_id, name, reference, candidate, created_at"
    };
}

/// A candidate record to create.
#[derive(Debug, Clone, Copy)]
pub struct NewCandidateRecord<'a> {
    /// The candidate's name.
    pub name: &'a CandidateName,
    /// The candidate's reference.
    pub reference: &'a CandidateReference,
    /// The PNP document each attempt of the candidate starts with, if any.
    pub pnp_document: Option<&'a PnpDocumentText>,
}

/// Creates the candidate record `record` in the organisation `transaction`
/// acts for, with a random candidate identifier.
///
/// # Errors
///
/// Refuses a reference another candidate record of the organisation has,
/// and returns the database's error.
///
/// # Panics
///
/// Panics if the operating system cannot supply random bytes.
pub async fn insert(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    record: &NewCandidateRecord<'_>,
) -> Result<CandidateRecord, StorageError> {
    let mut created = insert_each(transaction, organization, slice::from_ref(record)).await?;
    created.pop().ok_or_else(|| sqlx::Error::RowNotFound.into())
}

/// Creates each candidate record of `records` in the organisation
/// `transaction` acts for, as [`insert`] creates one, in order of
/// reference, so that of two transactions that create the same references
/// one waits for the other and neither holds what the other waits for.
///
/// # Errors
///
/// As [`insert`], creating none.
///
/// # Panics
///
/// As [`insert`].
pub(crate) async fn insert_each(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    records: &[NewCandidateRecord<'_>],
) -> Result<Vec<CandidateRecord>, StorageError> {
    let ids: Vec<CandidateRecordId> = records
        .iter()
        .map(|_| CandidateRecordId::generate())
        .collect();
    let names: Vec<&str> = records.iter().map(|record| record.name.as_str()).collect();
    let references: Vec<&str> = records
        .iter()
        .map(|record| record.reference.as_str())
        .collect();
    let identifiers: Vec<String> = records.iter().map(|_| random_candidate()).collect();
    let pnp_documents: Vec<Option<&str>> = records
        .iter()
        .map(|record| record.pnp_document.map(PnpDocumentText::as_str))
        .collect();
    Ok(sqlx::query_as(concat!(
        "INSERT INTO candidate_records
           (organization_id, candidate_record_id, name, reference, candidate, pnp_document)
         SELECT $1, * FROM unnest($2::uuid[], $3::text[], $4::text[], $5::text[], $6::text[])
           AS given (record, name, reference, candidate, pnp_document)
         ORDER BY given.reference
         RETURNING ",
        candidate_record_columns!()
    ))
    .bind(organization)
    .bind(&ids)
    .bind(&names)
    .bind(&references)
    .bind(&identifiers)
    .bind(&pnp_documents)
    .fetch_all(transaction)
    .await?)
}

/// The candidate record `record`, of the organisation `transaction` acts
/// for, if it has one.
pub(crate) async fn load(
    transaction: &mut PgConnection,
    record: CandidateRecordId,
) -> Result<Option<CandidateRecord>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT ",
        candidate_record_columns!(),
        " FROM candidate_records WHERE candidate_record_id = $1"
    ))
    .bind(record)
    .fetch_optional(transaction)
    .await
}

/// Locks `record`, of the organisation `transaction` acts for, until the
/// transaction ends against a change and a deletion, so that a change read
/// before it is made is not overtaken by another.
pub(crate) async fn lock(
    transaction: &mut PgConnection,
    record: CandidateRecordId,
) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT FROM candidate_records WHERE candidate_record_id = $1 FOR NO KEY UPDATE")
        .bind(record)
        .execute(transaction)
        .await?;
    Ok(())
}

/// The candidate records of the organisation `transaction` acts for with
/// one of `references`, locked until the transaction ends against a change
/// and a deletion, and not against a new membership or entry, which refers
/// to a record and leaves it as it is.
pub(crate) async fn lock_by_references(
    transaction: &mut PgConnection,
    references: &[&str],
) -> Result<Vec<CandidateRecord>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT ",
        candidate_record_columns!(),
        " FROM candidate_records WHERE reference = ANY($1)
         ORDER BY candidate_record_id FOR NO KEY UPDATE"
    ))
    .bind(references)
    .fetch_all(transaction)
    .await
}

/// Gives each candidate record of `names`, of the organisation
/// `transaction` acts for, the name beside it.
pub(crate) async fn update_names(
    transaction: &mut PgConnection,
    names: &[(CandidateRecordId, &CandidateName)],
) -> Result<(), sqlx::Error> {
    let records: Vec<CandidateRecordId> = names.iter().map(|(record, _)| *record).collect();
    let names: Vec<&str> = names.iter().map(|(_, name)| name.as_str()).collect();
    sqlx::query(
        "UPDATE candidate_records SET name = given.name
         FROM unnest($1::uuid[], $2::text[]) AS given (record, name)
         WHERE candidate_record_id = given.record",
    )
    .bind(&records)
    .bind(&names)
    .execute(transaction)
    .await?;
    Ok(())
}

/// Gives the candidate record `record`, of the organisation `transaction`
/// acts for, `name` and `reference`, each where given, and returns whether
/// that changed it.
///
/// # Errors
///
/// Refuses a reference another candidate record of the organisation has,
/// and returns the database's error.
pub(crate) async fn update_name_and_reference(
    transaction: &mut PgConnection,
    record: CandidateRecordId,
    name: Option<&CandidateName>,
    reference: Option<&CandidateReference>,
) -> Result<bool, StorageError> {
    if name.is_none() && reference.is_none() {
        return Ok(false);
    }
    let updated = sqlx::query(
        "UPDATE candidate_records
         SET name = coalesce($2, name), reference = coalesce($3, reference)
         WHERE candidate_record_id = $1
           AND (name, reference) IS DISTINCT FROM (coalesce($2, name), coalesce($3, reference))",
    )
    .bind(record)
    .bind(name.map(CandidateName::as_str))
    .bind(reference.map(CandidateReference::as_str))
    .execute(transaction)
    .await?;
    Ok(updated.rows_affected() > 0)
}

/// The PNP document of each candidate record of `records`, of the
/// organisation `transaction` acts for, that holds one.
pub(crate) async fn load_pnp_documents(
    transaction: &mut PgConnection,
    records: &[CandidateRecordId],
) -> Result<HashMap<CandidateRecordId, String>, sqlx::Error> {
    let rows: Vec<(CandidateRecordId, String)> = sqlx::query_as(
        "SELECT candidate_record_id, pnp_document FROM candidate_records
         WHERE candidate_record_id = ANY($1) AND pnp_document IS NOT NULL",
    )
    .bind(records)
    .fetch_all(transaction)
    .await?;
    Ok(rows.into_iter().collect())
}

/// Those of `records`, of the organisation `transaction` acts for, that hold
/// a PNP document, which is not read.
pub(crate) async fn list_with_pnp_document(
    transaction: &mut PgConnection,
    records: &[CandidateRecordId],
) -> Result<HashSet<CandidateRecordId>, sqlx::Error> {
    let held: Vec<_> = sqlx::query_scalar(
        "SELECT candidate_record_id FROM candidate_records
         WHERE candidate_record_id = ANY($1) AND pnp_document IS NOT NULL",
    )
    .bind(records)
    .fetch_all(transaction)
    .await?;
    Ok(held.into_iter().collect())
}

/// The candidate record `record`, of the organisation `transaction` acts
/// for, with its PNP document, if it has one.
///
/// # Errors
///
/// Returns the database's error, or a stored document that does not read.
pub(crate) async fn load_with_document(
    transaction: &mut PgConnection,
    record: CandidateRecordId,
) -> Result<Option<(CandidateRecord, Option<PnpDocument>)>, sqlx::Error> {
    #[derive(sqlx::FromRow)]
    struct WithDocument {
        #[sqlx(flatten)]
        record: CandidateRecord,
        pnp_document: Option<String>,
    }
    let held: Option<WithDocument> = sqlx::query_as(concat!(
        "SELECT ",
        candidate_record_columns!(),
        ", pnp_document FROM candidate_records WHERE candidate_record_id = $1"
    ))
    .bind(record)
    .fetch_optional(transaction)
    .await?;
    held.map(|held| {
        let document = held
            .pnp_document
            .map(|document| PnpDocument::read(&document))
            .transpose()
            .map_err(|error| sqlx::Error::Decode(Box::new(error)))?;
        Ok((held.record, document))
    })
    .transpose()
}

/// Gives the candidate record `record`, of the organisation `transaction`
/// acts for, `pnp_document`, or none, and returns whether that changed it:
/// not when the record does not exist or is as given.
pub(crate) async fn update_pnp_document(
    transaction: &mut PgConnection,
    record: CandidateRecordId,
    pnp_document: Option<&PnpDocumentText>,
) -> Result<bool, sqlx::Error> {
    let updated = sqlx::query(
        "UPDATE candidate_records SET pnp_document = $2
         WHERE candidate_record_id = $1 AND pnp_document IS DISTINCT FROM $2",
    )
    .bind(record)
    .bind(pnp_document.map(PnpDocumentText::as_str))
    .execute(transaction)
    .await?;
    Ok(updated.rows_affected() > 0)
}

/// Those of `records` that the organisation `transaction` acts for holds,
/// each locked against its erasure until the transaction ends, in the order of
/// their identifiers.
pub(crate) async fn lock_held(
    transaction: &mut PgConnection,
    records: &[CandidateRecordId],
) -> Result<HashSet<CandidateRecordId>, sqlx::Error> {
    let held: Vec<_> = sqlx::query_scalar(
        "SELECT candidate_record_id FROM candidate_records
         WHERE candidate_record_id = ANY($1) ORDER BY candidate_record_id FOR KEY SHARE",
    )
    .bind(records)
    .fetch_all(transaction)
    .await?;
    Ok(held.into_iter().collect())
}

/// Deletes the candidate record `record`, of the organisation `transaction`
/// acts for, with its group memberships, its entries, and all they hold,
/// and returns its candidate identifier, if it exists.
pub(crate) async fn delete(
    transaction: &mut PgConnection,
    record: CandidateRecordId,
) -> Result<Option<CandidateId>, sqlx::Error> {
    let candidate: Option<String> = sqlx::query_scalar(
        "DELETE FROM candidate_records WHERE candidate_record_id = $1 RETURNING candidate",
    )
    .bind(record)
    .fetch_optional(transaction)
    .await?;
    Ok(candidate.map(CandidateId::from))
}

/// The candidate records of `entries`, of the organisation `transaction` acts
/// for, each locked until the transaction ends: an entry or a membership that
/// another transaction adds is stored before, and seen by [`delete_left`], or
/// refused once its record is gone.
pub(crate) async fn lock_entered(
    transaction: &mut PgConnection,
    entries: &[EntryId],
) -> Result<Vec<CandidateRecordId>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT candidate_record_id FROM candidate_records
         WHERE candidate_record_id IN (SELECT candidate_record_id FROM entries
                                       WHERE entry_id = ANY($1))
         ORDER BY candidate_record_id FOR UPDATE",
    )
    .bind(entries)
    .fetch_all(transaction)
    .await
}

/// Deletes, as [`delete`] does, those of `records`, which `transaction` has
/// locked, that have no entry but in deleted examinations and belong to no
/// group, and returns each with its candidate identifier.
pub(crate) async fn delete_left(
    transaction: &mut PgConnection,
    records: &[CandidateRecordId],
) -> Result<Vec<(CandidateRecordId, CandidateId)>, sqlx::Error> {
    let deleted: Vec<(CandidateRecordId, String)> = sqlx::query_as(
        "DELETE FROM candidate_records AS record
         WHERE candidate_record_id = ANY($1)
             AND NOT EXISTS (SELECT FROM entries JOIN examinations USING (examination_id)
                             WHERE candidate_record_id = record.candidate_record_id)
             AND NOT EXISTS (SELECT FROM group_members
                             WHERE candidate_record_id = record.candidate_record_id)
         RETURNING candidate_record_id, candidate",
    )
    .bind(records)
    .fetch_all(transaction)
    .await?;
    Ok(deleted
        .into_iter()
        .map(|(record, candidate)| (record, CandidateId::from(candidate)))
        .collect())
}

/// Which candidate records a list holds.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct CandidateQuery<'a> {
    /// Only these candidate records, if given.
    pub(crate) records: Option<&'a [CandidateRecordId]>,
    /// Only the members of this group, if given.
    pub(crate) group: Option<GroupId>,
    /// Only the candidate record with this reference, if given.
    pub(crate) reference: Option<&'a str>,
    /// Only the candidate records whose name or reference starts with this
    /// text, compared without regard to case, if given.
    pub(crate) starting: Option<&'a str>,
    /// With `true`, only the candidate records that lack a photo, as
    /// [`photos::push_lacking`] says; with `false`, only the others.
    pub(crate) lacks_photo: Option<bool>,
    /// Only the candidate records this staff member reads within their
    /// assignments, if given (`specs/platform/assignments` "Lists within the
    /// assignments").
    pub(crate) within_assignments_of: Option<StaffMemberId>,
    /// The page, or every record when `None`.
    pub(crate) page: Option<PageRequest>,
}

impl<'a> CandidateQuery<'a> {
    pub(crate) fn of(records: &'a [CandidateRecordId]) -> Self {
        Self {
            records: Some(records),
            ..Self::default()
        }
    }
}

/// The candidate records of the organisation `transaction` acts for that
/// `query` asks for, in order of identifier; with a page, one more than the
/// page holds when another follows. The statement holds the conditions given
/// alone, so that its plan is one for them.
pub(crate) async fn list(
    transaction: &mut PgConnection,
    query: &CandidateQuery<'_>,
) -> Result<Vec<CandidateRecord>, sqlx::Error> {
    let mut statement =
        QueryBuilder::new(concat!("SELECT ", candidate_record_columns!(), " FROM "));
    if let Some(staff_member) = query.within_assignments_of {
        statement.push("(");
        push_within_assignments(&mut statement, query, staff_member);
        statement.push(") AS visible");
    } else if let Some(group) = query.group {
        // The members are read in the order of the list, which their key has.
        statement
            .push(
                "candidate_records AS record
                 JOIN group_members AS member USING (organization_id, candidate_record_id)
                 WHERE member.group_id = ",
            )
            .push_bind(group);
        push_conditions(&mut statement, query, OF_RECORD);
    } else {
        statement.push("candidate_records AS record WHERE true");
        push_conditions(&mut statement, query, OF_RECORD);
    }
    statement.push(" ORDER BY candidate_record_id");
    push_limit(&mut statement, query);
    statement.build_query_as().fetch_all(transaction).await
}

/// The candidate records of `query` that the staff member `staff_member`
/// reads within their assignments, each stream read in order through an
/// index up to a page: the records every staff member reads, and those of
/// the entries of each assignment, to a room or to the whole examination,
/// each record then looked up by its key, so that no record of another room
/// is read.
fn push_within_assignments(
    statement: &mut QueryBuilder<Postgres>,
    query: &CandidateQuery<'_>,
    staff_member: StaffMemberId,
) {
    statement.push(concat!(
        "(SELECT ",
        candidate_record_columns!(),
        " FROM candidate_records AS record WHERE NOT record.bound"
    ));
    push_conditions(statement, query, OF_RECORD);
    statement.push(" ORDER BY record.candidate_record_id");
    push_limit(statement, query);
    statement.push(")");
    // Each in the order of the index it reads: the entries of a room, and
    // those of an examination. The examination is named as a range, which
    // a planner does not take as one value, so that only those indexes give
    // the order, and none of the records of every examination is read.
    for (assignment, entries, order) in [
        (
            "assignment.room <> ''",
            "entry.room = assignment.room",
            " ORDER BY entry.examination_id, entry.room, entry.candidate_record_id",
        ),
        // The records of an examination without rooms are among the first. A
        // condition on the entries that names none of them is asked before
        // one is read, whatever the plan.
        (
            "assignment.room = ''",
            "(SELECT has_rooms FROM examinations
              WHERE examination_id = assignment.examination_id)",
            " ORDER BY entry.examination_id, entry.candidate_record_id",
        ),
    ] {
        statement
            .push(
                " UNION (SELECT record.* FROM staff_assignments AS assignment
                 CROSS JOIN LATERAL (
                     SELECT entry.candidate_record_id FROM entries AS entry
                     WHERE entry.examination_id >= assignment.examination_id
                       AND entry.examination_id <= assignment.examination_id AND ",
            )
            .push(entries);
        push_conditions(statement, query, "entry.candidate_record_id");
        statement.push(order);
        push_limit(statement, query);
        // The limit keeps each record looked up by its key.
        statement
            .push(concat!(
                ") AS covered CROSS JOIN LATERAL (SELECT ",
                candidate_record_columns!(),
                " FROM candidate_records
                  WHERE candidate_record_id = covered.candidate_record_id LIMIT 1) AS record
                 WHERE assignment.staff_member_id = "
            ))
            .push_bind(staff_member)
            .push(" AND ")
            .push(assignment)
            .push(")");
    }
}

/// The column of the candidate record itself, whose table is named
/// `record`.
const OF_RECORD: &str = "record.candidate_record_id";

/// The conditions of `query`, but for its page's length, on the candidate
/// record that `column` names, each after `AND`.
fn push_conditions(
    statement: &mut QueryBuilder<Postgres>,
    query: &CandidateQuery<'_>,
    column: &'static str,
) {
    if let Some(records) = query.records {
        statement
            .push(" AND ")
            .push(column)
            .push(" = ANY(")
            .push_bind(records)
            .push(")");
    }
    if let (Some(group), Some(_)) = (query.group, query.within_assignments_of) {
        statement
            .push(" AND ")
            .push(column)
            .push(
                " IN (SELECT candidate_record_id FROM group_members
                 WHERE group_id = ",
            )
            .push_bind(group)
            .push(")");
    }
    if let Some(reference) = query.reference {
        push_of_reference(statement, column, reference);
    }
    if let Some(starting) = query.starting {
        if column != OF_RECORD {
            statement
                .push(
                    " AND EXISTS (SELECT FROM candidate_records AS record
                     WHERE record.candidate_record_id = ",
                )
                .push(column);
        }
        push_starting(statement, starting);
        if column != OF_RECORD {
            statement.push(")");
        }
    }
    if let Some(lacking) = query.lacks_photo {
        photos::push_lacking(statement, column, lacking);
    }
    if let Some(after) = query.page.and_then(PageRequest::after) {
        statement
            .push(" AND ")
            .push(column)
            .push(" > ")
            .push_bind(after);
    }
}

/// The condition, after `AND`, that the name or the reference of the
/// candidate record of the table named `record` starts with `starting`,
/// compared without regard to case, through the index of each.
pub(crate) fn push_starting(statement: &mut QueryBuilder<Postgres>, starting: &str) {
    let reference = plain(starting);
    let columns = [
        ("record.name_searched", starting),
        ("record.reference_searched", reference.as_str()),
    ];
    api::push_starting(statement, columns);
}

/// The condition, after `AND`, that `column` names the one candidate record
/// with `reference`.
pub(crate) fn push_of_reference(
    statement: &mut QueryBuilder<Postgres>,
    column: &'static str,
    reference: &str,
) {
    statement
        .push(" AND ")
        .push(column)
        .push(" = (SELECT candidate_record_id FROM candidate_records WHERE reference = ")
        .push_bind(reference.to_owned())
        .push(")");
}

/// The limit of a page of `query`, if it asks for one.
fn push_limit(statement: &mut QueryBuilder<Postgres>, query: &CandidateQuery<'_>) {
    if let Some(page) = query.page {
        statement.push(" LIMIT ").push_bind(page.rows_to_fetch());
    }
}

/// A candidate record that cannot be created or changed.
#[derive(Debug, Error)]
pub enum StorageError {
    /// Another candidate record of the organisation has the reference.
    #[error("another candidate record of the organisation has the reference")]
    ReferenceInUse,
    /// The database failed.
    #[error("the candidate record cannot be stored")]
    Database(#[source] sqlx::Error),
}

impl From<sqlx::Error> for StorageError {
    fn from(error: sqlx::Error) -> Self {
        match &error {
            sqlx::Error::Database(database)
                if database.constraint() == Some("candidate_records_reference") =>
            {
                StorageError::ReferenceInUse
            }
            _ => StorageError::Database(error),
        }
    }
}

/// A candidate identifier: [`CANDIDATE_BYTES`] random bytes in hexadecimal
/// digits.
fn random_candidate() -> String {
    let mut random = [0; CANDIDATE_BYTES];
    getrandom::fill(&mut random).expect("the operating system supplies random bytes");
    format!("{:032x}", u128::from_be_bytes(random))
}

#[cfg(test)]
mod tests {
    use provatia_api::text::TextError;

    use super::*;

    /// The refusal of text longer than `max_characters`, or of none.
    fn length(max_characters: usize) -> CellError {
        TextError::Length { max_characters }.into()
    }

    #[test]
    fn a_name_and_a_reference_have_1_character_to_their_bound() {
        assert!("Budi Santoso".parse::<CandidateName>().is_ok());
        assert!("é".repeat(200).parse::<CandidateName>().is_ok());
        assert_eq!("é".repeat(201).parse::<CandidateName>(), Err(length(200)));
        assert!("2027-0042".parse::<CandidateReference>().is_ok());
        assert_eq!("".parse::<CandidateReference>(), Err(length(100)));
    }
}
