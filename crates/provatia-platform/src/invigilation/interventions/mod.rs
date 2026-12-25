//! Interventions in an entry's open attempt, which the kernel carries out: its
//! suspension, its resumption, time granted to one of its timed units, and its
//! termination. Each is stored with who asks for it before the kernel is
//! asked, and recorded once the kernel has carried it out, by the queue's
//! worker, as work of the kind [`Kind::Interventions`], when the kernel's
//! answer was lost. The module owns the table `interventions`.

pub(crate) mod endpoints;

use std::collections::{BTreeMap, HashMap};
use std::slice;

use provatia_kernel_client::{
    Attempt, AttemptId, Client, Cursor, ProblemCode, QtiIdentifier, RequestError, SuspensionReason,
    TrailActor, TrailEntry, TrailKind,
};
use provatia_service::sealing::SealingKeys;
use serde_json::json;
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::database::organization_transaction;
use crate::examinations::{self, entries};
use crate::id::{EntryId, ExaminationId, InterventionId, OrganizationId};
use crate::kernel::{Kernel, SETTLING_TIME, TenantError, unless_refused};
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
    #[must_use]
    pub(crate) const fn kind(&self) -> &'static str {
        match self {
            Self::Suspend => "suspension",
            Self::Resume => "resumption",
            Self::GrantTime { .. } => "time_grant",
            Self::Terminate => "termination",
        }
    }

    /// The unit and the seconds of a grant of time.
    fn grant(&self) -> (Option<&str>, Option<i32>) {
        match self {
            Self::GrantTime { unit, seconds } => (Some(unit), Some(*seconds)),
            Self::Suspend | Self::Resume | Self::Terminate => (None, None),
        }
    }

    /// The act of the kind `kind`, with the unit and the seconds of a grant,
    /// as a row holds them.
    fn read(kind: &str, unit: Option<String>, seconds: Option<i32>) -> Result<Self, sqlx::Error> {
        match (kind, unit, seconds) {
            ("suspension", None, None) => Ok(Self::Suspend),
            ("resumption", None, None) => Ok(Self::Resume),
            ("time_grant", Some(unit), Some(seconds)) => Ok(Self::GrantTime { unit, seconds }),
            ("termination", None, None) => Ok(Self::Terminate),
            _ => Err(sqlx::Error::Decode(
                format!("the intervention {kind} is none of this release's").into(),
            )),
        }
    }

    /// What tells the act from another on the same attempt, for the
    /// idempotency key of the request to the kernel.
    #[must_use]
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

    /// Asks the kernel for the act on `attempt`, under `kernel_key`.
    ///
    /// # Errors
    ///
    /// Returns the kernel's refusal, or the failure of the request.
    pub(crate) async fn ask(
        &self,
        client: &Client,
        attempt: &AttemptId,
        kernel_key: &str,
    ) -> Result<Attempt, RequestError> {
        match self {
            Self::Suspend => client.suspend_attempt(attempt, None, kernel_key).await,
            Self::Resume => client.resume_attempt(attempt, kernel_key).await,
            Self::GrantTime { unit, seconds } => {
                let unit = QtiIdentifier::from(unit.clone());
                client
                    .grant_time(attempt, &unit, seconds.unsigned_abs(), kernel_key)
                    .await
            }
            Self::Terminate => client.terminate_attempt(attempt, kernel_key).await,
        }
    }

    /// The act that `entry` of the kernel's activity trail records, or `None`
    /// when it records none, as of a break, which its candidate starts and
    /// the candidate or the kernel ends.
    fn of_trail(entry: &TrailEntry) -> Option<Self> {
        if !matches!(entry.actor, TrailActor::Credential { .. }) {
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

    /// The audit record of the act on `attempt`, of `entry` in
    /// `examination`, and its event; a termination has no event of its own,
    /// since the entry's completion is one.
    #[must_use]
    pub(crate) fn records(
        &self,
        examination: ExaminationId,
        entry: EntryId,
        attempt: &AttemptId,
    ) -> (AuditRecord, Vec<Event>) {
        let mut state = json!({
            "examination": examination,
            "entry": entry,
            "attempt": attempt,
        });
        let (action, event) = match self {
            Self::Suspend => ("attempt.suspend", Some(EventType::AttemptSuspended)),
            Self::Resume => ("attempt.resume", Some(EventType::AttemptResumed)),
            Self::GrantTime { unit, seconds } => {
                state["unit"] = json!(unit);
                state["seconds"] = json!(seconds);
                ("attempt.grant_time", Some(EventType::AttemptTimeGranted))
            }
            Self::Terminate => ("attempt.terminate", None),
        };
        let events = event
            .map(|kind| Event {
                kind,
                resource: attempt.as_str().to_owned(),
                state,
            })
            .into_iter()
            .collect();
        (AuditRecord::new(action, &attempt.as_str()), events)
    }
}

/// What the assessment platform intervenes for by itself, where no request
/// asks for the intervention: the kernel is asked until it makes it
/// ([`PersistentIntervention`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Cause {
    /// The candidate's request came from outside Safe Exam Browser, which
    /// suspends the attempt.
    OutsideSafeExamBrowser,
    /// The attempt was started while every attempt of its examination was
    /// being suspended, and is suspended with them until they are resumed
    /// (`specs/platform/invigilation` "Attempt started in a suspension").
    ExaminationSuspended,
    /// The entry was moved, which completes the attempt, and is no
    /// termination for misconduct (`specs/platform/examinations` "Moving an
    /// entry whose attempt is open").
    Move,
}

impl Cause {
    /// The name the database writes it by.
    const fn name(self) -> &'static str {
        match self {
            Self::OutsideSafeExamBrowser => "outside_safe_exam_browser",
            Self::ExaminationSuspended => "examination_suspended",
            Self::Move => "move",
        }
    }

    /// The cause the database writes as `name`.
    fn read(name: &str) -> Result<Self, sqlx::Error> {
        [
            Self::OutsideSafeExamBrowser,
            Self::ExaminationSuspended,
            Self::Move,
        ]
        .into_iter()
        .find(|cause| cause.name() == name)
        .ok_or_else(|| {
            sqlx::Error::Decode(format!("the cause {name} is none of this release's").into())
        })
    }

    /// What it does to the attempt.
    const fn act(self) -> Act {
        match self {
            Self::OutsideSafeExamBrowser | Self::ExaminationSuspended => Act::Suspend,
            Self::Move => Act::Terminate,
        }
    }
}

/// An intervention asked of the kernel.
#[derive(Debug, Clone)]
pub(crate) struct Intervention {
    /// Its identifier.
    pub id: InterventionId,
    /// The entry.
    pub entry: EntryId,
    /// The entry's attempt.
    pub attempt: AttemptId,
    /// What it does.
    pub act: Act,
    /// What the assessment platform makes it for, unless it was asked for.
    pub cause: Option<Cause>,
    /// Who asked for it, or moved the entry it follows.
    pub actor: Actor,
    /// When it was last asked for.
    pub asked_at: OffsetDateTime,
    /// When it was recorded, once the kernel was known to have carried it
    /// out.
    pub recorded_at: Option<OffsetDateTime>,
}

/// The columns of an intervention, as [`Intervention::read`] reads them.
type Row = (
    Uuid,
    Uuid,
    String,
    String,
    Option<String>,
    Option<i32>,
    Option<String>,
    String,
    Option<Uuid>,
    OffsetDateTime,
    Option<OffsetDateTime>,
);

/// The columns of [`Row`], in its order.
macro_rules! columns {
    () => {
        "intervention_id, entry_id, attempt_id, kind, unit, seconds, cause, actor, actor_id,
         asked_at, recorded_at"
    };
}

impl Intervention {
    fn read(row: Row) -> Result<Self, sqlx::Error> {
        let (
            id,
            entry,
            attempt,
            kind,
            unit,
            seconds,
            cause,
            actor,
            actor_id,
            asked_at,
            recorded_at,
        ) = row;
        Ok(Self {
            id: InterventionId::from(id),
            entry: EntryId::from(entry),
            attempt: AttemptId::from(attempt),
            act: Act::read(&kind, unit, seconds)?,
            cause: cause.as_deref().map(Cause::read).transpose()?,
            actor: Actor::read(&actor, actor_id)?,
            asked_at,
            recorded_at,
        })
    }
}

/// Stores that `actor` asks the kernel, now and under `kernel_key`, for
/// `act` on the attempt `attempt` of `entry`, in the organisation
/// `organization`, which `transaction` acts for. A repeat under the same
/// key, as after an answer that was lost, is the same intervention.
///
/// # Errors
///
/// Returns the database's error.
pub async fn insert(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    (entry, attempt): (EntryId, &AttemptId),
    act: &Act,
    actor: Actor,
    kernel_key: &str,
) -> Result<InterventionId, sqlx::Error> {
    let of = (entry, attempt);
    insert_for(
        transaction,
        organization,
        of,
        (act, None),
        actor,
        kernel_key,
    )
    .await
}

/// Stores an intervention as [`insert`] does, made for `cause`, if any.
async fn insert_for(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    (entry, attempt): (EntryId, &AttemptId),
    (act, cause): (&Act, Option<Cause>),
    actor: Actor,
    kernel_key: &str,
) -> Result<InterventionId, sqlx::Error> {
    let (unit, seconds) = act.grant();
    let asked_at = OffsetDateTime::now_utc();
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO interventions
             (organization_id, intervention_id, entry_id, attempt_id, kind, unit, seconds, cause,
              actor, actor_id, kernel_key, asked_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
         ON CONFLICT (organization_id, kernel_key) DO UPDATE SET asked_at = EXCLUDED.asked_at
         RETURNING intervention_id",
    )
    .bind(organization.uuid())
    .bind(InterventionId::generate().uuid())
    .bind(entry.uuid())
    .bind(attempt.as_str())
    .bind(act.kind())
    .bind(unit)
    .bind(seconds)
    .bind(cause.map(Cause::name))
    .bind(actor.kind())
    .bind(actor.id())
    .bind(kernel_key)
    .bind(asked_at)
    .fetch_one(&mut *transaction)
    .await?;
    queue::insert(transaction, Kind::Interventions, asked_at + SETTLING_TIME).await?;
    Ok(InterventionId::from(id))
}

/// When the first of the unrecorded interventions of the organisation
/// `transaction` acts for is to be settled, or `None` when it has none.
///
/// # Errors
///
/// Returns the database's error.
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
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn list(
    transaction: &mut PgConnection,
    entry: EntryId,
) -> Result<Vec<Intervention>, sqlx::Error> {
    let rows: Vec<Row> = sqlx::query_as(concat!(
        "SELECT ",
        columns!(),
        " FROM interventions WHERE entry_id = $1
         ORDER BY asked_at, intervention_id"
    ))
    .bind(entry.uuid())
    .fetch_all(transaction)
    .await?;
    rows.into_iter().map(Intervention::read).collect()
}

/// The interventions of the organisation `transaction` acts for that are
/// not recorded.
async fn list_unrecorded(transaction: &mut PgConnection) -> Result<Vec<Intervention>, sqlx::Error> {
    let rows: Vec<Row> = sqlx::query_as(concat!(
        "SELECT ",
        columns!(),
        " FROM interventions WHERE recorded_at IS NULL ORDER BY asked_at, intervention_id"
    ))
    .fetch_all(transaction)
    .await?;
    rows.into_iter().map(Intervention::read).collect()
}

/// Every intervention in `attempt`, of `entry`, recorded or not, locked until
/// `transaction` ends, in the order they were asked for.
async fn lock_by_attempt(
    transaction: &mut PgConnection,
    (entry, attempt): (EntryId, &AttemptId),
) -> Result<Vec<Intervention>, sqlx::Error> {
    let rows: Vec<Row> = sqlx::query_as(concat!(
        "SELECT ",
        columns!(),
        " FROM interventions WHERE entry_id = $1 AND attempt_id = $2
         ORDER BY asked_at, intervention_id FOR UPDATE"
    ))
    .bind(entry.uuid())
    .bind(attempt.as_str())
    .fetch_all(transaction)
    .await?;
    rows.into_iter().map(Intervention::read).collect()
}

/// Marks `intervention` recorded, and returns whether it was not before.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn update_recorded_at(
    transaction: &mut PgConnection,
    intervention: InterventionId,
) -> Result<bool, sqlx::Error> {
    let updated = sqlx::query(
        "UPDATE interventions SET recorded_at = $2
         WHERE intervention_id = $1 AND recorded_at IS NULL",
    )
    .bind(intervention.uuid())
    .bind(OffsetDateTime::now_utc())
    .execute(transaction)
    .await?;
    Ok(updated.rows_affected() == 1)
}

/// Deletes `intervention`, which the kernel did not carry out, unless it is
/// recorded. One that would have ended the entry's rank makes the ranks of
/// its examination due, so this comes after every other lock the transaction
/// takes.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn delete(
    transaction: &mut PgConnection,
    intervention: InterventionId,
) -> Result<(), sqlx::Error> {
    let terminated: Option<Uuid> = sqlx::query_scalar(
        "DELETE FROM interventions WHERE intervention_id = $1 AND recorded_at IS NULL
         RETURNING CASE WHEN kind = 'termination' THEN entry_id END",
    )
    .bind(intervention.uuid())
    .fetch_optional(&mut *transaction)
    .await?
    .flatten();
    // No report and no rank waits for a termination the kernel did not carry
    // out.
    if let Some(entry) = terminated {
        let entry = EntryId::from(entry);
        score_reports::queue(transaction, &[entry]).await?;
        if let Some(entry) = entries::load(transaction, entry).await? {
            ranks::make_due(transaction, &[entry.examination]).await?;
        }
    }
    Ok(())
}

/// The activity trail of `attempt`, read with `client`.
///
/// # Errors
///
/// Returns the kernel's refusal, or the failure of a request to it.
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

/// Who asked for each entry of `trail`, the activity trail of `attempt`,
/// that records one of the interventions `asked`, given in the order they
/// were asked for, by the entry's sequence number. One that is not recorded
/// counts only when the trail holds more entries of its act than are
/// recorded, so that one the kernel did not carry out takes no entry of
/// another.
#[must_use]
pub(crate) fn asked_by(
    attempt: &AttemptId,
    trail: &[TrailEntry],
    asked: &[Intervention],
) -> HashMap<i64, Actor> {
    let mut entries: HashMap<Act, Vec<i64>> = HashMap::new();
    for entry in trail {
        if let Some(act) = Act::of_trail(entry) {
            entries.entry(act).or_default().push(entry.sequence);
        }
    }
    let mut interventions: HashMap<&Act, Vec<&Intervention>> = HashMap::new();
    for intervention in asked.iter().filter(|asked| asked.attempt == *attempt) {
        interventions
            .entry(&intervention.act)
            .or_default()
            .push(intervention);
    }
    let mut actors = HashMap::new();
    for (act, sequences) in entries {
        let mut made = interventions.remove(&act).unwrap_or_default();
        let recorded = made
            .iter()
            .filter(|intervention| intervention.recorded_at.is_some())
            .count();
        if sequences.len() <= recorded {
            made.retain(|intervention| intervention.recorded_at.is_some());
        }
        actors.extend(
            sequences
                .into_iter()
                .zip(made.into_iter().map(|intervention| intervention.actor)),
        );
    }
    actors
}

/// The statement that reads the columns of [`PersistentRow`] of the
/// interventions no one asked for that are not recorded.
macro_rules! persistent {
    () => {
        "SELECT intervention.intervention_id, entry.examination_id, intervention.entry_id,
                intervention.attempt_id, intervention.cause, intervention.actor,
                intervention.actor_id, intervention.kernel_key
         FROM interventions AS intervention
         JOIN entries AS entry USING (organization_id, entry_id)
         WHERE intervention.recorded_at IS NULL AND intervention.cause IS NOT NULL"
    };
}

/// An intervention that the kernel is asked for until it makes it, since
/// what it follows stands whatever the kernel answers: the suspension of an
/// attempt refused outside Safe Exam Browser
/// (`specs/platform/safe-exam-browser` "Suspension through a kernel
/// failure"), or started while its examination was being suspended
/// (`specs/platform/invigilation` "Attempt started in a suspension"), or the
/// completion of the attempt of an entry that was moved
/// (`specs/platform/examinations` "Move through a kernel failure").
#[derive(Debug)]
pub(crate) struct PersistentIntervention {
    /// The intervention, stored.
    intervention: InterventionId,
    /// The examination of its entry.
    examination: ExaminationId,
    /// The entry.
    entry: EntryId,
    /// The entry's attempt.
    attempt: AttemptId,
    /// What it is made for.
    cause: Cause,
    /// Who moved the entry, or the assessment platform.
    actor: Actor,
    /// The idempotency key of its requests to the kernel.
    kernel_key: String,
}

impl PersistentIntervention {
    /// Stores the suspension of the open attempt `attempt` of `entry`, of
    /// `examination`, for a request of its candidate from outside Safe Exam
    /// Browser, in the organisation `organization`, which `transaction` acts
    /// for. Each refusal asks for one of its own, since the candidate may be
    /// resumed and refused again.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub(crate) async fn suspension(
        transaction: &mut PgConnection,
        organization: OrganizationId,
        of: (ExaminationId, EntryId, &AttemptId),
    ) -> Result<Self, sqlx::Error> {
        let key = format!("{}-outside-safe-exam-browser-{}", of.2, Uuid::now_v7());
        let by = (Cause::OutsideSafeExamBrowser, Actor::AssessmentPlatform);
        Self::insert(transaction, organization, of, by, key).await
    }

    /// Stores the suspension of the attempt `attempt` of `entry`, of
    /// `examination`, which its candidate started while every attempt of the
    /// examination was being suspended, in the organisation `organization`,
    /// which `transaction` acts for.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub(crate) async fn suspension_of_started(
        transaction: &mut PgConnection,
        organization: OrganizationId,
        of: (ExaminationId, EntryId, &AttemptId),
    ) -> Result<Self, sqlx::Error> {
        let key = format!("{}-started-in-suspension", of.2);
        let by = (Cause::ExaminationSuspended, Actor::AssessmentPlatform);
        Self::insert(transaction, organization, of, by, key).await
    }

    /// The suspension of `attempt` the kernel was asked for and has not
    /// answered, of the organisation `transaction` acts for, which the
    /// attempt is not taken before.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub(crate) async fn load_suspension(
        transaction: &mut PgConnection,
        attempt: &AttemptId,
    ) -> Result<Option<Self>, sqlx::Error> {
        let row: Option<PersistentRow> = sqlx::query_as(concat!(
            persistent!(),
            " AND intervention.kind = 'suspension' AND intervention.attempt_id = $1
             ORDER BY intervention.asked_at DESC LIMIT 1"
        ))
        .bind(attempt.as_str())
        .fetch_optional(transaction)
        .await?;
        row.map(Self::read).transpose()
    }

    /// The intervention `row` holds.
    fn read(row: PersistentRow) -> Result<Self, sqlx::Error> {
        let (intervention, examination, entry, attempt, cause, actor, actor_id, kernel_key) = row;
        Ok(Self {
            intervention: InterventionId::from(intervention),
            examination: ExaminationId::from(examination),
            entry: EntryId::from(entry),
            attempt: AttemptId::from(attempt),
            cause: Cause::read(&cause)?,
            actor: Actor::read(&actor, actor_id)?,
            kernel_key,
        })
    }

    /// Stores the completion of the open attempt `attempt` of `entry`, of
    /// `examination`, which `actor` moves in `transaction`, which acts for
    /// the organisation `organization`.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub(crate) async fn completion_of_move(
        transaction: &mut PgConnection,
        organization: OrganizationId,
        of: (ExaminationId, EntryId, &AttemptId),
        actor: Actor,
    ) -> Result<Self, sqlx::Error> {
        let key = format!("{}-move", of.2);
        Self::insert(transaction, organization, of, (Cause::Move, actor), key).await
    }

    async fn insert(
        transaction: &mut PgConnection,
        organization: OrganizationId,
        (examination, entry, attempt): (ExaminationId, EntryId, &AttemptId),
        (cause, actor): (Cause, Actor),
        kernel_key: String,
    ) -> Result<Self, sqlx::Error> {
        let of = (entry, attempt);
        let made = (&cause.act(), Some(cause));
        Ok(Self {
            intervention: insert_for(transaction, organization, of, made, actor, &kernel_key)
                .await?,
            examination,
            entry,
            attempt: attempt.clone(),
            cause,
            actor,
            kernel_key,
        })
    }

    /// Asks the kernel, with `client`, for the intervention, in
    /// `organization`, and settles it by the answer: recorded once the
    /// kernel made it, and deleted once the attempt is as the intervention
    /// would leave it, or gone.
    ///
    /// # Errors
    ///
    /// Returns the failure of the database, or of the request to the kernel,
    /// which leaves the intervention to be asked for again.
    pub(crate) async fn carry_out(
        &self,
        pool: &PgPool,
        client: &Client,
        organization: OrganizationId,
    ) -> Result<(), TenantError> {
        let (attempt, key) = (&self.attempt, &self.kernel_key);
        let answered = match self.cause {
            Cause::OutsideSafeExamBrowser => {
                let reason = Some(SuspensionReason::SafeExamBrowserRequired);
                client.suspend_attempt(attempt, reason, key).await
            }
            Cause::ExaminationSuspended => client.suspend_attempt(attempt, None, key).await,
            Cause::Move => client.terminate_attempt(attempt, key).await,
        };
        let mut made = match answered {
            Ok(_) => true,
            Err(error) if is_settled(&error) => false,
            Err(error) => return Err(error.into()),
        };
        if made && self.cause == Cause::ExaminationSuspended {
            made = self.kept_suspended(pool, client, organization).await?;
        }
        let mut transaction = organization_transaction(pool, organization).await?;
        if !made {
            delete(&mut transaction, self.intervention).await?;
        } else if update_recorded_at(&mut transaction, self.intervention).await? {
            let of = (self.examination, self.entry, &self.attempt);
            let made = (&self.cause.act(), Some(self.cause));
            write_records(&mut transaction, organization, of, made, self.actor).await?;
        }
        transaction.commit().await?;
        Ok(())
    }
}

impl PersistentIntervention {
    /// Whether the attempt, just suspended with its examination, stays so: a
    /// resumption of the examination recorded since found the attempt in
    /// progress, so it is resumed here. One recorded later finds it
    /// suspended, and resumes it.
    async fn kept_suspended(
        &self,
        pool: &PgPool,
        client: &Client,
        organization: OrganizationId,
    ) -> Result<bool, TenantError> {
        let mut transaction = organization_transaction(pool, organization).await?;
        let suspended = examinations::load(&mut transaction, self.examination)
            .await?
            .is_some_and(|examination| examination.suspended);
        transaction.commit().await?;
        if !suspended {
            let key = format!("{}-resumed", self.kernel_key);
            match client.resume_attempt(&self.attempt, &key).await {
                Err(error) if !error.is_refused_with(&ProblemCode::AttemptNotSuspended) => {
                    return Err(error.into());
                }
                _ => {}
            }
        }
        Ok(suspended)
    }
}

/// Whether `error` says that an attempt is as an intervention would leave
/// it, or is gone.
fn is_settled(error: &RequestError) -> bool {
    [
        ProblemCode::AttemptSuspended,
        ProblemCode::AttemptNotInProgress,
        ProblemCode::NotFound,
    ]
    .iter()
    .any(|code| error.is_refused_with(code))
}

/// Writes the records of `act`, by `actor`, on `attempt`, of `entry` in
/// `examination`, of the organisation `organization`, which `transaction`
/// acts for. One made for `cause` has no audit record: no one asked for it,
/// and the move it follows has its own.
async fn write_records(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    (examination, entry, attempt): (ExaminationId, EntryId, &AttemptId),
    (act, cause): (&Act, Option<Cause>),
    actor: Actor,
) -> Result<(), sqlx::Error> {
    let (record, events) = act.records(examination, entry, attempt);
    let audited: &[AuditRecord] = if cause.is_some() {
        &[]
    } else {
        slice::from_ref(&record)
    };
    records::write(transaction, organization, actor, audited, &events).await
}

/// Asks the kernel, with `client`, again for each [`PersistentIntervention`]
/// of `organization` that is not recorded, under its key: the settling of
/// the others drops what the kernel did not carry out within the settling
/// time of its request.
async fn ask_again(
    pool: &PgPool,
    client: &Client,
    organization: OrganizationId,
) -> Result<(), TenantError> {
    let mut transaction = organization_transaction(pool, organization).await?;
    let rows: Vec<PersistentRow> = sqlx::query_as(persistent!())
        .fetch_all(&mut *transaction)
        .await?;
    transaction.commit().await?;
    for row in rows {
        let persistent = PersistentIntervention::read(row)?;
        persistent.carry_out(pool, client, organization).await?;
    }
    Ok(())
}

/// The columns of a [`PersistentIntervention`].
type PersistentRow = (
    Uuid,
    Uuid,
    Uuid,
    String,
    String,
    String,
    Option<Uuid>,
    String,
);

/// Settles each intervention of `organization` last asked for
/// [`SETTLING_TIME`] ago or earlier, whose request is no longer at work,
/// as `settle` does, with a client of its tenant from `kernel`, whose API
/// credential opens with `key`. An attempt whose trail the kernel refuses
/// to return is logged, and tried again by the next run.
///
/// # Errors
///
/// Returns the failure of the database, of the credential, or of the
/// kernel itself, which would fail every intervention.
pub async fn settle_each(
    pool: &PgPool,
    kernel: &Kernel,
    key: &SealingKeys,
    organization: OrganizationId,
) -> Result<(), TenantError> {
    let mut transaction = organization_transaction(pool, organization).await?;
    let unrecorded = list_unrecorded(&mut transaction).await?;
    transaction.commit().await?;
    let asked_by = OffsetDateTime::now_utc() - SETTLING_TIME;
    // In the order they were asked for, so the last of an attempt stays.
    let mut last_asked: BTreeMap<AttemptId, (EntryId, OffsetDateTime)> = unrecorded
        .into_iter()
        .map(|asked| (asked.attempt, (asked.entry, asked.asked_at)))
        .collect();
    last_asked.retain(|_, (_, asked_at)| *asked_at <= asked_by);
    if last_asked.is_empty() {
        return Ok(());
    }
    let client = kernel.client(pool, key, organization).await?;
    ask_again(pool, &client, organization).await?;
    for (attempt, (entry, _)) in last_asked {
        let done = settle(pool, &client, organization, (entry, &attempt)).await;
        unless_refused(
            done,
            "the kernel refused to settle an intervention, which the next run tries again",
            ("attempt", json!(attempt.as_str())),
        )?;
    }
    Ok(())
}

/// Settles the interventions in `attempt`, of `entry`, not recorded, by the
/// kernel's activity trail, read with `client`: the trail holds an entry for
/// each intervention carried out, so one for which it holds more entries of
/// the same act than are recorded is recorded for who asked for it, and any
/// other is deleted. An intervention asked for or recorded meanwhile leaves
/// them to the next run.
async fn settle(
    pool: &PgPool,
    client: &Client,
    organization: OrganizationId,
    (entry, attempt): (EntryId, &AttemptId),
) -> Result<(), TenantError> {
    let read_at = OffsetDateTime::now_utc();
    let trail = match trail(client, attempt).await {
        Ok(trail) => trail,
        // An erasure removed the attempt, and removes the entry with it.
        Err(error) if error.is_refused_with(&ProblemCode::NotFound) => Vec::new(),
        Err(error) => return Err(error.into()),
    };
    let mut transaction = organization_transaction(pool, organization).await?;
    let held = lock_by_attempt(&mut transaction, (entry, attempt)).await?;
    let moved = held.iter().any(|intervention| {
        intervention.recorded_at.unwrap_or(intervention.asked_at) >= read_at
            || (intervention.recorded_at.is_none()
                && intervention.asked_at > read_at - SETTLING_TIME)
    });
    if moved {
        return Ok(());
    }
    let (mut recorded, unrecorded): (Vec<_>, Vec<_>) = held
        .into_iter()
        .partition(|intervention| intervention.recorded_at.is_some());
    let mut not_carried_out = Vec::new();
    for intervention in unrecorded {
        let act = &intervention.act;
        // A request is at work for no longer than the settling time, so an
        // entry after it is of another, as of the close, which terminates
        // each attempt still open.
        let ended_by = intervention.asked_at + SETTLING_TIME;
        let carried_out = trail
            .iter()
            .filter(|entry| {
                entry.occurred_at <= ended_by && Act::of_trail(entry).as_ref() == Some(act)
            })
            .count();
        let known = recorded
            .iter()
            .filter(|known| known.act == *act && known.asked_at <= ended_by)
            .count();
        if carried_out <= known {
            not_carried_out.push(intervention.id);
            continue;
        }
        let Some(entry) = entries::load(&mut transaction, intervention.entry).await? else {
            continue;
        };
        update_recorded_at(&mut transaction, intervention.id).await?;
        let of = (entry.examination, entry.id, attempt);
        write_records(
            &mut transaction,
            organization,
            of,
            (act, intervention.cause),
            intervention.actor,
        )
        .await?;
        recorded.push(intervention);
    }
    for intervention in not_carried_out {
        delete(&mut transaction, intervention).await?;
    }
    transaction.commit().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use provatia_kernel_client::CredentialId;

    use super::*;
    use crate::id::StaffMemberId;

    fn attempt() -> AttemptId {
        AttemptId::from("att_1".to_owned())
    }

    fn at(seconds: i64) -> OffsetDateTime {
        OffsetDateTime::UNIX_EPOCH + time::Duration::seconds(seconds)
    }

    /// The suspension `sequence` of the trail.
    fn suspended(sequence: i64) -> TrailEntry {
        TrailEntry {
            sequence,
            kind: TrailKind::Suspended,
            actor: TrailActor::Credential {
                credential: CredentialId::from("crd_1".to_owned()),
            },
            occurred_at: at(sequence),
            item: None,
            unit: None,
            seconds: None,
            reason: None,
        }
    }

    /// A suspension asked for at `asked`, and recorded or not, with its
    /// actor.
    fn suspension(asked: i64, recorded: bool) -> Intervention {
        Intervention {
            id: InterventionId::generate(),
            entry: EntryId::generate(),
            attempt: attempt(),
            act: Act::Suspend,
            cause: None,
            actor: Actor::StaffMember(StaffMemberId::generate()),
            asked_at: at(asked),
            recorded_at: recorded.then(|| at(asked)),
        }
    }

    #[test]
    fn an_intervention_the_kernel_did_not_carry_out_takes_no_entry_of_another() {
        let dropped = suspension(1, false);
        let carried_out = suspension(2, true);
        let actor = carried_out.actor;

        let asked = asked_by(&attempt(), &[suspended(1)], &[dropped, carried_out]);

        assert_eq!(asked, HashMap::from([(1, actor)]));
    }

    #[test]
    fn an_intervention_carried_out_and_not_recorded_names_who_asked() {
        let lost = suspension(1, false);
        let recorded = suspension(2, true);
        let actors = [lost.actor, recorded.actor];

        let trail = [suspended(1), suspended(5), suspended(9)];
        let asked = asked_by(&attempt(), &trail, &[lost, recorded]);

        assert_eq!(asked, HashMap::from([(1, actors[0]), (5, actors[1])]));
    }

    #[test]
    fn a_break_takes_no_intervention() {
        let taken = TrailEntry {
            actor: TrailActor::Candidate,
            reason: Some(SuspensionReason::Break),
            ..suspended(1)
        };
        let intervention = suspension(2, true);
        let actor = intervention.actor;

        let asked = asked_by(&attempt(), &[taken, suspended(2)], &[intervention]);

        assert_eq!(asked, HashMap::from([(2, actor)]));
    }
}
