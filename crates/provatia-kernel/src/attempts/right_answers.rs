//! Whether the answer to an item is right, as the result of an attempt and its
//! review say.

use provatia_qti::{AssessmentItem, OutcomeDeclaration, Single, VariableValue};
use provatia_qti_runtime::{ItemContent, ItemSession};

use crate::content::SCORE;

/// How far below its maximum a score may stay that sums decimal parts, such
/// as 0.7, 0.2, and 0.1, and still be the greatest.
const ROUNDING: f64 = 1e-9;

/// The `SCORE` of an item, and the greatest value it is declared to take.
pub(super) struct Score {
    pub(super) value: Option<f64>,
    pub(super) maximum: Option<f64>,
}

impl Score {
    /// That of `item` in `session`.
    pub(super) fn of(item: &AssessmentItem, session: &ItemSession) -> Self {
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

    /// The most points that an answer to `content` could earn: the greatest
    /// declared or, once the item is annulled, those that everyone has.
    pub(super) fn attainable(&self, content: &ItemContent) -> Option<f64> {
        if content.is_annulled() {
            self.value
        } else {
            self.maximum
        }
    }
}

/// The greatest `SCORE` that `item` declares, where it declares one.
pub(super) fn maximum_score(item: &AssessmentItem) -> Option<f64> {
    let maximum = declared_score(item)?.normal_maximum.as_ref()?;
    Some(*maximum.value())
}

/// The declaration of the `SCORE` of `item`, where it has one.
fn declared_score(item: &AssessmentItem) -> Option<&OutcomeDeclaration> {
    let mut outcomes = item.outcome_declarations.iter();
    outcomes.find(|outcome| outcome.identifier.as_str() == SCORE)
}

/// Whether the answer `session` holds to `content` is right, where it has a
/// correct response, is not annulled, and its score is not awaited: that the
/// score is the greatest says so also of another spelling the item takes, and a
/// response is compared only where the item declares no greatest, or 0, which a
/// wrong answer reaches too.
pub(super) fn is_right(content: &ItemContent, session: &ItemSession) -> Option<bool> {
    let mut awaited = session.unsettled_outcomes(content).into_iter();
    if content.is_annulled() || awaited.any(|outcome| outcome.as_str() == SCORE) {
        return None;
    }
    let solution = session.solution(content)?;
    let mut correct = solution
        .iter()
        .filter(|(_, correct)| !correct.is_null())
        .peekable();
    correct.peek()?;
    let score = Score::of(content.item(), session);
    Some(match (score.value, score.maximum) {
        (Some(score), Some(maximum)) if maximum > 0.0 => score > maximum - ROUNDING,
        _ => correct.all(|(response, correct)| {
            let given = session.variable(response);
            given.is_some_and(|given| given.matches(correct) == Some(true))
        }),
    })
}
