//! The hottext interaction and the selectable runs of text in its content.

use super::{ChoiceAttributes, Prompt};
use crate::content::walk::walk_fields;
use crate::content::{BlockStatic, BodyPart, CommonAttributes, Inline, Walk};
use crate::diagnostics::Location;
use crate::element::element;
use crate::simple_types::{Identifier, Lexical};

/// A `qti-hottext-interaction`: the candidate selects runs of text in a
/// passage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HottextInteraction {
    /// The response variable that holds the identifiers of the hottext
    /// selected.
    pub response_identifier: Identifier,
    /// The number of runs the candidate may select, 0 meaning no limit; absent
    /// means 1.
    pub max_choices: Option<Lexical<u64>>,
    /// The number of runs a valid response needs; absent means 0.
    pub min_choices: Option<Lexical<u64>>,
    /// The message shown when fewer than `min_choices` runs are selected.
    pub data_min_selections_message: Option<String>,
    /// The message shown when more than `max_choices` runs are selected.
    pub data_max_selections_message: Option<String>,
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// The question the hottext answers.
    pub prompt: Option<Prompt>,
    /// The passage that holds the selectable runs.
    pub content: Vec<BlockStatic>,
    /// Where it was read from.
    pub location: Location,
}

element!(HottextInteraction at location = "qti-hottext-interaction" [
    response_identifier, max_choices, min_choices, data_min_selections_message,
    data_max_selections_message, ..attributes
] { prompt, #[non_empty] content of BLOCK_STATIC });

impl HottextInteraction {
    /// The number of runs the candidate may select, 0 meaning no limit.
    #[must_use]
    pub fn max_choices(&self) -> u64 {
        self.max_choices.as_ref().map_or(1, |value| *value.value())
    }

    /// The hottexts of the passage, in document order.
    #[must_use]
    pub fn hottexts(&self) -> Vec<&Hottext> {
        let mut hottexts = Vec::new();
        self.content.walk(&mut |part| {
            if let BodyPart::Hottext(hottext) = part {
                hottexts.push(hottext);
            }
        });
        hottexts
    }
}

// A block may be feedback the candidate may not see, so the last one goes
// too, though the XSD requires one.
walk_fields!(part HottextInteraction { prompt, content });

/// A `qti-hottext`: a run of text the candidate may select in the passage of
/// a hottext interaction. Hidden, it stays in the passage and cannot be
/// selected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hottext {
    /// Its attributes as a choice.
    pub choice: ChoiceAttributes,
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// The text and inline content, in document order.
    pub content: Vec<Inline>,
    /// Where the hottext was read from.
    pub location: Location,
}

element!(part Hottext at location = "qti-hottext" [
    ..choice, ..attributes
] mixed { content in INLINE_CHOICE });
