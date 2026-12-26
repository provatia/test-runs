//! Response processing: the work of a run, and what its expressions read.

use std::collections::BTreeMap;

use provatia_qti::{Identifier, Single, VariableValue};
use provatia_qti_runtime::{
    Context, ItemContent, ItemInputError, ItemSession, ItemSetup, RestoreError, StoppedProcessing,
};

use crate::attempts::allowing;
use crate::support::{self, at, choice, identifier, integer, setup, variable};

/// qti/item-processing#Score independent of order
#[test]
fn sessions_whose_seeds_order_the_choices_differently_score_alike() {
    let item = support::item_from(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="planets" title="Planets" time-dependent="false">
                 <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier">
                   <qti-correct-response><qti-value>D</qti-value></qti-correct-response>
                 </qti-response-declaration>
                 <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
                 <qti-item-body>
                   <qti-choice-interaction response-identifier="RESPONSE" shuffle="true">
                     <qti-simple-choice identifier="A">Mercury</qti-simple-choice>
                     <qti-simple-choice identifier="B">Venus</qti-simple-choice>
                     <qti-simple-choice identifier="C">Earth</qti-simple-choice>
                     <qti-simple-choice identifier="D">Mars</qti-simple-choice>
                   </qti-choice-interaction>
                 </qti-item-body>
                 <qti-response-processing template="https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/match_correct.xml"/>
               </qti-assessment-item>"#,
    );
    let scored = |seed| {
        let mut session = ItemSession::new(&item, seed);
        let order = session
            .choice_orders()
            .map(|(_, order)| order.to_vec())
            .next()
            .expect("the item has a choice interaction");
        session.begin(&item, at(0)).expect("the attempt begins");
        session
            .respond(&item, choice("D"))
            .expect("the response is recorded");
        session.submit(&item, at(9_000)).expect("the attempt ends");
        (order, variable(&session, "SCORE"))
    };
    let (first_order, first_score) = scored(1);
    let (second_order, second_score) = scored(2);
    assert_ne!(
        first_order, second_order,
        "the seeds order the choices differently"
    );
    assert_eq!(first_score, Some(VariableValue::Single(Single::Float(1.0))));
    assert_eq!(first_score, second_score);
}

/// The test of interpretation INT-050 of the conformance suite.
#[test]
fn a_category_escape_takes_the_categories_of_a_recent_unicode_version() {
    let item = support::item_from(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="letters" title="Letters" time-dependent="false">
             <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>
             <qti-outcome-declaration identifier="CAPITAL" cardinality="single" base-type="boolean"/>
             <qti-item-body><p><qti-text-entry-interaction response-identifier="RESPONSE"/></p></qti-item-body>
             <qti-response-processing>
               <qti-set-outcome-value identifier="CAPITAL">
                 <qti-pattern-match pattern="\p{Lu}"><qti-variable identifier="RESPONSE"/></qti-pattern-match>
               </qti-set-outcome-value>
             </qti-response-processing>
           </qti-assessment-item>"#,
    );
    // U+A7C0, LATIN CAPITAL LETTER OLD POLISH O, was assigned in Unicode 14.0.
    for (typed, capital) in [("A", true), ("\u{a7c0}", true), ("a", false)] {
        let mut session = ItemSession::new(&item, 1);
        session.begin(&item, at(0)).expect("the attempt begins");
        let response = VariableValue::Single(Single::String(typed.to_owned()));
        session
            .respond(
                &item,
                BTreeMap::from([(Identifier::from_static("RESPONSE"), response)]),
            )
            .expect("the string is recorded");
        session.submit(&item, at(2_000)).expect("the attempt ends");
        assert_eq!(
            variable(&session, "CAPITAL"),
            Some(VariableValue::Single(Single::Boolean(capital))),
            "{typed}"
        );
    }
}

/// qti/item-processing#Response processing without an end in sight
///
/// The test of interpretation INT-054 of the conformance suite.
#[test]
fn a_run_of_processing_that_spends_its_work_sets_nothing() {
    let long = "a".repeat(2_000);
    let item = support::item_from(&format!(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="costly" title="Costly" time-dependent="false">
             <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>
             <qti-outcome-declaration identifier="FIRST" cardinality="single" base-type="integer">
               <qti-default-value><qti-value>-1</qti-value></qti-default-value>
             </qti-outcome-declaration>
             <qti-outcome-declaration identifier="DRAWN" cardinality="single" base-type="integer"/>
             <qti-outcome-declaration identifier="MATCHES" cardinality="ordered" base-type="boolean"/>
             <qti-template-declaration identifier="A" cardinality="single" base-type="integer">
               <qti-default-value><qti-value>3</qti-value></qti-default-value>
             </qti-template-declaration>
             <qti-template-declaration identifier="FOUND" cardinality="ordered" base-type="boolean"/>
             <qti-template-processing>
               <qti-set-template-value identifier="A"><qti-random-integer min="4" max="1000"/></qti-set-template-value>
               <qti-set-template-value identifier="FOUND">
                 <qti-repeat number-repeats="65536">
                   <qti-pattern-match pattern="(a{{1,999}})*b"><qti-base-value base-type="string">{long}</qti-base-value></qti-pattern-match>
                 </qti-repeat>
               </qti-set-template-value>
             </qti-template-processing>
             <qti-item-body><p><qti-text-entry-interaction response-identifier="RESPONSE"/></p></qti-item-body>
             <qti-response-processing>
               <qti-set-outcome-value identifier="completionStatus"><qti-base-value base-type="identifier">completed</qti-base-value></qti-set-outcome-value>
               <qti-set-outcome-value identifier="FIRST"><qti-base-value base-type="integer">1</qti-base-value></qti-set-outcome-value>
               <qti-set-outcome-value identifier="DRAWN"><qti-random-integer min="1" max="1000"/></qti-set-outcome-value>
               <qti-set-outcome-value identifier="MATCHES">
                 <qti-repeat number-repeats="65536">
                   <qti-pattern-match pattern="(a{{1,999}})*b"><qti-variable identifier="RESPONSE"/></qti-pattern-match>
                 </qti-repeat>
               </qti-set-outcome-value>
             </qti-response-processing>
           </qti-assessment-item>"#
    ));
    let mut session = ItemSession::new(&item, 1);
    assert_eq!(
        [variable(&session, "A"), variable(&session, "FOUND")],
        [Some(integer(3)), Some(VariableValue::Null)],
        "template processing that spends its work leaves the defaults"
    );
    assert_eq!(
        session.stopped_processing(),
        Some(StoppedProcessing::Template)
    );
    assert_eq!(
        session.save()["state"]["randomState"],
        1,
        "template processing leaves the random source"
    );
    session.begin(&item, at(0)).expect("the attempt begins");
    let long = VariableValue::Single(Single::String(long));
    session
        .respond(
            &item,
            BTreeMap::from([(Identifier::from_static("RESPONSE"), long.clone())]),
        )
        .expect("the string is recorded");
    session.submit(&item, at(2_000)).expect("the attempt ends");
    assert_eq!(
        [variable(&session, "FIRST"), variable(&session, "MATCHES")],
        [Some(integer(-1)), Some(VariableValue::Null)],
        "response processing that spends its work sets no outcome, the first rule's included"
    );
    assert_eq!(
        variable(&session, "completionStatus"),
        Some(identifier("unknown"))
    );

    let mut session = allowing(&item, 2);
    session.begin(&item, at(0)).expect("the attempt begins");
    session.submit(&item, at(1)).expect("no response is cheap");
    assert_eq!(variable(&session, "FIRST"), Some(integer(1)));
    session
        .respond(
            &item,
            BTreeMap::from([(Identifier::from_static("RESPONSE"), long)]),
        )
        .expect("the second attempt begins");
    session.submit(&item, at(2)).expect("the attempt ends");
    assert_eq!(
        variable(&session, "FIRST"),
        Some(integer(1)),
        "the outcomes of the first attempt stay"
    );
    assert_eq!(
        session.stopped_processing(),
        Some(StoppedProcessing::Template),
        "the candidate was given the item unfinished"
    );
}

/// The white space around a key is a part of it, and the player gives none
/// around a typed answer.
///
/// The test of interpretation INT-121 of the conformance suite.
#[test]
fn a_key_with_white_space_around_it_is_not_the_text_without_it() {
    let item = support::item_from(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="capital" title="Capital" time-dependent="false">
             <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string">
               <qti-correct-response><qti-value>
Paris
</qti-value></qti-correct-response>
               <qti-mapping default-value="0"><qti-map-entry map-key=" Paris " mapped-value="1"/></qti-mapping>
             </qti-response-declaration>
             <qti-outcome-declaration identifier="CORRECT" cardinality="single" base-type="boolean"/>
             <qti-outcome-declaration identifier="MAPPED" cardinality="single" base-type="float"/>
             <qti-outcome-declaration identifier="COMPARED" cardinality="single" base-type="boolean"/>
             <qti-item-body><p><qti-text-entry-interaction response-identifier="RESPONSE"/></p></qti-item-body>
             <qti-response-processing>
               <qti-set-outcome-value identifier="CORRECT"><qti-match><qti-variable identifier="RESPONSE"/><qti-correct identifier="RESPONSE"/></qti-match></qti-set-outcome-value>
               <qti-set-outcome-value identifier="MAPPED"><qti-map-response identifier="RESPONSE"/></qti-set-outcome-value>
               <qti-set-outcome-value identifier="COMPARED"><qti-string-match case-sensitive="false"><qti-variable identifier="RESPONSE"/><qti-base-value base-type="string"> Paris </qti-base-value></qti-string-match></qti-set-outcome-value>
             </qti-response-processing>
           </qti-assessment-item>"#,
    );
    for (typed, right) in [("Paris", false), (" Paris ", true)] {
        let mut session = ItemSession::new(&item, 1);
        session.begin(&item, at(0)).expect("the attempt begins");
        let typed = VariableValue::Single(Single::String(typed.to_owned()));
        session
            .respond(
                &item,
                BTreeMap::from([(Identifier::from_static("RESPONSE"), typed)]),
            )
            .expect("the string is recorded");
        session.submit(&item, at(2_000)).expect("the attempt ends");
        let boolean = Some(VariableValue::Single(Single::Boolean(right)));
        let points = Some(VariableValue::Single(Single::Float(f64::from(u8::from(
            right,
        )))));
        assert_eq!(
            ["CORRECT", "MAPPED", "COMPARED"].map(|outcome| variable(&session, outcome)),
            [boolean.clone(), points, boolean]
        );
    }
}

/// An item with a string response, the outcomes `SHORT`, whether it is of at
/// most 100 characters, `LETTERS`, whether it matches the pattern `letters`,
/// and `TRIES`, the submissions of an adaptive item, and the attribute
/// `adaptive`.
fn essay(adaptive: &str, letters: &str) -> ItemContent {
    support::item_from(&format!(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="essay" title="Essay" time-dependent="false" {adaptive}>
             <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>
             <qti-outcome-declaration identifier="SHORT" cardinality="single" base-type="boolean"/>
             <qti-outcome-declaration identifier="LETTERS" cardinality="single" base-type="boolean"/>
             <qti-outcome-declaration identifier="TRIES" cardinality="single" base-type="integer"/>
             <qti-item-body><p><qti-text-entry-interaction response-identifier="RESPONSE"/></p></qti-item-body>
             <qti-response-processing>
               <qti-set-outcome-value identifier="SHORT"><qti-pattern-match pattern=".{{1,100}}"><qti-variable identifier="RESPONSE"/></qti-pattern-match></qti-set-outcome-value>
               <qti-set-outcome-value identifier="LETTERS"><qti-pattern-match pattern="{letters}"><qti-variable identifier="RESPONSE"/></qti-pattern-match></qti-set-outcome-value>
               <qti-set-outcome-value identifier="TRIES"><qti-sum><qti-variable identifier="TRIES"/><qti-base-value base-type="integer">1</qti-base-value></qti-sum></qti-set-outcome-value>
             </qti-response-processing>
           </qti-assessment-item>"#
    ))
}

/// A pattern of 1,000 positions, which 2,000 letters match, and which is not
/// matched against 2,001.
const LETTERS: &str = "([a-z]{1,500})+";

/// Submits `letters` letters in `session`, a session of `item`.
fn submit_letters(session: &mut ItemSession, item: &ItemContent, letters: usize) {
    let typed = VariableValue::Single(Single::String("a".repeat(letters)));
    session
        .respond(
            item,
            BTreeMap::from([(Identifier::from_static("RESPONSE"), typed)]),
        )
        .expect("the string is recorded");
    session.submit(item, at(2_000)).expect("the attempt ends");
}

/// The outcomes of `session`, a session of [`essay`], and what of its
/// processing stopped.
fn outcomes(session: &ItemSession) -> ([Option<VariableValue>; 3], Option<StoppedProcessing>) {
    (
        ["SHORT", "LETTERS", "TRIES"].map(|outcome| variable(session, outcome)),
        session.stopped_processing(),
    )
}

/// What [`outcomes`] gives where the last run ended.
fn ended(
    short: bool,
    letters: bool,
    tries: i64,
) -> ([Option<VariableValue>; 3], Option<StoppedProcessing>) {
    let boolean = |value| Some(VariableValue::Single(Single::Boolean(value)));
    (
        [boolean(short), boolean(letters), Some(integer(tries))],
        None,
    )
}

/// qti/item-processing#Match past its bound
///
/// The test of interpretation INT-053 of the conformance suite.
#[test]
fn a_match_past_its_bound_stops_the_run_and_the_session_says_so() {
    let item = essay("", LETTERS);
    let submitted = |letters| {
        let mut session = ItemSession::new(&item, 1);
        session.begin(&item, at(0)).expect("the attempt begins");
        submit_letters(&mut session, &item, letters);
        assert_eq!(
            ItemSession::restore(&item, &session.save()).expect("the session restores"),
            session
        );
        session
    };
    assert_eq!(outcomes(&submitted(100)), ended(true, true, 1));
    assert_eq!(
        outcomes(&submitted(2_000)),
        ended(false, true, 1),
        "a string longer than every string a pattern matches is not matched"
    );
    let mut stopped = submitted(2_001);
    assert_eq!(
        outcomes(&stopped),
        (
            [
                Some(VariableValue::Null),
                Some(VariableValue::Null),
                Some(integer(0))
            ],
            Some(StoppedProcessing::Response),
        )
    );

    let cheaper = essay("", "[a-z]+");
    stopped
        .reevaluate(&item, &item, &cheaper)
        .expect("the version declares the same response");
    assert_eq!(outcomes(&stopped), ended(false, true, 1));
}

/// The candidate was given the item with the default of what its template
/// processing draws, and a version whose processing ends scores that.
#[test]
fn a_version_scores_an_item_whose_template_processing_stopped_by_what_was_shown() {
    let printing = |rounds: u32| {
        let text = "a".repeat(1_600);
        support::item_from(&format!(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="printing" title="Printing" time-dependent="false">
                 <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>
                 <qti-outcome-declaration identifier="SHOWN" cardinality="single" base-type="integer"/>
                 <qti-template-declaration identifier="A" cardinality="single" base-type="integer"><qti-default-value><qti-value>3</qti-value></qti-default-value></qti-template-declaration>
                 <qti-template-declaration identifier="COPIES" cardinality="ordered" base-type="string"/>
                 <qti-template-processing>
                   <qti-set-template-value identifier="A"><qti-random-integer min="4" max="1000"/></qti-set-template-value>
                   <qti-set-template-value identifier="COPIES"><qti-repeat number-repeats="{rounds}"><qti-base-value base-type="string">{text}</qti-base-value></qti-repeat></qti-set-template-value>
                 </qti-template-processing>
                 <qti-item-body><p><qti-printed-variable identifier="A"/> <qti-text-entry-interaction response-identifier="RESPONSE"/></p></qti-item-body>
                 <qti-response-processing><qti-set-outcome-value identifier="SHOWN"><qti-variable identifier="A"/></qti-set-outcome-value></qti-response-processing>
               </qti-assessment-item>"#
        ))
    };
    let (stopping, ending) = (printing(65_536), printing(1));
    let mut session = ItemSession::new(&stopping, 1);
    session.begin(&stopping, at(0)).expect("the attempt begins");
    submit_letters(&mut session, &stopping, 1);
    assert_eq!(
        session.stopped_processing(),
        Some(StoppedProcessing::Template)
    );
    session
        .reevaluate(&stopping, &stopping, &ending)
        .expect("the version shows the same number");
    assert_eq!(session.stopped_processing(), None);
    assert_eq!(variable(&session, "SHOWN"), Some(integer(3)));
}

/// qti/item-processing#Stopped submission before another
#[test]
fn a_submission_that_stopped_counts_only_where_the_outcomes_build_on_it() {
    for (adaptive, stopped) in [
        ("", None),
        (r#"adaptive="true""#, Some(StoppedProcessing::Response)),
    ] {
        let item = essay(adaptive, LETTERS);
        let mut session = allowing(&item, 2);
        session.begin(&item, at(0)).expect("the attempt begins");
        submit_letters(&mut session, &item, 2_001);
        assert_eq!(
            session.stopped_processing(),
            Some(StoppedProcessing::Response)
        );
        submit_letters(&mut session, &item, 5);
        let (set, _) = ended(true, true, 1);
        assert_eq!(outcomes(&session), (set, stopped), "{adaptive}");
    }
}

/// The test of interpretation INT-054 of the conformance suite.
#[test]
fn text_attributes_mappings_areas_and_searches_take_work_by_their_size() {
    let corners: Vec<String> = (0..100).map(|x| format!("{x},{}", x * x)).collect();
    let corners = corners.join(",");
    let entries: Vec<String> = (0..100)
        .map(|key| format!(r#"<qti-map-entry map-key="{key}" mapped-value="1"/>"#))
        .collect();
    let entries = entries.concat();
    let repeated = |rounds: i64, operand: &str| {
        format!(r#"<qti-repeat number-repeats="{rounds}">{operand}</qti-repeat>"#)
    };
    let one = r#"<qti-base-value base-type="integer">1</qti-base-value>"#;
    let string = r#"<qti-variable identifier="RESPONSE"/>"#.to_owned();
    let mapped = r#"<qti-map-response identifier="NUMBER"/>"#.to_owned();
    let area_mapped = r#"<qti-map-response-point identifier="SPOT"/>"#.to_owned();
    let inside = format!(
        r#"<qti-inside shape="poly" coords="{corners}"><qti-base-value base-type="point">50 60</qti-base-value></qti-inside>"#
    );
    // An attribute that names a text reads it, and finds no number there.
    let numbered = format!(
        r#"<qti-is-null><qti-index n="RESPONSE"><qti-ordered>{one}</qti-ordered></qti-index></qti-is-null>"#
    );
    let tolerated = format!(
        r#"<qti-is-null><qti-equal tolerance-mode="absolute" tolerance="TYPED">{one}{one}</qti-equal></qti-is-null>"#
    );
    let searched = |whole, part| {
        format!(
            "<qti-contains>{}{}</qti-contains>",
            repeated(whole, one),
            repeated(part, one)
        )
    };
    // Each expression, and whether a run that evaluates it ends within its
    // work: 65,536 rounds of 100 units take 6,553,600 of the 5,000,000.
    for (expression, within) in [
        (repeated(1_000, &string), true),
        (repeated(65_536, &string), false),
        (repeated(1_000, &mapped), true),
        (repeated(65_536, &mapped), false),
        (repeated(1_000, &area_mapped), true),
        (repeated(65_536, &area_mapped), false),
        (repeated(1_000, &inside), true),
        (repeated(65_536, &inside), false),
        (repeated(1_000, &numbered), true),
        (repeated(65_536, &numbered), false),
        (repeated(1_000, &tolerated), true),
        (repeated(65_536, &tolerated), false),
        (searched(1_000, 1_000), true),
        (searched(3_000, 2_000), false),
    ] {
        let item = support::item_from(&format!(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="costly" title="Costly" time-dependent="false">
                 <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>
                 <qti-response-declaration identifier="NUMBER" cardinality="single" base-type="integer">
                   <qti-default-value><qti-value>1</qti-value></qti-default-value>
                   <qti-mapping>{entries}</qti-mapping>
                 </qti-response-declaration>
                 <qti-response-declaration identifier="SPOT" cardinality="single" base-type="point">
                   <qti-default-value><qti-value>50 60</qti-value></qti-default-value>
                   <qti-area-mapping><qti-area-map-entry shape="poly" coords="{corners}" mapped-value="1"/></qti-area-mapping>
                 </qti-response-declaration>
                 <qti-outcome-declaration identifier="TYPED" cardinality="single" base-type="string"/>
                 <qti-outcome-declaration identifier="EMPTY" cardinality="single" base-type="boolean"/>
                 <qti-item-body><p><qti-text-entry-interaction response-identifier="RESPONSE"/></p></qti-item-body>
                 <qti-response-processing>
                   <qti-set-outcome-value identifier="TYPED">{string}</qti-set-outcome-value>
                   <qti-set-outcome-value identifier="EMPTY"><qti-is-null>{expression}</qti-is-null></qti-set-outcome-value>
                 </qti-response-processing>
               </qti-assessment-item>"#
        ));
        let mut session = ItemSession::new(&item, 1);
        session.begin(&item, at(0)).expect("the attempt begins");
        let typed = VariableValue::Single(Single::String("a".repeat(1_600)));
        session
            .respond(
                &item,
                BTreeMap::from([(Identifier::from_static("RESPONSE"), typed)]),
            )
            .expect("the string is recorded");
        session.submit(&item, at(2_000)).expect("the attempt ends");
        let empty = VariableValue::Single(Single::Boolean(false));
        assert_eq!(
            variable(&session, "EMPTY"),
            Some(if within { empty } else { VariableValue::Null }),
            "{expression:.80}"
        );
    }
}

#[test]
fn a_context_supplies_qti_context_and_the_declared_context_variables_or_their_defaults() {
    let item = support::item_from(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="levels" title="Levels" time-dependent="false">
                 <qti-context-declaration identifier="LEVEL" cardinality="single" base-type="integer">
                   <qti-default-value><qti-value>1</qti-value></qti-default-value>
                 </qti-context-declaration>
               </qti-assessment-item>"#,
    );
    let supplied = |context: Context| ItemSetup { context, ..setup() };
    let session = ItemSession::with_setup(
        &item,
        supplied(Context {
            environment_identifier: Some("practice".to_owned()),
            ..Context::default()
        }),
    )
    .expect("the context is the item's");
    assert_eq!(variable(&session, "LEVEL"), Some(integer(1)), "the default");
    assert_eq!(
        variable(&session, "QTI_CONTEXT"),
        Some(VariableValue::Record(vec![(
            Identifier::from_static("environmentIdentifier"),
            Single::String("practice".to_owned()),
        )])),
        "the fields not supplied are left out"
    );
    assert_eq!(
        ItemSession::restore(&item, &session.save()).expect("the session restores"),
        session
    );
    let mut saved = session.save();
    saved["state"]["qtiContext"] = serde_json::json!({ "single": { "string": "practice" } });
    assert!(matches!(
        ItemSession::restore(&item, &saved),
        Err(RestoreError::MistypedVariable(variable)) if variable.as_str() == "QTI_CONTEXT"
    ));
    let other = Identifier::from_static("OTHER");
    assert_eq!(
        ItemSession::with_setup(
            &item,
            supplied(Context {
                variables: BTreeMap::from([(other.clone(), integer(2))]),
                ..Context::default()
            }),
        ),
        Err(ItemInputError::NotAContextVariable(other))
    );
}

#[test]
fn an_item_that_declares_the_built_in_context_reads_the_one_supplied() {
    let item = support::item_from(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="context" title="Context" time-dependent="false">
             <qti-context-declaration identifier="QTI_CONTEXT" cardinality="record"/>
           </qti-assessment-item>"#,
    );
    let session = ItemSession::with_setup(
        &item,
        ItemSetup {
            context: Context {
                candidate_identifier: Some("candidate-17".to_owned()),
                ..Context::default()
            },
            ..setup()
        },
    )
    .expect("the context is the item's");
    assert_eq!(
        variable(&session, "QTI_CONTEXT"),
        Some(VariableValue::Record(vec![(
            Identifier::from_static("candidateIdentifier"),
            Single::String("candidate-17".to_owned()),
        )]))
    );
    let named = session
        .variable_identifiers()
        .filter(|identifier| identifier.as_str() == "QTI_CONTEXT");
    assert_eq!(named.count(), 1);
    assert_eq!(
        ItemSession::restore(&item, &session.save()).expect("the session restores"),
        session
    );
}
