//! What there is to mark: the examinations that have responses to mark,
//! and, for one of them, each item's responses, each counted by where it
//! stands (`specs/platform/marking` "Examinations to mark" and "Marking
//! progress"). A marker reads neither an examination's entries nor its
//! window.

use std::collections::BTreeMap;

use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use provatia_api::{Page, PageQuery};
use serde::Serialize;
use utoipa::ToSchema;

use super::{CountedResponses, ResponseState};
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::authorized;
use crate::api::path_id::PathId;
use crate::api::problem::{ApiError, MarksWriteProblems, Problem, ServiceProblems};
use crate::examinations::endpoints::found;
use crate::examinations::{self, ExaminationQuery};
use crate::id::ExaminationId;
use crate::state::ApiState;

/// Responses to mark, counted by where they stand.
#[derive(Debug, Default, Serialize, ToSchema)]
pub(crate) struct ResponseCounts {
    /// Those no marker has marked.
    #[schema(minimum = 0)]
    awaiting_first_mark: i64,
    /// Those one of two markers has marked.
    #[schema(minimum = 0)]
    awaiting_second_mark: i64,
    /// Those whose two marks await an adjudicator.
    #[schema(minimum = 0)]
    awaiting_adjudication: i64,
    /// Those whose scores are final.
    #[schema(minimum = 0)]
    settled: i64,
}

impl ResponseCounts {
    /// Adds the responses `counted` counts.
    const fn add(&mut self, counted: &CountedResponses) {
        let count = match counted.state {
            ResponseState::AwaitingFirst => &mut self.awaiting_first_mark,
            ResponseState::AwaitingSecond => &mut self.awaiting_second_mark,
            ResponseState::AwaitingAdjudication => &mut self.awaiting_adjudication,
            ResponseState::Settled => &mut self.settled,
        };
        *count += counted.count;
    }
}

/// An examination that has a response awaiting a mark.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct ExaminationToMark {
    /// Its identifier.
    id: ExaminationId,
    /// Its title.
    title: String,
    /// Its responses to mark.
    responses: ResponseCounts,
}

/// An item of an examination that has responses to mark.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct ItemToMark {
    /// The item's key in the examination's test, such as `ESSAY`, by which
    /// its next response is taken.
    item: String,
    /// The item's number in the examination's test, unless each attempt may
    /// be given its items in an order of its own.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false, minimum = 1)]
    number: Option<u32>,
    /// The item's title.
    title: String,
    /// Its responses to mark.
    responses: ResponseCounts,
}

/// The progress of an examination's marking.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct MarkingProgress {
    /// The examination's title.
    title: String,
    /// Each item that has responses to mark, in order of number, or of key.
    items: Vec<ItemToMark>,
}

/// The responses `counted` counts, by the `key` of each, in its order.
fn grouped<K: Ord>(
    counted: &[CountedResponses],
    key: impl Fn(&CountedResponses) -> K,
) -> BTreeMap<K, ResponseCounts> {
    let mut groups: BTreeMap<K, ResponseCounts> = BTreeMap::new();
    for counted in counted {
        groups.entry(key(counted)).or_default().add(counted);
    }
    groups
}

#[utoipa::path(
    get,
    path = "/examinations-to-mark",
    operation_id = "list_examinations_to_mark",
    tag = "marking",
    summary = "List the examinations to mark",
    description = "Each examination that has a response awaiting a mark, oldest first, a page at a time, with its \
                   title and every response of it counted by where it stands, and nothing of its entries or its \
                   window.",
    params(PageQuery),
    responses(
        (status = 200, description = "A page of the examinations to mark", body = Page<ExaminationToMark>),
        (status = 400, description = "The query cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        MarksWriteProblems,
        (status = 422, description = "The limit or the cursor is invalid: `invalid_request`", body = Problem, content_type = "application/problem+json"),
        ServiceProblems,
    ),
    security(("staff_session" = ["marks:write"]), ("platform_credential" = ["marks:write"])),
)]
pub(crate) async fn examinations_to_mark(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    page: Result<Query<PageQuery>, QueryRejection>,
) -> Result<Json<Page<ExaminationToMark>>, ApiError> {
    let page = page?.0.validate()?;
    let organization = authenticated.organization();
    let (mut transaction, _) = authorized(
        state.pool(),
        organization,
        authenticated.actor(),
        Scope::MarksWrite,
    )
    .await?;
    let to_mark = super::list_examinations_to_mark(&mut transaction, Some(page)).await?;
    let to_mark = page.page(to_mark, |examination| examination.uuid().as_u128());
    let counted = super::list_counts(&mut transaction, &to_mark.data).await?;
    let examinations = examinations::list(
        &mut transaction,
        &ExaminationQuery {
            examinations: Some(&to_mark.data),
            ..ExaminationQuery::default()
        },
    )
    .await?;
    transaction.commit().await?;
    let mut responses = grouped(&counted, |counted| counted.examination.uuid());
    let mut titles: BTreeMap<_, _> = examinations
        .into_iter()
        .map(|examination| (examination.id, examination.title))
        .collect();
    Ok(Json(Page {
        data: to_mark
            .data
            .into_iter()
            .filter_map(|id| {
                Some(ExaminationToMark {
                    responses: responses.remove(&id.uuid())?,
                    title: titles.remove(&id)?,
                    id,
                })
            })
            .collect(),
        next_cursor: to_mark.next_cursor,
    }))
}

#[utoipa::path(
    get,
    path = "/examinations/{examination}/marking-progress",
    operation_id = "read_marking_progress",
    tag = "marking",
    summary = "Read the progress of an examination's marking",
    description = "Each item of the examination that has responses to mark, by its key in the test, with its \
                   number there, when the order of the test is the same for everyone, its title, and its \
                   responses counted by where they stand.",
    params(("examination" = ExaminationId, Path, description = "The examination")),
    responses(
        (status = 200, description = "The progress of the examination's marking", body = MarkingProgress),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        MarksWriteProblems,
        (status = 404, description = "No examination of the organisation has the identifier, or it names another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        ServiceProblems,
    ),
    security(("staff_session" = ["marks:write"]), ("platform_credential" = ["marks:write"])),
)]
pub(crate) async fn marking_progress(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    PathId(examination): PathId<ExaminationId>,
) -> Result<Json<MarkingProgress>, ApiError> {
    let organization = authenticated.organization();
    let (mut transaction, _) = authorized(
        state.pool(),
        organization,
        authenticated.actor(),
        Scope::MarksWrite,
    )
    .await?;
    let title = found(&mut transaction, examination).await?.title;
    let counted = super::list_counts(&mut transaction, &[examination]).await?;
    transaction.commit().await?;
    Ok(Json(MarkingProgress {
        title,
        items: grouped(&counted, |counted| {
            (counted.number, counted.key.clone(), counted.title.clone())
        })
        .into_iter()
        .map(|((number, item, title), responses)| ItemToMark {
            item,
            number,
            title,
            responses,
        })
        .collect(),
    }))
}
