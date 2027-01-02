//! Corrections: a score that replaces the one a settled response has for an
//! outcome, with who gave it and why; the marks of the response stay as they
//! were recorded. The kernel takes the score as it takes that of the marks
//! ([`settlements`]). The module owns the table `corrections`.

use axum::extract::State;
use provatia_api::{IfMatch, InvalidField, Members, json_pointer, member};
use provatia_kernel_client::{Client, QtiValue};
use serde::Serialize;
use serde_json::{Value, json};
use sqlx::PgConnection;
use sqlx::types::Json;
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::ResponseState;
use super::outcome_values::{
    OutcomeRanges, ValueRange, described_item, markable, number, outcome_value, ranges_of,
};
use super::settlements::{self, Given};
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, change_once};
use crate::api::idempotency::{IdempotencyKey, Once, recorded};
use crate::api::kernel;
use crate::api::path_id::PathId;
use crate::api::problem::{ApiError, Code, KernelProblems};
use crate::api::{Created, created};
use crate::database::{organization_transaction, read_time};
use crate::examinations;
use crate::id::{CorrectionId, OrganizationId, ResponseToMarkId};
use crate::records::{AuditRecord, StaffActor};
use crate::state::ApiState;

/// The characters a correction's reason holds at most.
const MAX_REASON_CHARACTERS: usize = 2_000;

#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub(crate) struct Correction {
    /// Its identifier.
    #[sqlx(rename = "correction_id")]
    pub(crate) id: CorrectionId,
    /// The response it corrects.
    #[sqlx(rename = "response_id")]
    pub(crate) response: ResponseToMarkId,
    /// Who gave it.
    #[sqlx(flatten)]
    pub(crate) corrected_by: StaffActor,
    /// The outcome whose score it replaces.
    pub(crate) outcome: String,
    /// The score, in the JSON binding of QTI values.
    #[sqlx(json)]
    pub(crate) value: QtiValue,
    /// The range of each outcome of the response in the version that it was
    /// given in, as the marks hold them that it corrects.
    #[sqlx(rename = "outcome_ranges", json)]
    pub(crate) ranges: OutcomeRanges,
    /// Why.
    pub(crate) reason: String,
    /// When it was given.
    pub(crate) corrected_at: OffsetDateTime,
    /// The ranges in the version that scores the response, while they are
    /// others, so that it does not count.
    #[sqlx(json(nullable))]
    pub(crate) other_ranges: Option<OutcomeRanges>,
}

/// Inserts `correction` in the organisation `transaction` acts for.
async fn insert(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    correction: &Correction,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO corrections
           (organization_id, correction_id, response_id, corrected_by, corrected_by_id,
            outcome, value, outcome_ranges, reason, corrected_at, other_ranges)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
    )
    .bind(organization)
    .bind(correction.id)
    .bind(correction.response)
    .bind(correction.corrected_by.kind())
    .bind(correction.corrected_by.uuid())
    .bind(&correction.outcome)
    .bind(&correction.value.0)
    .bind(Json(&correction.ranges))
    .bind(&correction.reason)
    .bind(correction.corrected_at)
    .bind(correction.other_ranges.as_ref().map(Json))
    .execute(transaction)
    .await?;
    Ok(())
}

/// The corrections of `responses`, in the order they were given.
pub(crate) async fn list(
    transaction: &mut PgConnection,
    responses: &[ResponseToMarkId],
) -> Result<Vec<Correction>, sqlx::Error> {
    sqlx::query_as(
        "SELECT correction_id, response_id, corrected_by AS actor, corrected_by_id AS actor_id,
                outcome, value, outcome_ranges, reason, corrected_at, other_ranges
         FROM corrections WHERE response_id = ANY($1) ORDER BY corrected_at",
    )
    .bind(responses)
    .fetch_all(transaction)
    .await
}

/// Has each correction of `responses` count where it was given in the ranges
/// that stand in the same place of `ranges`, as
/// [`marks::update_ranges`](super::marks::update_ranges) has the marks count.
pub(super) async fn update_ranges(
    transaction: &mut PgConnection,
    responses: &[ResponseToMarkId],
    ranges: &[Json<&OutcomeRanges>],
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE corrections SET other_ranges = nullif(version.ranges, outcome_ranges)
         FROM unnest($1::uuid[], $2::jsonb[]) AS version (response_id, ranges)
         WHERE corrections.response_id = version.response_id
           AND other_ranges IS DISTINCT FROM nullif(version.ranges, outcome_ranges)",
    )
    .bind(responses)
    .bind(ranges)
    .execute(transaction)
    .await?;
    Ok(())
}

/// A correction, as the API writes it.
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = Correction)]
pub(crate) struct CorrectionView {
    /// Its identifier.
    id: CorrectionId,
    /// The response it corrects.
    response: ResponseToMarkId,
    /// The outcome whose score it replaced.
    outcome: String,
    /// The score it gave the outcome.
    #[schema(value_type = f64)]
    value: Value,
    /// The range of each outcome of the response, by its identifier, in the
    /// version of the item that it was given in.
    #[schema(value_type = BTreeMap<String, ValueRange>)]
    ranges: OutcomeRanges,
    /// Why.
    reason: String,
    /// Who gave it: the identifier of a staff member or of a platform
    /// credential.
    corrected_by: String,
    /// When.
    #[serde(with = "time::serde::rfc3339")]
    corrected_at: OffsetDateTime,
    /// The ranges in the version that scores the response, where a rescoring
    /// has put one in place since that gives others: the correction counts
    /// again once a version gives those it was given in.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(value_type = BTreeMap<String, ValueRange>, required = false, nullable = false)]
    other_ranges: Option<OutcomeRanges>,
}

impl From<Correction> for CorrectionView {
    fn from(correction: Correction) -> Self {
        Self {
            id: correction.id,
            response: correction.response,
            value: number(&correction.value),
            ranges: correction.ranges,
            outcome: correction.outcome,
            reason: correction.reason,
            corrected_by: correction.corrected_by.to_string(),
            corrected_at: correction.corrected_at,
            other_ranges: correction.other_ranges,
        }
    }
}

/// A request to correct a score.
#[derive(Debug, ToSchema)]
struct CorrectScore {
    /// The outcome whose score is replaced, by its identifier, one of the
    /// response's outcomes.
    #[schema(min_length = 1, max_length = 1024)]
    outcome: String,
    /// The score that replaces it: a number of the outcome's type within its
    /// range, other than the score the outcome has.
    #[schema(value_type = f64)]
    value: Value,
    /// Why, of 1 to 2,000 characters, none a control character but tabs and
    /// line breaks.
    #[schema(min_length = 1, max_length = 2000)]
    reason: String,
}

/// Reads why a score is changed.
pub(crate) fn reason(value: &Value) -> Result<String, String> {
    member::lines(value, MAX_REASON_CHARACTERS)
}

impl CorrectScore {
    /// The request `members` hold.
    fn read(mut members: Members<ApiError>) -> Result<Self, ApiError> {
        let outcome = members.required("outcome", member::string);
        let value = members.required("value", |value| Ok(value.clone()));
        let reason = members.required("reason", reason);
        members.finish(
            outcome
                .zip(value)
                .zip(reason)
                .map(|((outcome, value), reason)| Self {
                    outcome,
                    value,
                    reason,
                }),
        )
    }
}

#[utoipa::path(
    post,
    path = "/responses/{response}/corrections",
    operation_id = "correct_score",
    tag = "marking",
    summary = "Correct a score of a settled response",
    description = "Replaces the score of an outcome of a settled response, with a reason: the kernel's result gains a \
                   revision with it, at once or, where the kernel does not answer, as soon as it does, and the \
                   response's marks stay as they were recorded. A candidate whose results are released reads the \
                   corrected score. It is made on the marks and the corrections as they were read, by their entity \
                   tag.",
    params(("response" = ResponseToMarkId, Path, description = "The response, settled"), IdempotencyKey, IfMatch),
    request_body(content = CorrectScore, content_type = "application/json"),
    responses(
        (status = 201, description = "The correction", body = CorrectionView, headers(
            ("Location" = String, description = "The path of the marks of the response, whose corrections list it"),
        )),
        (status = 409, description = "The response awaits a mark, as it does once a rescoring has given an outcome another range than its marks were given in, or the kernel does not hold its scores yet: `response_not_settled`"),
        (status = 422, description = "The outcome is none of the response's, the value is not of its type, outside its range, or the score it has, or the reason is missing or of a length outside its bounds: `invalid_request`"),
        KernelProblems,
    ),
    security(("staff_session" = ["results:write"]), ("platform_credential" = ["results:write"])),
)]
pub(crate) async fn correct(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    key: IdempotencyKey,
    if_match: IfMatch,
    named: Result<PathId<ResponseToMarkId>, ApiError>,
    members: Members<ApiError>,
) -> Result<Created<CorrectionView>, ApiError> {
    let PathId(response) = named?;
    let once = key.of(members.fingerprint("correct a score", &[response.uuid().as_bytes()]));
    let request = CorrectScore::read(members)?;
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let client = kernel::authorized(&state, organization, actor, Scope::ResultsWrite).await?;
    let correction = if let Some(earlier) = once.earlier(state.pool(), organization).await? {
        recorded(&earlier)?
    } else {
        let asked = (response, request, &if_match);
        give(&state, &client, &authenticated, &once, asked).await?
    };
    settlements::send_at_once(&state, organization, response).await;
    let mut transaction = organization_transaction(state.pool(), organization).await?;
    let corrections = list(&mut transaction, &[response]).await?;
    transaction.commit().await?;
    corrections
        .into_iter()
        .find(|given| given.id == correction)
        .map(|given| {
            let read_at = format!("/v1/responses/{response}/marks");
            created(read_at, CorrectionView::from(given))
        })
        .ok_or_else(|| unknown(response))
}

/// Corrects `response`, as `if_match` names what it was read as, as `request`
/// asks, for the request `once` identifies, and returns the correction.
async fn give(
    state: &ApiState,
    client: &Client,
    authenticated: &Authenticated,
    once: &Once,
    (response, request, if_match): (ResponseToMarkId, CorrectScore, &IfMatch),
) -> Result<CorrectionId, ApiError> {
    let organization = authenticated.organization();
    let corrected_by = authenticated.staff_actor();
    let mut transaction = organization_transaction(state.pool(), organization).await?;
    let held = super::load(&mut transaction, response).await?;
    let held = held.ok_or_else(|| unknown(response))?;
    let examination = examinations::load(&mut transaction, held.examination)
        .await?
        .ok_or_else(|| unknown(response))?;
    transaction.commit().await?;
    if !held.outcomes.contains(&request.outcome) {
        return Err(refused("outcome", "is none of the outcomes marked"));
    }
    let (_, described) = described_item(state, client, organization, &held).await?;
    let declared = markable(&described, &request.outcome).ok_or_else(|| {
        ApiError::internal(
            "an outcome marked is not a single float or integer",
            [
                ("outcome", json!(request.outcome)),
                ("response", json!(response)),
            ],
        )
    })?;
    let value = outcome_value(declared, declared.into(), &request.value)
        .map_err(|detail| refused("value", &detail))?;
    let ranges = ranges_of(&described, &held.outcomes);
    change_once(
        &state.database,
        organization,
        authenticated.actor(),
        Access::Scope(Scope::ResultsWrite),
        once,
        async |transaction| {
            let locked = super::lock(transaction, response).await?;
            let locked = locked.ok_or_else(|| unknown(response))?;
            let given = Given::load(transaction, response).await?;
            if locked.state != ResponseState::Settled || !given.is_in(&ranges) {
                return Err(ApiError::new(
                    Code::ResponseNotSettled,
                    format!("the response {response} awaits a mark, or the kernel its scores"),
                ));
            }
            if_match.check(&given.entity_tag())?;
            let scores = given.scores(examination.settings.marking);
            let has = scores.get(&request.outcome).and_then(QtiValue::number);
            if has == value.number() {
                return Err(refused("value", "is the score the outcome has"));
            }
            let correction = Correction {
                id: CorrectionId::generate(),
                response,
                corrected_by,
                outcome: request.outcome,
                value,
                ranges,
                reason: request.reason,
                corrected_at: read_time(&mut *transaction).await?,
                other_ranges: None,
            };
            insert(transaction, organization, &correction).await?;
            super::update_state(transaction, response, ResponseState::Settling).await?;
            let record = AuditRecord::new("score.correct", &response);
            Ok((
                correction.id.to_string(),
                Changed::recorded(correction.id, record),
            ))
        },
        async |_, correction| recorded(&correction),
    )
    .await
}

/// The refusal of the member `member`.
fn refused(member: &str, detail: &str) -> ApiError {
    let field = InvalidField::new(json_pointer(&[member]), detail.to_owned());
    provatia_api::RequestError::Invalid(vec![field]).into()
}

/// The refusal of the response `response`, which is not held.
fn unknown(response: ResponseToMarkId) -> ApiError {
    ApiError::not_found(format!("no response is {response}"))
}
