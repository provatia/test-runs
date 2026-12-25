//! The audit records and events of an organisation, which the change they
//! describe writes in its own transaction, so that each exists exactly when
//! its change took effect, and the reading of both. An event is deleted
//! [`EVENT_LIFETIME`] after it was recorded, an audit record never. The
//! module owns the tables `audit_records`, `events`, and
//! `admission_records`.

pub(crate) mod audit;
pub mod event_type;
pub(crate) mod events;
pub mod unconfirmed;

use std::collections::HashMap;
use std::fmt;

use provatia_api::{EVENT_LIFETIME, EventPosition, PageRequest};
use provatia_kernel_client::AttemptId;
use serde::{Serialize, Serializer};
use serde_json::Value;
use sqlx::{PgConnection, PgPool, QueryBuilder};
use thiserror::Error;
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use self::event_type::EventType;
use crate::database::organization_transaction;
use crate::id::{AuditRecordId, EntryId, OrganizationId, PlatformCredentialId, StaffMemberId};

/// Who makes a change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Actor {
    /// A staff member, through a staff session or a sign-in link.
    StaffMember(StaffMemberId),
    /// A platform credential.
    PlatformCredential(PlatformCredentialId),
    /// The candidate of an entry, through an access code or an entry
    /// token; events name no candidate, and no audit record names them.
    Candidate,
    /// The operator, by a command.
    Operator,
    /// The assessment platform itself, as when it applies an event of the
    /// kernel.
    AssessmentPlatform,
}

impl Actor {
    /// The actor a staff actor is.
    #[must_use]
    pub const fn from_staff(actor: StaffActor) -> Self {
        match actor {
            StaffActor::StaffMember(staff_member) => Self::StaffMember(staff_member),
            StaffActor::PlatformCredential(credential) => Self::PlatformCredential(credential),
        }
    }

    /// The actor's kind, as the records write it.
    pub(crate) const fn kind(self) -> &'static str {
        match self {
            Self::StaffMember(_) => "staff_member",
            Self::PlatformCredential(_) => "platform_credential",
            Self::Candidate => "candidate",
            Self::Operator => "operator",
            Self::AssessmentPlatform => "assessment_platform",
        }
    }

    /// The actor of the kind `kind` with the identifier `id`, as a record
    /// holds them.
    pub(crate) fn read(kind: &str, id: Option<Uuid>) -> Result<Self, sqlx::Error> {
        match (kind, id) {
            ("staff_member", Some(id)) => Ok(Self::StaffMember(StaffMemberId::from(id))),
            ("platform_credential", Some(id)) => {
                Ok(Self::PlatformCredential(PlatformCredentialId::from(id)))
            }
            ("candidate", None) => Ok(Self::Candidate),
            ("operator", None) => Ok(Self::Operator),
            ("assessment_platform", None) => Ok(Self::AssessmentPlatform),
            _ => Err(sqlx::Error::Decode(
                format!("the actor {kind} is none of this release's").into(),
            )),
        }
    }

    /// The actor's identifier, if the kind has one.
    pub(crate) const fn id(self) -> Option<Uuid> {
        match self {
            Self::StaffMember(staff_member) => Some(staff_member.uuid()),
            Self::PlatformCredential(credential) => Some(credential.uuid()),
            Self::Candidate | Self::Operator | Self::AssessmentPlatform => None,
        }
    }
}

impl fmt::Display for Actor {
    /// The actor as the API writes it: the identifier of a staff member or
    /// of a platform credential, and otherwise its kind.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::StaffMember(staff_member) => staff_member.fmt(f),
            Self::PlatformCredential(credential) => credential.fmt(f),
            Self::Candidate | Self::Operator | Self::AssessmentPlatform => f.write_str(self.kind()),
        }
    }
}

impl Serialize for Actor {
    /// Writes the actor as [`Display`](fmt::Display) does.
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

/// An actor that authenticates to the staff endpoints, and so marks,
/// changes, and is named by identifier: a staff member, through a staff
/// session, or a platform credential.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StaffActor {
    /// A staff member.
    StaffMember(StaffMemberId),
    /// A platform credential.
    PlatformCredential(PlatformCredentialId),
}

impl StaffActor {
    /// The actor's kind, as the tables write it.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        Actor::from_staff(self).kind()
    }

    /// The actor's identifier.
    #[must_use]
    pub const fn uuid(self) -> Uuid {
        match self {
            Self::StaffMember(staff_member) => staff_member.uuid(),
            Self::PlatformCredential(credential) => credential.uuid(),
        }
    }

    /// The actor of the kind `kind` with the identifier `id`, as a table
    /// holds them.
    ///
    /// # Errors
    ///
    /// Returns a decode error when the kind is none of a staff actor's.
    pub fn read(kind: &str, id: Uuid) -> Result<Self, sqlx::Error> {
        match Actor::read(kind, Some(id))? {
            Actor::StaffMember(staff_member) => Ok(Self::StaffMember(staff_member)),
            Actor::PlatformCredential(credential) => Ok(Self::PlatformCredential(credential)),
            Actor::Candidate | Actor::Operator | Actor::AssessmentPlatform => Err(
                sqlx::Error::Decode(format!("the actor {kind} is no staff actor").into()),
            ),
        }
    }
}

impl fmt::Display for StaffActor {
    /// Writes the actor's identifier, as the API writes it.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::StaffMember(staff_member) => staff_member.fmt(f),
            Self::PlatformCredential(credential) => credential.fmt(f),
        }
    }
}

impl Serialize for StaffActor {
    /// Writes the actor as [`Display`](fmt::Display) does.
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

/// An audit record, as the API writes it.
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = AuditRecord)]
pub struct RecordedAudit {
    /// Its identifier.
    pub id: AuditRecordId,
    /// When its change was made.
    #[serde(with = "time::serde::rfc3339")]
    pub recorded_at: OffsetDateTime,
    /// Who made it: the identifier of a staff member or of a platform
    /// credential, or `operator` for a command of the operator.
    #[schema(value_type = String)]
    pub actor: Actor,
    /// What the actor did, the resource's kind and a verb, such as
    /// `entry.admit`.
    pub action: String,
    /// The identifier of the resource it concerned.
    pub resource: String,
}

/// The audit records a list is limited to: each field given limits it.
#[derive(Debug, Default)]
pub struct AuditQuery<'a> {
    /// Only the records of this actor.
    pub actor: Option<Actor>,
    /// Only the records of this action.
    pub action: Option<&'a str>,
    /// Only the records of this resource.
    pub resource: Option<&'a str>,
    /// Only the records of this time or later.
    pub from: Option<OffsetDateTime>,
    /// Only the records of before this time.
    pub to: Option<OffsetDateTime>,
}

/// What an audit record says was done.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditRecord {
    /// What the actor did, the resource's kind and a verb, such as
    /// `staff.set_password`.
    pub action: &'static str,
    /// The identifier of the resource it concerned, as the API writes it.
    pub resource: String,
}

impl AuditRecord {
    /// The record of `action` on `resource`.
    #[must_use]
    pub fn new(action: &'static str, resource: &impl fmt::Display) -> Self {
        Self {
            action,
            resource: resource.to_string(),
        }
    }
}

/// A change of state that has an event type: the type, the identifier of
/// the resource, and its state after the change, which holds identifiers
/// and states, and no name.
#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    /// What changed.
    pub kind: EventType,
    /// The identifier of the resource that changed, as the API writes it.
    pub resource: String,
    /// The resource's state after the change.
    pub state: Value,
}

/// The types of the events an entry's record lists.
const OF_ADMISSION: [EventType; 3] = [
    EventType::EntryWaiting,
    EventType::EntryAdmitted,
    EventType::EntryRefused,
];

/// The events one transaction deletes at most, so that it holds its locks
/// briefly. Chosen, not measured.
const MAX_DELETED_AT_ONCE: i64 = 1000;

/// What a read of the event log found.
#[derive(Debug)]
pub struct ReadLog {
    /// The events after the position read after.
    pub events: Vec<RecordedEvent>,
    /// The position to read after next: that of the last event returned when
    /// the read is full, and otherwise of the log's last.
    pub position: EventPosition,
}

/// An event log that cannot be read after the position given.
#[derive(Debug, Error)]
pub enum LogReadError {
    /// Events after the position are deleted; the log's last is at the
    /// position given here.
    #[error("events after the position are deleted")]
    Expired(EventPosition),
    /// The database failed, or a stored actor is none of this release's.
    #[error("the database failed")]
    Database(#[from] sqlx::Error),
}

/// A change of state that an entry's record lists.
#[derive(Debug)]
pub struct RecordedAdmission {
    /// What changed.
    pub kind: EventType,
    /// When its change was made.
    pub occurred_at: OffsetDateTime,
    /// Who made the change.
    pub actor: Actor,
    /// The attempt it concerned, if one.
    pub attempt: Option<AttemptId>,
}

/// The columns of an admission record, as [`RecordedAdmission::read`] reads
/// them.
type AdmissionRow = (String, OffsetDateTime, String, Option<Uuid>, Option<String>);

impl RecordedAdmission {
    fn read(row: AdmissionRow) -> Result<Self, sqlx::Error> {
        let (kind, occurred_at, actor, actor_id, attempt) = row;
        Ok(Self {
            kind: kind
                .parse()
                .map_err(|error| sqlx::Error::Decode(Box::new(error)))?,
            occurred_at,
            actor: Actor::read(&actor, actor_id)?,
            attempt: attempt.map(AttemptId::from),
        })
    }
}

/// An event as the log holds it.
#[derive(Debug)]
pub struct RecordedEvent {
    /// Its position in the log.
    pub position: EventPosition,
    /// What changed.
    pub kind: EventType,
    /// When its change was made.
    pub occurred_at: OffsetDateTime,
    /// Who made the change.
    pub actor: Actor,
    /// The identifier of the resource that changed, as the API writes it.
    pub resource: String,
    /// The resource's state after the change.
    pub state: Value,
}

/// The columns of an event, as [`RecordedEvent::read`] reads them.
type EventRow = (
    i64,
    String,
    OffsetDateTime,
    String,
    Option<Uuid>,
    String,
    Value,
);

impl RecordedEvent {
    fn read(row: EventRow) -> Result<Self, sqlx::Error> {
        let (sequence, kind, occurred_at, actor, actor_id, resource, state) = row;
        Ok(Self {
            position: EventPosition::stored(sequence),
            kind: kind
                .parse()
                .map_err(|error| sqlx::Error::Decode(Box::new(error)))?,
            occurred_at,
            actor: Actor::read(&actor, actor_id)?,
            resource,
            state,
        })
    }
}

/// Writes `records`, the audit records of a change, and `events`, made by
/// `actor`, to the organisation `transaction` acts for. A candidate's
/// change has no audit record.
///
/// # Errors
///
/// Returns the database's error.
pub async fn write(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    actor: Actor,
    records: &[AuditRecord],
    events: &[Event],
) -> Result<(), sqlx::Error> {
    if !records.is_empty() {
        let ids: Vec<Uuid> = records
            .iter()
            .map(|_| AuditRecordId::generate().uuid())
            .collect();
        let times: Vec<OffsetDateTime> = ids.iter().copied().map(generated_at).collect();
        let actions: Vec<&str> = records.iter().map(|record| record.action).collect();
        let resources: Vec<&str> = records
            .iter()
            .map(|record| record.resource.as_str())
            .collect();
        sqlx::query(
            "INSERT INTO audit_records
               (organization_id, audit_record_id, recorded_at, actor, actor_id, action, resource)
             SELECT $1, id, recorded_at, $2, $3, action, resource
             FROM unnest($4::uuid[], $5::timestamptz[], $6::text[], $7::text[])
               AS record (id, recorded_at, action, resource)",
        )
        .bind(organization.uuid())
        .bind(actor.kind())
        .bind(actor.id())
        .bind(&ids)
        .bind(&times)
        .bind(&actions)
        .bind(&resources)
        .execute(&mut *transaction)
        .await?;
    }
    if !events.is_empty() {
        let kinds: Vec<&str> = events.iter().map(|event| event.kind.name()).collect();
        let resources: Vec<&str> = events.iter().map(|event| event.resource.as_str()).collect();
        let states: Vec<&Value> = events.iter().map(|event| &event.state).collect();
        sqlx::query(
            "INSERT INTO events (organization_id, type, actor, actor_id, resource, state)
             SELECT $1, type, $2, $3, resource, state
             FROM unnest($4::text[], $5::text[], $6::jsonb[]) WITH ORDINALITY
               AS event (type, resource, state, place)
             ORDER BY place",
        )
        .bind(organization.uuid())
        .bind(actor.kind())
        .bind(actor.id())
        .bind(&kinds)
        .bind(&resources)
        .bind(&states)
        .execute(&mut *transaction)
        .await?;
    }
    insert_admissions(transaction, organization, actor, events).await
}

/// Writes each of `events` that an entry's record lists, made by `actor`,
/// to the entry of the organisation `transaction` acts for.
async fn insert_admissions(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    actor: Actor,
    events: &[Event],
) -> Result<(), sqlx::Error> {
    let listed = || {
        events
            .iter()
            .filter(|event| OF_ADMISSION.contains(&event.kind))
    };
    if listed().next().is_none() {
        return Ok(());
    }
    let entries: Vec<Uuid> = listed()
        .map(|event| {
            let entry: EntryId = event.resource.parse().expect("the event names its entry");
            entry.uuid()
        })
        .collect();
    let kinds: Vec<&str> = listed().map(|event| event.kind.name()).collect();
    let attempts: Vec<Option<&str>> = listed()
        .map(|event| event.state["attempt"].as_str())
        .collect();
    sqlx::query(
        "INSERT INTO admission_records (organization_id, entry_id, type, actor, actor_id, attempt_id)
         SELECT $1, entry_id, type, $2, $3, attempt_id
         FROM unnest($4::uuid[], $5::text[], $6::text[]) AS record (entry_id, type, attempt_id)",
    )
    .bind(organization.uuid())
    .bind(actor.kind())
    .bind(actor.id())
    .bind(&entries)
    .bind(&kinds)
    .bind(&attempts)
    .execute(transaction)
    .await?;
    Ok(())
}

/// A page of the audit records of the organisation `transaction` acts for
/// that `query` limits it to, by identifier, so in the order they were
/// recorded, as `page` asks. The statement holds the conditions given alone,
/// so that its plan is one for them.
///
/// # Errors
///
/// Returns the database's error, or that an actor stored is none of this
/// release's.
pub async fn list(
    transaction: &mut PgConnection,
    query: &AuditQuery<'_>,
    page: PageRequest,
) -> Result<Vec<RecordedAudit>, sqlx::Error> {
    let mut statement = QueryBuilder::new(
        "SELECT audit_record_id, recorded_at, actor, actor_id, action, resource
         FROM audit_records WHERE true",
    );
    if let Some(after) = page.after() {
        statement.push(" AND audit_record_id > ").push_bind(after);
    }
    if let Some(actor) = query.actor {
        statement.push(" AND actor = ").push_bind(actor.kind());
        match actor.id() {
            Some(id) => statement.push(" AND actor_id = ").push_bind(id),
            None => statement.push(" AND actor_id IS NULL"),
        };
    }
    if let Some(action) = query.action {
        statement.push(" AND action = ").push_bind(action);
    }
    if let Some(resource) = query.resource {
        statement.push(" AND resource = ").push_bind(resource);
    }
    if let Some(from) = query.from {
        statement
            .push(" AND audit_record_id >= ")
            .push_bind(first_generated_at(from));
    }
    if let Some(to) = query.to {
        statement
            .push(" AND audit_record_id < ")
            .push_bind(first_generated_at(to));
    }
    let rows: Vec<(Uuid, OffsetDateTime, String, Option<Uuid>, String, String)> = statement
        .push(" ORDER BY audit_record_id LIMIT ")
        .push_bind(page.rows_to_fetch())
        .build_query_as()
        .fetch_all(transaction)
        .await?;
    rows.into_iter()
        .map(|(id, recorded_at, actor, actor_id, action, resource)| {
            Ok(RecordedAudit {
                id: AuditRecordId::from(id),
                recorded_at,
                actor: Actor::read(&actor, actor_id)?,
                action,
                resource,
            })
        })
        .collect()
}

/// Whether the trail of the organisation `transaction` acts for holds `record`
/// of `actor` from `since` or later.
///
/// # Errors
///
/// Returns the database's error.
pub async fn is_recorded_since(
    transaction: &mut PgConnection,
    actor: Actor,
    record: &AuditRecord,
    since: OffsetDateTime,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM audit_records
                        WHERE resource = $1 AND audit_record_id >= $2
                          AND action = $3 AND actor = $4 AND actor_id = $5)",
    )
    .bind(&record.resource)
    .bind(first_generated_at(since))
    .bind(record.action)
    .bind(actor.kind())
    .bind(actor.id())
    .fetch_one(transaction)
    .await
}

/// The events of the organisation `transaction` acts for after `after`, or
/// from the first kept without, at most `limit`, in the order they were
/// recorded. An event is left out while a transaction that may have recorded
/// one before it is open, so that a reader that has read to a position finds
/// no event before it later.
///
/// # Errors
///
/// Returns that events after `after` are deleted, or the database's error.
pub async fn list_events(
    transaction: &mut PgConnection,
    after: Option<EventPosition>,
    limit: u16,
) -> Result<ReadLog, LogReadError> {
    // Read before the events, as the function asks.
    let horizon: i64 = sqlx::query_scalar("SELECT provatia_event_horizon()")
        .fetch_one(&mut *transaction)
        .await?;
    let from = after.unwrap_or_default();
    let rows: Vec<EventRow> = sqlx::query_as(
        "SELECT sequence, type, occurred_at, actor, actor_id, resource, state FROM events
         WHERE sequence > $1 AND sequence <= $2
         ORDER BY sequence
         LIMIT $3",
    )
    .bind(from.sequence())
    .bind(horizon)
    .bind(i64::from(limit))
    .fetch_all(&mut *transaction)
    .await?;
    // Read after the events, so that none deleted meanwhile is missing from
    // them unnoticed.
    let (deleted_to, end): (i64, i64) = sqlx::query_as(
        "SELECT events_deleted_to,
                greatest(events_deleted_to, (SELECT max(sequence) FROM events WHERE sequence <= $1))
         FROM organizations",
    )
    .bind(horizon)
    .fetch_one(transaction)
    .await?;
    let end = EventPosition::stored(end);
    if after.is_some_and(|after| after < EventPosition::stored(deleted_to)) {
        return Err(LogReadError::Expired(end));
    }
    let events = rows
        .into_iter()
        .map(RecordedEvent::read)
        .collect::<Result<Vec<_>, _>>()?;
    let position = match events.last() {
        Some(last) if events.len() >= usize::from(limit) => last.position,
        _ => end.max(from),
    };
    Ok(ReadLog { events, position })
}

/// Deletes the events of `organization` recorded more than
/// [`EVENT_LIFETIME`] ago, the earliest first and none after one it keeps,
/// so that its log stays whole from its first event on.
///
/// # Errors
///
/// Returns the database's error; what was deleted before it stays deleted.
pub async fn delete_expired_events(
    pool: &PgPool,
    organization: OrganizationId,
) -> Result<(), sqlx::Error> {
    loop {
        let mut transaction = organization_transaction(pool, organization).await?;
        let deleted: i64 = sqlx::query_scalar(
            "WITH oldest AS MATERIALIZED (
                 SELECT ctid AS place, sequence, occurred_at FROM events
                 WHERE (SELECT occurred_at FROM events ORDER BY sequence LIMIT 1) < now() - $1
                 ORDER BY sequence LIMIT $2
             ), expired AS MATERIALIZED (
                 SELECT place, bool_and(occurred_at < now() - $1) OVER (ORDER BY sequence) AS deletable
                 FROM oldest
             ), deleted AS (
                 DELETE FROM events
                 WHERE ctid = ANY (ARRAY(SELECT place FROM expired WHERE deletable))
                 RETURNING sequence
             ), moved AS (
                 UPDATE organizations SET events_deleted_to = last.sequence
                 FROM (SELECT max(sequence) AS sequence FROM deleted) AS last
                 WHERE last.sequence IS NOT NULL
             )
             SELECT count(*) FROM deleted",
        )
        .bind(EVENT_LIFETIME)
        .bind(MAX_DELETED_AT_ONCE)
        .fetch_one(&mut *transaction)
        .await?;
        transaction.commit().await?;
        if deleted < MAX_DELETED_AT_ONCE {
            return Ok(());
        }
    }
}

/// When the first event of the organisation `transaction` acts for is to be
/// deleted, or, when it has none, the earliest that one recorded from now on
/// is.
///
/// # Errors
///
/// Returns the database's error.
pub async fn load_first_event_expiry(
    transaction: &mut PgConnection,
) -> Result<OffsetDateTime, sqlx::Error> {
    let first: Option<OffsetDateTime> =
        sqlx::query_scalar("SELECT occurred_at FROM events ORDER BY sequence LIMIT 1")
            .fetch_optional(transaction)
            .await?;
    Ok(first.unwrap_or_else(OffsetDateTime::now_utc) + EVENT_LIFETIME)
}

/// When `entry`, of the organisation `transaction` acts for, waited, was
/// admitted, and was refused, in the order it did.
///
/// # Errors
///
/// Returns the database's error, or that a stored actor is none of this
/// release's.
pub async fn list_admissions(
    transaction: &mut PgConnection,
    entry: EntryId,
) -> Result<Vec<RecordedAdmission>, sqlx::Error> {
    let rows: Vec<AdmissionRow> = sqlx::query_as(
        "SELECT type, occurred_at, actor, actor_id, attempt_id FROM admission_records
         WHERE entry_id = $1 ORDER BY sequence",
    )
    .bind(entry.uuid())
    .fetch_all(transaction)
    .await?;
    rows.into_iter().map(RecordedAdmission::read).collect()
}

/// When each of `entries`, of the organisation `transaction` acts for, last
/// began to wait for admission, by entry; one that never did is left out.
///
/// # Errors
///
/// Returns the database's error.
pub async fn list_waiting_since(
    transaction: &mut PgConnection,
    entries: &[EntryId],
) -> Result<HashMap<EntryId, OffsetDateTime>, sqlx::Error> {
    let entries: Vec<Uuid> = entries.iter().map(|entry| entry.uuid()).collect();
    let rows: Vec<(Uuid, OffsetDateTime)> = sqlx::query_as(
        "SELECT DISTINCT ON (entry_id) entry_id, occurred_at FROM admission_records
         WHERE entry_id = ANY($1) AND type = 'entry.waiting'
         ORDER BY entry_id, sequence DESC",
    )
    .bind(&entries)
    .fetch_all(transaction)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(entry, since)| (EntryId::from(entry), since))
        .collect())
}

/// The time a UUIDv7 `id` holds, to the millisecond: an audit record's
/// time, so that the trail's order by identifier is the order of its
/// times.
fn generated_at(id: Uuid) -> OffsetDateTime {
    let (seconds, nanoseconds) = id
        .get_timestamp()
        .expect("an identifier is a UUIDv7, which holds a time")
        .to_unix();
    OffsetDateTime::from_unix_timestamp(
        i64::try_from(seconds).expect("a UUIDv7's seconds fit an i64"),
    )
    .expect("a UUIDv7's time is one OffsetDateTime holds")
        + time::Duration::nanoseconds(i64::from(nanoseconds))
}

/// The first identifier a UUIDv7 generated at `time` or later has: every
/// audit record of that time and after has it or a greater one, and every
/// one before a lesser. A UUIDv7 holds its time in milliseconds, so one that
/// falls between two is of the second. A time before 1970 or after the year
/// 10889, which no identifier holds, gives the first or the last.
fn first_generated_at(time: OffsetDateTime) -> Uuid {
    let nanoseconds = time.unix_timestamp_nanos().max(0);
    let milliseconds = u128::try_from(nanoseconds)
        .expect("it is not negative")
        .div_ceil(1_000_000);
    // The time is the first 48 bits of the 128.
    Uuid::from_u128(milliseconds.min((1 << 48) - 1) << 80)
}
