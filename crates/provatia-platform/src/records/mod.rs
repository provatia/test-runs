//! The audit records and events of an organisation, which the change they
//! describe writes in its own transaction, so that each exists exactly when
//! its change took effect, and the reading of both. An event is deleted
//! [`EVENT_LIFETIME`] after it was recorded, an audit record never. The
//! module owns the tables `audit_records`, `events`, and
//! `admission_records`.

pub(crate) mod audit;
pub mod event_type;
pub(crate) mod events;
pub(crate) mod field_change;
pub mod unconfirmed;

use std::collections::HashMap;
use std::fmt;

use provatia_api::{EVENT_LIFETIME, EventPosition, PageRequest};
use provatia_kernel_client::AttemptId;
use serde::{Serialize, Serializer};
use serde_json::Value;
use sqlx::postgres::PgRow;
use sqlx::types::Json;
use sqlx::{FromRow, PgConnection, PgPool, QueryBuilder, Row};
use thiserror::Error;
use time::{Duration, OffsetDateTime};
use utoipa::ToSchema;
use uuid::{ContextV7, Timestamp, Uuid};

use self::event_type::EventType;
use self::field_change::FieldChange;
use crate::database::{organization_transaction, read_time};
use crate::id::{AuditRecordId, EntryId, OrganizationId, PlatformCredentialId, StaffMemberId};
use crate::kernel::HeldIdentifier;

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

    /// The actor of the kind `kind` with the identifier `id`, as a row holds
    /// them.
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

impl FromRow<'_, PgRow> for Actor {
    /// The actor that the columns `actor` and `actor_id` hold.
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        Self::read(row.try_get("actor")?, row.try_get("actor_id")?)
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
    pub(crate) const fn kind(self) -> &'static str {
        Actor::from_staff(self).kind()
    }

    /// The actor's identifier.
    pub(crate) const fn uuid(self) -> Uuid {
        match self {
            Self::StaffMember(staff_member) => staff_member.uuid(),
            Self::PlatformCredential(credential) => credential.uuid(),
        }
    }

    /// The actor of the kind `kind` with the identifier `id`, as a row holds
    /// them.
    ///
    /// # Errors
    ///
    /// Returns a decode error when the kind is none of a staff actor's.
    pub(crate) fn read(kind: &str, id: Uuid) -> Result<Self, sqlx::Error> {
        match Actor::read(kind, Some(id))? {
            Actor::StaffMember(staff_member) => Ok(Self::StaffMember(staff_member)),
            Actor::PlatformCredential(credential) => Ok(Self::PlatformCredential(credential)),
            Actor::Candidate | Actor::Operator | Actor::AssessmentPlatform => Err(
                sqlx::Error::Decode(format!("the actor {kind} is no staff actor").into()),
            ),
        }
    }
}

impl FromRow<'_, PgRow> for StaffActor {
    /// The actor that the columns `actor` and `actor_id` hold.
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        Self::read(row.try_get("actor")?, row.try_get("actor_id")?)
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
#[derive(Debug, Serialize, ToSchema, sqlx::FromRow)]
#[schema(as = AuditRecord)]
pub(crate) struct RecordedAudit {
    /// Its identifier.
    #[sqlx(rename = "audit_record_id")]
    pub(crate) id: AuditRecordId,
    /// When its change was made, or was asked for where the kernel's answer
    /// was lost.
    #[serde(with = "time::serde::rfc3339")]
    pub(crate) recorded_at: OffsetDateTime,
    /// Who made it: the identifier of a staff member or of a platform
    /// credential, or `operator` for a command of the operator.
    #[sqlx(flatten)]
    #[schema(value_type = String)]
    pub(crate) actor: Actor,
    /// What the actor did, the resource's kind and a verb, such as
    /// `entry.admit`.
    pub(crate) action: String,
    /// The identifier of the resource it concerned.
    pub(crate) resource: String,
    /// The fields it changed, of a change to an examination or to the
    /// additional time of an entry.
    #[sqlx(json(nullable))]
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    pub(crate) changes: Option<Vec<FieldChange>>,
}

/// The audit records a list is limited to: each field given limits it.
#[derive(Debug, Default)]
pub(crate) struct AuditQuery<'a> {
    /// Only the records of this actor.
    pub(crate) actor: Option<Actor>,
    /// Only the records of this action.
    pub(crate) action: Option<&'a str>,
    /// Only the records of this resource.
    pub(crate) resource: Option<&'a str>,
    /// Only the records of this time or later.
    pub(crate) from: Option<OffsetDateTime>,
    /// Only the records of before this time.
    pub(crate) to: Option<OffsetDateTime>,
}

/// What an audit record says was done.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditRecord {
    /// What the actor did, the resource's kind and a verb, such as
    /// `staff.set_password`.
    pub(crate) action: &'static str,
    /// The identifier of the resource it concerned, as the API writes it.
    pub(crate) resource: String,
    /// The fields it changed, of an action whose record names them.
    pub(crate) changes: Option<Vec<FieldChange>>,
    /// When it was asked for, of a change whose answer from the kernel may
    /// have been lost; without it, the record holds the time of the
    /// transaction that writes it.
    asked_at: Option<OffsetDateTime>,
}

impl AuditRecord {
    /// The record of `action` on `resource`.
    #[must_use]
    pub fn new(action: &'static str, resource: &impl fmt::Display) -> Self {
        Self {
            action,
            resource: resource.to_string(),
            changes: None,
            asked_at: None,
        }
    }

    /// The record, holding the time `at`, when it was asked for.
    pub(crate) fn asked_at(self, at: OffsetDateTime) -> Self {
        Self {
            asked_at: Some(at),
            ..self
        }
    }

    /// The record, naming `changes`.
    pub(crate) fn naming(self, changes: Vec<FieldChange>) -> Self {
        Self {
            changes: Some(changes),
            ..self
        }
    }
}

/// A change of state that has an event type: the type, the identifier of
/// the resource, and its state after the change, which holds identifiers
/// and states, and no name.
#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    /// What changed.
    pub(crate) kind: EventType,
    /// The identifier of the resource that changed, as the API writes it.
    pub(crate) resource: String,
    /// The resource's state after the change.
    pub(crate) state: Value,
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

/// How long an audit record stands for what its actor repeats, where the
/// trail says that it was done and not how often: a page asks for a question
/// twice, a marker takes many responses to one, and a client asks again and
/// again for what its scopes do not give.
const STANDS_FOR: Duration = Duration::HOUR;

/// What a read of the event log found.
#[derive(Debug)]
pub(crate) struct ReadLog {
    /// The events after the position read after.
    pub(crate) events: Vec<RecordedEvent>,
    /// The position to read after next: that of the last event returned when
    /// the read is full, and otherwise of the log's last.
    pub(crate) position: EventPosition,
}

/// An event log that cannot be read after the position given.
#[derive(Debug, Error)]
pub(crate) enum LogReadError {
    /// Events after the position are deleted; the log's last is at the
    /// position given here.
    #[error("events after the position are deleted")]
    Expired(EventPosition),
    /// The database failed, or a stored actor is none of this release's.
    #[error("the database failed")]
    Database(#[from] sqlx::Error),
}

/// A change of state that an entry's record lists.
#[derive(Debug, sqlx::FromRow)]
pub(crate) struct RecordedAdmission {
    /// What changed.
    #[sqlx(rename = "type")]
    pub(crate) kind: EventType,
    /// When its change was made.
    pub(crate) occurred_at: OffsetDateTime,
    /// Who made the change.
    #[sqlx(flatten)]
    pub(crate) actor: Actor,
    /// The attempt it concerned, if one.
    #[sqlx(rename = "attempt_id", try_from = "HeldIdentifier")]
    pub(crate) attempt: Option<AttemptId>,
}

/// An event as the log holds it.
#[derive(Debug, sqlx::FromRow)]
pub(crate) struct RecordedEvent {
    /// Its position in the log.
    #[sqlx(rename = "sequence")]
    pub(crate) position: EventPosition,
    /// What changed.
    #[sqlx(rename = "type")]
    pub(crate) kind: EventType,
    /// When its change was made.
    pub(crate) occurred_at: OffsetDateTime,
    /// Who made the change.
    #[sqlx(flatten)]
    pub(crate) actor: Actor,
    /// The identifier of the resource that changed, as the API writes it.
    pub(crate) resource: String,
    /// The resource's state after the change.
    pub(crate) state: Value,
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
        let now = read_time(&mut *transaction).await?;
        let in_order = ContextV7::new();
        let ids: Vec<AuditRecordId> = records
            .iter()
            .map(|record| identifier_at(record.asked_at.unwrap_or(now), &in_order))
            .collect();
        let times: Vec<OffsetDateTime> = ids.iter().map(|id| generated_at(id.uuid())).collect();
        let actions: Vec<&str> = records.iter().map(|record| record.action).collect();
        let resources: Vec<&str> = records
            .iter()
            .map(|record| record.resource.as_str())
            .collect();
        let changes: Vec<_> = records
            .iter()
            .map(|record| record.changes.as_ref().map(Json))
            .collect();
        sqlx::query(
            "INSERT INTO audit_records
               (organization_id, audit_record_id, recorded_at, actor, actor_id, action, resource,
                changes)
             SELECT $1, id, recorded_at, $2, $3, action, resource, changes
             FROM unnest($4::uuid[], $5::timestamptz[], $6::text[], $7::text[], $8::jsonb[])
               AS record (id, recorded_at, action, resource, changes)",
        )
        .bind(organization)
        .bind(actor.kind())
        .bind(actor.id())
        .bind(&ids)
        .bind(&times)
        .bind(&actions)
        .bind(&resources)
        .bind(&changes)
        .execute(&mut *transaction)
        .await?;
    }
    if !events.is_empty() {
        let kinds: Vec<EventType> = events.iter().map(|event| event.kind).collect();
        let resources: Vec<&str> = events.iter().map(|event| event.resource.as_str()).collect();
        let states: Vec<&Value> = events.iter().map(|event| &event.state).collect();
        sqlx::query(
            "INSERT INTO events (organization_id, type, actor, actor_id, resource, state)
             SELECT $1, type, $2, $3, resource, state
             FROM unnest($4::text[], $5::text[], $6::jsonb[]) WITH ORDINALITY
               AS event (type, resource, state, place)
             ORDER BY place",
        )
        .bind(organization)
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
    let entries: Vec<EntryId> = listed()
        .map(|event| event.resource.parse().expect("the event names its entry"))
        .collect();
    let kinds: Vec<EventType> = listed().map(|event| event.kind).collect();
    let attempts: Vec<Option<&str>> = listed()
        .map(|event| event.state["attempt"].as_str())
        .collect();
    sqlx::query(
        "INSERT INTO admission_records (organization_id, entry_id, type, actor, actor_id, attempt_id)
         SELECT $1, entry_id, type, $2, $3, attempt_id
         FROM unnest($4::uuid[], $5::text[], $6::text[]) AS record (entry_id, type, attempt_id)",
    )
    .bind(organization)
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
/// recorded, as `page` asks, or all of them without one. The statement holds
/// the conditions given alone, so that its plan is one for them.
///
/// # Errors
///
/// Returns the database's error, or that an actor stored is none of this
/// release's.
pub(crate) async fn list(
    transaction: &mut PgConnection,
    query: &AuditQuery<'_>,
    page: Option<PageRequest>,
) -> Result<Vec<RecordedAudit>, sqlx::Error> {
    let mut statement = QueryBuilder::new(
        "SELECT audit_record_id, recorded_at, actor, actor_id, action, resource, changes
         FROM audit_records WHERE true",
    );
    if let Some(after) = page.and_then(PageRequest::after) {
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
    statement
        .push(" ORDER BY audit_record_id LIMIT ")
        .push_bind(page.map(PageRequest::rows_to_fetch))
        .build_query_as()
        .fetch_all(transaction)
        .await
}

/// Of each of `resources`, content versions and roots, that the audit trail
/// says was stored, the name of the staff member who stored it, if one did
/// who is not removed.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn list_storers(
    transaction: &mut PgConnection,
    resources: &[String],
) -> Result<HashMap<String, Option<String>>, sqlx::Error> {
    let stored: Vec<(String, Option<String>)> = sqlx::query_as(
        "SELECT record.resource, member.display_name FROM audit_records AS record
         LEFT JOIN staff_members AS member
           ON member.organization_id = record.organization_id
          AND member.staff_member_id = record.actor_id AND record.actor = 'staff_member'
         WHERE record.resource = ANY($1)
           AND record.action IN ('content.write', 'content.assemble', 'content.import')",
    )
    .bind(resources)
    .fetch_all(transaction)
    .await?;
    Ok(stored.into_iter().collect())
}

/// Whether the trail of the organisation `transaction` acts for holds a record
/// like `record`, of `actor` and not older than [`STANDS_FOR`], which stands
/// for it. Of two requests at the same moment neither sees the record of the
/// other, and each leaves its own.
///
/// # Errors
///
/// Returns the database's error.
pub async fn is_recorded_already(
    transaction: &mut PgConnection,
    actor: Actor,
    record: &AuditRecord,
) -> Result<bool, sqlx::Error> {
    let since = read_time(&mut *transaction).await? - STANDS_FOR;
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
/// no event before it later. Each statement of `transaction` sees what
/// committed before it: a snapshot would lack an event committed since that
/// the horizon counts as read.
///
/// # Errors
///
/// Returns that events after `after` are deleted, or the database's error.
pub(crate) async fn list_events(
    transaction: &mut PgConnection,
    after: Option<EventPosition>,
    limit: u16,
) -> Result<ReadLog, LogReadError> {
    // Read before the events, as the function asks.
    let horizon: i64 = sqlx::query_scalar("SELECT provatia_event_horizon()")
        .fetch_one(&mut *transaction)
        .await?;
    let from = after.unwrap_or_default();
    let events: Vec<RecordedEvent> = sqlx::query_as(
        "SELECT sequence, type, occurred_at, actor, actor_id, resource, state FROM events
         WHERE sequence > $1 AND sequence <= $2
         ORDER BY sequence
         LIMIT $3",
    )
    .bind(from)
    .bind(horizon)
    .bind(i64::from(limit))
    .fetch_all(&mut *transaction)
    .await?;
    // Read after the events, so that none deleted meanwhile is missing from
    // them unnoticed.
    let (deleted_to, end): (EventPosition, EventPosition) = sqlx::query_as(
        "SELECT events_deleted_to,
                greatest(events_deleted_to, (SELECT max(sequence) FROM events WHERE sequence <= $1))
         FROM organizations",
    )
    .bind(horizon)
    .fetch_one(transaction)
    .await?;
    if after.is_some_and(|after| after < deleted_to) {
        return Err(LogReadError::Expired(end));
    }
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
pub(crate) async fn delete_expired_events(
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
pub(crate) async fn load_first_event_expiry(
    transaction: &mut PgConnection,
) -> Result<OffsetDateTime, sqlx::Error> {
    let first: OffsetDateTime = sqlx::query_scalar(
        "SELECT coalesce((SELECT occurred_at FROM events ORDER BY sequence LIMIT 1), now())",
    )
    .fetch_one(transaction)
    .await?;
    Ok(first + EVENT_LIFETIME)
}

/// When `entry`, of the organisation `transaction` acts for, waited, was
/// admitted, and was refused, in the order it did.
///
/// # Errors
///
/// Returns the database's error, or that a stored actor is none of this
/// release's.
pub(crate) async fn list_admissions(
    transaction: &mut PgConnection,
    entry: EntryId,
) -> Result<Vec<RecordedAdmission>, sqlx::Error> {
    sqlx::query_as(
        "SELECT type, occurred_at, actor, actor_id, attempt_id FROM admission_records
         WHERE entry_id = $1 ORDER BY sequence",
    )
    .bind(entry)
    .fetch_all(transaction)
    .await
}

/// A refusal of an entry, of an invigilator or of the end of admission.
#[derive(Debug, sqlx::FromRow)]
pub(crate) struct RecordedRefusal {
    #[sqlx(rename = "entry_id")]
    pub(crate) entry: EntryId,
    /// When.
    pub(crate) occurred_at: OffsetDateTime,
    /// Who refused it.
    #[sqlx(flatten)]
    pub(crate) actor: Actor,
}

/// Every refusal of one of `entries`, of the organisation `transaction` acts
/// for.
pub(crate) async fn list_refusals(
    transaction: &mut PgConnection,
    entries: &[EntryId],
) -> Result<Vec<RecordedRefusal>, sqlx::Error> {
    sqlx::query_as(
        "SELECT entry_id, occurred_at, actor, actor_id FROM admission_records
         WHERE entry_id = ANY($1) AND type = 'entry.refused'",
    )
    .bind(entries)
    .fetch_all(transaction)
    .await
}

/// When each of `entries`, of the organisation `transaction` acts for, last
/// began to wait for admission, by entry; one that never did is left out.
pub(crate) async fn list_waiting_since(
    transaction: &mut PgConnection,
    entries: &[EntryId],
) -> Result<HashMap<EntryId, OffsetDateTime>, sqlx::Error> {
    let rows: Vec<(EntryId, OffsetDateTime)> = sqlx::query_as(
        "SELECT DISTINCT ON (entry_id) entry_id, occurred_at FROM admission_records
         WHERE entry_id = ANY($1) AND type = 'entry.waiting'
         ORDER BY entry_id, sequence DESC",
    )
    .bind(entries)
    .fetch_all(transaction)
    .await?;
    Ok(rows.into_iter().collect())
}

/// The identifier of an audit record of what was asked for at `at`, the
/// database's time and not that of this computer, so that the records of every
/// instance stand in one order: later than each of the same time that
/// `in_order` made before it.
fn identifier_at(at: OffsetDateTime, in_order: &ContextV7) -> AuditRecordId {
    let seconds = u64::try_from(at.unix_timestamp()).expect("the database's time is after 1970");
    let made = Timestamp::from_unix(in_order, seconds, at.nanosecond());
    Uuid::new_v7(made).into()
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
        + Duration::nanoseconds(i64::from(nanoseconds))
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
