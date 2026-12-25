//! Deleting a content object: every version of it, once no delivery or
//! test version references any.

use axum::http::StatusCode;
use serde_json::json;
use uuid::Uuid;

use super::{ContentKind, pins, versions};
use crate::api::authentication::Credential;
use crate::api::problem::{ApiError, Code};
use crate::database::locks::{self, LockMode};
use crate::database::tenant_transaction;
use crate::deliveries;
use crate::events::{self, EventType, NewEvent};
use crate::id::{DeliveryId, TestId};

/// Deletes the content object `id` of `kind`, whose identifier the path
/// spells as `written`, with every version, and records the event. The
/// object is locked first, as
/// [`LockKey::ContentObject`](locks::LockKey::ContentObject) states.
///
/// # Errors
///
/// Answers 404 when the tenant has no such object, and refuses one that a
/// delivery or another test's version references, listing them.
pub(super) async fn delete(
    credential: &Credential,
    kind: ContentKind,
    id: Uuid,
    written: &str,
) -> Result<StatusCode, ApiError> {
    let mut transaction = tenant_transaction(&credential.database, credential.tenant).await?;
    locks::lock_content_objects(&mut transaction, &[id], LockMode::Exclusive).await?;
    versions::load_qti_identifier(&mut transaction, kind, id)
        .await?
        .ok_or_else(|| {
            ApiError::not_found(format!("no {} has the identifier {written}", kind.noun()))
        })?;
    let pinning = match kind {
        ContentKind::Test => Vec::new(),
        ContentKind::Item | ContentKind::Section | ContentKind::Stimulus => {
            pins::list_pinning(&mut transaction, id).await?
        }
    };
    let delivered: Vec<(TestId, i32)> = match kind {
        ContentKind::Test => versions::list_numbers(&mut transaction, id)
            .await?
            .into_iter()
            .map(|version| (TestId::from(id), version))
            .collect(),
        ContentKind::Item | ContentKind::Section | ContentKind::Stimulus => pinning.clone(),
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
                "the {} {written} is referenced by the deliveries and test versions referenced_by lists, so it stays",
                kind.noun()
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
                "the {} {written} is referenced by deliveries whose removal is in progress; it can be deleted once their removal ends",
                kind.noun()
            ),
        )
        .with_referenced_by(Vec::new(), Vec::new()));
    }
    if kind == ContentKind::Test {
        pins::delete_by_test(&mut transaction, TestId::from(id)).await?;
    }
    versions::delete(&mut transaction, credential.tenant, id).await?;
    events::insert(
        &mut transaction,
        credential.tenant,
        NewEvent {
            kind: EventType::ContentDeleted,
            actor: credential.actor(),
            resource: kind.resource(id),
            state: json!({}),
            preview: false,
        },
    )
    .await?;
    transaction.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
