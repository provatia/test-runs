//! What a list of content says of an item, kept beside its content object so
//! that the list reads no document.

use provatia_qti::AssessmentItem;

use super::interactions;

/// The outcome variable that holds the score of an item.
pub(crate) const SCORE: &str = "SCORE";

/// What an item asks of a candidate, and what it gives for it.
#[derive(Debug, Clone)]
pub(super) struct ItemSummary {
    /// The name of each kind of interaction it holds, as
    /// [`interactions::names`] gives it.
    pub(super) interactions: Vec<String>,
    /// The maximum it declares for its `SCORE`, if any.
    pub(super) maximum_score: Option<f64>,
}

impl ItemSummary {
    /// What a list says of `item`.
    pub(super) fn of(item: &AssessmentItem) -> Self {
        let description = item.describe();
        let mut outcomes = description.outcomes.iter();
        Self {
            interactions: interactions::names(&description.interactions),
            maximum_score: outcomes
                .find(|outcome| outcome.identifier.as_str() == SCORE)
                .and_then(|score| score.maximum),
        }
    }
}
