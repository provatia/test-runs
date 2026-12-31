//! Reading the activity trail of an attempt, in the order of its actions.

use std::sync::Arc;

use axum::Json;
use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use provatia_api::{Page, PageQuery};
use serde::Serialize;
use serde_json::json;
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::api::problem::{ApiCredentialProblems, ApiError};
use crate::attempts::not_found;
use crate::attempts::plan::stored_key;
use crate::attempts::session::begin_reading;
use crate::attempts::trail::{SuspensionReason, TrailKind};
use crate::content::cache::ContentCache;
use crate::events::{ActorKind, EventActor};
use crate::id::AttemptId;
use crate::tenancy::authentication::Credential;
use crate::tenancy::scope::Scope;

/// An entry of the trail.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct TrailEntry {
    /// Its place in the trail, counted from 1.
    #[schema(minimum = 1)]
    sequence: u64,
    /// What it records.
    kind: TrailKind,
    /// Who acted: the candidate, a client with the API credential named, or
    /// the kernel, as when a time limit elapses.
    actor: EventActor,
    /// The `Idempotency-Key` of the request that suspended, resumed, or
    /// terminated the attempt or granted it time, by which the client that
    /// sent it finds it carried out. Absent where the request had none, and
    /// from every entry that no client made.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    idempotency_key: Option<String>,
    /// The key of the item the action concerns, as the item view gives it:
    /// the item viewed, saved, or submitted, the item moved to, or the one
    /// at which a break began.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    item: Option<String>,
    /// The item session's revision the action produced.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    revision: Option<i32>,
    /// The QTI identifier of the timed unit granted time or whose maximum
    /// time elapsed, or of the adaptive section a stage was received for or
    /// whose CAT engine failed.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    unit: Option<String>,
    /// The seconds granted to the unit.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, minimum = 1)]
    seconds: Option<i32>,
    /// Why the attempt was suspended, where a reason was given, `break` for a
    /// resumption that ended its candidate's break, and `outage` for the one
    /// at the end of an outage.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    reason: Option<SuspensionReason>,
    /// Since when nothing had been heard of the candidate until then, where
    /// that was more than 90 seconds: of a reconnection, and of a suspension
    /// or a completion that came before one. It is their last request, or the
    /// start or the last resumption of the attempt or the end of an outage,
    /// if that was later.
    #[serde(
        with = "time::serde::rfc3339::option",
        skip_serializing_if = "Option::is_none"
    )]
    #[schema(nullable = false)]
    last_heard_at: Option<OffsetDateTime>,
    /// The kernel's time when it occurred. The end of a timed unit, of a break
    /// at its limit, or of the delivery, the beginning and the end of an
    /// outage, and a reconnection bear the moment they came, however late the
    /// kernel applied them.
    #[serde(with = "time::serde::rfc3339")]
    occurred_at: OffsetDateTime,
}

#[utoipa::path(
    get,
    path = "/attempts/{attempt}/trail",
    operation_id = "get_attempt_trail",
    tag = "attempts",
    summary = "Retrieve an attempt's activity trail",
    description = "Every action in the attempt, in the order it occurred, with the kernel's time, a page at a time. \
                   The trail holds no response, and is kept as long as the attempt.",
    params(("attempt" = AttemptId, Path, description = "The attempt"), PageQuery),
    responses(
        (status = 200, description = "A page of the trail", body = Page<TrailEntry>),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["attempts:read"])),
)]
pub(crate) async fn get(
    credential: Credential,
    State(cache): State<Arc<ContentCache>>,
    attempt: Result<Path<String>, PathRejection>,
    page: Result<Query<PageQuery>, QueryRejection>,
) -> Result<Json<Page<TrailEntry>>, ApiError> {
    credential.require(Scope::AttemptsRead)?;
    let id: AttemptId = provatia_api::from_path(&attempt?.0)?;
    let page = page?.0.validate()?;
    let (mut transaction, _) =
        begin_reading(&credential.database, &cache, (credential.tenant, id)).await?;
    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM retrievable_attempts WHERE attempt_id = $1)",
    )
    .bind(id)
    .fetch_one(&mut *transaction)
    .await?;
    if !exists {
        return Err(not_found(id));
    }
    let rows: Vec<TrailRow> = sqlx::query_as(
        "SELECT sequence, kind, actor, credential_id, request, item, revision, unit, seconds, reason, last_heard_at, occurred_at
         FROM attempt_trail
         WHERE attempt_id = $1 AND ($2::bigint IS NULL OR sequence > $2)
         ORDER BY sequence LIMIT $3",
    )
    .bind(id)
    .bind(page.after_sequence())
    .bind(page.rows_to_fetch())
    .fetch_all(&mut *transaction)
    .await?;
    transaction.commit().await?;
    let entries = rows
        .into_iter()
        .map(|row| {
            let actor = EventActor::from_stored(row.actor, row.credential_id).ok_or_else(|| {
                ApiError::internal(
                    "a trail entry's actor and credential disagree",
                    [("sequence", json!(row.sequence))],
                )
            })?;
            Ok(TrailEntry {
                sequence: u64::try_from(row.sequence).map_err(|_| {
                    ApiError::unusable_stored("attempt trail", "a sequence number is negative")
                })?,
                kind: row.kind,
                actor,
                idempotency_key: row.request.filter(|_| row.credential_id.is_some()),
                item: row
                    .item
                    .map(|key| stored_key(&key).map(|key| key.to_string()))
                    .transpose()?,
                revision: row.revision,
                unit: row.unit,
                seconds: row.seconds,
                reason: row.reason,
                last_heard_at: row.last_heard_at,
                occurred_at: row.occurred_at,
            })
        })
        .collect::<Result<Vec<_>, ApiError>>()?;
    Ok(Json(page.page(entries, |entry| entry.sequence)))
}

/// An entry of the trail as stored, its item key as text.
#[derive(sqlx::FromRow)]
struct TrailRow {
    sequence: i64,
    kind: TrailKind,
    actor: ActorKind,
    credential_id: Option<Uuid>,
    request: Option<String>,
    item: Option<String>,
    revision: Option<i32>,
    unit: Option<String>,
    seconds: Option<i32>,
    reason: Option<SuspensionReason>,
    last_heard_at: Option<OffsetDateTime>,
    occurred_at: OffsetDateTime,
}
