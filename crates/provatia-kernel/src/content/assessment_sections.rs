//! Sections: creating a section document at a root and path, adding
//! versions, and reading it and its versions.

use axum::Json;
use axum::body::Body;
use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use provatia_qti::AssessmentSection;
use serde::Deserialize;

use super::description::{self, ContentDescription};
use super::documents::{self, ContentObject, LocationQuery};
use super::{ContentKind, deletion, versions};
use crate::api::authentication::Credential;
use crate::api::idempotency::IdempotencyKey;
use crate::api::problem::{ApiCredentialProblems, ApiError, ContentTurnProblems, Problem};
use crate::database::tenant_transaction;
use crate::id::SectionId;
use crate::instance::Instance;
use crate::tenancy::scope::Scope;

content_object!(
    /// A section, held in a section document, as of its latest version.
    Section,
    SectionId,
    AssessmentSection,
    "section"
);

#[utoipa::path(
    post,
    path = "/sections",
    operation_id = "create_section",
    tag = "content",
    summary = "Create a section",
    description = "Creates a section from its QTI document, as its first version, at a path of a root.",
    params(
        LocationQuery,
        ("Idempotency-Key" = Option<String>, Header, nullable = false, description = "Makes a repeated request create nothing; see the API conventions"),
    ),
    request_body(content = String, content_type = "application/xml", description = "The section document, in QTI 3.0.1"),
    responses(
        (
            status = 201,
            description = "The section created, or created by the first request with the idempotency key",
            body = Section,
            headers(("Location" = String, description = "The path of the section"))
        ),
        (status = 400, description = "The query cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "The section the first request with the idempotency key created was deleted since: `not_found`", body = Problem, content_type = "application/problem+json"),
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
    documents::submit::<Section>(of, idempotency_key, None, location, &headers, body).await
}

#[utoipa::path(
    post,
    path = "/sections/{section}/versions",
    operation_id = "create_section_version",
    tag = "content",
    summary = "Create a section version",
    description = "Stores a QTI document of the section as its next version, at a path of a root: the section's path, \
                   or a path that holds nothing. The document declares the section's QTI identifier.",
    params(
        ("section" = SectionId, Path, description = "The section"),
        LocationQuery,
        ("Idempotency-Key" = Option<String>, Header, nullable = false, description = "Makes a repeated request create nothing; see the API conventions"),
    ),
    request_body(content = String, content_type = "application/xml", description = "The section document, in QTI 3.0.1"),
    responses(
        (
            status = 201,
            description = "The section as of the version that the request, or the first request with the idempotency key, created",
            body = Section,
            headers(("Location" = String, description = "The path of the section"))
        ),
        (status = 400, description = "The path or query cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such section, or an identifier of another type: `not_found`", body = Problem, content_type = "application/problem+json"),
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
    section: Result<Path<String>, PathRejection>,
    location: Result<Query<LocationQuery>, QueryRejection>,
    headers: HeaderMap,
    body: Body,
) -> Result<Response, ApiError> {
    credential.require(Scope::ContentWrite)?;
    let id: SectionId = provatia_api::from_path(&section?.0)?;
    let (of, existing) = ((credential, instance), Some(id.uuid().into()));
    documents::submit::<Section>(of, idempotency_key, existing, location, &headers, body).await
}

#[utoipa::path(
    get,
    path = "/sections/{section}",
    operation_id = "get_section",
    tag = "content",
    summary = "Retrieve a section",
    description = "The section as of its latest version.",
    params(("section" = SectionId, Path, description = "The section")),
    responses(
        (status = 200, description = "The section, as of its latest version", body = Section),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such section, or an identifier of another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["content:read"])),
)]
pub(crate) async fn get(
    credential: Credential,
    section: Result<Path<String>, PathRejection>,
) -> Result<Json<Section>, ApiError> {
    credential.require(Scope::ContentRead)?;
    let id: SectionId = provatia_api::from_path(&section?.0)?;
    let mut transaction = tenant_transaction(&credential.database, credential.tenant).await?;
    let section = Section::load(&mut transaction, id.uuid()).await?;
    transaction.commit().await?;
    Ok(Json(section))
}

#[utoipa::path(
    delete,
    path = "/sections/{section}",
    operation_id = "delete_section",
    tag = "content",
    summary = "Delete a section",
    description = "Deletes the section and every version of it, permanently, unless a delivery or a test version references one.",
    params(("section" = SectionId, Path, description = "The section")),
    responses(
        (status = 204, description = "The section was deleted"),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such section, or an identifier of another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "A delivery or a test version references a version of the section, which `referenced_by` names: `content_in_use`", body = Problem, content_type = "application/problem+json"),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["content:write"])),
)]
pub(crate) async fn delete(
    credential: Credential,
    section: Result<Path<String>, PathRejection>,
) -> Result<StatusCode, ApiError> {
    credential.require(Scope::ContentWrite)?;
    let written = section?.0;
    let id: SectionId = provatia_api::from_path(&written)?;
    deletion::delete(&credential, ContentKind::Section, id.uuid(), &written).await
}

/// The path of a version: the section's identifier and the version's number.
#[derive(Debug, Deserialize)]
pub(crate) struct VersionPath {
    section: String,
    version: String,
}

#[utoipa::path(
    get,
    path = "/sections/{section}/versions/{version}",
    operation_id = "get_section_version",
    tag = "content",
    summary = "Retrieve a section version",
    description = "The version's QTI document, byte for byte as it was submitted, through the API or in a package, \
                   its inclusions and template location as written.",
    params(
        ("section" = SectionId, Path, description = "The section"),
        ("version" = u32, Path, minimum = 1, description = "The version's number, counted from 1")
    ),
    responses(
        (status = 200, description = "The version's QTI document", body = String, content_type = "application/xml"),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such section or section version, or an identifier of another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["content:read"])),
)]
pub(crate) async fn version(
    credential: Credential,
    path: Result<Path<VersionPath>, PathRejection>,
) -> Result<Response, ApiError> {
    credential.require(Scope::ContentRead)?;
    let Path(VersionPath { section, version }) = path?;
    let id: SectionId = provatia_api::from_path(&section)?;
    versions::load(
        &credential,
        ContentKind::Section,
        id.uuid(),
        &section,
        &version,
    )
    .await
    .map(versions::xml_response)
}

#[utoipa::path(
    get,
    path = "/sections/{section}/versions/{version}/description",
    operation_id = "describe_section_version",
    tag = "content",
    summary = "Describe a section version",
    description = "What the version declares and uses, read without executing it: the interactions of the items its references name, by path within its root, its adaptive sections with the CAT engine each references, those of the section documents its references name included, the features of the QTI 3 Conformance Certification Guide it uses, and its uses of elements whose behaviour QTI leaves to a vendor.",
    params(
        ("section" = SectionId, Path, description = "The section"),
        ("version" = u32, Path, minimum = 1, description = "The version's number, counted from 1")
    ),
    responses(
        (status = 200, description = "The version's description", body = ContentDescription),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such section or section version, or an identifier of another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["content:read"])),
)]
pub(crate) async fn describe(
    credential: Credential,
    path: Result<Path<VersionPath>, PathRejection>,
) -> Result<Json<ContentDescription>, ApiError> {
    credential.require(Scope::ContentRead)?;
    let Path(VersionPath { section, version }) = path?;
    let id: SectionId = provatia_api::from_path(&section)?;
    description::describe(
        &credential,
        ContentKind::Section,
        id.uuid(),
        &section,
        &version,
    )
    .await
    .map(Json)
}
