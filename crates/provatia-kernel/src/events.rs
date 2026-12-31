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
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use time::OffsetDateTime;
use tokio::time::Instant;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::api::problem::{ApiCredentialProblems, ApiError, Code, Invalid};
use crate::api::separated::separated;
use crate::database::notifications::Subject;
use crate::database::{Transaction, tenant_transaction};
use crate::id::{AttemptId, CredentialId, DeliveryId, ResultId, TenantId};
use crate::tenancy;
use crate::tenancy::authentication::Credential;
use crate::tenancy::scope::Scope;
use provatia_api::parameter;

/// How often a waiting request looks again for an event committed but still
/// behind the visibility horizon.
const HORIZON_RETRY_INTERVAL: Duration = Duration::from_millis(100);

/// The events that one step of a read filtered by type examines, so that no
/// statement passes over a whole log in search of a rare type.
const MAX_EXAMINED: i64 = 10_000;

/// The length at which the states of a page's events end it, in bytes of the
/// database's JSON. Chosen: a page of short events never reaches it, and one
/// of 100 completions that each list 100 silences would take 1.1 MB.
const MAX_STATES_BYTES: i64 = 512 * 1024;

/// Why a position given to read after is refused.
const NOT_A_POSITION: &str = "is not a position this log returned";

provatia_api::named_values! {
    /// What an event records, as the table "Event types" of
    /// `docs/kernel-api/events.md` says of each type, with its actor and state.
    #[derive(Debug, Clone, Copy)]
    pub(crate) enum EventType(
        "an event type",
        "What an event records. The guide to events says of each type when it is recorded, by which actor, and with which state."
    ) {
        DeliveryCreated = "delivery.created",
        DeliveryUpdated = "delivery.updated",
        DeliveryClosed = "delivery.closed",
        DeliveryRescored = "delivery.rescored",
        DeliveryDeleted = "delivery.deleted",
        DeliveryRemoved = "delivery.removed",
        AttemptStarted = "attempt.started",
        AttemptSuspended = "attempt.suspended",
        AttemptResumed = "attempt.resumed",
        AttemptCompleted = "attempt.completed",
        CandidateErased = "candidate.erased",
        CandidateRemoved = "candidate.removed",
        ResultCreated = "result.created",
        ResultRevised = "result.revised",
        ResultFinalized = "result.finalized",
        OutageEnded = "outage.ended",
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

/// The kind of an event's actor, as stored beside the credential it names.
#[derive(Debug, sqlx::Type)]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub(crate) enum ActorKind {
    Credential,
    Candidate,
    Kernel,
}

/// The resource an event concerns.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Resource {
    Delivery(DeliveryId),
    Attempt(AttemptId),
    Result(ResultId),
    /// A candidate, whose identifier no event holds.
    Candidate,
    /// An outage of the kernel, which has no identifier.
    Outage,
}

impl Resource {
    fn resource_type(self) -> ResourceType {
        match self {
            Resource::Delivery(_) => ResourceType::Delivery,
            Resource::Attempt(_) => ResourceType::Attempt,
            Resource::Result(_) => ResourceType::Result,
            Resource::Candidate => ResourceType::Candidate,
            Resource::Outage => ResourceType::Outage,
        }
    }

    /// The UUID the database holds for the resource, which a candidate
    /// and an outage do not have.
    fn uuid(self) -> Option<Uuid> {
        match self {
            Resource::Delivery(id) => Some(id.uuid()),
            Resource::Attempt(id) => Some(id.uuid()),
            Resource::Result(id) => Some(id.uuid()),
            Resource::Candidate | Resource::Outage => None,
        }
    }
}

#[derive(Debug)]
pub(crate) struct NewEvent {
    /// What it records.
    pub(crate) kind: EventType,
    /// Who caused it.
    pub(crate) actor: EventActor,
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
    /// At most this many events, from 1 to 100; 100 when omitted. A page also
    /// ends with the event that brings its states to 512 KiB.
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
            separated(types, |name| name.parse().ok(), "event types")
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
    /// examined: the last returned when the read returns its `limit`, or 512
    /// KiB of states, and otherwise the last visible event, or, with `types`,
    /// the 10,000th after `after` when more follow, whether or not its type
    /// was asked for. It is `after` itself when no visible event follows that.
    position: String,
}

#[utoipa::path(
    get,
    path = "/events",
    operation_id = "list_events",
    tag = "events",
    summary = "Read the event log",
    description = "The tenant's events after a position, in the order they were recorded, none omitted. An event is \
                   kept for 90 days. With `types`, a read examines at most 10,000 events, and may return none \
                   while events of those types follow further on: only the position given, answered again, says \
                   that the log ends there. With `wait`, a read that finds no later event goes on to the log's \
                   end, and stays open until one is recorded or the wait elapses.",
    params(EventQuery),
    responses(
        (status = 200, description = "The events after the position", body = EventPage),
        (status = 410, description = "Events after the position are deleted; `position` is the one to read after once the resources are read again: `position_expired`"),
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
    let mut transaction = tenant_transaction(&credential.database, credential.tenant).await?;
    let key = load_position_key(&mut transaction).await?;
    let mut read = query.validate(&key)?;
    let deadline = Instant::now() + read.wait;
    let waiter = credential
        .database
        .waiting()
        .wait_for(Subject::Events(credential.tenant));
    loop {
        let change = waiter.next_change();
        // The state of each read is freed before the wait, as a candidate's
        // request for the state frees it.
        let listed = Box::pin(list_after(transaction, &credential, &key, &read)).await?;
        if listed.events.is_empty() && !waiter.stopped() {
            let again = match listed.left {
                Left::Unexamined => Instant::now(),
                // It becomes visible when the transactions before it end,
                // which need not notify this read.
                Left::Held => deadline.min(Instant::now() + HORIZON_RETRY_INTERVAL),
                Left::Nothing => deadline,
            };
            let _changed = tokio::time::timeout_at(again, change).await;
            if Instant::now() < deadline {
                read.after = Some(listed.position);
                transaction = tenant_transaction(&credential.database, credential.tenant).await?;
                continue;
            }
        }
        return Ok(Json(EventPage {
            data: listed.events,
            position: key.write(listed.position),
        }));
    }
}

/// An event of the log.
#[derive(Debug, Serialize, ToSchema)]
struct Event {
    /// The event's position in the log, after which a later read starts.
    position: String,
    /// What it records.
    #[serde(rename = "type")]
    kind: EventType,
    /// When it was recorded. The `state` of `attempt.completed` gives when the
    /// attempt completed, as `completed_at`.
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
    /// Its identifier, which a candidate and an outage have not.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    id: Option<String>,
}

/// A validated read.
struct LogRead {
    after: Option<EventPosition>,
    types: Option<Vec<EventType>>,
    limit: i64,
    wait: Duration,
}

/// The key under which the positions of the transaction's tenant are
/// encrypted.
async fn load_position_key(transaction: &mut Transaction) -> Result<EventPositionKey, ApiError> {
    let key = tenancy::load_event_key(transaction).await?;
    EventPositionKey::new(&key)
        .ok_or_else(|| ApiError::internal("a tenant's event key is not one of AES-256", []))
}

/// What a read of the log found after its position.
struct Listed {
    /// The visible events of the types asked for, at most the read's limit.
    events: Vec<Event>,
    /// The position of the last event examined, as [`EventPage`] gives it.
    position: EventPosition,
    left: Left,
}

/// What follows the last event that a read examined.
enum Left {
    /// Visible events, of any type.
    Unexamined,
    /// No visible event, but one of the types asked for that is committed and
    /// still behind the visibility horizon.
    Held,
    Nothing,
}

/// The visible events after the read's position, up to the one that brings
/// their states to [`MAX_STATES_BYTES`], of the first [`MAX_EXAMINED`] when
/// the read is filtered by type. The answer's position is that of the last
/// event examined, so that the next read starts after the events whose type
/// was not asked for instead of examining them again.
/// A position before the last event deleted is refused, since the events
/// between the two are missing. It ends `transaction`, whose tenant is the
/// credential's.
async fn list_after(
    mut transaction: Transaction,
    credential: &Credential,
    key: &EventPositionKey,
    read: &LogRead,
) -> Result<Listed, ApiError> {
    let after = read.after.unwrap_or_default();
    // The horizon is read before the events, since a transaction that records
    // an event below it has ended by then, and read once, so that the events
    // returned and the last examined lie below the same one.
    let (horizon, last_of_step): (i64, Option<i64>) = sqlx::query_as(
        "SELECT provatia_event_horizon(),
                (SELECT sequence FROM events WHERE $1 AND sequence > $2 ORDER BY sequence OFFSET $3 - 1 LIMIT 1)",
    )
    .bind(read.types.is_some())
    .bind(after.sequence())
    .bind(MAX_EXAMINED)
    .fetch_one(&mut *transaction)
    .await?;
    let examined_to = last_of_step.map_or(horizon, |last| last.min(horizon));
    let rows: Vec<EventRow> = sqlx::query_as(
        "SELECT * FROM (
             SELECT *, sum(state_bytes) OVER (ORDER BY sequence) AS states_bytes
             FROM (SELECT sequence, type, occurred_at, actor, credential_id, resource_type, resource_id, state,
                          preview, octet_length(state::text) AS state_bytes
                   FROM events
                   WHERE sequence > $1 AND sequence <= $2 AND ($3::text[] IS NULL OR type = ANY($3))
                   ORDER BY sequence
                   LIMIT $4) AS listed
         ) AS measured
         WHERE states_bytes - state_bytes < $5
         ORDER BY sequence",
    )
    .bind(after.sequence())
    .bind(examined_to)
    .bind(read.types.as_deref())
    .bind(read.limit)
    .bind(MAX_STATES_BYTES)
    .fetch_all(&mut *transaction)
    .await?;
    // Read after the events, so that none deleted meanwhile is missing from
    // them unnoticed.
    let (deleted_to, end, held): (i64, i64, bool) = sqlx::query_as(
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
        Some(last) if full || last.states_bytes >= MAX_STATES_BYTES => {
            EventPosition::stored(last.sequence)
        }
        _ => end.min(EventPosition::stored(examined_to)).max(after),
    };
    let left = if position < end {
        Left::Unexamined
    } else if held {
        Left::Held
    } else {
        Left::Nothing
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
        left,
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

provatia_api::named_values! {
    /// The type of the resource an event concerns.
    #[derive(Debug, Clone, Copy)]
    enum ResourceType("a type of resource", "The type of the resource an event concerns.") {
        Delivery = "delivery",
        Attempt = "attempt",
        Result = "result",
        Candidate = "candidate",
        Outage = "outage",
    }
}

impl ResourceType {
    /// The prefix of the identifiers of resources of this type, which a
    /// candidate and an outage have none of.
    fn prefix(self) -> Option<&'static str> {
        match self {
            ResourceType::Delivery => Some(DeliveryId::PREFIX),
            ResourceType::Attempt => Some(AttemptId::PREFIX),
            ResourceType::Result => Some(ResultId::PREFIX),
            ResourceType::Candidate | ResourceType::Outage => None,
        }
    }
}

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
    /// The length of its state and of those before it in the page.
    states_bytes: i64,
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
