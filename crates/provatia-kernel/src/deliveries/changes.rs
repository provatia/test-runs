//! The change of a delivery by a merge patch, made on it as its client read
//! it.

use std::sync::Arc;

use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use serde::Serialize;
use serde_json::json;
use time::OffsetDateTime;
use utoipa::ToSchema;

use provatia_api::{EntityTag, IfMatch, MERGE_PATCH, ObjectPatch, Tagged, member};

use super::engine_credentials::{self, CatEngineCredentials};
use super::{
    Delivery, DeliveryState, ReviewPolicy, SafeExamBrowser, delivery_columns, ends, not_found,
    retrieve, schedules, select_deliveries,
};
use crate::api::body::MergePatch;
use crate::api::problem::{ApiCredentialProblems, ApiError, Code, Problem};
use crate::cat_engines::sections::EngineCredentials;
use crate::cat_engines::{self, CatEngines, CredentialKeys};
use crate::content::cache::ContentCache;
use crate::content::cached_test::CachedTest;
use crate::content::test_content;
use crate::database::Transaction;
use crate::events::{self, EventActor, EventType, NewEvent, Resource};
use crate::id::{DeliveryId, TenantId};
use crate::tenancy::authentication::Credential;
use crate::tenancy::scope::Scope;

/// A change of a delivery's keys of Safe Exam Browser.
type UpdateSafeExamBrowser = ObjectPatch<SafeExamBrowser>;

/// A request to change a delivery: its title, its review policy, its end,
/// the schedule of its test parts, its keys of Safe Exam Browser, the
/// credentials of its CAT engines, or several of them.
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
    /// The keys of Safe Exam Browser that change, of an open delivery.
    #[schema(nullable = false)]
    safe_exam_browser: Option<UpdateSafeExamBrowser>,
    /// The new credentials of each CAT engine its adaptive sections
    /// reference, at most 16, one for each engine.
    #[schema(value_type = Option<Vec<CatEngineCredentials>>, nullable = false, max_items = 16)]
    cat_engine_credentials: Option<Vec<EngineCredentials>>,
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
                member::rfc3339_time(value).map(EndChange::To)
            }
        });
        let part_schedule = schedules::read(&mut members);
        let safe_exam_browser =
            UpdateSafeExamBrowser::read(&mut members, "safe_exam_browser", SafeExamBrowser::read);
        let cat_engine_credentials = engine_credentials::read(&mut members);
        members.finish(Some(Self {
            title,
            review_policy,
            ends_at,
            part_schedule,
            safe_exam_browser,
            cat_engine_credentials,
        }))
    }

    /// The credentials of CAT engines it gives, none when it gives none.
    fn credentials_given(&self) -> &[EngineCredentials] {
        self.cat_engine_credentials.as_deref().unwrap_or_default()
    }
}

/// `delivery` with its entity tag.
pub(super) fn tagged(delivery: Delivery) -> Tagged<Delivery> {
    Tagged::new(entity_tag(&delivery), delivery)
}

/// The entity tag of `delivery`, of what a change of it changes. The
/// credentials of its CAT engines, which its representation leaves out, are
/// in it by the number of times they were given, a column of the row that a
/// change locks: a query that waited for the lock reads that row as it is
/// then, and other tables as they were before (PostgreSQL, "Read Committed
/// Isolation Level").
fn entity_tag(delivery: &Delivery) -> EntityTag {
    EntityTag::of_value(&(
        EntityTag::of::<UpdateDelivery>(delivery),
        delivery.engine_credential_changes,
    ))
}

/// What the event of a delivery's change holds: each member a client may
/// change, as it is since, but the keys of Safe Exam Browser, which a
/// credential that reads events without `deliveries:read` may not read, and
/// the credentials of CAT engines, which none may.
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

/// Records that `actor` changed a delivery of `tenant`, which since is
/// `delivery`.
pub(super) async fn record(
    transaction: &mut Transaction,
    (tenant, actor): (TenantId, EventActor),
    delivery: &Delivery,
) -> Result<(), sqlx::Error> {
    let updated = NewEvent {
        kind: EventType::DeliveryUpdated,
        actor,
        resource: Resource::Delivery(delivery.id),
        state: json!(UpdatedState {
            title: &delivery.title,
            review_policy: delivery.review_policy,
            ends_at: delivery.ends_at,
            part_schedule: delivery.part_schedule.as_deref(),
        }),
        preview: false,
    };
    events::insert(transaction, tenant, updated).await
}

#[utoipa::path(
    patch,
    path = "/deliveries/{delivery}",
    operation_id = "update_delivery",
    tag = "deliveries",
    summary = "Update a delivery",
    description = "Changes the delivery's title, its review policy, its end, the schedule of its test parts, its keys of \
                   Safe Exam Browser, the credentials of its CAT engines, or several of them, as a JSON merge patch \
                   gives them: a member the body omits keeps its value, and `ends_at` as `null` removes the end. \
                   Nothing else of a delivery changes, its test version included. The end and the keys of a closed \
                   delivery, one whose end has passed included, do not change, and the schedule changes only until an \
                   attempt of the delivery starts, under the checks of its creation. The credentials are given for \
                   each engine at once, and stored once the token endpoint of each has granted an access token; an \
                   attempt that waits for an engine then goes on. The change is made on the delivery as the client \
                   read it: `If-Match` names the `ETag` of its `GET` or of its last change.",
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
        (status = 422, description = "A member of the body is invalid, `ends_at` is not in the future, the schedule does not fit the test's parts, the credentials are not those of the test's CAT engines, the body names what cannot change, the kernel holds no key to seal credentials with, or a CAT engine or token endpoint is at an address the kernel does not call: `invalid_request`, `content_not_deliverable`, `cat_engine_refused`", body = Problem, content_type = "application/problem+json"),
        (status = 428, description = "The request has no `If-Match`: `precondition_required`", body = Problem, content_type = "application/problem+json"),
        (status = 502, description = "The token endpoint of a CAT engine could not be reached, or granted no access token: `cat_engine_failed`", body = Problem, content_type = "application/problem+json"),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["deliveries:write"])),
)]
pub(crate) async fn update(
    credential: Credential,
    State(cache): State<Arc<ContentCache>>,
    State(engines): State<Arc<CatEngines>>,
    State(keys): State<Option<CredentialKeys>>,
    delivery: Result<Path<String>, PathRejection>,
    if_match: IfMatch,
    body: Result<MergePatch, ApiError>,
) -> Result<Tagged<Delivery>, ApiError> {
    credential.require(Scope::DeliveriesWrite)?;
    let id: DeliveryId = provatia_api::from_path(&delivery?.0)?;
    let request = UpdateDelivery::read(body)?;
    if let Some(given) = &request.cat_engine_credentials {
        // Asked before the delivery is locked, since a token endpoint may
        // take long to answer.
        let read = retrieve(&credential, id).await?;
        if_match.check(&entity_tag(&read))?;
        let on = (&credential.database, credential.tenant, id);
        cat_engines::sections::check_new_credentials(&engines, on, given).await?;
    }
    // An end that has passed is applied first, so that the delivery it
    // closed refuses a change of its end.
    let (mut transaction, _) =
        ends::begin_request(&credential.database, credential.tenant, id).await?;
    // Read before the delivery's row is locked, which would keep every start
    // of the delivery waiting for the reading.
    let content = match &request.part_schedule {
        Some(_) => Some(delivered_test(&mut transaction, &cache, credential.tenant, id).await?),
        None => None,
    };
    // Locked as the update locks it, so that no other change, and no closing,
    // comes between what is read here and the change.
    let read: Delivery = sqlx::query_as(select_deliveries!(
        "WHERE delivery_id = $1 AND removal_job IS NULL FOR NO KEY UPDATE"
    ))
    .bind(id.uuid())
    .fetch_optional(&mut *transaction)
    .await?
    .ok_or_else(|| not_found(id))?;
    if_match.check(&entity_tag(&read))?;
    if read.state == DeliveryState::Closed
        && (request.ends_at.is_some() || request.safe_exam_browser.is_some())
    {
        return Err(ApiError::new(
            Code::DeliveryClosed,
            format!("the delivery {id} is closed, so its end and keys do not change"),
        ));
    }
    if let Some(change) = request.ends_at {
        if let EndChange::To(ends_at) = change {
            ends::check(&mut transaction, ends_at).await?;
        }
        ends::schedule(&mut transaction, credential.tenant, id, change.ends_at()).await?;
    }
    if let Some((schedule, content)) = request.part_schedule.as_ref().zip(content) {
        check_schedule_change(&mut transaction, id, schedule, &content).await?;
    }
    let held = read.safe_exam_browser.as_ref();
    let browser = request.safe_exam_browser.as_ref();
    let browser = browser
        .map(|change| change.made_to(held, SafeExamBrowser::read))
        .transpose()?;
    let given = request.credentials_given();
    if !given.is_empty() {
        let key = engine_credentials::sealing_key(keys.as_ref())?;
        let of = (credential.tenant, id);
        cat_engines::sections::replace_credentials(&mut transaction, key, of, given).await?;
    }
    let changed = store(&mut transaction, id, (&request, browser.as_ref())).await?;
    let delivery = match changed {
        Some(delivery) => {
            let by = (credential.tenant, credential.actor());
            record(&mut transaction, by, &delivery).await?;
            delivery
        }
        None => read,
    };
    transaction.commit().await?;
    Ok(tagged(delivery))
}

/// Stores what `request` changes of the delivery `id`, whose row is locked, with
/// `browser`, the keys of Safe Exam Browser that it makes, but without the
/// credentials of its CAT engines, and returns the delivery only when the
/// request changes it, so that an event records each change and no other
/// request. Credentials given are a change, which it counts: those sealed
/// under a lost key cannot be compared with them.
async fn store(
    transaction: &mut Transaction,
    id: DeliveryId,
    (request, browser): (&UpdateDelivery, Option<&SafeExamBrowser>),
) -> Result<Option<Delivery>, sqlx::Error> {
    sqlx::query_as(concat!(
        "UPDATE deliveries
         SET title = coalesce($2, title), review_policy = coalesce($3, review_policy),
             ends_at = CASE WHEN $4 THEN $5 ELSE ends_at END,
             part_schedule = coalesce($6, part_schedule),
             safe_exam_browser_config_key = coalesce($7, safe_exam_browser_config_key),
             safe_exam_browser_browser_exam_keys = coalesce($8, safe_exam_browser_browser_exam_keys),
             engine_credential_changes = engine_credential_changes + $9::integer
         WHERE delivery_id = $1 AND removal_job IS NULL
           AND ($9 OR (coalesce($2, title), coalesce($3, review_policy),
                       CASE WHEN $4 THEN $5 ELSE ends_at END, coalesce($6, part_schedule),
                       coalesce($7, safe_exam_browser_config_key),
                       coalesce($8, safe_exam_browser_browser_exam_keys))
                      IS DISTINCT FROM (title, review_policy, ends_at, part_schedule,
                                        safe_exam_browser_config_key,
                                        safe_exam_browser_browser_exam_keys))
         RETURNING ",
        delivery_columns!()
    ))
    .bind(id.uuid())
    .bind(&request.title)
    .bind(request.review_policy)
    .bind(request.ends_at.is_some())
    .bind(request.ends_at.and_then(EndChange::ends_at))
    .bind(request.part_schedule.as_ref().map(sqlx::types::Json))
    .bind(browser.map(|keys| &keys.config_key))
    .bind(browser.map(|keys| &keys.browser_exam_keys))
    .bind(!request.credentials_given().is_empty())
    .fetch_optional(&mut **transaction)
    .await
}

/// The test version that the delivery `id` of `tenant` delivers to its end.
async fn delivered_test(
    transaction: &mut Transaction,
    cache: &ContentCache,
    tenant: TenantId,
    id: DeliveryId,
) -> Result<Arc<CachedTest>, ApiError> {
    let delivery = super::load(transaction, id)
        .await?
        .ok_or_else(|| not_found(id))?;
    let (test, version) = (delivery.test, delivery.test_version);
    test_content::content(transaction, cache, tenant, test, version).await
}

/// Refuses the schedule `schedule` for the delivery `id` unless it fits the
/// parts of `content`, its test version, and no attempt of it has started.
/// The delivery's row is locked, which a start's lock FOR SHARE waits for
/// (PostgreSQL, "Row-Level Locks"), so that a start either committed first,
/// and is found, or starts with the new schedule.
async fn check_schedule_change(
    transaction: &mut Transaction,
    id: DeliveryId,
    schedule: &[schedules::ScheduledPart],
    content: &CachedTest,
) -> Result<(), ApiError> {
    let started: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT FROM attempts WHERE delivery_id = $1)")
            .bind(id.uuid())
            .fetch_one(&mut **transaction)
            .await?;
    if started {
        return Err(ApiError::new(
            Code::AttemptStarted,
            format!("an attempt of the delivery {id} has started, so its schedule does not change"),
        ));
    }
    schedules::check(schedule, content)
}
