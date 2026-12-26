//! A candidate's moves between the items of an attempt.

use std::sync::Arc;

use axum::Json;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use provatia_api::member;
use provatia_qti_runtime::{ItemKey, Move, TestState};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::authentication::Candidate;
use super::completion::{require_answers, require_none_ahead};
use super::view::{ItemView, current_view, present_current};
use crate::api::body::{self, Members};
use crate::api::problem::{ApiError, CandidateSessionTokenProblems, Code, Problem};
use crate::asset_urls::AssetUrls;
use crate::attempts::completion;
use crate::attempts::rejections::{Input, input_rejected};
use crate::attempts::session::{AttemptSession, Restore};
use crate::attempts::status::{AttemptStatus, PositionChange};
use crate::attempts::trail::{self, Action, TrailKind};
use crate::content::cache::ContentCache;
use crate::database::Transaction;
use crate::events::EventActor;
use crate::id::AttemptId;
use crate::timestamps::timestamp;

/// A move, stated from the position it was made from.
#[derive(Debug)]
struct MoveCandidate {
    /// The identifier the sender chose for the move.
    save: String,
    /// The key of the item the candidate was at.
    from: ItemKey,
    /// Where the candidate moves.
    to: Destination,
}

impl MoveCandidate {
    fn read(body: Result<Members, ApiError>) -> Result<Self, ApiError> {
        let mut members = body?;
        let save = members.required("save", member::short_string);
        let from = members.required("from", body::item_key);
        let direction = members.required("move", |value| {
            Direction::deserialize(value)
                .map_err(|_| "must be next, previous, item, or end_test_part".to_owned())
        });
        let item = members.optional("item", body::item_key);
        let to = match (direction, item) {
            (Some(Direction::Next), _) => Some(Destination::Item(Move::Next)),
            (Some(Direction::Previous), _) => Some(Destination::Item(Move::Previous)),
            (Some(Direction::Item), Some(item)) => Some(Destination::Item(Move::To(item))),
            (Some(Direction::EndTestPart), _) => Some(Destination::EndOfTestPart),
            (Some(Direction::Item), None) => {
                members.fault("item", "is required when the move is item");
                None
            }
            (None, _) => None,
        };
        members.finish(
            save.zip(from)
                .zip(to)
                .map(|((save, from), to)| Self { save, from, to }),
        )
    }
}

/// The schema is written by hand, since one move combines two members of
/// the body.
impl utoipa::PartialSchema for MoveCandidate {
    fn schema() -> utoipa::openapi::RefOr<utoipa::openapi::schema::Schema> {
        use utoipa::openapi::schema::{ObjectBuilder, RefBuilder, SchemaType, Type};

        // An item reference's identifier, of at most 1,024 bytes, and
        // the number of its instance in brackets, of at most 10 digits.
        let key = |description: &str, types: SchemaType| {
            ObjectBuilder::new()
                .schema_type(types)
                .min_length(Some(1))
                .max_length(Some(1_036))
                .description(Some(description))
        };
        ObjectBuilder::new()
            .description(Some("A move, stated from the position it was made from."))
            .property(
                "save",
                ObjectBuilder::new()
                    .schema_type(SchemaType::Type(Type::String))
                    .min_length(Some(1))
                    .max_length(Some(255))
                    .description(Some(
                        "An identifier the sender chooses for the move, from 1 to 255 characters; a move \
                         repeated with it moves the candidate no further.",
                    )),
            )
            .required("save")
            .property(
                "from",
                key(
                    "The key of the item the candidate was at, as the item view gives it.",
                    SchemaType::Type(Type::String),
                ),
            )
            .required("from")
            .property(
                "move",
                RefBuilder::new()
                    .ref_location_from_schema_name(Direction::name())
                    .description(Some("Where the candidate moves.")),
            )
            .required("move")
            .property(
                "item",
                key(
                    "With `item`: the key of the item to move to.",
                    SchemaType::from_iter([Type::String, Type::Null]),
                ),
            )
            .into()
    }
}

impl ToSchema for MoveCandidate {
    fn schemas(
        schemas: &mut Vec<(
            String,
            utoipa::openapi::RefOr<utoipa::openapi::schema::Schema>,
        )>,
    ) {
        schemas.push((
            Direction::name().into_owned(),
            <Direction as utoipa::PartialSchema>::schema(),
        ));
    }
}

/// Where a candidate moves.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
enum Direction {
    /// To the next item.
    Next,
    /// To the previous item.
    Previous,
    /// To the item `item` names.
    Item,
    /// Out of the current test part, to the first item of the next, or out
    /// of the test after the last.
    EndTestPart,
}

/// Where a move leads.
#[derive(Debug)]
enum Destination {
    /// To an item.
    Item(Move),
    /// Out of the current test part.
    EndOfTestPart,
}

/// What a move leads to.
#[derive(Debug, Serialize)]
#[serde(untagged)]
pub(crate) enum MoveOutcome {
    /// The item moved to, presented.
    Item(Box<ItemView>),
    /// The attempt where it presents no item: completed by a move out of
    /// its last test part, or awaiting the opening of the next, or the
    /// stage of an adaptive section the move asked a CAT engine for.
    Status(Box<AttemptStatus>),
}

/// The schema is written by hand: an item view carries the members of the
/// attempt's status, so it matches both schemas, which `anyOf` allows and
/// the `oneOf` the derive writes for an untagged enum refuses.
impl utoipa::PartialSchema for MoveOutcome {
    fn schema() -> utoipa::openapi::RefOr<utoipa::openapi::schema::Schema> {
        use utoipa::openapi::schema::{AnyOfBuilder, RefBuilder};

        AnyOfBuilder::new()
            .item(RefBuilder::new().ref_location_from_schema_name(ItemView::name()))
            .item(RefBuilder::new().ref_location_from_schema_name(AttemptStatus::name()))
            .description(Some(
                "What a move leads to: the item moved to, presented, or the attempt where it presents \
                 no item, completed by a move out of its last test part, or awaiting the opening of the next \
                 or a stage of an adaptive section.",
            ))
            .into()
    }
}

impl ToSchema for MoveOutcome {
    fn schemas(
        schemas: &mut Vec<(
            String,
            utoipa::openapi::RefOr<utoipa::openapi::schema::Schema>,
        )>,
    ) {
        schemas.push((
            ItemView::name().into_owned(),
            <ItemView as utoipa::PartialSchema>::schema(),
        ));
        schemas.push((
            AttemptStatus::name().into_owned(),
            <AttemptStatus as utoipa::PartialSchema>::schema(),
        ));
        <ItemView as ToSchema>::schemas(schemas);
        <AttemptStatus as ToSchema>::schemas(schemas);
    }
}

#[utoipa::path(
    post,
    path = "/attempts/{attempt}/moves",
    operation_id = "move_candidate",
    tag = "candidate",
    summary = "Move to another item",
    description = "Moves the candidate to the next or previous item, or to an item it names, or out of the current \
                   test part, as the test's navigation allows. In a linear test part with individual submission, a \
                   move to the next item first submits the item left. The move states the item the candidate was at, \
                   and is refused when that is no longer the current position. It carries an identifier: a move \
                   sent again with the identifier is answered with the item the candidate is at by then, \
                   without moving them again, and refused as any other where they are at none, as after the \
                   move that ended the test: the attempt's state then says what became of it. The answer is the \
                   item moved to, presented, or the attempt: completed by a move out of the last test part, or \
                   awaiting the opening of the next or a stage of an adaptive section.",
    params(("attempt" = AttemptId, Path, description = "The attempt the candidate session token is for")),
    request_body(content = MoveCandidate, content_type = "application/json"),
    responses(
        (status = 200, description = "The item moved to, or the attempt, completed or awaiting the opening of a test part or a stage of an adaptive section", body = MoveOutcome),
        (status = 400, description = "The path cannot be decoded, or the body is not JSON: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "Not the attempt of the candidate session token, or an identifier of another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The stated position is not current, the move is not available, or leaves a timed unit before its minimum time has passed, or ends a test part, or leaves the last item of a stage, while the delivery's end waits for every answer and an item is not answered, or ends a test part of which questions are still to come while that end waits, or the attempt is suspended or completed, or the attempt awaits a stage of an adaptive section or the opening of a test part: `stale_position`, `move_not_available`, `minimum_time_not_elapsed`, `items_unanswered`, `attempt_suspended`, `attempt_not_in_progress`, `awaiting_stage`, `awaiting_opening`", body = Problem, content_type = "application/problem+json"),
        (status = 413, description = "The body is longer than the endpoint accepts, which the API conventions give: `body_too_large`", body = Problem, content_type = "application/problem+json"),
        (status = 415, description = "The body is not `application/json`: `unsupported_media_type`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The body is invalid, or the move submits the item left, as one does in a linear test part with individual submission, and a response breaks a constraint of its interaction where responses are validated: `invalid_request`, `invalid_response`", body = Problem, content_type = "application/problem+json"),
        CandidateSessionTokenProblems,
    ),
    security(("candidate_session_token" = [])),
)]
pub(crate) async fn move_candidate(
    candidate: Candidate,
    State(cache): State<Arc<ContentCache>>,
    State(asset_urls): State<AssetUrls>,
    attempt: Result<Path<String>, PathRejection>,
    body: Result<Members, ApiError>,
) -> Result<Json<MoveOutcome>, ApiError> {
    let verified = candidate.verify(&cache).await?;
    let id = verified.attempt(&attempt?.0)?;
    let MoveCandidate { save, from, to } = MoveCandidate::read(body)?;
    // Ending a test part closes its items and runs outcome processing,
    // which read every item.
    let restore = match &to {
        Destination::Item(to) => Restore::Moved(to),
        Destination::EndOfTestPart => Restore::All,
    };
    let (mut transaction, mut attempt) =
        AttemptSession::begin(verified.opening, &cache, (candidate.tenant, id), restore).await?;
    attempt.require_in_progress()?;
    let current = attempt.current_key()?;
    // Asked before the position: a late copy may find the candidate back at
    // the item it was made from.
    if trail::holds(&mut transaction, id, (TrailKind::Navigated, None), &save).await? {
        let view = current_view(
            &mut transaction,
            &candidate,
            (&cache, &asset_urls),
            &mut attempt,
        )
        .await?;
        transaction.commit().await?;
        return Ok(Json(MoveOutcome::Item(Box::new(view))));
    }
    if from != current {
        return Err(ApiError::new(
            Code::StalePosition,
            format!("the move is stated from another position than the candidate's, {current}"),
        ));
    }
    // Whether a move to the next item ends the test part shows once it is
    // made, when the items it left are closed, and of one that asks for a
    // stage only as the CAT engine answers, too late to wait for an answer.
    let part = attempt.session.test_part().clone();
    let answers = require_answers(&attempt);
    let mut before = attempt.before_change();
    let left = attempt.current_index()?;
    let at = timestamp(attempt.record.now);
    let moves = attempt.session.moves(&attempt.record.content, at);
    let to_next = matches!(to, Destination::Item(Move::Next));
    let passes_over = matches!(to, Destination::EndOfTestPart) && moves.questions_follow_in_part;
    // A move to the next item in a linear test part with individual
    // submission submits the item left, unless the candidate did before.
    let submits = to_next && moves.next_submits && {
        let (_, session) = attempt.item(&current)?;
        session.awaits_submission()
    };
    attempt.record.change = PositionChange::Moved;
    match to {
        Destination::Item(to) => attempt.session.navigate(&attempt.record.content, at, to),
        Destination::EndOfTestPart => attempt.session.end_test_part(&attempt.record.content, at),
    }
    .map_err(|rejection| input_rejected(Input::Move, &rejection))?;
    // Until the next part opens, the session still names the one it left.
    let left_part = matches!(
        attempt.session.state(),
        TestState::Closed | TestState::AwaitingOpening
    ) || *attempt.session.test_part() != part;
    if left_part || (to_next && moves.next_leaves_stage) {
        answers?;
        require_none_ahead(&attempt, passes_over)?;
    }
    if submits {
        record_submission(&mut transaction, &mut attempt, (left, &current)).await?;
        before
            .item_sessions
            .insert(left, attempt.session.save_item_session(left));
    }
    let destination = attempt.position();
    attempt
        .append_to_trail(
            &mut transaction,
            Action::candidate(
                TrailKind::Navigated,
                destination.as_ref(),
                None,
                attempt.record.now,
            )
            .for_save(&save),
        )
        .await?;
    // Presented before the attempt is written, so that the move writes its
    // record once.
    if destination.is_some() {
        present_current(&mut attempt)?;
    }
    completion::write(
        &mut transaction,
        &mut attempt,
        EventActor::Candidate,
        &before,
    )
    .await?;
    // A move out of the last test part ends the test, and one to the end of
    // an adaptive section's stage waits for the next.
    if destination.is_none() {
        let status = attempt.status();
        transaction.commit().await?;
        return Ok(Json(MoveOutcome::Status(Box::new(status))));
    }
    let view = current_view(
        &mut transaction,
        &candidate,
        (&cache, &asset_urls),
        &mut attempt,
    )
    .await?;
    transaction.commit().await?;
    Ok(Json(MoveOutcome::Item(Box::new(view))))
}

/// Writes the item session at `left`, of the item `key`, which a move
/// submitted, at its next revision, with the submission's entry in the
/// trail, as a submission of the item writes them.
async fn record_submission(
    transaction: &mut Transaction,
    attempt: &mut AttemptSession,
    (left, key): (usize, &ItemKey),
) -> Result<(), ApiError> {
    let now = attempt.record.now;
    let revision = attempt.revision(left).unwrap_or(0) + 1;
    attempt.update_item(transaction, left, revision).await?;
    attempt
        .append_to_trail(
            transaction,
            Action::candidate(TrailKind::ItemSubmitted, Some(key), Some(revision), now),
        )
        .await?;
    Ok(())
}
