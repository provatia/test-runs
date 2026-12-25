//! The choice and order interactions, and the simple choices they hold.

use super::{ChoiceAttributes, Prompt};
use crate::content::Orientation;
use crate::content::walk::walk_fields;
use crate::content::{self, CommonAttributes, ContentModel, FlowStatic};
use crate::diagnostics::Location;
use crate::read::{Attributes, Children, Read, Reporter};
use crate::simple_types::{Identifier, Lexical};
use crate::write::{self, WriteXml, Writer, WrittenAttributes};
use crate::xml::Element;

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

    pub(super) fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let response_identifier = attributes.required(reporter, "response-identifier");
        let shuffle = attributes.optional(reporter, "shuffle");
        let max_choices = attributes.optional(reporter, "max-choices");
        let min_choices = attributes.optional(reporter, "min-choices");
        let orientation = attributes.optional(reporter, "orientation");
        let data_min_selections_message =
            attributes.optional(reporter, "data-min-selections-message");
        let data_max_selections_message =
            attributes.optional(reporter, "data-max-selections-message");
        let common = CommonAttributes::read(reporter, attributes);
        let mut children = Children::new(reporter, element);
        let prompt = children.read_optional(reporter, "qti-prompt", Prompt::read);
        let choices = children.at_least_one(reporter, "qti-simple-choice", SimpleChoice::read);
        children.finish(reporter);
        Ok(Self {
            response_identifier: response_identifier?,
            shuffle: shuffle?,
            max_choices: max_choices?,
            min_choices: min_choices?,
            orientation: orientation?,
            data_min_selections_message: data_min_selections_message?,
            data_max_selections_message: data_max_selections_message?,
            attributes: common?,
            prompt: prompt?,
            choices: choices?,
            location: Location::of(element),
        })
    }
}

impl WriteXml for ChoiceInteraction {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .with("response-identifier", &self.response_identifier)
            .with_optional("shuffle", self.shuffle.as_ref())
            .with_optional("max-choices", self.max_choices.as_ref())
            .with_optional("min-choices", self.min_choices.as_ref())
            .with_optional("orientation", self.orientation)
            .with_optional(
                "data-min-selections-message",
                self.data_min_selections_message.as_ref(),
            )
            .with_optional(
                "data-max-selections-message",
                self.data_max_selections_message.as_ref(),
            );
        writer.elements(
            "qti-choice-interaction",
            self.attributes.written(attributes),
            |writer| {
                write::each(writer, self.prompt.as_slice());
                write::each(writer, &self.choices);
            },
        );
    }
}

walk_fields!(part ChoiceInteraction { prompt, #[non_empty] choices });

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

    pub(super) fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let response_identifier = attributes.required(reporter, "response-identifier");
        let shuffle = attributes.optional(reporter, "shuffle");
        let min_choices = attributes.optional(reporter, "min-choices");
        let max_choices = attributes.optional(reporter, "max-choices");
        let orientation = attributes.optional(reporter, "orientation");
        let data_min_selections_message =
            attributes.optional(reporter, "data-min-selections-message");
        let data_max_selections_message =
            attributes.optional(reporter, "data-max-selections-message");
        let data_choices_container_width =
            attributes.optional(reporter, "data-choices-container-width");
        let common = CommonAttributes::read(reporter, attributes);
        let mut children = Children::new(reporter, element);
        let prompt = children.read_optional(reporter, "qti-prompt", Prompt::read);
        let choices = children.at_least_one(reporter, "qti-simple-choice", SimpleChoice::read);
        children.finish(reporter);
        Ok(Self {
            response_identifier: response_identifier?,
            shuffle: shuffle?,
            min_choices: min_choices?,
            max_choices: max_choices?,
            orientation: orientation?,
            data_min_selections_message: data_min_selections_message?,
            data_max_selections_message: data_max_selections_message?,
            data_choices_container_width: data_choices_container_width?,
            attributes: common?,
            prompt: prompt?,
            choices: choices?,
            location: Location::of(element),
        })
    }
}

impl WriteXml for OrderInteraction {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .with("response-identifier", &self.response_identifier)
            .with_optional("shuffle", self.shuffle.as_ref())
            .with_optional("min-choices", self.min_choices.as_ref())
            .with_optional("max-choices", self.max_choices.as_ref())
            .with_optional("orientation", self.orientation)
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
            "qti-order-interaction",
            self.attributes.written(attributes),
            |writer| {
                write::each(writer, self.prompt.as_slice());
                write::each(writer, &self.choices);
            },
        );
    }
}

walk_fields!(part OrderInteraction { prompt, #[non_empty] choices });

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

impl SimpleChoice {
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
        let content = content::read_mixed(reporter, element, ContentModel::CHOICE);
        Ok(Self {
            choice: choice?,
            fixed: fixed?,
            attributes: common?,
            content: content?,
            location: Location::of(element),
        })
    }
}

impl WriteXml for SimpleChoice {
    fn write(&self, writer: &mut Writer) {
        let attributes = self
            .choice
            .written()
            .with_optional("fixed", self.fixed.as_ref());
        content::write_mixed(
            writer,
            "qti-simple-choice",
            attributes,
            &self.attributes,
            &self.content,
        );
    }
}

walk_fields!(part SimpleChoice { content });
