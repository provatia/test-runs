//! Items: creating one at a root and path, adding versions, giving it a
//! topic, and reading it and its versions.

use axum::Json;
use axum::body::Body;
use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use provatia_api::{EntityTag, IfMatch, MERGE_PATCH, Tagged};
use provatia_qti::AssessmentItem;
use serde::Deserialize;
use utoipa::ToSchema;

use super::description::{self, ContentDescription};
use super::documents::{self, ContentObject, LocationQuery};
use super::{ContentKind, deletion, topics, versions};
use crate::api::authentication::Credential;
use crate::api::body::MergePatch;
use crate::api::idempotency::IdempotencyKey;
use crate::api::problem::{ApiCredentialProblems, ApiError, ContentTurnProblems, Problem};
use crate::database::locks::{self, LockMode};
use crate::database::tenant_transaction;
use crate::id::ItemId;
use crate::instance::Instance;
use crate::tenancy::scope::Scope;

content_object!(
    /// An item, as of its latest version.
    Item,
    ItemId,
    AssessmentItem,
    "item",
    /// Its topic, where it has one, which belongs to none of its versions.
    #[schema(nullable = false)]
    #[serde(skip_serializing_if = "Option::is_none")]
    topic: Option<String>
);

/// A request to change what no version of an item holds: its topic.
#[derive(Debug, ToSchema)]
pub(crate) struct UpdateItem {
    /// The new topic, of 1 to 100 characters that XML 1.0 can hold, without
    /// the white space around it, which becomes as it was first written when
    /// an item of the tenant has it in another case; or `null`, which takes
    /// the topic from the item.
    #[schema(value_type = Option<String>, min_length = 1)]
    topic: Option<TopicChange>,
}

/// A change of an item's topic.
#[derive(Debug)]
enum TopicChange {
    /// The item has this topic.
    To(String),
    /// The item has no topic any more.
    Removed,
}

impl UpdateItem {
    fn read(body: Result<MergePatch, ApiError>) -> Result<Self, ApiError> {
        let mut members = body?.0;
        let topic = members.optional("topic", |value| {
            if value.is_null() {
                Ok(TopicChange::Removed)
            } else {
                topics::read(value).map(TopicChange::To)
            }
        });
        members.finish(Some(Self { topic }))
    }
}

#[utoipa::path(
    post,
    path = "/items",
    operation_id = "create_item",
    tag = "content",
    summary = "Create an item",
    description = "Creates an item from its QTI document, as its first version, at a path of a root.",
    params(
        LocationQuery,
        ("Idempotency-Key" = Option<String>, Header, nullable = false, description = "Makes a repeated request create nothing; see the API conventions"),
    ),
    request_body(content = String, content_type = "application/xml", description = "The item's QTI 3.0.1 document"),
    responses(
        (
            status = 201,
            description = "The item created, or created by the first request with the idempotency key",
            body = Item,
            headers(("Location" = String, description = "The path of the item"))
        ),
        (status = 400, description = "The query cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "The item the first request with the idempotency key created was deleted since: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The path or the QTI identifier is in use: `path_in_use`, `qti_identifier_in_use`", body = Problem, content_type = "application/problem+json"),
        (status = 413, description = "The body is longer than the endpoint accepts, which the API conventions give: `body_too_large`", body = Problem, content_type = "application/problem+json"),
        (status = 415, description = "The body is not `application/xml`: `unsupported_media_type`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The root, path, idempotency key, or document is invalid: `invalid_request`, `invalid_content`, `idempotency_key_reused`", body = Problem, content_type = "application/problem+json"),
        ContentTurnProblems,
    ),
    security(("api_credential" = ["content:write"])),
)]
pub(crate) async fn create(
    credential: Credential,
    State(instance): State<Instance>,
    idempotency_key: IdempotencyKey,
    location: Result<Query<LocationQuery>, QueryRejection>,
    headers: HeaderMap,
    body: Body,
) -> Result<Response, ApiError> {
    credential.require(Scope::ContentWrite)?;
    let of = (credential, instance);
    documents::submit::<Item>(of, idempotency_key, None, location, &headers, body).await
}

#[utoipa::path(
    post,
    path = "/items/{item}/versions",
    operation_id = "create_item_version",
    tag = "content",
    summary = "Create an item version",
    description = "Stores a QTI document of the item as its next version, at a path of a root: the item's path, \
                   or a path that holds nothing. The document declares the item's QTI identifier.",
    params(
        ("item" = ItemId, Path, description = "The item"),
        LocationQuery,
        ("Idempotency-Key" = Option<String>, Header, nullable = false, description = "Makes a repeated request create nothing; see the API conventions"),
    ),
    request_body(content = String, content_type = "application/xml", description = "The item's QTI 3.0.1 document"),
    responses(
        (
            status = 201,
            description = "The item as of the version that the request, or the first request with the idempotency key, created",
            body = Item,
            headers(("Location" = String, description = "The path of the item"))
        ),
        (status = 400, description = "The path or query cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such item, or an identifier of another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The path holds another content object or an asset: `path_in_use`", body = Problem, content_type = "application/problem+json"),
        (status = 413, description = "The body is longer than the endpoint accepts, which the API conventions give: `body_too_large`", body = Problem, content_type = "application/problem+json"),
        (status = 415, description = "The body is not `application/xml`: `unsupported_media_type`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The root, path, idempotency key, or document is invalid, or the document declares another QTI identifier: `invalid_request`, `invalid_content`, `idempotency_key_reused`", body = Problem, content_type = "application/problem+json"),
        ContentTurnProblems,
    ),
    security(("api_credential" = ["content:write"])),
)]
pub(crate) async fn create_version(
    credential: Credential,
    State(instance): State<Instance>,
    idempotency_key: IdempotencyKey,
    item: Result<Path<String>, PathRejection>,
    location: Result<Query<LocationQuery>, QueryRejection>,
    headers: HeaderMap,
    body: Body,
) -> Result<Response, ApiError> {
    credential.require(Scope::ContentWrite)?;
    let id: ItemId = provatia_api::from_path(&item?.0)?;
    let (of, existing) = ((credential, instance), Some(id.uuid().into()));
    documents::submit::<Item>(of, idempotency_key, existing, location, &headers, body).await
}

#[utoipa::path(
    get,
    path = "/items/{item}",
    operation_id = "get_item",
    tag = "content",
    summary = "Retrieve an item",
    description = "The item as of its latest version.",
    params(("item" = ItemId, Path, description = "The item")),
    responses(
        (status = 200, description = "The item, as of its latest version", body = Item, headers(
            ("ETag" = String, description = "The entity tag of what a change of the item changes"),
        )),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such item, or an identifier of another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["content:read"])),
)]
pub(crate) async fn get(
    credential: Credential,
    item: Result<Path<String>, PathRejection>,
) -> Result<Tagged<Item>, ApiError> {
    credential.require(Scope::ContentRead)?;
    let id: ItemId = provatia_api::from_path(&item?.0)?;
    let mut transaction = tenant_transaction(&credential.database, credential.tenant).await?;
    let item = Item::load(&mut transaction, id.uuid()).await?;
    transaction.commit().await?;
    Ok(Tagged::of::<UpdateItem>(item))
}

#[utoipa::path(
    patch,
    path = "/items/{item}",
    operation_id = "update_item",
    tag = "content",
    summary = "Update an item",
    description = "Changes the item's topic as a JSON merge patch gives it, and creates no version. The change is made \
                   on the item as the client read it: `If-Match` names the `ETag` of its `GET` or of its last change.",
    params(("item" = ItemId, Path, description = "The item"), IfMatch),
    request_body(content = UpdateItem, content_type = MERGE_PATCH),
    responses(
        (status = 200, description = "The item, changed", body = Item, headers(
            ("ETag" = String, description = "The entity tag of what a change of the item changes"),
        )),
        (status = 400, description = "The path cannot be decoded, or the body is not JSON: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such item, or an identifier of another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 412, description = "The item was changed since it was read, as `If-Match` names it: `precondition_failed`", body = Problem, content_type = "application/problem+json"),
        (status = 413, description = "The body is longer than the endpoint accepts, which the API conventions give: `body_too_large`", body = Problem, content_type = "application/problem+json"),
        (
            status = 415,
            description = "The body is not `application/merge-patch+json`: `unsupported_media_type`",
            body = Problem,
            content_type = "application/problem+json",
            headers(("Accept-Patch" = String, description = "`application/merge-patch+json`, the patch format the endpoint takes"))
        ),
        (status = 422, description = "The topic is invalid, or the body names what cannot change: `invalid_request`", body = Problem, content_type = "application/problem+json"),
        (status = 428, description = "The request has no `If-Match`: `precondition_required`", body = Problem, content_type = "application/problem+json"),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["content:write"])),
)]
pub(crate) async fn update(
    credential: Credential,
    item: Result<Path<String>, PathRejection>,
    if_match: IfMatch,
    body: Result<MergePatch, ApiError>,
) -> Result<Tagged<Item>, ApiError> {
    credential.require(Scope::ContentWrite)?;
    let id: ItemId = provatia_api::from_path(&item?.0)?;
    let request = UpdateItem::read(body)?;
    let mut transaction = tenant_transaction(&credential.database, credential.tenant).await?;
    locks::lock_content_objects(&mut transaction, &[id.uuid()], LockMode::Shared).await?;
    // Held until the change, so that no other change comes between the tag
    // compared and it.
    sqlx::query("SELECT FROM content_objects WHERE content_id = $1 FOR NO KEY UPDATE")
        .bind(id.uuid())
        .execute(&mut *transaction)
        .await?;
    let read = Item::load(&mut transaction, id.uuid()).await?;
    if_match.check(&EntityTag::of::<UpdateItem>(&read))?;
    let topic = match &request.topic {
        None => return Ok(Tagged::of::<UpdateItem>(read)),
        Some(TopicChange::To(topic)) => Some(topic.as_str()),
        Some(TopicChange::Removed) => None,
    };
    topics::give(&mut transaction, credential.tenant, id.uuid(), topic).await?;
    let item = Item::load(&mut transaction, id.uuid()).await?;
    transaction.commit().await?;
    Ok(Tagged::of::<UpdateItem>(item))
}

#[utoipa::path(
    delete,
    path = "/items/{item}",
    operation_id = "delete_item",
    tag = "content",
    summary = "Delete an item",
    description = "Deletes the item and every version of it, permanently, unless a delivery or a test version references one.",
    params(("item" = ItemId, Path, description = "The item")),
    responses(
        (status = 204, description = "The item was deleted"),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such item, or an identifier of another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "A delivery or a test version references a version of the item, which `referenced_by` names: `content_in_use`", body = Problem, content_type = "application/problem+json"),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["content:write"])),
)]
pub(crate) async fn delete(
    credential: Credential,
    item: Result<Path<String>, PathRejection>,
) -> Result<StatusCode, ApiError> {
    credential.require(Scope::ContentWrite)?;
    let written = item?.0;
    let id: ItemId = provatia_api::from_path(&written)?;
    deletion::delete(&credential, ContentKind::Item, id.uuid(), &written).await
}

/// The path of a version: the item's identifier and the version's number.
#[derive(Debug, Deserialize)]
pub(crate) struct VersionPath {
    item: String,
    version: String,
}

#[utoipa::path(
    get,
    path = "/items/{item}/versions/{version}",
    operation_id = "get_item_version",
    tag = "content",
    summary = "Retrieve an item version",
    description = "The version's QTI document, byte for byte as it was submitted, through the API or in a package, \
                   its inclusions and template location as written.",
    params(
        ("item" = ItemId, Path, description = "The item"),
        ("version" = u32, Path, minimum = 1, description = "The version's number, counted from 1")
    ),
    responses(
        (status = 200, description = "The version's QTI document", body = String, content_type = "application/xml"),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such item or item version, or an identifier of another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["content:read"])),
)]
pub(crate) async fn version(
    credential: Credential,
    path: Result<Path<VersionPath>, PathRejection>,
) -> Result<Response, ApiError> {
    credential.require(Scope::ContentRead)?;
    let Path(VersionPath { item, version }) = path?;
    let id: ItemId = provatia_api::from_path(&item)?;
    versions::load(&credential, ContentKind::Item, id.uuid(), &item, &version)
        .await
        .map(versions::xml_response)
}

#[utoipa::path(
    get,
    path = "/items/{item}/versions/{version}/description",
    operation_id = "describe_item_version",
    tag = "content",
    summary = "Describe an item version",
    description = "What the version declares and uses, read without executing it: its outcome variables with their declared ranges, the interactions it uses, the features of the QTI 3 Conformance Certification Guide it uses, and its uses of elements whose behaviour QTI leaves to a vendor.",
    params(
        ("item" = ItemId, Path, description = "The item"),
        ("version" = u32, Path, minimum = 1, description = "The version's number, counted from 1")
    ),
    responses(
        (status = 200, description = "The version's description", body = ContentDescription),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such item or item version, or an identifier of another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["content:read"])),
)]
pub(crate) async fn describe(
    credential: Credential,
    path: Result<Path<VersionPath>, PathRejection>,
) -> Result<Json<ContentDescription>, ApiError> {
    credential.require(Scope::ContentRead)?;
    let Path(VersionPath { item, version }) = path?;
    let id: ItemId = provatia_api::from_path(&item)?;
    description::describe(&credential, ContentKind::Item, id.uuid(), &item, &version)
        .await
        .map(Json)
}
