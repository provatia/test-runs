//! Template processing, run on the items of the template fixtures.

use std::collections::BTreeMap;

use provatia_qti::{
    AssessmentItem, AssessmentTest, BaseType, Canonical, Cardinality, Identifier, Single,
    VariableValue,
};
use provatia_qti_runtime::{
    ItemContent, ItemInputError, ItemSession, ItemSetup, Restored, TestContent, TestContentError,
    TestSession,
};

use crate::support::{SUM, at, integer, item, item_from, key, setup};

/// The value of `name` in `session`.
fn variable(session: &ItemSession, name: &'static str) -> VariableValue {
    session
        .variable(&Identifier::from_static(name))
        .expect("the item declares the variable")
}

/// qti/item-processing#Randomised operands
/// qti/item-processing#Solution of a templated item
#[test]
fn the_seed_draws_the_operands_and_the_solution_is_the_sum_of_that_session() {
    let item = item_from(SUM);
    let response = Identifier::from_static("RESPONSE");
    let operand = |session: &ItemSession, name| match variable(session, name) {
        VariableValue::Single(Single::Integer(value)) => value,
        other => panic!("{name} is an integer, not {other:?}"),
    };
    let mut solutions = BTreeMap::new();
    for seed in 0..40 {
        let mut session = ItemSession::new(&item, seed);
        let (a, b) = (operand(&session, "A"), operand(&session, "B"));
        assert!((1..=9).contains(&a) && (1..=9).contains(&b), "seed {seed}");
        assert_eq!(variable(&session, "SUM"), integer(a + b), "seed {seed}");
        assert_eq!(
            ItemSession::new(&item, seed),
            session,
            "the same seed gives the same session"
        );
        session.begin(&item, at(5_000)).expect("the attempt begins");
        assert_eq!(session.solution(&item), None, "the session is open");
        session
            .respond(&item, BTreeMap::from([(response.clone(), integer(a + b))]))
            .expect("the sum is recorded");
        session.submit(&item, at(40_000)).expect("the attempt ends");
        assert_eq!(
            variable(&session, "SCORE"),
            VariableValue::Single(Single::Float(1.0)),
            "seed {seed}"
        );
        let solution = session.solution(&item).expect("the session is closed");
        assert_eq!(solution[&response], integer(a + b), "seed {seed}");
        solutions.insert(a + b, seed);
    }
    assert!(
        solutions.len() > 3,
        "the seeds give sessions of several solutions"
    );
}

/// qti/item-processing#Failing template constraint
#[test]
fn a_false_constraint_restarts_template_processing_until_it_holds() {
    let item = item("template/constraint-restarts");
    // Seed 2 draws 7, 3, and 8 before the 5 that the constraint asks for,
    // each draw advancing the state of the SplitMix64 source by its constant,
    // 0x9e3779b97f4a7c15.
    let session = ItemSession::new(&item, 2);
    assert_eq!(variable(&session, "DRAWN"), integer(5));
    let four_draws = 2_u64.wrapping_add(4_u64.wrapping_mul(0x9e37_79b9_7f4a_7c15));
    assert_eq!(session.save()["state"]["randomState"], four_draws);
}

/// qti/item-processing#Constraint that never holds
#[test]
fn a_constraint_still_false_stops_the_restarts_after_the_hundredth_run() {
    let item = item("template/constraint-never-holds");
    let session = ItemSession::new(&item, 1);
    // The rule setting A draws once in each run, and each draw advances the
    // state of the SplitMix64 source by its constant, 0x9e3779b97f4a7c15.
    let hundred_draws = 1_u64.wrapping_add(100_u64.wrapping_mul(0x9e37_79b9_7f4a_7c15));
    assert_eq!(session.save()["state"]["randomState"], hundred_draws);
}

#[test]
fn a_template_default_supplied_to_a_session_replaces_the_declared_default() {
    let item = item("template/constraint-never-holds");
    let a = Identifier::from_static("A");
    let supplied = |item: &ItemContent, identifier: &Identifier, value: VariableValue| {
        ItemSession::with_setup(
            item,
            ItemSetup {
                template_defaults: BTreeMap::from([(identifier.clone(), value)]),
                ..setup()
            },
        )
    };
    let session =
        supplied(&item, &a, integer(5)).expect("A is a template variable of base type integer");
    assert_eq!(variable(&session, "A"), integer(5));
    assert_eq!(
        variable(&session, "B"),
        integer(6),
        "the constraint never holds, and A keeps its default, 5"
    );
    let score = Identifier::from_static("SCORE");
    assert_eq!(
        supplied(&item_from(SUM), &score, integer(5)),
        Err(ItemInputError::NotATemplate(score))
    );
    assert_eq!(
        supplied(&item, &a, VariableValue::Single(Single::Float(5.0))),
        Err(ItemInputError::WrongType {
            variable: a,
            cardinality: Cardinality::Single,
            base_type: Some(BaseType::Integer),
        })
    );
}

#[test]
fn a_restart_drops_the_correct_responses_and_defaults_the_abandoned_run_set() {
    let constrained = |constraint: &str| {
        item_from(&format!(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="restarts" title="Two moons" time-dependent="false">
                 <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="integer"/>
                 <qti-outcome-declaration identifier="TOTAL" cardinality="single" base-type="integer"/>
                 <qti-template-declaration identifier="A" cardinality="single" base-type="integer">
                   <qti-default-value><qti-value>3</qti-value></qti-default-value>
                 </qti-template-declaration>
                 <qti-template-declaration identifier="B" cardinality="single" base-type="integer">
                   <qti-default-value><qti-value>4</qti-value></qti-default-value>
                 </qti-template-declaration>
                 <qti-template-processing>
                   <qti-set-template-value identifier="A"><qti-random-integer min="1" max="2"/></qti-set-template-value>
                   <qti-set-template-value identifier="B"><qti-random-integer min="1" max="2"/></qti-set-template-value>
                   <qti-set-correct-response identifier="RESPONSE">
                     <qti-sum><qti-variable identifier="A"/><qti-variable identifier="B"/></qti-sum>
                   </qti-set-correct-response>
                   <qti-set-default-value identifier="TOTAL"><qti-variable identifier="A"/></qti-set-default-value>
                   <qti-template-constraint>{constraint}</qti-template-constraint>
                 </qti-template-processing>
               </qti-assessment-item>"#
        ))
    };
    let response = Identifier::from_static("RESPONSE");
    let differ = constrained(
        r#"<qti-not><qti-match><qti-variable identifier="A"/><qti-variable identifier="B"/></qti-match></qti-not>"#,
    );
    for seed in 0..40 {
        let mut session = ItemSession::new(&differ, seed);
        let [
            VariableValue::Single(Single::Integer(a)),
            VariableValue::Single(Single::Integer(b)),
        ] = [variable(&session, "A"), variable(&session, "B")]
        else {
            panic!("A and B are integers")
        };
        assert_ne!(a, b, "seed {seed}");
        assert_eq!(variable(&session, "TOTAL"), integer(a), "seed {seed}");
        session
            .begin(&differ, at(5_000))
            .expect("the attempt begins");
        session
            .submit(&differ, at(6_000))
            .expect("the attempt ends");
        let solution = session.solution(&differ).expect("the session is closed");
        assert_eq!(solution[&response], integer(a + b), "seed {seed}");
    }
    let never = constrained(
        r#"<qti-gt><qti-variable identifier="A"/><qti-base-value base-type="integer">10</qti-base-value></qti-gt>"#,
    );
    let mut session = ItemSession::new(&never, 1);
    assert_eq!(
        [variable(&session, "A"), variable(&session, "B")],
        [integer(3), integer(4)]
    );
    assert_eq!(
        variable(&session, "TOTAL"),
        integer(0),
        "TOTAL starts at 0, not at the A of the last run"
    );
    session
        .begin(&never, at(5_000))
        .expect("the attempt begins");
    session.submit(&never, at(6_000)).expect("the attempt ends");
    let solution = session.solution(&never).expect("the session is closed");
    assert_eq!(
        solution[&response],
        VariableValue::Null,
        "the item declares no correct response, and the last run's sum is dropped"
    );
}

#[test]
fn a_constraint_that_never_holds_leaves_the_default_pattern_compiled() {
    let item = item_from(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="masks" title="Masks" time-dependent="false">
             <qti-outcome-declaration identifier="FOUND" cardinality="single" base-type="boolean"/>
             <qti-template-declaration identifier="MASK" cardinality="single" base-type="string">
               <qti-default-value><qti-value>[a-z]+</qti-value></qti-default-value>
             </qti-template-declaration>
             <qti-template-processing>
               <qti-set-template-value identifier="MASK"><qti-base-value base-type="string">[0-9]+</qti-base-value></qti-set-template-value>
               <qti-template-constraint><qti-base-value base-type="boolean">false</qti-base-value></qti-template-constraint>
             </qti-template-processing>
             <qti-response-processing>
               <qti-set-outcome-value identifier="FOUND"><qti-pattern-match pattern="{MASK}"><qti-base-value base-type="string">mars</qti-base-value></qti-pattern-match></qti-set-outcome-value>
             </qti-response-processing>
           </qti-assessment-item>"#,
    );
    let mut session = ItemSession::new(&item, 1);
    session.begin(&item, at(0)).expect("the attempt begins");
    session.submit(&item, at(1_000)).expect("the attempt ends");
    assert_eq!(
        variable(&session, "FOUND"),
        VariableValue::Single(Single::Boolean(true))
    );
}

/// The test of interpretation INT-054 of the conformance suite.
#[test]
fn setting_a_pattern_takes_the_work_of_compiling_it() {
    let letters = r"\p{L}{1,60}";
    let masks = |mask: &str, count| {
        format!(
            r#"<qti-set-template-value identifier="MASK"><qti-base-value base-type="string">{mask}</qti-base-value></qti-set-template-value>"#
        )
        .repeat(count)
    };
    // Each automaton of `letters` takes about 900,000 bytes, and no
    // automaton is built of a pattern that is none, or of a text no
    // `qti-pattern-match` reads.
    let texts = |count| masks(letters, count).replace("MASK", "TEXT");
    let unclosed = "[abcdefghijklmnopqrstuvwxyz";
    for (mask, count, processing, within) in [
        (letters, 2, masks(letters, 2), true),
        (letters, 10, masks(letters, 10), false),
        (letters, 10, texts(10), true),
        (r"\p{L}{1,200}", 10, masks(r"\p{L}{1,200}", 10), false),
        (unclosed, 10, masks(unclosed, 10), true),
        (unclosed, 10_000, masks(unclosed, 10_000), false),
    ] {
        let item = item_from(&format!(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="masks" title="Masks" time-dependent="false">
                 <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>
                 <qti-outcome-declaration identifier="FOUND" cardinality="single" base-type="boolean"/>
                 <qti-template-declaration identifier="MASK" cardinality="single" base-type="string"/>
                 <qti-template-declaration identifier="TEXT" cardinality="single" base-type="string"/>
                 <qti-template-declaration identifier="A" cardinality="single" base-type="integer">
                   <qti-default-value><qti-value>3</qti-value></qti-default-value>
                 </qti-template-declaration>
                 <qti-template-processing>
                   {processing}
                   <qti-set-template-value identifier="A"><qti-base-value base-type="integer">7</qti-base-value></qti-set-template-value>
                 </qti-template-processing>
                 <qti-response-processing>
                   <qti-set-outcome-value identifier="FOUND"><qti-pattern-match pattern="{{MASK}}"><qti-variable identifier="RESPONSE"/></qti-pattern-match></qti-set-outcome-value>
                 </qti-response-processing>
               </qti-assessment-item>"#
        ));
        let session = ItemSession::new(&item, 1);
        assert_eq!(
            variable(&session, "A"),
            integer(if within { 7 } else { 3 }),
            "{count} of {mask}"
        );
        assert_eq!(
            ItemSession::restore(&item, &session.save()).expect("the session restores"),
            session
        );
    }
}

/// A test of one item whose template variable `A` is declared with the base
/// type `base_type` and the default 3, its reference holding the template
/// defaults `defaults`.
fn defaulted_test(base_type: &str, defaults: &str) -> Result<TestContent, TestContentError> {
    let test = AssessmentTest::read(&format!(
        r#"<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="defaults" title="Defaults">
             <qti-test-part identifier="P1" navigation-mode="nonlinear" submission-mode="individual">
               <qti-assessment-section identifier="S1" title="Sums" visible="true">
                 <qti-assessment-item-ref identifier="I1" href="item.xml">{defaults}</qti-assessment-item-ref>
               </qti-assessment-section>
             </qti-test-part>
           </qti-assessment-test>"#
    ))
    .expect("the test reads");
    let item = AssessmentItem::read(&format!(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="sum" title="Sum" time-dependent="false">
             <qti-template-declaration identifier="A" cardinality="single" base-type="{base_type}">
               <qti-default-value><qti-value>3</qti-value></qti-default-value>
             </qti-template-declaration>
           </qti-assessment-item>"#
    ))
    .expect("the item reads");
    TestContent::new(
        test,
        &BTreeMap::new(),
        BTreeMap::from([(Identifier::from_static("I1"), item)]),
    )
}

/// The value of `A` in the session of the item of a session of `content`.
fn a_in_test(content: &TestContent) -> VariableValue {
    let session = TestSession::new(content, at(0), 5);
    let restored = TestSession::restore(content, &session.save(), Restored::All)
        .expect("the session restores");
    let first = key("I1");
    let a = |session: &TestSession| {
        variable(
            &session
                .item_session(content, &first)
                .expect("the test has I1"),
            "A",
        )
    };
    assert_eq!(
        a(&restored),
        a(&session),
        "a restored session keeps the default"
    );
    a(&session)
}

/// The test of interpretation INT-082 of the conformance suite.
/// qti/item-processing#Template default from the test
#[test]
fn a_template_default_of_the_item_reference_replaces_the_declared_default() {
    let five = defaulted_test(
        "integer",
        r#"<qti-template-default template-identifier="A">
             <qti-base-value base-type="integer">5</qti-base-value>
           </qti-template-default>"#,
    )
    .expect("the runtime runs the test");
    assert_eq!(a_in_test(&five), integer(5));
    let mistyped = defaulted_test(
        "integer",
        r#"<qti-template-default template-identifier="A">
             <qti-base-value base-type="string">five</qti-base-value>
           </qti-template-default>"#,
    )
    .expect("the runtime runs the test");
    assert_eq!(
        a_in_test(&mistyped),
        integer(3),
        "a string is no value of A"
    );
    assert_eq!(
        defaulted_test(
            "integer",
            r#"<qti-template-default template-identifier="B">
                 <qti-base-value base-type="integer">5</qti-base-value>
               </qti-template-default>"#,
        )
        .map(drop),
        Err(TestContentError::TemplateDefault {
            reference: Identifier::from_static("I1"),
            template: Identifier::from_static("B"),
        })
    );
}

/// The test of interpretation INT-119 of the conformance suite.
#[test]
fn a_template_default_of_the_item_reference_is_a_zero_without_its_sign() {
    let zero = defaulted_test(
        "float",
        r#"<qti-template-default template-identifier="A">
             <qti-base-value base-type="float">-0</qti-base-value>
           </qti-template-default>"#,
    )
    .expect("the runtime runs the test");
    let value = a_in_test(&zero);
    assert_eq!(
        value.singles().map(Single::canonical).collect::<Vec<_>>(),
        ["0"]
    );
}
