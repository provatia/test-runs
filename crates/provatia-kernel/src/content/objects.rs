//! Content objects: reading one, as of its latest version or of an earlier
//! one, and changing what none of its versions holds.

use std::collections::{BTreeMap, BTreeSet};

use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::extract::{Path, Query};
use provatia_api::{EntityTag, IfMatch, MERGE_PATCH, Tagged};
use provatia_qti::Identifier;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use super::description::CompanionMaterialKind;
use super::item_summary::KeyFault;
use super::pins::{self, PinnedItem, PinnedSection, PinnedStimulus};
use super::versions::version_number;
use super::{not_found, topics};
use crate::api::body::MergePatch;
use crate::api::problem::{ApiCredentialProblems, ApiError, Invalid, Problem};
use crate::database::{Transaction, tenant_transaction};
use crate::id::{ContentId, ContentKind, RootId, TestId};
use crate::tenancy::authentication::Credential;
use crate::tenancy::scope::Scope;

/// A content object, as of its latest version or of the one a request names.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct ContentObject {
    /// Its identifier.
    pub(super) id: ContentId,
    /// The QTI identifier of the version.
    #[schema(value_type = String)]
    qti_identifier: Identifier,
    /// The title of the version.
    title: String,
    /// The number of the version, counted from 1.
    #[schema(minimum = 1)]
    version: i32,
    /// The root of the version.
    root: RootId,
    /// The path of the version within the root.
    path: String,
    /// When the content object was created.
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
    #[serde(flatten)]
    #[schema(inline)]
    of_kind: OfKind,
}

/// The kind of a content object, with what objects of the kind alone have.
#[derive(Debug, Serialize, ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum OfKind {
    /// An item.
    Item {
        /// Its topic, where it has one, which belongs to none of its versions.
        #[schema(nullable = false)]
        #[serde(skip_serializing_if = "Option::is_none")]
        topic: Option<String>,
        /// What is wrong with the key of the version; absent where nothing
        /// is.
        #[schema(nullable = false)]
        #[serde(skip_serializing_if = "Option::is_none")]
        key_fault: Option<KeyFault>,
        /// The kinds of companion material the version declares, each once.
        #[schema(value_type = Vec<CompanionMaterialKind>)]
        companion_materials: Vec<String>,
    },
    /// A test, with what the version pins.
    Test {
        /// The item version of each item reference, in order of reference
        /// identifier.
        items: Vec<PinnedItem>,
        /// The section versions, each at every path the test's root holds it
        /// at, in order of that path.
        sections: Vec<PinnedSection>,
        /// The stimulus versions, in order of path.
        stimuli: Vec<PinnedStimulus>,
    },
    /// A section document, which a test's section references name.
    Section,
    /// A shared stimulus, which items present with themselves.
    Stimulus,
}

/// A request to change what no version of a content object holds: the topic
/// of an item.
#[derive(Debug, ToSchema)]
pub(crate) struct UpdateContent {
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

impl UpdateContent {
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

/// The version a content object is read as of, as the query gives it.
#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct AsOfQuery {
    /// The number of the version to give the content object as of, rather
    /// than its latest.
    #[param(value_type = Option<u32>, nullable = false, minimum = 1)]
    version: Option<String>,
}

#[utoipa::path(
    get,
    path = "/content/{content}",
    operation_id = "get_content",
    tag = "content",
    summary = "Retrieve a content object",
    description = "The item, the test, the section, or the stimulus as of its latest version, or of the one the \
                   request names; a test with what that version pins.",
    params(("content" = ContentId, Path, description = "The content object"), AsOfQuery),
    responses(
        (status = 200, description = "The content object, as of the version", body = ContentObject, headers(
            ("ETag" = String, description = "The entity tag of what a change of the content object changes"),
        )),
        (status = 400, description = "The path or query cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such content object or version, or an identifier of another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The version is no whole number from 1: `invalid_request`", body = Problem, content_type = "application/problem+json"),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["content:read"])),
)]
pub(crate) async fn get(
    credential: Credential,
    content: Result<Path<String>, PathRejection>,
    as_of: Result<Query<AsOfQuery>, QueryRejection>,
) -> Result<Tagged<ContentObject>, ApiError> {
    credential.require(Scope::ContentRead)?;
    let id: ContentId = provatia_api::from_path(&content?.0)?;
    let version = version_number("version", as_of?.0.version)?;
    let mut transaction = tenant_transaction(&credential.database, credential.tenant).await?;
    let object = load(&mut transaction, id, version).await?;
    transaction.commit().await?;
    Ok(Tagged::of::<UpdateContent>(object))
}

#[utoipa::path(
    patch,
    path = "/content/{content}",
    operation_id = "update_content",
    tag = "content",
    summary = "Update a content object",
    description = "Changes the topic of an item as a JSON merge patch gives it, and creates no version. The change is made \
                   on the item as the client read it: `If-Match` names the `ETag` of its `GET` or of its last change.",
    params(("content" = ContentId, Path, description = "The content object"), IfMatch),
    request_body(content = UpdateContent, content_type = MERGE_PATCH),
    responses(
        (status = 200, description = "The content object, changed", body = ContentObject, headers(
            ("ETag" = String, description = "The entity tag of what a change of the content object changes"),
        )),
        (status = 400, description = "The path cannot be decoded, or the body is not JSON: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such content object, or an identifier of another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 412, description = "The content object was changed since it was read, as `If-Match` names it: `precondition_failed`", body = Problem, content_type = "application/problem+json"),
        (status = 413, description = "The body is longer than the endpoint accepts, which the API conventions give: `body_too_large`", body = Problem, content_type = "application/problem+json"),
        (
            status = 415,
            description = "The body is not `application/merge-patch+json`: `unsupported_media_type`",
            body = Problem,
            content_type = "application/problem+json",
            headers(("Accept-Patch" = String, description = "`application/merge-patch+json`, the patch format the endpoint takes"))
        ),
        (status = 422, description = "The topic is invalid, or stated for no item, or the body names what cannot change: `invalid_request`", body = Problem, content_type = "application/problem+json"),
        (status = 428, description = "The request has no `If-Match`: `precondition_required`", body = Problem, content_type = "application/problem+json"),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["content:write"])),
)]
pub(crate) async fn update(
    credential: Credential,
    content: Result<Path<String>, PathRejection>,
    if_match: IfMatch,
    body: Result<MergePatch, ApiError>,
) -> Result<Tagged<ContentObject>, ApiError> {
    credential.require(Scope::ContentWrite)?;
    let id: ContentId = provatia_api::from_path(&content?.0)?;
    let request = UpdateContent::read(body)?;
    if request.topic.is_some() && id.kind != ContentKind::Item {
        let refused = Invalid::field("/topic", "is what an item alone has");
        return Err(ApiError::invalid_request(vec![refused]));
    }
    let mut transaction = tenant_transaction(&credential.database, credential.tenant).await?;
    // Held until the change, so that no other change comes between the tag
    // compared and it.
    hold(&mut transaction, &[id.uuid], Hold::Changed).await?;
    let read = load(&mut transaction, id, None).await?;
    if_match.check(&EntityTag::of::<UpdateContent>(&read))?;
    let topic = match &request.topic {
        None => return Ok(Tagged::of::<UpdateContent>(read)),
        Some(TopicChange::To(topic)) => Some(topic.as_str()),
        Some(TopicChange::Removed) => None,
    };
    topics::give(&mut transaction, credential.tenant, id.uuid, topic).await?;
    let object = load(&mut transaction, id, None).await?;
    transaction.commit().await?;
    Ok(Tagged::of::<UpdateContent>(object))
}

/// What a transaction holds content objects against until it ends. A deletion
/// thus either finds what a request that refers to the object added, or
/// takes the object before that request, which then finds it gone.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Hold {
    /// Their deletion, while a version of each is referred to.
    Referred,
    /// Their deletion and every change, while each gets a version or a topic.
    Changed,
    /// Every other request that holds them, while they are deleted.
    Deleted,
}

/// Holds those of `ids`, content objects, that the tenant has, and returns
/// them. Only a deletion makes a request that refers to several wait, and it
/// holds one and waits for no other, so their order does not matter.
pub(crate) async fn hold(
    transaction: &mut Transaction,
    ids: &[Uuid],
    hold: Hold,
) -> Result<BTreeSet<Uuid>, sqlx::Error> {
    let query = match hold {
        Hold::Referred => {
            "SELECT content_id FROM content_objects WHERE content_id = ANY($1) FOR KEY SHARE"
        }
        Hold::Changed => {
            "SELECT content_id FROM content_objects WHERE content_id = ANY($1) FOR NO KEY UPDATE"
        }
        Hold::Deleted => {
            "SELECT content_id FROM content_objects WHERE content_id = ANY($1) FOR UPDATE"
        }
    };
    let locked: Vec<Uuid> = sqlx::query_scalar(query)
        .bind(ids)
        .fetch_all(&mut **transaction)
        .await?;
    Ok(locked.into_iter().collect())
}

/// The content object `id` as of its version `version`, or of its latest
/// without one.
///
/// # Errors
///
/// Answers 404 when the tenant has no such object, or it no such version.
pub(super) async fn load(
    transaction: &mut Transaction,
    id: ContentId,
    version: Option<i32>,
) -> Result<ContentObject, ApiError> {
    let row: Option<ObjectRow> = sqlx::query_as(select_objects!(
        "AND ($3::integer IS NULL OR v.version = $3)",
        "WHERE o.content_id = $1 AND o.kind = $2"
    ))
    .bind(id.uuid)
    .bind(id.kind)
    .bind(version)
    .fetch_optional(&mut **transaction)
    .await?;
    with_pins(transaction, row.into_iter().collect())
        .await?
        .pop()
        .ok_or_else(|| not_found(id))
}

/// The content objects an import stored a version of in `root`, each as of
/// that version, in order of path.
pub(super) async fn list_imported(
    transaction: &mut Transaction,
    root: RootId,
) -> Result<Vec<ContentObject>, sqlx::Error> {
    let rows = sqlx::query_as(concat!(
        "SELECT o.content_id AS id, o.kind, o.qti_identifier, v.title, v.version, ",
        topic_of_object!(),
        ", v.root_id AS root, v.path, v.key_fault, v.companion_materials, o.created_at
         FROM content_versions v
         JOIN content_objects o ON o.tenant_id = v.tenant_id AND o.content_id = v.content_id
         WHERE v.root_id = $1 AND v.imported
         ORDER BY v.path"
    ))
    .bind(root.uuid())
    .fetch_all(&mut **transaction)
    .await?;
    with_pins(transaction, rows).await
}

/// A content object as stored, as of one of its versions.
#[derive(sqlx::FromRow)]
struct ObjectRow {
    id: Uuid,
    kind: ContentKind,
    #[sqlx(try_from = "String")]
    qti_identifier: Identifier,
    title: String,
    version: i32,
    topic: Option<String>,
    #[sqlx(try_from = "Uuid")]
    root: RootId,
    path: String,
    key_fault: Option<KeyFault>,
    companion_materials: Vec<String>,
    created_at: OffsetDateTime,
}

/// The content objects of `rows`, in their order, each test with what its
/// version pins.
async fn with_pins(
    transaction: &mut Transaction,
    rows: Vec<ObjectRow>,
) -> Result<Vec<ContentObject>, sqlx::Error> {
    let tests: Vec<(TestId, i32)> = rows
        .iter()
        .filter(|row| row.kind == ContentKind::Test)
        .map(|row| (TestId::from(row.id), row.version))
        .collect();
    let (mut items, mut sections, mut stimuli) =
        (BTreeMap::new(), BTreeMap::new(), BTreeMap::new());
    if !tests.is_empty() {
        items = by_test(pins::list(transaction, &tests).await?);
        sections = by_test(pins::list_sections(transaction, &tests).await?);
        stimuli = by_test(pins::list_stimuli(transaction, &tests).await?);
    }
    let objects = rows.into_iter().map(|row| {
        let test = TestId::from(row.id);
        ContentObject {
            id: ContentId {
                kind: row.kind,
                uuid: row.id,
            },
            qti_identifier: row.qti_identifier,
            title: row.title,
            version: row.version,
            root: row.root,
            path: row.path,
            created_at: row.created_at,
            of_kind: match row.kind {
                ContentKind::Item => OfKind::Item {
                    topic: row.topic,
                    key_fault: row.key_fault,
                    companion_materials: row.companion_materials,
                },
                ContentKind::Test => OfKind::Test {
                    items: items.remove(&test).unwrap_or_default(),
                    sections: sections.remove(&test).unwrap_or_default(),
                    stimuli: stimuli.remove(&test).unwrap_or_default(),
                },
                ContentKind::Section => OfKind::Section,
                ContentKind::Stimulus => OfKind::Stimulus,
            },
        }
    });
    Ok(objects.collect())
}

/// What each test pins, of `pinned`, in its order.
fn by_test<T>(pinned: Vec<(TestId, T)>) -> BTreeMap<TestId, Vec<T>> {
    let mut by_test: BTreeMap<TestId, Vec<T>> = BTreeMap::new();
    for (test, pinned) in pinned {
        by_test.entry(test).or_default().push(pinned);
    }
    by_test
}
