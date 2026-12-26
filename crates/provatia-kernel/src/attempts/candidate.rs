//! The candidate's view of an attempt: the candidate session, with the
//! supports of the attempt's PNP document, and the current item, with the
//! catalog cards the document selects, requested from a browser on any
//! origin.

use std::collections::BTreeMap;
use std::ops::RangeInclusive;
use std::sync::Arc;

use axum::Json;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use provatia_qti::pnp::PnpDocument;
use provatia_qti::{AssessmentItem, Identifier, TestFeedback, TestFeedbackAccess};
use provatia_qti_runtime::{Feedback, ItemKey, ItemState as RuntimeItemState};
use serde::Serialize;
use serde_json::Value;
use utoipa::ToSchema;

use super::accommodations::{self, Supports};
use super::completion;
use super::following::{AttemptStatus, load_status};
use super::plan::stored_index;
use super::portable::{self, PortableInteraction};
use super::presentation::{self, CardDocument, CatalogCard, Catalogs, PresentedStimulus};
use super::recorded;
use super::rejections::{Input, input_rejected};
use super::session::{AttemptSession, Following, Restore, begin_reading};
use super::submission;
use super::trail::{Action, TrailKind};
use crate::api::blocking;
use crate::api::problem::{ApiError, CandidateSessionTokenProblems, Problem};
use crate::asset_urls::AssetUrls;
use crate::asset_urls::{self, grant::Grant};
use crate::attempts::authentication::Candidate;
use crate::content::Location;
use crate::content::cache::ContentCache;
use crate::database::Transaction;
use crate::id::AttemptId;
use crate::tenancy;
use crate::timestamps::timestamp;
use provatia_api::QtiValue;

/// What a candidate session token authorises: its attempt, as the
/// candidate follows it.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct CandidateSession {
    #[serde(flatten)]
    status: AttemptStatus,
    /// The attempt's PNP document, whose element of each support gives the
    /// support's parameters.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pnp_document: Option<String>,
    /// The supports the PNP document names.
    supports: Supports,
}

#[utoipa::path(
    get,
    path = "/candidate-session",
    operation_id = "get_candidate_session",
    tag = "candidate",
    summary = "Retrieve the candidate session",
    description = "The attempt the candidate session token is for, as the candidate follows it, and the attempt's \
                   PNP document with the supports it activates, offers, and prohibits.",
    responses(
        (status = 200, description = "The candidate session", body = CandidateSession),
        CandidateSessionTokenProblems,
    ),
    security(("candidate_session_token" = [])),
)]
pub(crate) async fn session(
    candidate: Candidate,
    State(cache): State<Arc<ContentCache>>,
) -> Result<Json<CandidateSession>, ApiError> {
    let verified = candidate.verify(&cache).await?;
    let id = verified.attempt;
    let (mut transaction, _) =
        begin_reading(verified.opening, &cache, (candidate.tenant, id)).await?;
    let status = load_status(&mut transaction, id).await?;
    let pnp_document = accommodations::load_pnp_document(&mut transaction, id).await?;
    transaction.commit().await?;
    let document = read_stored(pnp_document.clone()).await?;
    Ok(Json(CandidateSession {
        status,
        supports: Supports::of(document.as_ref()),
        pnp_document,
    }))
}

/// The current item of an attempt, as a candidate sees it.
#[derive(Debug, Serialize, ToSchema)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each holds of the item or its delivery, apart from the others"
)]
pub(crate) struct ItemView {
    #[serde(flatten)]
    status: AttemptStatus,
    /// The item's key: the identifier of its reference in the test,
    /// followed, in a section that selects with replacement, by the number
    /// of its instance in brackets, as `I1[2]`.
    item: String,
    /// The number of the item's first question among those the attempt gives
    /// its candidate, counted from 1 in the order it gives them: one that a
    /// pre-condition or a branch rule passes over is not counted, and a
    /// number once stated does not change. Absent where the item stands for
    /// no question, as its `data-questions` states: `moves` gives its title.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, minimum = 1)]
    number: Option<usize>,
    /// The number of its last question, where the item stands for several,
    /// as its `data-questions` states.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, minimum = 2)]
    last_number: Option<usize>,
    /// The number of the last question of the item's test part. Absent where
    /// the item has no number, and while something ahead may change it: an
    /// adaptive section that may present another item, or, in a test part
    /// navigated in linear mode, a pre-condition or a branch rule.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, minimum = 1)]
    test_part_last_number: Option<usize>,
    /// The item as presented to the candidate, as QTI XML: its candidate
    /// view, with the choices in the order of the candidate's session, the
    /// feedback the candidate may see now, no catalog, and each asset
    /// reference replaced by a path-absolute asset URL, which the player
    /// resolves against the kernel's origin.
    markup: String,
    /// The shared stimuli the item presents, in the order of its stimulus
    /// references.
    stimuli: Vec<PresentedStimulus>,
    /// The rubric blocks shown to candidates that apply at the item's
    /// position, each as QTI XML without its catalogs and with path-absolute
    /// asset URLs: the test's, its test part's, and those of each section
    /// holding the item, outermost first.
    rubric_blocks: Vec<String>,
    /// The revision of the item session, which a change to the item states.
    revision: i32,
    /// The responses recorded so far, by response identifier, each in the
    /// JSON binding of QTI values.
    #[schema(value_type = BTreeMap<String, QtiValue>)]
    responses: BTreeMap<Identifier, Value>,
    /// The moves available at the candidate's position.
    moves: AvailableMoves,
    /// The cards of the catalogs of the view's documents that the attempt's
    /// PNP document selects: those of a support it activates at
    /// initialisation or offers as an option and does not prohibit, the
    /// item's, then each stimulus's, rubric block's, and test feedback's, in
    /// the order of the view and of each document; absent for an attempt
    /// without a PNP document.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    catalog_cards: Option<Vec<CatalogCard>>,
    /// The item's portable custom interactions, in document order, each
    /// with what its modules are given.
    portable_custom_interactions: Vec<PortableInteraction>,
    /// Whether the item's session control has responses validated before
    /// the item is submitted.
    validate_responses: bool,
    /// The submission mode of the item's test part: `individual` where the
    /// candidate submits each item, directly or through an end-attempt
    /// interaction, and `simultaneous` where the part's responses are
    /// processed together when it ends, and a submission is refused.
    submission_mode: SubmissionMode,
    /// The item session's state: `closed` once its attempts are over, or
    /// once its answer is final and it holds no media interaction.
    item_state: ItemSessionState,
    /// Whether the first option the candidate chooses is the item's final
    /// answer, as the delivery makes it in a question of one choice; once
    /// one is chosen, every save and submission of the item is refused with
    /// `answer_final`, and a recording beside it still plays.
    answer_final_once_chosen: bool,
    /// Whether the item's session control allows the candidate to comment
    /// on it.
    comments_allowed: bool,
    /// Whether the delivery has the candidate's end of the test, or of a
    /// test part, wait until every item they can still answer that holds an
    /// interaction is answered.
    end_waits_for_answers: bool,
    /// The candidate's comment on the item, once one is saved.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    comment: Option<String>,
    /// The test feedback that the test's outcomes make visible, each as QTI
    /// XML without its catalogs and with path-absolute asset URLs: that with
    /// access `during` of the test and of the item's test part; and, until
    /// the attempt has been at another item of that part, that with access
    /// `atEnd` of the test part that ended last.
    test_feedback: Vec<String>,
    /// How many seconds after this response the asset URLs in the markup,
    /// the stimuli, the rubric blocks, the module URLs of the portable
    /// custom interactions, and the test feedback remain valid: one hour to
    /// two. The player retrieves the item again before they expire.
    asset_urls_valid_seconds: u64,
}

/// When the responses of a test part's items are processed.
#[derive(Debug, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub(super) enum SubmissionMode {
    /// As each item is submitted.
    Individual,
    /// Together, when the test part ends.
    Simultaneous,
}

impl From<provatia_qti::SubmissionMode> for SubmissionMode {
    fn from(mode: provatia_qti::SubmissionMode) -> Self {
        match mode {
            provatia_qti::SubmissionMode::Individual => Self::Individual,
            provatia_qti::SubmissionMode::Simultaneous => Self::Simultaneous,
        }
    }
}

/// The state of an item session that has begun.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub(super) enum ItemSessionState {
    /// The candidate may respond.
    Interacting,
    /// Its responses are final.
    Closed,
}

impl ItemSessionState {
    /// The state of a session the runtime reports in `state`, which has
    /// begun, as a presented or submitted item's has.
    pub(super) fn of_begun(state: RuntimeItemState) -> Result<Self, ApiError> {
        match state {
            // That of an item the candidate has left in a nonlinear part is
            // suspended, and still takes what another tab sends.
            RuntimeItemState::Interacting | RuntimeItemState::Suspended => Ok(Self::Interacting),
            RuntimeItemState::Closed => Ok(Self::Closed),
            RuntimeItemState::Initial => Err(ApiError::internal(
                "a presented item's session has not begun",
                [],
            )),
        }
    }
}

/// The questions an item that states several stands for.
#[derive(Debug, Serialize, ToSchema)]
struct ItemQuestions {
    /// How many there are.
    #[schema(minimum = 2, maximum = 999)]
    count: usize,
    /// How many of them are answered: none until the item is, and then as
    /// many as the values its interactions hold, the plays of a recording
    /// left out, and no more than `count`.
    answered: usize,
}

/// The moves available at the candidate's position.
#[derive(Debug, Serialize, ToSchema)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each move is available or not, apart from the others"
)]
struct AvailableMoves {
    /// Whether the candidate may move to the next item.
    next: bool,
    /// Whether the candidate may move to the previous item.
    previous: bool,
    /// The keys of the items the candidate may move to directly, in the order
    /// of their numbers.
    items: Vec<String>,
    /// The number of the first question of `items`, counted as the item's
    /// `number`, which the rest follow. An item is one question, but for
    /// those `questions` and `titles` name. Absent where `items` holds none.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, minimum = 1)]
    first_number: Option<usize>,
    /// The keys of the items that hold a response the candidate gave, among
    /// them and the current one: a response that still holds its default is
    /// one once the candidate has saved it.
    answered: Vec<String>,
    /// The questions of each of `items` that stands for several, as its
    /// `data-questions` states, by key. Absent where none does.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    #[schema(required = false)]
    questions: BTreeMap<String, ItemQuestions>,
    /// The title of each of `items`, and of the current one, that stands for
    /// no question and so has no number, as its `data-questions` states, by
    /// key. Absent where none does.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    #[schema(required = false)]
    titles: BTreeMap<String, String>,
    /// The labels of the choices the candidate chose, in the order the item
    /// presents its choices, of each of the `answered` items whose only
    /// interaction is a choice interaction of the class
    /// `qti-labels-decimal`, `qti-labels-lower-alpha`, or
    /// `qti-labels-upper-alpha`, by key: each label as the item shows it,
    /// without its suffix.
    chosen_labels: BTreeMap<String, Vec<String>>,
    /// The keys of the items, among `items`, that hold no interaction, such
    /// as a page of instructions: they ask the candidate for no answer.
    without_interaction: Vec<String>,
    /// The keys of the items, among `items`, that ask for an answer, hold
    /// none, and are closed, so that they take none any more and the end
    /// does not wait for them. Empty where the delivery's end waits for no
    /// answer.
    closed_unanswered: Vec<String>,
    /// Whether a test part follows the current one, to which the candidate
    /// may move. A minimum time may hold that move back for now: its refusal
    /// gives the seconds, since the time passes without another view.
    end_test_part: bool,
    /// Whether the candidate may end the test: false also while the
    /// delivery's end waits for every answer and questions follow that they
    /// have yet to reach, to which they move on.
    end_test: bool,
    /// Whether a move to the next item submits the current item, as it
    /// does in a test part navigated in linear mode with individual
    /// submission.
    next_submits: bool,
    /// Whether the move to the next item waits until the candidate has
    /// answered the current one: where it submits an item whose session
    /// control does not allow skipping, or has its responses validated
    /// against a constraint that no response breaks, and, where the
    /// delivery's end waits for every answer, where it ends the test part or
    /// leaves the last item of an adaptive section's stage, which may.
    next_needs_response: bool,
    /// Whether a move to the next item ends the test once it is available:
    /// in a test part navigated in linear mode, where no item follows the
    /// current one, nor an adaptive section that may present another.
    /// Elsewhere a branch rule or the pre-conditions of the items ahead may
    /// end it all the same.
    next_ends_test: bool,
}

#[utoipa::path(
    get,
    path = "/attempts/{attempt}/item",
    operation_id = "get_current_item",
    tag = "candidate",
    summary = "Retrieve the current item",
    description = "The item the candidate is at, as the candidate sees it, while the attempt is in progress. \
                   Retrieving an item presents it: its session begins the first time.",
    params(("attempt" = AttemptId, Path, description = "The attempt the candidate session token is for")),
    responses(
        (status = 200, description = "The current item", body = ItemView),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "Not the attempt of the candidate session token, or an identifier of another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The attempt is suspended or completed, or the attempt awaits a stage of an adaptive section or the opening of a test part: `attempt_suspended`, `attempt_not_in_progress`, `awaiting_stage`, `awaiting_opening`", body = Problem, content_type = "application/problem+json"),
        CandidateSessionTokenProblems,
    ),
    security(("candidate_session_token" = [])),
)]
pub(crate) async fn item(
    candidate: Candidate,
    State(cache): State<Arc<ContentCache>>,
    State(asset_urls): State<AssetUrls>,
    attempt: Result<Path<String>, PathRejection>,
) -> Result<Json<ItemView>, ApiError> {
    let verified = candidate.verify(&cache).await?;
    let id = verified.attempt(&attempt?.0)?;
    let (mut transaction, mut attempt) = AttemptSession::begin(
        verified.opening,
        &cache,
        (candidate.tenant, id),
        Restore::Current,
    )
    .await?;
    attempt.require_in_progress()?;
    let view = current_view(
        &mut transaction,
        &candidate,
        (&cache, &asset_urls),
        &mut attempt,
    )
    .await?;
    transaction.commit().await?;
    Ok(Json(view))
}

/// Begins the session of the item the candidate is at, the first time it is
/// presented, and counts it presented, writing nothing. Returns whether it
/// began.
///
/// # Errors
///
/// Returns a problem when the attempt is at no item, or the runtime refuses
/// to begin it.
pub(super) fn present_current(attempt: &mut AttemptSession) -> Result<bool, ApiError> {
    let key = attempt.current_key()?;
    let presented = attempt
        .session
        .item_session(&attempt.record.content, &key)
        .is_some_and(|session| session.state() != RuntimeItemState::Initial);
    if presented {
        return Ok(false);
    }
    attempt
        .session
        .begin(&attempt.record.content, timestamp(attempt.record.now))
        .map_err(|rejection| input_rejected(Input::Begin, &rejection))?;
    attempt.count_presented();
    Ok(true)
}

/// The item the candidate is at in an attempt in progress, presented to the
/// candidate: the first time, its session begins and its row is written.
pub(super) async fn current_view(
    transaction: &mut Transaction,
    candidate: &Candidate,
    (cache, asset_urls): (&ContentCache, &AssetUrls),
    attempt: &mut AttemptSession,
) -> Result<ItemView, ApiError> {
    let now = attempt.record.now;
    let index = attempt.current_index()?;
    let planned = attempt.planned(index)?.clone();
    let key = planned.key;
    if present_current(attempt)? {
        attempt.update_record(transaction).await?;
        attempt.update_item(transaction, index, 0).await?;
    }

    let grant = AssetGrant::current(transaction, asset_urls, attempt).await?;
    let test = Arc::clone(&attempt.record.content);
    let stored = test.item_version(planned.item, planned.version)?;
    let pnp_document = read_stored(attempt.record.pnp_document.clone()).await?;
    let mut catalogs = Catalogs::new(pnp_document.as_ref());
    let markup = catalogs.markup(
        CardDocument::Item,
        presented_item(attempt, &key, &stored.location, &grant)?,
    );
    let (item, session) = attempt.item(&key)?;
    let stimuli = presentation::stimuli(
        transaction,
        (cache, candidate.tenant),
        (&test, stored),
        grant.signed(),
        &mut catalogs,
    )
    .await?;
    let rubric_blocks = presentation::rubric_blocks(
        &attempt.session,
        &test,
        &key.reference,
        grant.signed(),
        &mut catalogs,
    );
    let test_feedback =
        visible_test_feedback(transaction, (attempt, index), &grant, &mut catalogs).await?;
    let revision = attempt.revision(index).unwrap_or(0);
    attempt
        .append_to_trail(
            transaction,
            Action::candidate(TrailKind::ItemViewed, Some(&key), Some(revision), now),
        )
        .await?;
    let portable_custom_interactions = portable::presented(
        stored,
        &session,
        grant.signed(),
        attempt.interaction_states(index),
    )?;
    let control = attempt.session.item_control(&attempt.record.content, &key);
    let validate_responses = control.is_some_and(|control| control.validate_responses);
    let comments_allowed = control.is_some_and(|control| control.allow_comment);
    let submission_mode = submission_mode(attempt)?;
    // A closed item, such as one whose time is up, takes no response.
    let open = session.state() != RuntimeItemState::Closed;
    let needs_response = open
        && (control.is_some_and(|control| !control.allow_skipping)
            || session.requires_response(item));
    let end_needs_response = open && attempt.record.end_waits_for_answers && item.asks_for_answer();
    let numbers = attempt.session.question_numbers(&attempt.record.content);
    let number = numbers.get(index).cloned().flatten();
    let moves = available_moves(
        attempt,
        (&key, &numbers),
        (needs_response, end_needs_response),
    );
    let answer_final_once_chosen = submission::answer_final_once_chosen(attempt, item);
    // In a part that submits simultaneously, a final answer leaves the item
    // session interacting until the part ends, and takes no change; beside a
    // media interaction it leaves the item open for the recording's plays.
    let item_state = if answer_final_once_chosen && session.answered(item) && !item.holds_media() {
        ItemSessionState::Closed
    } else {
        ItemSessionState::of_begun(session.state())?
    };
    Ok(ItemView {
        status: attempt.status(),
        item: key.to_string(),
        number: number.as_ref().map(|number| *number.start()),
        last_number: number.as_ref().and_then(last_number),
        test_part_last_number: number.and_then(|_| {
            attempt
                .session
                .last_question_number(&attempt.record.content)
        }),
        markup,
        stimuli,
        rubric_blocks,
        revision,
        responses: recorded::responses(item.item(), &session),
        moves,
        catalog_cards: catalogs.into_cards(),
        portable_custom_interactions,
        validate_responses,
        submission_mode,
        item_state,
        answer_final_once_chosen,
        comments_allowed,
        end_waits_for_answers: attempt.record.end_waits_for_answers,
        comment: session.comment().map(str::to_owned),
        test_feedback,
        asset_urls_valid_seconds: grant.valid_seconds,
    })
}

/// The number of the last of the questions `numbers` of an item, where it
/// stands for several.
pub(super) fn last_number(numbers: &RangeInclusive<usize>) -> Option<usize> {
    (numbers.start() != numbers.end()).then_some(*numbers.end())
}

/// The moves available at the item `current`, which the candidate is at and
/// whose submission is refused without a response where `needs_response`, as
/// the end of its test part is where `end_needs_response`; `numbers` holds
/// the numbers of the questions of each item, by place.
fn available_moves(
    attempt: &AttemptSession,
    (current, numbers): (&ItemKey, &[Option<RangeInclusive<usize>>]),
    (needs_response, end_needs_response): (bool, bool),
) -> AvailableMoves {
    let moves = attempt
        .session
        .moves(&attempt.record.content, timestamp(attempt.record.now));
    let answered: Vec<(&ItemKey, usize)> = moves
        .items
        .iter()
        .chain((!moves.items.contains(current)).then_some(current))
        .filter_map(|key| Some((key, attempt.session.position_of(key)?)))
        .filter(|(_, place)| attempt.record.responded.contains(*place))
        .collect();
    AvailableMoves {
        next: moves.next,
        previous: moves.previous,
        items: moves.items.iter().map(ItemKey::to_string).collect(),
        first_number: moves
            .items
            .iter()
            .find_map(|key| numbers.get(attempt.session.position_of(key)?)?.as_ref())
            .map(|number| *number.start()),
        answered: answered.iter().map(|(key, _)| key.to_string()).collect(),
        questions: moves
            .items
            .iter()
            .filter_map(|key| {
                let count = attempt
                    .record
                    .content
                    .item(&key.reference)?
                    .item()
                    .questions();
                let answered = attempt
                    .record
                    .questions_answered
                    .get(attempt.session.position_of(key)?);
                (count > 1).then(|| (key.to_string(), ItemQuestions { count, answered }))
            })
            .collect(),
        titles: moves
            .items
            .iter()
            .chain([current])
            .filter_map(|key| {
                let item = attempt.record.content.item(&key.reference)?.item();
                (item.questions() == 0).then(|| (key.to_string(), item.title.clone()))
            })
            .collect(),
        chosen_labels: answered
            .iter()
            .filter_map(|(key, place)| {
                Some((key.to_string(), attempt.record.chosen_labels.get(*place)?))
            })
            .collect(),
        without_interaction: moves
            .items
            .iter()
            .filter(|key| {
                attempt
                    .record
                    .content
                    .item(&key.reference)
                    .is_some_and(|item| !item.holds_interaction())
            })
            .map(ItemKey::to_string)
            .collect(),
        closed_unanswered: moves
            .items
            .iter()
            .filter(|key| {
                attempt.record.end_waits_for_answers
                    && attempt
                        .session
                        .position_of(key)
                        .is_some_and(|position| attempt.record.closed_unanswered.contains(position))
            })
            .map(ItemKey::to_string)
            .collect(),
        end_test_part: moves.test_part_follows,
        end_test: moves.end_test && !completion::waits_for_questions_ahead(attempt, &moves),
        next_submits: moves.next_submits,
        next_needs_response: (moves.next_submits && needs_response)
            || ((moves.next_ends_test_part || moves.next_leaves_stage) && end_needs_response),
        next_ends_test: moves.next_ends_test,
    }
}

/// The submission mode of the test part holding the item the candidate is
/// at.
pub(super) fn submission_mode<P: Following>(
    attempt: &AttemptSession<P>,
) -> Result<SubmissionMode, ApiError> {
    attempt
        .session
        .position(&attempt.record.content)
        .and_then(|position| {
            attempt
                .record
                .content
                .test()
                .test_parts
                .iter()
                .find(|part| part.identifier == *position.test_part)
        })
        .map(|part| SubmissionMode::from(part.submission_mode))
        .ok_or_else(|| ApiError::internal("a presented item has no test part", []))
}

/// The grant of access to the assets of an attempt's delivery that the asset
/// URLs of a response carry.
pub(super) struct AssetGrant {
    /// The grant as asset URLs carry it, signed with the tenant's key.
    signed: String,
    /// How many seconds after the request its asset URLs remain valid.
    pub(super) valid_seconds: u64,
}

impl AssetGrant {
    /// The grant of `attempt`'s delivery, issued at the time of the request.
    pub(super) async fn current(
        transaction: &mut Transaction,
        asset_urls: &AssetUrls,
        attempt: &AttemptSession<impl Following>,
    ) -> Result<Self, ApiError> {
        let key = asset_urls
            .key(attempt.record.tenant, tenancy::load_asset_key(transaction))
            .await?;
        let now = attempt.record.now;
        let grant = Grant::current(attempt.record.tenant, attempt.record.delivery, now);
        Ok(Self {
            signed: grant.sign(&key),
            valid_seconds: grant.seconds_valid_at(now),
        })
    }

    /// The grant as asset URLs carry it.
    pub(super) fn signed(&self) -> &str {
        &self.signed
    }
}

/// The item of `key`, stored at `location`, as the candidate is shown it,
/// with the asset URLs of `grant`, presented with the feedback the
/// candidate may see now, as `TestSession::item_feedback` gives it, withheld
/// where that gives none.
pub(super) fn presented_item(
    attempt: &AttemptSession,
    key: &ItemKey,
    location: &Location,
    grant: &AssetGrant,
) -> Result<AssessmentItem, ApiError> {
    let (item, session) = attempt.item(key)?;
    let feedback = attempt
        .session
        .item_feedback(&attempt.record.content, key)
        .unwrap_or(Feedback::Withheld);
    let mut shown = session.presented(item, feedback);
    let assets = asset_urls::root_url(grant.signed(), location.root);
    shown.rewrite_asset_references(presentation::asset_url(&assets, &location.path));
    Ok(shown)
}

/// The test feedback that the outcomes of `attempt` make visible beside the
/// item at the plan index `index`, as QTI XML with the asset URLs of `grant`
/// and its catalogs handled by `catalogs`: that for the end of an earlier
/// test part only until the attempt has been at another item of this one,
/// whose session then has a row.
pub(super) async fn visible_test_feedback(
    transaction: &mut Transaction,
    (attempt, index): (&AttemptSession, usize),
    grant: &AssetGrant,
    catalogs: &mut Catalogs<'_>,
) -> Result<Vec<String>, ApiError> {
    let content = &attempt.record.content;
    let mut visible = attempt.session.feedback(content);
    let is_for_an_end = |feedback: &TestFeedback| feedback.access == TestFeedbackAccess::AtEnd;
    if visible.iter().any(is_for_an_end) {
        let went_on: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT FROM item_sessions
                            WHERE attempt_id = $1 AND plan_index >= $2 AND plan_index <> $3)",
        )
        .bind(attempt.record.id)
        .bind(stored_index(attempt.session.part_start(content))?)
        .bind(stored_index(index)?)
        .fetch_one(&mut **transaction)
        .await?;
        if went_on {
            visible.retain(|feedback| !is_for_an_end(feedback));
        }
    }
    Ok(presentation::test_feedback(
        content,
        visible,
        grant.signed(),
        catalogs,
    ))
}

/// `text`, an attempt's stored PNP document, as read, off the asynchronous
/// runtime's workers; `None` without a document.
pub(super) async fn read_stored(text: Option<String>) -> Result<Option<PnpDocument>, ApiError> {
    match text {
        Some(text) => blocking::run(move || accommodations::stored(&text))
            .await
            .map(Some),
        None => Ok(None),
    }
}
