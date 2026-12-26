//! The list of a tenant's content: which objects it holds, by what their
//! latest versions declare and hold.

use axum::Json;
use axum::extract::Query;
use axum::extract::rejection::QueryRejection;
use provatia_api::{InvalidField, Page, PageQuery, member};
use provatia_qti::Identifier;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::types::Json as Jsonb;
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use super::description::ExternalScored;
use super::item_summary::AnswerScores;
use super::{interactions, topics};
use crate::api::pagination::{self, ListOrder};
use crate::api::problem::{ApiCredentialProblems, ApiError, Problem};
use crate::api::separated::separated;
use crate::database::tenant_transaction;
use crate::id::{ContentId, ContentKind};
use crate::tenancy::authentication::Credential;
use crate::tenancy::scope::Scope;

/// One content object in a list.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct ContentSummary {
    /// Its identifier.
    id: ContentId,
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
    /// What one answer to its latest version gives its `SCORE`, such as an
    /// option chosen or a gap filled: one range, or several, each once, where
    /// parts of the item score otherwise, and none where its document does
    /// not show it; present for an item.
    #[schema(required = false, nullable = false, value_type = Vec<AnswerScores>)]
    #[serde(skip_serializing_if = "Option::is_none")]
    answer_scores: Option<Jsonb<Vec<AnswerScores>>>,
    /// Who, other than processing, scores an outcome of its latest version or
    /// of an item that version pins, each once, and nobody where processing
    /// scores them all; present for a test.
    #[schema(required = false, nullable = false, value_type = Vec<ExternalScored>)]
    #[serde(skip_serializing_if = "Option::is_none")]
    external_scored: Option<Vec<String>>,
    /// The topic of an item that has one.
    #[schema(nullable = false)]
    #[serde(skip_serializing_if = "Option::is_none")]
    topic: Option<String>,
    /// When it was created.
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
}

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
    /// Only items whose latest version holds an interaction of another kind
    /// than these, given as those of `interactions` are.
    #[param(nullable = false)]
    interactions_except: Option<String>,
    /// Only items of this topic, compared without regard to case or to
    /// white space around it.
    #[param(nullable = false)]
    topic: Option<String>,
    /// Which content object leads; the one created first when omitted.
    #[param(value_type = Option<ListOrder>, inline, nullable = false)]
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
            member::enumerated::<ListOrder>(&Value::from(order))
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
    let named = |written: &str| Some(written.parse::<ContentId>().ok()?.uuid);
    let ids = separated(given, named, "identifiers of content objects")?;
    if ids.len() > MAX_IDS {
        return Err(format!("names more than {MAX_IDS} content objects"));
    }
    Ok(ids)
}

/// The query of the list whose page holds the objects whose identifiers are
/// `$after` the cursor's, in the order `$order` of their identifiers, in
/// which they were created. `pg_c_utf8` knows the case of every letter,
/// where the database's own locale may know that of ASCII alone.
macro_rules! select_page {
    ($after:literal, $order:literal) => {
        select_objects!(
            "",
            "WHERE ($1::uuid IS NULL OR o.content_id ",
            $after,
            " $1)
               AND ($3::text IS NULL OR o.kind = $3)
               AND ($4::text IS NULL OR o.qti_identifier = $4)
               AND ($5::text IS NULL OR strpos(lower(normalize(o.title) COLLATE pg_c_utf8),
                                               lower(normalize($5) COLLATE pg_c_utf8)) > 0)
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
        ListOrder::OldestFirst => select_page!(">", "ASC"),
        ListOrder::NewestFirst => select_page!("<", "DESC"),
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
            id: ContentId {
                kind: row.kind,
                uuid: row.id,
            },
            kind: row.kind,
            qti_identifier: row.qti_identifier,
            title: row.title,
            version: row.version,
            interactions: row.interactions,
            maximum_score: row.maximum_score,
            answer_scores: row.answer_scores,
            external_scored: row.external_scored,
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
    order: ListOrder,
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
    answer_scores: Option<Jsonb<Vec<AnswerScores>>>,
    external_scored: Option<Vec<String>>,
    topic: Option<String>,
    created_at: OffsetDateTime,
}
