//! A candidate's responses to an item: saving them, and counting the plays of
//! its media.

use std::collections::BTreeMap;
use std::sync::Arc;

use axum::Json;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use provatia_api::member;
use provatia_qti::binding::from_json;
use provatia_qti::{AssessmentItem, Identifier, ResponseDeclaration, VariableValue};
use provatia_qti_runtime::ItemKey;
use serde_json::{Map, Value};
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::changes::{
    Change, ItemPath, MAX_RESPONSE_BYTES, SavedResponses, counted_bytes, item_index, path_item_key,
    record, record_in, responses_too_long,
};
use super::portable::{self, MAX_STATE_BYTES};
use super::rejections::{Input, input_rejected};
use super::session::{AttemptSession, Following, Restored};
use super::submission::{answer_final, make_final};

use crate::api::body::{self, Members};
use crate::api::problem::{ApiError, CandidateSessionTokenProblems, Code, Invalid, Problem};
use crate::attempts::authentication::Candidate;
use crate::content::cache::ContentCache;
use crate::id::AttemptId;
use crate::timestamps::timestamp;
use provatia_api::QtiValue;

/// A save of responses to one item.
#[derive(Debug, ToSchema)]
struct SaveResponses {
    /// An identifier the sender chooses for the save, from 1 to 255
    /// characters; a save repeated with it after a lost acknowledgement is
    /// acknowledged without being applied again.
    #[schema(min_length = 1, max_length = 255)]
    save: String,
    /// The revision of the item session the change is based on.
    #[schema(minimum = 0)]
    revision: i32,
    /// The responses, by response identifier, each in the JSON binding of
    /// QTI values.
    #[schema(value_type = BTreeMap<String, QtiValue>)]
    responses: Map<String, Value>,
    /// The states the item's portable custom interactions report, each by
    /// the identifier of the response the interaction is bound to, as a
    /// string of at most 65,536 bytes of UTF-8 that the kernel keeps without
    /// reading it, in the place of the state the interaction reported
    /// before.
    #[schema(value_type = Option<BTreeMap<String, String>>, nullable = false)]
    states: Option<BTreeMap<String, String>>,
}

impl SaveResponses {
    fn read(body: Result<Members, ApiError>) -> Result<Self, ApiError> {
        let mut members = body?;
        let save = members.required("save", member::short_string);
        let revision = members.required("revision", member::non_negative_integer);
        let responses = members.required("responses", |value| {
            value
                .as_object()
                .cloned()
                .ok_or_else(|| "must be an object of responses by response identifier".to_owned())
        });
        let states = members.optional_by_name("states", member::string);
        members.finish(
            save.zip(revision)
                .zip(responses)
                .map(|((save, revision), responses)| Self {
                    save,
                    revision,
                    responses,
                    states,
                }),
        )
    }
}

#[utoipa::path(
    post,
    path = "/attempts/{attempt}/items/{item_key}/responses",
    operation_id = "save_responses",
    tag = "candidate",
    summary = "Save responses",
    description = "Records responses to a presented item that is not closed, which in a nonlinear part need not be \
                   the current item. The save states the revision of the item session it is based on, and carries \
                   an identifier: a save sent again with the identifier is acknowledged without being applied \
                   again, whatever changed the item since and whichever revision it states.",
    params(
        ("attempt" = AttemptId, Path, description = "The attempt the candidate session token is for"),
        ("item_key" = String, Path, description = "The item's key, as the item view gives it"),
    ),
    request_body(content = SaveResponses, content_type = "application/json"),
    responses(
        (status = 200, description = "The save is recorded, or was recorded before", body = SavedResponses),
        (status = 400, description = "The path cannot be decoded, or the body is not JSON: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "Not the attempt of the candidate session token, an identifier of another type, or no item the attempt presents: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The revision is not current, the item is not presented or is closed, its answer is final, or the attempt is suspended or completed, or the attempt awaits a stage of an adaptive section or the opening of a test part: `stale_revision`, `item_not_open`, `answer_final`, `attempt_suspended`, `attempt_not_in_progress`, `awaiting_stage`, `awaiting_opening`", body = Problem, content_type = "application/problem+json"),
        (status = 413, description = "The body is longer than the endpoint accepts, which the API conventions give: `body_too_large`", body = Problem, content_type = "application/problem+json"),
        (status = 415, description = "The body is not `application/json`: `unsupported_media_type`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The body is invalid, or a response is one the item cannot accept: `invalid_request`, `invalid_response`", body = Problem, content_type = "application/problem+json"),
        CandidateSessionTokenProblems,
    ),
    security(("candidate_session_token" = [])),
)]
pub(crate) async fn save(
    candidate: Candidate,
    State(cache): State<Arc<ContentCache>>,
    path: Result<Path<ItemPath>, PathRejection>,
    body: Result<Members, ApiError>,
) -> Result<Json<SavedResponses>, ApiError> {
    let Path(ItemPath {
        attempt,
        item_key: item,
    }) = path?;
    let verified = candidate.verify(&cache).await?;
    let id = verified.attempt(&attempt)?;
    let item = path_item_key(&item)?;
    let request = SaveResponses::read(body)?;
    let change = Change {
        save: &request.save,
        revision: request.revision,
        file: None,
    };
    let restored =
        AttemptSession::begin_save(verified.opening, &cache, (candidate.tenant, id), &item).await?;
    let (transaction, saved) = match restored {
        (transaction, Restored::Item(attempt)) => {
            let (transaction, _, saved, _) = record_in(
                &candidate,
                (transaction, attempt),
                item,
                change,
                |attempt, item, at| apply_save(attempt, item, at, &request),
            )
            .await?;
            (transaction, saved)
        }
        (transaction, Restored::Whole(attempt)) => {
            let (mut transaction, mut attempt, saved, applied) = record_in(
                &candidate,
                (transaction, attempt),
                item,
                change,
                |attempt, item, at| {
                    let (content, session) = attempt.item(item)?;
                    if session.answered(content) {
                        return Err(answer_final(item));
                    }
                    apply_save(attempt, item, at, &request)?;
                    make_final(attempt, item, at)
                },
            )
            .await?;
            if applied {
                // A submission may make the attempt await the next stage of
                // an adaptive section, which the record's update follows.
                attempt.update_record(&mut transaction).await?;
            }
            (transaction, saved)
        }
    };
    transaction.commit().await?;
    Ok(Json(saved))
}

/// Applies the save `request` to the item of `item` of `attempt`, at `at`.
fn apply_save<P: Following>(
    attempt: &mut AttemptSession<P>,
    item: &ItemKey,
    at: OffsetDateTime,
    request: &SaveResponses,
) -> Result<(), ApiError> {
    // Before they are decoded, which takes the most memory.
    if counted_bytes(request.responses.values()) > MAX_RESPONSE_BYTES {
        return Err(responses_too_long());
    }
    let (content, _) = attempt.item(item)?;
    let responses = decode(content.item(), &request.responses)?;
    let states = match &request.states {
        Some(states) => decode_states(content.item(), states)?,
        None => BTreeMap::new(),
    };
    attempt
        .session
        .respond(&attempt.record.content, timestamp(at), item, responses)
        .map_err(|rejection| input_rejected(Input::Save(item), &rejection))?;
    attempt.report_states(item_index(attempt, item)?, states)
}

/// The responses of a save, decoded against the item's declarations.
fn decode(
    item: &AssessmentItem,
    responses: &Map<String, Value>,
) -> Result<BTreeMap<Identifier, VariableValue>, ApiError> {
    let declarations: BTreeMap<&str, &ResponseDeclaration> = item
        .response_declarations
        .iter()
        .map(|declaration| (declaration.identifier.as_str(), declaration))
        .collect();
    let mut decoded = BTreeMap::new();
    let mut errors = Vec::new();
    for (identifier, value) in responses {
        let Some(declaration) = declarations.get(identifier.as_str()) else {
            errors.push(Invalid::response(
                identifier,
                None,
                "the item declares no response with this identifier",
            ));
            continue;
        };
        match from_json(value, declaration.cardinality, declaration.base_type) {
            Ok(value) => {
                decoded.insert(declaration.identifier.clone(), value);
            }
            Err(error) => errors.push(Invalid::response(identifier, None, error.to_string())),
        }
    }
    if errors.is_empty() {
        Ok(decoded)
    } else {
        Err(ApiError::new(
            Code::InvalidResponse,
            "responses are not values the item accepts; errors lists each",
        )
        .with_errors(errors))
    }
}

/// The states of a save, each a string, by the identifier of the response
/// that a portable custom interaction of `item` is bound to.
///
/// # Errors
///
/// Refuses a state of an identifier no portable custom interaction of the
/// item is bound to, and one longer than [`MAX_STATE_BYTES`]
/// (`invalid_request`).
fn decode_states(
    item: &AssessmentItem,
    states: &BTreeMap<String, String>,
) -> Result<BTreeMap<Identifier, String>, ApiError> {
    let bound = portable::bound_responses(item);
    let mut decoded = BTreeMap::new();
    let mut errors = Vec::new();
    for (identifier, state) in states {
        let field = provatia_api::json_pointer(&["states", identifier]);
        let bound_to = identifier
            .parse::<Identifier>()
            .ok()
            .and_then(|identifier| bound.get(&identifier).copied());
        let Some(identifier) = bound_to else {
            errors.push(Invalid::field(
                field,
                "no portable custom interaction of the item is bound to this response",
            ));
            continue;
        };
        if state.len() > MAX_STATE_BYTES {
            errors.push(Invalid::field(
                field,
                format!(
                    "holds {} bytes; a state holds at most {MAX_STATE_BYTES}",
                    state.len()
                ),
            ));
            continue;
        }
        decoded.insert(identifier.clone(), state.to_owned());
    }
    if errors.is_empty() {
        Ok(decoded)
    } else {
        Err(ApiError::invalid_request(errors))
    }
}

/// A play of the media of a media interaction, which its response counts.
#[derive(Debug, ToSchema)]
struct PlayMedia {
    /// An identifier the sender chooses for the play, from 1 to 255
    /// characters, as for a save: a play sent again with the identifier is
    /// acknowledged without being counted again.
    #[schema(min_length = 1, max_length = 255)]
    save: String,
    /// The revision of the item session the play is based on.
    #[schema(minimum = 0)]
    revision: i32,
    /// The identifier of the response the media interaction is bound to.
    #[schema(value_type = String)]
    response: Identifier,
}

impl PlayMedia {
    fn read(body: Result<Members, ApiError>) -> Result<Self, ApiError> {
        let mut members = body?;
        let save = members.required("save", member::short_string);
        let revision = members.required("revision", member::non_negative_integer);
        let response = members.required("response", body::qti_identifier);
        members.finish(
            save.zip(revision)
                .zip(response)
                .map(|((save, revision), response)| Self {
                    save,
                    revision,
                    response,
                }),
        )
    }
}

#[utoipa::path(
    post,
    path = "/attempts/{attempt}/items/{item_key}/plays",
    operation_id = "play_media",
    tag = "candidate",
    summary = "Play media",
    description = "Counts a play of the media of a media interaction of a presented item that is not closed, which \
                   in a nonlinear part need not be the current item: the interaction's response is the number of \
                   plays, and a play beyond its `max-plays` is refused. The play states the revision of the item \
                   session it is based on, and carries an identifier, as a save does.",
    params(
        ("attempt" = AttemptId, Path, description = "The attempt the candidate session token is for"),
        ("item_key" = String, Path, description = "The item's key, as the item view gives it"),
    ),
    request_body(content = PlayMedia, content_type = "application/json"),
    responses(
        (status = 200, description = "The play is counted, or was counted before", body = SavedResponses),
        (status = 400, description = "The path cannot be decoded, or the body is not JSON: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "Not the attempt of the candidate session token, an identifier of another type, or no item the attempt presents: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The revision is not current, the item is not presented or is closed, or the attempt is suspended or completed, or the attempt awaits a stage of an adaptive section or the opening of a test part: `stale_revision`, `item_not_open`, `attempt_suspended`, `attempt_not_in_progress`, `awaiting_stage`, `awaiting_opening`", body = Problem, content_type = "application/problem+json"),
        (status = 413, description = "The body is longer than the endpoint accepts, which the API conventions give: `body_too_large`", body = Problem, content_type = "application/problem+json"),
        (status = 415, description = "The body is not `application/json`: `unsupported_media_type`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The body is invalid, the response is bound to no media interaction, or its plays are exhausted: `invalid_request`, `invalid_response`", body = Problem, content_type = "application/problem+json"),
        CandidateSessionTokenProblems,
    ),
    security(("candidate_session_token" = [])),
)]
pub(crate) async fn play(
    candidate: Candidate,
    State(cache): State<Arc<ContentCache>>,
    path: Result<Path<ItemPath>, PathRejection>,
    body: Result<Members, ApiError>,
) -> Result<Json<SavedResponses>, ApiError> {
    let Path(ItemPath {
        attempt,
        item_key: item,
    }) = path?;
    let verified = candidate.verify(&cache).await?;
    let id = verified.attempt(&attempt)?;
    let item = path_item_key(&item)?;
    let request = PlayMedia::read(body)?;
    let change = Change {
        save: &request.save,
        revision: request.revision,
        file: None,
    };
    let (played, _) = record(
        &candidate,
        &cache,
        (verified.opening, id),
        item,
        change,
        |attempt, item, at| {
            attempt
                .session
                .play(
                    &attempt.record.content,
                    timestamp(at),
                    item,
                    &request.response,
                )
                .map_err(|rejection| input_rejected(Input::Save(item), &rejection))
        },
    )
    .await?;
    Ok(Json(played))
}
