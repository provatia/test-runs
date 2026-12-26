//! The review policy a client gives one attempt in place of its delivery's.

use std::sync::Arc;

use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use provatia_api::member;
use utoipa::ToSchema;

use crate::api::body::Members;
use crate::api::problem::{ApiCredentialProblems, ApiError, Code, Problem};
use crate::attempts::session::begin_reading;
use crate::attempts::{AttemptState, not_found};
use crate::content::cache::ContentCache;
use crate::deliveries::ReviewPolicy;
use crate::id::AttemptId;
use crate::tenancy::authentication::Credential;
use crate::tenancy::scope::Scope;

/// A review policy a client gives one completed attempt.
#[derive(Debug, ToSchema)]
struct AttemptReviewPolicy {
    /// The review policy, which holds for the attempt in the place of its
    /// delivery's.
    review_policy: ReviewPolicy,
}

impl AttemptReviewPolicy {
    fn read(body: Result<Members, ApiError>) -> Result<Self, ApiError> {
        let mut members = body?;
        let review_policy = members.required("review_policy", member::enumerated::<ReviewPolicy>);
        members.finish(review_policy.map(|review_policy| Self { review_policy }))
    }
}

#[utoipa::path(
    put,
    path = "/attempts/{attempt}/review-policy",
    operation_id = "set_attempt_review_policy",
    tag = "attempts",
    summary = "Give a completed attempt its own review policy",
    description = "Gives the completed attempt a review policy of its own, which holds for its review in the place of \
                   its delivery's, whatever the delivery's becomes. The same request repeated \
                   changes nothing more.",
    params(("attempt" = AttemptId, Path, description = "The attempt, completed")),
    request_body(content = AttemptReviewPolicy, content_type = "application/json"),
    responses(
        (status = 204, description = "The attempt's review policy is the one given"),
        (status = 400, description = "The path cannot be decoded, or the body is not JSON: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such attempt, or an identifier of another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The attempt is not completed: `attempt_not_completed`", body = Problem, content_type = "application/problem+json"),
        (status = 413, description = "The body is longer than the endpoint accepts, which the API conventions give: `body_too_large`", body = Problem, content_type = "application/problem+json"),
        (status = 415, description = "The body is not `application/json`: `unsupported_media_type`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The body is invalid: `invalid_request`", body = Problem, content_type = "application/problem+json"),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["deliveries:write"])),
)]
pub(crate) async fn set_review_policy(
    credential: Credential,
    State(cache): State<Arc<ContentCache>>,
    attempt: Result<Path<String>, PathRejection>,
    body: Result<Members, ApiError>,
) -> Result<StatusCode, ApiError> {
    credential.require(Scope::DeliveriesWrite)?;
    let id: AttemptId = provatia_api::from_path(&attempt?.0)?;
    let request = AttemptReviewPolicy::read(body)?;
    // A time limit or an end that has passed completes the attempt first.
    let (mut transaction, _) =
        begin_reading(&credential.database, &cache, (credential.tenant, id)).await?;
    let state: AttemptState = sqlx::query_scalar(
        "UPDATE retrievable_attempts SET review_policy = $2 WHERE attempt_id = $1 RETURNING state",
    )
    .bind(id.uuid())
    .bind(request.review_policy)
    .fetch_optional(&mut *transaction)
    .await?
    .ok_or_else(|| not_found(id))?;
    // Dropped, the transaction leaves the attempt as it was.
    if state != AttemptState::Completed {
        return Err(ApiError::new(
            Code::AttemptNotCompleted,
            format!("the attempt {id} is not completed, so it has no review policy of its own"),
        ));
    }
    transaction.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
