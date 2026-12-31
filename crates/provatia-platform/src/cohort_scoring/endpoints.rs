//! Where an examination's cohort scores stand, as a request with
//! `results:read` reads it, and their computation again on request, with
//! `results:write` (`specs/platform/cohort-scoring` "Last computation
//! reported" and "Computing again on request").

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use provatia_api::{InvalidField, Members, RequestError, fingerprint};
use serde::Serialize;
use sqlx::PgConnection;
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::computation::{Refusal, Refused};
use super::scales::{self, CohortScale};
use super::{Compared, LastComputation, standing_scale};
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, act_once};
use crate::api::idempotency::IdempotencyKey;
use crate::api::path_id::PathId;
use crate::api::problem::{ApiError, Code};
use crate::examinations::endpoints::unknown;
use crate::examinations::{self, Examination, ExaminationState, entries, withdrawals};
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
    /// The last computation, by whose scores the results count; absent before
    /// the first has ended, and once what it was computed from has changed.
    /// Once a result is released, a changed attempt has its own scores computed
    /// again by the scale of this one, which stands.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    last_computation: Option<LastComputationView>,
    /// Why the scores of an attempt that it left out, or that changed since,
    /// were refused, whose result alone awaits them.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    refused_since: Option<RefusalView>,
    /// The scales on which the results counted, in order: the one of the first
    /// release, or before it the last, and each other one computed since.
    scales: Vec<CohortScale>,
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
    /// How many candidates, none withdrawn, have a score that lay below the
    /// least or above the greatest that its outcome declares, and that was
    /// written as that, those computed since by the same scale included.
    bounded: i64,
    /// What each standardised score compares with, in the order of
    /// `cohort_scores`: none of a computation that was refused.
    compared: Vec<Compared>,
}

/// Why a computation of cohort scores wrote no score.
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = CohortScoringRefusal)]
struct RefusalView {
    /// The code.
    code: Refusal,
    /// With `source_missing`: the attempt.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(value_type = crate::id::AttemptId, required = false)]
    attempt: Option<String>,
}

impl From<LastComputation> for LastComputationView {
    fn from(last: LastComputation) -> Self {
        Self {
            ended_at: last.ended_at,
            refusal: last.refused.map(RefusalView::from),
            bounded: last.bounded,
            compared: last.compared,
        }
    }
}

impl From<Refused> for RefusalView {
    fn from(refused: Refused) -> Self {
        Self {
            code: refused.refusal,
            attempt: refused.attempt.map(|attempt| attempt.as_str().to_owned()),
        }
    }
}

/// Where the cohort scores of `examination`, of the organisation
/// `transaction` acts for, stand; `None` when it states none.
pub(crate) async fn view(
    transaction: &mut PgConnection,
    examination: &Examination,
) -> Result<Option<CohortScoringView>, sqlx::Error> {
    if examination.settings.cohort_scores.is_empty() {
        return Ok(None);
    }
    let scores = &examination.settings.cohort_scores;
    let mut standing = super::list(transaction, &[examination.id]).await?;
    let standing = standing.remove(&examination.id).unwrap_or_default();
    Ok(Some(CohortScoringView {
        computing: standing.due,
        last_computation: standing.last.map(LastComputationView::from),
        refused_since: standing.refused_since.map(RefusalView::from),
        scales: scales::list(transaction, examination.id, scores).await?,
    }))
}

/// A request to compute cohort scores again.
#[derive(Debug, Default, ToSchema)]
pub(crate) struct ComputationReason {
    /// Why, in 1 to 500 characters, none a control character but tabs and line
    /// breaks; it is required once a result is released.
    #[schema(required = false, nullable = false, min_length = 1, max_length = 500)]
    reason: Option<String>,
}

impl ComputationReason {
    /// The request `members` hold, if it has a body.
    fn read(members: Option<Members<ApiError>>) -> Result<Self, ApiError> {
        let Some(mut members) = members else {
            return Ok(Self::default());
        };
        let reason = members.optional("reason", withdrawals::reason);
        members.finish(Some(Self { reason }))
    }
}

#[utoipa::path(
    post,
    path = "/examinations/{examination}/cohort-scoring",
    operation_id = "compute_cohort_scores",
    tag = "results",
    summary = "Compute cohort scores again",
    description = "Has the cohort scores of a closed examination computed again over its completed attempts, in the \
                   background, as after a correction of their settings, and on a new scale, by which released \
                   results may change too, so that it needs a reason once one is released; each attempt whose \
                   result holds another value gains a revision. The answer says that a computation is due, and \
                   `last_computation` says how it ended once it has. A request may send no body.",
    params(("examination" = ExaminationId, Path, description = "The examination, closed"), IdempotencyKey),
    request_body(content = Option<ComputationReason>, content_type = "application/json"),
    responses(
        (status = 202, description = "A computation is due", body = CohortScoringView),
        (status = 409, description = "The examination is not closed: `examination_not_closed`; an attempt awaits a mark, which `attempts` names: `result_not_final`; an entry that is released or holds a cohort score lacks the outcome that one standardises, so that a new scale would move the scores of all others, and `attempts` names its attempt, to be given the score, or its entry withdrawn, first: `source_missing`; a computation of its cohort scores is at work: `cohort_scoring_in_progress`; or it states no cohort scores: `no_cohort_scores`"),
        (status = 422, description = "The reason is outside its bounds, or missing once a result is released: `invalid_request`"),
    ),
    security(("staff_session" = ["results:write"]), ("platform_credential" = ["results:write"])),
)]
pub(crate) async fn compute(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    key: IdempotencyKey,
    PathId(examination): PathId<ExaminationId>,
    members: Result<Option<Members<ApiError>>, ApiError>,
) -> Result<(StatusCode, Json<CohortScoringView>), ApiError> {
    let ComputationReason { reason } = ComputationReason::read(members?)?;
    let reason = reason.as_deref();
    let once = key.of(fingerprint(
        "compute cohort scores",
        &[
            examination.uuid().as_bytes(),
            reason.unwrap_or_default().as_bytes(),
        ],
    ));
    let viewed = async |transaction: &mut PgConnection| {
        let found = examinations::load(transaction, examination)
            .await?
            .ok_or_else(|| unknown(examination))?;
        let view = view(transaction, &found).await?;
        Ok::<_, ApiError>(view.unwrap_or(CohortScoringView {
            computing: false,
            last_computation: None,
            refused_since: None,
            scales: Vec::new(),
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
            let released = entries::load_first_release(transaction, examination).await?;
            if released.is_some() && reason.is_none() {
                let missing = "is required once a result is released";
                let missing = InvalidField::new("/reason", missing);
                return Err(RequestError::Invalid(vec![missing]).into());
            }
            super::make_due(transaction, &[examination]).await?;
            let asker = (authenticated.actor(), reason);
            scales::update_asker(transaction, examination, asker).await?;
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
/// attempt that awaits a mark, no computation of it is at work, and a new
/// scale would leave out nobody whom the last counted.
async fn refuse(transaction: &mut PgConnection, examination: &Examination) -> Result<(), ApiError> {
    let id = examination.id;
    if examination.state != ExaminationState::Closed {
        return Err(ApiError::new(
            Code::ExaminationNotClosed,
            format!("the examination {id} is not closed"),
        ));
    }
    if examination.settings.cohort_scores.is_empty() {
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
    refuse_leaving_out(transaction, id).await
}

/// Refuses a new scale of the cohort scores of `examination`, which
/// `transaction` has locked, while it would leave out a result that the last
/// counted, and so move those of all others (`specs/platform/cohort-scoring`
/// "New scale while a counted result lacks a score").
pub(crate) async fn refuse_leaving_out(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<(), ApiError> {
    let lacking = standing_scale::list_without_source(transaction, examination).await?;
    if lacking.is_empty() {
        return Ok(());
    }
    Err(ApiError::new(
        Code::SourceMissing,
        format!(
            "{} attempts of the examination {examination}, which attempts names and whose cohort \
             scores counted, lack the outcome that one standardises: give each its score, or \
             withdraw its entry",
            lacking.len()
        ),
    )
    .with_attempts(lacking))
}
