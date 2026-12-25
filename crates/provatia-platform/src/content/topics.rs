//! The topics by which questions are filed: the one of an item, changed, and
//! those in use. The kernel holds them.

use axum::Json;
use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use provatia_api::{
    EntityTag, IfMatch, InvalidField, MergePatch, Page, PageQuery, RequestError, Tagged, member,
};
use provatia_kernel_client::{Cursor, ItemId, ListQuery, ProblemCode, ResourceId};
use serde::Serialize;
use serde_json::Value;
use utoipa::ToSchema;
use uuid::Uuid;

use super::endpoints::{Content, content_object, missing};
use super::{ContentKind, previews};
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, change};
use crate::api::kernel;
use crate::api::problem::{
    ApiError, ContentReadProblems, ContentWriteChangeProblems, KernelProblems, MergePatchProblems,
    Problem,
};
use crate::records::{AuditRecord, unconfirmed};
use crate::state::ApiState;
use crate::text::bounded;

/// The characters a topic holds at most, as the kernel has it.
const MAX_CHARACTERS: usize = 100;

/// A change of what no version of a content object holds, as a JSON merge
/// patch.
#[derive(Debug, ToSchema)]
pub(crate) struct UpdateContent {
    /// The topic of an item, of 1 to 100 characters without the white space
    /// around it, which becomes as it was first written when another item
    /// has it in another case; or `null` for none. Kept when omitted.
    #[schema(value_type = Option<String>, required = false, min_length = 1)]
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

impl UpdateContent {
    /// The change `members` hold.
    fn read(MergePatch(mut members): MergePatch<ApiError>) -> Result<Self, ApiError> {
        let topic = members.optional("topic", |value| {
            if value.is_null() {
                Ok(TopicChange::Removed)
            } else {
                topic(value).map(TopicChange::To)
            }
        });
        members.finish(Some(Self { topic }))
    }
}

/// The topic that the member `value` states, without the white space around
/// it.
fn topic(value: &Value) -> Result<String, String> {
    bounded(member::string(value)?.trim(), MAX_CHARACTERS).map_err(|error| error.to_string())
}

#[utoipa::path(
    patch,
    path = "/content/{content}",
    operation_id = "update_content",
    tag = "content",
    summary = "Change the topic of an item",
    description = "States, changes, or removes the topic by which an item is found and its scores are summed, and \
                   creates no version.",
    params(
        ("content" = String, Path, description = "The content object's identifier in the kernel, with the prefix of its kind"),
        IfMatch,
    ),
    request_body(content = UpdateContent, content_type = "application/merge-patch+json"),
    responses(
        (status = 200, description = "The content object, changed", body = Content, headers(
            ("ETag" = String, description = "The entity tag of what a change of the content object changes"),
        )),
        (status = 400, description = "The path or the body cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        ContentWriteChangeProblems,
        (status = 404, description = "No content object of the item bank has the identifier: `not_found`", body = Problem, content_type = "application/problem+json"),
        MergePatchProblems,
        (status = 422, description = "A member is unknown, the topic is of a length outside its bounds or holds a control character, or the content object is no item: `invalid_request`", body = Problem, content_type = "application/problem+json"),
        KernelProblems,
    ),
    security(("staff_session" = ["content:write"]), ("platform_credential" = ["content:write"])),
)]
pub(crate) async fn update(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    content: Result<Path<String>, PathRejection>,
    if_match: IfMatch,
    patch: MergePatch<ApiError>,
) -> Result<Tagged<Content>, ApiError> {
    let (kind, content) = content_object(content?.0)?;
    let UpdateContent { topic } = UpdateContent::read(patch)?;
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let client = kernel::authorized(&state, organization, actor, Scope::ContentWrite).await?;
    if kind != ContentKind::Item {
        client
            .get_content(kind.of_kernel(), &content)
            .await
            .map_err(|error| missing(&error, &content))?;
        let refused = InvalidField::new("/topic", "is what an item alone has");
        return Err(RequestError::Invalid(vec![refused]).into());
    }
    let item = ItemId::from(content.to_string());
    let held = client
        .get_item(&item)
        .await
        .map_err(|error| missing(&error, &content))?;
    if previews::is_name(&held.value.qti_identifier) {
        return Err(ApiError::not_found(format!(
            "{content} is the item of a preview"
        )));
    }
    let read = Content::new(kind, held.value);
    if_match.check(&EntityTag::of::<UpdateContent>(&read))?;
    let topic = match topic {
        Some(TopicChange::To(topic)) => Some(topic),
        Some(TopicChange::Removed) => None,
        None => read.topic.clone(),
    };
    if topic == read.topic {
        return Ok(Tagged::of::<UpdateContent>(read));
    }
    // The change is made on the item as read, so the kernel makes it once at
    // most, and the key names the record alone.
    let key = Uuid::now_v7().to_string();
    let changed = unconfirmed::ask(
        state.pool(),
        organization,
        authenticated.staff_actor(),
        &key,
        &AuditRecord::new("content.classify_unconfirmed", &content),
        client.change_topic(&item, topic.as_deref(), &held.tag),
    )
    .await?
    .map_err(|error| refusal(&error, &content))?;
    change(
        &state.database,
        organization,
        actor,
        Access::Scope(Scope::ContentWrite),
        async |transaction| {
            unconfirmed::delete(transaction, &key).await?;
            Ok(Changed::recorded(
                Tagged::of::<UpdateContent>(Content::new(kind, changed.value)),
                AuditRecord::new("content.classify", &content),
            ))
        },
    )
    .await
}

/// The answer to a change of `content` the kernel refused: as [`missing`],
/// or that another changed it after it was read.
fn refusal(error: &provatia_kernel_client::RequestError, content: &ResourceId) -> ApiError {
    if error.is_refused_with(&ProblemCode::PreconditionFailed) {
        RequestError::PreconditionFailed.into()
    } else {
        missing(error, content)
    }
}

/// A topic that at least one item has.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct Topic {
    /// The topic, as it was first written.
    topic: String,
}

#[utoipa::path(
    get,
    path = "/topics",
    operation_id = "list_topics",
    tag = "content",
    summary = "List the topics in use",
    description = "The topics that items of the item bank have, in the order in which they were first written, a \
                   page at a time.",
    params(PageQuery),
    responses(
        (status = 200, description = "A page of the topics", body = Page<Topic>),
        (status = 400, description = "The query cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        ContentReadProblems,
        (status = 422, description = "The limit or the cursor is invalid: `invalid_request`", body = Problem, content_type = "application/problem+json"),
        KernelProblems,
    ),
    security(("staff_session" = ["content:read"]), ("platform_credential" = ["content:read"])),
)]
pub(crate) async fn list(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    page: Result<Query<PageQuery>, QueryRejection>,
) -> Result<Json<Page<Topic>>, ApiError> {
    let page = page?.0.validate()?;
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let client = kernel::authorized(&state, organization, actor, Scope::ContentRead).await?;
    let cursor = page.cursor().map(Cursor::from);
    let page = client
        .list_topics(&ListQuery {
            limit: Some(page.limit()),
            cursor: cursor.as_ref(),
        })
        .await
        .map_err(|error| kernel::failure(&error))?;
    let data = page
        .data
        .into_iter()
        .map(|held| Topic { topic: held.topic });
    Ok(Json(Page {
        data: data.collect(),
        next_cursor: page.next_cursor.map(|cursor| cursor.as_str().to_owned()),
    }))
}
