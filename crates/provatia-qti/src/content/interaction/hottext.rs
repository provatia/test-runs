//! The hottext interaction and the selectable runs of text in its content.

use super::{ChoiceAttributes, Prompt};
use crate::content::walk::walk_fields;
use crate::content::{self, BlockStatic, BodyPart, CommonAttributes, ContentModel, Inline, Walk};
use crate::diagnostics::Location;
use crate::read::{Attributes, Children, Read, Reporter};
use crate::simple_types::{Identifier, Lexical};
use crate::write::{self, WriteXml, Writer, WrittenAttributes};
use crate::xml::Element;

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

    pub(super) fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let response_identifier = attributes.required(reporter, "response-identifier");
        let max_choices = attributes.optional(reporter, "max-choices");
        let min_choices = attributes.optional(reporter, "min-choices");
        let data_min_selections_message =
            attributes.optional(reporter, "data-min-selections-message");
        let data_max_selections_message =
            attributes.optional(reporter, "data-max-selections-message");
        let common = CommonAttributes::read(reporter, attributes);
        let mut children = Children::new(reporter, element);
        let prompt = children.read_optional(reporter, "qti-prompt", Prompt::read);
        let content = super::read_block_statics(reporter, children, element);
        Ok(Self {
            response_identifier: response_identifier?,
            max_choices: max_choices?,
            min_choices: min_choices?,
            data_min_selections_message: data_min_selections_message?,
            data_max_selections_message: data_max_selections_message?,
            attributes: common?,
            prompt: prompt?,
            content: content?,
            location: Location::of(element),
        })
    }
}

impl WriteXml for HottextInteraction {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .with("response-identifier", &self.response_identifier)
            .with_optional("max-choices", self.max_choices.as_ref())
            .with_optional("min-choices", self.min_choices.as_ref())
            .with_optional(
                "data-min-selections-message",
                self.data_min_selections_message.as_ref(),
            )
            .with_optional(
                "data-max-selections-message",
                self.data_max_selections_message.as_ref(),
            );
        writer.elements(
            "qti-hottext-interaction",
            self.attributes.written(attributes),
            |writer| {
                write::each(writer, self.prompt.as_slice());
                write::each(writer, &self.content);
            },
        );
    }
}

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

impl Hottext {
    pub(crate) fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let choice = ChoiceAttributes::read(reporter, &mut attributes);
        let common = CommonAttributes::read(reporter, attributes);
        let content = content::read_mixed(reporter, element, ContentModel::INLINE_CHOICE);
        Ok(Self {
            choice: choice?,
            attributes: common?,
            content: content?,
            location: Location::of(element),
        })
    }
}

impl WriteXml for Hottext {
    fn write(&self, writer: &mut Writer) {
        let attributes = self.choice.written();
        content::write_mixed(
            writer,
            "qti-hottext",
            attributes,
            &self.attributes,
            &self.content,
        );
    }
}

walk_fields!(part Hottext { content });
