//! Corrections: a score that replaces the one the kernel holds for an
//! outcome of a settled response, with who gave it and why; the marks of the
//! response stay as they were recorded.
//!
//! The kernel is asked to take the score before the correction is recorded
//! here. A correction is pending meanwhile, so that when the kernel took the
//! score and the answer, or the commit, was lost, the queue's worker records
//! it. A response has one pending correction at most, and a correction gives
//! another score than the outcome has, so the kernel has taken a pending one
//! exactly when the outcome has its score. The module owns the table
//! `corrections`.

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use provatia_api::{InvalidField, Members, json_pointer, member};
use provatia_kernel_client::{Client, OutcomeScore, QtiValue, RequestError, SupplyScores};
use provatia_service::sealing::SealingKeys;
use serde::Serialize;
use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use super::marks::endpoints::{markable, number, outcome_value, scored_item};
use super::{HeldResponse, ResponseState};
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, change_once};
use crate::api::idempotency::{IdempotencyKey, recorded};
use crate::api::kernel;
use crate::api::path_id::PathId;
use crate::api::problem::{
    ApiError, Code, JsonProblems, KernelProblems, Problem, ResultsWriteChangeProblems,
};
use crate::cohort_scoring;
use crate::database::organization_transaction;
use crate::id::{CorrectionId, OrganizationId, ResponseToMarkId};
use crate::kernel::{Kernel, SETTLING_TIME, TenantError, unless_refused};
use crate::queue::{self, Kind};
use crate::records::event_type::EventType;
use crate::records::{self, Actor, AuditRecord, StaffActor};
use crate::state::ApiState;
use crate::text::bounded_lines;

/// The characters a correction's reason holds at most.
pub const MAX_REASON_CHARACTERS: usize = 2_000;

/// A correction to insert.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NewCorrection<'a> {
    /// The response it corrects.
    pub response: ResponseToMarkId,
    /// Who gives it.
    pub corrector: StaffActor,
    /// The outcome whose score it replaces.
    pub outcome: &'a str,
    /// The score, in the JSON binding of QTI values.
    pub value: &'a QtiValue,
    /// Why.
    pub reason: &'a str,
}

/// A correction.
#[derive(Debug, Clone, PartialEq)]
pub struct Correction {
    /// Its identifier.
    pub id: CorrectionId,
    /// The response it corrects.
    pub response: ResponseToMarkId,
    /// Who gave it.
    pub corrector: StaffActor,
    /// The outcome whose score it replaces.
    pub outcome: String,
    /// The score, in the JSON binding of QTI values.
    pub value: QtiValue,
    /// Why.
    pub reason: String,
    /// When it was given.
    pub recorded_at: OffsetDateTime,
}

/// The columns of a correction, as [`Correction::read`] reads them.
type Row = (
    Uuid,
    Uuid,
    String,
    Uuid,
    String,
    Value,
    String,
    OffsetDateTime,
);

/// The columns of [`Row`], in its order.
macro_rules! correction_columns {
    () => {
        "correction_id, response_id, corrector, corrector_id, outcome, value, reason, recorded_at"
    };
}

impl Correction {
    /// Whether the correction is what `given` asks for.
    #[must_use]
    pub fn repeats(&self, given: &NewCorrection<'_>) -> bool {
        self.response == given.response
            && self.corrector == given.corrector
            && self.outcome == given.outcome
            && self.value.number() == given.value.number()
            && self.reason == given.reason
    }

    /// The correction `row` holds.
    fn read(
        (id, response, corrector, corrector_id, outcome, value, reason, recorded_at): Row,
    ) -> Result<Self, sqlx::Error> {
        Ok(Self {
            id: CorrectionId::from(id),
            response: ResponseToMarkId::from(response),
            corrector: StaffActor::read(&corrector, corrector_id)?,
            outcome,
            value: QtiValue(value),
            reason,
            recorded_at,
        })
    }
}

/// Inserts `correction` as pending in the organisation `transaction` acts
/// for, and returns its identifier.
///
/// # Errors
///
/// Returns the database's error, a second pending correction of one
/// response included.
pub async fn insert_pending(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    correction: &NewCorrection<'_>,
) -> Result<CorrectionId, sqlx::Error> {
    let id = CorrectionId::generate();
    let given_at = OffsetDateTime::now_utc();
    sqlx::query(
        "INSERT INTO corrections
           (organization_id, correction_id, response_id, corrector, corrector_id, outcome,
            value, reason, pending, recorded_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, true, $9)",
    )
    .bind(organization.uuid())
    .bind(id.uuid())
    .bind(correction.response.uuid())
    .bind(correction.corrector.kind())
    .bind(correction.corrector.uuid())
    .bind(correction.outcome)
    .bind(&correction.value.0)
    .bind(correction.reason)
    .bind(given_at)
    .execute(&mut *transaction)
    .await?;
    queue::insert(transaction, Kind::Corrections, given_at + SETTLING_TIME).await?;
    Ok(id)
}

/// When the first of the pending corrections of the organisation `transaction`
/// acts for is to be settled, or `None` when it has none.
///
/// # Errors
///
/// Returns the database's error.
pub async fn load_due(
    transaction: &mut PgConnection,
) -> Result<Option<OffsetDateTime>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT min(recorded_at) + make_interval(secs => $1) FROM corrections WHERE pending",
    )
    .bind(SETTLING_TIME.as_seconds_f64())
    .fetch_one(transaction)
    .await
}

/// The recorded corrections of `responses`, in the order they were given.
///
/// # Errors
///
/// Returns the database's error.
pub async fn list(
    transaction: &mut PgConnection,
    responses: &[ResponseToMarkId],
) -> Result<Vec<Correction>, sqlx::Error> {
    let responses: Vec<Uuid> = responses.iter().map(|response| response.uuid()).collect();
    let rows: Vec<Row> = sqlx::query_as(concat!(
        "SELECT ",
        correction_columns!(),
        " FROM corrections WHERE response_id = ANY($1) AND NOT pending ORDER BY correction_id"
    ))
    .bind(&responses)
    .fetch_all(transaction)
    .await?;
    rows.into_iter().map(Correction::read).collect()
}

/// The pending correction of `response`, if it has one.
///
/// # Errors
///
/// Returns the database's error.
pub async fn load_pending(
    transaction: &mut PgConnection,
    response: ResponseToMarkId,
) -> Result<Option<Correction>, sqlx::Error> {
    let row: Option<Row> = sqlx::query_as(concat!(
        "SELECT ",
        correction_columns!(),
        " FROM corrections WHERE response_id = $1 AND pending"
    ))
    .bind(response.uuid())
    .fetch_optional(transaction)
    .await?;
    row.map(Correction::read).transpose()
}

/// Makes the pending correction `correction` one given now, as a request
/// that asks the kernel for it again does, so that it is settled no earlier
/// than one first asked for now.
///
/// # Errors
///
/// Returns the database's error.
pub async fn update_recorded_at(
    transaction: &mut PgConnection,
    correction: CorrectionId,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE corrections SET recorded_at = $2 WHERE correction_id = $1 AND pending")
        .bind(correction.uuid())
        .bind(OffsetDateTime::now_utc())
        .execute(transaction)
        .await?;
    Ok(())
}

/// Records the pending correction `correction`, and whether it was pending.
///
/// # Errors
///
/// Returns the database's error.
pub async fn update_pending(
    transaction: &mut PgConnection,
    correction: CorrectionId,
) -> Result<bool, sqlx::Error> {
    let recorded =
        sqlx::query("UPDATE corrections SET pending = false WHERE correction_id = $1 AND pending")
            .bind(correction.uuid())
            .execute(transaction)
            .await?;
    Ok(recorded.rows_affected() == 1)
}

/// Deletes the correction `correction` when it is pending.
///
/// # Errors
///
/// Returns the database's error.
pub async fn delete_pending(
    transaction: &mut PgConnection,
    correction: CorrectionId,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM corrections WHERE correction_id = $1 AND pending")
        .bind(correction.uuid())
        .execute(transaction)
        .await?;
    Ok(())
}

/// Has the kernel take the score `value` for `outcome` of `response`, as the
/// pending correction `correction`, whose identifier is the request's
/// idempotency key, so that the correction asked for again adds no revision.
///
/// # Errors
///
/// Returns the kernel's refusal, or the failure of the request.
pub async fn supply(
    client: &Client,
    response: &HeldResponse,
    correction: CorrectionId,
    (outcome, value): (&str, &QtiValue),
) -> Result<(), RequestError> {
    client
        .supply_external_scores(
            &response.attempt,
            &SupplyScores {
                scorer: &response.id.to_string(),
                scores: &[OutcomeScore {
                    key: Some(&response.key),
                    outcome,
                    value,
                }],
            },
            &correction.to_string(),
        )
        .await
        .map(|_| ())
}

/// Settles each pending correction of `organization` given
/// [`SETTLING_TIME`] ago or earlier, whose request is no longer at work,
/// with a client of its tenant from `kernel`, whose API credential opens
/// with `key`: one the kernel has taken is recorded with who gave it, and
/// one it has not is deleted. One whose response the kernel refuses to read
/// is logged, and tried again by the next run.
///
/// # Errors
///
/// Returns the failure of the database, of the credential, or of the
/// kernel itself, which would fail every correction.
pub async fn settle_each(
    pool: &PgPool,
    kernel: &Kernel,
    key: &SealingKeys,
    organization: OrganizationId,
) -> Result<(), TenantError> {
    let given_by = OffsetDateTime::now_utc() - SETTLING_TIME;
    let mut transaction = organization_transaction(pool, organization).await?;
    let mut pending = list_pending(&mut transaction).await?;
    transaction.commit().await?;
    pending.retain(|correction| correction.recorded_at <= given_by);
    if pending.is_empty() {
        return Ok(());
    }
    let client = kernel.client(pool, key, organization).await?;
    for correction in &pending {
        let done = settle(pool, &client, organization, correction).await;
        unless_refused(
            done,
            "the kernel refused to settle a correction, which the next run tries again",
            ("response", json!(correction.response.to_string())),
        )?;
    }
    Ok(())
}

/// The pending corrections of the organisation `transaction` acts for, in
/// the order they were given.
async fn list_pending(transaction: &mut PgConnection) -> Result<Vec<Correction>, sqlx::Error> {
    let rows: Vec<Row> = sqlx::query_as(concat!(
        "SELECT ",
        correction_columns!(),
        " FROM corrections WHERE pending ORDER BY correction_id"
    ))
    .fetch_all(transaction)
    .await?;
    rows.into_iter().map(Correction::read).collect()
}

/// Records `correction` with who gave it when the kernel has taken its
/// score, and deletes it otherwise.
async fn settle(
    pool: &PgPool,
    client: &Client,
    organization: OrganizationId,
    correction: &Correction,
) -> Result<(), TenantError> {
    let mut transaction = organization_transaction(pool, organization).await?;
    let held = super::load(&mut transaction, correction.response).await?;
    transaction.commit().await?;
    let Some(held) = held else {
        // Erased, and the correction with it.
        return Ok(());
    };
    let item = client.get_item_scores(&held.attempt, &held.key).await?;
    let taken = item.outcomes.iter().any(|(outcome, score)| {
        outcome.as_str() == correction.outcome && score.number() == correction.value.number()
    });
    let mut transaction = organization_transaction(pool, organization).await?;
    super::lock(&mut transaction, held.id).await?;
    let pending = load_pending(&mut transaction, held.id).await?;
    if pending.as_ref() != Some(correction) {
        // Recorded meanwhile, or asked of the kernel again, by a request.
        return Ok(());
    }
    if taken {
        update_pending(&mut transaction, correction.id).await?;
        cohort_scoring::make_due(&mut transaction, &[held.examination]).await?;
        records::write(
            &mut transaction,
            organization,
            Actor::from_staff(correction.corrector),
            &[AuditRecord::new("score.correct", &held.id)],
            &[held.event(EventType::ScoreCorrected, ResponseState::Settled)],
        )
        .await?;
    } else {
        delete_pending(&mut transaction, correction.id).await?;
    }
    transaction.commit().await?;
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
    /// Why.
    reason: String,
    /// Who gave it: the identifier of a staff member or of a platform
    /// credential.
    corrected_by: String,
    /// When.
    #[serde(with = "time::serde::rfc3339")]
    corrected_at: OffsetDateTime,
}

impl From<Correction> for CorrectionView {
    fn from(correction: Correction) -> Self {
        Self {
            id: correction.id,
            response: correction.response,
            value: number(&correction.value),
            outcome: correction.outcome,
            reason: correction.reason,
            corrected_by: correction.corrector.to_string(),
            corrected_at: correction.recorded_at,
        }
    }
}

/// A request to correct a score.
#[derive(Debug, ToSchema)]
pub(crate) struct CorrectScore {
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

impl CorrectScore {
    /// The request `members` hold.
    fn read(mut members: Members<ApiError>) -> Result<Self, ApiError> {
        let outcome = members.required("outcome", member::string);
        let value = members.required("value", |value| Ok(value.clone()));
        let reason = members.required("reason", |value| {
            bounded_lines(&member::string(value)?, MAX_REASON_CHARACTERS)
                .map_err(|error| error.to_string())
        });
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
                   revision with it, and the response's marks stay as they were recorded. A candidate whose results \
                   are released reads the corrected score. A correction repeated after a failure adds no revision. \
                   While the kernel has not answered for a correction of the response, another is answered with \
                   `kernel_unavailable`.",
    params(("response" = ResponseToMarkId, Path, description = "The response, settled"), IdempotencyKey),
    request_body(content = CorrectScore, content_type = "application/json"),
    responses(
        (status = 201, description = "The correction", body = CorrectionView),
        (status = 400, description = "The path or the body cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        ResultsWriteChangeProblems,
        (status = 404, description = "No response of the organisation has the identifier, or it names another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The response is not settled: `response_not_settled`", body = Problem, content_type = "application/problem+json"),
        JsonProblems,
        (status = 422, description = "The outcome is none of the response's, the value is not of its type, outside its range, or the score it has, or the reason is missing or of a length outside its bounds: `invalid_request`; or the `Idempotency-Key` header is invalid: `invalid_request`, or names another request: `idempotency_key_reused`", body = Problem, content_type = "application/problem+json"),
        KernelProblems,
    ),
    security(("staff_session" = ["results:write"]), ("platform_credential" = ["results:write"])),
)]
pub(crate) async fn correct(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    key: IdempotencyKey,
    named: Result<PathId<ResponseToMarkId>, ApiError>,
    members: Members<ApiError>,
) -> Result<(StatusCode, Json<CorrectionView>), ApiError> {
    let PathId(response) = named?;
    let once = key.of(members.fingerprint("correct a score", &[response.uuid().as_bytes()]));
    let request = CorrectScore::read(members)?;
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let pool = state.pool();
    let client = kernel::authorized(&state, organization, actor, Scope::ResultsWrite).await?;
    if let Some(correction) = once.earlier(pool, organization).await? {
        let mut transaction = organization_transaction(pool, organization).await?;
        let answer = answer(&mut transaction, response, recorded(&correction)?).await?;
        transaction.commit().await?;
        return Ok(answer);
    }
    let corrector = authenticated.staff_actor();
    let asked = match prepare(
        &state,
        &client,
        organization,
        (response, corrector),
        &request,
    )
    .await?
    {
        Ok(asked) => asked,
        Err(recorded) => return Ok((StatusCode::CREATED, Json(recorded.into()))),
    };
    ask(&state, &client, organization, &asked, &request.outcome).await?;
    change_once(
        &state.database,
        organization,
        actor,
        Access::Scope(Scope::ResultsWrite),
        &once,
        async |transaction| {
            super::lock(transaction, response).await?;
            let newly = update_pending(transaction, asked.correction).await?;
            let answer = answer(transaction, response, asked.correction).await?;
            let changed = if newly {
                let examination = asked.held.examination;
                cohort_scoring::make_due(transaction, &[examination]).await?;
                let event = asked
                    .held
                    .event(EventType::ScoreCorrected, ResponseState::Settled);
                let record = AuditRecord::new("score.correct", &response);
                Changed::new(answer, record, vec![event])
            } else {
                // The queue, or the same request sent twice, recorded it.
                Changed::unchanged(answer)
            };
            Ok((asked.correction.to_string(), changed))
        },
        async |transaction, correction| answer(transaction, response, recorded(&correction)?).await,
    )
    .await
}

/// The answer that holds the recorded correction `correction` of
/// `response`.
async fn answer(
    transaction: &mut PgConnection,
    response: ResponseToMarkId,
    correction: CorrectionId,
) -> Result<(StatusCode, Json<CorrectionView>), ApiError> {
    list(transaction, &[response])
        .await?
        .into_iter()
        .find(|given| given.id == correction)
        .map(|given| (StatusCode::CREATED, Json(given.into())))
        .ok_or_else(|| ApiError::not_found(format!("no correction is {correction}")))
}

/// A pending correction the kernel is to be asked for.
struct Asked {
    /// The correction.
    correction: CorrectionId,
    /// The response it corrects.
    held: HeldResponse,
    /// The score it gives.
    value: QtiValue,
}

/// Makes the correction of `response` by `corrector` that `request` asks
/// for pending, once it is one the response takes, or returns it as it is
/// recorded already.
async fn prepare(
    state: &ApiState,
    client: &Client,
    organization: OrganizationId,
    (response, corrector): (ResponseToMarkId, StaffActor),
    request: &CorrectScore,
) -> Result<Result<Asked, Correction>, ApiError> {
    loop {
        let (held, corrected) = settled(state, organization, response).await?;
        if !held.outcomes.contains(&request.outcome) {
            return Err(refused(
                "outcome",
                "is none of the outcomes marked".to_owned(),
            ));
        }
        let (value, score) = checked(state, client, organization, &held, request).await?;
        let given = NewCorrection {
            response,
            corrector,
            outcome: &request.outcome,
            value: &value,
            reason: &request.reason,
        };
        match make_pending(state, organization, &given, (score, corrected)).await? {
            Pending::Asked(correction) => {
                return Ok(Ok(Asked {
                    correction,
                    held,
                    value,
                }));
            }
            Pending::Recorded(correction) => return Ok(Err(correction)),
            Pending::Corrected => {}
        }
    }
}

/// Has the kernel take the score `asked` gives `outcome`. A refusal says
/// that it did not, so the correction is deleted; no answer leaves it
/// pending, for the queue to settle.
async fn ask(
    state: &ApiState,
    client: &Client,
    organization: OrganizationId,
    asked: &Asked,
    outcome: &str,
) -> Result<(), ApiError> {
    let score = (outcome, &asked.value);
    let supplied = supply(client, &asked.held, asked.correction, score).await;
    let Err(error) = supplied else {
        return Ok(());
    };
    if error.is_refusal() {
        let mut transaction = organization_transaction(state.pool(), organization).await?;
        delete_pending(&mut transaction, asked.correction).await?;
        transaction.commit().await?;
    }
    Err(kernel::failure(&error))
}

/// The refusal of the member `member`.
fn refused(member: &str, detail: String) -> ApiError {
    provatia_api::RequestError::Invalid(vec![InvalidField::new(json_pointer(&[member]), detail)])
        .into()
}

/// The settled response `response` of `organization`, and how many
/// corrections of it are recorded; 409 when it awaits a mark.
async fn settled(
    state: &ApiState,
    organization: OrganizationId,
    response: ResponseToMarkId,
) -> Result<(HeldResponse, usize), ApiError> {
    let mut transaction = organization_transaction(state.pool(), organization).await?;
    let held = super::load(&mut transaction, response).await?;
    let corrected = list(&mut transaction, &[response]).await?.len();
    transaction.commit().await?;
    let held = held.ok_or_else(|| ApiError::not_found(format!("no response is {response}")))?;
    if held.state == ResponseState::Settled {
        Ok((held, corrected))
    } else {
        Err(ApiError::new(
            Code::ResponseNotSettled,
            format!("the response {response} awaits a mark"),
        ))
    }
}

/// The value `request` gives its outcome of `held`, of the type and within
/// the range the version of the item that scored it declares, and the score
/// the outcome has now.
async fn checked(
    state: &ApiState,
    client: &Client,
    organization: OrganizationId,
    held: &HeldResponse,
    request: &CorrectScore,
) -> Result<(QtiValue, Option<f64>), ApiError> {
    let (item, described) = scored_item(state, client, organization, held).await?;
    let declared = markable(&described, &request.outcome).ok_or_else(|| {
        ApiError::internal(
            "an outcome marked is not a single float or integer",
            [
                ("outcome", json!(request.outcome)),
                ("response", json!(held.id)),
            ],
        )
    })?;
    let value =
        outcome_value(declared, &request.value).map_err(|detail| refused("value", detail))?;
    let score = item
        .outcomes
        .iter()
        .find(|(outcome, _)| outcome.as_str() == request.outcome)
        .and_then(|(_, score)| score.number());
    Ok((value, score))
}

/// Where a correction stands before the kernel is asked.
enum Pending {
    /// It is pending under this identifier.
    Asked(CorrectionId),
    /// It is recorded already, by the queue after an earlier request failed.
    Recorded(Correction),
    /// Another correction was recorded since the score was read, which is to
    /// be read again.
    Corrected,
}

/// Makes the correction `given` pending, or finds it as an earlier request
/// that failed left it. `read` is the score the outcome had once as many
/// corrections of the response were recorded.
///
/// # Errors
///
/// Refuses a value that is the score the outcome has, and a correction
/// while another of the response is pending.
async fn make_pending(
    state: &ApiState,
    organization: OrganizationId,
    given: &NewCorrection<'_>,
    read: (Option<f64>, usize),
) -> Result<Pending, ApiError> {
    let (score, corrected) = read;
    let mut transaction = organization_transaction(state.pool(), organization).await?;
    super::lock(&mut transaction, given.response).await?;
    let recorded = list(&mut transaction, &[given.response]).await?;
    if recorded.len() != corrected {
        return Ok(Pending::Corrected);
    }
    if let Some(earlier) = load_pending(&mut transaction, given.response).await? {
        if !earlier.repeats(given) {
            return Err(ApiError::new(
                Code::KernelUnavailable,
                format!(
                    "the kernel has not answered for another correction of the response; the \
                     request may be repeated in {} minutes",
                    SETTLING_TIME.whole_minutes()
                ),
            ));
        }
        update_recorded_at(&mut transaction, earlier.id).await?;
        transaction.commit().await?;
        return Ok(Pending::Asked(earlier.id));
    }
    if given.value.number() == score {
        return recorded
            .into_iter()
            .rfind(|last| last.outcome == given.outcome)
            .filter(|last| last.repeats(given))
            .map(Pending::Recorded)
            .ok_or_else(|| refused("value", "is the score the outcome has".to_owned()));
    }
    let asked = insert_pending(&mut transaction, organization, given).await?;
    transaction.commit().await?;
    Ok(Pending::Asked(asked))
}
