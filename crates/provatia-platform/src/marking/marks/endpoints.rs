//! The marks of a response: recorded by the marker it is reserved to, which
//! settles the response or leaves it to another marker, with what a mark's
//! values may be, and read with their markers.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use provatia_api::{InvalidField, Members, RequestError, json_pointer, member};
use provatia_kernel_client::{
    BaseType, Cardinality, Client, ContentDescription, OutcomeDescription, QtiValue, ScoredItem,
};
use serde::Serialize;
use serde_json::{Map, Value, json};
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::{Mark, NewMark, OutcomeValues};
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, authorized, change_once};
use crate::api::idempotency::{IdempotencyKey, Once, recorded};
use crate::api::kernel;
use crate::api::path_id::PathId;
use crate::api::problem::{
    ApiError, Code, JsonProblems, KernelProblems, MarksReadProblems, MarksWriteChangeProblems,
    Problem, ServiceProblems,
};
use crate::cohort_scoring;
use crate::database::organization_transaction;
use crate::examinations;
use crate::id::{ExaminationId, MarkId, OrganizationId, ResponseToMarkId};
use crate::kernel::SETTLING_TIME;
use crate::marking::corrections::{self, CorrectionView};
use crate::marking::settings::MarkingSettings;
use crate::marking::settlements::{self, MarkEffect, SupplyError};
use crate::marking::{self, HeldResponse, MAX_COMMENT_CHARACTERS, ResponseState};
use crate::records::event_type::EventType;
use crate::records::{Actor, AuditRecord, StaffActor};
use crate::state::ApiState;
use crate::text::bounded_lines;

/// A request to record a mark.
#[derive(Debug, ToSchema)]
pub(crate) struct RecordMark {
    /// A value for each outcome to mark, by its identifier: a number of the
    /// outcome's type within its range.
    #[schema(value_type = Object)]
    values: Map<String, Value>,
    /// What the marker notes, of 1 to 2,000 characters, none a control
    /// character but tabs and line breaks. Its candidate may read it with
    /// their result where the response was taken with `comment_shown` true.
    #[schema(required = false, min_length = 1, max_length = 2000)]
    comment: Option<String>,
}

impl RecordMark {
    /// The request `members` hold.
    fn read(mut members: Members<ApiError>) -> Result<Self, ApiError> {
        let values = members.required("values", |value| {
            value
                .as_object()
                .cloned()
                .ok_or_else(|| "must be an object".to_owned())
        });
        let comment = members.optional("comment", |value| {
            bounded_lines(&member::string(value)?, MAX_COMMENT_CHARACTERS)
                .map_err(|error| error.to_string())
        });
        members.finish(values.map(|values| Self { values, comment }))
    }

    /// Whether the request gives what `mark` holds.
    fn repeats(&self, mark: &Mark) -> bool {
        self.comment == mark.comment
            && self.values.len() == mark.values.len()
            && mark.values.iter().all(|(outcome, value)| {
                self.values.get(outcome).and_then(Value::as_f64) == value.number()
            })
    }
}

/// The outcome `identifier` of `described`, when a marker can give it a
/// value: a single `float` or `integer`.
pub(crate) fn markable<'d>(
    described: &'d ContentDescription,
    identifier: &str,
) -> Option<&'d OutcomeDescription> {
    described.outcome(identifier).filter(|outcome| {
        outcome.cardinality == Cardinality::Single
            && matches!(outcome.base_type, Some(BaseType::Float | BaseType::Integer))
    })
}

/// The item of `held`, of `organization`, as the kernel's result holds it now,
/// and the description of the version whose declarations the kernel checks its
/// scores against: the one a rescoring of the delivery put in its place, or
/// else the one that gave its outcomes. The result names the replacement only
/// once an outcome has changed since, so the delivery is asked.
pub(crate) async fn scored_item(
    state: &ApiState,
    client: &Client,
    organization: OrganizationId,
    held: &HeldResponse,
) -> Result<(ScoredItem, Arc<ContentDescription>), ApiError> {
    let failed = |error| kernel::failure(&error);
    let result = client
        .get_result_scores(&held.attempt)
        .await
        .map_err(failed)?;
    let item = result
        .items
        .into_iter()
        .find(|item| item.key == held.key)
        .ok_or_else(|| {
            ApiError::internal(
                "the kernel's result holds no item of a response",
                [("item", json!(held.key)), ("response", json!(held.id))],
            )
        })?;
    let delivery = client
        .get_delivery(&result.delivery)
        .await
        .map_err(failed)?;
    let version = delivery
        .replacements
        .iter()
        .find(|replacement| replacement.item == item.item)
        .map_or(item.scored_version, |replacement| replacement.version);
    let described = state
        .descriptions
        .of_item(client, organization, (&item.item, version))
        .await
        .map_err(failed)?;
    Ok((item, described))
}

/// The value given for each outcome of `held`, as a QTI value of the type
/// `described` declares, or each value that is missing, not of its
/// outcome's type, outside its range, or of no outcome to mark.
fn checked_values(
    held: &HeldResponse,
    described: &ContentDescription,
    values: &Map<String, Value>,
) -> Result<OutcomeValues, ApiError> {
    let mut checked = BTreeMap::new();
    let mut invalid = Vec::new();
    let field = |identifier: &str| json_pointer(&["values", identifier]);
    for identifier in &held.outcomes {
        let Some(outcome) = markable(described, identifier) else {
            return Err(ApiError::internal(
                "an outcome to mark is not a single float or integer",
                [("outcome", json!(identifier)), ("response", json!(held.id))],
            ));
        };
        let Some(given) = values.get(identifier) else {
            invalid.push(InvalidField::new(field(identifier), "is required"));
            continue;
        };
        match outcome_value(outcome, given) {
            Ok(value) => {
                checked.insert(identifier.clone(), value);
            }
            Err(detail) => invalid.push(InvalidField::new(field(identifier), detail)),
        }
    }
    for given in values.keys() {
        if !held.outcomes.contains(given) {
            invalid.push(InvalidField::new(field(given), "is no outcome to mark"));
        }
    }
    if invalid.is_empty() {
        Ok(checked)
    } else {
        Err(RequestError::Invalid(invalid).into())
    }
}

/// `given` as a value of `outcome`, a single float or integer, within its
/// range.
pub(crate) fn outcome_value(
    outcome: &OutcomeDescription,
    given: &Value,
) -> Result<QtiValue, String> {
    let (value, number) = if outcome.base_type == Some(BaseType::Integer) {
        let integer = given
            .as_i64()
            .ok_or_else(|| "must be a whole number".to_owned())?;
        let number = given.as_f64().expect("a whole number is a number");
        (json!({ "base": { "integer": integer } }), number)
    } else {
        let number = given
            .as_f64()
            .ok_or_else(|| "must be a number".to_owned())?;
        (json!({ "base": { "float": number } }), number)
    };
    let within = outcome.minimum.is_none_or(|minimum| number >= minimum)
        && outcome.maximum.is_none_or(|maximum| number <= maximum);
    if within {
        return Ok(QtiValue(value));
    }
    Err(match (outcome.minimum, outcome.maximum) {
        (Some(minimum), Some(maximum)) => format!("must be from {minimum} to {maximum}"),
        (Some(minimum), None) => format!("must be at least {minimum}"),
        (None, Some(maximum)) => format!("must be at most {maximum}"),
        (None, None) => unreachable!("a value with no bound is within its range"),
    })
}

/// The number `values` gives each outcome, as a request gives it.
pub(crate) fn numbers(values: &OutcomeValues) -> Map<String, Value> {
    values
        .iter()
        .map(|(outcome, value)| (outcome.clone(), number(value)))
        .collect()
}

/// The number `value`, a single float or integer, holds, as a request gives
/// it.
pub(crate) fn number(value: &QtiValue) -> Value {
    let base = &value.0["base"];
    base.get("integer")
        .or_else(|| base.get("float"))
        .cloned()
        .unwrap_or_default()
}

/// A mark recorded.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct RecordedMark {
    /// The mark's identifier.
    id: MarkId,
    /// The response it marks.
    response: ResponseToMarkId,
    /// Whether the response is settled; one that is not awaits another
    /// marker.
    settled: bool,
}

/// The refusal of a marker's request on a response not reserved to them.
pub(crate) fn not_reserved(response: ResponseToMarkId) -> ApiError {
    ApiError::new(
        Code::ResponseNotReserved,
        format!("the response {response} is not reserved to the marker"),
    )
}

/// The response `response` when it is reserved to `marker`.
fn reserved_to(
    held: Option<HeldResponse>,
    response: ResponseToMarkId,
    marker: StaffActor,
) -> Result<HeldResponse, ApiError> {
    let held = held.ok_or_else(|| ApiError::not_found(format!("no response is {response}")))?;
    if held.is_reserved_to(marker) {
        Ok(held)
    } else {
        Err(not_reserved(response))
    }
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
                   scorer identifier. The first of two marks, and two marks no resolution settles, leave the \
                   response to another marker. A mark repeated is answered as it was recorded, and supplies no \
                   score twice.",
    params(("response" = ResponseToMarkId, Path, description = "The response, reserved to the marker"), IdempotencyKey),
    request_body(content = RecordMark, content_type = "application/json"),
    responses(
        (status = 201, description = "The mark", body = RecordedMark),
        (status = 400, description = "The path or the body cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        MarksWriteChangeProblems,
        (status = 404, description = "No response of the organisation has the identifier, or it names another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The response is not reserved to the marker: `response_not_reserved`; or the kernel holds other scores for it, from an earlier mark: `response_scored`", body = Problem, content_type = "application/problem+json"),
        JsonProblems,
        (status = 422, description = "A value is missing, not of its outcome's type, outside its range, or of no outcome to mark, or the comment is invalid: `invalid_request`; or the `Idempotency-Key` header is invalid: `invalid_request`, or names another request: `idempotency_key_reused`", body = Problem, content_type = "application/problem+json"),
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
    let once = key.of(members.fingerprint("record a mark", &[response.uuid().as_bytes()]));
    let request = RecordMark::read(members)?;
    let organization = authenticated.organization();
    let marker = authenticated.staff_actor();
    let actor = authenticated.actor();
    let client = kernel::authorized(&state, organization, actor, Scope::MarksWrite).await?;
    if let Some(mark) = once.earlier(state.pool(), organization).await? {
        let mut transaction = organization_transaction(state.pool(), organization).await?;
        let recorded = recorded_mark(&mut transaction, recorded(&mark)?, response).await?;
        transaction.commit().await?;
        return Ok((StatusCode::CREATED, Json(recorded)));
    }
    let given = give(
        &state,
        &client,
        organization,
        (actor, &once),
        (response, marker, &request),
    );
    let refused = match given.await {
        Err(error) if error.code() == Code::ResponseNotReserved => error,
        given => return given.map(|recorded| (StatusCode::CREATED, Json(recorded))),
    };
    // The mark of an earlier request, or of one at the same time, may have
    // ended the reservation, which this one repeats.
    let mut transaction = organization_transaction(state.pool(), organization).await?;
    let marks = super::list(&mut transaction, &[response]).await?;
    let repeated = marks
        .iter()
        .find(|mark| mark.marker == marker && request.repeats(mark))
        .ok_or(refused)?;
    let recorded = recorded_mark(&mut transaction, repeated.id, response).await?;
    Ok((StatusCode::CREATED, Json(recorded)))
}

/// Records what `request` gives `response`, reserved to `marker`, as a mark
/// by `actor`, for the request `once` identifies.
///
/// # Errors
///
/// Returns 409 and `response_not_reserved` when the response is not reserved
/// to the marker, or awaits another mark than as it was read.
async fn give(
    state: &ApiState,
    client: &Client,
    organization: OrganizationId,
    (actor, once): (Actor, &Once),
    (response, marker, request): (ResponseToMarkId, StaffActor, &RecordMark),
) -> Result<RecordedMark, ApiError> {
    let Reserved {
        held,
        settings,
        marks,
        pending,
    } = reserved(state, organization, response, marker).await?;
    let (_, described) = scored_item(state, client, organization, &held).await?;
    let values = checked_values(&held, &described, &request.values)?;
    let effect = settlements::effect_of(settings, &held, &marks, &values);
    let mark = NewMark {
        response,
        marker,
        values: &values,
        comment: request.comment.as_deref(),
        comment_shown: held.comment_shown,
        pending: matches!(effect, MarkEffect::Settled(_)),
    };
    let settling = if let MarkEffect::Settled(scores) = &effect {
        Some(score(state, client, organization, &held, (&mark, scores)).await?)
    } else {
        refuse_taken(client, &held, &pending).await?;
        None
    };
    change_once(
        &state.database,
        organization,
        actor,
        Access::Scope(Scope::MarksWrite),
        once,
        async |transaction| {
            if settling.is_some() {
                cohort_scoring::lock_scored(transaction, held.examination).await?;
            }
            let held = lock_as_read(transaction, &held, marker).await?;
            let (mark, events) = if let Some(mark) = settling {
                let settled = settlements::record(transaction, &held, mark).await?;
                (mark, vec![settled])
            } else {
                // One given since asks the kernel now, and is left to it.
                let now_pending = super::list_pending(transaction, Some(response)).await?;
                if now_pending.iter().any(|mark| !pending.contains(mark)) {
                    return Err(unanswered());
                }
                super::delete_pending_of(transaction, response).await?;
                let mark = super::insert(transaction, organization, &mark).await?;
                let events = if effect == MarkEffect::AwaitsSecond {
                    let state = ResponseState::AwaitingSecond;
                    marking::update_state(transaction, response, state).await?;
                    Vec::new()
                } else {
                    let state = ResponseState::AwaitingAdjudication;
                    marking::update_state(transaction, response, state).await?;
                    vec![held.event(EventType::ResponseAwaitingAdjudication, state)]
                };
                (mark, events)
            };
            let recorded = RecordedMark {
                id: mark,
                response,
                settled: settling.is_some(),
            };
            Ok((
                mark.to_string(),
                Changed::new(recorded, AuditRecord::new("mark.record", &response), events),
            ))
        },
        async |transaction, mark| recorded_mark(transaction, recorded(&mark)?, response).await,
    )
    .await
}

/// The mark `mark` of `response` as it now stands, the answer to a repeat
/// of its recording.
async fn recorded_mark(
    transaction: &mut PgConnection,
    mark: MarkId,
    response: ResponseToMarkId,
) -> Result<RecordedMark, ApiError> {
    let held = marking::load(transaction, response)
        .await?
        .ok_or_else(|| ApiError::not_found(format!("no response is {response}")))?;
    Ok(RecordedMark {
        id: mark,
        response,
        settled: held.state == ResponseState::Settled,
    })
}

/// A response reserved to the marker of a request, with what a mark of it
/// depends on.
struct Reserved {
    /// The response.
    held: HeldResponse,
    /// The marking settings of its examination.
    settings: MarkingSettings,
    /// Its recorded marks.
    marks: Vec<Mark>,
    /// Its pending marks, of requests that failed or are at work.
    pending: Vec<Mark>,
}

/// The response `response` when it is reserved to `marker`, with what a mark
/// of it depends on.
async fn reserved(
    state: &ApiState,
    organization: OrganizationId,
    response: ResponseToMarkId,
    marker: StaffActor,
) -> Result<Reserved, ApiError> {
    let mut transaction = organization_transaction(state.pool(), organization).await?;
    let held = marking::load(&mut transaction, response).await?;
    let held = reserved_to(held, response, marker)?;
    let marks = super::list(&mut transaction, &[response]).await?;
    let examination = examinations::load(&mut transaction, held.examination)
        .await?
        .expect("a response's examination is held");
    let pending = super::list_pending(&mut transaction, Some(response)).await?;
    transaction.commit().await?;
    Ok(Reserved {
        held,
        settings: examination.marking,
        marks,
        pending,
    })
}

/// The response `read`, locked, when it is still reserved to `marker` and
/// awaits the mark it awaited when it was read: one returned, marked by
/// another marker, and taken again since awaits its next.
async fn lock_as_read(
    transaction: &mut PgConnection,
    read: &HeldResponse,
    marker: StaffActor,
) -> Result<HeldResponse, ApiError> {
    let locked = marking::lock(transaction, read.id).await?;
    let locked = reserved_to(locked, read.id, marker)?;
    if locked.state == read.state {
        Ok(locked)
    } else {
        Err(not_reserved(read.id))
    }
}

/// Has the kernel take the scores `scores`, which settle `held`, for
/// `mark`, which is pending from before, and returns the mark. The
/// reservation is renewed from then, so that no other marker takes the
/// response while the kernel is asked.
///
/// # Errors
///
/// Returns 409 and `response_scored` when the kernel holds another score
/// for an outcome, which an earlier mark gave; the mark is deleted. When
/// the kernel does not answer, the mark stays pending, for the queue to
/// record when the kernel has taken its scores.
async fn score(
    state: &ApiState,
    client: &Client,
    organization: OrganizationId,
    held: &HeldResponse,
    (mark, scores): (&NewMark<'_>, &OutcomeValues),
) -> Result<MarkId, ApiError> {
    let pool = state.pool();
    let mut transaction = organization_transaction(pool, organization).await?;
    lock_as_read(&mut transaction, held, mark.marker).await?;
    marking::update_reserved_at(&mut transaction, held.id, mark.marker).await?;
    let pending = super::insert(&mut transaction, organization, mark).await?;
    transaction.commit().await?;
    let Err(error) = settlements::supply(client, held, scores).await else {
        return Ok(pending);
    };
    match error {
        SupplyError::ScoredOtherwise => {
            let mut transaction = organization_transaction(pool, organization).await?;
            super::delete_pending(&mut transaction, &[pending]).await?;
            transaction.commit().await?;
            Err(scored_otherwise(held.id))
        }
        SupplyError::Kernel(error) => Err(kernel::failure(&error)),
    }
}

/// Refuses a mark that leaves `held` to another marker while the kernel may
/// hold scores one of `pending` gave.
async fn refuse_taken(
    client: &Client,
    held: &HeldResponse,
    pending: &[Mark],
) -> Result<(), ApiError> {
    if pending.is_empty() {
        return Ok(());
    }
    if settlements::is_scored(client, held)
        .await
        .map_err(|error| kernel::failure(&error))?
    {
        return Err(scored_otherwise(held.id));
    }
    let given_by = OffsetDateTime::now_utc() - SETTLING_TIME;
    if pending.iter().any(|mark| mark.recorded_at > given_by) {
        return Err(unanswered());
    }
    Ok(())
}

/// The refusal of a mark while the kernel may still take the scores of an
/// earlier one of its response.
fn unanswered() -> ApiError {
    ApiError::new(
        Code::KernelUnavailable,
        format!(
            "the kernel has not answered for an earlier mark of the response; the request may \
             be repeated in {} minutes",
            SETTLING_TIME.whole_minutes()
        ),
    )
}

/// The refusal of a mark for the response `response`, whose scores the
/// kernel holds from an earlier one.
fn scored_otherwise(response: ResponseToMarkId) -> ApiError {
    ApiError::new(
        Code::ResponseScored,
        format!("the kernel holds other scores for the response {response}, from an earlier mark"),
    )
}

/// A mark, as the API writes it.
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = Mark)]
pub(crate) struct MarkView {
    /// Its identifier.
    id: MarkId,
    /// Who gave it: the identifier of a staff member or of a platform
    /// credential.
    marker: String,
    /// The value of each outcome, by its identifier.
    #[schema(value_type = BTreeMap<String, f64>)]
    values: Map<String, Value>,
    /// What the marker noted, if anything.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    comment: Option<String>,
    /// When.
    #[serde(with = "time::serde::rfc3339")]
    recorded_at: OffsetDateTime,
}

impl From<Mark> for MarkView {
    fn from(mark: Mark) -> Self {
        Self {
            id: mark.id,
            marker: mark.marker.to_string(),
            values: numbers(&mark.values),
            comment: mark.comment,
            recorded_at: mark.recorded_at,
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
    /// Its marks, in the order they were given, an adjudication last.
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
        (status = 200, description = "The marks and the corrections", body = MarksOfResponse),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        MarksReadProblems,
        (status = 404, description = "No response of the organisation has the identifier, or it names another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        ServiceProblems,
    ),
    security(("staff_session" = ["marks:read"]), ("platform_credential" = ["marks:read"])),
)]
pub(crate) async fn list(
    State(pool): State<PgPool>,
    authenticated: Authenticated,
    PathId(response): PathId<ResponseToMarkId>,
) -> Result<Json<MarksOfResponse>, ApiError> {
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
    transaction.commit().await?;
    Ok(Json(given))
}
