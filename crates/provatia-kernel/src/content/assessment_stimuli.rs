//! Stimuli: creating a shared stimulus at a root and path, adding
//! versions, and reading it and its versions.

use axum::Json;
use axum::body::Body;
use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use provatia_qti::AssessmentStimulus;
use serde::Deserialize;

use super::description::{self, ContentDescription};
use super::documents::{self, ContentObject, LocationQuery};
use super::{ContentKind, deletion, versions};
use crate::api::authentication::Credential;
use crate::api::idempotency::IdempotencyKey;
use crate::api::problem::{ApiCredentialProblems, ApiError, ContentTurnProblems, Problem};
use crate::database::tenant_transaction;
use crate::id::StimulusId;
use crate::instance::Instance;
use crate::tenancy::scope::Scope;

content_object!(
    /// A shared stimulus, as of its latest version.
    Stimulus,
    StimulusId,
    AssessmentStimulus,
    "stimulus"
);

#[utoipa::path(
    post,
    path = "/stimuli",
    operation_id = "create_stimulus",
    tag = "content",
    summary = "Create a stimulus",
    description = "Creates a stimulus from its QTI document, as its first version, at a path of a root.",
    params(
        LocationQuery,
        ("Idempotency-Key" = Option<String>, Header, nullable = false, description = "Makes a repeated request create nothing; see the API conventions"),
    ),
    request_body(content = String, content_type = "application/xml", description = "The stimulus's QTI 3.0.1 document"),
    responses(
        (
            status = 201,
            description = "The stimulus created, or created by the first request with the idempotency key",
            body = Stimulus,
            headers(("Location" = String, description = "The path of the stimulus"))
        ),
        (status = 400, description = "The query cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "The stimulus the first request with the idempotency key created was deleted since: `not_found`", body = Problem, content_type = "application/problem+json"),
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
    documents::submit::<Stimulus>(of, idempotency_key, None, location, &headers, body).await
}

#[utoipa::path(
    post,
    path = "/stimuli/{stimulus}/versions",
    operation_id = "create_stimulus_version",
    tag = "content",
    summary = "Create a stimulus version",
    description = "Stores a QTI document of the stimulus as its next version, at a path of a root: the stimulus's path, \
                   or a path that holds nothing. The document declares the stimulus's QTI identifier.",
    params(
        ("stimulus" = StimulusId, Path, description = "The stimulus"),
        LocationQuery,
        ("Idempotency-Key" = Option<String>, Header, nullable = false, description = "Makes a repeated request create nothing; see the API conventions"),
    ),
    request_body(content = String, content_type = "application/xml", description = "The stimulus's QTI 3.0.1 document"),
    responses(
        (
            status = 201,
            description = "The stimulus as of the version that the request, or the first request with the idempotency key, created",
            body = Stimulus,
            headers(("Location" = String, description = "The path of the stimulus"))
        ),
        (status = 400, description = "The path or query cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such stimulus, or an identifier of another type: `not_found`", body = Problem, content_type = "application/problem+json"),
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
    stimulus: Result<Path<String>, PathRejection>,
    location: Result<Query<LocationQuery>, QueryRejection>,
    headers: HeaderMap,
    body: Body,
) -> Result<Response, ApiError> {
    credential.require(Scope::ContentWrite)?;
    let id: StimulusId = provatia_api::from_path(&stimulus?.0)?;
    let (of, existing) = ((credential, instance), Some(id.uuid().into()));
    documents::submit::<Stimulus>(of, idempotency_key, existing, location, &headers, body).await
}

#[utoipa::path(
    get,
    path = "/stimuli/{stimulus}",
    operation_id = "get_stimulus",
    tag = "content",
    summary = "Retrieve a stimulus",
    description = "The stimulus as of its latest version.",
    params(("stimulus" = StimulusId, Path, description = "The stimulus")),
    responses(
        (status = 200, description = "The stimulus, as of its latest version", body = Stimulus),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such stimulus, or an identifier of another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["content:read"])),
)]
pub(crate) async fn get(
    credential: Credential,
    stimulus: Result<Path<String>, PathRejection>,
) -> Result<Json<Stimulus>, ApiError> {
    credential.require(Scope::ContentRead)?;
    let id: StimulusId = provatia_api::from_path(&stimulus?.0)?;
    let mut transaction = tenant_transaction(&credential.database, credential.tenant).await?;
    let stimulus = Stimulus::load(&mut transaction, id.uuid()).await?;
    transaction.commit().await?;
    Ok(Json(stimulus))
}

#[utoipa::path(
    delete,
    path = "/stimuli/{stimulus}",
    operation_id = "delete_stimulus",
    tag = "content",
    summary = "Delete a stimulus",
    description = "Deletes the stimulus and every version of it, permanently, unless a delivery or a test version references one.",
    params(("stimulus" = StimulusId, Path, description = "The stimulus")),
    responses(
        (status = 204, description = "The stimulus was deleted"),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such stimulus, or an identifier of another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "A delivery or a test version references a version of the stimulus, which `referenced_by` names: `content_in_use`", body = Problem, content_type = "application/problem+json"),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["content:write"])),
)]
pub(crate) async fn delete(
    credential: Credential,
    stimulus: Result<Path<String>, PathRejection>,
) -> Result<StatusCode, ApiError> {
    credential.require(Scope::ContentWrite)?;
    let written = stimulus?.0;
    let id: StimulusId = provatia_api::from_path(&written)?;
    deletion::delete(&credential, ContentKind::Stimulus, id.uuid(), &written).await
}

/// The path of a version: the stimulus's identifier and the version's number.
#[derive(Debug, Deserialize)]
pub(crate) struct VersionPath {
    stimulus: String,
    version: String,
}

#[utoipa::path(
    get,
    path = "/stimuli/{stimulus}/versions/{version}",
    operation_id = "get_stimulus_version",
    tag = "content",
    summary = "Retrieve a stimulus version",
    description = "The version's QTI document, byte for byte as it was submitted, through the API or in a package, \
                   its inclusions and template location as written.",
    params(
        ("stimulus" = StimulusId, Path, description = "The stimulus"),
        ("version" = u32, Path, minimum = 1, description = "The version's number, counted from 1")
    ),
    responses(
        (status = 200, description = "The version's QTI document", body = String, content_type = "application/xml"),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such stimulus or stimulus version, or an identifier of another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["content:read"])),
)]
pub(crate) async fn version(
    credential: Credential,
    path: Result<Path<VersionPath>, PathRejection>,
) -> Result<Response, ApiError> {
    credential.require(Scope::ContentRead)?;
    let Path(VersionPath { stimulus, version }) = path?;
    let id: StimulusId = provatia_api::from_path(&stimulus)?;
    versions::load(
        &credential,
        ContentKind::Stimulus,
        id.uuid(),
        &stimulus,
        &version,
    )
    .await
    .map(versions::xml_response)
}

#[utoipa::path(
    get,
    path = "/stimuli/{stimulus}/versions/{version}/description",
    operation_id = "describe_stimulus_version",
    tag = "content",
    summary = "Describe a stimulus version",
    description = "What the version declares and uses, read without executing it: its identifier and title, and the features of the QTI 3 Conformance Certification Guide it uses.",
    params(
        ("stimulus" = StimulusId, Path, description = "The stimulus"),
        ("version" = u32, Path, minimum = 1, description = "The version's number, counted from 1")
    ),
    responses(
        (status = 200, description = "The version's description", body = ContentDescription),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such stimulus or stimulus version, or an identifier of another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["content:read"])),
)]
pub(crate) async fn describe(
    credential: Credential,
    path: Result<Path<VersionPath>, PathRejection>,
) -> Result<Json<ContentDescription>, ApiError> {
    credential.require(Scope::ContentRead)?;
    let Path(VersionPath { stimulus, version }) = path?;
    let id: StimulusId = provatia_api::from_path(&stimulus)?;
    description::describe(
        &credential,
        ContentKind::Stimulus,
        id.uuid(),
        &stimulus,
        &version,
    )
    .await
    .map(Json)
}
