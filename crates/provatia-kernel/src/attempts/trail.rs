//! The activity trail of an attempt: every action in it, appended in the
//! transaction of the change it records, and read back in order.

use axum::Json;
use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use provatia_qti::Identifier;
use provatia_qti_runtime::ItemKey;
use serde::Serialize;
use serde_json::json;
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use super::not_found;
use super::plan::stored_key;
use super::session::begin_reading;
use crate::api::authentication::Credential;
use crate::api::problem::{ApiCredentialProblems, ApiError, Problem};
use crate::database::Transaction;
use crate::events::{ActorKind, EventActor};
use crate::id::{AttemptId, TenantId};
use crate::instance::Instance;
use crate::tenancy::scope::Scope;
use provatia_api::{Page, PageQuery};

/// What an entry of the trail records.
#[derive(Debug, Clone, Copy, Serialize, ToSchema, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub(crate) enum TrailKind {
    /// The candidate retrieved an item.
    ItemViewed,
    /// A save of responses to an item, a play of its media, a file, or a
    /// comment was applied.
    ResponseSaved,
    /// An item was submitted.
    ItemSubmitted,
    /// The candidate moved to another item, or the end of their item's time
    /// moved them on.
    Navigated,
    /// A client suspended the attempt, or the kernel, for a request from
    /// outside Safe Exam Browser, or its candidate, for a break.
    Suspended,
    /// A client resumed the attempt, or its candidate returned from a break,
    /// or the kernel ended one at its limit.
    Resumed,
    /// A client granted time to a timed unit.
    TimeGranted,
    /// The maximum time of a timed unit elapsed, which ended the unit.
    TimeLimitElapsed,
    /// A CAT engine's stage of an adaptive section was received.
    AdaptiveStageReceived,
    /// A call to the CAT engine of an adaptive section brought no stage the
    /// attempt can take, and is to be sent again.
    CatEngineFailure,
    /// A client terminated the attempt.
    Terminated,
    /// The delivery's end completed the attempt.
    DeliveryEnded,
    /// The attempt was completed.
    AttemptCompleted,
}

/// Why an attempt was suspended, where a reason was given.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub(crate) enum SuspensionReason {
    /// A request of the candidate came from outside Safe Exam Browser
    /// (`specs/kernel/safe-exam-browser` "Attempt suspended on a failed
    /// check").
    SafeExamBrowserRequired,
    /// Its candidate takes a break (`specs/kernel/breaks` "Break of a
    /// candidate").
    Break,
}

/// An action to append to an attempt's trail.
#[derive(Debug)]
pub(super) struct Action<'a> {
    kind: TrailKind,
    actor: EventActor,
    /// The item the action concerns, if one.
    item: Option<&'a ItemKey>,
    /// The item session's revision the action produced, if it changed one.
    revision: Option<i32>,
    /// The identifier of the candidate's request it carried out, if the
    /// request has one.
    save: Option<&'a str>,
    /// The timed unit the action concerns, if one, and the seconds it
    /// granted the unit.
    unit: Option<(&'a Identifier, Option<i32>)>,
    /// Why the attempt was suspended, where a reason was given, or that its
    /// resumption ended a break.
    reason: Option<SuspensionReason>,
    /// The kernel's time of the action.
    at: OffsetDateTime,
}

impl<'a> Action<'a> {
    /// The candidate's action `kind` at the kernel's time `at` on `item`,
    /// which produced the item session's `revision` when it changed the
    /// session.
    pub(super) fn candidate(
        kind: TrailKind,
        item: Option<&'a ItemKey>,
        revision: Option<i32>,
        at: OffsetDateTime,
    ) -> Self {
        Self {
            kind,
            actor: EventActor::Candidate,
            item,
            revision,
            save: None,
            unit: None,
            reason: None,
            at,
        }
    }

    /// The candidate's save `save` of the responses of `item` at the kernel's
    /// time `at`, which produced the item session's `revision`.
    pub(super) fn saved(
        save: &'a str,
        item: &'a ItemKey,
        revision: i32,
        at: OffsetDateTime,
    ) -> Self {
        Self::candidate(TrailKind::ResponseSaved, Some(item), Some(revision), at).for_save(save)
    }

    /// The action `kind` of `actor` on the attempt as a whole at the
    /// kernel's time `at`.
    pub(super) fn of(kind: TrailKind, actor: EventActor, at: OffsetDateTime) -> Self {
        Self {
            kind,
            actor,
            item: None,
            revision: None,
            save: None,
            unit: None,
            reason: None,
            at,
        }
    }

    /// The action that carried out the request identified by `save`.
    pub(super) fn for_save(mut self, save: &'a str) -> Self {
        self.save = Some(save);
        self
    }

    /// The action on `item`, if one.
    pub(super) const fn on_item(mut self, item: Option<&'a ItemKey>) -> Self {
        self.item = item;
        self
    }

    /// The action, a suspension made for `reason` or the resumption that ended
    /// a break.
    pub(super) fn for_reason(mut self, reason: SuspensionReason) -> Self {
        self.reason = Some(reason);
        self
    }

    /// The action on the timed unit or adaptive section `unit`, granting it
    /// `seconds` when given.
    pub(super) fn on_unit(mut self, unit: &'a Identifier, seconds: Option<i32>) -> Self {
        self.unit = Some((unit, seconds));
        self
    }
}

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
    /// The key of the item the action concerns, as the item view gives it:
    /// the item viewed, saved, or submitted, or the item moved to.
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
    /// Why the attempt was suspended, where a reason was given, and `break`
    /// for a resumption that ended its candidate's break.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    reason: Option<SuspensionReason>,
    /// The kernel's time when it occurred.
    #[serde(with = "time::serde::rfc3339")]
    occurred_at: OffsetDateTime,
}

#[utoipa::path(
    get,
    path = "/attempts/{attempt}/trail",
    operation_id = "get_attempt_trail",
    tag = "attempts",
    summary = "Retrieve an attempt's activity trail",
    description = "Every action in the attempt, in the order it occurred, with the kernel's time, a page at a time.",
    params(("attempt" = AttemptId, Path, description = "The attempt"), PageQuery),
    responses(
        (status = 200, description = "A page of the trail", body = Page<TrailEntry>),
        (status = 400, description = "The path or query cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such attempt, or an identifier of another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The limit or cursor is invalid: `invalid_request`", body = Problem, content_type = "application/problem+json"),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["attempts:read"])),
)]
pub(crate) async fn get(
    credential: Credential,
    State(instance): State<Instance>,
    attempt: Result<Path<String>, PathRejection>,
    page: Result<Query<PageQuery>, QueryRejection>,
) -> Result<Json<Page<TrailEntry>>, ApiError> {
    credential.require(Scope::AttemptsRead)?;
    let id: AttemptId = provatia_api::from_path(&attempt?.0)?;
    let page = page?.0.validate()?;
    let (mut transaction, _) = begin_reading(
        &credential.database,
        &instance.content_cache,
        (credential.tenant, id),
    )
    .await?;
    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM retrievable_attempts WHERE attempt_id = $1)",
    )
    .bind(id.uuid())
    .fetch_one(&mut *transaction)
    .await?;
    if !exists {
        return Err(not_found(id));
    }
    let rows: Vec<TrailRow> = sqlx::query_as(
        "SELECT sequence, kind, actor, credential_id, item, revision, unit, seconds, reason, occurred_at
         FROM attempt_trail
         WHERE attempt_id = $1 AND ($2::bigint IS NULL OR sequence > $2)
         ORDER BY sequence LIMIT $3",
    )
    .bind(id.uuid())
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
                item: row
                    .item
                    .map(|key| stored_key(&key).map(|key| key.to_string()))
                    .transpose()?,
                revision: row.revision,
                unit: row.unit,
                seconds: row.seconds,
                reason: row.reason,
                occurred_at: row.occurred_at,
            })
        })
        .collect::<Result<Vec<_>, ApiError>>()?;
    Ok(Json(page.page(entries, |entry| entry.sequence)))
}

/// Appends `action` to the trail of the attempt `attempt`, whose record the
/// transaction has locked.
pub(super) async fn insert(
    transaction: &mut Transaction,
    tenant: TenantId,
    attempt: AttemptId,
    action: Action<'_>,
) -> Result<(), sqlx::Error> {
    let (actor, credential) = action.actor.stored();
    sqlx::query(
        "INSERT INTO attempt_trail
             (tenant_id, attempt_id, sequence, kind, actor, credential_id, item, revision, unit, seconds,
              occurred_at, save, reason)
         SELECT $1, $2, coalesce(max(sequence), 0) + 1, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12
         FROM attempt_trail WHERE attempt_id = $2",
    )
    .bind(tenant.uuid())
    .bind(attempt.uuid())
    .bind(action.kind)
    .bind(actor)
    .bind(credential)
    .bind(action.item.map(ItemKey::to_string))
    .bind(action.revision)
    .bind(action.unit.map(|(unit, _)| unit.as_str()))
    .bind(action.unit.and_then(|(_, seconds)| seconds))
    .bind(action.at)
    .bind(action.save)
    .bind(action.reason)
    .execute(&mut **transaction)
    .await?;
    Ok(())
}

/// Whether the trail of `attempt` holds an action `kind`, on `item` where one
/// is given, that carried out the request identified by `save`.
pub(super) async fn holds(
    transaction: &mut Transaction,
    attempt: AttemptId,
    (kind, item): (TrailKind, Option<&ItemKey>),
    save: &str,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM attempt_trail
                        WHERE attempt_id = $1 AND save = $2 AND kind = $3
                          AND ($4::text IS NULL OR item = $4))",
    )
    .bind(attempt.uuid())
    .bind(save)
    .bind(kind)
    .bind(item.map(ItemKey::to_string))
    .fetch_one(&mut **transaction)
    .await
}

/// Deletes the trails of `attempts`.
pub(super) async fn delete(
    transaction: &mut Transaction,
    attempts: &[AttemptId],
) -> Result<(), sqlx::Error> {
    let attempts: Vec<Uuid> = attempts.iter().map(|attempt| attempt.uuid()).collect();
    sqlx::query("DELETE FROM attempt_trail WHERE attempt_id = ANY ($1)")
        .bind(&attempts)
        .execute(&mut **transaction)
        .await?;
    Ok(())
}

/// An entry of the trail as stored, its item key as text.
#[derive(sqlx::FromRow)]
struct TrailRow {
    sequence: i64,
    kind: TrailKind,
    actor: ActorKind,
    credential_id: Option<Uuid>,
    item: Option<String>,
    revision: Option<i32>,
    unit: Option<String>,
    seconds: Option<i32>,
    reason: Option<SuspensionReason>,
    occurred_at: OffsetDateTime,
}
