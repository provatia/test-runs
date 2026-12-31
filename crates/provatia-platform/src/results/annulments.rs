//! Annulling a question of an examination, a rescoring that gives everyone who
//! was given it its points ([`super::rescorings`]): whom it reaches, before it
//! is asked for, and who annulled what, and why, in a result.

use axum::Json;
use axum::extract::State;
use provatia_kernel_client::{self as kernel_client, AttemptResult, ProblemCode};
use serde::Serialize;
use sqlx::PgConnection;
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::endpoints::published_or_closed;
use super::outcomes;
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::kernel;
use crate::api::path_id::PathIds;
use crate::api::problem::{ApiError, KernelProblems};
use crate::id::{ExaminationId, ItemId};
use crate::records::Actor;
use crate::state::ApiState;

/// A question that was annulled in an examination.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema, sqlx::FromRow)]
pub(super) struct AnnulledItem {
    /// The item.
    #[sqlx(rename = "content_id")]
    #[schema(value_type = ItemId)]
    item: String,
    /// Who annulled it: the identifier of a staff member or of a platform
    /// credential.
    #[sqlx(flatten)]
    #[schema(value_type = String)]
    annulled_by: Actor,
    /// When.
    #[sqlx(rename = "asked_at")]
    #[serde(with = "time::serde::rfc3339")]
    annulled_at: OffsetDateTime,
    /// Why, as they wrote it.
    reason: String,
}

/// Every annulment of an item of `examination` that the kernel accepted, in
/// order.
pub(super) async fn list(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<Vec<AnnulledItem>, sqlx::Error> {
    sqlx::query_as(
        "SELECT content_id, actor, actor_id, asked_at, reason FROM rescorings
         WHERE examination_id = $1 AND version IS NULL AND number IS NOT NULL
         ORDER BY asked_at, rescoring_id",
    )
    .bind(examination)
    .fetch_all(transaction)
    .await
}

/// Those of `annulments`, in order, that `result`, a revision, is the first to
/// hold after one that held the items `before` as annulled.
pub(super) fn first_held<Items>(
    annulments: &[AnnulledItem],
    result: &AttemptResult<Items>,
    before: &[kernel_client::ItemId],
) -> Vec<AnnulledItem> {
    let annulled = result.annulled_items.iter();
    annulled
        .filter(|item| !before.contains(item))
        .filter_map(|item| {
            let of_item = annulments.iter().filter(|held| held.item == item.as_str());
            done_by(of_item, |held| held.annulled_at, result.revised_at).cloned()
        })
        .collect()
}

/// Which of `asked`, rescorings with the same thing in order, each last asked
/// for at `asked_at`, did what a revision of `revised_at` holds.
pub(super) fn done_by<'a, T>(
    mut asked: impl DoubleEndedIterator<Item = &'a T> + Clone,
    asked_at: impl Fn(&T) -> OffsetDateTime,
    revised_at: OffsetDateTime,
) -> Option<&'a T> {
    let earlier = asked.clone().rfind(|held| asked_at(held) <= revised_at);
    // One whose answer was lost has the time it was last asked for, which can
    // follow what it did.
    earlier.or_else(|| asked.next())
}

provatia_api::named_values! {
    /// Why a question cannot be annulled.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum AnnulmentRefusal(
        "a reason a question cannot be annulled",
        "Why a question cannot be annulled."
    ) {
        /// It is annulled already.
        Annulled = "annulled",
        /// A person gives its score, which is corrected in each result.
        Marked = "marked",
        /// It does not say how many points it gives at most, or gives another
        /// number beside them, such as a penalty. Rescore the examination
        /// with a version that sets no number but `SCORE` and declares its
        /// `normal-maximum`, and then annul the question.
        NoHighestScore = "no_highest_score",
    }
}

/// What annulling a question of an examination would do.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct AnnulmentOfQuestion {
    /// How many candidates were given the question by now.
    #[schema(minimum = 0)]
    candidates: u64,
    /// How many of them still write, and have its points once they have ended.
    #[schema(minimum = 0)]
    still_writing: u64,
    /// The points each of them has then; absent where the question cannot be
    /// annulled.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    maximum: Option<f64>,
    /// Whether a CAT engine computes a score of the test, such as an ability,
    /// which stays as it was.
    leaves_engine_score: bool,
    /// Why the question cannot be annulled; absent where it can.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    refusal: Option<AnnulmentRefusal>,
}

#[utoipa::path(
    get,
    path = "/examinations/{examination}/annulments/{item}",
    operation_id = "get_annulment",
    tag = "results",
    summary = "Read whom annulling a question reaches",
    description = "How many candidates of the examination were given the question, by now, and the points each of \
                   them has once `POST /v1/examinations/{examination}/rescoring` annuls it, or why it cannot. \
                   Nothing is annulled by it.",
    params(
        ("examination" = ExaminationId, Path, description = "The examination, published or closed"),
        ("item" = ItemId, Path, description = "The question"),
    ),
    responses(
        (status = 200, description = "What annulling the question would do", body = AnnulmentOfQuestion),
        (status = 404, description = "No examination or no item of its test has the identifier: `not_found`"),
        (status = 409, description = "The examination is a draft: `examination_not_published`"),
        KernelProblems,
    ),
    security(("staff_session" = ["results:write"]), ("platform_credential" = ["results:write"])),
)]
pub(crate) async fn get(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    PathIds(examination, item): PathIds<ExaminationId, ItemId>,
) -> Result<Json<AnnulmentOfQuestion>, ApiError> {
    let organization = authenticated.organization();
    let read = (examination, Scope::ResultsWrite);
    let (mut transaction, held, delivery) =
        published_or_closed(&state, organization, authenticated.actor(), read).await?;
    let client = kernel::client_in(&state, &mut transaction, organization).await?;
    transaction.commit().await?;
    let named = kernel_client::ItemId::from(item.to_string());
    let annulment = client
        .get_annulment(&delivery, &named)
        .await
        .map_err(|error| match error.problem() {
            Some(problem) if problem.code == ProblemCode::NotFound => {
                ApiError::not_found(format!("the test of {examination} presents no item {item}"))
            }
            _ => kernel::failure(&error),
        })?;
    let leaves_engine_score =
        outcomes::are_from_an_engine(&state, &client, organization, &held).await?;
    Ok(Json(AnnulmentOfQuestion {
        leaves_engine_score,
        candidates: annulment.candidates,
        still_writing: annulment.candidates_open,
        maximum: annulment.maximum_score,
        refusal: annulment.refusal.map(|refusal| match refusal {
            kernel_client::AnnulmentRefusal::Annulled => AnnulmentRefusal::Annulled,
            kernel_client::AnnulmentRefusal::ScoredExternally => AnnulmentRefusal::Marked,
            kernel_client::AnnulmentRefusal::NoHighestScore => AnnulmentRefusal::NoHighestScore,
        }),
    }))
}
