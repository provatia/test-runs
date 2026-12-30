//! Interactions whose responses select choices: the choice, graphic order,
//! hotspot, hottext, inline choice, and order interactions.

use std::collections::BTreeSet;

use provatia_qti::content::{
    ChoiceAttributes, ChoiceInteraction, GraphicOrderInteraction, HotspotInteraction,
    HottextInteraction, InlineChoiceInteraction, OrderInteraction,
};
use provatia_qti::{Identifier, Single, VariableValue};

use super::{Bound, Interaction, InvalidResponse, Limit};

/// The choices an interaction offers, of which a response selects distinct
/// ones within the limit `max`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Choices {
    offered: BTreeSet<Identifier>,
    max: Limit,
}

impl Choices {
    /// The choices `offered`, of which a response selects at most `max`.
    fn of<'c>(offered: impl IntoIterator<Item = &'c ChoiceAttributes>, max: u64) -> Interaction {
        Interaction::Choices(Self {
            offered: offered
                .into_iter()
                .map(|choice| choice.identifier.clone())
                .collect(),
            max: Limit::of(max),
        })
    }

    /// Checks a response: each value one of the choices offered, none
    /// repeated, and at most the maximum of them.
    pub(super) fn validate(&self, value: &VariableValue) -> Result<(), InvalidResponse> {
        let mut selected = BTreeSet::new();
        for single in value.singles() {
            let Single::Identifier(choice) = single else {
                continue;
            };
            if !self.offered.contains(choice) {
                return Err(InvalidResponse::NotAChoice(choice.clone()));
            }
            if !selected.insert(choice) {
                return Err(InvalidResponse::RepeatedChoice(choice.clone()));
            }
        }
        if !self.max.admits(selected.len()) {
            return Err(InvalidResponse::TooManyChoices(self.max.most()));
        }
        Ok(())
    }
}

/// Implements [`Bound`] for each interaction named whose choices, in its
/// field `choices`, it offers up to its `max-choices`.
macro_rules! bound_by_max_choices {
    ($($interaction:ident),+) => {
        $(impl Bound for $interaction {
            fn bound(&self) -> (&Identifier, Interaction) {
                let choices = self.choices.iter().map(|choice| &choice.choice);
                (
                    &self.response_identifier,
                    Choices::of(choices, self.max_choices()),
                )
            }
        })+
    };
}

bound_by_max_choices!(
    ChoiceInteraction,
    GraphicOrderInteraction,
    HotspotInteraction,
    OrderInteraction
);

impl Bound for HottextInteraction {
    fn bound(&self) -> (&Identifier, Interaction) {
        let choices = self.hottexts().into_iter().map(|hottext| &hottext.choice);
        (
            &self.response_identifier,
            Choices::of(choices, self.max_choices()),
        )
    }
}

impl Bound for InlineChoiceInteraction {
    fn bound(&self) -> (&Identifier, Interaction) {
        let choices = self.choices.iter().map(|choice| &choice.choice);
        // The interaction is bound to a variable of single cardinality, so
        // its responses hold one choice.
        (&self.response_identifier, Choices::of(choices, 1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item_session::interaction::{checked, interactions_of};

    fn identifiers(values: &[&'static str]) -> VariableValue {
        VariableValue::Multiple(
            values
                .iter()
                .map(|value| Single::Identifier(Identifier::from_static(value)))
                .collect(),
        )
    }

    #[test]
    fn a_hottext_interaction_offers_the_hottexts_of_its_passage_up_to_max_choices() {
        let response = Identifier::from_static("RESPONSE");
        let interactions = interactions_of(
            r#"<qti-response-declaration identifier="RESPONSE" cardinality="multiple" base-type="identifier"/>"#,
            r#"<qti-hottext-interaction response-identifier="RESPONSE">
                 <p><qti-hottext identifier="J">Jupiter</qti-hottext> and <qti-hottext identifier="S">Saturn</qti-hottext></p>
               </qti-hottext-interaction>"#,
        );
        let hottext = &interactions[&response];
        assert_eq!(
            hottext,
            &Interaction::Choices(Choices {
                offered: ["J", "S"].map(Identifier::from_static).into(),
                max: Limit::of(1),
            })
        );
        assert_eq!(checked(hottext, &identifiers(&["S"])), Ok(()));
        assert_eq!(
            checked(hottext, &identifiers(&["J", "S"])),
            Err(InvalidResponse::TooManyChoices(1))
        );
        assert_eq!(
            checked(hottext, &identifiers(&["J", "J"])),
            Err(InvalidResponse::RepeatedChoice(Identifier::from_static(
                "J"
            )))
        );
        assert_eq!(
            checked(hottext, &identifiers(&["M"])),
            Err(InvalidResponse::NotAChoice(Identifier::from_static("M")))
        );
    }

    #[test]
    fn an_inline_choice_interaction_offers_its_choices() {
        let response = Identifier::from_static("RESPONSE");
        let interactions = interactions_of(
            r#"<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"/>"#,
            r#"<p><qti-inline-choice-interaction response-identifier="RESPONSE">
                 <qti-inline-choice identifier="J">Jupiter</qti-inline-choice>
               </qti-inline-choice-interaction></p>"#,
        );
        let inline = &interactions[&response];
        let jupiter = VariableValue::Single(Single::Identifier(Identifier::from_static("J")));
        let mars = VariableValue::Single(Single::Identifier(Identifier::from_static("M")));
        assert_eq!(checked(inline, &jupiter), Ok(()));
        assert_eq!(
            checked(inline, &mars),
            Err(InvalidResponse::NotAChoice(Identifier::from_static("M")))
        );
    }

    #[test]
    fn an_order_interaction_limits_its_choices_only_beside_min_choices() {
        let sizes = Identifier::from_static("SIZES");
        let ordered = |values: &[&'static str]| {
            VariableValue::Ordered(
                values
                    .iter()
                    .map(|value| Single::Identifier(Identifier::from_static(value)))
                    .collect(),
            )
        };
        for (limits, outcome) in [
            ("", Ok(())),
            (
                r#"min-choices="1""#,
                Err(InvalidResponse::TooManyChoices(2)),
            ),
        ] {
            let interactions = interactions_of(
                r#"<qti-response-declaration identifier="SIZES" cardinality="ordered" base-type="identifier"/>"#,
                &format!(
                    r#"<qti-order-interaction response-identifier="SIZES" max-choices="2" {limits}>
                         <qti-simple-choice identifier="Earth">Earth</qti-simple-choice>
                         <qti-simple-choice identifier="Jupiter">Jupiter</qti-simple-choice>
                         <qti-simple-choice identifier="Mars">Mars</qti-simple-choice>
                       </qti-order-interaction>"#
                ),
            );
            assert_eq!(
                checked(
                    &interactions[&sizes],
                    &ordered(&["Jupiter", "Earth", "Mars"])
                ),
                outcome,
                "{limits}"
            );
        }
    }
}
