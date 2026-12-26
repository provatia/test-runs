//! The responses an item session takes: what each interaction produces, the
//! constraints checked when an attempt ends, and what is hidden.

use std::collections::BTreeMap;

use provatia_qti::{BaseType, Cardinality, Identifier, Pair, Single, VariableValue};
use provatia_qti_runtime::{
    BrokenConstraint, InvalidResponse, ItemInput, ItemInputError, ItemSession, ItemSetup,
    ItemState, RefusedResponse, Violation,
};

use crate::support::{self, at, choice, choices, identifier, integer, setup, variable};

/// qti/item-processing#Unknown choice identifier
#[test]
fn a_response_naming_no_choice_or_of_another_cardinality_is_rejected_and_changes_nothing() {
    let item = support::item("choice/single-selection");
    let mut session = ItemSession::new(&item, 1);
    session.begin(&item, at(5_000)).expect("the attempt begins");
    let before = session.clone();
    assert_eq!(
        session.respond(&item, choice("ChoiceD")),
        Err(ItemInputError::Responses(vec![RefusedResponse {
            variable: Identifier::from_static("RESPONSE"),
            invalid: InvalidResponse::NotAChoice(Identifier::from_static("ChoiceD")),
        }]))
    );
    assert_eq!(session, before);
    assert_eq!(
        session.respond(&item, choices(&["ChoiceA", "ChoiceB"])),
        Err(ItemInputError::WrongType {
            variable: Identifier::from_static("RESPONSE"),
            cardinality: Cardinality::Single,
            base_type: Some(BaseType::Identifier),
        })
    );
    assert_eq!(session, before);
}

#[test]
fn a_response_selecting_one_choice_twice_is_rejected_and_records_nothing() {
    let item = support::item("choice/multiple-selection");
    let mut session = ItemSession::new(&item, 1);
    session.begin(&item, at(5_000)).expect("the attempt begins");
    let before = session.clone();
    assert_eq!(
        session.respond(&item, choices(&["ChoiceA", "ChoiceA"])),
        Err(ItemInputError::Responses(vec![RefusedResponse {
            variable: Identifier::from_static("RESPONSE"),
            invalid: InvalidResponse::RepeatedChoice(Identifier::from_static("ChoiceA")),
        }]))
    );
    assert_eq!(session, before);
}

/// The test of interpretation INT-039 of the conformance suite.
#[test]
fn a_number_bound_with_a_string_identifier_is_the_one_the_string_typed_reads_as() {
    let item = support::item("text-entry/string-identifier");
    let mut session = ItemSession::new(&item, 1);
    session.begin(&item, at(0)).expect("the attempt begins");
    let (response, typed) = (
        Identifier::from_static("MOONS"),
        Identifier::from_static("MOONS_TYPED"),
    );
    let string = |text: &str| VariableValue::Single(Single::String(text.to_owned()));
    let before = session.clone();
    assert_eq!(
        session.respond(
            &item,
            BTreeMap::from([
                (response.clone(), integer(17)),
                (typed.clone(), string("02"))
            ])
        ),
        Err(ItemInputError::Responses(vec![RefusedResponse {
            variable: response.clone(),
            invalid: InvalidResponse::UntypedNumber,
        }]))
    );
    assert_eq!(session, before);
    session
        .respond(&item, BTreeMap::from([(typed.clone(), string("02"))]))
        .expect("the string typed is recorded");
    assert_eq!(variable(&session, "MOONS"), Some(integer(2)));
    session
        .respond(&item, BTreeMap::from([(typed, string("two"))]))
        .expect("a string that is no number is recorded");
    assert_eq!(
        variable(&session, "MOONS"),
        Some(VariableValue::Null),
        "a string that is no number gives no integer"
    );
    // The number and the string of an input, and whether it is taken.
    for (number, typed_string, taken) in [
        (Some(integer(2)), Some("02"), true),
        (Some(VariableValue::Null), Some("two"), true),
        (Some(VariableValue::Null), Some("2"), false),
        (Some(integer(2)), Some("two"), false),
        (None, Some("5"), true),
        (Some(integer(5)), None, true),
        (Some(integer(6)), None, false),
    ] {
        let input: BTreeMap<Identifier, VariableValue> = number
            .clone()
            .map(|number| (response.clone(), number))
            .into_iter()
            .chain(typed_string.map(|text| (Identifier::from_static("MOONS_TYPED"), string(text))))
            .collect();
        assert_eq!(
            session.respond(&item, input).is_ok(),
            taken,
            "{number:?} {typed_string:?}"
        );
    }
}

/// The test of interpretation INT-039 of the conformance suite.
#[test]
fn a_text_interaction_takes_no_number_that_is_not_finite() {
    let item = support::item_from(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="distance" title="Distance" time-dependent="false">
             <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="float"/>
             <qti-item-body><p><qti-text-entry-interaction response-identifier="RESPONSE"/></p></qti-item-body>
           </qti-assessment-item>"#,
    );
    let mut session = ItemSession::new(&item, 1);
    session.begin(&item, at(0)).expect("the attempt begins");
    let response = Identifier::from_static("RESPONSE");
    let before = session.clone();
    for number in [f64::NAN, f64::INFINITY] {
        let typed = VariableValue::Single(Single::Float(number));
        assert_eq!(
            session.respond(&item, BTreeMap::from([(response.clone(), typed)])),
            Err(ItemInputError::Responses(vec![RefusedResponse {
                variable: response.clone(),
                invalid: InvalidResponse::UntypedNumber,
            }])),
            "{number}"
        );
    }
    assert_eq!(session, before);
}

/// The test of interpretation INT-039 of the conformance suite.
#[test]
fn a_rejection_names_a_number_not_typed_in_the_order_of_the_variables() {
    let item = support::item_from(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="moons" title="Moons" time-dependent="false">
             <qti-response-declaration identifier="COUNT" cardinality="multiple" base-type="integer"/>
             <qti-response-declaration identifier="TYPED" cardinality="multiple" base-type="string"/>
             <qti-response-declaration identifier="MOON" cardinality="single" base-type="identifier"/>
             <qti-item-body>
               <qti-extended-text-interaction response-identifier="COUNT" string-identifier="TYPED" max-strings="1"/>
               <qti-choice-interaction response-identifier="MOON"><qti-simple-choice identifier="Io">Io</qti-simple-choice></qti-choice-interaction>
             </qti-item-body>
           </qti-assessment-item>"#,
    );
    let mut session = ItemSession::new(&item, 1);
    session.begin(&item, at(0)).expect("the attempt begins");
    let [count, typed, moon] = ["COUNT", "TYPED", "MOON"].map(Identifier::from_static);
    let one = VariableValue::Multiple(vec![Single::Integer(1)]);
    let strings = |texts: &[&str]| {
        VariableValue::Multiple(
            texts
                .iter()
                .map(|text| Single::String((*text).to_owned()))
                .collect(),
        )
    };
    let refused = |responses: &[(&Identifier, InvalidResponse)]| {
        Err(ItemInputError::Responses(
            responses
                .iter()
                .map(|(variable, invalid)| RefusedResponse {
                    variable: (*variable).clone(),
                    invalid: invalid.clone(),
                })
                .collect(),
        ))
    };
    assert_eq!(
        session.respond(
            &item,
            BTreeMap::from([
                (count.clone(), one.clone()),
                (typed.clone(), strings(&["2"])),
                (moon.clone(), identifier("Mars")),
            ])
        ),
        refused(&[
            (&count, InvalidResponse::UntypedNumber),
            (
                &moon,
                InvalidResponse::NotAChoice(Identifier::from_static("Mars"))
            ),
        ])
    );
    assert_eq!(
        session.respond(
            &item,
            BTreeMap::from([(count, one), (typed.clone(), strings(&["1", "2"]))])
        ),
        refused(&[(&typed, InvalidResponse::TooManyStrings(1))]),
        "a string refused is not read"
    );
}

#[test]
fn an_extended_text_interaction_takes_one_string_for_a_single_response() {
    // The fixture's SCORE awaits a scorer, which the steps here do not need.
    let item = support::item_with("extended-text/human-scored", |item| {
        item.replace(r#" external-scored="human""#, "")
    });
    let mut session = ItemSession::new(&item, 1);
    session.begin(&item, at(5_000)).expect("the attempt begins");
    let response = |value| BTreeMap::from([(Identifier::from_static("RESPONSE"), value)]);
    let before = session.clone();
    let two_strings = VariableValue::Multiple(vec![
        Single::String("Iron oxide".to_owned()),
        Single::String("covers its surface.".to_owned()),
    ]);
    assert_eq!(
        session.respond(&item, response(two_strings)),
        Err(ItemInputError::WrongType {
            variable: Identifier::from_static("RESPONSE"),
            cardinality: Cardinality::Single,
            base_type: Some(BaseType::String),
        })
    );
    assert_eq!(session, before);
    let essay = VariableValue::Single(Single::String(
        "Iron oxide in its dust and rocks reflects red light.".to_owned(),
    ));
    session
        .respond(&item, response(essay.clone()))
        .expect("one string is a response");
    assert_eq!(variable(&session, "RESPONSE"), Some(essay));
}

#[test]
fn a_response_to_a_variable_undeclared_or_bound_to_no_interaction_is_rejected() {
    let item = support::item_from(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="hidden" title="Mars" time-dependent="false">
                 <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"/>
                 <qti-response-declaration identifier="HIDDEN" cardinality="single" base-type="integer"/>
                 <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
                 <qti-item-body>
                   <qti-choice-interaction response-identifier="RESPONSE">
                     <qti-simple-choice identifier="A">Mars</qti-simple-choice>
                   </qti-choice-interaction>
                 </qti-item-body>
                 <qti-response-processing>
                   <qti-set-outcome-value identifier="SCORE">
                     <qti-integer-to-float><qti-variable identifier="HIDDEN"/></qti-integer-to-float>
                   </qti-set-outcome-value>
                 </qti-response-processing>
               </qti-assessment-item>"#,
    );
    let mut session = ItemSession::new(&item, 1);
    session.begin(&item, at(5_000)).expect("the attempt begins");
    let before = session.clone();
    let mut respond = |variable: &Identifier| {
        session.respond(&item, BTreeMap::from([(variable.clone(), integer(10))]))
    };
    let [unbound, undeclared] = ["HIDDEN", "OTHER"].map(Identifier::from_static);
    assert_eq!(respond(&unbound), Err(ItemInputError::Unbound(unbound)));
    assert_eq!(
        respond(&undeclared),
        Err(ItemInputError::UnknownResponse(undeclared))
    );
    assert_eq!(session, before);
}

#[test]
fn a_session_of_an_item_alone_does_not_validate_its_responses() {
    let item = support::item_with("choice/multiple-selection", |text| {
        text.replace(
            "<qti-choice-interaction ",
            r#"<qti-choice-interaction min-choices="2" "#,
        )
    });
    let mut session = ItemSession::new(&item, 1);
    session.begin(&item, at(0)).expect("the attempt begins");
    session.submit(&item, at(1_000)).expect("the attempt ends");
}

/// qti/item-processing#Minimum choices not met
#[test]
fn a_rejection_names_every_response_refused_and_every_constraint_broken() {
    let item = support::item_from(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="moons" title="Moons" time-dependent="false">
             <qti-response-declaration identifier="MOONS" cardinality="multiple" base-type="identifier"/>
             <qti-response-declaration identifier="NAME" cardinality="single" base-type="string"/>
             <qti-response-declaration identifier="PLANET" cardinality="single" base-type="identifier"/>
             <qti-item-body>
               <qti-choice-interaction response-identifier="MOONS" min-choices="2" max-choices="2">
                 <qti-simple-choice identifier="Phobos">Phobos</qti-simple-choice>
                 <qti-simple-choice identifier="Deimos">Deimos</qti-simple-choice>
                 <qti-simple-choice identifier="Io">Io</qti-simple-choice>
               </qti-choice-interaction>
               <p>Name a moon: <qti-text-entry-interaction response-identifier="NAME" pattern-mask="[A-Z][a-z]+"/></p>
               <p>It orbits <qti-inline-choice-interaction response-identifier="PLANET"><qti-inline-choice identifier="Mars">Mars</qti-inline-choice></qti-inline-choice-interaction>.</p>
             </qti-item-body>
           </qti-assessment-item>"#,
    );
    let mut session = ItemSession::with_setup(
        &item,
        ItemSetup {
            validate_responses: true,
            ..setup()
        },
    )
    .expect("the setup is the item's");
    session.begin(&item, at(0)).expect("the attempt begins");
    let moons = Identifier::from_static("MOONS");
    let name = Identifier::from_static("NAME");
    let planet = Identifier::from_static("PLANET");
    let selecting = |selected: &[&'static str]| {
        VariableValue::Multiple(
            selected
                .iter()
                .map(|moon| Single::Identifier(Identifier::from_static(moon)))
                .collect(),
        )
    };
    let before = session.clone();
    assert_eq!(
        session.respond(
            &item,
            BTreeMap::from([
                (planet.clone(), identifier("Jupiter")),
                (moons.clone(), selecting(&["Phobos", "Deimos", "Io"])),
                (
                    name.clone(),
                    VariableValue::Single(Single::String("Io".to_owned()))
                ),
            ])
        ),
        Err(ItemInputError::Responses(vec![
            RefusedResponse {
                variable: moons.clone(),
                invalid: InvalidResponse::TooManyChoices(2),
            },
            RefusedResponse {
                variable: planet.clone(),
                invalid: InvalidResponse::NotAChoice(Identifier::from_static("Jupiter")),
            },
        ])),
        "each response refused is named, and none is recorded"
    );
    assert_eq!(session, before);
    session
        .respond(
            &item,
            BTreeMap::from([
                (moons.clone(), selecting(&["Phobos"])),
                (
                    name.clone(),
                    VariableValue::Single(Single::String("io".to_owned())),
                ),
            ]),
        )
        .expect("each response is one its interaction produces");
    let before = session.clone();
    assert_eq!(
        session.submit(&item, at(3_000)),
        Err(ItemInputError::Constraints(vec![
            BrokenConstraint {
                variable: moons,
                violation: Violation::TooFewChoices(2),
            },
            BrokenConstraint {
                variable: name,
                violation: Violation::PatternMask,
            },
        ])),
        "each constraint broken is named"
    );
    assert_eq!(session, before);
}

/// The kernel passes the message on to the client that sent the input.
#[test]
fn a_rejection_says_what_was_asked_and_names_each_response() {
    let [moons, name] = ["MOONS", "NAME"].map(Identifier::from_static);
    for (rejection, message) in [
        (
            ItemInputError::WrongState {
                input: ItemInput::Respond,
                state: ItemState::Closed,
            },
            "responding is not possible while the item session is closed",
        ),
        (
            ItemInputError::Responses(vec![
                RefusedResponse {
                    variable: moons.clone(),
                    invalid: InvalidResponse::TooManyChoices(2),
                },
                RefusedResponse {
                    variable: name.clone(),
                    invalid: InvalidResponse::NotAChoice(Identifier::from_static("Io")),
                },
            ]),
            "the response to MOONS selects more than the 2 choices allowed; \
             the response to NAME names Io, which its interaction does not offer",
        ),
        (
            ItemInputError::Constraints(vec![
                BrokenConstraint {
                    variable: moons,
                    violation: Violation::TooFewChoices(2),
                },
                BrokenConstraint {
                    variable: name,
                    violation: Violation::PatternMask,
                },
            ]),
            "the response to MOONS selects fewer choices than the 2 required; \
             the response to NAME does not match its pattern mask",
        ),
    ] {
        assert_eq!(rejection.to_string(), message);
    }
}

/// qti/item-processing#Attempt ended through a hidden interaction
#[test]
fn an_interaction_inside_hidden_content_ends_no_attempt_and_plays_nothing() {
    let item = support::item_from(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="hidden-end" title="Moons" adaptive="true" time-dependent="false">
             <qti-response-declaration identifier="GIVE_UP" cardinality="single" base-type="boolean"/>
             <qti-response-declaration identifier="PLAYS" cardinality="single" base-type="integer"/>
             <qti-outcome-declaration identifier="FEEDBACK" cardinality="single" base-type="identifier"/>
             <qti-item-body>
               <qti-feedback-block outcome-identifier="FEEDBACK" identifier="explain">
                 <qti-content-body>
                   <qti-media-interaction response-identifier="PLAYS" autostart="false"><audio src="moons.mp3"/></qti-media-interaction>
                   <p><qti-end-attempt-interaction response-identifier="GIVE_UP" title="Give up"/></p>
                 </qti-content-body>
               </qti-feedback-block>
             </qti-item-body>
           </qti-assessment-item>"#,
    );
    let mut session = ItemSession::new(&item, 1);
    session.begin(&item, at(0)).expect("the attempt begins");
    let before = session.clone();
    let give_up = Identifier::from_static("GIVE_UP");
    assert_eq!(
        session.end_attempt(&item, at(1_000), &give_up),
        Err(ItemInputError::Hidden(give_up))
    );
    let plays = Identifier::from_static("PLAYS");
    assert_eq!(
        session.play(&item, &plays),
        Err(ItemInputError::Hidden(plays))
    );
    assert_eq!(session, before);
}

#[test]
fn an_interaction_or_a_choice_inside_hidden_content_takes_no_response() {
    let item = support::item_from(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="hidden" title="Moons" adaptive="true" time-dependent="false">
             <qti-response-declaration identifier="MOONS" cardinality="multiple" base-type="directedPair"/>
             <qti-response-declaration identifier="YEAR" cardinality="single" base-type="integer"/>
             <qti-response-declaration identifier="TYPED" cardinality="single" base-type="string"/>
             <qti-outcome-declaration identifier="FEEDBACK" cardinality="single" base-type="identifier"/>
             <qti-template-declaration identifier="LEVEL" cardinality="single" base-type="identifier"/>
             <qti-item-body>
               <qti-gap-match-interaction response-identifier="MOONS" max-associations="0">
                 <qti-gap-text identifier="Phobos" match-max="0">Phobos</qti-gap-text>
                 <p>Mars: <qti-gap identifier="Mars"/><qti-template-inline template-identifier="LEVEL" identifier="hard">, Jupiter: <qti-gap identifier="Jupiter"/></qti-template-inline></p>
               </qti-gap-match-interaction>
               <qti-feedback-block outcome-identifier="FEEDBACK" identifier="explain">
                 <qti-content-body><p>Found in <qti-text-entry-interaction response-identifier="YEAR" string-identifier="TYPED"/></p></qti-content-body>
               </qti-feedback-block>
             </qti-item-body>
           </qti-assessment-item>"#,
    );
    let mut session = ItemSession::new(&item, 1);
    session.begin(&item, at(0)).expect("the attempt begins");
    let before = session.clone();
    let typed = VariableValue::Single(Single::String("1877".to_owned()));
    for (response, value) in [("YEAR", integer(1877)), ("TYPED", typed)] {
        let response = Identifier::from_static(response);
        assert_eq!(
            session.respond(&item, BTreeMap::from([(response.clone(), value)])),
            Err(ItemInputError::Hidden(response)),
            "the feedback around the text entry is hidden"
        );
        assert_eq!(session, before);
    }
    let pair = |gap: &'static str| {
        VariableValue::Multiple(vec![Single::DirectedPair(Pair {
            first: Identifier::from_static("Phobos"),
            second: Identifier::from_static(gap),
        })])
    };
    let moons = Identifier::from_static("MOONS");
    assert_eq!(
        session.respond(&item, BTreeMap::from([(moons.clone(), pair("Jupiter"))])),
        Err(ItemInputError::Responses(vec![RefusedResponse {
            variable: moons.clone(),
            invalid: InvalidResponse::NotAChoice(Identifier::from_static("Jupiter")),
        }])),
        "the template inline around the gap is hidden"
    );
    assert_eq!(session, before);
    session
        .respond(&item, BTreeMap::from([(moons, pair("Mars"))]))
        .expect("the gap shown takes the response");
}

#[test]
fn constraints_count_only_the_choices_a_template_variable_shows() {
    let item = support::item_from(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="ordered" title="Planets by size" time-dependent="false">
             <qti-response-declaration identifier="RESPONSE" cardinality="ordered" base-type="identifier"/>
             <qti-template-declaration identifier="LEVEL" cardinality="single" base-type="identifier"/>
             <qti-item-body>
               <qti-order-interaction response-identifier="RESPONSE">
                 <qti-simple-choice identifier="Jupiter">Jupiter</qti-simple-choice>
                 <qti-simple-choice identifier="Earth">Earth</qti-simple-choice>
                 <qti-simple-choice identifier="Ceres" template-identifier="LEVEL">Ceres</qti-simple-choice>
               </qti-order-interaction>
             </qti-item-body>
           </qti-assessment-item>"#,
    );
    let mut session = ItemSession::with_setup(
        &item,
        ItemSetup {
            validate_responses: true,
            ..setup()
        },
    )
    .expect("the setup is the item's");
    session.begin(&item, at(0)).expect("the attempt begins");
    let ordered = VariableValue::Ordered(
        ["Jupiter", "Earth"]
            .map(|planet| Single::Identifier(Identifier::from_static(planet)))
            .to_vec(),
    );
    session
        .respond(
            &item,
            BTreeMap::from([(Identifier::from_static("RESPONSE"), ordered)]),
        )
        .expect("the two choices shown are ordered");
    session
        .submit(&item, at(2_000))
        .expect("Ceres is hidden, so ordering the two others meets the constraint");
    assert_eq!(session.state(), ItemState::Closed);
}

#[test]
fn a_multiple_response_equal_to_its_default_in_another_order_is_no_response() {
    let item = support::item_with("constraint-validation/not-requested", |item| {
        item.replace(
            r#"<qti-response-declaration identifier="RESPONSE" cardinality="multiple" base-type="identifier">"#,
            r#"<qti-response-declaration identifier="RESPONSE" cardinality="multiple" base-type="identifier">
                 <qti-default-value><qti-value>Red</qti-value><qti-value>Blue</qti-value></qti-default-value>"#,
        )
    });
    let mut session = ItemSession::new(&item, 3);
    session.begin(&item, at(0)).expect("the attempt begins");
    let colors = |names: [&'static str; 2]| {
        VariableValue::Multiple(
            names
                .map(|name| Single::Identifier(Identifier::from_static(name)))
                .to_vec(),
        )
    };
    let response = Identifier::from_static("RESPONSE");
    session
        .respond(
            &item,
            BTreeMap::from([(response.clone(), colors(["Blue", "Red"]))]),
        )
        .expect("the response is taken");
    assert!(!session.responded(&item), "the default, reordered");
    session
        .respond(
            &item,
            BTreeMap::from([(response, colors(["Blue", "Green"]))]),
        )
        .expect("the response is taken");
    assert!(session.responded(&item));
    session
        .respond(
            &item,
            BTreeMap::from([(Identifier::from_static("RESPONSE"), VariableValue::Null)]),
        )
        .expect("the response is cleared");
    assert!(!session.responded(&item), "cleared");
}

#[test]
fn a_default_the_candidate_saves_is_an_answer_until_they_clear_it_whatever_another_response_holds()
{
    let item = support::item_from(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="planet" title="Planet" time-dependent="false">
             <qti-response-declaration identifier="PLANET" cardinality="single" base-type="identifier">
               <qti-default-value><qti-value>Mars</qti-value></qti-default-value>
             </qti-response-declaration>
             <qti-response-declaration identifier="MOON" cardinality="single" base-type="identifier">
               <qti-default-value><qti-value>Phobos</qti-value></qti-default-value>
             </qti-response-declaration>
             <qti-item-body>
               <qti-choice-interaction response-identifier="PLANET"><qti-simple-choice identifier="Mars">Mars</qti-simple-choice></qti-choice-interaction>
               <qti-choice-interaction response-identifier="MOON"><qti-simple-choice identifier="Phobos">Phobos</qti-simple-choice></qti-choice-interaction>
             </qti-item-body>
           </qti-assessment-item>"#,
    );
    let mut session = ItemSession::new(&item, 1);
    session.begin(&item, at(0)).expect("the attempt begins");
    let [planet, moon] = ["PLANET", "MOON"].map(Identifier::from_static);
    let mars = VariableValue::Single(Single::Identifier(Identifier::from_static("Mars")));
    assert!(!session.answered(&item), "the defaults, left as they were");
    let changes = [
        (&planet, mars.clone(), true),
        (&planet, VariableValue::Null, false),
        (&planet, mars, true),
        (&moon, VariableValue::Null, true),
    ];
    for (response, value, answered) in changes {
        session
            .respond(&item, BTreeMap::from([(response.clone(), value.clone())]))
            .expect("the response is taken");
        assert!(!session.responded(&item), "a default is no response");
        assert_eq!(session.answered(&item), answered, "{response} {value:?}");
        let restored = ItemSession::restore(&item, &session.save()).expect("it restores");
        assert_eq!(restored, session);
    }
}

/// qti/item-processing#Play limit reached
#[test]
fn a_play_counts_in_the_response_up_to_max_plays_and_nothing_else_sets_it() {
    let item = support::item("media/plays");
    let plays = Identifier::from_static("LISTENING");
    let mut session = ItemSession::new(&item, 1);
    assert_eq!(
        session.play(&item, &plays),
        Err(ItemInputError::WrongState {
            input: ItemInput::Play,
            state: ItemState::Initial,
        })
    );
    session.begin(&item, at(5_000)).expect("the attempt begins");
    for _ in 0..2 {
        session.play(&item, &plays).expect("the media plays");
    }
    let before = session.clone();
    assert_eq!(
        session.play(&item, &plays),
        Err(ItemInputError::PlayLimit {
            variable: plays.clone(),
            allowed: 2,
        })
    );
    assert_eq!(
        session.respond(&item, [(plays.clone(), integer(1))].into()),
        Err(ItemInputError::Responses(vec![RefusedResponse {
            variable: plays.clone(),
            invalid: InvalidResponse::PlayCount,
        }]))
    );
    let other = Identifier::from_static("OTHER");
    assert_eq!(
        session.play(&item, &other),
        Err(ItemInputError::NoMedia(other))
    );
    assert_eq!(session, before);
    assert_eq!(variable(&session, "LISTENING"), Some(integer(2)));
}

/// qti/item-processing#Media without a play limit
#[test]
fn a_media_object_without_max_plays_plays_a_42nd_time() {
    let item = support::item("media/plays");
    let plays = Identifier::from_static("WATCHING");
    let mut session = ItemSession::new(&item, 1);
    session.begin(&item, at(5_000)).expect("the attempt begins");
    for play in 1..=42 {
        session
            .play(&item, &plays)
            .unwrap_or_else(|error| panic!("play {play} is accepted: {error:?}"));
    }
    assert_eq!(variable(&session, "WATCHING"), Some(integer(42)));
}
