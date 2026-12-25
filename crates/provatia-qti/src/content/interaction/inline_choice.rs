//! The inline choice interaction, its choices, and its label.

use super::ChoiceAttributes;
use crate::content::walk::walk_fields;
use crate::content::{self, CommonAttributes, ContentModel, Inline};
use crate::diagnostics::Location;
use crate::read::{Attributes, Children, Read, Reporter};
use crate::simple_types::{Identifier, Lexical};
use crate::write::{self, WriteXml, Writer, WrittenAttributes};
use crate::xml::Element;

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

impl InlineChoiceInteraction {
    /// Whether the choices are presented in a random order.
    #[must_use]
    pub fn shuffles(&self) -> bool {
        self.shuffle.as_ref().is_some_and(|value| *value.value())
    }

    pub(super) fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let response_identifier = attributes.required(reporter, "response-identifier");
        let shuffle = attributes.optional(reporter, "shuffle");
        let required = attributes.optional(reporter, "required");
        let min_choices = attributes.optional(reporter, "min-choices");
        let data_min_selections_message =
            attributes.optional(reporter, "data-min-selections-message");
        let data_prompt = attributes.optional(reporter, "data-prompt");
        let common = CommonAttributes::read(reporter, attributes);
        let mut children = Children::new(reporter, element);
        let label = children.read_optional(reporter, "qti-label", Label::read);
        let choices = children.at_least_one(reporter, "qti-inline-choice", InlineChoice::read);
        children.finish(reporter);
        Ok(Self {
            response_identifier: response_identifier?,
            shuffle: shuffle?,
            required: required?,
            min_choices: min_choices?,
            data_min_selections_message: data_min_selections_message?,
            data_prompt: data_prompt?,
            attributes: common?,
            label: label?,
            choices: choices?,
            location: Location::of(element),
        })
    }
}

impl WriteXml for InlineChoiceInteraction {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .with("response-identifier", &self.response_identifier)
            .with_optional("shuffle", self.shuffle.as_ref())
            .with_optional("required", self.required.as_ref())
            .with_optional("min-choices", self.min_choices.as_ref())
            .with_optional(
                "data-min-selections-message",
                self.data_min_selections_message.as_ref(),
            )
            .with_optional("data-prompt", self.data_prompt.as_ref());
        writer.elements(
            "qti-inline-choice-interaction",
            self.attributes.written(attributes),
            |writer| {
                write::each(writer, self.label.as_slice());
                write::each(writer, &self.choices);
            },
        );
    }
}

walk_fields!(part InlineChoiceInteraction { label, #[non_empty] choices });

/// A `qti-label`: the label presented beside an inline choice interaction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Label {
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// The text and inline content, in document order.
    pub content: Vec<Inline>,
}

impl Label {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let attributes = CommonAttributes::read(reporter, Attributes::new(element));
        let content = content::read_mixed(reporter, element, ContentModel::INLINE_CHOICE);
        Ok(Self {
            attributes: attributes?,
            content: content?,
        })
    }
}

impl WriteXml for Label {
    fn write(&self, writer: &mut Writer) {
        content::write_mixed(
            writer,
            "qti-label",
            WrittenAttributes::new(),
            &self.attributes,
            &self.content,
        );
    }
}

walk_fields!(part Label { content });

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

impl InlineChoice {
    /// Whether the choice keeps its position when the choices are shuffled.
    #[must_use]
    pub fn is_fixed(&self) -> bool {
        self.fixed.as_ref().is_some_and(|value| *value.value())
    }

    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let choice = ChoiceAttributes::read(reporter, &mut attributes);
        let fixed = attributes.optional(reporter, "fixed");
        let common = CommonAttributes::read(reporter, attributes);
        let content = content::read_mixed(reporter, element, ContentModel::INLINE_CHOICE);
        Ok(Self {
            choice: choice?,
            fixed: fixed?,
            attributes: common?,
            content: content?,
            location: Location::of(element),
        })
    }
}

impl WriteXml for InlineChoice {
    fn write(&self, writer: &mut Writer) {
        let attributes = self
            .choice
            .written()
            .with_optional("fixed", self.fixed.as_ref());
        content::write_mixed(
            writer,
            "qti-inline-choice",
            attributes,
            &self.attributes,
            &self.content,
        );
    }
}

walk_fields!(part InlineChoice { content });
