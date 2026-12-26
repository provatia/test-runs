//! The answers of a completed attempt: each item it was given, opened or
//! not, with the greatest score it declares and what the right answer was, for
//! a client that explains a score.

use std::collections::BTreeMap;
use std::ops::RangeInclusive;
use std::sync::Arc;

use axum::Json;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use provatia_api::QtiValue;
use provatia_qti::{AssessmentItem, Identifier, OutcomeDeclaration, Single, VariableValue};
use provatia_qti_runtime::{ItemContent, ItemSession};
use serde::Serialize;
use serde_json::Value;
use utoipa::ToSchema;

use crate::api::problem::{ApiCredentialProblems, ApiError, Problem};
use crate::attempts::presentation::last_number;
use crate::attempts::recorded;
use crate::attempts::result::not_found;
use crate::attempts::session::AttemptSession;
use crate::content::SCORE;
use crate::content::cache::ContentCache;
use crate::content::cached_test::CachedTest;
use crate::id::{AttemptId, ItemId};
use crate::tenancy::authentication::Credential;
use crate::tenancy::scope::Scope;

/// How far below its maximum a score may stay that sums decimal parts, such
/// as 0.7, 0.2, and 0.1, and still be the greatest.
const ROUNDING: f64 = 1e-9;

/// The answers of a completed attempt.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct AttemptAnswers {
    /// Each item the candidate was given, in the order of its number, and
    /// then each presented that holds no question. One that a pre-condition
    /// or a branch rule passed over is left out.
    answers: Vec<Answer>,
}

/// An item a completed attempt was given, as it was answered.
#[derive(Debug, Serialize, ToSchema)]
struct Answer {
    /// The item's key, as the result names it.
    key: String,
    /// The number of the item's first question, which the item view stated;
    /// absent for an item that holds none.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, minimum = 1)]
    number: Option<usize>,
    /// The number of its last question, where the item stands for several.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, minimum = 2)]
    last_number: Option<usize>,
    /// The item's title.
    title: String,
    item: ItemId,
    /// The number of the item version that scored it or, of an item not
    /// opened, that would have.
    #[schema(minimum = 1)]
    version: i32,
    /// Whether the candidate opened it: the result lists an item opened among
    /// its `items`, and any other among its `unopened_items`.
    opened: bool,
    /// The greatest value that version declares its `SCORE` normally takes,
    /// where it does, or the points of the item, where it is annulled.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    maximum_score: Option<f64>,
    /// Whether the answer is right: the item's `SCORE` is `maximum_score` or,
    /// where that is absent or 0, its responses match the correct ones.
    /// Absent for an item without a correct response, for one annulled, and
    /// while its `SCORE` is awaited.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    correct: Option<bool>,
    /// The labels of the choices chosen, as the candidate saw them, of an
    /// item opened whose only interaction is a choice with labels.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    chosen_labels: Option<Vec<String>>,
    /// The labels of the right choices, where `chosen_labels` is given.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    correct_labels: Option<Vec<String>>,
    /// The correct response of each response variable of an item opened, in
    /// the JSON binding of QTI values, NULL where it has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, value_type = Option<BTreeMap<String, QtiValue>>)]
    correct_responses: Option<BTreeMap<Identifier, Value>>,
}

#[utoipa::path(
    get,
    path = "/attempts/{attempt}/result/answers",
    operation_id = "get_result_answers",
    tag = "results",
    summary = "Retrieve what a completed attempt answered, and what was right",
    description = "Each item the completed attempt was given, in the order of its number, whether the candidate opened \
                   it, the greatest score it declares, and, of one opened, whether the answer is right and the \
                   correct response. The answer holds the answer key of each item opened, whatever the review policy \
                   shows the candidate.",
    params(("attempt" = AttemptId, Path, description = "The attempt")),
    responses(
        (status = 200, description = "The answers", body = AttemptAnswers),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such attempt, an identifier of another type, or an attempt not completed: `not_found`", body = Problem, content_type = "application/problem+json"),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["results:read"])),
)]
pub(crate) async fn get(
    credential: Credential,
    State(cache): State<Arc<ContentCache>>,
    attempt: Result<Path<String>, PathRejection>,
) -> Result<Json<AttemptAnswers>, ApiError> {
    credential.require(Scope::ResultsRead)?;
    let id: AttemptId = provatia_api::from_path(&attempt?.0)?;
    let (mut transaction, attempt) =
        AttemptSession::begin_completed(&credential.database, &cache, (credential.tenant, id))
            .await?
            .ok_or_else(|| not_found(id))?;
    let delivered = attempt.delivered_content(&mut transaction).await?;
    transaction.commit().await?;
    let mut given: Vec<(usize, Option<RangeInclusive<usize>>)> = attempt
        .session
        .question_numbers(&delivered)
        .into_iter()
        .enumerate()
        .filter(|(index, numbers)| numbers.is_some() || attempt.was_presented(*index))
        .collect();
    given.sort_by_key(|(_, numbers)| {
        numbers
            .as_ref()
            .map_or(usize::MAX, |numbers| *numbers.start())
    });
    Ok(Json(AttemptAnswers {
        answers: given
            .into_iter()
            .map(|(index, numbers)| Answer::of(&attempt, &delivered, index, numbers.as_ref()))
            .collect::<Result<_, _>>()?,
    }))
}

impl Answer {
    /// The answer to the item at `index` of `attempt`, whose questions have
    /// `numbers` and whose candidate was given `delivered`.
    fn of(
        attempt: &AttemptSession,
        delivered: &CachedTest,
        index: usize,
        numbers: Option<&RangeInclusive<usize>>,
    ) -> Result<Self, ApiError> {
        let planned = attempt.planned(index)?;
        let (content, session) = attempt.item(&planned.key)?;
        let opened = attempt.was_presented(index);
        let shown = opened.then_some(&*session);
        let presented = shown.zip(delivered.item(&planned.key.reference));
        let score = Score::of(content.item(), &session);
        let judged = !content.is_annulled();
        Ok(Self {
            key: planned.key.to_string(),
            number: numbers.map(|numbers| *numbers.start()),
            last_number: numbers.and_then(last_number),
            title: content.item().title.clone(),
            item: planned.item,
            version: attempt.scored_version(planned),
            opened,
            maximum_score: if judged { score.maximum } else { score.value },
            correct: judged
                .then(|| is_correct(content, &session, &score))
                .flatten(),
            chosen_labels: presented.and_then(|(session, item)| session.chosen_labels(item)),
            correct_labels: presented
                .and_then(|(session, item)| session.correct_labels(content, item)),
            correct_responses: shown
                .and_then(|session| recorded::correct_responses(content, session)),
        })
    }
}

/// The `SCORE` of an item, and the greatest value it is declared to take.
struct Score {
    value: Option<f64>,
    maximum: Option<f64>,
}

impl Score {
    /// That of `item` in `session`.
    fn of(item: &AssessmentItem, session: &ItemSession) -> Self {
        let declared = declared_score(item);
        Self {
            value: declared
                .and_then(|score| session.variable(&score.identifier))
                .and_then(|score| match score {
                    VariableValue::Single(Single::Float(score)) => Some(score),
                    #[expect(clippy::cast_precision_loss, reason = "a score is far below 2^53")]
                    VariableValue::Single(Single::Integer(score)) => Some(score as f64),
                    _ => None,
                }),
            maximum: maximum_score(item),
        }
    }
}

/// The greatest `SCORE` that `item` declares, where it declares one.
pub(in crate::attempts) fn maximum_score(item: &AssessmentItem) -> Option<f64> {
    let maximum = declared_score(item)?.normal_maximum.as_ref()?;
    Some(*maximum.value())
}

/// The declaration of the `SCORE` of `item`, where it has one.
fn declared_score(item: &AssessmentItem) -> Option<&OutcomeDeclaration> {
    let mut outcomes = item.outcome_declarations.iter();
    outcomes.find(|outcome| outcome.identifier.as_str() == SCORE)
}

/// Whether the answer `session` holds to `content` is right, where it has a
/// correct response and its `score` is not awaited: that the score is the
/// greatest says so also of another spelling the item takes, and a response is
/// compared only where the item declares no greatest, or 0, which a wrong
/// answer reaches too.
fn is_correct(content: &ItemContent, session: &ItemSession, score: &Score) -> Option<bool> {
    let mut awaited = session.unsettled_outcomes(content).into_iter();
    if awaited.any(|outcome| outcome.as_str() == SCORE) {
        return None;
    }
    let solution = session.solution(content)?;
    let mut correct = solution
        .iter()
        .filter(|(_, correct)| !correct.is_null())
        .peekable();
    correct.peek()?;
    Some(match (score.value, score.maximum) {
        (Some(score), Some(maximum)) if maximum > 0.0 => score > maximum - ROUNDING,
        _ => correct.all(|(response, correct)| {
            let given = session.variable(response);
            given.is_some_and(|given| given.matches(correct) == Some(true))
        }),
    })
}
