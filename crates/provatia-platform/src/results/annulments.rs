//! Annulling a question of an examination, a rescoring that gives everyone who
//! was given it its points ([`super::rescorings`]): whom it reaches, before it
//! is asked for, and who annulled what, and why, in a result.

use axum::Json;
use axum::extract::State;
use provatia_kernel_client::{self as kernel_client, AttemptResult, ItemInAnnulment, ProblemCode};
use serde::Serialize;
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::endpoints::published_or_closed;
use super::outcomes;
use super::rescored_versions::AskedRescorings;
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::kernel;
use crate::api::path_id::PathIds;
use crate::api::problem::{ApiError, KernelProblems};
use crate::id::{ExaminationId, ItemId};
use crate::records::Actor;
use crate::state::ApiState;

/// A question that was annulled in an examination.
#[derive(Debug, PartialEq, Serialize, ToSchema)]
pub(super) struct AnnulledItem {
    /// The item.
    #[schema(value_type = ItemId)]
    item: String,
    /// Who annulled it: the identifier of a staff member or of a platform
    /// credential; absent where another client of the kernel did, as
    /// `annulled_at` and `reason` are.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(value_type = String, required = false, nullable = false)]
    annulled_by: Option<Actor>,
    /// When.
    #[serde(
        with = "time::serde::rfc3339::option",
        skip_serializing_if = "Option::is_none"
    )]
    #[schema(required = false, nullable = false)]
    annulled_at: Option<OffsetDateTime>,
    /// Why, as they wrote it.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    reason: Option<String>,
}

/// The items that `result`, a revision, is the first to hold as annulled after
/// one that held those of `before`, each with who of `asked` annulled it:
/// nobody where another client of the kernel did.
pub(super) fn first_held<Items>(
    asked: &AskedRescorings,
    result: &AttemptResult<Items>,
    before: &[ItemInAnnulment],
) -> Vec<AnnulledItem> {
    let annulled = result.annulled_items.iter();
    annulled
        .filter(|annulled| !before.contains(annulled))
        .map(|annulled| {
            let asked = asked.get(&annulled.rescoring);
            AnnulledItem {
                item: annulled.item.to_string(),
                annulled_by: asked.map(|asked| asked.actor),
                annulled_at: asked.map(|asked| asked.asked_at),
                reason: asked.map(|asked| asked.reason.clone()),
            }
        })
        .collect()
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
    /// Whether the examination ranks its candidates or computes cohort scores,
    /// by which whoever had the question right may fall, since everyone has its
    /// points.
    compares_candidates: bool,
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
        compares_candidates: held.settings.rank.is_some()
            || !held.settings.cohort_scores.is_empty(),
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
