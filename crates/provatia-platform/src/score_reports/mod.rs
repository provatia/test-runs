//! Score reports (`specs/platform/score-reports`): a numbered report of
//! each final released result of an examination whose `score_reports`
//! holds, signed under the organisation's report key ([`keys`]), which its
//! candidate and staff download and anyone looks up by its number.
//!
//! A change of what a report holds, or of whether one is issued, queues its
//! entry in `due_reports`, in the change's own transaction (`docs/platform.md`,
//! "Queued work", which lists them). The queue's worker then checks each queued
//! entry against its results in the kernel, as work of the kind
//! [`Kind::Reports`]: it issues the report of each attempt that should have one
//! and has none, and withdraws a report whose values changed, issuing another
//! under a new number, or that should not be. A check repeated changes nothing.
//! The module owns the tables `score_reports` and `due_reports`.

pub mod document;
pub(crate) mod downloads;
pub(crate) mod endpoints;
pub mod keys;

use std::collections::{HashMap, HashSet, hash_map};
use std::time::Duration;

use provatia_kernel_client::AttemptId;
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use sqlx::types::Json;
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use self::keys::ReportKey;
use crate::cohort_scoring::{self, Compared};
use crate::database::read_time;
use crate::examinations::access_codes;
use crate::examinations::entries::{self, AdmittedAttempt};
use crate::examinations::{self, Examination, HeldBack};
use crate::id::{CandidateRecordId, EntryId, ExaminationId, OrganizationId};
use crate::kernel::{Tenant, TenantError};
use crate::organizations;
use crate::queue::{self, Kind};
use crate::results::candidate::{CandidateOutcome, outcomes_read};
use crate::results::{self, Rules, Standing};

/// The symbols of a report number: 80 bits.
pub(crate) const NUMBER_SYMBOLS: usize = 16;

/// The entries one check reads and writes at once.
const ENTRIES_AT_ONCE: i64 = 100;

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

impl Held {
    /// Whether it holds what `now` does, but for the organisation's name and
    /// how many candidates a score compares: a report keeps those it was issued
    /// with, and another of either withdraws none.
    fn stands(&self, now: &Self) -> bool {
        let mut now = now.clone();
        now.organization_name.clone_from(&self.organization_name);
        for (outcome, held) in now.outcomes.iter_mut().zip(&self.outcomes) {
            outcome.compared_with = held.compared_with;
        }
        *self == now
    }
}

/// The report that an issued one took the place of: the last that was withdrawn
/// of the same attempt.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[schema(as = ReplacedReport)]
pub(crate) struct Replaced {
    /// Its number.
    pub(crate) number: String,
    /// When it was withdrawn.
    #[serde(with = "time::serde::rfc3339")]
    pub(crate) withdrawn_at: OffsetDateTime,
}

impl Replaced {
    /// It of `number` and `withdrawn_at`, columns that [`replaced`] names,
    /// NULL where a report replaces none.
    fn of(number: Option<String>, withdrawn_at: Option<OffsetDateTime>) -> Option<Self> {
        (number.zip(withdrawn_at)).map(|(number, withdrawn_at)| Self {
            number,
            withdrawn_at,
        })
    }
}

/// Joins to `report`, a row of `score_reports`, the one it took the place of
/// ([`Replaced`]), as `replaced.number` and `replaced.withdrawn_at`.
macro_rules! replaced {
    () => {
        " LEFT JOIN LATERAL (
              SELECT earlier.report_number AS number, earlier.withdrawn_at
              FROM score_reports AS earlier
              WHERE earlier.entry_id = report.entry_id AND earlier.attempt_id = report.attempt_id
                AND earlier.withdrawn_at <= report.issued_at
              ORDER BY earlier.withdrawn_at DESC, earlier.issued_at DESC LIMIT 1
          ) AS replaced ON true "
    };
}
use replaced;

/// The payload of a report's signed statement (`specs/platform/score-reports`
/// "Signed statement of a report"): what it holds but the candidate's
/// reference, and the organisation by its identifier, under which its keys and
/// its name are published.
#[derive(Debug, Serialize)]
struct Statement<'a> {
    organization: OrganizationId,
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

/// Queues the check of the reports of each entry that `$which` selects by the
/// identifiers `$1` and that may have one: released, in an examination whose
/// results are issued as reports, or with an issued report. An entry queued
/// already has one more change, so that a check that read it before this one
/// does not take it off the queue.
macro_rules! queueing {
    ($which:literal) => {
        concat!(
            "INSERT INTO due_reports (organization_id, entry_id)
             SELECT entry.organization_id, entry.entry_id FROM entries AS entry
             JOIN examinations AS examination USING (organization_id, examination_id)
             WHERE ",
            $which,
            " AND ((examination.score_reports AND entry.released_at IS NOT NULL)
                   OR EXISTS (SELECT FROM score_reports AS report
                              WHERE report.entry_id = entry.entry_id
                                AND report.withdrawn_at IS NULL))
             ORDER BY entry.entry_id
             ON CONFLICT (organization_id, entry_id)
             DO UPDATE SET changes = due_reports.changes + 1"
        )
    };
}

/// Queues the check of the reports of each of `entries`, of the organisation
/// `transaction` acts for, whose release, state, or results changed.
///
/// # Errors
///
/// Returns the database's error.
pub async fn queue(transaction: &mut PgConnection, entries: &[EntryId]) -> Result<(), sqlx::Error> {
    let entries: Vec<Uuid> = entries.iter().map(|entry| entry.uuid()).collect();
    insert_due(transaction, queueing!("entry.entry_id = ANY($1)"), &entries).await
}

/// Queues the check of the reports of each entry of `examination`, whose title
/// or `score_reports` changed.
///
/// # Errors
///
/// Returns the database's error.
pub async fn queue_examination(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<(), sqlx::Error> {
    let of_examination = queueing!("entry.examination_id = ANY($1)");
    insert_due(transaction, of_examination, &[examination.uuid()]).await
}

/// Queues the check of the reports of each entry of `examination` with a
/// result that its candidate neither kept nor cancelled, which the close
/// keeps.
///
/// # Errors
///
/// Returns the database's error.
pub async fn queue_kept_at_close(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<(), sqlx::Error> {
    let not_chosen = queueing!(
        "entry.examination_id = ANY($1) AND examination.candidates_may_cancel
         AND EXISTS (SELECT FROM entry_attempts AS attempt
                     WHERE attempt.entry_id = entry.entry_id
                       AND attempt.completed_at IS NOT NULL AND attempt.chosen IS NULL)"
    );
    insert_due(transaction, not_chosen, &[examination.uuid()]).await
}

/// Queues the check of the reports of each entry of `records`, whose name or
/// reference changed, and returns how many issued reports hold the earlier
/// one.
pub(crate) async fn queue_records(
    transaction: &mut PgConnection,
    records: &[CandidateRecordId],
) -> Result<usize, sqlx::Error> {
    let records: Vec<Uuid> = records.iter().map(|record| record.uuid()).collect();
    let of_records = queueing!("entry.candidate_record_id = ANY($1)");
    insert_due(&mut *transaction, of_records, &records).await?;
    let issued: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM entries AS entry
         JOIN score_reports AS report USING (organization_id, entry_id)
         WHERE entry.candidate_record_id = ANY($1) AND report.withdrawn_at IS NULL",
    )
    .bind(records)
    .fetch_one(transaction)
    .await?;
    Ok(usize::try_from(issued).unwrap_or_default())
}

/// Queues what `statement`, made by [`queueing`], selects by `ids`, and the
/// work of checking it, due now.
async fn insert_due(
    transaction: &mut PgConnection,
    statement: &'static str,
    ids: &[Uuid],
) -> Result<(), sqlx::Error> {
    if ids.is_empty() {
        return Ok(());
    }
    let queued = sqlx::query(statement)
        .bind(ids)
        .execute(&mut *transaction)
        .await?;
    if queued.rows_affected() == 0 {
        return Ok(());
    }
    queue::insert_after(transaction, Kind::Reports, Duration::ZERO).await
}

/// How many reports the results of `examination`, of the organisation
/// `transaction` acts for, are issued as, which its deletion erases.
pub(crate) async fn count_issued(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT count(*) FROM entries AS entry
         JOIN score_reports AS report USING (organization_id, entry_id)
         WHERE entry.examination_id = $1 AND report.withdrawn_at IS NULL",
    )
    .bind(examination)
    .fetch_one(transaction)
    .await
}

/// The numbers of the reports of each attempt that has any.
pub(crate) type NumbersByAttempt = HashMap<AttemptId, ReportNumbers>;

/// The numbers of the reports of an attempt.
#[derive(Debug, Default)]
pub(crate) struct ReportNumbers {
    /// That of the one issued, empty where none is.
    pub(crate) issued: String,
    /// Those withdrawn, in the order they were issued.
    pub(crate) withdrawn: Vec<String>,
}

/// Whether a report of `examination`, of the organisation `transaction` acts
/// for, was ever issued.
pub(crate) async fn has_any(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM entries JOIN score_reports USING (organization_id, entry_id)
                        WHERE examination_id = $1)",
    )
    .bind(examination)
    .fetch_one(transaction)
    .await
}

/// The numbers of the reports of each attempt of `entries`, of the
/// organisation `transaction` acts for, that has any.
pub(crate) async fn list_numbers(
    transaction: &mut PgConnection,
    entries: &[EntryId],
) -> Result<NumbersByAttempt, sqlx::Error> {
    let rows: Vec<(String, String, bool)> = sqlx::query_as(
        "SELECT attempt_id, report_number, withdrawn_at IS NOT NULL FROM score_reports
         WHERE entry_id = ANY($1) ORDER BY issued_at, report_number",
    )
    .bind(entries)
    .fetch_all(transaction)
    .await?;
    let mut listed = NumbersByAttempt::new();
    for (attempt, number, is_withdrawn) in rows {
        let of_it = listed.entry(AttemptId::from(attempt)).or_default();
        if is_withdrawn {
            of_it.withdrawn.push(number);
        } else {
            of_it.issued = number;
        }
    }
    Ok(listed)
}

/// When the first check of reports left to the organisation `transaction`
/// acts for is due: now, while an entry is queued.
pub(crate) async fn load_due(
    transaction: &mut PgConnection,
) -> Result<Option<OffsetDateTime>, sqlx::Error> {
    sqlx::query_scalar("SELECT now() WHERE EXISTS (SELECT FROM due_reports)")
        .fetch_optional(transaction)
        .await
}

/// Checks the reports of each entry queued of `tenant` against its results, an
/// examination at a time, so that one the kernel refuses holds up no other's.
///
/// # Errors
///
/// As [`Tenant::each`]: what was written by then stays written.
pub async fn settle_each(tenant: &Tenant) -> Result<(), TenantError> {
    let queued: Vec<ExaminationId> = tenant
        .read(async |transaction| {
            sqlx::query_scalar(
                "SELECT DISTINCT entry.examination_id FROM due_reports
                 JOIN entries AS entry USING (organization_id, entry_id)
                 ORDER BY entry.examination_id",
            )
            .fetch_all(transaction)
            .await
        })
        .await?;
    tenant
        .each(Kind::Reports, queued, ToString::to_string, settle)
        .await
}

/// Checks the reports of each entry queued of `examination`,
/// [`ENTRIES_AT_ONCE`] at a time.
async fn settle(tenant: &Tenant, examination: &ExaminationId) -> Result<(), TenantError> {
    let load = async || {
        tenant
            .read(async |transaction| Due::load(transaction, *examination).await)
            .await
    };
    while let Some(due) = load().await? {
        let current = due.current(tenant.rules().await?).await?;
        let mut transaction = tenant.begin().await?;
        let unchanged = take(&mut transaction, &due.entries).await?;
        let now = examinations::load(&mut transaction, *examination).await?;
        if now.map(|now| now.held_back) != Some(due.examination.held_back) {
            // Its results began or ceased to count since they were read.
            continue;
        }
        update(&mut transaction, tenant, due.changes(current, &unchanged)).await?;
        transaction.commit().await?;
    }
    Ok(())
}

/// Takes each of `queued` off the queue that has not changed since it was
/// read, and returns those: of the others a report would hold what the change
/// replaced, and they are checked again.
async fn take(
    transaction: &mut PgConnection,
    queued: &[Queued],
) -> Result<HashSet<EntryId>, sqlx::Error> {
    let entries: Vec<EntryId> = queued.iter().map(|queued| queued.entry).collect();
    let changes: Vec<i32> = queued.iter().map(|queued| queued.changes).collect();
    // Before the keys, and the keys before the reports, as an erasure and a
    // revocation of a key lock them.
    entries::lock_existing(transaction, &entries).await?;
    let taken: Vec<EntryId> = sqlx::query_scalar(
        "WITH unchanged AS (
             SELECT due.entry_id FROM due_reports AS due
             JOIN unnest($1::uuid[], $2::int[]) AS read (entry, changes)
                  ON due.entry_id = read.entry AND due.changes = read.changes
             ORDER BY due.entry_id FOR UPDATE OF due
         )
         DELETE FROM due_reports AS due USING unchanged
         WHERE due.entry_id = unchanged.entry_id
         RETURNING due.entry_id",
    )
    .bind(entries)
    .bind(changes)
    .fetch_all(transaction)
    .await?;
    Ok(taken.into_iter().collect())
}

/// Entries queued of one examination, as many as are checked at once, with
/// what the database holds of them, read before the kernel is asked.
struct Due {
    examination: Examination,
    /// With how many candidates its standardised scores compare.
    compared: Vec<Compared>,
    organization_name: String,
    entries: Vec<Queued>,
    attempts: HashMap<EntryId, Vec<AdmittedAttempt>>,
    /// The issued report of each attempt that has one.
    issued: HashMap<AttemptId, Issued>,
}

/// An entry queued for a check.
#[derive(sqlx::FromRow)]
struct Queued {
    #[sqlx(rename = "entry_id")]
    entry: EntryId,
    changes: i32,
    /// Its number, where its results are released and it is not withdrawn.
    released_number: Option<i32>,
    name: String,
    reference: String,
}

/// An issued report: its entry, its number, and what it holds.
type Issued = (EntryId, String, Held);

/// What the report of an attempt of an entry should hold.
type Current = (AttemptId, EntryId, Held);

impl Due {
    /// The first entries queued of `examination`, if any is; none while it is
    /// rescored or its cohort scores are computed, and no entry whose own cohort
    /// scores are, by the scale that stands, so that a report whose values these
    /// leave as they are keeps its number.
    async fn load(
        transaction: &mut PgConnection,
        examination: ExaminationId,
    ) -> Result<Option<Self>, sqlx::Error> {
        let queued: Vec<Queued> = sqlx::query_as(
            "SELECT due.entry_id, due.changes,
                    CASE WHEN entry.released_at IS NOT NULL AND entry.state <> 'withdrawn'
                         THEN entry.number END AS released_number,
                    record.name, record.reference
             FROM due_reports AS due
             JOIN entries AS entry USING (organization_id, entry_id)
             JOIN candidate_records AS record USING (organization_id, candidate_record_id)
             WHERE entry.examination_id = $1
               AND NOT (entry.cohort_scores_due_at IS NOT NULL
                        AND entry.cohort_scores_due_at < 'infinity'
                        AND EXISTS (SELECT FROM cohort_computations AS computation
                                    WHERE computation.examination_id = entry.examination_id
                                      AND computation.scale IS NOT NULL))
             ORDER BY due.entry_id LIMIT $2",
        )
        .bind(examination)
        .bind(ENTRIES_AT_ONCE)
        .fetch_all(&mut *transaction)
        .await?;
        if queued.is_empty() {
            return Ok(None);
        }
        let examination = examinations::load(transaction, examination)
            .await?
            .filter(|found| !found.held_back.is_some_and(HeldBack::passes));
        let Some(examination) = examination else {
            return Ok(None);
        };
        let entries: Vec<EntryId> = queued.iter().map(|queued| queued.entry).collect();
        let issued: Vec<(String, EntryId, String, Json<Held>)> = sqlx::query_as(
            "SELECT attempt_id, entry_id, report_number, held FROM score_reports
             WHERE entry_id = ANY($1) AND withdrawn_at IS NULL",
        )
        .bind(&entries)
        .fetch_all(&mut *transaction)
        .await?;
        Ok(Some(Self {
            compared: cohort_scoring::list_compared(transaction, &examination).await?,
            examination,
            organization_name: organizations::load_name(transaction).await?,
            entries: queued,
            attempts: entries::list_attempts_of_each(transaction, &entries).await?,
            issued: issued
                .into_iter()
                .map(|(attempt, entry, number, held)| {
                    (AttemptId::from(attempt), (entry, number, held.0))
                })
                .collect(),
        }))
    }

    /// What the report of each attempt that should have one holds now, from
    /// its result in the kernel, read by `rules` (`specs/platform/score-reports`
    /// "Issuing a report"): of each completed attempt of a released entry,
    /// which no request terminated, whose result is final, has a score its
    /// candidate reads, and is neither cancelled nor open to their choice.
    async fn current(&self, rules: Rules<'_>) -> Result<Vec<Current>, TenantError> {
        let choosing = self.examination.choosing();
        let mut reported: Vec<(&Queued, i32, &AdmittedAttempt)> = Vec::new();
        for queued in &self.entries {
            let Some(number) = queued.released_number else {
                continue;
            };
            let attempts = self.attempts.get(&queued.entry).into_iter().flatten();
            reported.extend(
                attempts
                    .filter(|attempt| attempt.completed && !attempt.terminated)
                    .filter(|attempt| !attempt.cancelled())
                    .filter(|attempt| !(choosing && attempt.chosen.is_none()))
                    .map(|attempt| (queued, number, attempt)),
            );
        }
        let of_each: Vec<&AdmittedAttempt> =
            reported.iter().map(|(_, _, attempt)| *attempt).collect();
        let mut results =
            results::read(rules, &self.examination, &of_each, |outcomes| outcomes).await?;
        let (test, _) = self.examination.settings.tested();
        let mut described = HashMap::new();
        let mut current = Vec::with_capacity(reported.len());
        for (queued, entry_number, attempt) in reported {
            let Some(result) = results
                .remove(&attempt.id)
                .filter(|result| result.standing == Standing::Final)
            else {
                continue;
            };
            // Not the one that scores the examination, which changes only once
            // a rescoring has revised every result.
            let version = result.scored_test_version;
            if let hash_map::Entry::Vacant(vacant) = described.entry(version) {
                let described = rules.client.describe_content_version(&test, version);
                vacant.insert(described.await?);
            }
            let outcomes = outcomes_read(
                &described[&version],
                &result.outcomes,
                &result.unsettled,
                &self.compared,
            );
            if !outcomes.iter().any(CandidateOutcome::has_value) {
                continue;
            }
            let held = Held {
                organization_name: self.organization_name.clone(),
                examination: self.examination.id,
                examination_title: self.examination.settings.title.clone().into(),
                name: queued.name.clone(),
                reference: queued.reference.clone(),
                entry_number,
                completed_at: result.completed_at,
                outcomes,
            };
            current.push((attempt.id.clone(), queued.entry, held));
        }
        Ok(current)
    }

    /// The numbers of the reports to withdraw, and what the reports to issue
    /// hold, so that each attempt of `unchanged` has the report of `current`
    /// it should have, and no other.
    fn changes(
        self,
        current: Vec<Current>,
        unchanged: &HashSet<EntryId>,
    ) -> (Vec<String>, Vec<Current>) {
        let mut issued = self.issued;
        issued.retain(|_, (entry, _, _)| unchanged.contains(entry));
        let mut withdrawn = Vec::new();
        let mut issuing = Vec::new();
        for (attempt, entry, now) in current {
            if !unchanged.contains(&entry) {
                continue;
            }
            match issued.remove(&attempt) {
                Some((_, _, held)) if held.stands(&now) => continue,
                replaced => withdrawn.extend(replaced.map(|(_, number, _)| number)),
            }
            // One issued before the examination stopped issuing them is
            // withdrawn once its values change, and not replaced.
            if self.examination.settings.score_reports {
                issuing.push((attempt, entry, now));
            }
        }
        withdrawn.extend(issued.into_values().map(|(_, number, _)| number));
        (withdrawn, issuing)
    }
}

/// Withdraws the reports numbered `withdrawn`, and issues one of each of
/// `issuing`, under the key that signs the reports of `tenant` now.
async fn update(
    transaction: &mut PgConnection,
    tenant: &Tenant,
    (withdrawn, issuing): (Vec<String>, Vec<Current>),
) -> Result<(), TenantError> {
    let now = read_time(&mut *transaction).await?;
    let signing = if issuing.is_empty() {
        None
    } else {
        let (sealing, organization) = (tenant.keys(), tenant.organization);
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
    .bind(withdrawn)
    .bind(now)
    .execute(&mut *transaction)
    .await?;
    if let Some(signing) = signing {
        insert(transaction, (tenant.organization, &signing), &issuing, now).await?;
    }
    Ok(())
}

/// Issues a report of each of `issuing` at `now`, signed by the key of the
/// organisation, under a number drawn for it: one drawn before, of 2^80, fails
/// the check, which the queue repeats.
async fn insert(
    transaction: &mut PgConnection,
    (organization, signing): (OrganizationId, &ReportKey),
    issuing: &[Current],
    now: OffsetDateTime,
) -> Result<(), sqlx::Error> {
    let mut numbers = Vec::with_capacity(issuing.len());
    let mut entries = Vec::with_capacity(issuing.len());
    let mut attempts = Vec::with_capacity(issuing.len());
    let mut reports = Vec::with_capacity(issuing.len());
    let mut statements = Vec::with_capacity(issuing.len());
    for (attempt, entry, held) in issuing {
        let number = access_codes::draw(NUMBER_SYMBOLS);
        let statement = Statement {
            organization,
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
        entries.push(*entry);
        attempts.push(attempt.as_str());
        reports.push(Json(held));
    }
    sqlx::query(
        "INSERT INTO score_reports
           (organization_id, report_number, entry_id, attempt_id, held, statement, report_key_id,
            issued_at)
         SELECT provatia_current_organization(), number, entry, attempt, held, statement, $6, $7
         FROM unnest($1::text[], $2::uuid[], $3::text[], $4::jsonb[], $5::text[])
              AS issued (number, entry, attempt, held, statement)",
    )
    .bind(numbers)
    .bind(entries)
    .bind(attempts)
    .bind(reports)
    .bind(statements)
    .bind(signing.id)
    .bind(now)
    .execute(transaction)
    .await?;
    Ok(())
}
