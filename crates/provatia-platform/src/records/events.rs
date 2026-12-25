//! The event log: what changed in the organisation, which a request with
//! `events:read` reads after a position, in the order it was recorded
//! (`specs/platform/events`).

use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use provatia_api::{EventPosition, EventPositionKey, InvalidField, RequestError, parameter};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::PgPool;
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::event_type::EventType;
use super::{LogReadError, RecordedEvent};
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::authorized;
use crate::api::problem::{ApiError, EventsReadProblems, Problem, ServiceProblems};
use crate::organizations;

/// The position to read after, and how many events to read.
#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct EventQuery {
    /// The position of the last event read; before the first event kept
    /// when omitted.
    #[param(nullable = false)]
    after: Option<String>,
    /// At most this many events, from 1 to 100; 100 when omitted.
    #[param(value_type = Option<u16>, nullable = false, minimum = 1, maximum = 100)]
    limit: Option<String>,
}

impl EventQuery {
    /// The position, read under `key`, and the limit, or a refusal naming
    /// each invalid parameter.
    fn check(&self, key: &EventPositionKey) -> Result<(Option<EventPosition>, u16), ApiError> {
        let after = self
            .after
            .as_deref()
            .map(|after| {
                key.read(after).ok_or_else(|| {
                    InvalidField::new("after", "is no position of the organisation's event log")
                })
            })
            .transpose();
        match (after, parameter::limit(self.limit.as_deref())) {
            (Ok(after), Ok(limit)) => Ok((after, limit)),
            (after, limit) => Err(RequestError::Invalid(
                after.err().into_iter().chain(limit.err()).collect(),
            )
            .into()),
        }
    }
}

/// A read of the log.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct EventPage {
    /// The events after the position given, in the order they were
    /// recorded.
    data: Vec<EventView>,
    /// The position to read after next: that of the last event returned when
    /// the read returns its `limit`, and otherwise that of the log's last.
    position: String,
}

/// An event of the log.
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = Event)]
struct EventView {
    /// Its position in the log, after which a later read starts.
    position: String,
    /// What changed.
    #[serde(rename = "type")]
    kind: EventType,
    /// When its change was made.
    #[serde(with = "time::serde::rfc3339")]
    occurred_at: OffsetDateTime,
    /// Who made the change: the identifier of a staff member or of a
    /// platform credential, `candidate`, `operator` for a command of the
    /// operator, or `assessment_platform`.
    actor: String,
    /// The identifier of the resource that changed.
    resource: String,
    /// The resource's state after the change.
    #[schema(value_type = Object)]
    state: Value,
}

impl EventView {
    /// `event`, its position written under `key`.
    fn new(event: RecordedEvent, key: &EventPositionKey) -> Self {
        Self {
            position: key.write(event.position),
            kind: event.kind,
            occurred_at: event.occurred_at,
            actor: event.actor.to_string(),
            resource: event.resource,
            state: event.state,
        }
    }
}

#[utoipa::path(
    get,
    path = "/events",
    operation_id = "list_events",
    tag = "events",
    summary = "Read the event log",
    description = "The organisation's events after a position, in the order they were recorded, or from the first \
                   kept. An event is kept for 90 days. Reading after the same position returns the same events in \
                   the same order, followed by any recorded since.",
    params(EventQuery),
    responses(
        (status = 200, description = "The events after the position", body = EventPage),
        (status = 400, description = "The query cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        EventsReadProblems,
        (status = 410, description = "Events after the position are deleted; `position` is the one to read after once the resources are read again: `position_expired`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The position is none of the organisation's log, or the limit is invalid: `invalid_request`", body = Problem, content_type = "application/problem+json"),
        ServiceProblems,
    ),
    security(("staff_session" = ["events:read"]), ("platform_credential" = ["events:read"])),
)]
pub(crate) async fn list(
    State(pool): State<PgPool>,
    authenticated: Authenticated,
    query: Result<Query<EventQuery>, QueryRejection>,
) -> Result<Json<EventPage>, ApiError> {
    let Query(query) = query?;
    let organization = authenticated.organization();
    let (mut transaction, _) = authorized(
        &pool,
        organization,
        authenticated.actor(),
        Scope::EventsRead,
    )
    .await?;
    let key = organizations::load_event_key(&mut transaction).await?;
    let key = EventPositionKey::new(&key).ok_or_else(|| {
        ApiError::internal("an organisation's event key is not one of AES-256", [])
    })?;
    let (after, limit) = query.check(&key)?;
    let read = match super::list_events(&mut transaction, after, limit).await {
        Ok(read) => read,
        Err(LogReadError::Expired(end)) => return Err(ApiError::position_expired(key.write(end))),
        Err(LogReadError::Database(error)) => return Err(error.into()),
    };
    transaction.commit().await?;
    Ok(Json(EventPage {
        position: key.write(read.position),
        data: read
            .events
            .into_iter()
            .map(|event| EventView::new(event, &key))
            .collect(),
    }))
}
