//! The gap match interaction, the gaps in its content, and the texts and
//! images that fill them.

use super::{AssociableAttributes, ChoiceAttributes, Graphic, Prompt};
use crate::content::walk::{walk_fields, walk_variants};
use crate::content::{self, BlockStatic, BodyPart, CommonAttributes, ContentModel, Inline, Walk};
use crate::diagnostics::Location;
use crate::read::{self, Attributes, Children, Read, Reporter};
use crate::simple_types::{Identifier, Identifiers, Lexical};
use crate::write::{self, WriteXml, Writer, WrittenAttributes};
use crate::xml::Element;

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

    pub(super) fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let response_identifier = attributes.required(reporter, "response-identifier");
        let shuffle = attributes.optional(reporter, "shuffle");
        let min_associations = attributes.optional(reporter, "min-associations");
        let max_associations = attributes.optional(reporter, "max-associations");
        let data_min_selections_message =
            attributes.optional(reporter, "data-min-selections-message");
        let data_max_selections_message =
            attributes.optional(reporter, "data-max-selections-message");
        let data_choices_container_width =
            attributes.optional(reporter, "data-choices-container-width");
        let common = CommonAttributes::read(reporter, attributes);
        let mut children = Children::new(reporter, element);
        let prompt = children.read_optional(reporter, "qti-prompt", Prompt::read);
        let choices = GapChoice::read_at_least_one(reporter, &mut children, element);
        let content = super::read_block_statics(reporter, children, element);
        Ok(Self {
            response_identifier: response_identifier?,
            shuffle: shuffle?,
            min_associations: min_associations?,
            max_associations: max_associations?,
            data_min_selections_message: data_min_selections_message?,
            data_max_selections_message: data_max_selections_message?,
            data_choices_container_width: data_choices_container_width?,
            attributes: common?,
            prompt: prompt?,
            choices: choices?,
            content: content?,
            location: Location::of(element),
        })
    }
}

impl WriteXml for GapMatchInteraction {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .with("response-identifier", &self.response_identifier)
            .with_optional("shuffle", self.shuffle.as_ref())
            .with_optional("min-associations", self.min_associations.as_ref())
            .with_optional("max-associations", self.max_associations.as_ref())
            .with_optional(
                "data-min-selections-message",
                self.data_min_selections_message.as_ref(),
            )
            .with_optional(
                "data-max-selections-message",
                self.data_max_selections_message.as_ref(),
            )
            .with_optional(
                "data-choices-container-width",
                self.data_choices_container_width.as_ref(),
            );
        writer.elements(
            "qti-gap-match-interaction",
            self.attributes.written(attributes),
            |writer| {
                write::each(writer, self.prompt.as_slice());
                write::each(writer, &self.choices);
                write::each(writer, &self.content);
            },
        );
    }
}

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

    /// Reads the one or more gap choices `children` holds next, within
    /// `parent`.
    pub(super) fn read_at_least_one(
        reporter: &mut Reporter,
        children: &mut Children<'_>,
        parent: &Element,
    ) -> Read<Vec<Self>> {
        let mut choices = Vec::new();
        while let Some(element) = children
            .next_if(|name| matches!(read::qti_local(name), Some("qti-gap-text" | "qti-gap-img")))
        {
            choices.push(if read::qti_local(&element.name) == Some("qti-gap-text") {
                GapText::read(reporter, element)
                    .map(Box::new)
                    .map(GapChoice::Text)
            } else {
                GapImg::read(reporter, element)
                    .map(Box::new)
                    .map(GapChoice::Img)
            });
        }
        if choices.is_empty() {
            return reporter.reject(
                parent.position,
                format!(
                    "{} needs at least one qti-gap-text or qti-gap-img",
                    parent.qualified
                ),
            );
        }
        read::all(choices)
    }
}

impl WriteXml for GapChoice {
    fn write(&self, writer: &mut Writer) {
        match self {
            GapChoice::Text(text) => text.write(writer),
            GapChoice::Img(img) => img.write(writer),
        }
    }
}

walk_variants!(GapChoice { Text, Img });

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

impl GapText {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let choice = ChoiceAttributes::read(reporter, &mut attributes);
        let associable = AssociableAttributes::read(reporter, &mut attributes);
        let common = CommonAttributes::read(reporter, attributes);
        let content = content::read_mixed(reporter, element, ContentModel::INLINE_CHOICE);
        Ok(Self {
            choice: choice?,
            associable: associable?,
            attributes: common?,
            content: content?,
            location: Location::of(element),
        })
    }
}

impl WriteXml for GapText {
    fn write(&self, writer: &mut Writer) {
        let attributes = self.associable.written(self.choice.written());
        content::write_mixed(
            writer,
            "qti-gap-text",
            attributes,
            &self.attributes,
            &self.content,
        );
    }
}

walk_fields!(part GapText { content });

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

impl GapImg {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let choice = ChoiceAttributes::read(reporter, &mut attributes);
        let associable = AssociableAttributes::read(reporter, &mut attributes);
        let object_label = attributes.optional(reporter, "object-label");
        let top = attributes.optional(reporter, "top");
        let left = attributes.optional(reporter, "left");
        let common = CommonAttributes::read(reporter, attributes);
        let mut children = Children::new(reporter, element);
        let graphic = Graphic::read(reporter, &mut children, element);
        children.finish(reporter);
        Ok(Self {
            choice: choice?,
            associable: associable?,
            object_label: object_label?,
            top: top?,
            left: left?,
            attributes: common?,
            graphic: graphic?,
            location: Location::of(element),
        })
    }
}

impl WriteXml for GapImg {
    fn write(&self, writer: &mut Writer) {
        let attributes = self
            .associable
            .written(self.choice.written())
            .with_optional("object-label", self.object_label.as_ref())
            .with_optional("top", self.top.as_ref())
            .with_optional("left", self.left.as_ref());
        writer.elements(
            "qti-gap-img",
            self.attributes.written(attributes),
            |writer| self.graphic.write(writer),
        );
    }
}

walk_fields!(part GapImg { graphic });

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

impl Gap {
    pub(crate) fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let choice = ChoiceAttributes::read(reporter, &mut attributes);
        let match_group = attributes.optional(reporter, "match-group");
        let required = attributes.optional(reporter, "required");
        let common = CommonAttributes::read(reporter, attributes);
        Children::new(reporter, element).finish(reporter);
        Ok(Self {
            choice: choice?,
            match_group: match_group?,
            required: required?,
            attributes: common?,
            location: Location::of(element),
        })
    }
}

impl WriteXml for Gap {
    fn write(&self, writer: &mut Writer) {
        let attributes = self
            .choice
            .written()
            .with_optional("match-group", self.match_group.as_ref())
            .with_optional("required", self.required.as_ref());
        writer.empty("qti-gap", self.attributes.written(attributes));
    }
}

walk_fields!(part Gap {});
