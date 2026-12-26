//! The associate and match interactions, and the associable choices they
//! hold.

use super::{AssociableAttributes, ChoiceAttributes, Prompt};
use crate::content::walk::walk_fields;
use crate::content::{CommonAttributes, FlowStatic};
use crate::diagnostics::Location;
use crate::element::read::{Children, Read, Reporter};
use crate::element::{Child, ChildField, element};
use crate::simple_types::{ExtensionAttribute, Identifier, Lexical};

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

element!(part AssociateInteraction at location = "qti-associate-interaction" [
    response_identifier, shuffle, max_associations, min_associations, ..attributes
] { prompt, #[non_empty] choices });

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
}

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

element!(part MatchInteraction at location = "qti-match-interaction" [
    response_identifier, shuffle, max_associations, min_associations,
    data_min_selections_message, data_max_selections_message, data_first_column_header,
    ..attributes
] { prompt, match_sets });

/// The two sets of a match interaction.
impl ChildField for [SimpleMatchSet; 2] {
    fn read_from(reporter: &mut Reporter, children: &mut Children<'_>) -> Read<Self> {
        let parent = children.parent();
        let sets: Vec<_> = children
            .take(|child| SimpleMatchSet::read_child(reporter, child, parent))
            .collect();
        match <[Read<SimpleMatchSet>; 2]>::try_from(sets) {
            Ok([sources, targets]) => Ok([sources?, targets?]),
            Err(sets) => {
                let count = sets.len();
                let wrong = format!("needs two qti-simple-match-set; it holds {count}");
                children.reject_parent(reporter, &wrong)
            }
        }
    }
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
}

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

element!(SimpleMatchSet = "qti-simple-match-set" [id, ..extensions] { choices });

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

element!(part SimpleAssociableChoice at location = "qti-simple-associable-choice" [
    ..choice, fixed, ..associable, ..attributes
] mixed { content in CHOICE });

impl SimpleAssociableChoice {
    /// Whether the choice keeps its position when the choices are shuffled.
    #[must_use]
    pub fn is_fixed(&self) -> bool {
        self.fixed.as_ref().is_some_and(|value| *value.value())
    }
}
