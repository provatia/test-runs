//! The gap match interaction, the gaps in its content, and the texts and
//! images that fill them.

use super::{AssociableAttributes, ChoiceAttributes, Graphic, Prompt};
use crate::content::walk::walk_fields;
use crate::content::{BlockStatic, BodyPart, CommonAttributes, Inline, Walk};
use crate::diagnostics::Location;
use crate::element::{element, elements};
use crate::simple_types::{Identifier, Identifiers, Lexical};

/// A `qti-gap-match-interaction`: the candidate fills the gaps of a passage
/// with its texts and images.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GapMatchInteraction {
    /// The response variable that holds the pairs of a choice and the gap
    /// it fills.
    pub response_identifier: Identifier,
    /// Whether the texts and images, not the gaps, are presented in a random
    /// order.
    pub shuffle: Option<Lexical<bool>>,
    /// The number of gaps a valid response needs; absent means 0.
    pub min_associations: Option<Lexical<u64>>,
    /// The number of gaps the candidate may fill, 0 meaning no limit; absent
    /// means 1.
    pub max_associations: Option<Lexical<u64>>,
    /// The message shown when fewer than `min_associations` gaps are filled.
    pub data_min_selections_message: Option<String>,
    /// The message shown when more than `max_associations` gaps are filled.
    pub data_max_selections_message: Option<String>,
    /// The width of the container of the texts and images, in pixels.
    pub data_choices_container_width: Option<Lexical<u64>>,
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// The instruction to fill the gaps.
    pub prompt: Option<Prompt>,
    /// The texts and images that fill the gaps, in their authored order.
    pub choices: Vec<GapChoice>,
    /// The passage that holds the gaps.
    pub content: Vec<BlockStatic>,
    /// Where it was read from.
    pub location: Location,
}

element!(GapMatchInteraction at location = "qti-gap-match-interaction" [
    response_identifier, shuffle, min_associations, max_associations,
    data_min_selections_message, data_max_selections_message, data_choices_container_width,
    ..attributes
] { prompt, #[non_empty] choices, #[non_empty] content of BLOCK_STATIC });

impl GapMatchInteraction {
    /// The number of associations the candidate may make, 0 meaning no
    /// limit.
    #[must_use]
    pub fn max_associations(&self) -> u64 {
        self.max_associations
            .as_ref()
            .map_or(1, |value| *value.value())
    }

    /// Whether the gap texts and gap images are presented in a random
    /// order.
    #[must_use]
    pub fn shuffles(&self) -> bool {
        self.shuffle.as_ref().is_some_and(|value| *value.value())
    }

    /// The gaps of the content, in document order.
    #[must_use]
    pub fn gaps(&self) -> Vec<&Gap> {
        let mut gaps = Vec::new();
        self.content.walk(&mut |part| {
            if let BodyPart::Gap(gap) = part {
                gaps.push(gap);
            }
        });
        gaps
    }
}

// A block may be feedback the candidate may not see, so the last one goes
// too, though the XSD requires one.
walk_fields!(part GapMatchInteraction {
    prompt,
    #[non_empty] choices,
    content
});

/// What fills a gap: the QTI class `gapChoice`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GapChoice {
    /// `qti-gap-text`.
    Text(Box<GapText>),
    /// `qti-gap-img`.
    Img(Box<GapImg>),
}

impl GapChoice {
    /// Its attributes as a choice.
    #[must_use]
    pub fn choice(&self) -> &ChoiceAttributes {
        match self {
            GapChoice::Text(text) => &text.choice,
            GapChoice::Img(img) => &img.choice,
        }
    }

    /// The choices it may be associated with, and how often.
    #[must_use]
    pub fn associable(&self) -> &AssociableAttributes {
        match self {
            GapChoice::Text(text) => &text.associable,
            GapChoice::Img(img) => &img.associable,
        }
    }
}

elements!(part GapChoice, "qti-gap-text or qti-gap-img" {
    Text = "qti-gap-text",
    Img = "qti-gap-img"
});

/// A `qti-gap-text`: a run of text that fills a gap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GapText {
    /// Its attributes as a choice.
    pub choice: ChoiceAttributes,
    /// The choices it may be associated with, and how often.
    pub associable: AssociableAttributes,
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// The text and inline content, in document order.
    pub content: Vec<Inline>,
    /// Where the gap text was read from.
    pub location: Location,
}

element!(part GapText at location = "qti-gap-text" [
    ..choice, ..associable, ..attributes
] mixed { content in INLINE_CHOICE });

/// A `qti-gap-img`: an image that fills a gap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GapImg {
    /// Its attributes as a choice.
    pub choice: ChoiceAttributes,
    /// The choices it may be associated with, and how often.
    pub associable: AssociableAttributes,
    /// A label for the image.
    pub object_label: Option<String>,
    /// The vertical position of the image's top left corner.
    pub top: Option<String>,
    /// The horizontal position of the image's top left corner.
    pub left: Option<String>,
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// The image.
    pub graphic: Graphic,
    /// Where the gap image was read from.
    pub location: Location,
}

element!(part GapImg at location = "qti-gap-img" [
    ..choice, ..associable, object_label, top, left, ..attributes
] { graphic });

/// A `qti-gap`: a place in the passage of a gap match interaction that a
/// text or an image fills.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gap {
    /// Its attributes as a choice.
    pub choice: ChoiceAttributes,
    /// The texts and images that may fill the gap; absent means any.
    pub match_group: Option<Identifiers>,
    /// Whether the gap must be filled for a valid response; absent means
    /// false.
    pub required: Option<Lexical<bool>>,
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// Where the gap was read from.
    pub location: Location,
}

element!(part Gap at location = "qti-gap" [..choice, match_group, required, ..attributes] {});
