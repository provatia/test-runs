//! The kind `essay`: a text that a candidate writes and a marker scores,
//! as an item of one extended text interaction.

use serde::Serialize;
use utoipa::ToSchema;

use super::choices::asked;
use super::points::Points;
use super::reading::Reading;
use super::scoring::{self, Scoring};
use super::texts::Text;
use super::tree::Element;
use super::{Ask, Written};

/// What an essay states beside its text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct Essay {
    /// The least number of words asked for.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, minimum = 1)]
    pub least_words: Option<u32>,
    /// The greatest number of words asked for.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, minimum = 1)]
    pub greatest_words: Option<u32>,
    /// How to mark an answer, which markers read beside each and candidates
    /// never do.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Text, nullable = false)]
    pub guide: Option<Text>,
}

impl Essay {
    /// The essay that answers `ask` as a part of an item.
    pub(super) fn write(&self, ask: &Ask<'_>) -> Written {
        // Beside the field stands how many words are written; the range asked
        // for has no attribute in QTI (INT-120).
        let interaction = Element::new("qti-extended-text-interaction")
            .with("response-identifier", ask.response)
            .with("class", "qti-counter-up")
            .with("data-counter-unit", "words")
            .with_optional("data-least-words", self.least_words)
            .with_optional("data-greatest-words", self.greatest_words);
        let mut body = asked(ask.text, interaction);
        body.extend(self.guide.as_ref().map(scoring::guide));
        Written {
            responses: vec![scoring::open_response(ask.response, "string")],
            body,
            scoring: Scoring::Marked(ask.points),
        }
    }

    /// The essay of the item of `reading`, and its points.
    pub(super) fn read(reading: &mut Reading<'_>) -> (Self, Option<Points>) {
        let words = |name: &str| reading.interaction.attribute(name)?.trim().parse().ok();
        let essay = Self {
            least_words: words("data-least-words"),
            greatest_words: words("data-greatest-words"),
            guide: reading.guide(),
        };
        (essay, reading.points_of_marker())
    }
}
