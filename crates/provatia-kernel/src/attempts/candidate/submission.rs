//! Submitting an item, by the candidate or, where the first option chosen is
//! final, by the save that chooses it.

use std::collections::BTreeMap;
use std::sync::Arc;

use axum::Json;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use provatia_api::{QtiValue, member};
use provatia_qti::Identifier;
use provatia_qti_runtime::{ItemContent, ItemKey};
use serde::Serialize;
use serde_json::{Value, json};
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::authentication::Candidate;
use super::changes::{ItemPath, applies};
use super::view::{ItemSessionState, SubmissionMode, submission_mode};
use crate::api::body::{self, Members};
use crate::api::problem::{ApiError, CandidateSessionTokenProblems, Code, Problem};
use crate::asset_urls::AssetUrls;
use crate::attempts::presentation::{
    AssetGrant, CardDocument, Catalogs, presented_item, visible_test_feedback,
};
use crate::attempts::rejections::{Input, input_rejected};
use crate::attempts::session::{AttemptSession, Following, Restore};
use crate::attempts::status::AttemptStatus;
use crate::attempts::trail::{Action, TrailKind};
use crate::content::cache::ContentCache;
use crate::database::Transaction;
use crate::id::AttemptId;
use crate::timestamps::timestamp;

/// A submission of an item, based on a revision of its session.
#[derive(Debug, ToSchema)]
struct SubmitItem {
    /// An identifier the sender chooses for the submission, by which one sent
    /// again is answered with the item as it stands, not made again.
    #[schema(min_length = 1, max_length = 255)]
    save: String,
    /// The revision of the item session the submission is based on.
    #[schema(minimum = 0)]
    revision: i32,
    /// When the candidate submits through an end-attempt interaction, the
    /// identifier of the response it is bound to, which the attempt's end
    /// sets to true.
    #[schema(value_type = Option<String>, nullable = false)]
    interaction: Option<Identifier>,
}

impl SubmitItem {
    fn read(body: Result<Members, ApiError>) -> Result<Self, ApiError> {
        let mut members = body?;
        let save = members.required("save", member::short_string);
        let revision = members.required("revision", member::non_negative_integer);
        let interaction = members.optional("interaction", body::qti_identifier);
        members.finish(save.zip(revision).map(|(save, revision)| Self {
            save,
            revision,
            interaction,
        }))
    }
}

/// An item after its submission.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct SubmittedItem {
    #[serde(flatten)]
    status: AttemptStatus,
    /// The item's key, as the item view gives it.
    item: String,
    /// The item session's revision after the submission.
    revision: i32,
    /// The item session's state: `closed` once its attempts are over.
    item_state: ItemSessionState,
    /// The responses submitted, by response identifier, each in the JSON
    /// binding of QTI values: none where `markup` is absent.
    #[schema(value_type = BTreeMap<String, QtiValue>)]
    responses: BTreeMap<Identifier, Value>,
    /// The item as presented to the candidate after the submission, as the
    /// item view's `markup` is: with the feedback the item's outcomes make
    /// visible while a further attempt at it is allowed, and after the last
    /// only where the effective `show-feedback` is true or the item is
    /// adaptive. Absent once its last attempt has ended where its effective
    /// `allow-review` is false.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    markup: Option<String>,
    /// The test feedback that the test's outcomes make visible after the
    /// submission, as the item view's `test_feedback` is.
    test_feedback: Vec<String>,
    /// How many seconds after this response the asset URLs in the markup and
    /// the test feedback remain valid, as in the item view.
    asset_urls_valid_seconds: u64,
}

#[utoipa::path(
    post,
    path = "/attempts/{attempt}/items/{item_key}/submission",
    operation_id = "submit_item",
    tag = "candidate",
    summary = "Submit an item",
    description = "Ends the candidate's attempt at a presented item that is not closed, in a test part whose items \
                   are submitted individually, directly or through an end-attempt interaction: response processing \
                   computes the item's outcomes, and the test's outcome processing runs. The submission states the \
                   revision of the item session it is based on, and is refused when the item's session control \
                   forbids it. One sent again with its identifier is not made again, and is refused once \
                   the attempt is suspended or completed. The answer carries the feedback the candidate \
                   may see after it.",
    params(
        ("attempt" = AttemptId, Path, description = "The attempt the candidate session token is for"),
        ("item_key" = String, Path, description = "The item's key, as the item view gives it"),
    ),
    request_body(content = SubmitItem, content_type = "application/json"),
    responses(
        (status = 200, description = "The item after its submission", body = SubmittedItem),
        (status = 400, description = "The path cannot be decoded, or the body is not JSON: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "Not the attempt of the candidate session token, an identifier of another type, or no item the attempt presents: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The revision is not current, the item is not presented or is closed, as when its attempts are exhausted, its answer is final, the test part submits its items together, or the attempt is suspended or completed, or the attempt awaits a stage of an adaptive section or the opening of a test part: `stale_revision`, `item_not_open`, `answer_final`, `simultaneous_submission`, `attempt_suspended`, `attempt_not_in_progress`, `awaiting_stage`, `awaiting_opening`", body = Problem, content_type = "application/problem+json"),
        (status = 413, description = "The body is longer than the endpoint accepts, which the API conventions give: `body_too_large`", body = Problem, content_type = "application/problem+json"),
        (status = 415, description = "The body is not `application/json`: `unsupported_media_type`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The body is invalid, or the responses do not end the attempt: a response breaks a constraint of its interaction where responses are validated, an item that may not be skipped has none, or `interaction` names no end-attempt interaction: `invalid_request`, `invalid_response`", body = Problem, content_type = "application/problem+json"),
        CandidateSessionTokenProblems,
    ),
    security(("candidate_session_token" = [])),
)]
pub(crate) async fn submit(
    candidate: Candidate,
    State(cache): State<Arc<ContentCache>>,
    State(asset_urls): State<AssetUrls>,
    path: Result<Path<ItemPath>, PathRejection>,
    body: Result<Members, ApiError>,
) -> Result<Json<SubmittedItem>, ApiError> {
    let (opening, id, item) = ItemPath::verify(path, &candidate, &cache).await?;
    let request = SubmitItem::read(body)?;
    let (mut transaction, mut attempt) = AttemptSession::begin(
        opening,
        &cache,
        (candidate.tenant, id),
        Restore::Submitted(&item),
    )
    .await?;
    let (index, applied) = applies(
        &mut transaction,
        &attempt,
        (TrailKind::ItemSubmitted, &item),
        (&request.save, request.revision),
    )
    .await?;
    if applied {
        make(&mut transaction, &mut attempt, (index, &item), &request).await?;
    } else {
        // One made before is refused too: its answer shows the item, which
        // a suspension takes away, and the review policy once the test ends.
        attempt.require_in_progress()?;
    }
    let grant = AssetGrant::current(&mut transaction, &asset_urls, &attempt).await?;
    let planned = attempt.planned(index)?;
    let stored = attempt
        .record
        .content
        .item_version(planned.item, planned.version)?;
    // The response carries no catalog card: the item view carries those
    // the attempt's PNP document selects.
    let mut catalogs = Catalogs::new(None);
    let markup = presented_item(&attempt, &item, &stored.location, &grant)
        .map(|shown| catalogs.markup(CardDocument::Item, shown));
    let test_feedback =
        visible_test_feedback(&mut transaction, (&attempt, index), &grant, &mut catalogs).await?;
    let (_, session) = attempt.item(&item)?;
    // A submission made, now or before, gave the item session its row.
    let revision = attempt.revision(index).ok_or_else(|| {
        ApiError::internal(
            "a submitted item session has no row",
            [("item", json!(item.to_string()))],
        )
    })?;
    let submitted = SubmittedItem {
        status: attempt.status(),
        revision,
        item_state: ItemSessionState::of_begun(session.state())?,
        responses: attempt.shown_responses(&item)?,
        item: item.to_string(),
        markup,
        test_feedback,
        asset_urls_valid_seconds: grant.valid_seconds,
    };
    transaction.commit().await?;
    Ok(Json(submitted))
}

/// Whether the delivery of `attempt` makes the first option chosen the
/// final answer of the item whose content is `content`: an item whose only
/// interaction, but for media interactions, is a choice interaction of one
/// choice (`specs/kernel/candidate-session` "Answer final once chosen").
pub(super) fn answer_final_once_chosen<P: Following>(
    attempt: &AttemptSession<P>,
    content: &ItemContent,
) -> bool {
    attempt.record.answers_final_when_chosen && content.single_choice().is_some()
}

/// Makes the answer just given to the item of `item` final, and returns
/// whether that submitted the item: its attempt ends where its test part
/// submits individually and it holds no media interaction, whose recording
/// still plays until the item is submitted (interpretation INT-101);
/// otherwise the answer, once given, is refused any change.
pub(super) fn make_final(
    attempt: &mut AttemptSession,
    item: &ItemKey,
    at: OffsetDateTime,
) -> Result<bool, ApiError> {
    let (content, session) = attempt.item(item)?;
    if !session.answered(content)
        || content.holds_media()
        || submission_mode(attempt)? != SubmissionMode::Individual
    {
        return Ok(false);
    }
    attempt
        .session
        .submit(&attempt.record.content, timestamp(at), item)
        .map_err(|rejection| input_rejected(Input::Submission(item), &rejection))?;
    Ok(true)
}

/// The refusal of a change to the item of `key`, whose answer is final.
pub(super) fn answer_final(key: &ItemKey) -> ApiError {
    ApiError::new(
        Code::AnswerFinal,
        format!("the answer to {key} is final, and changes no more"),
    )
}

/// Makes the submission `request` of the `item` at `index` of `attempt` in
/// `transaction`.
async fn make(
    transaction: &mut Transaction,
    attempt: &mut AttemptSession,
    (index, item): (usize, &ItemKey),
    request: &SubmitItem,
) -> Result<(), ApiError> {
    let now = attempt.record.now;
    let (content, session) = attempt.item(item)?;
    if answer_final_once_chosen(attempt, content) && session.answered(content) {
        return Err(answer_final(item));
    }
    match &request.interaction {
        Some(interaction) => {
            attempt
                .session
                .end_attempt(&attempt.record.content, timestamp(now), item, interaction)
        }
        None => attempt
            .session
            .submit(&attempt.record.content, timestamp(now), item),
    }
    .map_err(|rejection| input_rejected(Input::Submission(item), &rejection))?;
    let revision = request.revision + 1;
    attempt.update_record(transaction).await?;
    attempt.update_item(transaction, index, revision).await?;
    attempt
        .append_to_trail(
            transaction,
            Action::candidate(TrailKind::ItemSubmitted, Some(item), Some(revision), now)
                .for_save(&request.save),
        )
        .await?;
    Ok(())
}
