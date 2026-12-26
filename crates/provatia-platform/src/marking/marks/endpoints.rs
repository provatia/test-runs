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
    BaseType, Cardinality, Client, ContentDescription, ItemVersion, OutcomeDescription, QtiValue,
    ScoredItem,
};
use serde::Serialize;
use serde_json::{Map, Value, json};
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::{Mark, OutcomeValues};
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, authorized, change_once};
use crate::api::idempotency::{IdempotencyKey, Once, recorded};
use crate::api::kernel;
use crate::api::path_id::PathId;
use crate::api::problem::{ApiError, Code, KernelProblems};
use crate::database::{organization_transaction, read_time};
use crate::examinations;
use crate::id::{ExaminationId, MarkId, OrganizationId, ResponseToMarkId};
use crate::marking::corrections::{self, CorrectionView};
use crate::marking::settlements;
use crate::marking::{self, HeldResponse, MAX_COMMENT_CHARACTERS, ResponseState};
use crate::records::AuditRecord;
use crate::state::ApiState;

/// A request to record a mark.
#[derive(Debug, ToSchema)]
struct RecordMark {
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
            member::lines(value, MAX_COMMENT_CHARACTERS)
        });
        members.finish(values.map(|values| Self { values, comment }))
    }
}

/// Whether a marker can give `outcome` a value: a single `float` or
/// `integer`.
pub(crate) fn is_markable(outcome: &OutcomeDescription) -> bool {
    outcome.cardinality == Cardinality::Single
        && matches!(outcome.base_type, Some(BaseType::Float | BaseType::Integer))
}

/// The outcome `identifier` of `described`, when a marker can give it a
/// value.
pub(crate) fn markable<'d>(
    described: &'d ContentDescription,
    identifier: &str,
) -> Option<&'d OutcomeDescription> {
    let outcome = described.outcome(identifier);
    outcome.filter(|outcome| is_markable(outcome))
}

/// The item of `held`, of `organization`, as the kernel's result holds it now,
/// and the description of the version whose range its scores keep to
/// ([`version_of_scores`]). The result names the version of a rescoring only
/// once that has reached the attempt, so the delivery is asked.
pub(crate) async fn described_item(
    state: &ApiState,
    client: &Client,
    organization: OrganizationId,
    held: &HeldResponse,
) -> Result<(ScoredItem, Arc<ContentDescription>), ApiError> {
    let failed = |error| kernel::failure(&error);
    let (delivery, item) = marking::scored_item(client, held).await.map_err(failed)?;
    let delivery = client.get_delivery(&delivery).await.map_err(failed)?;
    let version = version_of_scores(&item, &delivery.replacements);
    let described = state
        .descriptions
        .of_item(client, organization, (&item.item, version))
        .await
        .map_err(failed)?;
    Ok((item, described))
}

/// The version of `item`, of a delivery whose rescorings put `replacements` in
/// place, that scores of it keep to the range of: the replacement, since a
/// score outside its range would have the rescoring leave the item out, or
/// the version that scores the item, where there is none or it was left out.
fn version_of_scores(item: &ScoredItem, replacements: &[ItemVersion]) -> u32 {
    replacements
        .iter()
        .find(|replacement| replacement.item == item.item)
        .map(|replacement| replacement.version)
        .filter(|version| item.left_out.is_none_or(|by| by.version != *version))
        .unwrap_or(item.scored_version)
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
        match outcome_value(outcome, outcome.minimum, given) {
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

/// `given` as a value of `outcome`, a single float or integer, from `minimum`
/// to its greatest, each where there is one.
pub(crate) fn outcome_value(
    outcome: &OutcomeDescription,
    minimum: Option<f64>,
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
    if is_within(number, minimum, outcome.maximum) {
        return Ok(QtiValue(value));
    }
    Err(match (minimum, outcome.maximum) {
        (Some(minimum), Some(maximum)) => format!("must be from {minimum} to {maximum}"),
        (Some(minimum), None) => format!("must be at least {minimum}"),
        (None, Some(maximum)) => format!("must be at most {maximum}"),
        (None, None) => unreachable!("a value with no bound is within its range"),
    })
}

/// Whether `number` lies from `minimum` to `maximum`, each where there is one.
fn is_within(number: f64, minimum: Option<f64>, maximum: Option<f64>) -> bool {
    minimum.is_none_or(|minimum| number >= minimum)
        && maximum.is_none_or(|maximum| number <= maximum)
}

/// Whether each of `scores` lies within the range that `described` declares of
/// its outcome.
fn within_ranges(described: &ContentDescription, scores: &OutcomeValues) -> bool {
    scores.iter().all(|(outcome, score)| {
        let declared = markable(described, outcome).zip(score.number());
        declared
            .is_some_and(|(outcome, number)| is_within(number, outcome.minimum, outcome.maximum))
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
    /// Whether the response's marks give it its scores; one whose marks do not
    /// awaits another marker.
    settled: bool,
}

/// The refusal of a marker's request on a response not reserved to them.
pub(crate) fn not_reserved(response: ResponseToMarkId) -> ApiError {
    ApiError::new(
        Code::ResponseNotReserved,
        format!("the response {response} is not reserved to the marker"),
    )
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
                   marks, and two marks no resolution settles, leave the response to another marker.",
    params(("response" = ResponseToMarkId, Path, description = "The response, reserved to the marker"), IdempotencyKey),
    request_body(content = RecordMark, content_type = "application/json"),
    responses(
        (status = 201, description = "The mark", body = RecordedMark),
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
    let mut transaction = organization_transaction(state.pool(), organization).await?;
    let held = marking::load(&mut transaction, response).await?;
    transaction.commit().await?;
    let recorded = RecordedMark {
        id: mark,
        response,
        settled: held.is_none_or(|held| !held.awaits_mark()),
    };
    Ok((StatusCode::CREATED, Json(recorded)))
}

/// Records what `request` gives `response`, reserved to the marker, once for
/// the request `once` identifies, and returns the mark.
///
/// # Errors
///
/// Returns 409 and `response_not_reserved` when the response is not reserved
/// to the marker, or awaits another mark than as it was read.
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
    let values = checked_values(&held, &described, &request.values)?;
    change_once(
        &state.database,
        organization,
        authenticated.actor(),
        Access::Scope(Scope::MarksWrite),
        once,
        async |transaction| {
            let locked = marking::lock(transaction, response).await?;
            if locked
                .is_none_or(|locked| !locked.is_reserved_to(marker) || locked.state != held.state)
            {
                return Err(not_reserved(response));
            }
            let mark = Mark {
                id: MarkId::generate(),
                response,
                marker,
                values,
                comment: request.comment.clone(),
                comment_shown: held.comment_shown,
                recorded_at: read_time(&mut *transaction).await?,
                refusal: None,
            };
            super::insert(transaction, organization, &mark).await?;
            let marks = super::list_counted(transaction, response).await?;
            let state = match settlements::scores(examination.settings.marking, &marks) {
                // A mark given before a rescoring may lie outside the range
                // since.
                Some(scores) if within_ranges(&described, &scores) => ResponseState::Settling,
                _ => ResponseState::awaiting(marks.len()),
            };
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
struct MarkView {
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
    /// Why the mark counts no more, and the response awaited another, where
    /// its scores lie outside the range that a rescoring has given an outcome
    /// meanwhile.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    refused: Option<String>,
}

impl From<Mark> for MarkView {
    fn from(mark: Mark) -> Self {
        Self {
            id: mark.id,
            marker: mark.marker.to_string(),
            values: numbers(&mark.values),
            comment: mark.comment,
            recorded_at: mark.recorded_at,
            refused: mark.refusal,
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
