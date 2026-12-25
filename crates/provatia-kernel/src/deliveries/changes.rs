//! The change of a delivery by a merge patch, made on it as its client read
//! it.

use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use serde::Serialize;
use serde_json::json;
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use provatia_api::{EntityTag, IfMatch, MERGE_PATCH, Tagged, member};

use super::{
    Delivery, DeliveryState, ReviewPolicy, SafeExamBrowser, delivery_columns, ends, future_time,
    load, not_found, schedules, select_deliveries,
};
use crate::api::authentication::Credential;
use crate::api::body::MergePatch;
use crate::api::problem::{ApiCredentialProblems, ApiError, Code, Problem};
use crate::content::test_content;
use crate::database::Transaction;
use crate::events::{self, EventType, NewEvent, Resource};
use crate::id::{DeliveryId, TenantId, TestId};
use crate::instance::Instance;
use crate::tenancy::scope::Scope;

/// A request to change a delivery: its title, its review policy, its end,
/// the schedule of its test parts, its keys of Safe Exam Browser, or several
/// of them.
#[derive(Debug, ToSchema)]
pub(super) struct UpdateDelivery {
    /// The new title, of 1 to 255 characters.
    #[schema(nullable = false, min_length = 1, max_length = 255)]
    title: Option<String>,
    /// The new review policy.
    #[schema(nullable = false)]
    review_policy: Option<ReviewPolicy>,
    /// The new end, an RFC 3339 time in the future, or `null`, which
    /// removes the end.
    #[schema(value_type = Option<OffsetDateTime>)]
    ends_at: Option<EndChange>,
    /// The new schedule of its test parts, which changes until an attempt
    /// of the delivery starts.
    #[schema(nullable = false, max_items = 100)]
    part_schedule: Option<Vec<schedules::ScheduledPart>>,
    /// The new keys of Safe Exam Browser, of an open delivery.
    #[schema(nullable = false)]
    safe_exam_browser: Option<SafeExamBrowser>,
}

/// A change of a delivery's end.
#[derive(Debug, Clone, Copy)]
enum EndChange {
    /// The end becomes this time.
    To(OffsetDateTime),
    /// The delivery no longer has an end.
    Removed,
}

impl EndChange {
    /// The end the delivery has after the change.
    fn ends_at(self) -> Option<OffsetDateTime> {
        match self {
            EndChange::To(ends_at) => Some(ends_at),
            EndChange::Removed => None,
        }
    }
}

impl UpdateDelivery {
    fn read(body: Result<MergePatch, ApiError>) -> Result<Self, ApiError> {
        let mut members = body?.0;
        let title = members.optional("title", member::short_string);
        let review_policy = members.optional("review_policy", member::enumerated::<ReviewPolicy>);
        let ends_at = members.optional("ends_at", |value| {
            if value.is_null() {
                Ok(EndChange::Removed)
            } else {
                future_time(value).map(EndChange::To)
            }
        });
        let part_schedule = schedules::read(&mut members);
        let safe_exam_browser = members.optional_object("safe_exam_browser", SafeExamBrowser::read);
        members.finish(Some(Self {
            title,
            review_policy,
            ends_at,
            part_schedule,
            safe_exam_browser,
        }))
    }
}

/// What the event of a delivery's change holds: each member a client may
/// change, as it is since, but the keys of Safe Exam Browser, which a
/// credential that reads events without `deliveries:read` may not read.
#[derive(Debug, Serialize)]
struct UpdatedState<'a> {
    title: &'a str,
    review_policy: ReviewPolicy,
    #[serde(
        with = "time::serde::rfc3339::option",
        skip_serializing_if = "Option::is_none"
    )]
    ends_at: Option<OffsetDateTime>,
    #[serde(skip_serializing_if = "Option::is_none")]
    part_schedule: Option<&'a [schedules::ScheduledPart]>,
}

#[utoipa::path(
    patch,
    path = "/deliveries/{delivery}",
    operation_id = "update_delivery",
    tag = "deliveries",
    summary = "Update a delivery",
    description = "Changes the delivery's title, its review policy, its end, the schedule of its test parts, its keys of \
                   Safe Exam Browser, or several of them, as a JSON merge patch gives them: a member the body omits \
                   keeps its value, and `ends_at` as `null` removes the end. Nothing else of a delivery changes, its \
                   test version included. The end and the keys of a closed delivery, one whose end has passed \
                   included, do not change, and the schedule changes only until an attempt of the delivery starts, \
                   under the checks of its creation. The change is made on the delivery as the client read it: \
                   `If-Match` names the `ETag` of its `GET` or of its last change.",
    params(("delivery" = DeliveryId, Path, description = "The delivery"), IfMatch),
    request_body(content = UpdateDelivery, content_type = MERGE_PATCH),
    responses(
        (status = 200, description = "The delivery, changed", body = Delivery, headers(
            ("ETag" = String, description = "The entity tag of what a change of the delivery changes"),
        )),
        (status = 400, description = "The path cannot be decoded, or the body is not JSON: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such delivery, or an identifier of another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 413, description = "The body is longer than the endpoint accepts, which the API conventions give: `body_too_large`", body = Problem, content_type = "application/problem+json"),
        (
            status = 415,
            description = "The body is not `application/merge-patch+json`: `unsupported_media_type`",
            body = Problem,
            content_type = "application/problem+json",
            headers(("Accept-Patch" = String, description = "`application/merge-patch+json`, the patch format the endpoint takes"))
        ),
        (status = 409, description = "The request changes the end or the keys of a closed delivery, or the schedule of one an attempt of which has started: `delivery_closed`, `attempt_started`", body = Problem, content_type = "application/problem+json"),
        (status = 412, description = "The delivery was changed since it was read, as `If-Match` names it: `precondition_failed`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "A member of the body is invalid, `ends_at` is not in the future, the schedule does not fit the test's parts, or the body names what cannot change: `invalid_request`", body = Problem, content_type = "application/problem+json"),
        (status = 428, description = "The request has no `If-Match`: `precondition_required`", body = Problem, content_type = "application/problem+json"),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["deliveries:write"])),
)]
pub(crate) async fn update(
    credential: Credential,
    State(instance): State<Instance>,
    delivery: Result<Path<String>, PathRejection>,
    if_match: IfMatch,
    body: Result<MergePatch, ApiError>,
) -> Result<Tagged<Delivery>, ApiError> {
    credential.require(Scope::DeliveriesWrite)?;
    let id: DeliveryId = provatia_api::from_path(&delivery?.0)?;
    let request = UpdateDelivery::read(body)?;
    // An end that has passed is applied first, so that the delivery it
    // closed refuses a change of its end.
    let (mut transaction, _) =
        ends::begin_request(&credential.database, credential.tenant, id).await?;
    // Locked as the update locks it, so that no other change comes between
    // the tag compared and the change.
    let read: Option<Delivery> = sqlx::query_as(select_deliveries!(
        "WHERE delivery_id = $1 AND removal IS NULL FOR NO KEY UPDATE"
    ))
    .bind(id.uuid())
    .fetch_optional(&mut *transaction)
    .await?;
    if_match.check(&EntityTag::of::<UpdateDelivery>(
        &read.ok_or_else(|| not_found(id))?,
    ))?;
    if request.ends_at.is_some() || request.safe_exam_browser.is_some() {
        refuse_closed(&mut transaction, id).await?;
    }
    if let Some(change) = request.ends_at {
        ends::schedule(&mut transaction, credential.tenant, id, change.ends_at()).await?;
    }
    if let Some(schedule) = &request.part_schedule {
        check_schedule_change(
            &mut transaction,
            &instance,
            (credential.tenant, id),
            schedule,
        )
        .await?;
    }
    // The update returns the delivery only when the request changes it, so
    // that an event records each change and no other request.
    let changed: Option<Delivery> = sqlx::query_as(concat!(
        "UPDATE deliveries
         SET title = coalesce($2, title), review_policy = coalesce($3, review_policy),
             ends_at = CASE WHEN $4 THEN $5 ELSE ends_at END,
             part_schedule = coalesce($6, part_schedule),
             safe_exam_browser_config_key = coalesce($7, safe_exam_browser_config_key),
             safe_exam_browser_browser_exam_keys = coalesce($8, safe_exam_browser_browser_exam_keys)
         WHERE delivery_id = $1 AND removal IS NULL
           AND (coalesce($2, title), coalesce($3, review_policy),
                CASE WHEN $4 THEN $5 ELSE ends_at END, coalesce($6, part_schedule),
                coalesce($7, safe_exam_browser_config_key),
                coalesce($8, safe_exam_browser_browser_exam_keys))
               IS DISTINCT FROM (title, review_policy, ends_at, part_schedule,
                                 safe_exam_browser_config_key, safe_exam_browser_browser_exam_keys)
         RETURNING ",
        delivery_columns!()
    ))
    .bind(id.uuid())
    .bind(request.title)
    .bind(request.review_policy)
    .bind(request.ends_at.is_some())
    .bind(request.ends_at.and_then(EndChange::ends_at))
    .bind(request.part_schedule.as_ref().map(sqlx::types::Json))
    .bind(
        request
            .safe_exam_browser
            .as_ref()
            .map(|keys| &keys.config_key),
    )
    .bind(
        request
            .safe_exam_browser
            .as_ref()
            .map(|keys| &keys.browser_exam_keys),
    )
    .fetch_optional(&mut *transaction)
    .await?;
    let delivery = match changed {
        Some(delivery) => {
            events::insert(
                &mut transaction,
                credential.tenant,
                NewEvent {
                    kind: EventType::DeliveryUpdated,
                    actor: credential.actor(),
                    resource: Resource::Delivery(id),
                    state: json!(UpdatedState {
                        title: &delivery.title,
                        review_policy: delivery.review_policy,
                        ends_at: delivery.ends_at,
                        part_schedule: delivery.part_schedule.as_deref(),
                    }),
                    preview: false,
                },
            )
            .await?;
            delivery
        }
        None => load(&mut transaction, id)
            .await?
            .ok_or_else(|| not_found(id))?,
    };
    transaction.commit().await?;
    Ok(Tagged::of::<UpdateDelivery>(delivery))
}

/// Refuses the schedule `schedule` for the delivery `id` of `tenant` unless
/// it fits the parts of its test version and no attempt of the delivery has
/// started. The delivery's row is locked FOR UPDATE, which a start's lock
/// FOR SHARE blocks (PostgreSQL, "Row-Level Locks"), so that a start either
/// committed first, and is found, or waits for the change and starts with
/// the new schedule.
async fn check_schedule_change(
    transaction: &mut Transaction,
    instance: &Instance,
    (tenant, id): (TenantId, DeliveryId),
    schedule: &[schedules::ScheduledPart],
) -> Result<(), ApiError> {
    let (test, version, started): (Uuid, i32, bool) = sqlx::query_as(
        "SELECT test_id, test_version,
                EXISTS (SELECT FROM attempts a
                        WHERE a.tenant_id = d.tenant_id AND a.delivery_id = d.delivery_id)
         FROM deliveries d WHERE delivery_id = $1 AND removal IS NULL FOR UPDATE",
    )
    .bind(id.uuid())
    .fetch_optional(&mut **transaction)
    .await?
    .ok_or_else(|| not_found(id))?;
    if started {
        return Err(ApiError::new(
            Code::AttemptStarted,
            format!("an attempt of the delivery {id} has started, so its schedule does not change"),
        ));
    }
    let content = test_content::content(
        transaction,
        &instance.content_cache,
        tenant,
        TestId::from(test),
        version,
    )
    .await?;
    schedules::check(schedule, &content)
}

/// Locks the delivery `id` and refuses a change of its end or its keys of
/// Safe Exam Browser while it is closed.
async fn refuse_closed(transaction: &mut Transaction, id: DeliveryId) -> Result<(), ApiError> {
    let state: DeliveryState = sqlx::query_scalar(
        "SELECT state FROM deliveries WHERE delivery_id = $1 AND removal IS NULL FOR UPDATE",
    )
    .bind(id.uuid())
    .fetch_optional(&mut **transaction)
    .await?
    .ok_or_else(|| not_found(id))?;
    if state == DeliveryState::Closed {
        return Err(ApiError::new(
            Code::DeliveryClosed,
            format!("the delivery {id} is closed, so its end and keys do not change"),
        ));
    }
    Ok(())
}
