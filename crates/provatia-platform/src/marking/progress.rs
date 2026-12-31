//! What there is to mark for the marker who asks: the examinations that have
//! responses they can mark, and, for one of them, each item's responses, each
//! counted by where it stands for them (`specs/platform/marking`
//! "Examinations to mark" and "Marking progress"). A marker reads neither an
//! examination's entries nor its window.

use std::collections::BTreeMap;

use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use provatia_api::{Page, PageQuery};
use serde::Serialize;
use utoipa::ToSchema;

use super::marks::{self, own::LastMarkView};
use super::{CountedResponses, ResponseState, markers};
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::authorized;
use crate::api::path_id::PathId;
use crate::api::problem::{ApiError, NOT_CHOSEN};
use crate::examinations::endpoints::found;
use crate::examinations::{self, ExaminationQuery};
use crate::id::ExaminationId;
use crate::state::ApiState;

/// Responses to mark, each counted once, by where it stands for the one who
/// asks. Neither marker of two marks is told whether an adjudicator decides
/// between them, since they would learn how the other marked.
#[derive(Debug, Default, Serialize, ToSchema)]
struct ResponseCounts {
    /// Those no marker has marked.
    #[schema(minimum = 0)]
    awaiting_first_mark: i64,
    /// Those one of two markers has marked, another than the one who asks.
    #[schema(minimum = 0)]
    awaiting_second_mark: i64,
    /// Those whose two marks, neither of the one who asks, await an
    /// adjudicator.
    #[schema(minimum = 0)]
    awaiting_adjudication: i64,
    /// Those the one who asks has marked, which await the mark of another.
    #[schema(minimum = 0)]
    awaiting_others: i64,
    /// Those that no one is to mark any more, as far as the one who asks is
    /// told: one of two marks of theirs is among them even where an
    /// adjudicator is to decide.
    #[schema(minimum = 0)]
    marked: i64,
}

impl ResponseCounts {
    /// Adds the responses `counted` counts.
    const fn add(&mut self, counted: &CountedResponses) {
        let count = match (counted.state, counted.awaits_another) {
            (ResponseState::AwaitingFirst, _) => &mut self.awaiting_first_mark,
            (ResponseState::AwaitingSecond, false) => &mut self.awaiting_second_mark,
            (ResponseState::AwaitingSecond, true) => &mut self.awaiting_others,
            (ResponseState::AwaitingAdjudication, false) => &mut self.awaiting_adjudication,
            (ResponseState::AwaitingAdjudication, true)
            | (ResponseState::Settling | ResponseState::Settled, _) => &mut self.marked,
        };
        *count += counted.count;
    }
}

/// An examination that has a response the one who asks can mark.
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
struct ItemToMark {
    /// The item's key in the examination's test, such as `ESSAY`, by which
    /// its next response is taken.
    item: String,
    /// The number of its first question in the examination's test, as its
    /// candidates read it. Absent where the test may give each attempt other
    /// items or another order, or holds sections in documents of their own,
    /// and for an item that stands for no question.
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
    /// The last mark that the one who asks gave in the examination and may
    /// still change, if there is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    last_mark: Option<LastMarkView>,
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
    description = "Each examination that has a response the marker who asks can mark or adjudicate, oldest first, a \
                   page at a time, with its title and every response of it counted by where it stands for them, and \
                   nothing of its entries or its window.",
    params(PageQuery),
    responses(
        (status = 200, description = "A page of the examinations to mark", body = Page<ExaminationToMark>),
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
    let marker = authenticated.staff_actor();
    let to_mark = super::list_examinations_to_mark(&mut transaction, marker, page).await?;
    let to_mark = page.page(to_mark, |examination| examination.uuid().as_u128());
    let counted = super::list_counts(&mut transaction, marker, &to_mark.data).await?;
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
        .map(|examination| (examination.id, examination.settings.title))
        .collect();
    Ok(Json(Page {
        data: to_mark
            .data
            .into_iter()
            .filter_map(|id| {
                Some(ExaminationToMark {
                    responses: responses.remove(&id.uuid())?,
                    title: titles.remove(&id)?.into(),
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
                   responses counted by where they stand for the marker who asks, and the last mark that they \
                   gave and may still change.",
    params(("examination" = ExaminationId, Path, description = "The examination")),
    responses(
        (status = 200, description = "The progress of the examination's marking", body = MarkingProgress),
        (status = 403, description = NOT_CHOSEN),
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
    let examination = found(&mut transaction, examination).await?;
    let marker = authenticated.staff_actor();
    markers::refuse_unchosen(&mut transaction, examination.id, marker).await?;
    let counted = super::list_counts(&mut transaction, marker, &[examination.id]).await?;
    let last = marks::load_last(&mut transaction, marker, examination.id, None).await?;
    transaction.commit().await?;
    Ok(Json(MarkingProgress {
        last_mark: last.map(LastMarkView::from),
        title: examination.settings.title.into(),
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
