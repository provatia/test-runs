//! What the kernel says of an item without reading its document: what a list
//! of content says, kept beside the content object, and what is wrong with
//! its key and which materials it declares, kept beside the version.

use provatia_qti::{AssessmentItem, CompanionMaterialsInfo};
use serde::Serialize;
use utoipa::ToSchema;

use super::interactions;

/// The outcome variable that holds the score of an item.
pub(crate) const SCORE: &str = "SCORE";

/// What is wrong with the key of an item.
#[derive(Debug, Clone, Copy, Serialize, ToSchema, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub(super) enum KeyFault {
    /// No response to the item scores.
    ScoresNobody,
    /// Its key holds a value that no candidate can give, and may still give
    /// points for another.
    UnmatchedKey,
}

impl KeyFault {
    /// What is wrong with the key of `item`, if anything is.
    pub(super) fn of(item: &AssessmentItem) -> Option<Self> {
        if item.scores_nobody() {
            Some(Self::ScoresNobody)
        } else {
            (!item.unmatched_keys().is_empty()).then_some(Self::UnmatchedKey)
        }
    }
}

/// What an item asks of a candidate, what it gives for it, what is wrong with
/// its key, and which materials it declares.
#[derive(Debug, Clone)]
pub(super) struct ItemSummary {
    /// The name of each kind of interaction it holds, as
    /// [`interactions::names`] gives it.
    pub(super) interactions: Vec<String>,
    /// The maximum it declares for its `SCORE`, if any.
    pub(super) maximum_score: Option<f64>,
    /// What is wrong with its key, if anything is.
    pub(super) key_fault: Option<KeyFault>,
    /// The token of each kind of companion material it declares.
    pub(super) companion_materials: Vec<&'static str>,
}

impl ItemSummary {
    /// What the kernel says of `item`.
    pub(super) fn of(item: &AssessmentItem) -> Self {
        let description = item.describe();
        let mut outcomes = description.outcomes.iter();
        let materials = item.companion_materials_info.iter();
        let mut companion_materials: Vec<_> = materials
            .flat_map(CompanionMaterialsInfo::materials)
            .map(|(kind, _)| kind.token())
            .collect();
        // They come by kind.
        companion_materials.dedup();
        Self {
            interactions: interactions::names(&description.interactions),
            maximum_score: outcomes
                .find(|outcome| outcome.identifier.as_str() == SCORE)
                .and_then(|score| score.maximum),
            key_fault: KeyFault::of(item),
            companion_materials,
        }
    }
}
