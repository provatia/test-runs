//! The event log: through it clients learn what changed in the kernel.
//!
//! An event is recorded in the transaction of the change it describes, so it
//! exists if and only if the change took effect. A client reads a tenant's
//! events after a position, in the order they were recorded, and may wait
//! for the next.

use std::time::Duration;

use axum::Json;
use axum::extract::Query;
use axum::extract::rejection::QueryRejection;
use provatia_api::{EventPosition, EventPositionKey};
use serde::de::value::{Error as ValueError, StrDeserializer};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use time::OffsetDateTime;
use tokio::time::Instant;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::api::problem::{ApiCredentialProblems, ApiError, Code, Invalid, Problem};
use crate::api::separated::separated;
use crate::database::notifications::Subject;
use crate::database::{Transaction, tenant_transaction};
use crate::id::{AttemptId, ContentId, ContentKind, CredentialId, DeliveryId, ResultId, TenantId};
use crate::tenancy;
use crate::tenancy::authentication::Credential;
use crate::tenancy::scope::Scope;
use provatia_api::parameter;

/// How often a waiting request looks again for an event committed but still
/// behind the visibility horizon.
const HORIZON_RETRY_INTERVAL: Duration = Duration::from_millis(100);

/// Why a position given to read after is refused.
const NOT_A_POSITION: &str = "is not a position this log returned";

/// What an event records.
#[derive(Debug, Serialize, Deserialize, ToSchema, sqlx::Type)]
#[sqlx(type_name = "text")]
pub(crate) enum EventType {
    /// A version of an item, a test, a section, or a stimulus was created.
    #[serde(rename = "content.versioned")]
    #[sqlx(rename = "content.versioned")]
    ContentVersioned,
    /// An item, a test, a section, or a stimulus was deleted, with every
    /// version.
    #[serde(rename = "content.deleted")]
    #[sqlx(rename = "content.deleted")]
    ContentDeleted,
    /// A delivery was created.
    #[serde(rename = "delivery.created")]
    #[sqlx(rename = "delivery.created")]
    DeliveryCreated,
    /// A delivery's title, review policy, end, schedule, or keys of Safe Exam
    /// Browser were changed.
    #[serde(rename = "delivery.updated")]
    #[sqlx(rename = "delivery.updated")]
    DeliveryUpdated,
    /// A delivery was closed.
    #[serde(rename = "delivery.closed")]
    #[sqlx(rename = "delivery.closed")]
    DeliveryClosed,
    /// The rescoring of a delivery ended: every completed attempt reflects
    /// its replacements.
    #[serde(rename = "delivery.rescored")]
    #[sqlx(rename = "delivery.rescored")]
    DeliveryRescored,
    /// A client deleted a delivery: it and its attempts are no longer
    /// retrievable, and their data is being removed.
    #[serde(rename = "delivery.deleted")]
    #[sqlx(rename = "delivery.deleted")]
    DeliveryDeleted,
    /// The data of a deleted delivery and of its attempts was removed.
    #[serde(rename = "delivery.removed")]
    #[sqlx(rename = "delivery.removed")]
    DeliveryRemoved,
    /// An attempt was started.
    #[serde(rename = "attempt.started")]
    #[sqlx(rename = "attempt.started")]
    AttemptStarted,
    /// A client suspended an attempt, or the kernel did at a request from
    /// outside Safe Exam Browser.
    #[serde(rename = "attempt.suspended")]
    #[sqlx(rename = "attempt.suspended")]
    AttemptSuspended,
    /// A client resumed a suspended attempt.
    #[serde(rename = "attempt.resumed")]
    #[sqlx(rename = "attempt.resumed")]
    AttemptResumed,
    /// An attempt was completed.
    #[serde(rename = "attempt.completed")]
    #[sqlx(rename = "attempt.completed")]
    AttemptCompleted,
    /// A client erased a candidate: the candidate's attempts are no longer
    /// retrievable, and their data is being removed.
    #[serde(rename = "candidate.erased")]
    #[sqlx(rename = "candidate.erased")]
    CandidateErased,
    /// The data of an erasure's attempts was removed.
    #[serde(rename = "candidate.removed")]
    #[sqlx(rename = "candidate.removed")]
    CandidateRemoved,
    /// The result of a completed attempt was created.
    #[serde(rename = "result.created")]
    #[sqlx(rename = "result.created")]
    ResultCreated,
    /// A result gained a revision that did not make it final.
    #[serde(rename = "result.revised")]
    #[sqlx(rename = "result.revised")]
    ResultRevised,
    /// A result became final: no outcome awaits an external score.
    #[serde(rename = "result.finalized")]
    #[sqlx(rename = "result.finalized")]
    ResultFinalized,
}

impl EventType {
    /// The event type named `name`, if it names one.
    fn named(name: &str) -> Option<Self> {
        Self::deserialize(StrDeserializer::<ValueError>::new(name)).ok()
    }
}

/// The kind of actor that caused an event.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum EventActor {
    /// A client, with the API credential named.
    Credential {
        /// The credential.
        credential: CredentialId,
    },
    /// The candidate of the attempt.
    Candidate,
    /// The kernel, acting on its own, as when a time limit elapses.
    Kernel,
}

impl Credential {
    /// The credential as the actor of an event.
    #[must_use]
    pub(crate) fn actor(&self) -> EventActor {
        EventActor::Credential {
            credential: self.id,
        }
    }
}

impl EventActor {
    /// The actor as stored: its kind, and the credential it names.
    pub(crate) fn stored(self) -> (ActorKind, Option<Uuid>) {
        match self {
            EventActor::Credential { credential } => {
                (ActorKind::Credential, Some(credential.uuid()))
            }
            EventActor::Candidate => (ActorKind::Candidate, None),
            EventActor::Kernel => (ActorKind::Kernel, None),
        }
    }

    /// The actor stored as `kind` and `credential`, if the two agree.
    pub(crate) fn from_stored(kind: ActorKind, credential: Option<Uuid>) -> Option<Self> {
        match (kind, credential) {
            (ActorKind::Credential, Some(credential)) => Some(EventActor::Credential {
                credential: CredentialId::from(credential),
            }),
            (ActorKind::Candidate, None) => Some(EventActor::Candidate),
            (ActorKind::Kernel, None) => Some(EventActor::Kernel),
            _ => None,
        }
    }
}

/// The resource an event concerns.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Resource {
    Content(ContentId),
    Delivery(DeliveryId),
    Attempt(AttemptId),
    Result(ResultId),
    /// A candidate, whose identifier no event holds.
    Candidate,
}

impl Resource {
    fn resource_type(self) -> ResourceType {
        match self {
            Resource::Content(id) => match id.kind {
                ContentKind::Item => ResourceType::Item,
                ContentKind::Test => ResourceType::Test,
                ContentKind::Section => ResourceType::Section,
                ContentKind::Stimulus => ResourceType::Stimulus,
            },
            Resource::Delivery(_) => ResourceType::Delivery,
            Resource::Attempt(_) => ResourceType::Attempt,
            Resource::Result(_) => ResourceType::Result,
            Resource::Candidate => ResourceType::Candidate,
        }
    }

    /// The UUID the database holds for the resource, which a candidate
    /// does not have.
    fn uuid(self) -> Option<Uuid> {
        match self {
            Resource::Content(id) => Some(id.uuid),
            Resource::Delivery(id) => Some(id.uuid()),
            Resource::Attempt(id) => Some(id.uuid()),
            Resource::Result(id) => Some(id.uuid()),
            Resource::Candidate => None,
        }
    }
}

/// An event to record.
#[derive(Debug)]
pub(crate) struct NewEvent {
    /// What it records.
    pub(crate) kind: EventType,
    /// Who caused it.
    pub(crate) actor: EventActor,
    /// The resource it concerns.
    pub(crate) resource: Resource,
    /// The resource's state after the change, in the form the API serves,
    /// since the log serves every event as it was recorded. It holds no
    /// candidate identifier, response, file, comment, or PNP document.
    pub(crate) state: Value,
    /// Whether it concerns a preview attempt: the attempt, or its result.
    pub(crate) preview: bool,
}

/// Records `event` of `tenant` in `transaction`, so that it exists if and
/// only if the transaction commits, and wakes the tenant's waiting readers
/// when it does.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn insert(
    transaction: &mut Transaction,
    tenant: TenantId,
    event: NewEvent,
) -> Result<(), sqlx::Error> {
    insert_all(transaction, tenant, [event]).await
}

/// Records each of `events`, in their order, as [`insert`] records one, in
/// one statement.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn insert_all(
    transaction: &mut Transaction,
    tenant: TenantId,
    events: impl IntoIterator<Item = NewEvent>,
) -> Result<(), sqlx::Error> {
    let mut kinds = Vec::new();
    let mut actors = Vec::new();
    let mut credentials = Vec::new();
    let mut resource_types = Vec::new();
    let mut resources = Vec::new();
    let mut states = Vec::new();
    let mut previews = Vec::new();
    for event in events {
        let (actor, credential) = event.actor.stored();
        kinds.push(event.kind);
        actors.push(actor);
        credentials.push(credential);
        resource_types.push(event.resource.resource_type());
        resources.push(event.resource.uuid());
        states.push(event.state);
        previews.push(event.preview);
    }
    if kinds.is_empty() {
        return Ok(());
    }
    sqlx::query(
        "INSERT INTO events (tenant_id, type, actor, credential_id, resource_type, resource_id, state, preview)
         SELECT $1, type, actor, credential_id, resource_type, resource_id, state, preview
         FROM unnest($2::text[], $3::text[], $4::uuid[], $5::text[], $6::uuid[], $7::jsonb[], $8::boolean[])
              WITH ORDINALITY AS recorded (type, actor, credential_id, resource_type, resource_id, state, preview, place)
         ORDER BY place",
    )
    .bind(tenant.uuid())
    .bind(kinds)
    .bind(actors)
    .bind(credentials)
    .bind(resource_types)
    .bind(resources)
    .bind(states)
    .bind(previews)
    .execute(&mut **transaction)
    .await?;
    transaction.notify_after_commit(Subject::Events(tenant));
    Ok(())
}

/// The position to read after, the types wanted, and how long to wait.
#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct EventQuery {
    /// The position of the last event read; the log's beginning when
    /// omitted.
    #[param(nullable = false)]
    after: Option<String>,
    /// The event types wanted, separated by commas; every type when
    /// omitted.
    #[param(nullable = false)]
    types: Option<String>,
    /// At most this many events, from 1 to 100; 100 when omitted.
    #[param(value_type = Option<u16>, nullable = false, minimum = 1, maximum = 100)]
    limit: Option<String>,
    /// How many seconds to wait, up to 55, when no event follows the
    /// position; the request returns at once when omitted or 0.
    #[param(value_type = Option<u32>, nullable = false, minimum = 0, maximum = 55)]
    wait: Option<String>,
}

impl EventQuery {
    /// The read requested, its position decrypted with `key`, or a problem
    /// naming each invalid parameter.
    fn validate(self, key: &EventPositionKey) -> Result<LogRead, ApiError> {
        let after = self
            .after
            .as_deref()
            .map(|after| {
                key.read(after)
                    .ok_or_else(|| Invalid::field("after", NOT_A_POSITION))
            })
            .transpose();
        let types = self.types.as_deref().map(|types| {
            separated(types, EventType::named, "event types")
                .map_err(|detail| Invalid::field("types", detail))
        });
        let types = types.transpose();
        let limit = parameter::limit(self.limit.as_deref()).map_err(Invalid::from);
        let wait = parameter::wait(self.wait.as_deref()).map_err(Invalid::from);
        match (after, types, limit, wait) {
            (Ok(after), Ok(types), Ok(limit), Ok(wait)) => Ok(LogRead {
                after,
                types,
                limit: i64::from(limit),
                wait,
            }),
            (after, types, limit, wait) => Err(ApiError::invalid_request(
                [after.err(), types.err(), limit.err(), wait.err()]
                    .into_iter()
                    .flatten()
                    .collect(),
            )),
        }
    }
}

/// A read of the log: the events after the position given, and the
/// position to read after next.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct EventPage {
    /// The events, in the order they were recorded.
    data: Vec<Event>,
    /// The position to read after next, that of the last event the read
    /// examined: the last returned when the read returns its `limit`, and
    /// otherwise the last visible event, whether or not its type was asked
    /// for.
    position: String,
}

/// An event of the log.
#[derive(Debug, Serialize, ToSchema)]
struct Event {
    /// The event's position in the log, after which a later read starts.
    position: String,
    /// What it records.
    #[serde(rename = "type")]
    kind: EventType,
    /// When it was recorded.
    #[serde(with = "time::serde::rfc3339")]
    occurred_at: OffsetDateTime,
    /// Who caused it.
    actor: EventActor,
    /// The resource it concerns.
    resource: EventResource,
    /// The resource's state after the change.
    #[schema(value_type = Object)]
    state: Value,
    /// Whether it concerns a preview attempt: the attempt, or its result.
    preview: bool,
}

/// The resource an event concerns.
#[derive(Debug, Serialize, ToSchema)]
struct EventResource {
    /// Its type.
    #[serde(rename = "type")]
    kind: ResourceType,
    /// Its identifier, which a candidate's has not.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    id: Option<String>,
}

#[utoipa::path(
    get,
    path = "/events",
    operation_id = "list_events",
    tag = "events",
    summary = "Read the event log",
    description = "The tenant's events after a position, in the order they were recorded, none omitted. An event is \
                   kept for 90 days. With `wait`, a read that finds no later event stays open until one is \
                   recorded or the wait elapses.",
    params(EventQuery),
    responses(
        (status = 200, description = "The events after the position", body = EventPage),
        (status = 400, description = "The query cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 410, description = "Events after the position are deleted; `position` is the one to read after once the resources are read again: `position_expired`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "A parameter is invalid: `invalid_request`", body = Problem, content_type = "application/problem+json"),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["events:read"])),
)]
pub(crate) async fn list(
    credential: Credential,
    query: Result<Query<EventQuery>, QueryRejection>,
) -> Result<Json<EventPage>, ApiError> {
    credential.require(Scope::EventsRead)?;
    let query = query?.0;
    // The state of each read is freed before the wait, as a candidate's
    // request for the state frees it.
    let key = Box::pin(position_key(&credential)).await?;
    let mut read = query.validate(&key)?;
    let deadline = Instant::now() + read.wait;
    let waiter = credential
        .database
        .waiting()
        .wait_for(Subject::Events(credential.tenant));
    loop {
        let change = waiter.next_change();
        let listed = Box::pin(list_after(&credential, &key, &read)).await?;
        read.after = Some(listed.position);
        let remaining = deadline.saturating_duration_since(Instant::now());
        if !listed.events.is_empty() || remaining.is_zero() || waiter.stopped() {
            return Ok(Json(EventPage {
                data: listed.events,
                position: key.write(listed.position),
            }));
        }
        let pending = listed.pending;
        // An event committed but still behind the visibility horizon becomes
        // visible when the transactions before it end, which need not notify
        // this read: look again shortly. Otherwise wait for a notification.
        let pause = if pending {
            HORIZON_RETRY_INTERVAL.min(remaining)
        } else {
            remaining
        };
        // A pause that elapses only leads to the next read.
        let _changed = tokio::time::timeout(pause, change).await;
    }
}

/// A validated read.
struct LogRead {
    after: Option<EventPosition>,
    types: Option<Vec<EventType>>,
    limit: i64,
    wait: Duration,
}

/// The key under which the positions of the credential's tenant are
/// encrypted.
async fn position_key(credential: &Credential) -> Result<EventPositionKey, ApiError> {
    let mut transaction = tenant_transaction(&credential.database, credential.tenant).await?;
    let key = tenancy::load_event_key(&mut transaction).await?;
    transaction.commit().await?;
    EventPositionKey::new(&key)
        .ok_or_else(|| ApiError::internal("a tenant's event key is not one of AES-256", []))
}

/// What a read of the log found after its position.
struct Listed {
    /// The visible events of the types asked for, at most the read's limit.
    events: Vec<Event>,
    /// The position of the last event examined, as [`EventPage`] gives it.
    position: EventPosition,
    /// Whether a committed event of the types asked for is still behind the
    /// visibility horizon.
    pending: bool,
}

/// The visible events after the read's position. A read filtered by type
/// that fills less than its limit examined every visible event after its
/// position, and answers with the last of them, so that the next read
/// starts after the events whose type was not asked for instead of
/// examining them again. A position before the last event deleted is
/// refused, since the events between the two are missing.
async fn list_after(
    credential: &Credential,
    key: &EventPositionKey,
    read: &LogRead,
) -> Result<Listed, ApiError> {
    let mut transaction = tenant_transaction(&credential.database, credential.tenant).await?;
    // The horizon is read before the events, since a transaction that records
    // an event below it has ended by then, and read once, so that the events
    // returned and the last examined lie below the same one.
    let horizon: i64 = sqlx::query_scalar("SELECT provatia_event_horizon()")
        .fetch_one(&mut *transaction)
        .await?;
    let after = read.after.unwrap_or_default();
    let rows: Vec<EventRow> = sqlx::query_as(
        "SELECT sequence, type, occurred_at, actor, credential_id, resource_type, resource_id, state, preview
         FROM events
         WHERE sequence > $1 AND sequence <= $2 AND ($3::text[] IS NULL OR type = ANY($3))
         ORDER BY sequence
         LIMIT $4",
    )
    .bind(after.sequence())
    .bind(horizon)
    .bind(read.types.as_deref())
    .bind(read.limit)
    .fetch_all(&mut *transaction)
    .await?;
    // Read after the events, so that none deleted meanwhile is missing from
    // them unnoticed.
    let (deleted_to, end, pending): (i64, i64, bool) = sqlx::query_as(
        "SELECT events_deleted_to,
                greatest(events_deleted_to, (SELECT max(sequence) FROM events WHERE sequence <= $1)),
                EXISTS (SELECT FROM events WHERE sequence > $1 AND ($2::text[] IS NULL OR type = ANY($2)))
         FROM tenants",
    )
    .bind(horizon)
    .bind(read.types.as_deref())
    .fetch_one(&mut *transaction)
    .await?;
    let end = EventPosition::stored(end);
    if read
        .after
        .is_some_and(|after| after < EventPosition::stored(deleted_to))
    {
        return Err(ApiError::new(
            Code::PositionExpired,
            "events after the position are deleted, as each is 90 days after it was recorded; read the resources \
             again, and then the events after position",
        )
        .with_position(key.write(end)));
    }
    let full = i64::try_from(rows.len()).is_ok_and(|read_rows| read_rows >= read.limit);
    let position = match rows.last() {
        Some(last) if full => EventPosition::stored(last.sequence),
        _ => end.max(after),
    };
    if position > after {
        record_read(&mut transaction, credential, position).await?;
    }
    transaction.commit().await?;
    let events = rows
        .into_iter()
        .map(|row| row.into_event(key))
        .collect::<Result<_, _>>()?;
    Ok(Listed {
        events,
        position,
        pending,
    })
}

/// Records in `transaction` that `credential` has read the log up to
/// `position`, unless it has read further, so that the lag of its client
/// counts the events recorded after it.
async fn record_read(
    transaction: &mut Transaction,
    credential: &Credential,
    position: EventPosition,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO event_reads (tenant_id, credential_id, sequence)
         VALUES (provatia_current_tenant(), $1, $2)
         ON CONFLICT (tenant_id, credential_id) DO UPDATE SET sequence = excluded.sequence
         WHERE event_reads.sequence < excluded.sequence",
    )
    .bind(credential.id.uuid())
    .bind(position.sequence())
    .execute(&mut **transaction)
    .await
    .map(|_| ())
}

/// The type of the resource an event concerns.
#[derive(Debug, Clone, Copy, Serialize, ToSchema, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
enum ResourceType {
    Item,
    Test,
    Section,
    Stimulus,
    Delivery,
    Attempt,
    Result,
    Candidate,
}

impl ResourceType {
    /// The prefix of the identifiers of resources of this type, which a
    /// candidate's have not.
    fn prefix(self) -> Option<&'static str> {
        match self {
            ResourceType::Item => Some(ContentKind::Item.prefix()),
            ResourceType::Test => Some(ContentKind::Test.prefix()),
            ResourceType::Section => Some(ContentKind::Section.prefix()),
            ResourceType::Stimulus => Some(ContentKind::Stimulus.prefix()),
            ResourceType::Delivery => Some(DeliveryId::PREFIX),
            ResourceType::Attempt => Some(AttemptId::PREFIX),
            ResourceType::Result => Some(ResultId::PREFIX),
            ResourceType::Candidate => None,
        }
    }
}

/// An event as stored.
#[derive(sqlx::FromRow)]
struct EventRow {
    sequence: i64,
    #[sqlx(rename = "type")]
    kind: EventType,
    occurred_at: OffsetDateTime,
    actor: ActorKind,
    credential_id: Option<Uuid>,
    resource_type: ResourceType,
    resource_id: Option<Uuid>,
    state: Value,
    preview: bool,
}

impl EventRow {
    fn into_event(self, key: &EventPositionKey) -> Result<Event, ApiError> {
        let actor = EventActor::from_stored(self.actor, self.credential_id).ok_or_else(|| {
            ApiError::internal(
                "a stored event's actor and credential disagree",
                [("sequence", json!(self.sequence))],
            )
        })?;
        Ok(Event {
            position: key.write(EventPosition::stored(self.sequence)),
            kind: self.kind,
            occurred_at: self.occurred_at,
            actor,
            resource: EventResource {
                id: self
                    .resource_id
                    .zip(self.resource_type.prefix())
                    .map(|(id, prefix)| provatia_api::written_identifier(prefix, id)),
                kind: self.resource_type,
            },
            state: self.state,
            preview: self.preview,
        })
    }
}

/// The kind of an event's actor, as stored beside the credential it names.
#[derive(Debug, sqlx::Type)]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub(crate) enum ActorKind {
    Credential,
    Candidate,
    Kernel,
}
