//! The determinism of item sessions: the same item, inputs, times, and seed
//! give the same session.

use std::collections::BTreeMap;

use proptest::prelude::*;
use provatia_qti::{Identifier, Pair, Single, VariableValue};
use provatia_qti_runtime::{ItemContent, ItemSession, Timestamp};

use crate::support::{self, at, identifier};

/// An input to an item session in the determinism property: a response
/// picks values of those [`determinism_items`] lists for its item, and an
/// external score of `SCORE` one of [`EXTERNAL_SCORES`].
#[derive(Debug, Clone)]
enum Input {
    Begin,
    Respond(Vec<usize>),
    Suspend,
    Resume,
    Submit,
    ExternalScore(usize),
}

/// The values the determinism property supplies as external scores: two
/// scores, NULL, and a value of another base type.
const EXTERNAL_SCORES: [VariableValue; 4] = [
    VariableValue::Single(Single::Float(2.5)),
    VariableValue::Single(Single::Float(4.0)),
    VariableValue::Null,
    VariableValue::Single(Single::Integer(4)),
];

/// The items the determinism property runs, with the response values each
/// item's `RESPONSE` may be given: a multiple choice and a string scored by
/// rules, a choice and a match interaction that shuffle, so that the seed
/// decides their orders, and an essay scored by a person.
fn determinism_items() -> Vec<(ItemContent, Vec<VariableValue>)> {
    let identifiers = |choices: &[&'static str]| -> Vec<VariableValue> {
        choices.iter().map(|choice| identifier(choice)).collect()
    };
    let strings = |texts: &[&str]| -> Vec<VariableValue> {
        texts
            .iter()
            .map(|text| VariableValue::Single(Single::String((*text).to_owned())))
            .collect()
    };
    let pairs = |pairs: &[(&'static str, &'static str)]| -> Vec<VariableValue> {
        pairs
            .iter()
            .map(|(first, second)| {
                VariableValue::Single(Single::DirectedPair(Pair {
                    first: Identifier::from_static(first),
                    second: Identifier::from_static(second),
                }))
            })
            .collect()
    };
    vec![
        (
            support::item("choice/multiple-selection"),
            identifiers(&["ChoiceA", "ChoiceB", "ChoiceC", "ChoiceD", "Pluto"]),
        ),
        (
            support::item("response-processing/conditional-scoring"),
            strings(&["Mars", "The red planet", "Venus"]),
        ),
        (
            support::item_from(
                r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="shuffled" title="Planets" time-dependent="false">
                     <qti-response-declaration identifier="RESPONSE" cardinality="multiple" base-type="identifier">
                       <qti-correct-response><qti-value>D</qti-value></qti-correct-response>
                     </qti-response-declaration>
                     <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
                     <qti-item-body>
                       <qti-choice-interaction response-identifier="RESPONSE" shuffle="true" max-choices="0">
                         <qti-simple-choice identifier="A">Mercury</qti-simple-choice>
                         <qti-simple-choice identifier="B">Venus</qti-simple-choice>
                         <qti-simple-choice identifier="C">Earth</qti-simple-choice>
                         <qti-simple-choice identifier="D">Mars</qti-simple-choice>
                         <qti-simple-choice identifier="E" fixed="true">None of these</qti-simple-choice>
                       </qti-choice-interaction>
                     </qti-item-body>
                     <qti-response-processing template="https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/match_correct.xml"/>
                   </qti-assessment-item>"#,
            ),
            identifiers(&["A", "B", "C", "D", "E", "F"]),
        ),
        (
            support::item_from(
                r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="moons" title="Moons" time-dependent="false">
                     <qti-response-declaration identifier="RESPONSE" cardinality="multiple" base-type="directedPair">
                       <qti-mapping default-value="0">
                         <qti-map-entry map-key="Phobos Mars" mapped-value="1"/>
                         <qti-map-entry map-key="Io Jupiter" mapped-value="1"/>
                       </qti-mapping>
                     </qti-response-declaration>
                     <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
                     <qti-item-body>
                       <qti-match-interaction response-identifier="RESPONSE" shuffle="true" max-associations="0">
                         <qti-simple-match-set>
                           <qti-simple-associable-choice identifier="Phobos" match-max="1">Phobos</qti-simple-associable-choice>
                           <qti-simple-associable-choice identifier="Io" match-max="1">Io</qti-simple-associable-choice>
                           <qti-simple-associable-choice identifier="Titan" match-max="1">Titan</qti-simple-associable-choice>
                         </qti-simple-match-set>
                         <qti-simple-match-set>
                           <qti-simple-associable-choice identifier="Mars" match-max="0">Mars</qti-simple-associable-choice>
                           <qti-simple-associable-choice identifier="Jupiter" match-max="0">Jupiter</qti-simple-associable-choice>
                         </qti-simple-match-set>
                       </qti-match-interaction>
                     </qti-item-body>
                     <qti-response-processing template="https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/map_response.xml"/>
                   </qti-assessment-item>"#,
            ),
            pairs(&[
                ("Phobos", "Mars"),
                ("Io", "Jupiter"),
                ("Titan", "Mars"),
                ("Mars", "Phobos"),
            ]),
        ),
        (
            support::item("extended-text/human-scored"),
            strings(&["Iron oxide.", "Dust storms."]),
        ),
    ]
}

fn input() -> impl Strategy<Value = Input> {
    prop_oneof![
        Just(Input::Begin),
        prop::collection::vec(0usize..6, 0..4).prop_map(Input::Respond),
        Just(Input::Suspend),
        Just(Input::Resume),
        Just(Input::Submit),
        (0..EXTERNAL_SCORES.len()).prop_map(Input::ExternalScore),
    ]
}

/// The session of `item` after `inputs` at `times` from seed `seed`, each
/// rejected input left out, and the outcome of each input.
fn run(
    item: &ItemContent,
    values: &[VariableValue],
    seed: u64,
    inputs: &[(Input, Timestamp)],
) -> (ItemSession, Vec<bool>) {
    let mut session = ItemSession::new(item, seed);
    let accepted = inputs
        .iter()
        .map(|(input, at)| {
            let at = *at;
            match input {
                Input::Begin => session.begin(item, at),
                Input::Respond(picks) => {
                    let value = match picks.as_slice() {
                        [] => VariableValue::Null,
                        [pick] => values[pick % values.len()].clone(),
                        picks => VariableValue::Multiple(
                            picks
                                .iter()
                                .filter_map(|pick| match &values[pick % values.len()] {
                                    VariableValue::Single(single) => Some(single.clone()),
                                    _ => None,
                                })
                                .collect(),
                        ),
                    };
                    session.respond(
                        item,
                        BTreeMap::from([(Identifier::from_static("RESPONSE"), value)]),
                    )
                }
                Input::Suspend => session.suspend(item, at),
                Input::Resume => session.resume(item, at),
                Input::Submit => session.submit(item, at),
                Input::ExternalScore(pick) => session.score_externally(
                    item,
                    &Identifier::from_static("SCORE"),
                    EXTERNAL_SCORES[*pick].clone(),
                ),
            }
            .is_ok()
        })
        .collect();
    (session, accepted)
}

proptest! {
    /// qti/item-processing#Replaying a session
    #[test]
    fn identical_inputs_times_and_seeds_give_identical_sessions(
        steps in prop::collection::vec((input(), 0i64..120_000), 0..25),
        seed in any::<u64>(),
    ) {
        let mut now = 0;
        let inputs: Vec<(Input, Timestamp)> = steps
            .into_iter()
            .map(|(input, gap)| {
                now += gap;
                (input, at(now))
            })
            .collect();
        for (item, values) in determinism_items() {
            let (first, first_accepted) = run(&item, &values, seed, &inputs);
            let (second, second_accepted) = run(&item, &values, seed, &inputs);
            prop_assert_eq!(&first_accepted, &second_accepted);
            prop_assert_eq!(first.save(), second.save());
            prop_assert_eq!(first, second);
        }
    }
}
