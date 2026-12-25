//! Deleting a content object: every version of it, once no delivery or
//! test version references any.

use axum::extract::Path;
use axum::extract::rejection::PathRejection;
use axum::http::StatusCode;
use serde_json::json;

use super::{not_found, pins, versions};
use crate::api::problem::{ApiCredentialProblems, ApiError, Code, Problem};
use crate::database::locks::{self, LockMode};
use crate::database::tenant_transaction;
use crate::deliveries;
use crate::events::{self, EventType, NewEvent, Resource};
use crate::id::{ContentId, ContentKind, DeliveryId, TestId};
use crate::tenancy::authentication::Credential;
use crate::tenancy::scope::Scope;

#[utoipa::path(
    delete,
    path = "/content/{content}",
    operation_id = "delete_content",
    tag = "content",
    summary = "Delete a content object",
    description = "Deletes the content object and every version of it, permanently, unless a delivery or a test version references one.",
    params(("content" = ContentId, Path, description = "The content object")),
    responses(
        (status = 204, description = "The content object was deleted"),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such content object, or an identifier of another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "A delivery or a test version references a version of the content object, which `referenced_by` names: `content_in_use`", body = Problem, content_type = "application/problem+json"),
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
    // The object is locked first, as `LockKey::ContentObject` states.
    locks::lock_content_objects(&mut transaction, &[id.uuid], LockMode::Exclusive).await?;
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
    if !deliveries.is_empty() || !pinning.is_empty() {
        return Err(ApiError::new(
            Code::ContentInUse,
            format!(
                "the {} {id} is referenced by the deliveries and test versions referenced_by lists, so it stays",
                id.kind.noun()
            ),
        )
        .with_referenced_by(deliveries, pinning));
    }
    // A delivery whose deletion was accepted references the content until
    // its removal ends, and is not retrievable, so it is not listed.
    if !removing.is_empty() {
        return Err(ApiError::new(
            Code::ContentInUse,
            format!(
                "the {} {id} is referenced by deliveries whose removal is in progress; it can be deleted once their removal ends",
                id.kind.noun()
            ),
        )
        .with_referenced_by(Vec::new(), Vec::new()));
    }
    if id.kind == ContentKind::Test {
        pins::delete_by_test(&mut transaction, TestId::from(id.uuid)).await?;
    }
    versions::delete(&mut transaction, credential.tenant, id.uuid).await?;
    events::insert(
        &mut transaction,
        credential.tenant,
        NewEvent {
            kind: EventType::ContentDeleted,
            actor: credential.actor(),
            resource: Resource::Content(id),
            state: json!({}),
            preview: false,
        },
    )
    .await?;
    transaction.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
