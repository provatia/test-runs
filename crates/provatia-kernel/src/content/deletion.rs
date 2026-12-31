//! Deleting a content object: every version of it, once no delivery, test
//! version, or other content object references any.

use axum::extract::Path;
use axum::extract::rejection::PathRejection;
use axum::http::StatusCode;
use uuid::Uuid;

use super::objects::{self, Hold};
use super::{not_found, pins, versions};
use crate::api::problem::{ApiCredentialProblems, ApiError, Code};
use crate::database::{Transaction, tenant_transaction};
use crate::deliveries;
use crate::id::{ContentId, ContentKind, DeliveryId, TestId};
use crate::tenancy::authentication::Credential;
use crate::tenancy::scope::Scope;

#[utoipa::path(
    delete,
    path = "/content/{content}",
    operation_id = "delete_content",
    tag = "content",
    summary = "Delete a content object",
    description = "Deletes the content object and every version of it, permanently, unless a delivery, a test version, or the \
                   latest version of another content object references one. Its paths and its QTI identifier are free \
                   again. The assets of its roots stay: a root that stores no version of any content object, \
                   whatever is placed in it, is deleted with them 30 days after it and its last asset were created.",
    params(("content" = ContentId, Path, description = "The content object")),
    responses(
        (status = 204, description = "The content object was deleted"),
        (status = 409, description = "A delivery, a test version, or the latest version of another content object references a version of the content object, which `referenced_by` names: `content_in_use`. It names nothing where only deliveries that are being removed reference one: the request succeeds once `delivery.removed` is recorded of each"),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["content:write"])),
)]
pub(crate) async fn delete(
    credential: Credential,
    content: Result<Path<String>, PathRejection>,
) -> Result<StatusCode, ApiError> {
    credential.require(Scope::ContentWrite)?;
    let id: ContentId = provatia_api::from_path(&content?.0)?;
    let mut transaction = tenant_transaction(&credential.database, credential.tenant).await?;
    // Before what refers to it is read, as `Hold` states.
    objects::hold(&mut transaction, &[id.uuid], Hold::Deleted).await?;
    versions::load_qti_identifier(&mut transaction, id)
        .await?
        .ok_or_else(|| not_found(id))?;
    let (pinning, delivered) = if id.kind == ContentKind::Test {
        let numbers = versions::list_numbers(&mut transaction, id.uuid).await?;
        let test = TestId::from(id.uuid);
        let versions = numbers.into_iter().map(|version| (test, version));
        (Vec::new(), versions.collect())
    } else {
        let pinning = pins::list_pinning(&mut transaction, id.uuid).await?;
        (pinning.clone(), pinning)
    };
    let (removing, deliveries): (Vec<_>, Vec<_>) =
        deliveries::list_by_test_versions(&mut transaction, &delivered)
            .await?
            .into_iter()
            .partition(|(_, removing)| *removing);
    let deliveries: Vec<DeliveryId> = deliveries
        .into_iter()
        .map(|(delivery, _)| delivery)
        .collect();
    let referring = list_referring(&mut transaction, id.uuid).await?;
    if !deliveries.is_empty() || !pinning.is_empty() || !referring.is_empty() {
        return Err(ApiError::new(
            Code::ContentInUse,
            format!(
                "the {} {id} is referenced by the deliveries, test versions, and content referenced_by lists, so it stays",
                id.kind.name()
            ),
        )
        .with_referenced_by(deliveries, pinning, referring));
    }
    // A delivery whose deletion was accepted references the content until
    // its removal ends, and is not retrievable, so it is not listed.
    if !removing.is_empty() {
        return Err(ApiError::new(
            Code::ContentInUse,
            format!(
                "the {} {id} is referenced by deliveries whose removal is in progress; it can be deleted once their removal ends",
                id.kind.name()
            ),
        )
        .with_referenced_by(Vec::new(), Vec::new(), Vec::new()));
    }
    if id.kind == ContentKind::Test {
        pins::delete_by_test(&mut transaction, TestId::from(id.uuid)).await?;
    }
    versions::delete(&mut transaction, credential.tenant, id.uuid).await?;
    transaction.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The other content objects whose latest version holds a reference to a path
/// that holds the content object `id`, each with the number of that version,
/// oldest first.
async fn list_referring(
    transaction: &mut Transaction,
    id: Uuid,
) -> Result<Vec<(ContentId, i32)>, sqlx::Error> {
    let referring: Vec<(Uuid, ContentKind, i32)> = sqlx::query_as(
        "SELECT o.content_id, o.kind, (
             SELECT max(v.version) FROM content_versions v
             WHERE v.tenant_id = o.tenant_id AND v.content_id = o.content_id)
         FROM content_objects o
         WHERE o.content_id <> $1 AND o.content_id IN (
             SELECT r.content_id
             FROM root_paths p JOIN content_references r USING (tenant_id, root_id, path)
             WHERE p.content_id = $1)
         ORDER BY o.content_id",
    )
    .bind(id)
    .fetch_all(&mut **transaction)
    .await?;
    Ok(referring
        .into_iter()
        .map(|(uuid, kind, version)| (ContentId { kind, uuid }, version))
        .collect())
}
