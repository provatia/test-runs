//! Whom annulling an item of a delivery reaches, and with how many points,
//! which a client reads before it rescores the delivery so.

use std::sync::Arc;

use axum::Json;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use provatia_qti_runtime::AnnulmentError;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::corrected_content::load_current;
use super::rescoring::{invalid, not_pinned};
use crate::api::problem::{ApiCredentialProblems, ApiError};
use crate::attempts::right_answers::maximum_score;
use crate::content::cache::ContentCache;
use crate::content::cached_test::CachedTest;
use crate::database::Transaction;
use crate::deliveries;
use crate::id::{DeliveryId, ItemId};
use crate::tenancy::authentication::Credential;
use crate::tenancy::scope::Scope;

/// What annulling an item of a delivery would do.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct Annulment {
    /// How many candidates were given the item, by now, in an attempt that is
    /// open or completed and no preview.
    #[schema(minimum = 0)]
    candidates: i64,
    /// How many of them were given it in an attempt that is open still, whose
    /// result has the points only once it is completed.
    #[schema(minimum = 0)]
    candidates_open: i64,
    /// The `SCORE` each of them has: the greatest that the version which
    /// scores the item declares. Absent where the kernel would refuse.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    maximum_score: Option<f64>,
    /// Why the kernel would refuse to annul the item; absent where it would
    /// not.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    refusal: Option<AnnulmentRefusal>,
}

provatia_api::named_values! {
    /// Why an item cannot be annulled.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum AnnulmentRefusal(
        "a reason an item cannot be annulled",
        "Why an item cannot be annulled."
    ) {
        /// It is annulled already.
        Annulled = "annulled",
        /// An external scorer gives an outcome of it: correct that score in
        /// each attempt, with `POST /v1/attempts/{attempt}/result/scores`.
        ScoredExternally = "scored_externally",
        /// It does not say how many points it gives at most: its response
        /// processing sets no `SCORE` that declares a `normal-maximum`, or
        /// sets another number beside it, such as a penalty. Rescore the
        /// delivery with a version of it that sets no number but `SCORE` and
        /// declares its `normal-maximum`, and then annul it.
        NoHighestScore = "no_highest_score",
    }
}

/// The points that every candidate given an item has once it is annulled.
pub(super) struct Points {
    /// The number of the version that says them, which scores the delivery.
    pub(super) version: i32,
    /// Its greatest `SCORE`, where it declares one.
    maximum_score: Option<f64>,
}

/// The points of `item`, for the delivery that `current` scores.
///
/// # Errors
///
/// Refuses an item that the test version does not pin, and one that is not
/// annulled, with why.
pub(super) fn points_of(current: &CachedTest, item: ItemId) -> Result<Points, ApiError> {
    read(current, item)?.map_err(|(_, detail)| invalid("item", [detail]))
}

/// The path of an annulment.
#[derive(Debug, Deserialize)]
pub(crate) struct AnnulmentPath {
    delivery: String,
    item: String,
}

#[utoipa::path(
    get,
    path = "/deliveries/{delivery}/annulments/{item}",
    operation_id = "get_annulment",
    tag = "deliveries",
    summary = "Read whom annulling an item reaches",
    description = "How many candidates of the delivery were given the item, and the points each has once a rescoring \
                   annuls it, or why the kernel would refuse to. Nothing is annulled by it.",
    params(
        ("delivery" = DeliveryId, Path, description = "The delivery"),
        ("item" = ItemId, Path, description = "The item"),
    ),
    responses(
        (status = 200, description = "What annulling the item would do", body = Annulment),
        (status = 404, description = "No such delivery, an item that its test version does not pin, or an identifier of another type: `not_found`"),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["deliveries:read"])),
)]
pub(crate) async fn get(
    credential: Credential,
    State(cache): State<Arc<ContentCache>>,
    path: Result<Path<AnnulmentPath>, PathRejection>,
) -> Result<Json<Annulment>, ApiError> {
    credential.require(Scope::DeliveriesRead)?;
    let Path(AnnulmentPath { delivery, item }) = path?;
    let id: DeliveryId = provatia_api::from_path(&delivery)?;
    let item: ItemId = provatia_api::from_path(&item)?;
    let (mut transaction, _) =
        deliveries::ends::begin_request(&credential.database, credential.tenant, id).await?;
    let delivery = deliveries::load(&mut transaction, id)
        .await?
        .ok_or_else(|| deliveries::not_found(id))?;
    let named = (credential.tenant, id);
    let current = load_current(&mut transaction, &cache, named, &delivery).await?;
    let points = read(&current, item).map_err(|_| {
        ApiError::not_found(format!("the delivery {id} delivers no version of {item}"))
    })?;
    let (candidates, candidates_open) = count_candidates(&mut transaction, id, item).await?;
    transaction.commit().await?;
    let (maximum_score, refusal) = match points {
        Ok(points) => (points.maximum_score, None),
        Err((refusal, _)) => (None, Some(refusal)),
    };
    Ok(Json(Annulment {
        candidates,
        candidates_open,
        maximum_score,
        refusal,
    }))
}

/// The points of `item`, those of its latest version where the test pins
/// several, or why it is not annulled, in words too.
fn read(
    current: &CachedTest,
    item: ItemId,
) -> Result<Result<Points, (AnnulmentRefusal, String)>, ApiError> {
    let pins = current.pins().values().filter(|pinned| pinned.item == item);
    let pinned = pins
        .max_by_key(|pinned| pinned.version)
        .ok_or_else(not_pinned)?;
    let content = current.item_at(&pinned.reference)?;
    if content.is_annulled() {
        let detail = "the item is annulled already".to_owned();
        return Ok(Err((AnnulmentRefusal::Annulled, detail)));
    }
    Ok(match content.annulled(content) {
        Ok(_) => Ok(Points {
            version: pinned.version,
            maximum_score: maximum_score(content.item()),
        }),
        Err(error) => {
            let (refusal, remedy) = match error {
                AnnulmentError::ScoredExternally(_) => (
                    AnnulmentRefusal::ScoredExternally,
                    "supply another score of each response in its place",
                ),
                AnnulmentError::NoHighestScore(_) | AnnulmentError::NoScore => (
                    AnnulmentRefusal::NoHighestScore,
                    "first rescore the delivery with a version of the item that sets no number but \
                     SCORE and declares its normal-maximum",
                ),
            };
            Err((refusal, format!("{error}: {remedy}")))
        }
    })
}

/// How many candidates of `delivery` were given `item`, and how many of them in
/// an attempt that is open: its place in the plan of an attempt is in one of
/// the runs of places that the attempt's test session has given, as the
/// runtime writes them.
async fn count_candidates(
    transaction: &mut Transaction,
    delivery: DeliveryId,
    item: ItemId,
) -> Result<(i64, i64), sqlx::Error> {
    sqlx::query_as(
        "SELECT count(DISTINCT attempt.candidate),
                count(DISTINCT attempt.candidate) FILTER (WHERE attempt.state <> 'completed')
         FROM attempts attempt JOIN attempt_plans plan USING (tenant_id, attempt_id),
              unnest(array_positions(plan.item_ids, $2)) AS place
         WHERE attempt.delivery_id = $1 AND attempt.removal_job IS NULL AND NOT attempt.preview
           AND jsonb_path_exists(attempt.test_session,
                                 'strict $.state.given[*] ? (@[0] <= $place && $place < @[1])',
                                 jsonb_build_object('place', place - 1), true)",
    )
    .bind(delivery.uuid())
    .bind(item.uuid())
    .fetch_one(&mut **transaction)
    .await
}
