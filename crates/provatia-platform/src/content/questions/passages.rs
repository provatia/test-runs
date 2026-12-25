//! The endpoints of passages, and the passage that a question is about.

use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use provatia_api::{InvalidField, Members, RequestError};
use provatia_kernel_client::{Client, ProblemCode, ResourceId, RootId as KernelRootId};
use serde::Serialize;
use utoipa::ToSchema;

use super::documents::passage::{Passage, PassageReference};
use super::endpoints::VersionQuery;
use super::places::{self, Place};
use super::requests::{self, ChangedPassage, NewPassage, NewQuestion};
use super::storing::{self, Target, Written};
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::idempotency::IdempotencyKey;
use crate::api::path_id::PathId;
use crate::api::problem::{
    ApiError, ContentReadProblems, ContentWriteChangeProblems, KernelProblems, Problem,
};
use crate::api::{Created, created, kernel};
use crate::content::test_assembly::qti_document;
use crate::content::{ContentKind, content_named, readings};
use crate::id::{RootId, StimulusId};
use crate::state::ApiState;

/// A version of a stimulus, as a passage.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct StoredPassage {
    /// The stimulus's identifier in the kernel.
    id: StimulusId,
    /// The number of the version, a stimulus's versions being numbered from
    /// 1.
    #[schema(minimum = 1)]
    version: u32,
    /// The root that holds its document, the files its text names, and the
    /// questions about it.
    #[schema(value_type = RootId)]
    root: String,
    /// The path of its document in the root, against which the names of
    /// files in its text resolve.
    path: String,
    /// The passage the version holds, in the form a request states one.
    passage: Passage,
}

impl StoredPassage {
    /// Version `version` of `id`, at `place`, which holds `passage`.
    fn new(((id, version), place, passage): ((StimulusId, u32), Place, Passage)) -> Self {
        Self {
            id,
            version,
            root: place.root.as_str().to_owned(),
            path: place.path,
            passage,
        }
    }
}

#[utoipa::path(
    post,
    path = "/passages",
    operation_id = "create_passage",
    tag = "content",
    summary = "Create a passage",
    description = "Creates a passage of the item bank, a text that several questions are about, stored in the kernel \
                   as version 1 of a stimulus, a QTI 3.0.1 document whose QTI identifier the assessment platform \
                   generates, in a root of its own or the one that holds its files.",
    params(IdempotencyKey),
    request_body(content = NewPassage, content_type = "application/json"),
    responses(
        (status = 201, description = "The passage, or the one the first request with the idempotency key created", body = StoredPassage, headers(("Location" = String, description = "The path of the passage"))),
        (status = 400, description = "The body is not JSON: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        ContentWriteChangeProblems,
        (status = 404, description = "The passage an earlier request with the idempotency key created was deleted since: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 413, description = "The body is longer than 2 MiB: `body_too_large`", body = Problem, content_type = "application/problem+json"),
        (status = 415, description = "The body is not `application/json`: `unsupported_media_type`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The body states no passage, each member at fault named: `invalid_request`; the kernel refused the document of the passage: `invalid_content`; or the `Idempotency-Key` header names another request: `idempotency_key_reused`", body = Problem, content_type = "application/problem+json"),
        KernelProblems,
    ),
    security(("staff_session" = ["content:write"]), ("platform_credential" = ["content:write"])),
)]
pub(crate) async fn create(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    key: IdempotencyKey,
    mut members: Members<ApiError>,
) -> Result<Created<StoredPassage>, ApiError> {
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let client = kernel::authorized(&state, organization, actor, Scope::ContentWrite).await?;
    let once = key.of(members.fingerprint("create passage", &[]));
    let asked = requests::new_passage(&mut members);
    let NewPassage { root, passage } = members.finish(asked)?;
    let stored =
        if let Some((stimulus, version)) = storing::earlier(&state, organization, &once).await? {
            read(&client, stimulus, Some(version)).await?
        } else {
            let target = Target::New(root.map(|root| root.to_string().into()));
            let written = (Written::Passage(&passage), target);
            let (version, place) =
                storing::store((&state, &client), &authenticated, &once, written).await?;
            StoredPassage::new((version, place, passage))
        };
    Ok(created(format!("/v1/passages/{}", stored.id), stored))
}

#[utoipa::path(
    post,
    path = "/passages/{stimulus}/versions",
    operation_id = "change_passage",
    tag = "content",
    summary = "Change a passage",
    description = "Stores a changed passage as the next version of its stimulus, after the latest there is, whichever \
                   version it changes. A test holds the version it held; one assembled afterwards of the questions \
                   about the passage shows the new one.",
    params(
        ("stimulus" = StimulusId, Path, description = "The stimulus's identifier in the kernel"),
        IdempotencyKey,
    ),
    request_body(content = ChangedPassage, content_type = "application/json"),
    responses(
        (status = 201, description = "The version, or the one the first request with the idempotency key stored", body = StoredPassage, headers(("Location" = String, description = "The path of the version"))),
        (status = 400, description = "The path cannot be decoded, or the body is not JSON: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        ContentWriteChangeProblems,
        (status = 404, description = "No stimulus of the item bank has the identifier, or it has no version of the number the request changes: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The version the request changes holds what a passage does not, which `errors` names: `question_not_editable`", body = Problem, content_type = "application/problem+json"),
        (status = 413, description = "The body is longer than 2 MiB: `body_too_large`", body = Problem, content_type = "application/problem+json"),
        (status = 415, description = "The body is not `application/json`: `unsupported_media_type`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The body states no passage, each member at fault named: `invalid_request`; the kernel refused the document of the passage: `invalid_content`; or the `Idempotency-Key` header names another request: `idempotency_key_reused`", body = Problem, content_type = "application/problem+json"),
        KernelProblems,
    ),
    security(("staff_session" = ["content:write"]), ("platform_credential" = ["content:write"])),
)]
pub(crate) async fn change(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    named: Result<PathId<StimulusId>, ApiError>,
    key: IdempotencyKey,
    mut members: Members<ApiError>,
) -> Result<Created<StoredPassage>, ApiError> {
    let PathId(stimulus) = named?;
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let client = kernel::authorized(&state, organization, actor, Scope::ContentWrite).await?;
    let once = key.of(members.fingerprint("change passage", &[stimulus.uuid().as_bytes()]));
    let asked = requests::changed_passage(&mut members);
    let ChangedPassage { version, passage } = members.finish(asked)?;
    let stored = if let Some((stimulus, version)) =
        storing::earlier(&state, organization, &once).await?
    {
        read(&client, stimulus, Some(version)).await?
    } else {
        let changed = (ContentKind::Stimulus, stimulus);
        let (_, place, _) = places::read(&client, changed, Some(version), Passage::read).await?;
        let target = Target::NextVersion(stimulus, place);
        let written = (Written::Passage(&passage), target);
        let (version, place) =
            storing::store((&state, &client), &authenticated, &once, written).await?;
        StoredPassage::new((version, place, passage))
    };
    let location = format!("/v1/content/{}/versions/{}", stored.id, stored.version);
    Ok(created(location, stored))
}

#[utoipa::path(
    get,
    path = "/passages/{stimulus}",
    operation_id = "get_passage",
    tag = "content",
    summary = "Retrieve a passage",
    description = "A version of a stimulus as a passage, whether it was written here or imported, where storing that \
                   passage would give an equal document.",
    params(
        ("stimulus" = StimulusId, Path, description = "The stimulus's identifier in the kernel"),
        VersionQuery,
    ),
    responses(
        (status = 200, description = "The version, as a passage", body = StoredPassage),
        (status = 400, description = "The path or the query cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        ContentReadProblems,
        (status = 404, description = "No stimulus of the item bank has the identifier, or it has no such version: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The version holds what a passage does not, which `errors` names: `question_not_editable`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The version is no whole number from 1: `invalid_request`", body = Problem, content_type = "application/problem+json"),
        KernelProblems,
    ),
    security(("staff_session" = ["content:read"]), ("platform_credential" = ["content:read"])),
)]
pub(crate) async fn get(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    PathId(stimulus): PathId<StimulusId>,
    version: Result<Query<VersionQuery>, QueryRejection>,
) -> Result<Json<StoredPassage>, ApiError> {
    let version = version?.0.check()?;
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let client = kernel::authorized(&state, organization, actor, Scope::ContentRead).await?;
    let passage = read(&client, stimulus, version).await?;
    let version = (&stimulus, passage.version);
    readings::record(&state, &authenticated, Scope::ContentRead, version).await?;
    Ok(Json(passage))
}

/// Version `version` of `stimulus`, or its latest without one, read with
/// `client`, as a passage.
async fn read(
    client: &Client,
    stimulus: StimulusId,
    version: Option<u32>,
) -> Result<StoredPassage, ApiError> {
    let stimulus = (ContentKind::Stimulus, stimulus);
    let held = places::read(client, stimulus, version, Passage::read).await?;
    Ok(StoredPassage::new(held))
}

/// The root to store the question `asked` in, that of the passage it is about
/// or the one it states, if any, and its reference to the passage. `within` is where in the request the question stands, as a JSON pointer.
///
/// # Errors
///
/// Refuses a passage that the item bank does not hold, and a root that is
/// not the passage's, or returns the failure of the kernel.
pub(crate) async fn place(
    client: &Client,
    asked: &NewQuestion,
    within: &str,
) -> Result<(Option<KernelRootId>, Option<PassageReference>), ApiError> {
    let refused = |member: &str, detail: &str| {
        let invalid = InvalidField::new(format!("{within}/{member}"), detail);
        ApiError::from(RequestError::Invalid(vec![invalid]))
    };
    let root = asked.root.map(|root| KernelRootId::from(root.to_string()));
    let Some(passage) = asked.passage else {
        return Ok((root, None));
    };
    let passage = ResourceId::from(passage.to_string());
    let held = client
        .get_content(ContentKind::Stimulus.of_kernel(), &passage)
        .await
        .map_err(|error| {
            if error.is_refused_with(&ProblemCode::NotFound) {
                refused("passage", "is no passage of the item bank")
            } else {
                kernel::failure(&error)
            }
        })?;
    let place = Place::of_kernel(held.root, held.path, held.qti_identifier)?;
    if root.is_some_and(|root| root != place.root) {
        return Err(refused("root", "must be the root of the passage"));
    }
    let reference = PassageReference {
        identifier: place.identifier,
        href: qti_document::href(&place.path),
    };
    Ok((Some(place.root), Some(reference)))
}

/// The passage that `reference` names, asked of the kernel with `client`;
/// `None` for one that is deleted.
///
/// # Errors
///
/// Returns the failure of the kernel.
pub(super) async fn named(
    client: &Client,
    reference: &PassageReference,
) -> Result<Option<StimulusId>, ApiError> {
    content_named(client, ContentKind::Stimulus, reference.identifier.as_str()).await
}
