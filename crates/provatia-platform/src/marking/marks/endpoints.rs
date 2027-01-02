//! The marks of a response: recorded by the marker it is reserved to, which
//! settles the response or leaves it to another marker, and read with their
//! markers.

use std::collections::HashMap;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use provatia_api::{Members, Tagged, member};
use provatia_kernel_client::Client;
use serde::Serialize;
use serde_json::{Map, Value};
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::Mark;
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, authorized, change_once};
use crate::api::idempotency::{IdempotencyKey, Once, recorded};
use crate::api::kernel;
use crate::api::path_id::PathId;
use crate::api::problem::{ApiError, KernelProblems, NOT_CHOSEN};
use crate::database::{organization_transaction, read_time};
use crate::examinations;
use crate::id::{ExaminationId, MarkId, ResponseToMarkId};
use crate::marking::corrections::{self, CorrectionView};
use crate::marking::outcome_values::{
    OutcomeRanges, ValueRange, checked_values, described_item, numbers, ranges_of,
};
use crate::marking::settlements::{self, Given};
use crate::marking::taking::not_reserved;
use crate::marking::{self, HeldResponse, MAX_COMMENT_CHARACTERS, ResponseState, markers};
use crate::records::AuditRecord;
use crate::state::ApiState;

/// What a marker gives a response: a request to record a mark, or to put it in
/// the place of the one they gave.
#[derive(Debug, ToSchema)]
pub(super) struct RecordMark {
    /// A value for each outcome to mark, by its identifier: a number of the
    /// outcome's type within its range, as the response was shown to the marker
    /// last.
    #[schema(value_type = BTreeMap<String, f64>)]
    pub(super) values: Map<String, Value>,
    /// What the marker notes, of 1 to 2,000 characters, none a control
    /// character but tabs and line breaks. Its candidate may read it with
    /// their result where the response was taken with `comment_shown` true.
    #[schema(required = false, nullable = false, min_length = 1, max_length = 2000)]
    pub(super) comment: Option<String>,
}

impl RecordMark {
    /// The request `members` hold.
    pub(super) fn read(mut members: Members<ApiError>) -> Result<Self, ApiError> {
        let values = members.required("values", |value| {
            value
                .as_object()
                .cloned()
                .ok_or_else(|| "must be an object".to_owned())
        });
        let comment = members.optional("comment", |value| {
            member::lines(value, MAX_COMMENT_CHARACTERS)
        });
        members.finish(values.map(|values| Self { values, comment }))
    }
}

/// A mark recorded.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct RecordedMark {
    /// The mark's identifier.
    id: MarkId,
    /// The response it marks.
    response: ResponseToMarkId,
}

#[utoipa::path(
    post,
    path = "/responses/{response}/marks",
    operation_id = "record_mark",
    tag = "marking",
    summary = "Record a mark",
    description = "Records the marker's value for each outcome of a response reserved to them. The mark settles the \
                   response with one marker, and, as the second of two, when the examination's resolution gives each \
                   outcome a score; the kernel then receives each score, with the response's identifier as its \
                   scorer identifier, at once or, where it does not answer, as soon as it does. The first of two \
                   marks, and two marks no resolution settles, leave the response to another marker. So does a mark \
                   given in the ranges that the marker was shown, where a rescoring has given the outcomes others \
                   since: it counts once a version gives them again. The answer says none of this, since the marker \
                   would learn how another marked.",
    params(("response" = ResponseToMarkId, Path, description = "The response, reserved to the marker"), IdempotencyKey),
    request_body(content = RecordMark, content_type = "application/json"),
    responses(
        (status = 201, description = "The mark", body = RecordedMark),
        (status = 403, description = NOT_CHOSEN),
        (status = 409, description = "The response is not reserved to the marker: `response_not_reserved`"),
        (status = 422, description = "A value is missing, not of its outcome's type, outside its range, or of no outcome to mark, or the comment is invalid: `invalid_request`"),
        KernelProblems,
    ),
    security(("staff_session" = ["marks:write"]), ("platform_credential" = ["marks:write"])),
)]
pub(crate) async fn record(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    key: IdempotencyKey,
    named: Result<PathId<ResponseToMarkId>, ApiError>,
    members: Members<ApiError>,
) -> Result<(StatusCode, Json<RecordedMark>), ApiError> {
    let PathId(response) = named?;
    let marker = authenticated.staff_actor();
    // The same values from another marker are another mark, though its key is
    // the same.
    let once = key.of(members.fingerprint(
        "record a mark",
        &[response.uuid().as_bytes(), marker.uuid().as_bytes()],
    ));
    let request = RecordMark::read(members)?;
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let client = kernel::authorized(&state, organization, actor, Scope::MarksWrite).await?;
    let mark = match once.earlier(state.pool(), organization).await? {
        Some(earlier) => recorded(&earlier)?,
        None => give(&state, &client, &authenticated, &once, (response, &request)).await?,
    };
    settlements::send_at_once(&state, organization, response).await;
    let recorded = RecordedMark { id: mark, response };
    Ok((StatusCode::CREATED, Json(recorded)))
}

/// Records what `request` gives `response`, reserved to the marker, once for
/// the request `once` identifies, and returns the mark.
///
/// # Errors
///
/// Returns 409 and `response_not_reserved` when the response is not reserved
/// to the marker, or awaits another mark than as it was read, and 403 and
/// `not_assigned` when they mark its examination no more.
async fn give(
    state: &ApiState,
    client: &Client,
    authenticated: &Authenticated,
    once: &Once,
    (response, request): (ResponseToMarkId, &RecordMark),
) -> Result<MarkId, ApiError> {
    let organization = authenticated.organization();
    let marker = authenticated.staff_actor();
    let mut transaction = organization_transaction(state.pool(), organization).await?;
    let held = marking::load(&mut transaction, response)
        .await?
        .ok_or_else(|| ApiError::not_found(format!("no response is {response}")))?;
    if !held.is_reserved_to(marker) {
        return Err(not_reserved(response));
    }
    let examination = examinations::load(&mut transaction, held.examination)
        .await?
        .ok_or_else(|| not_reserved(response))?;
    transaction.commit().await?;
    let (_, described) = described_item(state, client, organization, &held).await?;
    let in_place = ranges_of(&described, &held.outcomes);
    let shown = held.shown_ranges.as_ref().unwrap_or(&in_place);
    let values = checked_values(&held, (&described, shown), &request.values)?;
    change_once(
        &state.database,
        organization,
        authenticated.actor(),
        Access::Scope(Scope::MarksWrite),
        once,
        async |transaction| {
            markers::refuse_unchosen(&mut *transaction, held.examination, marker).await?;
            let locked = marking::lock(transaction, response).await?;
            if locked
                .is_none_or(|locked| !locked.is_reserved_to(marker) || locked.state != held.state)
            {
                return Err(not_reserved(response));
            }
            let mark = Mark {
                id: MarkId::generate(),
                response,
                marked_by: marker,
                values,
                ranges: shown.clone(),
                comment: request.comment.clone(),
                comment_shown: held.comment_shown,
                marked_at: read_time(&mut *transaction).await?,
                replaced_at: None,
                other_ranges: (*shown != in_place).then(|| in_place.clone()),
            };
            // A rescoring that is at work has yet to reach the earlier ones.
            marking::update_ranges(&mut *transaction, response, &in_place).await?;
            super::update_replaced(&mut *transaction, &mark).await?;
            super::insert(transaction, organization, &mark).await?;
            let marks = super::list_counted(transaction, &[response]).await?;
            let state = settlements::state_by(examination.settings.marking, &marks);
            marking::update_state(transaction, response, state).await?;
            let events = held.sent_to_adjudication(state).into_iter().collect();
            let record = AuditRecord::new("mark.record", &response);
            Ok((mark.id.to_string(), Changed::new(mark.id, record, events)))
        },
        async |_, mark| recorded(&mark),
    )
    .await
}

/// A mark, as the API writes it.
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = Mark)]
pub(crate) struct MarkView {
    /// Its identifier.
    id: MarkId,
    /// Who gave it: the identifier of a staff member or of a platform
    /// credential.
    marked_by: String,
    /// The value of each outcome, by its identifier.
    #[schema(value_type = BTreeMap<String, f64>)]
    values: Map<String, Value>,
    /// The range of each outcome, by its identifier, in the version of the item
    /// that the mark was given in.
    #[schema(value_type = BTreeMap<String, ValueRange>)]
    ranges: OutcomeRanges,
    /// What the marker noted, if anything.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    comment: Option<String>,
    /// When.
    #[serde(with = "time::serde::rfc3339")]
    marked_at: OffsetDateTime,
    /// When its marker gave another in its place, since when it counts no
    /// more.
    #[serde(
        with = "time::serde::rfc3339::option",
        skip_serializing_if = "Option::is_none"
    )]
    #[schema(required = false, nullable = false)]
    replaced_at: Option<OffsetDateTime>,
    /// The ranges in the version that scores the response, where a rescoring
    /// has put one in place since that gives others: the mark counts again once
    /// a version gives those it was given in.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(value_type = BTreeMap<String, ValueRange>, required = false, nullable = false)]
    other_ranges: Option<OutcomeRanges>,
}

impl From<Mark> for MarkView {
    fn from(mark: Mark) -> Self {
        Self {
            id: mark.id,
            marked_by: mark.marked_by.to_string(),
            values: numbers(&mark.values),
            ranges: mark.ranges,
            comment: mark.comment,
            marked_at: mark.marked_at,
            replaced_at: mark.replaced_at,
            other_ranges: mark.other_ranges,
        }
    }
}

/// The marks of a response, with the corrections of its scores.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct MarksOfResponse {
    /// The response, whose identifier is the scorer identifier of its scores
    /// in the kernel.
    response: ResponseToMarkId,
    /// Its examination.
    examination: ExaminationId,
    /// Where it stands.
    state: ResponseState,
    /// Its marks, in the order they were given, those that count no more
    /// included, and an adjudication last.
    marks: Vec<MarkView>,
    /// The corrections of its scores, in the order they were given.
    corrections: Vec<CorrectionView>,
}

impl MarksOfResponse {
    /// What markers gave each of `held`, by response, of the organisation
    /// `transaction` acts for.
    pub(crate) async fn load_of_each(
        transaction: &mut PgConnection,
        held: &[HeldResponse],
    ) -> Result<HashMap<ResponseToMarkId, Self>, sqlx::Error> {
        let responses: Vec<ResponseToMarkId> = held.iter().map(|held| held.id).collect();
        let marks = super::list(&mut *transaction, &responses).await?;
        let corrections = corrections::list(transaction, &responses).await?;
        let mut of_each: HashMap<ResponseToMarkId, Self> = held
            .iter()
            .map(|held| {
                let given = Self {
                    response: held.id,
                    examination: held.examination,
                    state: held.state,
                    marks: Vec::new(),
                    corrections: Vec::new(),
                };
                (held.id, given)
            })
            .collect();
        for mark in marks {
            if let Some(given) = of_each.get_mut(&mark.response) {
                given.marks.push(mark.into());
            }
        }
        for correction in corrections {
            if let Some(given) = of_each.get_mut(&correction.response) {
                given.corrections.push(correction.into());
            }
        }
        Ok(of_each)
    }
}

#[utoipa::path(
    get,
    path = "/responses/{response}/marks",
    operation_id = "list_marks",
    tag = "marking",
    summary = "Read the marks of a response",
    description = "Each mark of a response, with its marker, its time, its values, and its comment, and each \
                   correction of the scores they gave.",
    params(("response" = ResponseToMarkId, Path, description = "The response, which the result of its attempt names")),
    responses(
        (status = 200, description = "The marks and the corrections", body = MarksOfResponse, headers(
            ("ETag" = String, description = "The entity tag of what a correction of a score is made on"),
        )),
    ),
    security(("staff_session" = ["marks:read"]), ("platform_credential" = ["marks:read"])),
)]
pub(crate) async fn list(
    State(pool): State<PgPool>,
    authenticated: Authenticated,
    PathId(response): PathId<ResponseToMarkId>,
) -> Result<Tagged<MarksOfResponse>, ApiError> {
    let organization = authenticated.organization();
    let (mut transaction, _) =
        authorized(&pool, organization, authenticated.actor(), Scope::MarksRead).await?;
    let held = marking::load(&mut transaction, response)
        .await?
        .ok_or_else(|| ApiError::not_found(format!("no response is {response}")))?;
    let given = MarksOfResponse::load_of_each(&mut transaction, &[held])
        .await?
        .remove(&response)
        .expect("the marks of each response named are read");
    let counted = Given::load(&mut transaction, response).await?;
    transaction.commit().await?;
    Ok(Tagged::new(counted.entity_tag(), given))
}
