//! The endpoints of question sets.

use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use provatia_api::{Members, member};
use provatia_kernel_client::{Client, ResourceId};
use provatia_qti::Identifier;
use serde::Serialize;
use serde_json::json;
use utoipa::ToSchema;

use super::{QuestionSet, QuestionSetItem, StoredSet};
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::authorize;
use crate::api::idempotency::{IdempotencyKey, Once};
use crate::api::path_id::PathId;
use crate::api::problem::{
    ApiError, Code, ContentReadProblems, ContentWriteChangeProblems, KernelProblems, Problem,
};
use crate::api::{Created, created, kernel};
use crate::content::ContentKind;
use crate::content::endpoints::{Content, latest_of, missing, version};
use crate::content::questions::endpoints::VersionQuery;
use crate::content::questions::places::Place;
use crate::content::questions::storing::{self, Target, Written};
use crate::content::test_assembly::endpoints::{instructions, title};
use crate::content::test_storing::{ItemVersion, ToPlace, score_maxima};
use crate::database::organization_transaction;
use crate::id::{ItemId, OrganizationId, SectionId};
use crate::state::ApiState;

/// The items of a question set at most.
const MAX_ITEMS: usize = 200;

/// A version of a question set.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct QuestionSetVersion {
    /// The set's identifier in the kernel, that of a section.
    id: SectionId,
    /// Its QTI identifier.
    qti_identifier: String,
    /// The number of the version, a set's versions being numbered from 1.
    #[schema(minimum = 1)]
    version: u32,
    /// The points its items give together, where it presents all of them and
    /// each declares its maximum; absent otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    points: Option<f64>,
    /// What the version is made of, in the form a request states it.
    question_set: QuestionSet,
}

impl From<(SectionId, StoredSet)> for QuestionSetVersion {
    fn from((id, stored): (SectionId, StoredSet)) -> Self {
        Self {
            id,
            qti_identifier: stored.qti_identifier,
            version: stored.version,
            points: stored.points,
            question_set: stored.question_set,
        }
    }
}

/// The items of a question set, as the item bank lists them.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct ItemsOfQuestionSet {
    /// Each item, once, in the order of the set, as of its latest version.
    items: Vec<Content>,
}

#[utoipa::path(
    post,
    path = "/question-sets",
    operation_id = "create_question_set",
    tag = "content",
    summary = "Create a question set",
    description = "Creates a question set, items that several tests hold together, stored in the kernel as version 1 \
                   of a section, a QTI 3.0.1 document whose QTI identifier the assessment platform generates. It \
                   refers to the version of each item the request names or, where it names none, to the item's \
                   latest version at that moment.",
    params(IdempotencyKey),
    request_body(content = QuestionSet, content_type = "application/json"),
    responses(
        (status = 201, description = "The question set, or the one the first request with the idempotency key created", body = QuestionSetVersion, headers(("Location" = String, description = "The path of the question set"))),
        (status = 400, description = "The body is not JSON: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        ContentWriteChangeProblems,
        (status = 404, description = "The question set an earlier request with the idempotency key created was deleted since: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 413, description = "The body is longer than 2 MiB: `body_too_large`", body = Problem, content_type = "application/problem+json"),
        (status = 415, description = "The body is not `application/json`: `unsupported_media_type`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The body is invalid, or names an item or a version the item bank lacks: `invalid_request`; the kernel refused the document of the set: `invalid_content`; or the `Idempotency-Key` header names another request: `idempotency_key_reused`", body = Problem, content_type = "application/problem+json"),
        KernelProblems,
    ),
    security(("staff_session" = ["content:write"]), ("platform_credential" = ["content:write"])),
)]
pub(crate) async fn create(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    key: IdempotencyKey,
    mut members: Members<ApiError>,
) -> Result<Created<QuestionSetVersion>, ApiError> {
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let client = kernel::authorized(&state, organization, actor, Scope::ContentWrite).await?;
    let once = key.of(members.fingerprint("create question set", &[]));
    let set = question_set(&mut members);
    let set = members.finish(set)?;
    let stored = store((&state, &client), &authenticated, &once, (None, set)).await?;
    Ok(created(format!("/v1/question-sets/{}", stored.id), stored))
}

#[utoipa::path(
    post,
    path = "/question-sets/{section}/versions",
    operation_id = "change_question_set",
    tag = "content",
    summary = "Change a question set",
    description = "Creates the next version of a question set, whole. A test holds the version it held; one assembled \
                   or revised afterwards holds the new one unless it names another.",
    params(
        ("section" = SectionId, Path, description = "The question set's identifier in the kernel"),
        IdempotencyKey,
    ),
    request_body(content = QuestionSet, content_type = "application/json"),
    responses(
        (status = 201, description = "The version, or the one the first request with the idempotency key created", body = QuestionSetVersion, headers(("Location" = String, description = "The path of the version"))),
        (status = 400, description = "The path cannot be decoded, or the body is not JSON: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        ContentWriteChangeProblems,
        (status = 404, description = "No section of the item bank has the identifier: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The section was imported, so it is no question set: `not_a_question_set`", body = Problem, content_type = "application/problem+json"),
        (status = 413, description = "The body is longer than 2 MiB: `body_too_large`", body = Problem, content_type = "application/problem+json"),
        (status = 415, description = "The body is not `application/json`: `unsupported_media_type`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The body is invalid, or names an item or a version the item bank lacks: `invalid_request`; the kernel refused the document of the set: `invalid_content`; or the `Idempotency-Key` header names another request: `idempotency_key_reused`", body = Problem, content_type = "application/problem+json"),
        KernelProblems,
    ),
    security(("staff_session" = ["content:write"]), ("platform_credential" = ["content:write"])),
)]
pub(crate) async fn change(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    named: Result<PathId<SectionId>, ApiError>,
    key: IdempotencyKey,
    mut members: Members<ApiError>,
) -> Result<Created<QuestionSetVersion>, ApiError> {
    let PathId(section) = named?;
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let client = kernel::authorized(&state, organization, actor, Scope::ContentWrite).await?;
    let once = key.of(members.fingerprint("change question set", &[section.uuid().as_bytes()]));
    let set = question_set(&mut members);
    let set = members.finish(set)?;
    let asked = (&state, &client);
    let stored = store(asked, &authenticated, &once, (Some(section), set)).await?;
    let location = format!("/v1/content/{}/versions/{}", stored.id, stored.version);
    Ok(created(location, stored))
}

#[utoipa::path(
    get,
    path = "/question-sets/{section}",
    operation_id = "get_question_set",
    tag = "content",
    summary = "Retrieve a question set",
    description = "What a version of a question set is made of, in the form a request states it.",
    params(
        ("section" = SectionId, Path, description = "The question set's identifier in the kernel"),
        VersionQuery,
    ),
    responses(
        (status = 200, description = "The version", body = QuestionSetVersion),
        (status = 400, description = "The path or the query cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        ContentReadProblems,
        (status = 404, description = "No section of the item bank has the identifier, or the question set has no such version: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The section was imported, so it is no question set: `not_a_question_set`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The version is no whole number from 1: `invalid_request`", body = Problem, content_type = "application/problem+json"),
        KernelProblems,
    ),
    security(("staff_session" = ["content:read"]), ("platform_credential" = ["content:read"])),
)]
pub(crate) async fn get(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    PathId(section): PathId<SectionId>,
    version: Result<Query<VersionQuery>, QueryRejection>,
) -> Result<Json<QuestionSetVersion>, ApiError> {
    let version = version?.0.check()?;
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    authorize(state.pool(), organization, actor, Scope::ContentRead).await?;
    let stored = held(&state, organization, section, version).await?;
    Ok(Json((section, stored).into()))
}

#[utoipa::path(
    get,
    path = "/question-sets/{section}/items",
    operation_id = "list_question_set_items",
    tag = "content",
    summary = "List the items of a question set",
    description = "Each item of a version of a question set, with its title, its QTI identifier, and the number of \
                   its latest version, whichever version the set takes: at most the 200 a set holds.",
    params(
        ("section" = SectionId, Path, description = "The question set's identifier in the kernel"),
        VersionQuery,
    ),
    responses(
        (status = 200, description = "The items", body = ItemsOfQuestionSet),
        (status = 400, description = "The path or the query cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        ContentReadProblems,
        (status = 404, description = "No section of the item bank has the identifier, or the question set has no such version: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The section was imported, so it is no question set: `not_a_question_set`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The version is no whole number from 1: `invalid_request`", body = Problem, content_type = "application/problem+json"),
        KernelProblems,
    ),
    security(("staff_session" = ["content:read"]), ("platform_credential" = ["content:read"])),
)]
pub(crate) async fn list_items(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    PathId(section): PathId<SectionId>,
    version: Result<Query<VersionQuery>, QueryRejection>,
) -> Result<Json<ItemsOfQuestionSet>, ApiError> {
    let version = version?.0.check()?;
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let client = kernel::authorized(&state, organization, actor, Scope::ContentRead).await?;
    let stored = held(&state, organization, section, version).await?;
    let items = stored.question_set.items.iter();
    let items = items.map(|item| item.item.to_string());
    let items = latest_of(&client, ContentKind::Item, items).await?;
    Ok(Json(ItemsOfQuestionSet { items }))
}

/// Version `version` of the question set `section` of `organization`, or its
/// latest without one.
///
/// # Errors
///
/// Answers 409 for a section of the item bank that was imported, and 404 for
/// one the item bank does not hold and for a version the set does not have.
async fn held(
    state: &ApiState,
    organization: OrganizationId,
    section: SectionId,
    version: Option<u32>,
) -> Result<StoredSet, ApiError> {
    let mut transaction = organization_transaction(state.pool(), organization).await?;
    if let Some(stored) = super::load(&mut transaction, section, version).await? {
        transaction.commit().await?;
        return Ok(stored);
    }
    if let Some(version) = version
        && super::load(&mut transaction, section, None)
            .await?
            .is_some()
    {
        transaction.commit().await?;
        let detail = format!("{section} has no version {version}");
        return Err(ApiError::not_found(detail));
    }
    let client = kernel::client_in(state, &mut transaction, organization).await?;
    transaction.commit().await?;
    let content = ResourceId::from(section.to_string());
    let kind = ContentKind::Section.of_kernel();
    Err(match client.get_content(kind, &content).await {
        Ok(_) => ApiError::new(
            Code::NotAQuestionSet,
            format!("the section {section} was imported, so it is no question set"),
        ),
        Err(error) => missing(&error, &content),
    })
}

/// Stores `set` as the next version of the question set named, or as
/// version 1 of a new one, once for the request `once` of `authenticated`,
/// asking the kernel with `client`; a repeat returns what the first request
/// stored.
///
/// # Errors
///
/// Refuses an item or a version the item bank lacks, by its place in the set,
/// and what the kernel refuses; answers as [`held`] for a section that is no
/// question set, and 404 for a repeat whose set was deleted since.
async fn store(
    (state, client): (&ApiState, &Client),
    authenticated: &Authenticated,
    once: &Once,
    (section, set): (Option<SectionId>, QuestionSet),
) -> Result<QuestionSetVersion, ApiError> {
    let organization = authenticated.organization();
    if let Some((section, version)) = storing::earlier(state, organization, once).await? {
        let mut transaction = organization_transaction(state.pool(), organization).await?;
        let stored = super::load(&mut transaction, section, Some(version)).await?;
        transaction.commit().await?;
        let deleted = || ApiError::not_found(format!("the question set {section} was deleted"));
        return Ok((section, stored.ok_or_else(deleted)?).into());
    }
    let identifier = match section {
        Some(section) => Some((section, held(state, organization, section, None).await?)),
        None => None,
    };
    let key = once.kernel_key(organization, "question set root");
    let mut to_place = ToPlace::default();
    for (place, item) in set.items.iter().enumerate() {
        to_place.item(format!("/items/{place}"), item.item, item.version);
    }
    let root = to_place.place(client, &key).await?;
    let versions = root.items.iter();
    let versions: Vec<ItemVersion> = versions
        .map(|item| (item.item.to_string(), item.version))
        .collect();
    let points = set.points(&score_maxima(state, client, organization, &versions).await?);
    let target = match identifier {
        Some((section, held)) => {
            let identifier = Identifier::try_from(held.qti_identifier).map_err(|_| {
                ApiError::internal(
                    "a stored QTI identifier is not one",
                    [("section", json!(section.to_string()))],
                )
            })?;
            Target::NextVersion(section, Place::new(root.id, identifier))
        }
        None => Target::New(Some(root.id)),
    };
    let written = Written::QuestionSet(&set, &root.items, points);
    let ((section, version), place) =
        storing::store((state, client), authenticated, once, (written, target)).await?;
    Ok(QuestionSetVersion {
        id: section,
        qti_identifier: place.identifier.as_str().to_owned(),
        version,
        points,
        question_set: set,
    })
}

/// The question set that `members` hold.
fn question_set(members: &mut Members<ApiError>) -> Option<QuestionSet> {
    let title = members.required("title", title);
    let instructions = members.optional("instructions", instructions);
    let items = members.required_each("items", 1..=MAX_ITEMS, |entry| {
        let item = entry.required("item", member::identifier::<ItemId>);
        let version = entry.optional("version", version);
        item.map(|item| QuestionSetItem { item, version })
    });
    let shuffle = members.optional("shuffle", member::boolean);
    let named = items.as_ref().map_or(MAX_ITEMS, Vec::len);
    let select = members.optional("select", |value| {
        member::integer_within(value, 1..=i32::try_from(named).unwrap_or(i32::MAX))
    });
    Some(QuestionSet {
        title: title?,
        instructions,
        shuffle: shuffle.unwrap_or(false),
        select,
        items: items?,
    })
}
