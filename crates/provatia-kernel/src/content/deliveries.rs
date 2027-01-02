//! The deliveries of an item or a stimulus: those whose test version pins a
//! version of it.

use axum::Json;
use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::extract::{Path, Query};
use provatia_api::{Page, PageQuery};
use serde::Serialize;
use utoipa::ToSchema;
use uuid::Uuid;

use super::{not_found, versions};
use crate::api::problem::{ApiCredentialProblems, ApiError};
use crate::database::tenant_transaction;
use crate::id::{ContentId, ContentKind, DeliveryId};
use crate::tenancy::authentication::Credential;
use crate::tenancy::scope::Scope;

/// A delivery whose test version pins a version of an item or a stimulus.
#[derive(Debug, Serialize, ToSchema, sqlx::FromRow)]
pub(crate) struct DeliveryOfContent {
    /// The delivery.
    #[sqlx(rename = "delivery_id", try_from = "Uuid")]
    delivery: DeliveryId,
    /// The number of each version, in order: of an item those that score its
    /// attempts, the one the last rescoring with the item put in place, or
    /// else those the test version pins; of a stimulus those that whoever
    /// starts next is presented, which the last version of the test pins that
    /// a rescoring put in place, or else the one it delivers.
    #[schema(min_items = 1, minimum = 1)]
    versions: Vec<i32>,
    /// Whether the item is annulled there, so that every candidate given it
    /// has its points.
    annulled: bool,
}

/// Selects the deliveries of the item `$1`.
const OF_ITEM: &str = "
    SELECT d.delivery_id, coalesce(latest.versions, pinned.versions) AS versions,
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
    ORDER BY d.delivery_id DESC LIMIT $3";

/// Selects the deliveries of the stimulus `$1`.
const OF_STIMULUS: &str = "
    SELECT d.delivery_id, presented.versions, false AS annulled
    FROM (SELECT DISTINCT test_id FROM test_version_documents WHERE content_id = $1) holding
    JOIN deliveries d USING (test_id)
    CROSS JOIN LATERAL (
        SELECT array_agg(DISTINCT p.content_version ORDER BY p.content_version) AS versions
        FROM (
            SELECT 0 AS rescoring, d.test_version AS version
            UNION ALL
            SELECT rescoring, version FROM delivery_replacements
            WHERE delivery_id = d.delivery_id AND content_id = d.test_id
        ) of_test
        JOIN test_version_documents p ON p.test_id = d.test_id AND p.test_version = of_test.version
        WHERE p.content_id = $1
        GROUP BY of_test.rescoring ORDER BY of_test.rescoring DESC LIMIT 1) presented
    WHERE d.removal_job IS NULL AND ($2::uuid IS NULL OR d.delivery_id < $2)
    ORDER BY d.delivery_id DESC LIMIT $3";

#[utoipa::path(
    get,
    path = "/content/{content}/deliveries",
    operation_id = "list_content_deliveries",
    tag = "deliveries",
    summary = "List the deliveries of an item or a stimulus",
    description = "The deliveries whose test version pins a version of the item or the stimulus, the latest first, a \
                   page at a time, each with the versions of the item that score its attempts, and whether the item is \
                   annulled there, or with the versions of the stimulus that whoever starts next is presented.",
    params(("content" = ContentId, Path, description = "The item or the stimulus"), PageQuery),
    responses(
        (status = 200, description = "A page of the deliveries", body = Page<DeliveryOfContent>),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["deliveries:read"])),
)]
pub(crate) async fn list(
    credential: Credential,
    content: Result<Path<String>, PathRejection>,
    page: Result<Query<PageQuery>, QueryRejection>,
) -> Result<Json<Page<DeliveryOfContent>>, ApiError> {
    credential.require(Scope::DeliveriesRead)?;
    let id: ContentId = provatia_api::from_path(&content?.0)?;
    let page = page?.0.validate()?;
    let deliveries = match id.kind {
        ContentKind::Item => OF_ITEM,
        ContentKind::Stimulus => OF_STIMULUS,
        ContentKind::Section | ContentKind::Test => return Err(not_found(id)),
    };
    let mut transaction = tenant_transaction(&credential.database, credential.tenant).await?;
    versions::load_qti_identifier(&mut transaction, id)
        .await?
        .ok_or_else(|| not_found(id))?;
    let deliveries: Vec<DeliveryOfContent> = sqlx::query_as(deliveries)
        .bind(id.uuid)
        .bind(page.after())
        .bind(page.rows_to_fetch())
        .fetch_all(&mut *transaction)
        .await?;
    transaction.commit().await?;
    Ok(Json(page.page(deliveries, |listed| {
        listed.delivery.uuid().as_u128()
    })))
}
