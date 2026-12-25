//! Interactions whose responses pair choices: directed pairs from a source
//! to a target, of the gap match, graphic gap match, and match
//! interactions, and undirected pairs of two choices, of the associate and
//! graphic associate interactions.

use std::collections::{BTreeMap, BTreeSet};

use provatia_qti::content::{
    AssociableAttributes, AssociateInteraction, ChoiceAttributes, GapChoice, GapMatchInteraction,
    GraphicAssociateInteraction, GraphicGapMatchInteraction, MatchInteraction, SimpleMatchSet,
};
use provatia_qti::{Identifier, Identifiers, Pair, Single, VariableValue};

use super::{Bound, Interaction, InvalidResponse, Limit};

/// Directed pairs from one of `sources` to one of `targets`, within the
/// limit `max`, the same pair more than once only when `repeats` holds.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Association {
    sources: BTreeMap<Identifier, Associable>,
    targets: BTreeMap<Identifier, Associable>,
    max: Limit,
    repeats: bool,
}

impl Association {
    /// Checks a response: each pair runs from a source to a
    /// target that their match groups allow, none is repeated unless the
    /// interaction repeats pairs, each choice is in at most its `match-max`
    /// pairs, and there are at most the maximum of pairs.
    pub(super) fn validate(&self, value: &VariableValue) -> Result<(), InvalidResponse> {
        let mut tally = Tally::new(self.max);
        for single in value.singles() {
            let Single::DirectedPair(pair) = single else {
                continue;
            };
            let (Some(source), Some(target)) = (
                self.sources.get(&pair.first),
                self.targets.get(&pair.second),
            ) else {
                return Err(InvalidResponse::UnknownAssociation(pair.clone()));
            };
            tally.add(
                pair,
                [(Side::Source, source), (Side::Target, target)],
                (!self.repeats).then(|| (pair.first.clone(), pair.second.clone())),
            )?;
        }
        tally.finish()
    }
}

/// Pairs of two of `choices`, each pair once, within the limit `max`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Pairing {
    choices: BTreeMap<Identifier, Associable>,
    max: Limit,
}

impl Pairing {
    /// Pairs of two of the choices `choices`, each with its attributes as an
    /// associable choice, at most `max` of them.
    fn of<'c>(
        choices: impl IntoIterator<Item = (&'c ChoiceAttributes, &'c AssociableAttributes)>,
        max: u64,
    ) -> Interaction {
        Interaction::Pairing(Self {
            choices: choices
                .into_iter()
                .map(|(choice, associable)| (choice.identifier.clone(), Associable::of(associable)))
                .collect(),
            max: Limit::of(max),
        })
    }

    /// Checks a response: each pair joins two choices, since a pair
    /// "represents a pair of identifiers corresponding to an association
    /// between two objects" (QTI 3.0.1 information model, section 8.14), that
    /// their match groups allow; none is repeated, in either order; each
    /// choice is in at most its `match-max` pairs; and there are at most the
    /// maximum of pairs.
    pub(super) fn validate(&self, value: &VariableValue) -> Result<(), InvalidResponse> {
        let mut tally = Tally::new(self.max);
        for single in value.singles() {
            let Single::Pair(pair) = single else {
                continue;
            };
            let (Some(first), Some(second)) = (
                self.choices.get(&pair.first),
                self.choices.get(&pair.second),
            ) else {
                return Err(InvalidResponse::UnknownAssociation(pair.clone()));
            };
            if pair.first == pair.second {
                return Err(InvalidResponse::UnknownAssociation(pair.clone()));
            }
            let key = if pair.first < pair.second {
                (pair.first.clone(), pair.second.clone())
            } else {
                (pair.second.clone(), pair.first.clone())
            };
            tally.add(
                pair,
                [(Side::Source, first), (Side::Source, second)],
                Some(key),
            )?;
        }
        tally.finish()
    }
}

/// A choice that pairs name: the limit on the pairs it may be in, and the
/// choices it may be paired with, any when it has no match group
/// (interpretation INT-030).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Associable {
    match_max: Limit,
    match_group: Option<BTreeSet<Identifier>>,
}

impl Associable {
    /// A choice with the attributes `associable`.
    fn of(associable: &AssociableAttributes) -> Self {
        Self::new(
            *associable.match_max.value(),
            associable.match_group.as_ref(),
        )
    }

    /// A choice in at most `match_max` pairs, paired only with the choices
    /// of `match_group` when it has one.
    fn new(match_max: u64, match_group: Option<&Identifiers>) -> Self {
        Self {
            match_max: Limit::of(match_max),
            match_group: match_group.map(|group| group.0.iter().cloned().collect()),
        }
    }

    /// Whether the choice may be paired with `other`.
    fn allows(&self, other: &Identifier) -> bool {
        self.match_group
            .as_ref()
            .is_none_or(|group| group.contains(other))
    }
}

impl Bound for GapMatchInteraction {
    /// Pairs from its gap texts and gap images to its gaps, each gap taking
    /// at most one choice (QTI 3.0.1 information model, section 2.4.1.5).
    fn bound(&self) -> (&Identifier, Interaction) {
        let association = Association {
            sources: gap_choices(&self.choices),
            targets: self
                .gaps()
                .into_iter()
                .map(|gap| {
                    (
                        gap.choice.identifier.clone(),
                        Associable::new(1, gap.match_group.as_ref()),
                    )
                })
                .collect(),
            max: Limit::of(self.max_associations()),
            repeats: false,
        };
        (
            &self.response_identifier,
            Interaction::Association(association),
        )
    }
}

impl Bound for GraphicGapMatchInteraction {
    /// Pairs from its gap texts and gap images to its hotspots, the same
    /// pair more than once if the match-max of both allows (section
    /// 2.4.3.4).
    fn bound(&self) -> (&Identifier, Interaction) {
        let association = Association {
            sources: gap_choices(&self.choices),
            targets: self
                .hotspots
                .iter()
                .map(|hotspot| {
                    (
                        hotspot.choice.identifier.clone(),
                        Associable::of(&hotspot.associable),
                    )
                })
                .collect(),
            max: Limit::of(self.max_associations()),
            repeats: true,
        };
        (
            &self.response_identifier,
            Interaction::Association(association),
        )
    }
}

impl Bound for MatchInteraction {
    /// Pairs from a choice of its first set to one of its second.
    fn bound(&self) -> (&Identifier, Interaction) {
        let choices = |set: &SimpleMatchSet| {
            set.choices
                .iter()
                .map(|choice| {
                    (
                        choice.choice.identifier.clone(),
                        Associable::of(&choice.associable),
                    )
                })
                .collect()
        };
        let [first, second] = &self.match_sets;
        let association = Association {
            sources: choices(first),
            targets: choices(second),
            max: Limit::of(self.max_associations()),
            repeats: false,
        };
        (
            &self.response_identifier,
            Interaction::Association(association),
        )
    }
}

impl Bound for AssociateInteraction {
    fn bound(&self) -> (&Identifier, Interaction) {
        let choices = self
            .choices
            .iter()
            .map(|choice| (&choice.choice, &choice.associable));
        (
            &self.response_identifier,
            Pairing::of(choices, self.max_associations()),
        )
    }
}

impl Bound for GraphicAssociateInteraction {
    fn bound(&self) -> (&Identifier, Interaction) {
        let choices = self
            .choices
            .iter()
            .map(|choice| (&choice.choice, &choice.associable));
        (
            &self.response_identifier,
            Pairing::of(choices, self.max_associations()),
        )
    }
}

/// The gap texts and gap images `choices`, the sources of a gap match or
/// graphic gap match interaction's pairs.
fn gap_choices(choices: &[GapChoice]) -> BTreeMap<Identifier, Associable> {
    choices
        .iter()
        .map(|choice| {
            (
                choice.choice().identifier.clone(),
                Associable::of(choice.associable()),
            )
        })
        .collect()
}

/// The side of a pair a choice is on: the source or the target of a
/// directed pair. Both choices of an undirected pair are sources, so that
/// a choice's uses are counted together.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Side {
    Source,
    Target,
}

/// The pairs of a response checked so far: how often each choice is used,
/// the pairs given, and how many.
struct Tally<'v> {
    max: Limit,
    uses: BTreeMap<(Side, &'v Identifier), usize>,
    pairs: BTreeSet<(Identifier, Identifier)>,
    count: usize,
}

impl<'v> Tally<'v> {
    /// A tally of the pairs of a response, within the limit `max`.
    fn new(max: Limit) -> Self {
        Self {
            max,
            uses: BTreeMap::new(),
            pairs: BTreeSet::new(),
            count: 0,
        }
    }

    /// Adds `pair`, whose choices are `ends`, each with its side: their
    /// match groups allow each other, `key`, when given, names no pair
    /// given before, and neither choice is then in more than its
    /// `match-max` pairs.
    fn add(
        &mut self,
        pair: &'v Pair,
        ends: [(Side, &Associable); 2],
        key: Option<(Identifier, Identifier)>,
    ) -> Result<(), InvalidResponse> {
        let [(_, first), (_, second)] = ends;
        if !first.allows(&pair.second) || !second.allows(&pair.first) {
            return Err(InvalidResponse::ExcludedAssociation(pair.clone()));
        }
        if let Some(key) = key
            && !self.pairs.insert(key)
        {
            return Err(InvalidResponse::RepeatedAssociation(pair.clone()));
        }
        for ((side, associable), choice) in ends.into_iter().zip([&pair.first, &pair.second]) {
            let used = self.uses.entry((side, choice)).or_insert(0);
            *used += 1;
            if !associable.match_max.admits(*used) {
                return Err(InvalidResponse::OverusedChoice {
                    choice: choice.clone(),
                    allowed: associable.match_max.most(),
                });
            }
        }
        self.count += 1;
        Ok(())
    }

    /// Checks that no more than the maximum of pairs was given.
    fn finish(self) -> Result<(), InvalidResponse> {
        if !self.max.admits(self.count) {
            return Err(InvalidResponse::TooManyAssociations(self.max.most()));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item_session::interaction::{checked, interactions_of};

    fn pair(first: &'static str, second: &'static str) -> Pair {
        Pair {
            first: Identifier::from_static(first),
            second: Identifier::from_static(second),
        }
    }

    fn directed(values: &[(&'static str, &'static str)]) -> VariableValue {
        VariableValue::Multiple(
            values
                .iter()
                .map(|(first, second)| Single::DirectedPair(pair(first, second)))
                .collect(),
        )
    }

    fn undirected(values: &[(&'static str, &'static str)]) -> VariableValue {
        VariableValue::Multiple(
            values
                .iter()
                .map(|(first, second)| Single::Pair(pair(first, second)))
                .collect(),
        )
    }

    /// The test of interpretation INT-030 of the conformance suite.
    #[test]
    fn a_match_group_excludes_the_pairs_it_does_not_name() {
        let response = Identifier::from_static("RESPONSE");
        let interactions = interactions_of(
            r#"<qti-response-declaration identifier="RESPONSE" cardinality="multiple" base-type="directedPair"/>"#,
            r#"<qti-match-interaction response-identifier="RESPONSE" max-associations="0">
                 <qti-simple-match-set>
                   <qti-simple-associable-choice identifier="Phobos" match-max="0" match-group="Mars">Phobos</qti-simple-associable-choice>
                   <qti-simple-associable-choice identifier="Io" match-max="0">Io</qti-simple-associable-choice>
                   <qti-simple-associable-choice identifier="Europa" match-max="0">Europa</qti-simple-associable-choice>
                 </qti-simple-match-set>
                 <qti-simple-match-set>
                   <qti-simple-associable-choice identifier="Mars" match-max="0">Mars</qti-simple-associable-choice>
                   <qti-simple-associable-choice identifier="Jupiter" match-max="0" match-group="Io">Jupiter</qti-simple-associable-choice>
                 </qti-simple-match-set>
               </qti-match-interaction>"#,
        );
        let matching = &interactions[&response];
        assert_eq!(
            checked(
                matching,
                &directed(&[("Phobos", "Mars"), ("Io", "Mars"), ("Io", "Jupiter")])
            ),
            Ok(())
        );
        assert_eq!(
            checked(matching, &directed(&[("Io", "Mars"), ("Io", "Mars")])),
            Err(InvalidResponse::RepeatedAssociation(pair("Io", "Mars"))),
            "a match interaction makes each pair once"
        );
        // Phobos names only Mars; Jupiter names only Io.
        for (source, target) in [("Phobos", "Jupiter"), ("Europa", "Jupiter")] {
            assert_eq!(
                checked(matching, &directed(&[(source, target)])),
                Err(InvalidResponse::ExcludedAssociation(pair(source, target)))
            );
        }
    }

    #[test]
    fn an_association_interaction_bounds_its_pairs_and_each_choice() {
        let response = Identifier::from_static("RESPONSE");
        let interactions = interactions_of(
            r#"<qti-response-declaration identifier="RESPONSE" cardinality="multiple" base-type="directedPair"/>"#,
            r#"<qti-graphic-gap-match-interaction response-identifier="RESPONSE" max-associations="3">
                 <img src="planets.png" width="600" height="200" alt="Mars and Saturn"/>
                 <qti-gap-img identifier="Moon" match-max="0"><img src="moon.png" width="20" height="20" alt="A moon"/></qti-gap-img>
                 <qti-associable-hotspot identifier="Mars" match-max="2" shape="circle" coords="300,100,40"/>
                 <qti-associable-hotspot identifier="Saturn" match-max="0" shape="circle" coords="500,100,80"/>
               </qti-graphic-gap-match-interaction>"#,
        );
        let features = &interactions[&response];
        assert_eq!(
            checked(features, &directed(&[("Moon", "Mars"), ("Moon", "Mars")])),
            Ok(())
        );
        assert_eq!(
            checked(
                features,
                &directed(&[("Moon", "Mars"), ("Moon", "Mars"), ("Moon", "Mars")])
            ),
            Err(InvalidResponse::OverusedChoice {
                choice: Identifier::from_static("Mars"),
                allowed: 2,
            })
        );
        assert_eq!(
            checked(
                features,
                &directed(&[
                    ("Moon", "Saturn"),
                    ("Moon", "Saturn"),
                    ("Moon", "Saturn"),
                    ("Moon", "Saturn")
                ])
            ),
            Err(InvalidResponse::TooManyAssociations(3))
        );
        assert_eq!(
            checked(features, &directed(&[("Mars", "Moon")])),
            Err(InvalidResponse::UnknownAssociation(pair("Mars", "Moon")))
        );
    }

    #[test]
    fn an_associate_interaction_pairs_two_choices_once_in_either_order() {
        let moons = Identifier::from_static("MOONS");
        let interactions = interactions_of(
            r#"<qti-response-declaration identifier="MOONS" cardinality="multiple" base-type="pair"/>"#,
            r#"<qti-associate-interaction response-identifier="MOONS" max-associations="0">
                 <qti-simple-associable-choice identifier="Mars" match-max="2">Mars</qti-simple-associable-choice>
                 <qti-simple-associable-choice identifier="Phobos" match-max="0">Phobos</qti-simple-associable-choice>
                 <qti-simple-associable-choice identifier="Deimos" match-max="0">Deimos</qti-simple-associable-choice>
               </qti-associate-interaction>"#,
        );
        let associate = &interactions[&moons];
        assert_eq!(
            checked(
                associate,
                &undirected(&[("Phobos", "Mars"), ("Mars", "Deimos"), ("Phobos", "Deimos")])
            ),
            Ok(()),
            "Mars is in its two pairs, the moons in any number"
        );
        assert_eq!(
            checked(
                associate,
                &undirected(&[("Phobos", "Mars"), ("Mars", "Phobos")])
            ),
            Err(InvalidResponse::RepeatedAssociation(pair("Mars", "Phobos")))
        );
        assert_eq!(
            checked(
                associate,
                &undirected(&[("Phobos", "Mars"), ("Deimos", "Mars"), ("Mars", "Phobos")])
            ),
            Err(InvalidResponse::RepeatedAssociation(pair("Mars", "Phobos")))
        );
        assert_eq!(
            checked(associate, &undirected(&[("Phobos", "Phobos")])),
            Err(InvalidResponse::UnknownAssociation(pair(
                "Phobos", "Phobos"
            ))),
            "a pair joins two choices"
        );
        assert_eq!(
            checked(associate, &undirected(&[("Mars", "Mercury")])),
            Err(InvalidResponse::UnknownAssociation(pair("Mars", "Mercury")))
        );
    }
}
