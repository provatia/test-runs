//! The content repository: roots, and the items, tests, sections, and
//! stimuli at paths within them, with each instance's cache of the content
//! attempts read.

/// The column `topic` of a query of content objects `o`: the topic of an
/// item that has one.
macro_rules! topic_of_object {
    () => {
        "(SELECT t.topic FROM topics t
          WHERE t.tenant_id = o.tenant_id AND t.topic_id = o.topic_id) AS topic"
    };
}

/// A query selecting content objects as of their latest versions: those of
/// the kind `$kind`, with the conditions and order that follow it, or of
/// `any` kind, with their kinds and the conditions and order that follow; or,
/// for `one` of the kind `$kind`, the object `$1` as of its version `$2`, or
/// of its latest when that is null.
macro_rules! select_latest {
    (one $kind:literal) => {
        select_latest!(@ "", "AND ($2::integer IS NULL OR v.version = $2) ",
            "WHERE o.kind = '", $kind, "' AND o.content_id = $1")
    };
    (any, $($rest:literal),+) => {
        select_latest!(@ "o.kind, o.interactions, o.maximum_score, ", "", "WHERE ", $($rest),+)
    };
    ($kind:literal, $($rest:literal),+) => {
        select_latest!(@ "", "", "WHERE o.kind = '", $kind, "' ", $($rest),+)
    };
    (@ $kind_column:literal, $as_of:literal, $($rest:literal),+) => {
        concat!(
            "SELECT o.content_id AS id, ",
            $kind_column,
            "o.qti_identifier, latest.title, ",
            topic_of_object!(),
            ", latest.version,
                    latest.root_id AS root, latest.path, o.created_at
             FROM content_objects o
             CROSS JOIN LATERAL (
                 SELECT v.version, v.root_id, v.path, v.title FROM content_versions v
                 WHERE v.tenant_id = o.tenant_id AND v.content_id = o.content_id ",
            $as_of,
            "ORDER BY v.version DESC LIMIT 1
             ) latest ",
            $($rest),+
        )
    };
}

/// Defines `$name`, the representation of a content object of the kind
/// `$kind`, whose versions are `$document`s, as of its latest version, as
/// `select_latest!` reads it, whose identifier is an `$id`, with the members
/// that this kind alone has.
macro_rules! content_object {
    (
        $(#[$meta:meta])* $name:ident, $id:ty, $document:ty, $kind:literal
        $(, $(#[$member_meta:meta])* $member:ident: $member_type:ty)*
    ) => {
        $(#[$meta])*
        #[derive(Debug, serde::Serialize, utoipa::ToSchema, sqlx::FromRow)]
        pub(crate) struct $name {
            /// Its identifier.
            #[sqlx(try_from = "uuid::Uuid")]
            id: $id,
            /// The QTI identifier of its latest version.
            #[schema(value_type = String)]
            #[sqlx(try_from = "String")]
            qti_identifier: provatia_qti::Identifier,
            /// The title of its latest version.
            title: String,
            /// The number of its latest version, counted from 1.
            #[schema(minimum = 1)]
            version: i32,
            /// The root of its latest version.
            #[sqlx(try_from = "uuid::Uuid")]
            root: crate::id::RootId,
            /// The path of its latest version within the root.
            path: String,
            /// When it was created.
            #[serde(with = "time::serde::rfc3339")]
            created_at: time::OffsetDateTime,
            $($(#[$member_meta])* $member: $member_type,)*
        }

        impl crate::content::documents::ContentObject for $name {
            type Document = $document;

            async fn load_as_of(
                transaction: &mut crate::database::Transaction,
                id: uuid::Uuid,
                version: Option<i32>,
            ) -> Result<Self, crate::api::problem::ApiError> {
                use crate::content::documents::QtiDocument;

                let object: Option<Self> =
                    sqlx::query_as(select_latest!(one $kind))
                        .bind(id)
                        .bind(version)
                        .fetch_optional(&mut **transaction)
                        .await?;
                let kind = <$document>::KIND;
                object.ok_or_else(|| crate::content::documents::not_found(kind, &kind.identifier(id)))
            }
        }
    };
}

pub(crate) mod assessment_items;
pub(crate) mod assessment_sections;
pub(crate) mod assessment_stimuli;
pub(crate) mod assessment_tests;
pub(crate) mod assets;
pub(crate) mod cache;
pub(crate) mod cached_test;
mod deletion;
mod description;
pub(crate) mod documents;
pub(crate) mod exports;
mod interactions;
mod item_summary;
pub(crate) mod modules;
pub(crate) mod packages;
mod parts;
pub(crate) mod pins;
pub(crate) mod presentation;
mod references;
pub(crate) mod referrers;
pub(crate) mod roots;
pub(crate) mod test_content;
pub(crate) mod topics;
pub(crate) mod turns;
mod versions;

use axum::Json;
use axum::extract::Query;
use axum::extract::rejection::QueryRejection;
use provatia_qti::Identifier;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use time::OffsetDateTime;
use unicode_normalization::UnicodeNormalization;
use utoipa::ToSchema;
use uuid::Uuid;

use provatia_api::member;

use provatia_api::InvalidField;

use crate::api::authentication::Credential;
use crate::api::pagination;
use crate::api::problem::{ApiCredentialProblems, ApiError, Problem};
use crate::api::separated::separated;
use crate::database::tenant_transaction;
use crate::events::Resource;
use crate::id::{ItemId, RootId, SectionId, StimulusId, TestId};
use crate::tenancy::scope::Scope;
use provatia_api::{Page, PageQuery};

/// The kind of a content object.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub(crate) enum ContentKind {
    /// An assessment item.
    Item,
    /// An assessment test.
    Test,
    /// A section document, which a test's section references name.
    Section,
    /// A shared stimulus, which items present with themselves.
    Stimulus,
}

impl ContentKind {
    /// Every kind.
    const ALL: [Self; 4] = [Self::Item, Self::Test, Self::Section, Self::Stimulus];

    /// The kind's lowercase noun, such as `item`.
    fn noun(self) -> &'static str {
        match self {
            ContentKind::Item => "item",
            ContentKind::Test => "test",
            ContentKind::Section => "section",
            ContentKind::Stimulus => "stimulus",
        }
    }

    /// The path of the API's collection of content objects of this kind,
    /// such as `/v1/items`.
    fn collection(self) -> &'static str {
        match self {
            ContentKind::Item => "/v1/items",
            ContentKind::Test => "/v1/tests",
            ContentKind::Section => "/v1/sections",
            ContentKind::Stimulus => "/v1/stimuli",
        }
    }

    /// The UUID of a new content object of this kind, as its identifier
    /// type generates it.
    fn generate(self) -> Uuid {
        match self {
            ContentKind::Item => ItemId::generate().uuid(),
            ContentKind::Test => TestId::generate().uuid(),
            ContentKind::Section => SectionId::generate().uuid(),
            ContentKind::Stimulus => StimulusId::generate().uuid(),
        }
    }

    /// The content object of this kind stored with `uuid`, as an event names
    /// it.
    fn resource(self, uuid: Uuid) -> Resource {
        match self {
            ContentKind::Item => Resource::Item(ItemId::from(uuid)),
            ContentKind::Test => Resource::Test(TestId::from(uuid)),
            ContentKind::Section => Resource::Section(SectionId::from(uuid)),
            ContentKind::Stimulus => Resource::Stimulus(StimulusId::from(uuid)),
        }
    }

    /// The prefix of the identifiers of content objects of this kind.
    fn prefix(self) -> &'static str {
        match self {
            ContentKind::Item => ItemId::PREFIX,
            ContentKind::Test => TestId::PREFIX,
            ContentKind::Section => SectionId::PREFIX,
            ContentKind::Stimulus => StimulusId::PREFIX,
        }
    }

    /// The written identifier of the content object of this kind stored
    /// with `uuid`.
    fn identifier(self, uuid: Uuid) -> String {
        provatia_api::written_identifier(self.prefix(), uuid)
    }

    /// The kind and the UUID of the content object that `written`, an
    /// identifier in the path of a request, names.
    ///
    /// # Errors
    ///
    /// Answers 404 to what is no identifier of a content object.
    fn of_identifier(written: &str) -> Result<(Self, Uuid), ApiError> {
        written
            .split_once('_')
            .and_then(|(prefix, rest)| {
                let kind = Self::ALL.into_iter().find(|kind| kind.prefix() == prefix)?;
                Some((kind, provatia_api::base32_decode(rest)?))
            })
            .ok_or_else(|| no_content_object(written))
    }
}

impl member::Enumeration for ContentKind {}

/// One content object in a list.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct ContentSummary {
    /// The identifier, with the prefix of its kind.
    id: String,
    /// The kind of content.
    kind: ContentKind,
    /// The QTI identifier of its latest version.
    #[schema(value_type = String)]
    qti_identifier: Identifier,
    /// The title of its latest version.
    title: String,
    /// The number of its latest version: its versions are numbered from 1
    /// to it.
    #[schema(minimum = 1)]
    version: i32,
    /// Each kind of interaction its latest version holds, in order of first
    /// use; present for an item. A kind is the name of its element, such as
    /// `qti-choice-interaction`, followed for a portable custom interaction
    /// by a colon and its `custom-interaction-type-identifier`, such as
    /// `qti-portable-custom-interaction:urn:example:graph`.
    #[schema(required = false, nullable = false)]
    #[serde(skip_serializing_if = "Option::is_none")]
    interactions: Option<Vec<String>>,
    /// The maximum its latest version declares for its outcome variable
    /// `SCORE`; present for an item that declares one.
    #[schema(nullable = false)]
    #[serde(skip_serializing_if = "Option::is_none")]
    maximum_score: Option<f64>,
    /// The topic of an item that has one.
    #[schema(nullable = false)]
    #[serde(skip_serializing_if = "Option::is_none")]
    topic: Option<String>,
    /// When it was created.
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
}

/// The order of a list of content.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
enum ContentOrder {
    /// The object created first leads.
    #[default]
    OldestFirst,
    /// The object created last leads.
    NewestFirst,
}

impl member::Enumeration for ContentOrder {}

/// The most identifiers a list is limited to at once, as many as the objects
/// of a page.
const MAX_IDS: usize = 100;

/// The content objects a list is limited to, as the query gives them.
#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct ContentFilter {
    /// Only the content objects of these identifiers, up to 100 separated by
    /// commas; one of an object the tenant does not have finds nothing.
    #[param(nullable = false)]
    ids: Option<String>,
    /// Only content objects of this kind.
    #[param(value_type = Option<ContentKind>, nullable = false)]
    kind: Option<String>,
    /// Only the content object with this QTI identifier, of each kind.
    #[param(nullable = false)]
    qti_identifier: Option<String>,
    /// Only content objects whose latest version's title contains this
    /// text, compared without regard to case.
    #[param(nullable = false)]
    title: Option<String>,
    /// Only items whose latest version holds an interaction of at least one
    /// of these kinds, up to 30 separated by commas, each as the list gives
    /// it, such as `qti-choice-interaction,qti-order-interaction`.
    #[param(nullable = false)]
    interactions: Option<String>,
    /// Only items whose latest version holds an interaction of none of these
    /// kinds, given as those of `interactions` are.
    #[param(nullable = false)]
    interactions_except: Option<String>,
    /// Only items of this topic, compared without regard to case or to
    /// white space around it.
    #[param(nullable = false)]
    topic: Option<String>,
    /// Which content object leads; the one created first when omitted.
    #[param(value_type = Option<ContentOrder>, inline, nullable = false)]
    order: Option<String>,
}

impl ContentFilter {
    /// The filter, or each invalid parameter.
    fn check(self) -> Result<CheckedFilter, Vec<InvalidField>> {
        let ids = self
            .ids
            .map(|ids| read_ids(&ids).map_err(|detail| InvalidField::new("ids", detail)));
        let kind = self.kind.map(|kind| {
            member::enumerated::<ContentKind>(&Value::from(kind))
                .map_err(|detail| InvalidField::new("kind", detail))
        });
        let qti_identifier = self.qti_identifier.map(|identifier| {
            Identifier::try_from(identifier)
                .map_err(|error| InvalidField::new("qti_identifier", error.to_string()))
        });
        let interactions = self.interactions.map(|names| {
            interactions::read(&names).map_err(|detail| InvalidField::new("interactions", detail))
        });
        let interactions_except = self.interactions_except.map(|names| {
            interactions::read(&names)
                .map_err(|detail| InvalidField::new("interactions_except", detail))
        });
        let order = self.order.map(|order| {
            member::enumerated::<ContentOrder>(&Value::from(order))
                .map_err(|detail| InvalidField::new("order", detail))
        });
        match (
            ids.transpose(),
            kind.transpose(),
            qti_identifier.transpose(),
            interactions.transpose(),
            interactions_except.transpose(),
            order.transpose(),
        ) {
            (
                Ok(ids),
                Ok(kind),
                Ok(qti_identifier),
                Ok(interactions),
                Ok(interactions_except),
                Ok(order),
            ) => Ok(CheckedFilter {
                ids,
                kind,
                qti_identifier,
                title: self.title,
                interactions,
                interactions_except,
                topic_key: self.topic.as_deref().map(topics::key),
                order: order.unwrap_or_default(),
            }),
            (ids, kind, qti_identifier, interactions, interactions_except, order) => Err([
                ids.err(),
                kind.err(),
                qti_identifier.err(),
                interactions.err(),
                interactions_except.err(),
                order.err(),
            ]
            .into_iter()
            .flatten()
            .collect()),
        }
    }
}

/// The content objects that the query parameter `given` names, separated by
/// commas.
///
/// # Errors
///
/// Refuses what is no identifier of a content object, and more than
/// [`MAX_IDS`].
fn read_ids(given: &str) -> Result<Vec<Uuid>, String> {
    let named = |written: &str| Some(ContentKind::of_identifier(written).ok()?.1);
    let ids = separated(given, named, "identifiers of content objects")?;
    if ids.len() > MAX_IDS {
        return Err(format!("names more than {MAX_IDS} content objects"));
    }
    Ok(ids)
}

/// `text` in Unicode Normalization Form C, in which each path of a root is
/// stored: a browser resolves a reference between two files as it is
/// spelled, and a topic is compared by it.
pub(crate) fn nfc(text: &str) -> String {
    text.nfc().collect()
}

/// The query of the list whose page holds the objects whose identifiers are
/// `$after` the cursor's, in the order `$order` of their identifiers, in
/// which they were created.
macro_rules! select_page {
    ($after:literal, $order:literal) => {
        select_latest!(
            any,
            "($1::uuid IS NULL OR o.content_id ",
            $after,
            " $1)
               AND ($3::text IS NULL OR o.kind = $3)
               AND ($4::text IS NULL OR o.qti_identifier = $4)
               AND ($5::text IS NULL OR strpos(lower(normalize(o.title)), lower(normalize($5))) > 0)
               AND ($6::text[] IS NULL OR o.interactions && $6)
               AND ($7::text IS NULL OR o.topic_id = (SELECT t.topic_id FROM topics t WHERE t.key = $7))
               AND ($8::text[] IS NULL OR NOT (o.interactions <@ $8))
               AND ($9::uuid[] IS NULL OR o.content_id = ANY($9))
             ORDER BY o.content_id ",
            $order,
            " LIMIT $2"
        )
    };
}

#[utoipa::path(
    get,
    path = "/content",
    operation_id = "list_content",
    tag = "content",
    summary = "List content objects",
    description = "The tenant's items, tests, sections, and stimuli, in the order asked for, a page at a \
                   time, limited to those every filter given matches.",
    params(PageQuery, ContentFilter),
    responses(
        (status = 200, description = "A page of the tenant's content objects", body = Page<ContentSummary>),
        (status = 400, description = "The query cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The limit, cursor, identifiers, kind, QTI identifier, interactions, or order is invalid: `invalid_request`", body = Problem, content_type = "application/problem+json"),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["content:read"])),
)]
pub(crate) async fn list(
    credential: Credential,
    page: Result<Query<PageQuery>, QueryRejection>,
    filter: Result<Query<ContentFilter>, QueryRejection>,
) -> Result<Json<Page<ContentSummary>>, ApiError> {
    credential.require(Scope::ContentRead)?;
    let (page, filter) = page?.0.validate_with(filter?.0.check())?;
    let mut transaction = tenant_transaction(&credential.database, credential.tenant).await?;
    let query = match filter.order {
        ContentOrder::OldestFirst => select_page!(">", "ASC"),
        ContentOrder::NewestFirst => select_page!("<", "DESC"),
    };
    let rows: Vec<ListedContent> = pagination::planned_for_filters(sqlx::query_as(query))
        .bind(page.after())
        .bind(page.rows_to_fetch())
        .bind(filter.kind)
        .bind(filter.qti_identifier.as_ref().map(Identifier::as_str))
        .bind(filter.title.as_deref())
        .bind(filter.interactions)
        .bind(filter.topic_key)
        .bind(filter.interactions_except)
        .bind(filter.ids)
        .fetch_all(&mut *transaction)
        .await?;
    transaction.commit().await?;
    let Page { data, next_cursor } = page.page(rows, |row| row.id.as_u128());
    let data = data
        .into_iter()
        .map(|row| ContentSummary {
            id: row.kind.identifier(row.id),
            kind: row.kind,
            qti_identifier: row.qti_identifier,
            title: row.title,
            version: row.version,
            interactions: row.interactions,
            maximum_score: row.maximum_score,
            topic: row.topic,
            created_at: row.created_at,
        })
        .collect();
    Ok(Json(Page { data, next_cursor }))
}

/// The filters of a list, checked.
#[derive(Debug)]
struct CheckedFilter {
    ids: Option<Vec<Uuid>>,
    kind: Option<ContentKind>,
    qti_identifier: Option<Identifier>,
    title: Option<String>,
    interactions: Option<Vec<String>>,
    interactions_except: Option<Vec<String>>,
    topic_key: Option<String>,
    order: ContentOrder,
}

/// A content object as the list reads it.
#[derive(sqlx::FromRow)]
struct ListedContent {
    id: Uuid,
    kind: ContentKind,
    #[sqlx(try_from = "String")]
    qti_identifier: Identifier,
    title: String,
    version: i32,
    interactions: Option<Vec<String>>,
    maximum_score: Option<f64>,
    topic: Option<String>,
    created_at: OffsetDateTime,
}

/// The problem of `written`, which names no content object of the tenant.
fn no_content_object(written: &str) -> ApiError {
    ApiError::not_found(format!("no content object has the identifier {written}"))
}

/// A root and a path within it.
#[derive(Debug, Clone, sqlx::FromRow)]
pub(crate) struct Location {
    #[sqlx(rename = "root_id", try_from = "Uuid")]
    pub(crate) root: RootId,
    pub(crate) path: String,
}
