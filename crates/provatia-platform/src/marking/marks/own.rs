//! The mark that a marker gave a response and may still change, by another in
//! its place (design decision "What was decided on a mark fixes it").

use axum::extract::State;
use provatia_api::{EntityTag, IfMatch, Members, Tagged};
use provatia_kernel_client::{Client, QtiValue};
use serde::Serialize;
use serde_json::{Map, Value};
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::endpoints::RecordMark;
use super::{LastMark, Mark};
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, change};
use crate::api::kernel;
use crate::api::path_id::PathId;
use crate::api::problem::{ApiError, Code, KernelProblems, NOT_CHOSEN};
use crate::cohort_scoring;
use crate::database::{organization_transaction, read_time};
use crate::examinations::{self, entries};
use crate::id::{MarkId, ResponseToMarkId};
use crate::marking::outcome_values::{checked_values, described_item, numbers};
use crate::marking::{self, ResponseState, markers, settlements};
use crate::records::AuditRecord;
use crate::results::ranks;
use crate::state::ApiState;

/// A mark, as its own marker is shown it.
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = OwnMark)]
pub(crate) struct OwnMarkView {
    /// Its identifier.
    id: MarkId,
    /// The response it marks.
    response: ResponseToMarkId,
    /// The value of each outcome, by its identifier.
    #[schema(value_type = BTreeMap<String, f64>)]
    values: Map<String, Value>,
    /// What the marker noted, if anything.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    comment: Option<String>,
    /// When they gave it.
    #[serde(with = "time::serde::rfc3339")]
    marked_at: OffsetDateTime,
}

impl From<Mark> for OwnMarkView {
    fn from(mark: Mark) -> Self {
        Self {
            id: mark.id,
            response: mark.response,
            values: numbers(&mark.values),
            comment: mark.comment,
            marked_at: mark.marked_at,
        }
    }
}

/// The last mark that the marker gave in the examination and may still change,
/// with the response it marks.
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = LastMark)]
pub(crate) struct LastMarkView {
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
}

impl From<LastMark> for LastMarkView {
    fn from(last: LastMark) -> Self {
        Self {
            response: last.response,
            item: last.item,
            number: last.number,
            title: last.title,
            values: numbers(&last.values),
        }
    }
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
        (status = 200, description = "The mark that counts now", body = OwnMarkView, headers(
            ("ETag" = String, description = "The entity tag of what the next change is made on"),
        )),
        (status = 403, description = NOT_CHOSEN),
        (status = 404, description = "No response has the identifier that a mark of the marker counts for, or it names another type: `not_found`"),
        (status = 409, description = "The candidate has the result, a score of the response is corrected, or a third marker has decided on its marks: `mark_stands`; or the kernel does not hold its scores yet: `response_not_settled`"),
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
) -> Result<Tagged<OwnMarkView>, ApiError> {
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
    let (held, _) = held.zip(own).ok_or_else(|| unmarked(response))?;
    let (_, described) = described_item(state, client, organization, &held).await?;
    let values = checked_values(&held, &described, &request.values)?;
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
            let is_carried_out = own.mark.comment == request.comment
                && (values.iter()).all(|(outcome, value)| has(outcome) == value.number());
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
            let marked_at = read_time(&mut *transaction).await?;
            super::update_replaced(&mut *transaction, own.mark.id, marked_at).await?;
            let mark = Mark {
                id: MarkId::generate(),
                values,
                comment: request.comment,
                marked_at,
                ..own.mark
            };
            super::insert(&mut *transaction, organization, &mark).await?;
            let marks = super::list_counted(&mut *transaction, response).await?;
            let state = settlements::state_by(examination.settings.marking, &marks, &described);
            let mut events = Vec::new();
            // Written again, the state it has would end the reservation of
            // another marker.
            if state != locked.state {
                marking::update_state(&mut *transaction, response, state).await?;
                events.extend(held.sent_to_adjudication(state));
            }
            if locked.state == ResponseState::Settled {
                if !examination.settings.cohort_scores.is_empty() {
                    cohort_scoring::restart(&mut *transaction, examination.id).await?;
                }
                ranks::make_due(transaction, &[examination.id]).await?;
            }
            let record = AuditRecord::new("mark.change", &response);
            Ok(Changed::new(mark, record, events))
        },
    )
    .await
}
