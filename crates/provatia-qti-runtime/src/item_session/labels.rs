//! The labels of the choices of an item whose only interaction is a choice
//! interaction numbered by a class of the QTI 3 shared vocabulary, sections
//! 1.2.1.1 to 1.2.1.3, as a player that applies it shows them: each choice
//! presented counts, in the order of the session, and the label is the
//! place's numeral in the class's counter style without its suffix.

use std::collections::BTreeMap;

use provatia_qti::content::BodyPart;
use provatia_qti::{AssessmentItem, Identifier};

use super::interaction::Interaction;

/// The counter style a class of the shared vocabulary names: `decimal`,
/// `lower-alpha`, and `upper-alpha` of CSS Counter Styles Level 3, section
/// 6.1, the two alphabetic ones counting a, b, …, z, aa, ab, and so on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Numbering {
    Decimal,
    LowerAlpha,
    UpperAlpha,
}

impl Numbering {
    /// The numbering of an interaction of the class `class`, where it names
    /// one of the three: the last of the vocabulary's rules wins, as in the
    /// player's stylesheet, so that `qti-labels-cjk-ideographic` leaves no
    /// label of these.
    fn of_class(class: &str) -> Option<Self> {
        let names: Vec<&str> = class.split_ascii_whitespace().collect();
        [
            ("qti-labels-cjk-ideographic", None),
            ("qti-labels-upper-alpha", Some(Self::UpperAlpha)),
            ("qti-labels-lower-alpha", Some(Self::LowerAlpha)),
            ("qti-labels-decimal", Some(Self::Decimal)),
        ]
        .into_iter()
        .find(|(name, _)| names.contains(name))
        .and_then(|(_, numbering)| numbering)
    }

    /// The label of the choice at `place`, counted from 0.
    fn label(self, place: usize) -> String {
        let alphabetic = |first: u8| {
            let mut letters = Vec::new();
            let mut rest = place + 1;
            while rest > 0 {
                rest -= 1;
                letters.push(char::from(first + u8::try_from(rest % 26).unwrap_or(0)));
                rest /= 26;
            }
            letters.iter().rev().collect()
        };
        match self {
            Self::Decimal => (place + 1).to_string(),
            Self::LowerAlpha => alphabetic(b'a'),
            Self::UpperAlpha => alphabetic(b'A'),
        }
    }
}

/// The choice interaction of an item, by the response variable it is bound
/// to, whose choices have labels, with their numbering.
#[derive(Debug, Clone)]
pub(crate) struct LabelledChoice {
    pub(crate) response: Identifier,
    numbering: Numbering,
}

impl LabelledChoice {
    /// The labelled choice interaction of `item`, whose interactions are
    /// `interactions`: one only where it is the item's only interaction and
    /// its class names a numbering.
    pub(crate) fn of(
        item: &AssessmentItem,
        interactions: &BTreeMap<Identifier, Interaction>,
    ) -> Option<Self> {
        if interactions.len() != 1 {
            return None;
        }
        let body = item.item_body.as_ref()?;
        let mut found = None;
        body.visit(|part| {
            if let BodyPart::ChoiceInteraction(interaction) = part {
                found = interaction
                    .attributes
                    .class
                    .as_deref()
                    .and_then(Numbering::of_class)
                    .map(|numbering| Self {
                        response: interaction.response_identifier.clone(),
                        numbering,
                    });
            }
        });
        found
    }

    /// The label of the choice at `place` among those presented, counted
    /// from 0.
    pub(crate) fn label(&self, place: usize) -> String {
        self.numbering.label(place)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alphabetic_labels_go_on_after_the_last_letter_with_two() {
        let labels: Vec<String> = [0, 1, 25, 26, 27, 701, 702]
            .into_iter()
            .map(|place| Numbering::LowerAlpha.label(place))
            .collect();
        assert_eq!(labels, ["a", "b", "z", "aa", "ab", "zz", "aaa"]);
    }

    #[test]
    fn decimal_and_upper_alpha_labels_count_from_one_and_from_a() {
        assert_eq!(
            (Numbering::Decimal.label(9), Numbering::UpperAlpha.label(2)),
            ("10".to_owned(), "C".to_owned())
        );
    }

    #[test]
    fn the_numbering_is_that_of_the_last_rule_of_the_vocabulary() {
        assert_eq!(
            [
                "qti-labels-decimal qti-labels-upper-alpha",
                "qti-labels-suffix-none qti-labels-lower-alpha",
                "qti-labels-upper-alpha qti-labels-cjk-ideographic",
                "qti-labels-none",
            ]
            .map(Numbering::of_class),
            [
                Some(Numbering::UpperAlpha),
                Some(Numbering::LowerAlpha),
                None,
                None
            ]
        );
    }
}
