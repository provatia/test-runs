//! The endpoints of questions.

use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use provatia_api::{InvalidField, Members, RequestError};
use provatia_authoring::questions::Question;
use provatia_kernel_client::Client;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::places::{self, Place};
use super::requests::{self, ChangedQuestion, NewQuestion};
use super::storing::{self, Target, Written};
use super::{files, passages};
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::idempotency::IdempotencyKey;
use crate::api::path_id::PathId;
use crate::api::problem::{ApiError, KernelProblems};
use crate::api::{Created, created, kernel};
use crate::content::readings;
use crate::content::storing::earlier;
use crate::id::{ItemId, RootId, StimulusId};
use crate::state::ApiState;

/// A version of an item, as a question.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct StoredQuestion {
    /// The item's identifier in the kernel.
    id: ItemId,
    /// The number of the version, an item's versions being numbered from 1.
    #[schema(minimum = 1)]
    version: u32,
    /// The root that holds its document and the files its texts name, where
    /// a file that a later version shows is stored too.
    #[schema(value_type = RootId)]
    root: String,
    /// The path of its document in the root, against which the names of
    /// files in its texts resolve.
    path: String,
    /// The passage it is about.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    passage: Option<StimulusId>,
    /// The question the version holds, in the form a request states one.
    question: Question,
}

impl StoredQuestion {
    /// Version `version` of `id`, at `place`, which holds `question`, about
    /// `passage` if any.
    fn new(
        (id, version): ItemVersion,
        place: Place,
        (question, passage): (Question, Option<StimulusId>),
    ) -> Self {
        Self {
            id,
            version,
            root: place.root.as_str().to_owned(),
            path: place.path,
            passage,
            question,
        }
    }
}

/// The version to read.
#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct VersionQuery {
    /// The number of the version; the latest when absent.
    #[param(value_type = Option<u32>, minimum = 1, nullable = false)]
    version: Option<String>,
}

impl VersionQuery {
    /// The number asked for, if any.
    pub(crate) fn check(self) -> Result<Option<u32>, RequestError> {
        let Some(version) = self.version else {
            return Ok(None);
        };
        match version.parse() {
            Ok(version) if version > 0 => Ok(Some(version)),
            _ => {
                let invalid = InvalidField::new("version", "must be a whole number from 1");
                Err(RequestError::Invalid(vec![invalid]))
            }
        }
    }
}

#[utoipa::path(
    post,
    path = "/questions",
    operation_id = "create_question",
    tag = "content",
    summary = "Create a question",
    description = "Creates a question of the item bank, stored in the kernel as version 1 of an item, a QTI 3.0.1 \
                   document whose QTI identifier the assessment platform generates, in a root of its own, the one that \
                   holds its files, or the one of the passage it is about.",
    params(IdempotencyKey),
    request_body(content = NewQuestion, content_type = "application/json"),
    responses(
        (status = 201, description = "The question, or the one the first request with the idempotency key created", body = StoredQuestion, headers(("Location" = String, description = "The path of the question"))),
        (status = 404, description = "The question an earlier request with the idempotency key created was deleted since: `not_found`"),
        (status = 422, description = "The body states no question, each member at fault named: `invalid_request`; the kernel refused the document of the question: `invalid_content`"),
        KernelProblems,
    ),
    security(("staff_session" = ["content:write"]), ("platform_credential" = ["content:write"])),
)]
pub(crate) async fn create(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    key: IdempotencyKey,
    mut members: Members<ApiError>,
) -> Result<Created<StoredQuestion>, ApiError> {
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let client = kernel::authorized(&state, organization, actor, Scope::ContentWrite).await?;
    let once = key.of(members.fingerprint("create question", &[]));
    let asked = requests::new_question(&mut members);
    let asked = members.finish(asked)?;
    let created_question =
        if let Some((item, version)) = earlier(&state, organization, &once).await? {
            stored(&client, read(&client, item, Some(version)).await?).await?
        } else {
            let (root, reference) = passages::place(&client, &asked, "").await?;
            let NewQuestion {
                passage,
                mut question,
                ..
            } = asked;
            question.common.passage = reference;
            let target = Target::New(root);
            let (version, place) = storing::store(
                (&state, &client),
                &authenticated,
                &once,
                (Written::Question(&question), target),
            )
            .await?;
            StoredQuestion::new(version, place, (question, passage))
        };
    Ok(created(
        format!("/v1/questions/{}", created_question.id),
        created_question,
    ))
}

#[utoipa::path(
    post,
    path = "/questions/{item}/versions",
    operation_id = "change_question",
    tag = "content",
    summary = "Change a question",
    description = "Stores a changed question as the next version of its item, after the latest there is, whichever \
                   version it changes; the earlier versions stay as they were, and a test holds the one it held.",
    params(
        ("item" = ItemId, Path, description = "The item's identifier in the kernel"),
        IdempotencyKey,
    ),
    request_body(content = ChangedQuestion, content_type = "application/json"),
    responses(
        (status = 201, description = "The version, or the one the first request with the idempotency key stored", body = StoredQuestion, headers(("Location" = String, description = "The path of the version"))),
        (status = 404, description = "No item of the item bank has the identifier, or it has no version of the number the request changes: `not_found`"),
        (status = 409, description = "The version the request changes holds what a question does not, which `errors` names: `question_not_editable`"),
        (status = 422, description = "The body states no question, each member at fault named: `invalid_request`; the kernel refused the document of the question: `invalid_content`"),
        KernelProblems,
    ),
    security(("staff_session" = ["content:write"]), ("platform_credential" = ["content:write"])),
)]
pub(crate) async fn change(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    named: Result<PathId<ItemId>, ApiError>,
    key: IdempotencyKey,
    mut members: Members<ApiError>,
) -> Result<Created<StoredQuestion>, ApiError> {
    let PathId(item) = named?;
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let client = kernel::authorized(&state, organization, actor, Scope::ContentWrite).await?;
    let once = key.of(members.fingerprint("change question", &[item.uuid().as_bytes()]));
    let asked = requests::changed_question(&mut members);
    let ChangedQuestion {
        version,
        mut question,
    } = members.finish(asked)?;
    let changed = if let Some((item, version)) = earlier(&state, organization, &once).await? {
        stored(&client, read(&client, item, Some(version)).await?).await?
    } else {
        let ([begun, place], latest) =
            places::read_latest(&client, item, version, Question::read).await?;
        question.common.passage = latest.common.passage;
        let asked = (&state, &client, organization, &once);
        let written = Written::Question(&question);
        let renamed = files::bring_along(asked, (&begun, &place), written).await?;
        question = question.with_files(&renamed).map_err(files::not_renamed)?;
        let target = Target::NextVersion(item, place);
        let written = (Written::Question(&question), target);
        let (version, place) =
            storing::store((&state, &client), &authenticated, &once, written).await?;
        stored(&client, (version, place, question)).await?
    };
    let location = format!("/v1/content/{}/versions/{}", changed.id, changed.version);
    Ok(created(location, changed))
}

#[utoipa::path(
    get,
    path = "/questions/{item}",
    operation_id = "get_question",
    tag = "content",
    summary = "Retrieve a question",
    description = "A version of an item as a question, whether it was written here or imported, where storing that \
                   question would give an equal document. The audit trail holds who read it, as `content.read`.",
    params(
        ("item" = ItemId, Path, description = "The item's identifier in the kernel"),
        VersionQuery,
    ),
    responses(
        (status = 200, description = "The version, as a question", body = StoredQuestion),
        (status = 404, description = "No item of the item bank has the identifier, or it has no such version: `not_found`"),
        (status = 409, description = "The version holds what a question does not, which `errors` names: `question_not_editable`"),
        KernelProblems,
    ),
    security(("staff_session" = ["content:read"]), ("platform_credential" = ["content:read"])),
)]
pub(crate) async fn get(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    PathId(item): PathId<ItemId>,
    version: Result<Query<VersionQuery>, QueryRejection>,
) -> Result<Json<StoredQuestion>, ApiError> {
    let version = version?.0.check()?;
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let client = kernel::authorized(&state, organization, actor, Scope::ContentRead).await?;
    let held = read(&client, item, version).await?;
    let version = (&item, held.0.1);
    let question = stored(&client, held).await?;
    readings::record(&state, &authenticated, Scope::ContentRead, version).await?;
    Ok(Json(question))
}

/// Version `version` of `item`, or its latest without one, read with
/// `client`, as a question, and its place.
///
/// # Errors
///
/// Answers 404 for a version the item bank lacks, and 409 for one that
/// holds what a question does not, which it names.
pub(crate) async fn read(
    client: &Client,
    item: ItemId,
    version: Option<u32>,
) -> Result<(ItemVersion, Place, Question), ApiError> {
    places::read(client, item, version, Question::read).await
}

/// The version of an item, by its number.
type ItemVersion = (ItemId, u32);

/// The question that `read` returned, with the passage it is about, whose
/// identifier `client` asks for.
async fn stored(
    client: &Client,
    (version, place, question): (ItemVersion, Place, Question),
) -> Result<StoredQuestion, ApiError> {
    let passage = match &question.common.passage {
        Some(reference) => passages::named(client, reference).await?,
        None => None,
    };
    Ok(StoredQuestion::new(version, place, (question, passage)))
}
