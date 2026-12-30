//! Interventions in an entry's open attempt, which the kernel carries out: its
//! suspension, its resumption, time granted to one of its timed units, and its
//! termination. Each is stored with who asks for it before the kernel is
//! asked, and recorded once the kernel has carried it out. Where the kernel's
//! answer is lost, the queue's worker finds out whether it did, as work of
//! the kind [`Kind::Interventions`], from the attempt's activity trail, which
//! names the organisation's API credential for every one: so each is stored,
//! also one the assessment platform makes by itself, but the termination of
//! the attempts still open at a close. The module owns the table
//! `interventions`.

pub(crate) mod endpoints;

use std::collections::{BTreeMap, HashMap};
use std::slice;

use provatia_kernel_client::{
    Attempt, AttemptId, Client, ClientSuspensionReason, Cursor, EventActor, ProblemCode,
    QtiIdentifier, RequestError, TrailEntry, TrailKind,
};
use serde_json::json;
use sqlx::postgres::PgRow;
use sqlx::{FromRow, PgConnection, Row};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::database::read_time;
use crate::examinations::{self, entries};
use crate::id::{EntryId, ExaminationId, InterventionId, OrganizationId};
use crate::kernel::{SETTLING_TIME, Tenant, TenantError};
use crate::queue::{self, Kind};
use crate::records::event_type::EventType;
use crate::records::{self, Actor, AuditRecord, Event};
use crate::results::ranks;
use crate::score_reports;

/// Whether a request terminated the attempt that `$attempt`, a name of the
/// table `entry_attempts` in a query, holds: the measure for misconduct,
/// which leaves the attempt without a report and its entry without a rank
/// (`specs/platform/invigilation` "Terminating an attempt"). A move and a
/// close complete an attempt with no such intervention.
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
            ".attempt_id AND asked.kind = 'termination' AND asked.cause IS NULL))"
        )
    };
}
pub(crate) use terminated;

/// What an intervention does to an attempt.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Act {
    /// Stops its time and refuses its candidate's requests.
    Suspend,
    /// Lets it go on from where it was suspended.
    Resume,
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
            Self::Suspend => "suspension",
            Self::Resume => "resumption",
            Self::GrantTime { .. } => "time_grant",
            Self::Terminate => "termination",
        }
    }

    /// The unit and the seconds of a grant of time.
    pub(crate) fn grant(&self) -> (Option<&str>, Option<i32>) {
        match self {
            Self::GrantTime { unit, seconds } => (Some(unit), Some(*seconds)),
            Self::Suspend | Self::Resume | Self::Terminate => (None, None),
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

    /// The act that `entry` of the kernel's activity trail records, or `None`
    /// when it records none, as of a break, which its candidate starts and
    /// the candidate or the kernel ends.
    fn of_trail(entry: &TrailEntry) -> Option<Self> {
        if !matches!(entry.actor, EventActor::Credential { .. }) {
            return None;
        }
        match entry.kind {
            TrailKind::Suspended => Some(Self::Suspend),
            TrailKind::Resumed => Some(Self::Resume),
            TrailKind::TimeGranted => Some(Self::GrantTime {
                unit: entry.unit.as_ref()?.as_str().to_owned(),
                seconds: entry.seconds?.try_into().ok()?,
            }),
            TrailKind::Terminated => Some(Self::Terminate),
            _ => None,
        }
    }
}

impl FromRow<'_, PgRow> for Act {
    /// The act that the columns `kind`, `unit`, and `seconds` hold.
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        match row.try_get("kind")? {
            "suspension" => Ok(Self::Suspend),
            "resumption" => Ok(Self::Resume),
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
            Self::OutsideSafeExamBrowser | Self::ExaminationSuspended => Act::Suspend,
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
    /// When it was last asked for.
    pub(crate) asked_at: OffsetDateTime,
    /// When it was recorded, once the kernel was known to have carried it
    /// out.
    recorded_at: Option<OffsetDateTime>,
}

/// The columns of an [`Intervention`].
macro_rules! columns {
    () => {
        "intervention_id, entry_id, attempt_id, kind, unit, seconds, cause, actor, actor_id,
         stated_reason, kernel_key, asked_at, recorded_at"
    };
}

/// Stores that `actor` asks the kernel, now and under `kernel_key`, for `act`
/// on the attempt `attempt` of `entry`, and of a termination why, in the
/// organisation `organization`, which `transaction` acts for. A repeat under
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
) -> Result<Intervention, sqlx::Error> {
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
    insert_as(transaction, organization, of, made, actor, &key).await
}

async fn insert_as(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    (entry, attempt): (EntryId, &AttemptId),
    (act, cause, stated_reason): (&Act, Option<Cause>, Option<&str>),
    actor: Actor,
    kernel_key: &str,
) -> Result<Intervention, sqlx::Error> {
    let (unit, seconds) = act.grant();
    let stored: Intervention = sqlx::query_as(concat!(
        "INSERT INTO interventions
             (organization_id, intervention_id, entry_id, attempt_id, kind, unit, seconds, cause,
              actor, actor_id, stated_reason, kernel_key, asked_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, clock_timestamp())
         ON CONFLICT (organization_id, kernel_key) DO UPDATE
         SET asked_at = CASE WHEN interventions.recorded_at IS NULL THEN EXCLUDED.asked_at
                             ELSE interventions.asked_at END
         RETURNING ",
        columns!()
    ))
    .bind(organization)
    .bind(InterventionId::generate())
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
    .fetch_one(&mut *transaction)
    .await?;
    let due_at = stored.asked_at + SETTLING_TIME;
    queue::insert(transaction, Kind::Interventions, due_at).await?;
    Ok(stored)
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

/// Every intervention in `attempt`, of `entry`, recorded or not, locked until
/// `transaction` ends, in the order they were asked for.
async fn lock_by_attempt(
    transaction: &mut PgConnection,
    (entry, attempt): (EntryId, &AttemptId),
) -> Result<Vec<Intervention>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT ",
        columns!(),
        " FROM interventions WHERE entry_id = $1 AND attempt_id = $2
         ORDER BY asked_at, intervention_id FOR UPDATE"
    ))
    .bind(entry)
    .bind(attempt.as_str())
    .fetch_all(transaction)
    .await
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
/// recorded. One that would have ended the entry's rank makes the ranks of
/// its examination due, so this comes after every other lock the transaction
/// takes.
pub(crate) async fn delete(
    transaction: &mut PgConnection,
    intervention: InterventionId,
) -> Result<(), sqlx::Error> {
    let terminated: Option<EntryId> = sqlx::query_scalar(
        "DELETE FROM interventions WHERE intervention_id = $1 AND recorded_at IS NULL
         RETURNING CASE WHEN kind = 'termination' THEN entry_id END",
    )
    .bind(intervention)
    .fetch_optional(&mut *transaction)
    .await?
    .flatten();
    // No report and no rank waits for a termination the kernel did not carry
    // out.
    if let Some(entry) = terminated {
        score_reports::queue(transaction, &[entry]).await?;
        if let Some(entry) = entries::load(transaction, entry).await? {
            ranks::make_due(transaction, &[entry.examination]).await?;
        }
    }
    Ok(())
}

impl Intervention {
    /// Asks the kernel for it, or again where it was asked before: the kernel
    /// carries out one request under its key, and answers each.
    pub(crate) async fn ask(&self, client: &Client) -> Result<Attempt, RequestError> {
        let (attempt, key) = (&self.attempt, self.kernel_key.as_str());
        match &self.act {
            Act::Suspend => {
                let reason = (self.cause == Some(Cause::OutsideSafeExamBrowser))
                    .then_some(ClientSuspensionReason::SafeExamBrowserRequired);
                client.suspend_attempt(attempt, reason, key).await
            }
            Act::Resume => client.resume_attempt(attempt, key).await,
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
        });
        let (action, kind) = match &self.act {
            Act::Suspend => ("attempt.suspend", EventType::AttemptSuspended),
            Act::Resume => ("attempt.resume", EventType::AttemptResumed),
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
        if !made {
            delete(&mut transaction, self.id).await?;
        } else if let Some(examination) =
            record(&mut transaction, tenant.organization, self).await?
            && self.cause == Some(Cause::ExaminationSuspended)
            && examinations::load(&mut transaction, examination)
                .await?
                .is_some_and(|examination| !examination.suspended)
        {
            // Resumed before the kernel made the suspension. A resumption
            // recorded later finds the attempt suspended, and resumes it.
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
/// it, or is gone.
fn leaves_nothing_to_do(error: &RequestError) -> bool {
    [
        ProblemCode::AttemptSuspended,
        ProblemCode::AttemptNotSuspended,
        ProblemCode::AttemptNotInProgress,
        ProblemCode::NotFound,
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

/// The intervention that each entry of `trail`, the activity trail of
/// `attempt`, records, of those `asked`, given in the order they were asked
/// for, by the entry's sequence number. The trail holds an entry of its act
/// for each that is recorded; for how many more it holds, as many of the
/// others were carried out, those asked for nearest to the entries in time.
/// Their number is the trail's, so that none is lost where the clocks of the
/// kernel and the assessment platform are apart.
pub(crate) fn carried_out<'a>(
    attempt: &AttemptId,
    trail: &[TrailEntry],
    asked: &'a [Intervention],
) -> HashMap<u64, &'a Intervention> {
    let mut entries: HashMap<Act, Vec<&TrailEntry>> = HashMap::new();
    for entry in trail {
        if let Some(act) = Act::of_trail(entry) {
            entries.entry(act).or_default().push(entry);
        }
    }
    let mut made = HashMap::new();
    for (act, entries) in entries {
        let mut asked: Vec<&Intervention> = asked
            .iter()
            .filter(|asked| asked.attempt == *attempt && asked.act == act)
            .collect();
        while asked.len() > entries.len()
            && let Some(place) = not_carried_out(&asked, &entries)
        {
            asked.remove(place);
        }
        made.extend(entries.iter().map(|entry| entry.sequence).zip(asked));
    }
    made
}

/// The place in `asked` of the unrecorded intervention without which the
/// others, each with the entry of its place in `entries`, are nearest in
/// time, or `None` when each is recorded.
fn not_carried_out(asked: &[&Intervention], entries: &[&TrailEntry]) -> Option<usize> {
    let apart = |left_out: usize| -> time::Duration {
        let others = asked[..left_out].iter().chain(&asked[left_out + 1..]);
        others
            .zip(entries)
            .map(|(asked, entry)| (entry.occurred_at - asked.asked_at).abs())
            .sum()
    };
    (0..asked.len())
        .filter(|place| asked[*place].recorded_at.is_none())
        .min_by_key(|place| apart(*place))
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
    let attempts: BTreeMap<AttemptId, EntryId> = lost
        .into_iter()
        .map(|asked| (asked.attempt, asked.entry))
        .collect();
    let named = |(attempt, _): &(AttemptId, EntryId)| attempt.to_string();
    tenant
        .each(Kind::Interventions, attempts, named, settle)
        .await
}

/// Settles the interventions in `attempt`, of `entry`, that someone asked for
/// and that are not recorded: one the kernel carried out is recorded for who
/// asked for it, and any other is deleted. While a request for one may be at
/// work, or one of a [`Cause`] is awaited, they are left to the next run.
async fn settle(
    tenant: &Tenant,
    (attempt, entry): &(AttemptId, EntryId),
) -> Result<(), TenantError> {
    let read = async |transaction: &mut _| lock_by_attempt(transaction, (*entry, attempt)).await;
    let (asked, now) = tenant
        .read(async |transaction| {
            let asked = read(&mut *transaction).await?;
            Ok((asked, read_time(transaction).await?))
        })
        .await?;
    let unrecorded = || asked.iter().filter(|asked| asked.recorded_at.is_none());
    if unrecorded().any(|asked| asked.cause.is_some() || asked.asked_at + SETTLING_TIME > now) {
        return Ok(());
    }
    let client = tenant.client().await?;
    let trail = match trail(client, attempt).await {
        Ok(trail) => trail,
        // An erasure removed the attempt, and removes the entry with it.
        Err(error) if error.is_refused_with(&ProblemCode::NotFound) => Vec::new(),
        Err(error) => return Err(error.into()),
    };
    let mut made: Vec<InterventionId> = carried_out(attempt, &trail, &asked)
        .into_values()
        .filter(|asked| asked.act != Act::Terminate)
        .map(|asked| asked.id)
        .collect();
    if trail
        .iter()
        .any(|entry| Act::of_trail(entry) == Some(Act::Terminate))
    {
        // By one of these, or by the close. The attempt is completed, so the
        // kernel refuses each but the one whose request it carried out.
        for asked in unrecorded().filter(|asked| asked.act == Act::Terminate) {
            match asked.ask(client).await {
                Ok(_) => made.push(asked.id),
                Err(error) if leaves_nothing_to_do(&error) => {}
                Err(error) => return Err(error.into()),
            }
        }
    }
    let mut transaction = tenant.begin().await?;
    if read(&mut transaction).await? != asked {
        return Ok(());
    }
    let (made, not_made): (Vec<_>, Vec<_>) =
        unrecorded().partition(|asked| made.contains(&asked.id));
    for asked in made {
        record(&mut transaction, tenant.organization, asked).await?;
    }
    for asked in not_made {
        delete(&mut transaction, asked.id).await?;
    }
    transaction.commit().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use provatia_kernel_client::{CredentialId, SuspensionReason};

    use super::*;
    use crate::id::StaffMemberId;

    fn attempt() -> AttemptId {
        AttemptId::from("att_1".to_owned())
    }

    fn at(seconds: u64) -> OffsetDateTime {
        OffsetDateTime::UNIX_EPOCH + std::time::Duration::from_secs(seconds)
    }

    /// The suspension `sequence` of the trail.
    fn suspended(sequence: u64) -> TrailEntry {
        TrailEntry {
            sequence,
            kind: TrailKind::Suspended,
            actor: EventActor::Credential {
                credential: CredentialId::from("crd_1".to_owned()),
            },
            occurred_at: at(sequence),
            item: None,
            unit: None,
            seconds: None,
            revision: None,
            reason: None,
        }
    }

    /// A suspension asked for at `asked`, and recorded or not, with its
    /// actor.
    fn suspension(asked: u64, recorded: bool) -> Intervention {
        Intervention {
            id: InterventionId::generate(),
            entry: EntryId::generate(),
            attempt: attempt(),
            act: Act::Suspend,
            cause: None,
            actor: Actor::StaffMember(StaffMemberId::generate()),
            stated_reason: None,
            kernel_key: asked.to_string(),
            asked_at: at(asked),
            recorded_at: recorded.then(|| at(asked)),
        }
    }

    /// The place in `asked` of the intervention that each entry of `trail`
    /// records, by the entry's sequence number.
    fn places(trail: &[TrailEntry], asked: &[Intervention]) -> Vec<(u64, usize)> {
        let made = carried_out(&attempt(), trail, asked);
        let place = |made: &Intervention| asked.iter().position(|asked| asked.id == made.id);
        let mut places: Vec<_> = made
            .into_iter()
            .map(|(sequence, made)| (sequence, place(made).expect("one asked for")))
            .collect();
        places.sort_unstable();
        places
    }

    #[test]
    fn an_intervention_the_kernel_did_not_carry_out_takes_no_entry_of_another() {
        let asked = [suspension(1, false), suspension(2, true)];

        assert_eq!(places(&[suspended(1)], &asked), [(1, 1)]);
    }

    #[test]
    fn an_intervention_carried_out_and_not_recorded_is_found_by_the_entry_too_many() {
        let asked = [
            suspension(1, false),
            suspension(2, false),
            suspension(3, true),
        ];

        assert_eq!(
            places(&[suspended(1), suspended(5)], &asked),
            [(1, 0), (5, 2)]
        );
    }

    /// One of the two never reached the kernel.
    #[test]
    fn of_two_whose_answers_are_lost_the_nearer_in_time_was_carried_out() {
        let asked = [suspension(1, false), suspension(20, false)];

        assert_eq!(places(&[suspended(21)], &asked), [(21, 1)]);
        assert_eq!(places(&[suspended(2)], &asked), [(2, 0)]);
    }

    /// The assessment platform's clock and the kernel's are hours apart.
    #[test]
    fn the_only_intervention_asked_for_is_found_whatever_its_time() {
        let hour = 3_600;

        assert_eq!(
            places(&[suspended(hour)], &[suspension(1, false)]),
            [(hour, 0)]
        );
        assert_eq!(
            places(&[suspended(1)], &[suspension(hour, false)]),
            [(1, 0)]
        );
    }

    #[test]
    fn a_break_takes_no_intervention() {
        let taken = TrailEntry {
            actor: EventActor::Candidate,
            reason: Some(SuspensionReason::Break),
            ..suspended(1)
        };

        assert_eq!(
            places(&[taken, suspended(2)], &[suspension(2, true)]),
            [(2, 0)]
        );
    }
}
