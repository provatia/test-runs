//! A candidate's request to end the attempt.

use std::sync::Arc;

use axum::Json;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use provatia_qti_runtime::{ItemState, Moves};

use super::authentication::Candidate;
use crate::api::problem::{ApiError, CandidateSessionTokenProblems, Code, Problem};
use crate::attempts::completion;
use crate::attempts::rejections::{Input, input_rejected};
use crate::attempts::session::{AttemptSession, Restore};
use crate::attempts::status::{AttemptStatus, PositionChange};
use crate::content::cache::ContentCache;
use crate::events::EventActor;
use crate::id::AttemptId;
use crate::timestamps::timestamp;

#[utoipa::path(
    post,
    path = "/attempts/{attempt}/end",
    operation_id = "end_attempt",
    tag = "candidate",
    summary = "End the attempt",
    description = "Ends the test: every item session closes, outcome processing runs, and the attempt is completed, \
                   which it stays.",
    params(("attempt" = AttemptId, Path, description = "The attempt the candidate session token is for")),
    responses(
        (status = 200, description = "The attempt, completed", body = AttemptStatus),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "Not the attempt of the candidate session token, or an identifier of another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The attempt is suspended or completed, the minimum time of the test, its part, or, in a part navigated in linear mode, a section or the item has not passed, the delivery's end waits for every answer and a question is not answered or still to come, or the attempt awaits a stage of an adaptive section or the opening of a test part: `attempt_suspended`, `attempt_not_in_progress`, `minimum_time_not_elapsed`, `items_unanswered`, `awaiting_stage`, `awaiting_opening`", body = Problem, content_type = "application/problem+json"),
        CandidateSessionTokenProblems,
    ),
    security(("candidate_session_token" = [])),
)]
pub(crate) async fn end(
    candidate: Candidate,
    State(cache): State<Arc<ContentCache>>,
    attempt: Result<Path<String>, PathRejection>,
) -> Result<Json<AttemptStatus>, ApiError> {
    let verified = candidate.verify(&cache).await?;
    let id = verified.attempt(&attempt?.0)?;
    let (mut transaction, mut attempt) = AttemptSession::begin(
        verified.opening,
        &cache,
        (candidate.tenant, id),
        Restore::All,
    )
    .await?;
    attempt.require_in_progress()?;
    require_answers(&attempt)?;
    let at = timestamp(attempt.record.now);
    let moves = attempt.session.moves(&attempt.record.content, at);
    if waits_for_questions_ahead(&attempt, &moves) {
        return Err(ApiError::new(
            Code::ItemsUnanswered,
            "the end waits for every answer: move on to the questions that follow",
        )
        .with_unanswered_items(Vec::new()));
    }
    let presented = attempt.presented();
    attempt.record.change = PositionChange::Ended;
    attempt
        .session
        .end_test(&attempt.record.content, at)
        .map_err(|rejection| input_rejected(Input::End, &rejection))?;
    completion::complete(
        &mut transaction,
        &mut attempt,
        EventActor::Candidate,
        &presented,
    )
    .await?;
    let status = attempt.status();
    transaction.commit().await?;
    Ok(Json(status))
}

/// Whether the end of the test waits for questions ahead: the delivery of
/// `attempt` has it wait for every answer, and some follow that the
/// candidate, who has the moves `moves`, has yet to reach.
pub(super) const fn waits_for_questions_ahead(attempt: &AttemptSession, moves: &Moves) -> bool {
    attempt.record.end_waits_for_answers && moves.questions_follow
}

/// Refuses the candidate's end of the test, or of its test part, where the
/// delivery of `attempt`, restored with every item, has the end wait for every
/// answer, while an item the candidate can still answer asks for one and holds
/// none: in a part navigated in nonlinear mode, each item they may
/// move to directly, and in one navigated in linear mode, the one they are at.
/// A closed item takes no answer.
pub(super) fn require_answers(attempt: &AttemptSession) -> Result<(), ApiError> {
    if !attempt.record.end_waits_for_answers {
        return Ok(());
    }
    let test = &attempt.record.content;
    let current = attempt.current_key()?;
    let moves = attempt.session.moves(test, timestamp(attempt.record.now));
    let questions = attempt.session.question_numbers(test);
    let mut numbers: Vec<usize> = moves
        .items
        .iter()
        .chain((!moves.items.contains(&current)).then_some(&current))
        .filter(|key| {
            let Some(item) = test.item(&key.reference) else {
                return false;
            };
            item.asks_for_answer()
                && attempt
                    .session
                    .item_session(test, key)
                    .is_some_and(|session| {
                        session.state() != ItemState::Closed && !session.answered(item)
                    })
        })
        .filter_map(|key| questions.get(attempt.session.position_of(key)?)?.clone())
        .flatten()
        .collect();
    if numbers.is_empty() {
        return Ok(());
    }
    numbers.sort_unstable();
    let listed: Vec<String> = numbers.iter().map(usize::to_string).collect();
    Err(ApiError::new(
        Code::ItemsUnanswered,
        format!(
            "the end waits for every answer, and the questions {} are not answered",
            listed.join(", ")
        ),
    )
    .with_unanswered_items(numbers))
}
