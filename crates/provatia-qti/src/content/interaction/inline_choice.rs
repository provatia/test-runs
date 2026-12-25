//! The inline choice interaction, its choices, and its label.

use super::ChoiceAttributes;
use crate::content::{CommonAttributes, Inline};
use crate::diagnostics::Location;
use crate::element::element;
use crate::simple_types::{Identifier, Lexical};

/// A `qti-inline-choice-interaction`: the candidate selects one of a set of
/// texts within a line of content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InlineChoiceInteraction {
    /// The response variable that holds the identifier of the choice
    /// selected.
    pub response_identifier: Identifier,
    /// Whether the choices are presented in a random order.
    pub shuffle: Option<Lexical<bool>>,
    /// Whether a choice must be selected for a valid response; absent means
    /// false.
    pub required: Option<Lexical<bool>>,
    /// The number of choices a valid response needs; absent means 0.
    pub min_choices: Option<Lexical<u64>>,
    /// The message shown when fewer than `min_choices` choices are selected.
    pub data_min_selections_message: Option<String>,
    /// The text shown while no choice is selected.
    pub data_prompt: Option<String>,
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// The visible label of the interaction.
    pub label: Option<Label>,
    /// The choices, in their authored order.
    pub choices: Vec<InlineChoice>,
    /// Where it was read from.
    pub location: Location,
}

element!(part InlineChoiceInteraction at location = "qti-inline-choice-interaction" [
    response_identifier, shuffle, required, min_choices, data_min_selections_message, data_prompt,
    ..attributes
] { label, #[non_empty] choices });

impl InlineChoiceInteraction {
    /// Whether the choices are presented in a random order.
    #[must_use]
    pub fn shuffles(&self) -> bool {
        self.shuffle.as_ref().is_some_and(|value| *value.value())
    }
}

/// A `qti-label`: the label presented beside an inline choice interaction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Label {
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// The text and inline content, in document order.
    pub content: Vec<Inline>,
}

element!(part Label = "qti-label" [..attributes] mixed { content in INLINE_CHOICE });

/// A `qti-inline-choice`: one choice of an inline choice interaction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InlineChoice {
    /// Its attributes as a choice.
    pub choice: ChoiceAttributes,
    /// Whether the choice keeps its position when the choices are shuffled.
    pub fixed: Option<Lexical<bool>>,
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// The text and inline content, in document order.
    pub content: Vec<Inline>,
    /// Where the choice was read from.
    pub location: Location,
}

element!(part InlineChoice at location = "qti-inline-choice" [
    ..choice, fixed, ..attributes
] mixed { content in INLINE_CHOICE });

impl InlineChoice {
    /// Whether the choice keeps its position when the choices are shuffled.
    #[must_use]
    pub fn is_fixed(&self) -> bool {
        self.fixed.as_ref().is_some_and(|value| *value.value())
    }
}
