//! The choice and order interactions, and the simple choices they hold.

use super::{ChoiceAttributes, Prompt};
use crate::content::Orientation;
use crate::content::{CommonAttributes, FlowStatic};
use crate::diagnostics::Location;
use crate::element::element;
use crate::simple_types::{Identifier, Lexical};

/// A `qti-choice-interaction`: the candidate selects one or more of a set of
/// choices.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChoiceInteraction {
    /// The response variable that holds the identifiers of the choices
    /// selected.
    pub response_identifier: Identifier,
    /// Whether the choices are presented in a random order.
    pub shuffle: Option<Lexical<bool>>,
    /// The maximum number of choices the candidate may select; 0 means no
    /// limit, and absent means 1.
    pub max_choices: Option<Lexical<u64>>,
    /// The number of choices a valid response needs; absent means 0.
    pub min_choices: Option<Lexical<u64>>,
    /// Whether the choices are arranged horizontally or vertically.
    pub orientation: Option<Orientation>,
    /// The message shown when fewer than `min_choices` are selected.
    pub data_min_selections_message: Option<String>,
    /// The message shown when more than `max_choices` are selected.
    pub data_max_selections_message: Option<String>,
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// The question the choices answer.
    pub prompt: Option<Prompt>,
    /// The choices, in their authored order.
    pub choices: Vec<SimpleChoice>,
    /// Where it was read from.
    pub location: Location,
}

element!(part ChoiceInteraction at location = "qti-choice-interaction" [
    response_identifier, shuffle, max_choices, min_choices, orientation,
    data_min_selections_message, data_max_selections_message, ..attributes
] { prompt, #[non_empty] choices });

impl ChoiceInteraction {
    /// The maximum number of choices the candidate may select, 0 meaning no
    /// limit.
    #[must_use]
    pub fn max_choices(&self) -> u64 {
        self.max_choices.as_ref().map_or(1, |value| *value.value())
    }

    /// Whether the choices are presented in a random order.
    #[must_use]
    pub fn shuffles(&self) -> bool {
        self.shuffle.as_ref().is_some_and(|value| *value.value())
    }
}

/// A `qti-order-interaction`: the candidate puts the choices, or as many of
/// them as `min-choices` and `max-choices` ask for, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrderInteraction {
    /// The response variable that holds the identifiers of the choices in
    /// the order the candidate gives them.
    pub response_identifier: Identifier,
    /// Whether the choices are presented in a random order.
    pub shuffle: Option<Lexical<bool>>,
    /// The number of choices the candidate must order; absent means all of
    /// them, and `max_choices` is then ignored.
    pub min_choices: Option<Lexical<u64>>,
    /// The number of choices the candidate may order; absent means all of them.
    pub max_choices: Option<Lexical<u64>>,
    /// Whether the order runs horizontally or vertically.
    pub orientation: Option<Orientation>,
    /// The message shown when fewer than `min_choices` are ordered.
    pub data_min_selections_message: Option<String>,
    /// The message shown when more than `max_choices` are ordered.
    pub data_max_selections_message: Option<String>,
    /// The width of the container of the choices, in pixels.
    pub data_choices_container_width: Option<Lexical<u64>>,
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// The instruction to order the choices.
    pub prompt: Option<Prompt>,
    /// The choices, in the order first presented unless they are shuffled.
    pub choices: Vec<SimpleChoice>,
    /// Where it was read from.
    pub location: Location,
}

element!(part OrderInteraction at location = "qti-order-interaction" [
    response_identifier, shuffle, min_choices, max_choices, orientation,
    data_min_selections_message, data_max_selections_message, data_choices_container_width,
    ..attributes
] { prompt, #[non_empty] choices });

impl OrderInteraction {
    /// The number of choices the candidate may order, 0 meaning no limit:
    /// `max_choices` applies only beside `min_choices` (QTI 3.0.1
    /// information model, section 5.97.2).
    #[must_use]
    pub fn max_choices(&self) -> u64 {
        match (&self.min_choices, &self.max_choices) {
            (Some(_), Some(max)) => *max.value(),
            (None, _) | (_, None) => 0,
        }
    }

    /// Whether the choices are presented in a random order.
    #[must_use]
    pub fn shuffles(&self) -> bool {
        self.shuffle.as_ref().is_some_and(|value| *value.value())
    }
}

/// A `qti-simple-choice`: one choice of a choice or order interaction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SimpleChoice {
    /// Its attributes as a choice.
    pub choice: ChoiceAttributes,
    /// Whether the choice keeps its position when the choices are shuffled.
    pub fixed: Option<Lexical<bool>>,
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// The content presented as the choice, in document order.
    pub content: Vec<FlowStatic>,
    /// Where the choice was read from.
    pub location: Location,
}

element!(part SimpleChoice at location = "qti-simple-choice" [
    ..choice, fixed, ..attributes
] mixed { content in CHOICE });

impl SimpleChoice {
    /// Whether the choice keeps its position when the choices are shuffled.
    #[must_use]
    pub fn is_fixed(&self) -> bool {
        self.fixed.as_ref().is_some_and(|value| *value.value())
    }
}
