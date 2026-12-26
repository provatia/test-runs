//! The deliveries of an item: those whose test version pins a version of it.

use axum::Json;
use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::extract::{Path, Query};
use provatia_api::{Page, PageQuery};
use serde::Serialize;
use utoipa::ToSchema;
use uuid::Uuid;

use super::{not_found, versions};
use crate::api::problem::{ApiCredentialProblems, ApiError, Problem};
use crate::database::tenant_transaction;
use crate::id::{ContentId, ContentKind, DeliveryId, ItemId};
use crate::tenancy::authentication::Credential;
use crate::tenancy::scope::Scope;

/// A delivery whose test version pins a version of an item.
#[derive(Debug, Serialize, ToSchema, sqlx::FromRow)]
pub(crate) struct DeliveryOfItem {
    /// The delivery.
    #[sqlx(rename = "delivery_id", try_from = "Uuid")]
    delivery: DeliveryId,
    /// The number of each version of the item that scores its attempts, in
    /// order: the one the last rescoring with the item put in place, or else
    /// those the test version pins.
    #[schema(min_items = 1, minimum = 1)]
    versions: Vec<i32>,
    /// Whether the item is annulled there, so that every candidate given it
    /// has its points.
    annulled: bool,
}

#[utoipa::path(
    get,
    path = "/content/{item}/deliveries",
    operation_id = "list_item_deliveries",
    tag = "deliveries",
    summary = "List the deliveries of an item",
    description = "The deliveries whose test version pins a version of the item, the latest first, a page at a time, \
                   each with the versions of the item that score its attempts, and whether the item is annulled there.",
    params(("item" = ItemId, Path, description = "The item"), PageQuery),
    responses(
        (status = 200, description = "A page of the item's deliveries", body = Page<DeliveryOfItem>),
        (status = 400, description = "The path or query cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such item, or an identifier of another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The limit or cursor is invalid: `invalid_request`", body = Problem, content_type = "application/problem+json"),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["deliveries:read"])),
)]
pub(crate) async fn list(
    credential: Credential,
    item: Result<Path<String>, PathRejection>,
    page: Result<Query<PageQuery>, QueryRejection>,
) -> Result<Json<Page<DeliveryOfItem>>, ApiError> {
    credential.require(Scope::DeliveriesRead)?;
    let item: ItemId = provatia_api::from_path(&item?.0)?;
    let page = page?.0.validate()?;
    let id = ContentId {
        kind: ContentKind::Item,
        uuid: item.uuid(),
    };
    let mut transaction = tenant_transaction(&credential.database, credential.tenant).await?;
    versions::load_qti_identifier(&mut transaction, id)
        .await?
        .ok_or_else(|| not_found(id))?;
    let deliveries: Vec<DeliveryOfItem> = sqlx::query_as(
        "SELECT d.delivery_id, coalesce(latest.versions, pinned.versions) AS versions,
                coalesce(latest.annulled, false) AS annulled
         FROM (
             SELECT test_id, test_version, array_agg(DISTINCT item_version ORDER BY item_version) AS versions
             FROM test_version_items WHERE item_id = $1 GROUP BY test_id, test_version
         ) pinned
         JOIN deliveries d USING (test_id, test_version)
         LEFT JOIN LATERAL (
             SELECT ARRAY[version] AS versions, annulled FROM delivery_replacements
             WHERE delivery_id = d.delivery_id AND content_id = $1
             ORDER BY rescoring DESC LIMIT 1) latest ON true
         WHERE d.removal_job IS NULL AND ($2::uuid IS NULL OR d.delivery_id < $2)
         ORDER BY d.delivery_id DESC LIMIT $3",
    )
    .bind(item.uuid())
    .bind(page.after())
    .bind(page.rows_to_fetch())
    .fetch_all(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(Json(page.page(deliveries, |listed| {
        listed.delivery.uuid().as_u128()
    })))
}
