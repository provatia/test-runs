//! Score reports (`specs/platform/score-reports`): a numbered report of
//! each final released result of an examination whose `score_reports`
//! holds, signed under the organisation's report key ([`keys`]), which its
//! candidate downloads and anyone looks up by its number.
//!
//! A change of what a report holds, or of whether one is issued, queues
//! its entry in `due_reports`, in the change's own transaction: a result's
//! completion, revision, or finalisation, which the follower of the
//! kernel's events applies, a release, a candidate's choice, a name or a
//! reference of a candidate record, a termination refused, a withdrawal or a reinstatement, and a
//! change of the examination's title or `score_reports`. The queue's
//! worker then checks each queued entry against its results in the kernel,
//! as work of the kind [`Kind::Reports`]: it issues the report of each
//! attempt that should have one and has none, and withdraws a report whose
//! values changed, issuing another under a new number, or that should not
//! be. A check repeated changes nothing. The module owns the tables
//! `score_reports` and `due_reports`.

pub mod document;
pub(crate) mod endpoints;
pub mod keys;

use std::collections::{BTreeMap, HashMap, HashSet, hash_map};

use provatia_kernel_client::{AttemptId, Client};
use provatia_service::sealing::SealingKeys;
use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::database::organization_transaction;
use crate::examinations::access_codes;
use crate::examinations::entries::{self, AdmittedAttempt, EntryState};
use crate::examinations::offered_test::tested;
use crate::examinations::{self, Examination};
use crate::id::{CandidateRecordId, EntryId, ExaminationId, OrganizationId};
use crate::kernel::{Kernel, TenantError};
use crate::organizations;
use crate::queue::{self, Kind};
use crate::results::candidate::{CandidateOutcome, outcomes_read};
use crate::results::{self, Standing};

/// The symbols of a report number: 80 bits.
pub const NUMBER_SYMBOLS: usize = 16;

/// The entries one check reads and writes at once.
const ENTRIES_AT_ONCE: usize = 100;

/// What an issued report holds besides its number and its time of issue
/// (`specs/platform/score-reports` "What a report holds"), with the
/// examination its statement names, as it is stored.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct Held {
    organization_name: String,
    examination: ExaminationId,
    examination_title: String,
    name: String,
    reference: String,
    entry_number: i32,
    #[serde(with = "time::serde::rfc3339")]
    completed_at: OffsetDateTime,
    outcomes: Vec<CandidateOutcome>,
}

/// The payload of a report's signed statement (`specs/platform/score-reports`
/// "Signed statement of a report"): what it holds but the organisation's
/// name and the candidate's reference.
#[derive(Debug, Serialize)]
struct Statement<'a> {
    number: &'a str,
    examination: ExaminationId,
    examination_title: &'a str,
    name: &'a str,
    entry_number: i32,
    #[serde(with = "time::serde::rfc3339")]
    completed_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    issued_at: OffsetDateTime,
    outcomes: &'a [CandidateOutcome],
}

/// Queues the check of the reports of each of `entries`, of the
/// organisation `transaction` acts for, that is of an examination whose
/// results are issued as reports, or that has an issued report.
///
/// # Errors
///
/// Returns the database's error.
pub async fn queue(transaction: &mut PgConnection, entries: &[EntryId]) -> Result<(), sqlx::Error> {
    if entries.is_empty() {
        return Ok(());
    }
    let entries: Vec<Uuid> = entries.iter().map(|entry| entry.uuid()).collect();
    let selected: Vec<Uuid> = sqlx::query_scalar(
        "SELECT entry.entry_id FROM entries AS entry
         JOIN examinations AS examination USING (organization_id, examination_id)
         WHERE entry.entry_id = ANY($1)
           AND (examination.score_reports
                OR EXISTS (SELECT FROM score_reports AS report
                           WHERE report.entry_id = entry.entry_id
                             AND report.withdrawn_at IS NULL))",
    )
    .bind(&entries)
    .fetch_all(&mut *transaction)
    .await?;
    insert_due(transaction, &selected).await
}

/// Queues the check of the reports of each entry of `examination` that is
/// released or has an issued report, as after a change of its title.
///
/// # Errors
///
/// Returns the database's error.
pub async fn queue_examination(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<(), sqlx::Error> {
    let selected: Vec<Uuid> = sqlx::query_scalar(
        "SELECT entry.entry_id FROM entries AS entry
         JOIN examinations AS examination USING (organization_id, examination_id)
         WHERE entry.examination_id = $1
           AND (examination.score_reports AND entry.released_at IS NOT NULL
                OR EXISTS (SELECT FROM score_reports AS report
                           WHERE report.entry_id = entry.entry_id
                             AND report.withdrawn_at IS NULL))",
    )
    .bind(examination.uuid())
    .fetch_all(&mut *transaction)
    .await?;
    insert_due(transaction, &selected).await
}

/// Queues the check of the reports of each entry of `records` that has an
/// issued report, as after a change of their names or references.
///
/// # Errors
///
/// Returns the database's error.
pub async fn queue_records(
    transaction: &mut PgConnection,
    records: &[CandidateRecordId],
) -> Result<(), sqlx::Error> {
    if records.is_empty() {
        return Ok(());
    }
    let records: Vec<Uuid> = records.iter().map(|record| record.uuid()).collect();
    let selected: Vec<Uuid> = sqlx::query_scalar(
        "SELECT DISTINCT report.entry_id FROM score_reports AS report
         JOIN entries AS entry USING (organization_id, entry_id)
         WHERE entry.candidate_record_id = ANY($1) AND report.withdrawn_at IS NULL",
    )
    .bind(&records)
    .fetch_all(&mut *transaction)
    .await?;
    insert_due(transaction, &selected).await
}

/// Queues each of `entries`, and the work of checking them, due now.
async fn insert_due(transaction: &mut PgConnection, entries: &[Uuid]) -> Result<(), sqlx::Error> {
    if entries.is_empty() {
        return Ok(());
    }
    // One more change of each entry queued already, so that a check that
    // read it before this change does not take it off the queue.
    sqlx::query(
        "INSERT INTO due_reports (organization_id, entry_id)
         SELECT provatia_current_organization(), entry FROM unnest($1::uuid[]) AS entry
         ORDER BY entry
         ON CONFLICT (organization_id, entry_id)
         DO UPDATE SET changes = due_reports.changes + 1",
    )
    .bind(entries)
    .execute(&mut *transaction)
    .await?;
    queue::insert(transaction, Kind::Reports, OffsetDateTime::now_utc()).await
}

/// When the first check of reports left to the organisation `transaction`
/// acts for is due: now, while an entry is queued.
///
/// # Errors
///
/// Returns the database's error.
pub async fn load_due(
    transaction: &mut PgConnection,
) -> Result<Option<OffsetDateTime>, sqlx::Error> {
    let queued: bool = sqlx::query_scalar("SELECT EXISTS (SELECT FROM due_reports)")
        .fetch_one(transaction)
        .await?;
    Ok(queued.then(OffsetDateTime::now_utc))
}

/// An entry queued for a check as the database holds it: the entry, its
/// changes, its examination, state, whether it is released, its number, and
/// its candidate's name and reference.
type QueuedRow = (Uuid, i32, Uuid, String, bool, Option<i32>, String, String);

/// An entry queued for a check, as read before the kernel is asked.
struct Queued {
    entry: EntryId,
    changes: i32,
    examination: ExaminationId,
    state: EntryState,
    released: bool,
    number: Option<i32>,
    name: String,
    reference: String,
}

/// Checks the reports of each entry queued of `organization` against its
/// results, `ENTRIES_AT_ONCE` at a time, and takes it off the queue unless
/// it changed meanwhile.
///
/// # Errors
///
/// Returns why a check failed: what it wrote by then stays written.
///
/// # Panics
///
/// Panics if the database holds a state of an entry this release does not
/// name, which its migrations' check refuses.
pub async fn settle_each(
    pool: &PgPool,
    kernel: &Kernel,
    sealing: &SealingKeys,
    organization: OrganizationId,
) -> Result<(), TenantError> {
    let mut client = None;
    loop {
        let mut transaction = organization_transaction(pool, organization).await?;
        // One more than is checked at once, which tells whether more are left.
        let mut rows: Vec<QueuedRow> = sqlx::query_as(
            "SELECT due.entry_id, due.changes, entry.examination_id, entry.state,
                        entry.released_at IS NOT NULL, entry.number, record.name, record.reference
                 FROM due_reports AS due
                 JOIN entries AS entry USING (organization_id, entry_id)
                 JOIN candidate_records AS record USING (organization_id, candidate_record_id)
                 ORDER BY due.entry_id LIMIT $1",
        )
        .bind(i64::try_from(ENTRIES_AT_ONCE + 1).expect("a count"))
        .fetch_all(&mut *transaction)
        .await?;
        if rows.is_empty() {
            return Ok(());
        }
        let more = rows.len() > ENTRIES_AT_ONCE;
        rows.truncate(ENTRIES_AT_ONCE);
        let queued: Vec<Queued> = rows
            .into_iter()
            .map(
                |(entry, changes, examination, state, released, number, name, reference)| Queued {
                    entry: EntryId::from(entry),
                    changes,
                    examination: ExaminationId::from(examination),
                    state: state.parse().expect("the database holds an entry's state"),
                    released,
                    number,
                    name,
                    reference,
                },
            )
            .collect();
        let read = read(&mut transaction, &queued).await?;
        transaction.commit().await?;
        let client = match &client {
            Some(client) => client,
            None => client.insert(kernel.client(pool, sealing, organization).await?),
        };
        let expected = expect(client, &queued, &read).await?;
        let mut transaction = organization_transaction(pool, organization).await?;
        let entries: Vec<EntryId> = queued.iter().map(|queued| queued.entry).collect();
        // Before the keys, and the keys before the reports, as an erasure
        // and a revocation of a key lock them.
        let left = entries::lock_existing(&mut transaction, &entries).await?;
        update(
            &mut transaction,
            (sealing, organization),
            &read.issued,
            (expected, &left),
        )
        .await?;
        let entries: Vec<Uuid> = entries.iter().map(|entry| entry.uuid()).collect();
        let changes: Vec<i32> = queued.iter().map(|queued| queued.changes).collect();
        sqlx::query(
            "DELETE FROM due_reports AS due USING unnest($1::uuid[], $2::int[]) AS read (entry, changes)
             WHERE due.entry_id = read.entry AND due.changes = read.changes",
        )
        .bind(&entries)
        .bind(&changes)
        .execute(&mut *transaction)
        .await?;
        transaction.commit().await?;
        if !more {
            return Ok(());
        }
    }
}

/// What a check reads of the entries it checks, in the database.
struct Read {
    organization_name: String,
    examinations: HashMap<ExaminationId, Examination>,
    attempts: HashMap<EntryId, Vec<AdmittedAttempt>>,
    /// The issued report of each attempt that has one: its number and what
    /// it holds.
    issued: BTreeMap<AttemptId, (String, Held)>,
}

/// Reads, in `transaction`, what checking `queued` needs of the database.
async fn read(transaction: &mut PgConnection, queued: &[Queued]) -> Result<Read, sqlx::Error> {
    let entries: Vec<EntryId> = queued.iter().map(|queued| queued.entry).collect();
    let uuids: Vec<Uuid> = entries.iter().map(|entry| entry.uuid()).collect();
    let mut examinations = HashMap::new();
    for queued in queued {
        if let hash_map::Entry::Vacant(vacant) = examinations.entry(queued.examination) {
            let found = examinations::load(transaction, queued.examination)
                .await?
                .expect("an entry's examination exists");
            vacant.insert(found);
        }
    }
    let attempts = entries::list_attempts_of_each(transaction, &entries).await?;
    let issued: Vec<(String, String, sqlx::types::Json<Held>)> = sqlx::query_as(
        "SELECT attempt_id, report_number, held FROM score_reports
         WHERE entry_id = ANY($1) AND withdrawn_at IS NULL",
    )
    .bind(&uuids)
    .fetch_all(&mut *transaction)
    .await?;
    Ok(Read {
        organization_name: organizations::load_name(transaction).await?,
        examinations,
        attempts,
        issued: issued
            .into_iter()
            .map(|(attempt, number, held)| (AttemptId::from(attempt), (number, held.0)))
            .collect(),
    })
}

/// What each attempt of the entries checked should have: a report holding
/// what is beside it, or none.
type Expected = BTreeMap<AttemptId, Option<(EntryId, Held)>>;

/// What each completed attempt of `queued` should have, from its results
/// in the kernel, which `client` asks, and what `read` holds; and none for
/// an attempt that has a report and is no longer completed, as none is.
async fn expect(client: &Client, queued: &[Queued], read: &Read) -> Result<Expected, TenantError> {
    let mut expected: Expected = read
        .issued
        .keys()
        .map(|attempt| (attempt.clone(), None))
        .collect();
    let mut by_examination: BTreeMap<ExaminationId, Vec<&Queued>> = BTreeMap::new();
    for entry in queued {
        by_examination
            .entry(entry.examination)
            .or_default()
            .push(entry);
    }
    for (examination, queued) in by_examination {
        let examination = &read.examinations[&examination];
        let reported: Vec<(&Queued, &AdmittedAttempt)> = queued
            .iter()
            .filter(|entry| entry.released && entry.state != EntryState::Withdrawn)
            .flat_map(|entry| {
                read.attempts
                    .get(&entry.entry)
                    .into_iter()
                    .flatten()
                    .filter(|attempt| {
                        attempt.completed && !attempt.cancelled() && !attempt.terminated
                    })
                    .map(move |attempt| (*entry, attempt))
            })
            .collect();
        if reported.is_empty() {
            continue;
        }
        let (test, version) = tested(examination);
        let described = client.describe_test_version(&test, version).await?;
        let mut results = results::read(
            client,
            examination,
            reported.iter().map(|(_, attempt)| *attempt),
        )
        .await?;
        for (entry, attempt) in reported {
            let Some(result) = results.remove(&attempt.id) else {
                continue;
            };
            let Some(entry_number) = entry.number else {
                continue;
            };
            if result.standing != Standing::Final {
                continue;
            }
            let mut held = Held {
                organization_name: read.organization_name.clone(),
                examination: examination.id,
                examination_title: examination.title.clone(),
                name: entry.name.clone(),
                reference: entry.reference.clone(),
                entry_number,
                completed_at: result.completed_at,
                outcomes: outcomes_read(&described, &result),
            };
            let issued = read.issued.get(&attempt.id).map(|(_, issued)| issued);
            // A report names the organisation as it was when it was issued:
            // renaming the organisation withdraws none.
            if let Some(issued) = issued {
                held.organization_name.clone_from(&issued.organization_name);
            }
            // A report is issued only where the examination issues them; one
            // issued before it stopped is withdrawn only once its values
            // change.
            let unchanged = issued == Some(&held);
            if !unchanged {
                held.organization_name.clone_from(&read.organization_name);
            }
            if examination.score_reports || unchanged {
                expected.insert(attempt.id.clone(), Some((entry.entry, held)));
            }
        }
    }
    Ok(expected)
}

/// Withdraws each report of `issued` that `expected` does not hold as it
/// is, and issues each report `expected` holds that is not issued, under
/// the key that signs the reports of `organization` now, of the entries
/// `left`, those not erased since they were read.
async fn update(
    transaction: &mut PgConnection,
    (sealing, organization): (&SealingKeys, OrganizationId),
    issued: &BTreeMap<AttemptId, (String, Held)>,
    (expected, left): (Expected, &HashSet<EntryId>),
) -> Result<(), TenantError> {
    let now = OffsetDateTime::now_utc();
    let mut withdrawn = Vec::new();
    let mut issuing = Vec::new();
    for (attempt, held) in expected {
        let current = issued.get(&attempt);
        if current.map(|(_, current)| current) == held.as_ref().map(|(_, held)| held) {
            continue;
        }
        withdrawn.extend(current.map(|(number, _)| number.clone()));
        issuing.extend(
            held.filter(|(entry, _)| left.contains(entry))
                .map(|(entry, held)| (attempt, entry, held)),
        );
    }
    let signing = if issuing.is_empty() {
        None
    } else {
        Some(keys::load_signing(transaction, sealing, organization, now).await?)
    };
    // A withdrawn report keeps its number and its times alone.
    sqlx::query(
        "WITH held AS (
             SELECT report_number FROM score_reports
             WHERE report_number = ANY($1) AND withdrawn_at IS NULL
             ORDER BY report_number FOR UPDATE
         )
         UPDATE score_reports AS report
         SET withdrawn_at = $2, held = NULL, statement = NULL, report_key_id = NULL
         FROM held WHERE report.report_number = held.report_number",
    )
    .bind(&withdrawn)
    .bind(now)
    .execute(&mut *transaction)
    .await?;
    let Some(signing) = signing else {
        return Ok(());
    };
    while !issuing.is_empty() {
        let mut numbers = Vec::with_capacity(issuing.len());
        let mut entries = Vec::with_capacity(issuing.len());
        let mut attempts = Vec::with_capacity(issuing.len());
        let mut helds = Vec::with_capacity(issuing.len());
        let mut statements = Vec::with_capacity(issuing.len());
        for (attempt, entry, held) in &issuing {
            let number = access_codes::draw(NUMBER_SYMBOLS);
            let statement = Statement {
                number: &number,
                examination: held.examination,
                examination_title: &held.examination_title,
                name: &held.name,
                entry_number: held.entry_number,
                completed_at: held.completed_at,
                issued_at: now,
                outcomes: &held.outcomes,
            };
            let payload = serde_json::to_vec(&statement).expect("a statement serialises");
            statements.push(signing.sign(&payload));
            numbers.push(number);
            entries.push(entry.uuid());
            attempts.push(attempt.as_str().to_owned());
            helds.push(serde_json::to_value(held).expect("what a report holds serialises"));
        }
        // A number drawn twice in the installation, one in 2^80 draws, is
        // drawn again with its statement.
        let inserted: Vec<String> = sqlx::query_scalar(
            "INSERT INTO score_reports
               (organization_id, report_number, entry_id, attempt_id, held, statement,
                report_key_id, issued_at)
             SELECT provatia_current_organization(), number, entry, attempt, held, statement, $6, $7
             FROM unnest($1::text[], $2::uuid[], $3::text[], $4::jsonb[], $5::text[])
                  AS given (number, entry, attempt, held, statement)
             ON CONFLICT (report_number) DO NOTHING
             RETURNING attempt_id",
        )
        .bind(&numbers)
        .bind(&entries)
        .bind(&attempts)
        .bind(&helds)
        .bind(&statements)
        .bind(signing.id)
        .bind(now)
        .fetch_all(&mut *transaction)
        .await?;
        issuing.retain(|(attempt, _, _)| !inserted.iter().any(|done| done == attempt.as_str()));
    }
    Ok(())
}
