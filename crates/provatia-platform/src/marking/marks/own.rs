//! The marks that a marker gave and may still change: their list, and the
//! change of one, by another in its place (design decision "What was decided on
//! a mark fixes it").

use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use provatia_api::{EntityTag, IfMatch, Members, Page, PageQuery, Tagged};
use provatia_kernel_client::{Client, QtiValue};
use serde::Serialize;
use serde_json::{Map, Value};
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::endpoints::{MarkView, RecordMark};
use super::{GivenMark, Mark};
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, authorized, change};
use crate::api::kernel;
use crate::api::path_id::PathId;
use crate::api::problem::{ApiError, Code, KernelProblems, NOT_CHOSEN};
use crate::cohort_scoring::standing_scale;
use crate::database::{organization_transaction, read_time};
use crate::examinations::endpoints::found;
use crate::examinations::{self, entries};
use crate::id::{ExaminationId, MarkId, ResponseToMarkId};
use crate::marking::outcome_values::{checked_values, described_item, numbers, ranges_of};
use crate::marking::{self, ResponseState, markers, settlements};
use crate::records::AuditRecord;
use crate::results;
use crate::state::ApiState;

/// A mark that the marker gave and may still change, with the response it
/// marks.
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = GivenMark)]
pub(crate) struct GivenMarkView {
    /// The response.
    response: ResponseToMarkId,
    /// The key of its item in the examination's test.
    item: String,
    /// The item's number in the test, unless each attempt may be given its
    /// items in an order of its own.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false, minimum = 1)]
    number: Option<u32>,
    /// The item's title.
    title: String,
    /// The value of each outcome, by its identifier.
    #[schema(value_type = BTreeMap<String, f64>)]
    values: Map<String, Value>,
    /// When the marker gave it.
    #[serde(with = "time::serde::rfc3339")]
    marked_at: OffsetDateTime,
}

impl From<GivenMark> for GivenMarkView {
    fn from(given: GivenMark) -> Self {
        Self {
            response: given.response,
            item: given.item,
            number: given.number,
            title: given.title,
            values: numbers(&given.values),
            marked_at: given.marked_at,
        }
    }
}

#[utoipa::path(
    get,
    path = "/examinations/{examination}/own-marks",
    operation_id = "list_own_marks",
    tag = "marking",
    summary = "List the marks the marker may change",
    description = "Each mark that the marker who asks gave in the examination and may still change, the last given \
                   first, a page at a time, with the response it marks and nothing of its candidate.",
    params(("examination" = ExaminationId, Path, description = "The examination"), PageQuery),
    responses(
        (status = 200, description = "A page of the marker's marks", body = Page<GivenMarkView>),
        (status = 403, description = NOT_CHOSEN),
    ),
    security(("staff_session" = ["marks:write"]), ("platform_credential" = ["marks:write"])),
)]
pub(crate) async fn list(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    PathId(examination): PathId<ExaminationId>,
    page: Result<Query<PageQuery>, QueryRejection>,
) -> Result<Json<Page<GivenMarkView>>, ApiError> {
    let page = page?.0.validate()?;
    let (mut transaction, _) = authorized(
        state.pool(),
        authenticated.organization(),
        authenticated.actor(),
        Scope::MarksWrite,
    )
    .await?;
    let examination = found(&mut transaction, examination).await?.id;
    let marker = authenticated.staff_actor();
    markers::refuse_unchosen(&mut transaction, examination, marker).await?;
    let (before, limit) = (page.after(), page.rows_to_fetch());
    let given =
        super::list_changeable(&mut transaction, marker, examination, before, limit).await?;
    transaction.commit().await?;
    let given = page.page(given, |mark| mark.id.uuid().as_u128());
    Ok(Json(Page {
        data: given.data.into_iter().map(GivenMarkView::from).collect(),
        next_cursor: given.next_cursor,
    }))
}

/// The entity tag of what a change of the marker's own mark is made on: that
/// `mark`, which stays as it was given, or none.
pub(crate) fn entity_tag(mark: Option<&Mark>) -> EntityTag {
    EntityTag::of_value(&mark.map(|mark| mark.id.to_string()))
}

#[utoipa::path(
    put,
    path = "/responses/{response}/own-mark",
    operation_id = "change_own_mark",
    tag = "marking",
    summary = "Change a mark the marker gave",
    description = "Puts another mark in the place of the one that the marker gave the response, which stays on \
                   record and counts no more. The scores that the marks then give reach the kernel as those of a new \
                   mark do; where they give none any more, the response awaits another marker, and its result is not \
                   final. It is made on the mark as it was read, by the entity tag of the response. The answer does \
                   not say where the response stands, since the marker would learn how another marked.",
    params(("response" = ResponseToMarkId, Path, description = "The response, marked by the marker"), IfMatch),
    request_body(content = RecordMark, content_type = "application/json"),
    responses(
        (status = 200, description = "The mark that counts now", body = MarkView, headers(
            ("ETag" = String, description = "The entity tag of what the next change is made on"),
        )),
        (status = 403, description = NOT_CHOSEN),
        (status = 404, description = "No response has the identifier that a mark of the marker counts for, as none does that was given in other ranges than the version of the item has that scores the response, or it names another type: `not_found`"),
        (status = 409, description = "The mark stood as it was recorded, or its result is released, a score of the response is corrected, or a third marker has taken it for adjudication: `mark_stands`; or the kernel does not hold its scores yet: `response_not_settled`"),
        (status = 422, description = "A value is missing, not of its outcome's type, outside its range, or of no outcome to mark, or the comment is invalid: `invalid_request`"),
        KernelProblems,
    ),
    security(("staff_session" = ["marks:write"]), ("platform_credential" = ["marks:write"])),
)]
pub(crate) async fn put(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    if_match: IfMatch,
    named: Result<PathId<ResponseToMarkId>, ApiError>,
    members: Members<ApiError>,
) -> Result<Tagged<MarkView>, ApiError> {
    let PathId(response) = named?;
    let request = RecordMark::read(members)?;
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let client = kernel::authorized(&state, organization, actor, Scope::MarksWrite).await?;
    let mark = replace(
        &state,
        &client,
        &authenticated,
        &if_match,
        (response, request),
    )
    .await?;
    settlements::send_at_once(&state, organization, response).await;
    Ok(Tagged::new(entity_tag(Some(&mark)), mark.into()))
}

/// The refusal of a change of a mark for `response` that the marker has not
/// given it, or that counts no more.
fn unmarked(response: ResponseToMarkId) -> ApiError {
    ApiError::not_found(format!("no mark of the marker counts for {response}"))
}

/// Puts what `request` gives `response` in the place of the marker's own mark,
/// where that is as `if_match` names it, and returns the mark that counts now.
async fn replace(
    state: &ApiState,
    client: &Client,
    authenticated: &Authenticated,
    if_match: &IfMatch,
    (response, request): (ResponseToMarkId, RecordMark),
) -> Result<Mark, ApiError> {
    let organization = authenticated.organization();
    let marker = authenticated.staff_actor();
    let mut transaction = organization_transaction(state.pool(), organization).await?;
    let held = marking::load(&mut transaction, response).await?;
    let own = super::load_own(&mut transaction, response, marker).await?;
    transaction.commit().await?;
    let (held, own) = held.zip(own).ok_or_else(|| unmarked(response))?;
    let (_, described) = described_item(state, client, organization, &held).await?;
    let ranges = ranges_of(&described, &held.outcomes);
    if own.mark.ranges != ranges {
        return Err(unmarked(response));
    }
    let values = checked_values(&held, (&described, &ranges), &request.values)?;
    change(
        &state.database,
        organization,
        authenticated.actor(),
        Access::Scope(Scope::MarksWrite),
        async |transaction| {
            // Before the response, so that a release, a candidate's choice, and
            // the computation of cohort scores come before the change or after
            // it.
            let examination = examinations::lock(&mut *transaction, held.examination)
                .await?
                .ok_or_else(|| unmarked(response))?;
            markers::refuse_unchosen(&mut *transaction, examination.id, marker).await?;
            entries::lock_each(&mut *transaction, &[held.entry]).await?;
            let locked = marking::lock(&mut *transaction, response).await?;
            let own = super::load_own(&mut *transaction, response, marker).await?;
            let (locked, own) = locked.zip(own).ok_or_else(|| unmarked(response))?;
            let has = |outcome: &String| own.mark.values.get(outcome).and_then(QtiValue::number);
            let gives_the_same =
                (values.iter()).all(|(outcome, value)| has(outcome) == value.number());
            let is_carried_out = gives_the_same && own.mark.comment == request.comment;
            if_match.check_put(&entity_tag(Some(&own.mark)), is_carried_out)?;
            if is_carried_out {
                return Ok(Changed::unchanged(own.mark));
            }
            if own.stands {
                return Err(ApiError::new(
                    Code::MarkStands,
                    format!("the mark for {response} stands, and only a correction changes it"),
                ));
            }
            if locked.state == ResponseState::Settling {
                return Err(ApiError::new(
                    Code::ResponseNotSettled,
                    format!("the scores of {response} wait for the kernel"),
                ));
            }
            let mark = Mark {
                id: MarkId::generate(),
                values,
                comment: request.comment,
                marked_at: read_time(&mut *transaction).await?,
                ..own.mark
            };
            super::update_replaced(&mut *transaction, &mark).await?;
            super::insert(&mut *transaction, organization, &mark).await?;
            let record = AuditRecord::new("mark.change", &response);
            if gives_the_same {
                return Ok(Changed::recorded(mark, record));
            }
            let marks = super::list_counted(&mut *transaction, &[response]).await?;
            let state = settlements::state_by(examination.settings.marking, &marks);
            let mut events = Vec::new();
            // Written again, the state it has would end the reservation of
            // another marker.
            if state != locked.state {
                marking::update_state(&mut *transaction, response, state).await?;
                events.extend(held.sent_to_adjudication(state));
            }
            if locked.state == ResponseState::Settled {
                if !examination.settings.cohort_scores.is_empty() {
                    let changed = [(examination.id, held.entry)];
                    standing_scale::make_due_of(&mut *transaction, &changed).await?;
                }
                results::propagate(transaction, &[(examination.id, held.entry)]).await?;
            }
            Ok(Changed::new(mark, record, events))
        },
    )
    .await
}
