//! The presented order of the choices of each interaction that may shuffle
//! them: drawn from the seed when a session is created, checked against the
//! item when a session is restored, and applied to the item a session
//! presents.

use std::collections::{BTreeMap, BTreeSet};

use provatia_qti::content::{BodyPart, BodyPartMut};
use provatia_qti::{AssessmentItem, Identifier};

use crate::random::Random;
use crate::saved::RestoreError;

/// An interaction whose choices may be shuffled: the response variable it
/// is bound to, its choices in authored order, in groups shuffled apart,
/// each with whether it is fixed, and whether it shuffles them.
#[derive(Debug, Clone)]
pub(crate) struct Shufflable {
    response: Identifier,
    groups: Vec<Vec<(Identifier, bool)>>,
    shuffles: bool,
}

/// The interactions of `item` whose choices may be shuffled, in document
/// order: associate, choice, gap match, inline choice, match, and order
/// interactions. Gap texts and gap images have no `fixed` characteristic, so
/// none is fixed.
pub(crate) fn shufflables(item: &AssessmentItem) -> Vec<Shufflable> {
    let mut found = Vec::new();
    let Some(body) = &item.item_body else {
        return found;
    };
    body.visit(|part| {
        let (response, groups, shuffles) = match part {
            BodyPart::ChoiceInteraction(interaction) => (
                &interaction.response_identifier,
                vec![group(interaction.choices.iter().map(|choice| {
                    (&choice.choice.identifier, choice.is_fixed())
                }))],
                interaction.shuffles(),
            ),
            BodyPart::InlineChoiceInteraction(interaction) => (
                &interaction.response_identifier,
                vec![group(interaction.choices.iter().map(|choice| {
                    (&choice.choice.identifier, choice.is_fixed())
                }))],
                interaction.shuffles(),
            ),
            BodyPart::OrderInteraction(interaction) => (
                &interaction.response_identifier,
                vec![group(interaction.choices.iter().map(|choice| {
                    (&choice.choice.identifier, choice.is_fixed())
                }))],
                interaction.shuffles(),
            ),
            BodyPart::AssociateInteraction(interaction) => (
                &interaction.response_identifier,
                vec![group(interaction.choices.iter().map(|choice| {
                    (&choice.choice.identifier, choice.is_fixed())
                }))],
                interaction.shuffles(),
            ),
            BodyPart::GapMatchInteraction(interaction) => (
                &interaction.response_identifier,
                vec![group(
                    interaction
                        .choices
                        .iter()
                        .map(|choice| (&choice.choice().identifier, false)),
                )],
                interaction.shuffles(),
            ),
            BodyPart::MatchInteraction(interaction) => (
                &interaction.response_identifier,
                interaction
                    .match_sets
                    .iter()
                    .map(|set| {
                        group(
                            set.choices
                                .iter()
                                .map(|choice| (&choice.choice.identifier, choice.is_fixed())),
                        )
                    })
                    .collect(),
                interaction.shuffles(),
            ),
            _ => return,
        };
        found.push(Shufflable {
            response: response.clone(),
            groups,
            shuffles,
        });
    });
    found
}

/// The order of the choices of each interaction of `shufflables`, by the
/// response variable it is bound to: the authored order, or, when the
/// interaction shuffles, an order drawn from `random` in which each fixed
/// choice keeps its place (QTI 3.0.1 information model, the `shuffle`
/// characteristic of each of these interactions and the `fixed`
/// characteristic of their choices). A match interaction shuffles each of
/// its sets apart, and its order is that of its first set followed by that
/// of its second.
pub(crate) fn orders(
    shufflables: &[Shufflable],
    random: &Random,
) -> BTreeMap<Identifier, Vec<Identifier>> {
    shufflables
        .iter()
        .map(|shufflable| {
            let mut order = Vec::new();
            for group in &shufflable.groups {
                let mut group: Vec<&(Identifier, bool)> = group.iter().collect();
                if shufflable.shuffles {
                    random.shuffle_unfixed(&mut group, |(_, fixed)| *fixed);
                }
                order.extend(group.into_iter().map(|(choice, _)| choice.clone()));
            }
            (shufflable.response.clone(), order)
        })
        .collect()
}

/// Checks that `orders`, restored, are orders of the choices of the
/// interactions of `shufflables`: one for each such interaction and for no
/// other, each holding each choice of each group once, the groups in turn,
/// with every fixed choice, and every choice of an interaction that does not
/// shuffle, at its authored place in its group.
pub(crate) fn check(
    shufflables: &[Shufflable],
    orders: &BTreeMap<Identifier, Vec<Identifier>>,
) -> Result<(), RestoreError> {
    let shufflables: BTreeMap<&Identifier, &Shufflable> = shufflables
        .iter()
        .map(|shufflable| (&shufflable.response, shufflable))
        .collect();
    for (response, order) in orders {
        let shufflable = shufflables
            .get(response)
            .ok_or_else(|| RestoreError::ChoiceOrder(response.clone()))?;
        let offered: BTreeSet<&Identifier> = shufflable
            .groups
            .iter()
            .flatten()
            .map(|(choice, _)| choice)
            .collect();
        if let Some(missing) = order.iter().find(|choice| !offered.contains(choice)) {
            return Err(RestoreError::UnknownChoice {
                response: response.clone(),
                choice: missing.clone(),
            });
        }
        let mut rest = order.as_slice();
        for group in &shufflable.groups {
            let Some((placed, after)) = rest.split_at_checked(group.len()) else {
                return Err(RestoreError::ChoiceOrder(response.clone()));
            };
            let moved = group
                .iter()
                .zip(placed)
                .any(|((choice, fixed), at)| (*fixed || !shufflable.shuffles) && choice != at);
            let placed: BTreeSet<&Identifier> = placed.iter().collect();
            let wanted: BTreeSet<&Identifier> = group.iter().map(|(choice, _)| choice).collect();
            if moved || placed != wanted {
                return Err(RestoreError::ChoiceOrder(response.clone()));
            }
            rest = after;
        }
        if !rest.is_empty() {
            return Err(RestoreError::ChoiceOrder(response.clone()));
        }
    }
    match shufflables
        .into_keys()
        .find(|response| !orders.contains_key(*response))
    {
        Some(unordered) => Err(RestoreError::ChoiceOrder(unordered.clone())),
        None => Ok(()),
    }
}

/// `view`, an item, with the choices of each interaction that may shuffle
/// them in the order `orders` gives.
pub(crate) fn present(view: &mut AssessmentItem, orders: &BTreeMap<Identifier, Vec<Identifier>>) {
    let Some(body) = &mut view.item_body else {
        return;
    };
    body.visit_mut(|part| match part {
        BodyPartMut::ChoiceInteraction(interaction) => order(
            &mut interaction.choices,
            orders.get(&interaction.response_identifier),
            |choice| &choice.choice.identifier,
        ),
        BodyPartMut::InlineChoiceInteraction(interaction) => order(
            &mut interaction.choices,
            orders.get(&interaction.response_identifier),
            |choice| &choice.choice.identifier,
        ),
        BodyPartMut::OrderInteraction(interaction) => order(
            &mut interaction.choices,
            orders.get(&interaction.response_identifier),
            |choice| &choice.choice.identifier,
        ),
        BodyPartMut::AssociateInteraction(interaction) => order(
            &mut interaction.choices,
            orders.get(&interaction.response_identifier),
            |choice| &choice.choice.identifier,
        ),
        BodyPartMut::GapMatchInteraction(interaction) => order(
            &mut interaction.choices,
            orders.get(&interaction.response_identifier),
            |choice| &choice.choice().identifier,
        ),
        BodyPartMut::MatchInteraction(interaction) => {
            for set in &mut interaction.match_sets {
                order(
                    &mut set.choices,
                    orders.get(&interaction.response_identifier),
                    |choice| &choice.choice.identifier,
                );
            }
        }
        _ => {}
    });
}

/// Sorts `choices`, each with the identifier `identifier` gives, as `order`
/// places that identifier; without an order, they stay as they are.
fn order<C>(
    choices: &mut [C],
    order: Option<&Vec<Identifier>>,
    identifier: impl Fn(&C) -> &Identifier,
) {
    let Some(order) = order else {
        return;
    };
    let positions: BTreeMap<&Identifier, usize> = order
        .iter()
        .enumerate()
        .map(|(position, choice)| (choice, position))
        .collect();
    choices.sort_by_cached_key(|choice| positions.get(identifier(choice)).copied());
}

/// The choices of one group, each with whether it is fixed.
fn group<'i>(choices: impl Iterator<Item = (&'i Identifier, bool)>) -> Vec<(Identifier, bool)> {
    choices
        .map(|(choice, fixed)| (choice.clone(), fixed))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An item with a shuffled choice interaction whose last choice is
    /// fixed, and a shuffled interaction of each other kind that shuffles.
    fn item() -> AssessmentItem {
        AssessmentItem::read(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="t" time-dependent="false">
                 <qti-response-declaration identifier="PLANET" cardinality="single" base-type="identifier"/>
                 <qti-response-declaration identifier="MOONS" cardinality="multiple" base-type="directedPair"/>
                 <qti-response-declaration identifier="SIZES" cardinality="ordered" base-type="identifier"/>
                 <qti-response-declaration identifier="NEIGHBOURS" cardinality="multiple" base-type="pair"/>
                 <qti-response-declaration identifier="LARGEST" cardinality="single" base-type="identifier"/>
                 <qti-response-declaration identifier="ORBITS" cardinality="multiple" base-type="directedPair"/>
                 <qti-item-body>
                   <qti-choice-interaction response-identifier="PLANET" shuffle="true">
                     <qti-simple-choice identifier="A">Mercury</qti-simple-choice>
                     <qti-simple-choice identifier="B">Venus</qti-simple-choice>
                     <qti-simple-choice identifier="C">Earth</qti-simple-choice>
                     <qti-simple-choice identifier="D" fixed="true">None of these</qti-simple-choice>
                   </qti-choice-interaction>
                   <qti-match-interaction response-identifier="MOONS" shuffle="true" max-associations="0">
                     <qti-simple-match-set>
                       <qti-simple-associable-choice identifier="Phobos" match-max="1">Phobos</qti-simple-associable-choice>
                       <qti-simple-associable-choice identifier="Deimos" match-max="1">Deimos</qti-simple-associable-choice>
                       <qti-simple-associable-choice identifier="Io" match-max="1">Io</qti-simple-associable-choice>
                     </qti-simple-match-set>
                     <qti-simple-match-set>
                       <qti-simple-associable-choice identifier="Mars" match-max="0">Mars</qti-simple-associable-choice>
                       <qti-simple-associable-choice identifier="Jupiter" match-max="0">Jupiter</qti-simple-associable-choice>
                     </qti-simple-match-set>
                   </qti-match-interaction>
                   <qti-order-interaction response-identifier="SIZES" shuffle="true">
                     <qti-simple-choice identifier="Earth">Earth</qti-simple-choice>
                     <qti-simple-choice identifier="Jupiter">Jupiter</qti-simple-choice>
                     <qti-simple-choice identifier="Saturn">Saturn</qti-simple-choice>
                   </qti-order-interaction>
                   <qti-associate-interaction response-identifier="NEIGHBOURS" shuffle="true" max-associations="0">
                     <qti-simple-associable-choice identifier="Venus" match-max="0">Venus</qti-simple-associable-choice>
                     <qti-simple-associable-choice identifier="Earth" match-max="0">Earth</qti-simple-associable-choice>
                     <qti-simple-associable-choice identifier="Mars" match-max="0">Mars</qti-simple-associable-choice>
                   </qti-associate-interaction>
                   <p>The largest planet is
                     <qti-inline-choice-interaction response-identifier="LARGEST" shuffle="true">
                       <qti-inline-choice identifier="Mars">Mars</qti-inline-choice>
                       <qti-inline-choice identifier="Jupiter">Jupiter</qti-inline-choice>
                       <qti-inline-choice identifier="Saturn">Saturn</qti-inline-choice>
                       <qti-inline-choice identifier="Venus">Venus</qti-inline-choice>
                     </qti-inline-choice-interaction>.</p>
                   <qti-gap-match-interaction response-identifier="ORBITS" shuffle="true" max-associations="0">
                     <qti-gap-text identifier="Moon" match-max="1">The Moon</qti-gap-text>
                     <qti-gap-text identifier="Titan" match-max="1">Titan</qti-gap-text>
                     <qti-gap-text identifier="Europa" match-max="1">Europa</qti-gap-text>
                     <qti-gap-text identifier="Triton" match-max="1">Triton</qti-gap-text>
                     <p><qti-gap identifier="Neptune"/> orbits Neptune.</p>
                   </qti-gap-match-interaction>
                 </qti-item-body>
               </qti-assessment-item>"#,
        )
        .expect("the item reads")
    }

    fn identifiers(texts: &[&'static str]) -> Vec<Identifier> {
        texts
            .iter()
            .map(|text| Identifier::from_static(text))
            .collect()
    }

    /// qti/item-processing#Fixed choice stays in place
    #[test]
    fn the_seed_decides_the_order_and_a_fixed_choice_keeps_its_place() {
        let shufflables = shufflables(&item());
        let planet = Identifier::from_static("PLANET");
        let moons = Identifier::from_static("MOONS");
        let mut orders_seen = BTreeSet::new();
        for seed in 0..20 {
            let drawn = orders(&shufflables, &Random::new(seed));
            assert_eq!(
                drawn,
                orders(&shufflables, &Random::new(seed)),
                "seed {seed}"
            );
            assert_eq!(drawn[&planet][3].as_str(), "D", "seed {seed}");
            let mut sets = drawn[&moons].clone();
            sets[..3].sort();
            sets[3..].sort();
            assert_eq!(
                sets,
                identifiers(&["Deimos", "Io", "Phobos", "Jupiter", "Mars"])
            );
            assert_eq!(
                check(&shufflables, &drawn).map_err(|error| error.to_string()),
                Ok(())
            );
            orders_seen.insert(drawn[&planet].clone());
        }
        assert!(orders_seen.len() > 1, "the seeds draw several orders");
    }

    #[test]
    fn an_order_that_moves_a_choice_to_the_other_set_does_not_restore() {
        let shufflables = shufflables(&item());
        let mut drawn = orders(&shufflables, &Random::new(1));
        drawn.insert(
            Identifier::from_static("MOONS"),
            identifiers(&["Phobos", "Mars", "Io", "Deimos", "Jupiter"]),
        );
        assert!(matches!(
            check(&shufflables, &drawn),
            Err(RestoreError::ChoiceOrder(response)) if response.as_str() == "MOONS"
        ));
    }

    /// qti/item-processing#Saved order moving a fixed choice
    #[test]
    fn an_order_that_moves_a_fixed_choice_or_reorders_choices_not_shuffled_does_not_restore() {
        let planet = Identifier::from_static("PLANET");
        let shuffled = shufflables(&item());
        let mut drawn = orders(&shuffled, &Random::new(1));
        drawn.insert(planet.clone(), identifiers(&["D", "A", "B", "C"]));
        assert!(matches!(
            check(&shuffled, &drawn),
            Err(RestoreError::ChoiceOrder(response)) if response == planet
        ));
        let kept = [Shufflable {
            response: planet.clone(),
            groups: vec![vec![
                (Identifier::from_static("A"), false),
                (Identifier::from_static("B"), false),
            ]],
            shuffles: false,
        }];
        let authored = BTreeMap::from([(planet.clone(), identifiers(&["A", "B"]))]);
        assert_eq!(
            check(&kept, &authored).map_err(|error| error.to_string()),
            Ok(())
        );
        let reordered = BTreeMap::from([(planet.clone(), identifiers(&["B", "A"]))]);
        assert!(matches!(
            check(&kept, &reordered),
            Err(RestoreError::ChoiceOrder(response)) if response == planet
        ));
    }

    #[test]
    fn the_presented_item_has_each_interactions_choices_in_the_drawn_order() {
        let item = item();
        let shufflables = shufflables(&item);
        let drawn = orders(&shufflables, &Random::new(3));
        for shuffled in &shufflables {
            let authored = shuffled
                .groups
                .concat()
                .into_iter()
                .map(|(choice, _)| choice);
            assert!(
                !authored.eq(drawn[&shuffled.response].iter().cloned()),
                "the seed moves the choices of {}",
                shuffled.response
            );
        }
        let mut presented = item.clone();
        present(&mut presented, &drawn);
        let mut shown = BTreeMap::new();
        presented
            .item_body
            .as_ref()
            .expect("the item has a body")
            .visit(|part| match part {
                BodyPart::ChoiceInteraction(interaction) => {
                    shown.insert(
                        interaction.response_identifier.clone(),
                        interaction
                            .choices
                            .iter()
                            .map(|choice| choice.choice.identifier.clone())
                            .collect::<Vec<_>>(),
                    );
                }
                BodyPart::MatchInteraction(interaction) => {
                    shown.insert(
                        interaction.response_identifier.clone(),
                        interaction
                            .match_sets
                            .iter()
                            .flat_map(|set| &set.choices)
                            .map(|choice| choice.choice.identifier.clone())
                            .collect(),
                    );
                }
                BodyPart::OrderInteraction(interaction) => {
                    shown.insert(
                        interaction.response_identifier.clone(),
                        interaction
                            .choices
                            .iter()
                            .map(|choice| choice.choice.identifier.clone())
                            .collect(),
                    );
                }
                BodyPart::AssociateInteraction(interaction) => {
                    shown.insert(
                        interaction.response_identifier.clone(),
                        interaction
                            .choices
                            .iter()
                            .map(|choice| choice.choice.identifier.clone())
                            .collect(),
                    );
                }
                BodyPart::InlineChoiceInteraction(interaction) => {
                    shown.insert(
                        interaction.response_identifier.clone(),
                        interaction
                            .choices
                            .iter()
                            .map(|choice| choice.choice.identifier.clone())
                            .collect(),
                    );
                }
                BodyPart::GapMatchInteraction(interaction) => {
                    shown.insert(
                        interaction.response_identifier.clone(),
                        interaction
                            .choices
                            .iter()
                            .map(|choice| choice.choice().identifier.clone())
                            .collect(),
                    );
                }
                _ => {}
            });
        assert_eq!(shown, drawn);
        assert_eq!(shown.len(), 6, "each interaction that shuffles is drawn");
    }
}
