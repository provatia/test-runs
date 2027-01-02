//! Interventions in an entry's open attempt, which the kernel carries out: its
//! suspension, its resumption, time granted to one of its timed units, and its
//! termination. Each is stored with who asks for it before the kernel is asked,
//! and recorded once the kernel has carried it out. Where the kernel's answer
//! is lost, the queue's worker, as work of the kind [`Kind::Interventions`],
//! asks again for one of a [`Cause`], and finds out whether the kernel carried
//! out any other from the attempt's activity trail, which names the idempotency
//! key of each request it carried out. The module owns the table
//! `interventions`.

pub(crate) mod endpoints;
pub(crate) mod liftings;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::slice;

use provatia_kernel_client::{
    Attempt, AttemptId, Client, ClientSuspensionReason, Cursor, ProblemCode, QtiIdentifier,
    RequestError, TrailEntry,
};
use serde_json::json;
use sqlx::postgres::PgRow;
use sqlx::{FromRow, PgConnection, Row};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::cohort_scoring::standing_scale;
use crate::database::read_time;
use crate::examinations::{self, entries};
use crate::id::{EntryId, ExaminationId, InterventionId, OrganizationId};
use crate::kernel::{SETTLING_TIME, Tenant, TenantError};
use crate::queue::{self, Kind};
use crate::records::event_type::EventType;
use crate::records::{self, Actor, AuditRecord, Event};
use crate::results;
use crate::text;

/// Whether a request terminated the attempt that `$attempt`, a name of the
/// table `entry_attempts` in a query, holds: the measure for misconduct,
/// which leaves the attempt without a report and its entry without a rank
/// (`specs/platform/invigilation` "Terminating an attempt"), until it is lifted
/// ([`liftings`]). A move and a close complete an attempt with no such
/// intervention.
macro_rules! terminated {
    ($attempt:literal) => {
        concat!(
            "(",
            $attempt,
            ".completed_at IS NOT NULL AND EXISTS (
                 SELECT FROM interventions AS asked
                 WHERE asked.entry_id = ",
            $attempt,
            ".entry_id AND asked.attempt_id = ",
            $attempt,
            ".attempt_id AND asked.kind = 'termination' AND asked.cause IS NULL
                   AND asked.lifted_at IS NULL))"
        )
    };
}
pub(crate) use terminated;

provatia_api::named_values! {
    /// Whom an attempt was suspended with, the fewest first. A resumption of
    /// more leaves one suspended with fewer as it is
    /// (`specs/platform/invigilation` "Suspension that a wider one took over").
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
    pub enum Extent("whom an attempt is suspended with", "Whom an attempt was suspended with.") {
        /// With no other.
        Entry = "entry",
        /// With each attempt of its room, or of the rooms that whoever
        /// suspended them is assigned to.
        Room = "room",
        /// With each attempt of the examination.
        Examination = "examination",
    }
}

/// What an intervention does to an attempt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Act {
    /// Stops its time and refuses its candidate's requests, as those of whom
    /// it is suspended with.
    Suspend(Extent),
    /// Lets it go on from where it was suspended.
    Resume,
    /// Lets it go on so, but has its candidate on the break again that the
    /// suspension took over, if it did.
    ResumeKeepingBreak,
    /// Adds time to the maximum time of one of its timed units.
    GrantTime {
        /// The unit's QTI identifier.
        unit: String,
        /// The seconds added, from 1 to 86,400.
        seconds: i32,
    },
    /// Completes it as it stands.
    Terminate,
}

impl Act {
    /// The kind the database writes.
    pub(crate) const fn kind(&self) -> &'static str {
        match self {
            Self::Suspend(_) => "suspension",
            Self::Resume => "resumption",
            Self::ResumeKeepingBreak => "resumption_keeping_break",
            Self::GrantTime { .. } => "time_grant",
            Self::Terminate => "termination",
        }
    }

    /// The unit and the seconds of a grant of time.
    pub(crate) fn grant(&self) -> (Option<&str>, Option<i32>) {
        match self {
            Self::GrantTime { unit, seconds } => (Some(unit), Some(*seconds)),
            Self::Suspend(_) | Self::Resume | Self::ResumeKeepingBreak | Self::Terminate => {
                (None, None)
            }
        }
    }

    /// Whom a suspension suspends the attempt with.
    pub(crate) const fn extent(&self) -> Option<Extent> {
        match self {
            Self::Suspend(extent) => Some(*extent),
            Self::Resume | Self::ResumeKeepingBreak | Self::GrantTime { .. } | Self::Terminate => {
                None
            }
        }
    }

    /// What tells the act from another on the same attempt, for the
    /// idempotency key of the request to the kernel.
    pub(crate) fn purpose(&self, attempt: &AttemptId) -> String {
        let (unit, seconds) = self.grant();
        format!(
            "{} {} {} {}",
            self.kind(),
            attempt.as_str(),
            seconds.unwrap_or_default(),
            unit.unwrap_or_default()
        )
    }
}

impl FromRow<'_, PgRow> for Act {
    /// The act that the columns `kind`, `extent`, `unit`, and `seconds` hold.
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        match row.try_get("kind")? {
            "suspension" => Ok(Self::Suspend(row.try_get("extent")?)),
            "resumption" => Ok(Self::Resume),
            "resumption_keeping_break" => Ok(Self::ResumeKeepingBreak),
            "time_grant" => Ok(Self::GrantTime {
                unit: row.try_get("unit")?,
                seconds: row.try_get("seconds")?,
            }),
            "termination" => Ok(Self::Terminate),
            kind => Err(sqlx::Error::ColumnDecode {
                index: "kind".to_owned(),
                source: format!("{kind} is not a kind of intervention").into(),
            }),
        }
    }
}

provatia_api::named_values! {
    /// What the assessment platform intervenes for by itself, where no request
    /// asks for the intervention. What it follows stands whatever the kernel
    /// answers, so the kernel is asked until it makes it.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) enum Cause("a cause of an intervention", "What the assessment platform intervenes for by itself.") {
        /// The candidate's request came from outside Safe Exam Browser, which
        /// suspends the attempt (`specs/platform/safe-exam-browser`
        /// "Suspension through a kernel failure").
        OutsideSafeExamBrowser = "outside_safe_exam_browser",
        /// The attempt was started while every attempt of its examination was
        /// being suspended, and is suspended with them
        /// (`specs/platform/invigilation` "Attempt started in a suspension").
        ExaminationSuspended = "examination_suspended",
        /// The examination was resumed before the kernel had made that
        /// suspension, and found the attempt in progress.
        ExaminationResumed = "examination_resumed",
        /// The entry was moved, which completes the attempt, and is no
        /// termination for misconduct (`specs/platform/entries` "Moving an
        /// entry whose attempt is open").
        Move = "move",
    }
}

impl Cause {
    /// What it does to the attempt.
    const fn act(self) -> Act {
        match self {
            Self::OutsideSafeExamBrowser => Act::Suspend(Extent::Entry),
            Self::ExaminationSuspended => Act::Suspend(Extent::Examination),
            Self::ExaminationResumed => Act::Resume,
            Self::Move => Act::Terminate,
        }
    }
}

/// An intervention asked of the kernel.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct Intervention {
    /// Its identifier.
    #[sqlx(rename = "intervention_id")]
    pub(crate) id: InterventionId,
    /// The entry.
    #[sqlx(rename = "entry_id")]
    pub(crate) entry: EntryId,
    /// The entry's attempt.
    #[sqlx(rename = "attempt_id", try_from = "String")]
    pub(crate) attempt: AttemptId,
    /// What it does.
    #[sqlx(flatten)]
    pub(crate) act: Act,
    /// What the assessment platform makes it for, unless it was asked for.
    pub(crate) cause: Option<Cause>,
    /// Who asked for it, or moved the entry it follows.
    #[sqlx(flatten)]
    pub(crate) actor: Actor,
    /// Why they asked for it, of a termination alone.
    pub(crate) stated_reason: Option<String>,
    /// The idempotency key of its requests to the kernel.
    kernel_key: String,
    /// Its place among those in the attempt, in the order they were asked for.
    sequence: i64,
    /// When it was last asked for.
    pub(crate) asked_at: OffsetDateTime,
    /// When it was recorded, once the kernel was known to have carried it
    /// out.
    recorded_at: Option<OffsetDateTime>,
}

/// The columns of an [`Intervention`].
macro_rules! columns {
    () => {
        "intervention_id, entry_id, attempt_id, kind, extent, unit, seconds, cause, actor,
         actor_id, stated_reason, kernel_key, sequence, asked_at, recorded_at"
    };
}

/// Stores that `actor` asks the kernel, now and under `kernel_key`, for `act`
/// on the attempt `attempt` of `entry`, and of a termination why, in the
/// organisation `organization`, which `transaction` acts for; and returns the
/// intervention, and whether this request is the first for it. A repeat under
/// the same key, as after an answer that was lost, is the same intervention,
/// and one that is recorded keeps its time.
///
/// # Errors
///
/// Returns the database's error.
pub async fn insert(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    of: (EntryId, &AttemptId),
    (act, stated_reason): (&Act, Option<&str>),
    actor: Actor,
    kernel_key: &str,
) -> Result<(Intervention, bool), sqlx::Error> {
    insert_as(
        transaction,
        organization,
        of,
        (act, None, stated_reason),
        actor,
        kernel_key,
    )
    .await
}

/// Stores the intervention that the assessment platform makes for `cause` in
/// the open attempt `attempt` of `entry`, by itself or as `actor` moves the
/// entry, in the organisation `organization`, which `transaction` acts for.
pub(crate) async fn insert_for(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    (entry, attempt): (EntryId, &AttemptId),
    cause: Cause,
    actor: Actor,
) -> Result<Intervention, sqlx::Error> {
    let mut key = format!("{attempt}-{}", cause.name());
    if cause == Cause::OutsideSafeExamBrowser {
        // The candidate may be resumed and refused again.
        key = format!("{key}-{}", Uuid::now_v7());
    }
    let (of, made) = ((entry, attempt), (&cause.act(), Some(cause), None));
    let (stored, _) = insert_as(transaction, organization, of, made, actor, &key).await?;
    Ok(stored)
}

async fn insert_as(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    (entry, attempt): (EntryId, &AttemptId),
    (act, cause, stated_reason): (&Act, Option<Cause>, Option<&str>),
    actor: Actor,
    kernel_key: &str,
) -> Result<(Intervention, bool), sqlx::Error> {
    let new = InterventionId::generate();
    let (unit, seconds) = act.grant();
    // The time as this is stored, and not `now()`, when the transaction began:
    // one that waited for the lock on its entry is later than what it waited for.
    let stored: Intervention = sqlx::query_as(concat!(
        "INSERT INTO interventions
             (organization_id, intervention_id, entry_id, attempt_id, kind, unit, seconds, cause,
              actor, actor_id, stated_reason, kernel_key, extent, asked_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, clock_timestamp())
         ON CONFLICT (organization_id, kernel_key) DO UPDATE
         SET asked_at = CASE WHEN interventions.recorded_at IS NULL THEN EXCLUDED.asked_at
                             ELSE interventions.asked_at END
         RETURNING ",
        columns!()
    ))
    .bind(organization)
    .bind(new)
    .bind(entry)
    .bind(attempt.as_str())
    .bind(act.kind())
    .bind(unit)
    .bind(seconds)
    .bind(cause)
    .bind(actor.kind())
    .bind(actor.id())
    .bind(stated_reason)
    .bind(kernel_key)
    .bind(act.extent())
    .fetch_one(&mut *transaction)
    .await?;
    let due_at = stored.asked_at + SETTLING_TIME;
    queue::insert(transaction, Kind::Interventions, due_at).await?;
    let first = stored.id == new;
    Ok((stored, first))
}

/// When the first of the unrecorded interventions of the organisation
/// `transaction` acts for is to be settled, or `None` when it has none.
pub(crate) async fn load_due(
    transaction: &mut PgConnection,
) -> Result<Option<OffsetDateTime>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT min(asked_at) + make_interval(secs => $1) FROM interventions WHERE recorded_at IS NULL",
    )
    .bind(SETTLING_TIME.as_seconds_f64())
    .fetch_one(transaction)
    .await
}

/// Every intervention in an attempt of `entry`, of the organisation
/// `transaction` acts for, recorded or not, in the order they were asked
/// for.
pub(crate) async fn list(
    transaction: &mut PgConnection,
    entry: EntryId,
) -> Result<Vec<Intervention>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT ",
        columns!(),
        " FROM interventions WHERE entry_id = $1
         ORDER BY asked_at, intervention_id"
    ))
    .bind(entry)
    .fetch_all(transaction)
    .await
}

/// The recorded interventions in the attempts of `entries`, of the
/// organisation `transaction` acts for, in the order they were asked for, but
/// the completion of a moved entry's attempt, which its move stands for.
pub(crate) async fn list_recorded(
    transaction: &mut PgConnection,
    entries: &[EntryId],
) -> Result<Vec<Intervention>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT ",
        columns!(),
        " FROM interventions
         WHERE entry_id = ANY($1)
           AND recorded_at IS NOT NULL AND cause IS DISTINCT FROM 'move'
         ORDER BY asked_at, intervention_id"
    ))
    .bind(entries)
    .fetch_all(transaction)
    .await
}

/// The suspension that each attempt of `entries`, of the organisation
/// `transaction` acts for, stands still by where the kernel holds it
/// suspended, as [`list_standing`] says of those recorded; none where another
/// client of the kernel suspended it.
pub(crate) async fn list_suspending(
    transaction: &mut PgConnection,
    entries: &[EntryId],
) -> Result<HashMap<AttemptId, Intervention>, sqlx::Error> {
    let mut standing = list_standing(transaction, entries, (true, None)).await?;
    standing.retain(|_, by| by.act.extent().is_some());
    Ok(standing)
}

/// What decides over each attempt of `entries`, of the organisation
/// `transaction` acts for: of the suspensions asked for since its last
/// resumption the one with the fewest, and of several with as many the last;
/// without any, that resumption. Of these, each that is recorded counts, and
/// any other but `besides` unless only `recorded` ones are asked for. One with
/// a room gives way to any other once a resumption of the room has begun since.
async fn list_standing(
    transaction: &mut PgConnection,
    entries: &[EntryId],
    (recorded, besides): (bool, Option<InterventionId>),
) -> Result<HashMap<AttemptId, Intervention>, sqlx::Error> {
    let (of_every, of_room) = endpoints::undoing(Some(Extent::Room));
    let standing: Vec<Intervention> = sqlx::query_as(concat!(
        "SELECT DISTINCT ON (attempt_id) ",
        columns!(),
        " FROM (SELECT *, max(sequence) FILTER (WHERE extent IS NULL)
                              OVER (PARTITION BY attempt_id) AS resumed
                FROM interventions
                WHERE entry_id = ANY($1) AND (recorded_at IS NOT NULL OR NOT $2)
                  AND intervention_id IS DISTINCT FROM $3
                  AND kind IN ('suspension', 'resumption', 'resumption_keeping_break')) AS asked
         WHERE resumed IS NULL OR sequence >= resumed
         ORDER BY attempt_id,
                  extent = 'room' AND asked_at < ANY (
                      SELECT (intervened_at ->> key)::timestamptz
                      FROM entries JOIN examinations USING (organization_id, examination_id),
                           unnest(ARRAY[$4, $5 || ':' || room]) AS key
                      WHERE entries.entry_id = asked.entry_id) IS TRUE,
                  array_position(ARRAY['entry', 'room', 'examination'], extent), sequence DESC"
    ))
    .bind(entries)
    .bind(recorded)
    .bind(besides)
    .bind(of_every)
    .bind(of_room)
    .fetch_all(transaction)
    .await?;
    Ok((standing.into_iter())
        .map(|by| (by.attempt.clone(), by))
        .collect())
}

/// The interventions of the organisation `transaction` acts for that are
/// not recorded, in the order they were asked for.
async fn list_unrecorded(transaction: &mut PgConnection) -> Result<Vec<Intervention>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT ",
        columns!(),
        " FROM interventions WHERE recorded_at IS NULL ORDER BY asked_at, intervention_id"
    ))
    .fetch_all(transaction)
    .await
}

/// The attempts of the organisation `transaction` acts for that the kernel may
/// be suspending with others, and so does not list as suspended yet. What the
/// assessment platform asks for by itself, it settles by itself.
async fn list_being_suspended(
    transaction: &mut PgConnection,
) -> Result<HashSet<AttemptId>, sqlx::Error> {
    let unrecorded = list_unrecorded(transaction).await?;
    Ok((unrecorded.into_iter())
        .filter(|by| by.cause.is_none() && by.act.extent() > Some(Extent::Entry))
        .map(|by| by.attempt)
        .collect())
}

/// The last intervention of a [`Cause`] in `attempt` that the kernel has not
/// answered for, of the organisation `transaction` acts for: the candidate
/// takes the attempt once it has.
pub(crate) async fn load_awaited(
    transaction: &mut PgConnection,
    attempt: &AttemptId,
) -> Result<Option<Intervention>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT ",
        columns!(),
        " FROM interventions
         WHERE attempt_id = $1 AND recorded_at IS NULL AND cause IS NOT NULL
         ORDER BY asked_at DESC LIMIT 1"
    ))
    .bind(attempt.as_str())
    .fetch_optional(transaction)
    .await
}

/// Marks `intervention` recorded, and returns whether it was not before.
pub(crate) async fn update_recorded_at(
    transaction: &mut PgConnection,
    intervention: InterventionId,
) -> Result<bool, sqlx::Error> {
    let updated = sqlx::query(
        "UPDATE interventions SET recorded_at = now()
         WHERE intervention_id = $1 AND recorded_at IS NULL",
    )
    .bind(intervention)
    .execute(transaction)
    .await?;
    Ok(updated.rows_affected() == 1)
}

/// Deletes `intervention`, which the kernel did not carry out, unless it is
/// recorded, or was asked for again since it was read. A termination kept the
/// attempt out of the ranks and of the scale of the cohort scores, and held
/// back its report, so each follows.
pub(crate) async fn delete(
    transaction: &mut PgConnection,
    intervention: &Intervention,
) -> Result<(), sqlx::Error> {
    let of = if intervention.act == Act::Terminate {
        lock_entry(transaction, intervention.entry).await?
    } else {
        None
    };
    let deleted = sqlx::query(
        "DELETE FROM interventions
         WHERE intervention_id = $1 AND asked_at = $2 AND recorded_at IS NULL",
    )
    .bind(intervention.id)
    .bind(intervention.asked_at)
    .execute(&mut *transaction)
    .await?;
    if let (Some(of), 1) = (of, deleted.rows_affected()) {
        standing_scale::make_due_of(transaction, &[of]).await?;
        results::propagate(transaction, &[of]).await?;
    }
    Ok(())
}

/// Locks `entry`, and its examination against a change, until `transaction`
/// ends, and returns both; `None` where the entry is gone. It is called before
/// the transaction locks an intervention.
async fn lock_entry(
    transaction: &mut PgConnection,
    entry: EntryId,
) -> Result<Option<(ExaminationId, EntryId)>, sqlx::Error> {
    let Some(held) = entries::load(transaction, entry).await? else {
        return Ok(None);
    };
    examinations::lock_shared(transaction, held.examination).await?;
    entries::lock_each(transaction, &[entry]).await?;
    Ok(Some((held.examination, entry)))
}

impl Intervention {
    /// Asks the kernel for it, or again where it was asked before: the kernel
    /// carries out one request under its key, and answers each.
    pub(crate) async fn ask(&self, client: &Client) -> Result<Attempt, RequestError> {
        let (attempt, key) = (&self.attempt, self.kernel_key.as_str());
        let order = Some(self.sequence.unsigned_abs());
        match &self.act {
            Act::Suspend(_) => {
                let reason = (self.cause == Some(Cause::OutsideSafeExamBrowser))
                    .then_some(ClientSuspensionReason::SafeExamBrowserRequired);
                client.suspend_attempt(attempt, reason, order, key).await
            }
            Act::Resume => client.resume_attempt(attempt, false, order, key).await,
            Act::ResumeKeepingBreak => client.resume_attempt(attempt, true, order, key).await,
            Act::GrantTime { unit, seconds } => {
                let unit = QtiIdentifier::from(unit.clone());
                client
                    .grant_time(attempt, &unit, seconds.unsigned_abs(), key)
                    .await
            }
            Act::Terminate => client.terminate_attempt(attempt, key).await,
        }
    }

    /// Its audit record, in `examination`, and its event, which the completion
    /// of the attempt of an entry that was moved has not: it terminates none.
    pub(crate) fn records(&self, examination: ExaminationId) -> (AuditRecord, Vec<Event>) {
        let attempt = self.attempt.as_str();
        let mut state = json!({
            "examination": examination,
            "entry": self.entry,
            "attempt": attempt,
            "asked_at": text::time(self.asked_at),
        });
        let (action, kind) = match &self.act {
            Act::Suspend(_) => ("attempt.suspend", EventType::AttemptSuspended),
            Act::Resume | Act::ResumeKeepingBreak => ("attempt.resume", EventType::AttemptResumed),
            Act::GrantTime { unit, seconds } => {
                state["unit"] = json!(unit);
                state["seconds"] = json!(seconds);
                ("attempt.grant_time", EventType::AttemptTimeGranted)
            }
            Act::Terminate => ("attempt.terminate", EventType::AttemptTerminated),
        };
        let event = Event {
            kind,
            resource: attempt.to_owned(),
            state,
        };
        let events = match self.cause {
            Some(Cause::Move) => Vec::new(),
            _ => vec![event],
        };
        (AuditRecord::new(action, &attempt), events)
    }

    /// Asks the kernel, in `tenant`, for the intervention, one of a
    /// [`Cause`], and settles it by the answer: recorded once the kernel made
    /// it, and deleted once the attempt is as it would leave it, or gone.
    ///
    /// # Errors
    ///
    /// Returns the failure of the database, or of the request to the kernel,
    /// which leaves the intervention to be asked for again.
    pub(crate) async fn carry_out(&self, tenant: &Tenant) -> Result<(), TenantError> {
        let made = match self.ask(tenant.client().await?).await {
            Ok(_) => true,
            Err(error) if leaves_nothing_to_do(&error) => false,
            Err(error) => return Err(error.into()),
        };
        let mut resumption = None;
        let mut transaction = tenant.begin().await?;
        let held = lock_entry(&mut transaction, self.entry).await?;
        if made {
            record(&mut transaction, tenant.organization, self).await?;
        } else {
            delete(&mut transaction, self).await?;
        }
        if self.cause == Some(Cause::ExaminationSuspended)
            && let Some((examination, entry)) = held
            && examinations::load(&mut transaction, examination)
                .await?
                .is_some_and(|examination| examination.suspended_at.is_none())
            && list_standing(&mut transaction, &[entry], (false, None))
                .await?
                .get(&self.attempt)
                .is_some_and(|by| by.id == self.id)
        {
            // Resumed before the kernel made the suspension, and nobody asked
            // for anything since.
            let of = (self.entry, &self.attempt);
            let by = (Cause::ExaminationResumed, Actor::AssessmentPlatform);
            resumption =
                Some(insert_for(&mut transaction, tenant.organization, of, by.0, by.1).await?);
        }
        transaction.commit().await?;
        match resumption {
            Some(resumption) => Box::pin(resumption.carry_out(tenant)).await,
            None => Ok(()),
        }
    }
}

/// Whether `error` says that an attempt is as an intervention would leave
/// it, or as a later one left it, or is gone.
fn leaves_nothing_to_do(error: &RequestError) -> bool {
    let gone = [ProblemCode::AttemptNotInProgress, ProblemCode::NotFound];
    is_taken(error) || gone.iter().any(|code| error.is_refused_with(code))
}

/// Whether `error` says that the kernel took a suspension or a resumption which
/// changed nothing: the attempt stood so already, or a later one came first.
fn is_taken(error: &RequestError) -> bool {
    [
        ProblemCode::AttemptSuspended,
        ProblemCode::AttemptNotSuspended,
        ProblemCode::StaleOrder,
    ]
    .iter()
    .any(|code| error.is_refused_with(code))
}

/// Records `intervention`, which the kernel has carried out, of the
/// organisation `organization`, which `transaction` acts for, and returns its
/// examination, or `None` when it was recorded before or its entry is gone.
/// One of a [`Cause`] has no audit record: no one asked for it, and the move
/// it follows has its own.
async fn record(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    intervention: &Intervention,
) -> Result<Option<ExaminationId>, sqlx::Error> {
    if !update_recorded_at(transaction, intervention.id).await? {
        return Ok(None);
    }
    let Some(entry) = entries::load(transaction, intervention.entry).await? else {
        return Ok(None);
    };
    let (record, events) = intervention.records(entry.examination);
    let record = record.asked_at(intervention.asked_at);
    let audited = match intervention.cause {
        Some(_) => &[],
        None => slice::from_ref(&record),
    };
    records::write(
        transaction,
        organization,
        intervention.actor,
        audited,
        &events,
    )
    .await?;
    Ok(Some(entry.examination))
}

/// The activity trail of `attempt`, read with `client`.
pub(crate) async fn trail(
    client: &Client,
    attempt: &AttemptId,
) -> Result<Vec<TrailEntry>, RequestError> {
    let mut trail = Vec::new();
    let mut cursor: Option<Cursor> = None;
    loop {
        let page = client.list_trail(attempt, cursor.as_ref()).await?;
        trail.extend(page.data);
        cursor = page.next_cursor;
        if cursor.is_none() {
            return Ok(trail);
        }
    }
}

/// The intervention that each entry of an attempt's activity trail `trail`
/// records, of those `asked`, by the entry's sequence number: the one of which
/// the entry names the key. Another client of the kernel, and the close of the
/// examination, act under other keys.
pub(crate) fn carried_out<'a>(
    trail: &[TrailEntry],
    asked: &'a [Intervention],
) -> HashMap<u64, &'a Intervention> {
    let asked: HashMap<&str, &Intervention> = asked
        .iter()
        .map(|asked| (asked.kernel_key.as_str(), asked))
        .collect();
    trail
        .iter()
        .filter_map(|entry| {
            let made = asked.get(entry.idempotency_key.as_deref()?)?;
            Some((entry.sequence, *made))
        })
        .collect()
}

/// Settles the interventions of `tenant` asked for [`SETTLING_TIME`] ago or
/// earlier whose answer was lost: the kernel is asked again for one of a
/// [`Cause`], and told by its trail whether it carried out any other.
///
/// # Errors
///
/// As [`Tenant::each`].
pub async fn settle_each(tenant: &Tenant) -> Result<(), TenantError> {
    let (mut due, now) = tenant
        .read(async |transaction| {
            let unrecorded = list_unrecorded(&mut *transaction).await?;
            Ok((unrecorded, read_time(transaction).await?))
        })
        .await?;
    due.retain(|asked| asked.asked_at + SETTLING_TIME <= now);
    let (awaited, lost): (Vec<_>, Vec<_>) =
        due.into_iter().partition(|asked| asked.cause.is_some());
    let named = |asked: &Intervention| asked.attempt.to_string();
    let carry_out = async |tenant: &Tenant, asked: &Intervention| asked.carry_out(tenant).await;
    tenant
        .each(Kind::Interventions, awaited, named, carry_out)
        .await?;
    let mut attempts: BTreeMap<AttemptId, Vec<Intervention>> = BTreeMap::new();
    for asked in lost {
        attempts
            .entry(asked.attempt.clone())
            .or_default()
            .push(asked);
    }
    let named = |(attempt, _): &(AttemptId, Vec<Intervention>)| attempt.to_string();
    tenant
        .each(Kind::Interventions, attempts, named, settle)
        .await
}

/// Settles the interventions `asked` in `attempt`, whose requests are no longer
/// at work: one the kernel carried out is recorded for who asked for it, and
/// any other is deleted.
async fn settle(
    tenant: &Tenant,
    (attempt, asked): &(AttemptId, Vec<Intervention>),
) -> Result<(), TenantError> {
    let trail = match trail(tenant.client().await?, attempt).await {
        Ok(trail) => trail,
        // An erasure removed the attempt, and removes the entry with it.
        Err(error) if error.is_refused_with(&ProblemCode::NotFound) => Vec::new(),
        Err(error) => return Err(error.into()),
    };
    let made: Vec<InterventionId> = carried_out(&trail, asked)
        .into_values()
        .map(|made| made.id)
        .collect();
    let (made, not_made): (Vec<_>, Vec<_>) =
        asked.iter().partition(|asked| made.contains(&asked.id));
    let mut transaction = tenant.begin().await?;
    if let Some(first) = asked.first() {
        lock_entry(&mut transaction, first.entry).await?;
    }
    for asked in made {
        record(&mut transaction, tenant.organization, asked).await?;
    }
    for asked in not_made {
        delete(&mut transaction, asked).await?;
    }
    transaction.commit().await?;
    Ok(())
}
