//! A candidate's comment on an item.

use std::sync::Arc;

use axum::Json;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use provatia_api::member;
use utoipa::ToSchema;

use super::changes::{Change, ItemPath, SavedResponses, path_item_key, record};
use super::rejections::{Input, input_rejected};

use crate::api::body::Members;
use crate::api::problem::{ApiError, CandidateSessionTokenProblems, Problem};
use crate::attempts::authentication::Candidate;
use crate::content::cache::ContentCache;
use crate::id::AttemptId;
use crate::timestamps::timestamp;

/// The longest comment a candidate saves on an item, in bytes of UTF-8:
/// 10,000, chosen for a note to the test's authors, which the 750 kbit/s
/// upload of `specs/player/performance` "Reference device" sends in
/// 0.11 seconds and every view of the item and its result return.
const MAX_COMMENT_BYTES: usize = 10_000;

/// A candidate's comment on an item.
#[derive(Debug, ToSchema)]
struct SaveComment {
    /// An identifier the sender chooses for the comment, from 1 to 255
    /// characters, as for a save.
    #[schema(min_length = 1, max_length = 255)]
    save: String,
    /// The revision of the item session the comment is based on.
    #[schema(minimum = 0)]
    revision: i32,
    /// The comment, in place of any saved before: at most 10,000 bytes of
    /// UTF-8.
    comment: String,
}

impl SaveComment {
    fn read(body: Result<Members, ApiError>) -> Result<Self, ApiError> {
        let mut members = body?;
        let save = members.required("save", member::short_string);
        let revision = members.required("revision", member::non_negative_integer);
        let comment = members.required("comment", |value| {
            value
                .as_str()
                .filter(|comment| comment.len() <= MAX_COMMENT_BYTES)
                .map(str::to_owned)
                .ok_or_else(|| format!("must be a string of at most {MAX_COMMENT_BYTES} bytes"))
        });
        members.finish(
            save.zip(revision)
                .zip(comment)
                .map(|((save, revision), comment)| Self {
                    save,
                    revision,
                    comment,
                }),
        )
    }
}

#[utoipa::path(
    post,
    path = "/attempts/{attempt}/items/{item_key}/comment",
    operation_id = "save_comment",
    tag = "candidate",
    summary = "Save a comment",
    description = "Saves the candidate's comment on a presented item, in place of any saved before, where the \
                   item's session control allows comments. The comment states the revision of the item session it \
                   is based on, and carries an identifier, as a save does.",
    params(
        ("attempt" = AttemptId, Path, description = "The attempt the candidate session token is for"),
        ("item_key" = String, Path, description = "The item's key, as the item view gives it"),
    ),
    request_body(content = SaveComment, content_type = "application/json"),
    responses(
        (status = 200, description = "The comment is saved, or was saved before", body = SavedResponses),
        (status = 400, description = "The path cannot be decoded, or the body is not JSON: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "Not the attempt of the candidate session token, an identifier of another type, or no item the attempt presents: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The revision is not current, the item is not presented, its session control allows no comment, or the attempt is suspended or completed, or the attempt awaits a stage of an adaptive section or the opening of a test part: `stale_revision`, `item_not_open`, `comment_not_allowed`, `attempt_suspended`, `attempt_not_in_progress`, `awaiting_stage`, `awaiting_opening`", body = Problem, content_type = "application/problem+json"),
        (status = 413, description = "The body is longer than the endpoint accepts, which the API conventions give: `body_too_large`", body = Problem, content_type = "application/problem+json"),
        (status = 415, description = "The body is not `application/json`: `unsupported_media_type`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The body is invalid: `invalid_request`", body = Problem, content_type = "application/problem+json"),
        CandidateSessionTokenProblems,
    ),
    security(("candidate_session_token" = [])),
)]
pub(crate) async fn comment(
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
    let request = SaveComment::read(body)?;
    let change = Change {
        save: &request.save,
        revision: request.revision,
        file: None,
    };
    let (saved, _) = record(
        &candidate,
        &cache,
        (verified.opening, id),
        item,
        change,
        |attempt, item, at| {
            attempt
                .session
                .comment(
                    &attempt.record.content,
                    timestamp(at),
                    item,
                    &request.comment,
                )
                .map_err(|rejection| input_rejected(Input::Save(item), &rejection))
        },
    )
    .await?;
    Ok(Json(saved))
}
