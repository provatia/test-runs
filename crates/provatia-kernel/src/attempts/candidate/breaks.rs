//! The breaks a candidate takes from an attempt by themselves
//! (`specs/kernel/breaks`): a suspension for the reason `break`, which its
//! candidate, a client, or the limit of the delivery ends.

use std::sync::Arc;

use axum::Json;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use provatia_api::member;
use time::Duration;
use utoipa::ToSchema;

use super::authentication::Candidate;
use crate::api::body::Members;
use crate::api::problem::{ApiError, BreakProblems, CandidateSessionTokenProblems, Code, Problem};
use crate::attempts::effects::{self, Effect};
use crate::attempts::session::{AttemptSession, Restore};
use crate::attempts::status::AttemptStatus;
use crate::attempts::trail::{self, SuspensionReason, TrailKind};
use crate::content::cache::ContentCache;
use crate::events::EventActor;
use crate::id::AttemptId;

/// A candidate's request for a break.
#[derive(Debug, ToSchema)]
struct TakeBreak {
    /// An identifier the sender chooses for the break, from 1 to 255
    /// characters; a request repeated with it starts no other.
    #[schema(min_length = 1, max_length = 255)]
    save: String,
}

impl TakeBreak {
    fn read(body: Result<Members, ApiError>) -> Result<Self, ApiError> {
        let mut members = body?;
        let save = members.required("save", member::short_string);
        members.finish(save.map(|save| Self { save }))
    }
}

/// A candidate's return from a break.
#[derive(Debug, ToSchema)]
struct ReturnFromBreak {
    /// The break to end: the `current` of the `breaks` the attempt's state
    /// carries.
    #[schema(min_length = 1, max_length = 255)]
    r#break: String,
}

impl ReturnFromBreak {
    fn read(body: Result<Members, ApiError>) -> Result<Self, ApiError> {
        let mut members = body?;
        let ended = members.required("break", member::short_string);
        members.finish(ended.map(|ended| Self { r#break: ended }))
    }
}

#[utoipa::path(
    post,
    path = "/attempts/{attempt}/break",
    operation_id = "take_break",
    tag = "candidate",
    summary = "Take a break",
    description = "Suspends the attempt in progress for a break, where its PNP document grants the candidate breaks: \
                   its time stops, and it refuses every request of the candidate but reading its state and \
                   returning. The break ends when the candidate returns, when a client resumes or suspends the \
                   attempt, or when the breaks of the attempt add up to the delivery's `break_seconds`. It carries \
                   an identifier: a request sent again with it, and one sent during a break, start no other and \
                   are answered with the attempt as it stands.",
    params(("attempt" = AttemptId, Path, description = "The attempt the candidate session token is for")),
    request_body(content = TakeBreak, content_type = "application/json"),
    responses(
        (status = 200, description = "The attempt, on a break, or as it stands for a repeated request", body = AttemptStatus),
        (status = 400, description = "The path cannot be decoded, or the body is not JSON: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "Not the attempt of the candidate session token, or an identifier of another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The breaks of the attempt have taken the time the delivery allows them, or the attempt is suspended by a client or the kernel, or completed: `breaks_used_up`, `attempt_suspended`, `attempt_not_in_progress`", body = Problem, content_type = "application/problem+json"),
        (status = 413, description = "The body is longer than the endpoint accepts, which the API conventions give: `body_too_large`", body = Problem, content_type = "application/problem+json"),
        (status = 415, description = "The body is not `application/json`: `unsupported_media_type`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The body is invalid: `invalid_request`", body = Problem, content_type = "application/problem+json"),
        BreakProblems,
    ),
    security(("candidate_session_token" = [])),
)]
pub(crate) async fn take(
    candidate: Candidate,
    State(cache): State<Arc<ContentCache>>,
    attempt: Result<Path<String>, PathRejection>,
    body: Result<Members, ApiError>,
) -> Result<Json<AttemptStatus>, ApiError> {
    let verified = candidate.verify(&cache).await?;
    let id = verified.attempt(&attempt?.0)?;
    let TakeBreak { save } = TakeBreak::read(body)?;
    let (mut transaction, mut attempt) = AttemptSession::begin(
        verified.opening,
        &cache,
        (candidate.tenant, id),
        Restore::Current,
    )
    .await?;
    attempt.require_open()?;
    if !attempt.record.breaks.granted {
        return Err(ApiError::new(
            Code::BreaksNotGranted,
            "the PNP document of the attempt grants its candidate no breaks",
        ));
    }
    // A late copy of the request may find the candidate back from the break,
    // or on another.
    let repeated = attempt.record.breaks.is_running()
        || trail::holds(&mut transaction, id, (TrailKind::Suspended, None), &save).await?;
    if !repeated {
        attempt.require_in_progress()?;
        if attempt.record.breaks.left_at_start() == Some(Duration::ZERO) {
            return Err(ApiError::new(
                Code::BreaksUsedUp,
                "the breaks of the attempt have taken the time its delivery allows them",
            ));
        }
        let before = attempt.before_change();
        attempt.suspend()?;
        attempt
            .record
            .breaks
            .start(save.clone(), attempt.record.now);
        effects::write(
            &mut transaction,
            (candidate.tenant, EventActor::Candidate),
            &mut attempt,
            Effect::BreakTaken { save: &save },
            &before,
        )
        .await?;
    }
    let status = attempt.status();
    transaction.commit().await?;
    Ok(Json(status))
}

#[utoipa::path(
    post,
    path = "/attempts/{attempt}/return",
    operation_id = "return_from_break",
    tag = "candidate",
    summary = "Return from a break",
    description = "Ends the break the request names, whichever of the attempt's candidate session tokens started it: \
                   the attempt's time runs again from where it stopped, and the candidate continues at the same \
                   item, or awaits the stage of an adaptive section it awaited, or continues at the stage that \
                   arrived meanwhile. A request that names a break that has ended changes nothing.",
    params(("attempt" = AttemptId, Path, description = "The attempt the candidate session token is for")),
    request_body(content = ReturnFromBreak, content_type = "application/json"),
    responses(
        (status = 200, description = "The attempt, in progress, or as it stands where the break had ended", body = AttemptStatus),
        (status = 400, description = "The path cannot be decoded, or the body is not JSON: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "Not the attempt of the candidate session token, or an identifier of another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The attempt is suspended by a client or the kernel, or completed: `attempt_suspended`, `attempt_not_in_progress`", body = Problem, content_type = "application/problem+json"),
        (status = 413, description = "The body is longer than the endpoint accepts, which the API conventions give: `body_too_large`", body = Problem, content_type = "application/problem+json"),
        (status = 415, description = "The body is not `application/json`: `unsupported_media_type`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The body is invalid: `invalid_request`", body = Problem, content_type = "application/problem+json"),
        CandidateSessionTokenProblems,
    ),
    security(("candidate_session_token" = [])),
)]
pub(crate) async fn end(
    candidate: Candidate,
    State(cache): State<Arc<ContentCache>>,
    attempt: Result<Path<String>, PathRejection>,
    body: Result<Members, ApiError>,
) -> Result<Json<AttemptStatus>, ApiError> {
    let verified = candidate.verify(&cache).await?;
    let id = verified.attempt(&attempt?.0)?;
    let ReturnFromBreak { r#break: ended } = ReturnFromBreak::read(body)?;
    let (mut transaction, mut attempt) = AttemptSession::begin(
        verified.opening,
        &cache,
        (candidate.tenant, id),
        Restore::Resumed,
    )
    .await?;
    match &attempt.record.breaks.current {
        // A late copy of a return from an earlier break ends no later one.
        Some(running) if *running == ended => {
            let before = attempt.before_change();
            attempt.resume()?;
            effects::write(
                &mut transaction,
                (candidate.tenant, EventActor::Candidate),
                &mut attempt,
                Effect::Resumed(Some(SuspensionReason::Break)),
                &before,
            )
            .await?;
        }
        Some(_) => {}
        None => attempt.require_in_progress()?,
    }
    let status = attempt.status();
    transaction.commit().await?;
    Ok(Json(status))
}
