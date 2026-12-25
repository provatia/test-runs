//! The associate and match interactions, and the associable choices they
//! hold.

use super::{AssociableAttributes, ChoiceAttributes, Prompt};
use crate::content::walk::walk_fields;
use crate::content::{self, CommonAttributes, ContentModel, FlowStatic};
use crate::diagnostics::Location;
use crate::read::{Attributes, Children, Read, Reporter};
use crate::simple_types::{ExtensionAttribute, Identifier, Lexical};
use crate::write::{self, WriteXml, Writer, WrittenAttributes};
use crate::xml::Element;

/// A `qti-associate-interaction`: the candidate makes pairs of the choices.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssociateInteraction {
    /// The response variable that holds the pairs of choices associated.
    pub response_identifier: Identifier,
    /// Whether the choices are presented in a random order.
    pub shuffle: Option<Lexical<bool>>,
    /// The number of pairs the candidate may make, 0 meaning no limit; absent
    /// means 1.
    pub max_associations: Option<Lexical<u64>>,
    /// The number of pairs a valid response needs; absent means 0.
    pub min_associations: Option<Lexical<u64>>,
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// The question that asks for the associations.
    pub prompt: Option<Prompt>,
    /// The choices, in their authored order.
    pub choices: Vec<SimpleAssociableChoice>,
    /// Where it was read from.
    pub location: Location,
}

impl AssociateInteraction {
    /// The number of pairs the candidate may make, 0 meaning no limit.
    #[must_use]
    pub fn max_associations(&self) -> u64 {
        self.max_associations
            .as_ref()
            .map_or(1, |value| *value.value())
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
        let max_associations = attributes.optional(reporter, "max-associations");
        let min_associations = attributes.optional(reporter, "min-associations");
        let common = CommonAttributes::read(reporter, attributes);
        let mut children = Children::new(reporter, element);
        let prompt = children.read_optional(reporter, "qti-prompt", Prompt::read);
        let choices = children.at_least_one(
            reporter,
            "qti-simple-associable-choice",
            SimpleAssociableChoice::read,
        );
        children.finish(reporter);
        Ok(Self {
            response_identifier: response_identifier?,
            shuffle: shuffle?,
            max_associations: max_associations?,
            min_associations: min_associations?,
            attributes: common?,
            prompt: prompt?,
            choices: choices?,
            location: Location::of(element),
        })
    }
}

impl WriteXml for AssociateInteraction {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .with("response-identifier", &self.response_identifier)
            .with_optional("shuffle", self.shuffle.as_ref())
            .with_optional("max-associations", self.max_associations.as_ref())
            .with_optional("min-associations", self.min_associations.as_ref());
        writer.elements(
            "qti-associate-interaction",
            self.attributes.written(attributes),
            |writer| {
                write::each(writer, self.prompt.as_slice());
                write::each(writer, &self.choices);
            },
        );
    }
}

walk_fields!(part AssociateInteraction { prompt, #[non_empty] choices });

/// A `qti-match-interaction`: the candidate pairs choices of one set with
/// choices of the other.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatchInteraction {
    /// The response variable that holds the pairs of a source and a
    /// target matched.
    pub response_identifier: Identifier,
    /// Whether the choices of each set are presented in a random order.
    pub shuffle: Option<Lexical<bool>>,
    /// The number of pairs the candidate may make, 0 meaning no limit; absent
    /// means 1.
    pub max_associations: Option<Lexical<u64>>,
    /// The number of pairs a valid response needs; absent means 0.
    pub min_associations: Option<Lexical<u64>>,
    /// The message shown when fewer than `min_associations` pairs are made.
    pub data_min_selections_message: Option<String>,
    /// The message shown when more than `max_associations` pairs are made.
    pub data_max_selections_message: Option<String>,
    /// The text of the header cell where the row and column headers meet,
    /// when the sets are presented as a table.
    pub data_first_column_header: Option<String>,
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// The question that asks for the matches.
    pub prompt: Option<Prompt>,
    /// The sources of the pairs, then their targets.
    pub match_sets: [SimpleMatchSet; 2],
    /// Where it was read from.
    pub location: Location,
}

impl MatchInteraction {
    /// The number of associations the candidate may make, 0 meaning no
    /// limit.
    #[must_use]
    pub fn max_associations(&self) -> u64 {
        self.max_associations
            .as_ref()
            .map_or(1, |value| *value.value())
    }

    /// Whether the choices of each set are presented in a random order.
    #[must_use]
    pub fn shuffles(&self) -> bool {
        self.shuffle.as_ref().is_some_and(|value| *value.value())
    }

    pub(super) fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let response_identifier = attributes.required(reporter, "response-identifier");
        let shuffle = attributes.optional(reporter, "shuffle");
        let max_associations = attributes.optional(reporter, "max-associations");
        let min_associations = attributes.optional(reporter, "min-associations");
        let data_min_selections_message =
            attributes.optional(reporter, "data-min-selections-message");
        let data_max_selections_message =
            attributes.optional(reporter, "data-max-selections-message");
        let data_first_column_header = attributes.optional(reporter, "data-first-column-header");
        let common = CommonAttributes::read(reporter, attributes);
        let mut children = Children::new(reporter, element);
        let prompt = children.read_optional(reporter, "qti-prompt", Prompt::read);
        let match_sets: Vec<_> = children
            .repeated("qti-simple-match-set")
            .into_iter()
            .map(|set| SimpleMatchSet::read(reporter, set))
            .collect();
        children.finish(reporter);
        let match_sets = match <[Read<SimpleMatchSet>; 2]>::try_from(match_sets) {
            Ok([sources, targets]) => sources.and_then(|sources| Ok([sources, targets?])),
            Err(match_sets) => reporter.reject(
                element.position,
                format!(
                    "{} needs two qti-simple-match-set; it holds {}",
                    element.qualified,
                    match_sets.len()
                ),
            ),
        };
        Ok(Self {
            response_identifier: response_identifier?,
            shuffle: shuffle?,
            max_associations: max_associations?,
            min_associations: min_associations?,
            data_min_selections_message: data_min_selections_message?,
            data_max_selections_message: data_max_selections_message?,
            data_first_column_header: data_first_column_header?,
            attributes: common?,
            prompt: prompt?,
            match_sets: match_sets?,
            location: Location::of(element),
        })
    }
}

impl WriteXml for MatchInteraction {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .with("response-identifier", &self.response_identifier)
            .with_optional("shuffle", self.shuffle.as_ref())
            .with_optional("max-associations", self.max_associations.as_ref())
            .with_optional("min-associations", self.min_associations.as_ref())
            .with_optional(
                "data-min-selections-message",
                self.data_min_selections_message.as_ref(),
            )
            .with_optional(
                "data-max-selections-message",
                self.data_max_selections_message.as_ref(),
            )
            .with_optional(
                "data-first-column-header",
                self.data_first_column_header.as_ref(),
            );
        writer.elements(
            "qti-match-interaction",
            self.attributes.written(attributes),
            |writer| {
                write::each(writer, self.prompt.as_slice());
                write::each(writer, &self.match_sets);
            },
        );
    }
}

walk_fields!(part MatchInteraction { prompt, match_sets });

/// A `qti-simple-match-set`: one of the two sets of a match interaction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SimpleMatchSet {
    /// Its identifier, unique in the document.
    pub id: Option<Identifier>,
    /// Its further attributes, such as `data-*` attributes, kept as written.
    pub extensions: Vec<ExtensionAttribute>,
    /// The choices, in their authored order.
    pub choices: Vec<SimpleAssociableChoice>,
}

impl SimpleMatchSet {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let id = attributes.optional(reporter, "id");
        let extensions = attributes.finish_with_extensions(reporter);
        let mut children = Children::new(reporter, element);
        let choices = children.each(
            reporter,
            "qti-simple-associable-choice",
            SimpleAssociableChoice::read,
        );
        children.finish(reporter);
        Ok(Self {
            id: id?,
            extensions,
            choices: choices?,
        })
    }
}

impl WriteXml for SimpleMatchSet {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .with_optional("id", self.id.as_ref())
            .with_extensions(&self.extensions);
        writer.elements("qti-simple-match-set", attributes, |writer| {
            write::each(writer, &self.choices);
        });
    }
}

walk_fields!(SimpleMatchSet { choices });

/// A `qti-simple-associable-choice`: a choice of an associate interaction or
/// of a set of a match interaction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SimpleAssociableChoice {
    /// Its attributes as a choice.
    pub choice: ChoiceAttributes,
    /// Whether the choice keeps its position when the choices are shuffled.
    pub fixed: Option<Lexical<bool>>,
    /// The choices it may be associated with, and how often.
    pub associable: AssociableAttributes,
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// The content presented as the choice, in document order.
    pub content: Vec<FlowStatic>,
    /// Where the choice was read from.
    pub location: Location,
}

impl SimpleAssociableChoice {
    /// Whether the choice keeps its position when the choices are shuffled.
    #[must_use]
    pub fn is_fixed(&self) -> bool {
        self.fixed.as_ref().is_some_and(|value| *value.value())
    }

    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let choice = ChoiceAttributes::read(reporter, &mut attributes);
        let fixed = attributes.optional(reporter, "fixed");
        let associable = AssociableAttributes::read(reporter, &mut attributes);
        let common = CommonAttributes::read(reporter, attributes);
        let content = content::read_mixed(reporter, element, ContentModel::CHOICE);
        Ok(Self {
            choice: choice?,
            fixed: fixed?,
            associable: associable?,
            attributes: common?,
            content: content?,
            location: Location::of(element),
        })
    }
}

impl WriteXml for SimpleAssociableChoice {
    fn write(&self, writer: &mut Writer) {
        let attributes = self.associable.written(
            self.choice
                .written()
                .with_optional("fixed", self.fixed.as_ref()),
        );
        content::write_mixed(
            writer,
            "qti-simple-associable-choice",
            attributes,
            &self.attributes,
            &self.content,
        );
    }
}

walk_fields!(part SimpleAssociableChoice { content });
