//! Where an examination's cohort scores stand, as a request with
//! `results:read` reads it, and their computation again on request, with
//! `results:write` (`specs/platform/cohort-scoring` "Last computation
//! reported" and "Computing again on request").

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use provatia_api::fingerprint;
use serde::Serialize;
use sqlx::PgConnection;
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::computation::Refusal;
use super::{LastComputation, Standing};
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, act_once};
use crate::api::idempotency::IdempotencyKey;
use crate::api::path_id::PathId;
use crate::api::problem::{ApiError, Code, Problem, ResultsWriteChangeProblems, ServiceProblems};
use crate::examinations::endpoints::unknown;
use crate::examinations::{self, Examination, ExaminationState};
use crate::id::ExaminationId;
use crate::marking;
use crate::records::AuditRecord;
use crate::state::ApiState;

/// Where the cohort scores of an examination stand.
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = CohortScoring)]
pub(crate) struct CohortScoringView {
    /// Whether a computation is due or at work.
    computing: bool,
    /// The last computation, since the cohort scores last changed; absent
    /// before the first has ended.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    last_computation: Option<LastComputationView>,
}

/// The last computation of an examination's cohort scores.
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = LastCohortComputation)]
struct LastComputationView {
    /// When it ended.
    #[serde(with = "time::serde::rfc3339")]
    ended_at: OffsetDateTime,
    /// Why it wrote no score, when it was refused; it wrote every score
    /// otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    refusal: Option<RefusalView>,
}

/// Why a computation of cohort scores wrote no score.
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = CohortScoringRefusal)]
struct RefusalView {
    /// The code.
    code: Refusal,
    /// With `item_parameters_missing`: the item, by its identifier in the
    /// test.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    item: Option<String>,
    /// With `source_missing` and `score_out_of_range`: the attempt.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(value_type = crate::id::AttemptId, required = false)]
    attempt: Option<String>,
}

impl From<Standing> for CohortScoringView {
    fn from(standing: Standing) -> Self {
        Self {
            computing: standing.due,
            last_computation: standing.last.map(LastComputationView::from),
        }
    }
}

impl From<LastComputation> for LastComputationView {
    fn from(last: LastComputation) -> Self {
        Self {
            ended_at: last.ended_at,
            refusal: last.refused.map(|refused| RefusalView {
                code: refused.refusal,
                item: refused.item,
                attempt: refused.attempt.map(|attempt| attempt.as_str().to_owned()),
            }),
        }
    }
}

/// Where the cohort scores of `examination`, of the organisation
/// `transaction` acts for, stand; `None` when it states none.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn view(
    transaction: &mut PgConnection,
    examination: &Examination,
) -> Result<Option<CohortScoringView>, sqlx::Error> {
    if examination.cohort_scores.is_empty() {
        return Ok(None);
    }
    let mut standing = super::list(transaction, &[examination.id]).await?;
    Ok(Some(
        standing.remove(&examination.id).unwrap_or_default().into(),
    ))
}

#[utoipa::path(
    post,
    path = "/examinations/{examination}/cohort-scoring",
    operation_id = "compute_cohort_scores",
    tag = "results",
    summary = "Compute cohort scores again",
    description = "Has the cohort scores of a closed examination computed again over its completed attempts, in the \
                   background, as after a correction of their settings; each attempt whose result holds another \
                   value gains a revision. The answer says that a computation is due, and `last_computation` says \
                   how it ended once it has.",
    params(("examination" = ExaminationId, Path, description = "The examination, closed"), IdempotencyKey),
    responses(
        (status = 202, description = "A computation is due", body = CohortScoringView),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        ResultsWriteChangeProblems,
        (status = 404, description = "No examination of the organisation has the identifier, or it names another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The examination is not closed: `examination_not_closed`; an attempt awaits a mark, which `attempts` names: `result_not_final`; a computation of its cohort scores is at work: `cohort_scoring_in_progress`; or it states no cohort scores: `no_cohort_scores`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The `Idempotency-Key` header is invalid: `invalid_request`, or names another request: `idempotency_key_reused`", body = Problem, content_type = "application/problem+json"),
        ServiceProblems,
    ),
    security(("staff_session" = ["results:write"]), ("platform_credential" = ["results:write"])),
)]
pub(crate) async fn compute(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    key: IdempotencyKey,
    PathId(examination): PathId<ExaminationId>,
) -> Result<(StatusCode, Json<CohortScoringView>), ApiError> {
    let once = key.of(fingerprint(
        "compute cohort scores",
        &[examination.uuid().as_bytes()],
    ));
    let viewed = async |transaction: &mut PgConnection| {
        let found = examinations::load(transaction, examination)
            .await?
            .ok_or_else(|| unknown(examination))?;
        let view = view(transaction, &found).await?;
        Ok::<_, ApiError>(view.unwrap_or(CohortScoringView {
            computing: false,
            last_computation: None,
        }))
    };
    let computing = act_once(
        &state.database,
        authenticated.organization(),
        authenticated.actor(),
        Access::Scope(Scope::ResultsWrite),
        &once,
        examination.to_string(),
        async |transaction| {
            let locked = examinations::lock(transaction, examination)
                .await?
                .ok_or_else(|| unknown(examination))?;
            refuse(transaction, &locked).await?;
            super::make_due(transaction, &[examination]).await?;
            let record = AuditRecord::new("examination.compute_cohort_scores", &examination);
            Ok(Changed::recorded(viewed(transaction).await?, record))
        },
        async |transaction| viewed(transaction).await,
    )
    .await?;
    Ok((StatusCode::ACCEPTED, Json(computing)))
}

/// Refuses to compute again the cohort scores of `examination`, which
/// `transaction` has locked, unless it is closed, states some, has no
/// attempt that awaits a mark, and no computation of it is at work.
async fn refuse(transaction: &mut PgConnection, examination: &Examination) -> Result<(), ApiError> {
    let id = examination.id;
    if examination.state != ExaminationState::Closed {
        return Err(ApiError::new(
            Code::ExaminationNotClosed,
            format!("the examination {id} is not closed"),
        ));
    }
    if examination.cohort_scores.is_empty() {
        return Err(ApiError::new(
            Code::NoCohortScores,
            format!("the examination {id} states no cohort scores"),
        ));
    }
    let standing = super::list(transaction, &[id]).await?;
    if standing.get(&id).is_some_and(|standing| standing.running) {
        return Err(ApiError::new(
            Code::CohortScoringInProgress,
            format!("a computation of the cohort scores of the examination {id} is at work"),
        ));
    }
    let marked = marking::list_attempts_awaiting_marks(transaction, id, None).await?;
    if !marked.is_empty() {
        return Err(ApiError::new(
            Code::ResultNotFinal,
            format!(
                "{} attempts of the examination {id} await a mark, which attempts names",
                marked.len()
            ),
        )
        .with_attempts(marked));
    }
    Ok(())
}
