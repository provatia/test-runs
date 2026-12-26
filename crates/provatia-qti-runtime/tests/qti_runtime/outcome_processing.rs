//! Outcome processing: the expressions over a test's items, lookup tables,
//! the end of a run, when outcome processing may wait, and an external score
//! after the test has ended.

use std::collections::BTreeMap;

use proptest::prelude::*;
use provatia_qti::content::{FlowStatic, TestRubricBlock};
use provatia_qti::{
    AssessmentItem, AssessmentSection, AssessmentTest, Identifier, OutcomeRule, Single,
    VariableValue,
};
use provatia_qti_runtime::{
    ExternalScore, ItemInput, ItemInputError, ItemKey, ItemState, ItemSupportError, Move, Restored,
    TestContent, TestContentError, TestInputError, TestSession, TestSupportError,
};
use serde_json::json;

use crate::support::{
    adaptive_section, at, choice, constant, held, individual, item_ref, key, plan, points, rule,
    section, test_part, test_with,
};

/// A test of three items: in section `S1`, `I1` and `I2`, the choice items
/// of `submission/individual`; in section `S2`, `I3`, which has no
/// response, a float `SCORE` of 2, and an integer `POINTS` of 3 with a normal
/// maximum of 5, which `I1` and `I2` do not declare. The test declares
/// `outcomes`, its part's pre-conditions are `conditions`, and its outcome
/// processing is `rules`.
fn content(outcomes: &str, conditions: &str, rules: &str) -> Result<TestContent, TestContentError> {
    content_of(test(outcomes, conditions, rules))
}

/// The test of [`content`], which declares `outcomes`, whose part's
/// pre-conditions are `conditions`, and whose outcome processing is
/// `rules`.
fn test(outcomes: &str, conditions: &str, rules: &str) -> AssessmentTest {
    AssessmentTest::read(&format!(
        r#"<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="t" title="Outcomes">
             {outcomes}
             <qti-test-part identifier="P1" navigation-mode="nonlinear" submission-mode="individual">
               {conditions}
               <qti-assessment-section identifier="S1" title="Choices" visible="true">
                 <qti-assessment-item-ref identifier="I1" href="item-1.xml"/>
                 <qti-assessment-item-ref identifier="I2" href="item-2.xml"/>
               </qti-assessment-section>
               <qti-assessment-section identifier="S2" title="Fixed" visible="true">
                 <qti-assessment-item-ref identifier="I3" href="item-3.xml"/>
               </qti-assessment-section>
             </qti-test-part>
             <qti-outcome-processing>{rules}</qti-outcome-processing>
           </qti-assessment-test>"#
    ))
    .expect("the test reads")
}

/// The content of `test`, a test of [`content`], with its items.
fn content_of(test: AssessmentTest) -> Result<TestContent, TestContentError> {
    let fixture = individual();
    let [i1, i2, i3] = ["I1", "I2", "I3"].map(Identifier::from_static);
    let choice_item = |reference: &Identifier| {
        fixture
            .item(reference)
            .expect("submission/individual has the reference")
            .item()
            .clone()
    };
    let fixed = AssessmentItem::read(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="fixed" title="Fixed" time-dependent="true">
             <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float">
               <qti-default-value><qti-value>2</qti-value></qti-default-value>
             </qti-outcome-declaration>
             <qti-outcome-declaration identifier="POINTS" cardinality="single" base-type="integer" normal-maximum="5">
               <qti-default-value><qti-value>3</qti-value></qti-default-value>
             </qti-outcome-declaration>
           </qti-assessment-item>"#,
    )
    .expect("the item reads");
    let items = BTreeMap::from([
        (i1.clone(), choice_item(&i1)),
        (i2.clone(), choice_item(&i2)),
        (i3, fixed),
    ]);
    TestContent::new(test, &BTreeMap::new(), items)
}

/// The values of the test's outcomes once the candidate has answered `I1`
/// correctly and `I2` incorrectly, submitting each, and left `I3`
/// unattempted.
fn outcomes(outcomes: &str, rules: &str) -> BTreeMap<Identifier, VariableValue> {
    let content = content(outcomes, "", rules).expect("the runtime runs the test");
    let mut session = TestSession::new(&content, at(0), 3);
    session.begin(&content, at(0)).expect("I1 begins");
    session
        .respond(&content, at(1_000), &key("I1"), choice("B"))
        .expect("I1 takes a response");
    session
        .submit(&content, at(2_000), &key("I1"))
        .expect("I1 is submitted");
    session
        .navigate(&content, at(3_000), Move::To(key("I2")))
        .expect("I2 is available");
    session.begin(&content, at(3_000)).expect("I2 begins");
    session
        .respond(&content, at(4_000), &key("I2"), choice("A"))
        .expect("I2 takes a response");
    session
        .submit(&content, at(5_000), &key("I2"))
        .expect("I2 is submitted");
    session
        .outcomes()
        .map(|(identifier, value)| (identifier.clone(), value.clone()))
        .collect()
}

/// `I3` is time-dependent, and `I1` is not.
#[test]
fn outcome_processing_reads_the_duration_of_a_time_dependent_item_alone() {
    let declared = r#"<qti-outcome-declaration identifier="SPENT" cardinality="single" base-type="duration"/>"#;
    let spent_on = |item: &str| {
        let duration = format!(r#"<qti-variable identifier="{item}.duration"/>"#);
        content(declared, "", &set("SPENT", &duration))
    };
    assert!(matches!(
        spent_on("I1"),
        Err(TestContentError::Unsupported(
            TestSupportError::OutcomeProcessing(ItemSupportError::Duration)
        ))
    ));
    let content = spent_on("I3").expect("the runtime runs the test");
    let mut session = TestSession::new(&content, at(0), 3);
    session
        .navigate(&content, at(1_000), Move::To(key("I3")))
        .expect("I3 is available");
    session.begin(&content, at(1_000)).expect("I3 begins");
    session.end_test(&content, at(3_000)).expect("it ends");
    assert_eq!(
        session.outcome(&Identifier::from_static("SPENT")),
        Some(&VariableValue::Single(Single::Duration(2.0)))
    );
}

/// Whether the outcome processing of the test of [`content`] whose outcome
/// processing sets an integer `SCORE` to `expression` may wait.
fn waits(expression: &str) -> bool {
    content(&integers(&["SCORE"]), "", &set("SCORE", expression))
        .expect("the runtime runs the test")
        .outcomes_wait()
}

/// An integer outcome declaration of each of `identifiers`.
fn integers(identifiers: &[&str]) -> String {
    identifiers
        .iter()
        .map(|identifier| {
            [
                r#"<qti-outcome-declaration identifier=""#,
                identifier,
                r#"" cardinality="single" base-type="integer"/>"#,
            ]
            .concat()
        })
        .collect()
}

/// A rule that sets `identifier` to `expression`.
fn set(identifier: &str, expression: &str) -> String {
    format!(
        r#"<qti-set-outcome-value identifier="{identifier}">{expression}</qti-set-outcome-value>"#
    )
}

fn value(
    outcomes: &BTreeMap<Identifier, VariableValue>,
    identifier: &'static str,
) -> VariableValue {
    outcomes
        .get(&Identifier::from_static(identifier))
        .cloned()
        .expect("the test declares the outcome")
}

fn integer(value: i64) -> VariableValue {
    VariableValue::Single(Single::Integer(value))
}

fn float(value: f64) -> VariableValue {
    VariableValue::Single(Single::Float(value))
}

#[test]
fn test_variables_keep_integers_and_filter_by_base_type() {
    let rules = [
        set(
            "POINTS",
            r#"<qti-sum><qti-test-variables variable-identifier="POINTS"/></qti-sum>"#,
        ),
        set(
            "NONE",
            r#"<qti-sum><qti-test-variables variable-identifier="SCORE" base-type="integer"/></qti-sum>"#,
        ),
    ]
    .concat();
    let outcomes = outcomes(&integers(&["POINTS", "NONE"]), &rules);
    assert_eq!(
        value(&outcomes, "POINTS"),
        integer(3),
        "the integers stay integers"
    );
    assert_eq!(value(&outcomes, "NONE"), VariableValue::Null);
}

/// The test of interpretations INT-019 and INT-109 of the conformance suite.
#[test]
fn a_run_starts_from_the_defaults_looks_up_a_table_and_sets_no_value_of_another_type() {
    let declarations = r#"
        <qti-outcome-declaration identifier="BAND" cardinality="single" base-type="identifier">
          <qti-match-table>
            <qti-match-table-entry source-value="2" target-value="integer"/>
          </qti-match-table>
        </qti-outcome-declaration>
        <qti-outcome-declaration identifier="RUNS" cardinality="single" base-type="integer">
          <qti-default-value><qti-value>0</qti-value></qti-default-value>
        </qti-outcome-declaration>
        <qti-outcome-declaration identifier="WRONG" cardinality="single" base-type="integer"/>"#;
    let rules = format!(
        r#"<qti-lookup-outcome-value identifier="BAND"><qti-number-presented/></qti-lookup-outcome-value>{}{}"#,
        set(
            "RUNS",
            r#"<qti-sum><qti-variable identifier="RUNS"/><qti-base-value base-type="integer">1</qti-base-value></qti-sum>"#
        ),
        set("WRONG", r#"<qti-variable identifier="I3.SCORE"/>"#),
    );
    let outcomes = outcomes(declarations, &rules);
    assert_eq!(
        value(&outcomes, "BAND"),
        VariableValue::Single(Single::Identifier(Identifier::from_static("integer"))),
        "the entry of 2 items presented, whose target names a base type (interpretation INT-019)"
    );
    assert_eq!(
        value(&outcomes, "RUNS"),
        integer(1),
        "each run starts from the defaults, after two submissions as after one"
    );
    assert_eq!(
        value(&outcomes, "WRONG"),
        VariableValue::Null,
        "a float does not set an integer"
    );
}

/// Reading a test cannot tell what its items declare, so building its
/// content does.
#[test]
fn a_rule_names_only_variables_the_items_declare() {
    let built = |expression: &str| {
        content(&integers(&["N", "FIGURES"]), "", &set("N", expression)).map(drop)
    };
    assert_eq!(built(r#"<qti-variable identifier="I3.POINTS"/>"#), Ok(()));
    assert!(matches!(
        built(r#"<qti-variable identifier="I1.POINTS"/>"#),
        Err(TestContentError::Unsupported(_))
    ));
    let drawn = r#"<qti-random-integer min="1" max="FIGURES"/>"#;
    assert_eq!(built(drawn), Ok(()), "an outcome gives a parameter");
}

/// The rules after a condition set the rest of the scores, and
/// `qti-exit-test` ends them all from inside one.
#[test]
fn the_rules_after_a_condition_run_unless_a_rule_inside_it_exits() {
    let one = r#"<qti-base-value base-type="integer">1</qti-base-value>"#;
    let conditioned = |held: &str| {
        let rules = [
            set("BEFORE", one),
            format!(
                r#"<qti-outcome-condition><qti-outcome-if><qti-base-value base-type="boolean">true</qti-base-value>{held}</qti-outcome-if></qti-outcome-condition>"#
            ),
            set("AFTER", one),
        ];
        let outcomes = outcomes(&integers(&["BEFORE", "INSIDE", "AFTER"]), &rules.concat());
        ["BEFORE", "INSIDE", "AFTER"].map(|identifier| value(&outcomes, identifier))
    };
    let (set_to_one, unset) = (integer(1), integer(0));
    assert_eq!(
        conditioned(&set("INSIDE", one)),
        [set_to_one.clone(), set_to_one.clone(), set_to_one.clone()]
    );
    assert_eq!(
        conditioned("<qti-exit-test/>"),
        [set_to_one, unset.clone(), unset]
    );
}

#[test]
fn an_item_attempted_without_a_response_is_presented_and_not_responded_to() {
    let identifiers = ["PRESENTED", "RESPONDED", "INCORRECT"];
    let rules = [
        set("PRESENTED", "<qti-number-presented/>"),
        set("RESPONDED", "<qti-number-responded/>"),
        set("INCORRECT", "<qti-number-incorrect/>"),
    ];
    let content =
        content(&integers(&identifiers), "", &rules.concat()).expect("the runtime runs the test");
    let mut session = TestSession::new(&content, at(0), 3);
    session.begin(&content, at(0)).expect("I1 begins");
    session
        .submit(&content, at(1_000), &key("I1"))
        .expect("I1 may be skipped");
    let counted = identifiers.map(|identifier| {
        session
            .outcome(&Identifier::from_static(identifier))
            .cloned()
    });
    assert_eq!(counted, [1, 0, 1].map(|count| Some(integer(count))));
}

#[test]
fn an_item_of_an_included_and_an_excluded_category_is_left_out() {
    let counted = r#"<qti-number-selected include-category="maths" exclude-category="trial"/>"#;
    let document = test(&integers(&["COUNTED"]), "", &set("COUNTED", counted))
        .to_xml()
        .replace(r#""item-1.xml""#, r#""item-1.xml" category="maths""#)
        .replace(r#""item-2.xml""#, r#""item-2.xml" category="maths trial""#);
    let test = AssessmentTest::read(&document).expect("the test reads");
    let content = content_of(test).expect("the runtime runs the test");
    let mut session = TestSession::new(&content, at(0), 3);
    session.end_test(&content, at(0)).expect("the test ends");
    let counted = session.outcome(&Identifier::from_static("COUNTED"));
    assert_eq!(counted, Some(&integer(1)));
}

/// An item that scores 2 where it is given no response, and declares no
/// correct response: never reached, its 2 points are in the total, and
/// answered, it is not counted as wrong.
#[test]
fn an_item_never_reached_is_scored_and_one_without_a_correct_response_never_wrong() {
    let item = AssessmentItem::read(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="blank" title="Blank" time-dependent="false">
             <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"/>
             <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
             <qti-item-body>
               <qti-choice-interaction response-identifier="RESPONSE"><qti-simple-choice identifier="A">A</qti-simple-choice></qti-choice-interaction>
             </qti-item-body>
             <qti-response-processing><qti-response-condition><qti-response-if>
               <qti-is-null><qti-variable identifier="RESPONSE"/></qti-is-null>
               <qti-set-outcome-value identifier="SCORE"><qti-base-value base-type="float">2</qti-base-value></qti-set-outcome-value>
             </qti-response-if></qti-response-condition></qti-response-processing>
           </qti-assessment-item>"#,
    )
    .expect("the item reads");
    let parts = ["1", "2"].map(|number| {
        let held = section(&format!("S{number}"), &item_ref(&format!("I{number}"), ""));
        test_part(&format!("P{number}"), ["linear", "individual"], &held)
    });
    let test = AssessmentTest::read(&format!(
        r#"<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="t" title="Blanks">
             <qti-outcome-declaration identifier="TOTAL" cardinality="single" base-type="float"/>{}{}
             <qti-outcome-processing>{}{}</qti-outcome-processing>
           </qti-assessment-test>"#,
        integers(&["WRONG"]),
        parts.concat(),
        set("TOTAL", r#"<qti-sum><qti-test-variables variable-identifier="SCORE"/></qti-sum>"#),
        set("WRONG", "<qti-number-incorrect/>"),
    ))
    .expect("the test reads");
    let items = ["I1", "I2"].map(|name| (Identifier::from_static(name), item.clone()));
    let content =
        TestContent::new(test, &BTreeMap::new(), items.into()).expect("the runtime runs the test");
    let mut session = TestSession::new(&content, at(0), 1);
    session.begin(&content, at(0)).expect("I1 begins");
    session
        .respond(&content, at(0), &key("I1"), choice("A"))
        .expect("I1 takes a response");
    session.end_test(&content, at(0)).expect("the test ends");
    let outcome = |name| session.outcome(&Identifier::from_static(name)).cloned();
    assert_eq!(outcome("TOTAL"), Some(float(2.0)));
    assert_eq!(outcome("WRONG"), Some(integer(0)));
}

/// `I3` gives its integer `POINTS` under the name of the floats the other
/// items score.
#[test]
fn integers_among_floats_are_summed_as_floats() {
    let declarations = r#"<qti-outcome-declaration identifier="SUM" cardinality="single" base-type="float"/>
        <qti-outcome-declaration identifier="ALL" cardinality="multiple" base-type="float"/>"#;
    let scores = r#"<qti-test-variables variable-identifier="SCORE"/>"#;
    let mut test = test(
        declarations,
        "",
        &(set("SUM", &format!("<qti-sum>{scores}</qti-sum>")) + &set("ALL", scores)),
    );
    let mapped = AssessmentTest::read(
        r#"<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="t" title="Mapped">
             <qti-test-part identifier="P1" navigation-mode="nonlinear" submission-mode="individual">
               <qti-assessment-section identifier="S2" title="Fixed" visible="true">
                 <qti-assessment-item-ref identifier="I3" href="item-3.xml">
                   <qti-variable-mapping source-identifier="POINTS" target-identifier="SCORE"/>
                 </qti-assessment-item-ref>
               </qti-assessment-section>
             </qti-test-part>
           </qti-assessment-test>"#,
    )
    .expect("the test reads");
    test.test_parts[0].sections[1] = mapped.test_parts[0].sections[0].clone();
    let content = content_of(test).expect("the runtime runs the test");
    let mut session = TestSession::new(&content, at(0), 3);
    session.end_test(&content, at(0)).expect("the test ends");
    let outcome = |identifier| session.outcome(&Identifier::from_static(identifier));
    assert_eq!(outcome("SUM"), Some(&float(3.0)));
    assert_eq!(
        outcome("ALL"),
        Some(&VariableValue::Multiple(
            [0.0, 0.0, 3.0].map(Single::Float).to_vec()
        ))
    );
}

#[test]
fn qti_default_reads_the_default_of_each_outcome_and_context_variable_of_the_test() {
    let string = |element: &str, identifier: &str, default: &str| {
        format!(
            r#"<{element} identifier="{identifier}" cardinality="single" base-type="string"><qti-default-value><qti-value>{default}</qti-value></qti-default-value></{element}>"#
        )
    };
    let declared = [
        string("qti-context-declaration", "REGION", "EU"),
        string("qti-context-declaration", "COHORT", "B2"),
        string("qti-outcome-declaration", "GRADE", "none"),
        string("qti-outcome-declaration", "FOUND", ""),
    ];
    for (of, default) in [("COHORT", "B2"), ("REGION", "EU"), ("GRADE", "none")] {
        let rule = set("FOUND", &format!(r#"<qti-default identifier="{of}"/>"#));
        let content = content(&declared.concat(), "", &rule).expect("the runtime runs the test");
        let mut session = TestSession::new(&content, at(0), 3);
        session.end_test(&content, at(0)).expect("the test ends");
        assert_eq!(
            session.outcome(&Identifier::from_static("FOUND")),
            Some(&VariableValue::Single(Single::String(default.to_owned()))),
            "{of}"
        );
    }
}

/// qti/test-processing#Number drawn before a score
/// qti/test-processing#Number drawn before a pre-condition that draws
#[test]
fn each_run_of_outcome_processing_draws_the_same_numbers() {
    let draw = r#"<qti-random-integer min="1" max="1000000"/>"#;
    let drawing = format!("<qti-gte>{draw}{}</qti-gte>", constant("integer", "0"));
    let drawing = rule("qti-pre-condition", "", &drawing);
    let declared = integers(&["N"]) + EXTERNALLY_SCORED;
    let document = test(&declared, "", &set("N", draw))
        .to_xml()
        .replace("nonlinear", "linear")
        .replace(
            r#"<qti-assessment-item-ref identifier="I2" href="item-2.xml"/>"#,
            &item_ref("I2", &drawing),
        );
    let test = AssessmentTest::read(&document).expect("the test reads");
    let content = content_of(test).expect("the runtime runs the test");
    let drawn = |session: &TestSession| session.outcome(&Identifier::from_static("N")).cloned();
    let random = |session: &TestSession| session.save_test()["state"]["random"].clone();
    let mut session = TestSession::new(&content, at(0), 3);
    let (created, i1) = (random(&session), key("I1"));
    session.begin(&content, at(0)).expect("I1 begins");
    session
        .submit(&content, at(0), &i1)
        .expect("I1 may be skipped");
    let first = drawn(&session);
    assert_ne!(first, Some(VariableValue::Null));
    assert_eq!(random(&session), created, "conditions draw undisturbed");
    session
        .navigate(&content, at(0), Move::Next)
        .expect("I2 follows");
    assert_ne!(random(&session), created, "the pre-condition draws");
    session.begin(&content, at(0)).expect("I2 begins");
    session
        .submit(&content, at(0), &key("I2"))
        .expect("I2 may be skipped");
    assert_eq!(drawn(&session), first, "after the pre-condition");
    session.end_test(&content, at(0)).expect("the test ends");
    let mut session = TestSession::restore(&content, &session.save(), Restored::All)
        .expect("the session restores");
    session
        .score_externally(
            &content,
            at(0),
            [of_test(&Identifier::from_static("PU_STD"), float(1.0))],
        )
        .expect("the outcome is externally scored");
    assert_eq!(drawn(&session), first, "after the score");
    let version = content.item(&i1.reference).expect("the test has I1");
    session
        .reevaluate(&content, at(0), &i1, version)
        .expect("the version that scored I1");
    assert_eq!(drawn(&session), first, "after the re-evaluation");
}

#[test]
fn the_item_operators_run_in_outcome_processing_only() {
    // A pre-condition holding the item subset of outcome processing, as
    // code may build one that reading rejects.
    let pre_condition =
        "<qti-pre-condition><qti-is-null><qti-null/></qti-is-null></qti-pre-condition>";
    let mut moved = test(
        &integers(&["N"]),
        pre_condition,
        &set("N", "<qti-number-correct/>"),
    );
    let Some(OutcomeRule::SetOutcomeValue(counted)) = moved
        .outcome_processing
        .as_ref()
        .and_then(|processing| processing.rules.first())
    else {
        panic!("outcome processing sets N")
    };
    moved.test_parts[0].controls.pre_conditions[0].expression = counted.expression.clone();
    assert!(matches!(
        content_of(moved),
        Err(TestContentError::Unsupported(_))
    ));
}

#[test]
fn an_external_score_is_refused_for_an_item_not_closed_or_not_in_the_test() {
    let content = crate::support::test("outcomes-after-end/external-score");
    let mut session = TestSession::new(&content, at(0), 1);
    let [i2, i9] = ["I2", "I9"].map(key);
    session.begin(&content, at(0)).expect("I1 begins");
    let two = |key: &ItemKey| ExternalScore {
        key: Some(key.clone()),
        outcome: Identifier::from_static("SCORE"),
        value: VariableValue::Single(Single::Float(2.0)),
    };
    assert_eq!(
        session.score_externally(&content, at(1_000), [two(&i2)]),
        Err(TestInputError::Item(ItemInputError::WrongState {
            input: ItemInput::ExternalScore,
            state: ItemState::Initial,
        })),
        "I2 is not closed"
    );
    session
        .end_test(&content, at(2_000))
        .expect("the candidate ends the test");
    let ended = session.clone();
    assert_eq!(
        session.score_externally(&content, at(3_000), [two(&i2), two(&i9)]),
        Err(TestInputError::UnknownItem(i9))
    );
    assert_eq!(session, ended, "the score of I2 is not taken either");
}

/// Outcome processing waits only where no run before the last can change
/// what the last gives: it draws nothing, and stays within its work, which
/// a repetition, a pattern, a search, or a container or text of any length
/// may pass.
#[test]
fn outcome_processing_that_draws_or_may_spend_its_work_does_not_wait() {
    let sum = r#"<qti-sum><qti-test-variables variable-identifier="SCORE"/></qti-sum>"#;
    let one = r#"<qti-base-value base-type="integer">1</qti-base-value>"#;
    assert!(waits(sum));
    assert!(waits(
        r#"<qti-round><qti-sum><qti-test-variables variable-identifier="SCORE" base-type="float"/></qti-sum></qti-round>"#
    ));
    assert!(waits("<qti-number-correct/>"));
    assert!(waits(r#"<qti-variable identifier="I3.POINTS"/>"#));
    let numbered = |variable: &str| {
        format!(r#"<qti-index n="{variable}"><qti-ordered>{one}</qti-ordered></qti-index>"#)
    };
    assert!(waits(&numbered("I3.POINTS")));
    assert!(waits(
        r#"<qti-container-size><qti-multiple><qti-variable identifier="I1.completionStatus"/></qti-multiple></qti-container-size>"#
    ));
    for expression in [
        r#"<qti-random-integer min="1" max="6"/>"#.to_owned(),
        format!("<qti-sum>{one}<qti-random><qti-multiple>{one}{one}</qti-multiple></qti-random></qti-sum>"),
        format!(r#"<qti-sum><qti-repeat number-repeats="3">{one}</qti-repeat></qti-sum>"#),
        numbered("I1.RESPONSE"),
        r#"<qti-container-size><qti-multiple><qti-variable identifier="I1.RESPONSE"/></qti-multiple></qti-container-size>"#.to_owned(),
        r#"<qti-container-size><qti-test-variables variable-identifier="RESPONSE" base-type="identifier"/></qti-container-size>"#.to_owned(),
        format!("<qti-container-size><qti-ordered><qti-contains><qti-ordered>{one}</qti-ordered><qti-ordered>{one}</qti-ordered></qti-contains></qti-ordered></qti-container-size>"),
        r#"<qti-container-size><qti-ordered><qti-pattern-match pattern="a+"><qti-base-value base-type="string">a</qti-base-value></qti-pattern-match></qti-ordered></qti-container-size>"#.to_owned(),
    ] {
        assert!(!waits(&expression), "{expression}");
    }
    let container = content(
        r#"<qti-outcome-declaration identifier="SCORES" cardinality="multiple" base-type="integer"/><qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="integer"/>"#,
        "",
        &set("SCORE", r#"<qti-container-size><qti-variable identifier="SCORES"/></qti-container-size>"#),
    )
    .expect("the runtime runs the test");
    assert!(!container.outcomes_wait());
    let context = |cardinality: &str| {
        let declared = format!(
            r#"<qti-context-declaration identifier="REGION" cardinality="{cardinality}" base-type="string"/><qti-context-declaration identifier="OTHER" cardinality="single" base-type="string"/>{}"#,
            integers(&["SCORE"])
        );
        let size = set(
            "SCORE",
            r#"<qti-container-size><qti-variable identifier="REGION"/></qti-container-size>"#,
        );
        content(&declared, "", &size)
            .expect("the runtime runs the test")
            .outcomes_wait()
    };
    assert!(!context("multiple"), "its values have no bound");
    let mapped = test_with("outcome-processing/total-score", |test| {
        test.replace(
            "</qti-outcome-processing>",
            r#"<qti-set-outcome-value identifier="SCORE"><qti-map-response identifier="I3.RESPONSE"/></qti-set-outcome-value></qti-outcome-processing>"#,
        )
    });
    assert!(!mapped.outcomes_wait(), "the values mapped have no bound");
    // Each of 1,300 sums of 1,300 constants evaluates 1,301 expressions.
    let wide = format!("<qti-sum>{}</qti-sum>", one.repeat(1_300));
    assert!(waits(&wide));
    assert!(!waits(&format!("<qti-sum>{}</qti-sum>", wide.repeat(3))));
    // Each of 1,000 constants takes the work of its 800 bytes besides.
    let long = format!(
        r#"<qti-base-value base-type="string">{}</qti-base-value>"#,
        "a".repeat(800)
    );
    assert!(!waits(&format!(
        "<qti-container-size><qti-multiple>{}</qti-multiple></qti-container-size>",
        long.repeat(1_000)
    )));
}

/// The test of interpretation INT-093 of the conformance suite.
#[test]
fn an_item_variable_is_named_through_the_longest_reference_that_begins_it() {
    let content = test_with("outcome-processing/total-score", |test| {
        let test = test
            .replacen(r#"identifier="I1""#, r#"identifier="A""#, 1)
            .replacen(r#"identifier="I2""#, r#"identifier="A.B""#, 1);
        let rules = test.find("<qti-outcome-processing>").expect("it has rules");
        format!(
            r#"{}<qti-outcome-processing><qti-set-outcome-value identifier="SCORE"><qti-variable identifier="A.B.SCORE"/></qti-set-outcome-value></qti-outcome-processing></qti-assessment-test>"#,
            &test[..rules]
        )
    });
    assert!(content.item(&Identifier::from_static("A.B")).is_some());
}

/// Test feedback with access `during`, a rubric block that prints one or
/// holds feedback that one shows, a pre-condition, a branch rule, a template
/// default, and a CAT engine read the outcomes before the test ends.
#[test]
fn outcome_processing_whose_outcomes_are_read_before_the_end_does_not_wait() {
    let feedback = |access: &str| {
        test_with("test-feedback/during", |test| {
            test.replace(r#"access="during""#, &format!(r#"access="{access}""#))
        })
        .outcomes_wait()
    };
    assert!(feedback("atEnd"));
    assert!(!feedback("during"));
    let conditioned = content(
        &integers(&["SCORE"]),
        r#"<qti-pre-condition><qti-base-value base-type="boolean">true</qti-base-value></qti-pre-condition>"#,
        &set("SCORE", "<qti-number-correct/>"),
    )
    .expect("the runtime runs the test");
    assert!(!conditioned.outcomes_wait());
    let branch = rule(
        "qti-branch-rule",
        r#"target="I3""#,
        &constant("boolean", "true"),
    );
    let default = rule(
        "qti-template-default",
        r#"template-identifier="POINTS""#,
        &constant("integer", "5"),
    );
    let adaptive = adaptive_section("A", "", &item_ref("Q", ""));
    for (read_by, first, second, last, waits) in [
        ("nothing", "", "", "", true),
        ("a branch rule", branch.as_str(), "", "", false),
        ("a template default", "", default.as_str(), "", false),
        ("the engine of a section", "", "", adaptive.as_str(), false),
    ] {
        let items = item_ref("I1", first) + &item_ref("I2", second) + &item_ref("I3", "");
        let held = section("S", &items) + last;
        let content = points(&[test_part("P1", ["linear", "individual"], &held)]);
        assert_eq!(content.outcomes_wait(), waits, "read by {read_by}");
    }
    let printing = r#"<qti-rubric-block view="candidate"><qti-content-body>Points: </qti-content-body><qti-printed-variable identifier="TOTAL"/></qti-rubric-block>"#;
    for [of_test, of_part, of_section] in
        [[printing, "", ""], ["", printing, ""], ["", "", printing]]
    {
        let held = section("S", &(of_section.to_owned() + &item_ref("I1", "")));
        let part = test_part(
            "P1",
            ["linear", "individual"],
            &(of_part.to_owned() + &held),
        );
        let content = points(&[of_test.to_owned(), part]);
        assert!(
            !content.outcomes_wait(),
            "{of_test}, {of_part}, {of_section}"
        );
    }
    let verdict = r#"outcome-identifier="GRADE" identifier="passed" show-hide="show""#;
    for (held, waits) in [
        ("Points: ".to_owned(), true),
        (
            r#"<p><qti-printed-variable identifier="GRADE"/></p>"#.to_owned(),
            false,
        ),
        (
            format!("<p><qti-feedback-inline {verdict}>Passed</qti-feedback-inline></p>"),
            false,
        ),
        (
            format!(
                "<div><qti-feedback-block {verdict}><qti-content-body>Passed</qti-content-body></qti-feedback-block></div>"
            ),
            false,
        ),
    ] {
        let block = format!(
            r#"<qti-rubric-block view="candidate"><qti-content-body>{held}</qti-content-body></qti-rubric-block>"#
        );
        let content = content(
            GRADE,
            &block,
            &set("GRADE", &constant("identifier", "passed")),
        )
        .expect("the runtime runs the test");
        assert_eq!(content.outcomes_wait(), waits, "{held}");
    }
}

/// The declaration of the outcome `GRADE`.
const GRADE: &str =
    r#"<qti-outcome-declaration identifier="GRADE" cardinality="single" base-type="identifier"/>"#;

/// The work of a run is bounded by the items a session presents, which a
/// selection with replacement repeats.
#[test]
fn outcome_processing_over_a_selection_with_replacement_waits_while_its_work_is_bounded() {
    let selecting = |count: &str| {
        test_with("outcome-processing/total-score", |test| {
            test.replacen(
                "<qti-assessment-item-ref ",
                &format!(
                    r#"<qti-selection select="{count}" with-replacement="true"/><qti-assessment-item-ref "#
                ),
                1,
            )
        })
        .outcomes_wait()
    };
    assert!(selecting("300"));
    assert!(!selecting("5000000"));
}

/// qti/test-processing#Last instance of two
/// qti/test-processing#Instance never presented
#[test]
fn a_variable_of_an_item_selected_twice_is_that_of_the_last_submitted_together() {
    for (mode, select, unnumbered) in [
        ("simultaneous", 2, float(1.0)),
        ("simultaneous", 3, float(1.0)),
        ("individual", 2, VariableValue::Null),
    ] {
        let content = test_with("outcome-processing/total-score", |test| {
            let start = test.find("<qti-test-part").expect("it has a part");
            let declared = ["LAST", "FIRST", "SECOND"].map(|identifier| {
                format!(
                    r#"<qti-outcome-declaration identifier="{identifier}" cardinality="single" base-type="float"/>"#
                )
            });
            let rules = [
                ("LAST", "I1.SCORE"),
                ("FIRST", "I1.1.SCORE"),
                ("SECOND", "I1.2.SCORE"),
            ]
            .map(|(outcome, variable)| {
                set(
                    outcome,
                    &format!(r#"<qti-variable identifier="{variable}"/>"#),
                )
            });
            format!(
                r#"{}{}<qti-test-part identifier="P1" navigation-mode="nonlinear" submission-mode="{mode}">
                     <qti-assessment-section identifier="S1" title="S1" visible="true">
                       <qti-selection select="{select}" with-replacement="true"/>
                       <qti-assessment-item-ref identifier="I1" href="item.xml"/>
                     </qti-assessment-section>
                   </qti-test-part>
                   <qti-outcome-processing>{}</qti-outcome-processing></qti-assessment-test>"#,
                &test[..start],
                declared.concat(),
                rules.concat()
            )
        });
        let mut session = TestSession::new(&content, at(0), 1);
        session
            .begin(&content, at(0))
            .expect("the first item begins");
        let second = key("I1[2]");
        session
            .navigate(&content, at(1), Move::To(second.clone()))
            .expect("a nonlinear part");
        session.begin(&content, at(1)).expect("the item begins");
        session
            .respond(&content, at(2), &second, choice("B"))
            .expect("the second is answered");
        session.end_test(&content, at(3)).expect("the test ends");
        let outcome = |identifier| session.outcome(&Identifier::from_static(identifier));
        assert_eq!(outcome("LAST"), Some(&unnumbered), "{mode} {select}");
        assert_eq!(outcome("FIRST"), Some(&float(0.0)), "{mode} {select}");
        assert_eq!(outcome("SECOND"), Some(&float(1.0)), "{mode} {select}");
    }
}

/// The declarations of two test outcomes scored outside the test,
/// `PU_STD` and `PK_STD`, and of `TOTAL`, which outcome processing sets to
/// their sum.
const EXTERNALLY_SCORED: &str = r#"<qti-outcome-declaration identifier="PU_STD" cardinality="single" base-type="float" external-scored="externalMachine"/>
    <qti-outcome-declaration identifier="PK_STD" cardinality="single" base-type="float" external-scored="externalMachine"/>
    <qti-outcome-declaration identifier="TOTAL" cardinality="single" base-type="float"/>"#;

/// An ended session of a test of [`EXTERNALLY_SCORED`] outcomes, whose
/// outcome processing is `rules`.
fn ended_with_external_scores(rules: &str) -> (TestContent, TestSession) {
    let content = content(EXTERNALLY_SCORED, "", rules).expect("the test is supported");
    let mut session = TestSession::new(&content, at(0), 1);
    session
        .end_test(&content, at(1_000))
        .expect("the candidate ends the test");
    (content, session)
}

/// The score `value` of the test's outcome `outcome`.
fn of_test(outcome: &Identifier, value: VariableValue) -> ExternalScore {
    ExternalScore {
        key: None,
        outcome: outcome.clone(),
        value,
    }
}

/// The test of interpretation INT-096 of the conformance suite.
///
/// qti/test-processing#Rules read the external score
#[test]
fn rules_read_the_external_scores_of_test_outcomes() {
    let sum = r#"<qti-sum><qti-variable identifier="PU_STD"/><qti-variable identifier="PK_STD"/></qti-sum>"#;
    let (content, mut session) = ended_with_external_scores(&set("TOTAL", sum));
    let [pu, pk] = ["PU_STD", "PK_STD"].map(Identifier::from_static);
    assert_eq!(session.awaiting_external_test_scores(&content), [&pu, &pk]);
    assert_eq!(unsettled(&session, &content), ["PU_STD", "PK_STD", "TOTAL"]);
    let scores = [of_test(&pu, float(541.29)), of_test(&pk, float(612.40))];
    session
        .score_externally(&content, at(2_000), scores)
        .expect("the outcomes are externally scored");
    let outcomes: BTreeMap<Identifier, VariableValue> = session
        .outcomes()
        .map(|(identifier, value)| (identifier.clone(), value.clone()))
        .collect();
    assert_eq!(value(&outcomes, "TOTAL"), float(541.29 + 612.40));
    assert_eq!(value(&outcomes, "PU_STD"), float(541.29));
    assert_eq!(
        session.awaiting_external_test_scores(&content),
        Vec::<&Identifier>::new()
    );
    let restored = TestSession::restore(&content, &session.save(), Restored::All)
        .expect("the session restores");
    assert_eq!(
        restored.awaiting_external_test_scores(&content),
        Vec::<&Identifier>::new()
    );
}

/// qti/test-processing#Before the external score
#[test]
fn a_test_outcome_before_its_external_score_holds_its_default() {
    let (_, session) = ended_with_external_scores("");
    let pu = session
        .outcomes()
        .find(|(identifier, _)| identifier.as_str() == "PU_STD")
        .map(|(_, value)| value.clone());
    assert_eq!(pu, Some(float(0.0)));
}

/// The test of interpretation INT-096 of the conformance suite.
///
/// qti/test-processing#Rule that sets an externally scored outcome
#[test]
fn a_rule_leaves_an_externally_scored_test_outcome_as_scored() {
    let ten = r#"<qti-base-value base-type="float">10</qti-base-value>"#;
    let rules = format!(
        "{}{}",
        set("PU_STD", ten),
        set("TOTAL", r#"<qti-variable identifier="PU_STD"/>"#)
    );
    let (content, mut session) = ended_with_external_scores(&rules);
    assert_eq!(unsettled(&session, &content), ["PU_STD", "PK_STD", "TOTAL"]);
    let pu = Identifier::from_static("PU_STD");
    session
        .score_externally(&content, at(2_000), [of_test(&pu, float(541.29))])
        .expect("the outcome is externally scored");
    let outcomes: BTreeMap<Identifier, VariableValue> = session
        .outcomes()
        .map(|(identifier, value)| (identifier.clone(), value.clone()))
        .collect();
    assert_eq!(value(&outcomes, "PU_STD"), float(541.29));
    assert_eq!(value(&outcomes, "TOTAL"), float(541.29));
}

#[test]
fn a_test_outcome_takes_an_external_score_of_its_type_once_the_test_has_ended() {
    let content = content(EXTERNALLY_SCORED, "", "").expect("the test is supported");
    let mut session = TestSession::new(&content, at(0), 1);
    let [pu, total] = ["PU_STD", "TOTAL"].map(Identifier::from_static);
    assert_eq!(
        session.score_externally(&content, at(500), [of_test(&pu, float(1.0))]),
        Err(TestInputError::NotEnded)
    );
    session
        .end_test(&content, at(1_000))
        .expect("the candidate ends the test");
    assert_eq!(
        session.score_externally(&content, at(2_000), [of_test(&total, float(1.0))]),
        Err(TestInputError::NotExternallyScored(total))
    );
    assert_eq!(
        session.score_externally(&content, at(2_000), [of_test(&pu, integer(1))]),
        Err(TestInputError::WrongType(pu.clone()))
    );
    session
        .score_externally(&content, at(2_000), [of_test(&pu, VariableValue::Null)])
        .expect("NULL settles the outcome");
    assert_eq!(session.awaiting_external_test_scores(&content).len(), 1);
}

/// qti/test-processing#Scores supplied together
#[test]
fn of_scores_supplied_together_all_are_taken_or_none() {
    let (content, mut session) = ended_with_external_scores("");
    let before = session.clone();
    let [pu, pk] = ["PU_STD", "PK_STD"].map(Identifier::from_static);
    let scores = [of_test(&pu, float(541.29)), of_test(&pk, integer(612))];
    assert_eq!(
        session.score_externally(&content, at(2_000), scores),
        Err(TestInputError::WrongType(pk))
    );
    assert_eq!(session, before);
}

/// qti/test-processing#Corrected table over an item that draws
#[test]
fn an_ended_test_is_evaluated_again_with_a_corrected_table_and_its_items_stay() {
    let drawing = AssessmentItem::read(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="drawing" title="Drawing" time-dependent="false">
             <qti-outcome-declaration identifier="DRAWN" cardinality="single" base-type="integer"/>
             <qti-response-processing>
               <qti-set-outcome-value identifier="DRAWN"><qti-random-integer max="1000000"/></qti-set-outcome-value>
             </qti-response-processing>
           </qti-assessment-item>"#,
    )
    .expect("the item reads");
    let scored = |table: &str, further: &str| {
        let declared = format!(
            r#"<qti-outcome-declaration identifier="SCALED" cardinality="single" base-type="integer">
                 <qti-interpolation-table>{table}</qti-interpolation-table>
               </qti-outcome-declaration>{further}"#
        );
        let rules = r#"<qti-lookup-outcome-value identifier="SCALED"><qti-number-presented/></qti-lookup-outcome-value>"#;
        let test = AssessmentTest::read(&format!(
            r#"<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="t" title="Table">
                 {declared}
                 <qti-test-part identifier="P1" navigation-mode="nonlinear" submission-mode="individual">
                   <qti-assessment-section identifier="S1" title="One" visible="true">
                     <qti-assessment-item-ref identifier="I1" href="drawing.xml"/>
                   </qti-assessment-section>
                 </qti-test-part>
                 <qti-outcome-processing>{rules}</qti-outcome-processing>
               </qti-assessment-test>"#
        ))
        .expect("the test reads");
        let items = BTreeMap::from([(Identifier::from_static("I1"), drawing.clone())]);
        TestContent::new(test, &BTreeMap::new(), items).expect("the test is supported")
    };
    let delivered = scored(
        r#"<qti-interpolation-table-entry source-value="1" target-value="50"/>"#,
        "",
    );
    let corrected = scored(
        r#"<qti-interpolation-table-entry source-value="1" target-value="57"/>"#,
        r#"<qti-outcome-declaration identifier="LEVEL" cardinality="single" base-type="string">
             <qti-default-value><qti-value>B1</qti-value></qti-default-value>
           </qti-outcome-declaration>"#,
    );
    let mut session = TestSession::new(&delivered, at(0), 7);
    session.begin(&delivered, at(0)).expect("I1 begins");
    session
        .end_test(&delivered, at(1_000))
        .expect("the test ends");
    let of_test = |session: &TestSession| -> BTreeMap<Identifier, VariableValue> {
        let outcomes = session.outcomes();
        outcomes
            .map(|(outcome, value)| (outcome.clone(), value.clone()))
            .collect()
    };
    let item = |session: &TestSession| {
        let item = session.item_session(&delivered, &key("I1"));
        item.expect("the test presents I1").into_owned()
    };
    let drawn = item(&session);
    assert_eq!(value(&of_test(&session), "SCALED"), integer(50));

    session
        .reevaluate_outcomes(&corrected, at(2_000))
        .expect("the content is the session's");

    assert_eq!(value(&of_test(&session), "SCALED"), integer(57));
    assert_eq!(
        value(&of_test(&session), "LEVEL"),
        VariableValue::Single(Single::String("B1".to_owned())),
        "an outcome the corrected version declares anew"
    );
    assert_eq!(item(&session), drawn);
    let restored = TestSession::restore(&corrected, &session.save(), Restored::All);
    assert_eq!(
        restored.expect("it restores with the corrected content"),
        session
    );
}

/// The content of a test of a choice, `I1`, and an essay of the category
/// `written`, whose `CONTENT` and `LANGUAGE` a person scores, and of the same
/// essay again, `UNOPENED`, with the outcome variables `declared`, each with
/// its base type, and the outcome rules `rules`.
fn with_essay(declared: &[(&str, &str)], rules: &str) -> TestContent {
    with_essay_and_feedback(declared, rules, "")
}

/// The content of a test of [`with_essay`] with the test feedback
/// `feedback`.
fn with_essay_and_feedback(declared: &[(&str, &str)], rules: &str, feedback: &str) -> TestContent {
    let declared = declared
        .iter()
        .map(|(outcome, base_type)| {
            format!(
                r#"<qti-outcome-declaration identifier="{outcome}" cardinality="single" base-type="{base_type}"/>"#
            )
        })
        .collect::<Vec<_>>()
        .concat();
    let test = AssessmentTest::read(&format!(
        r#"<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="t" title="Essay">
             {declared}
             <qti-test-part identifier="P1" navigation-mode="nonlinear" submission-mode="individual">
               <qti-assessment-section identifier="S1" title="Both" visible="true">
                 <qti-assessment-item-ref identifier="I1" href="item-1.xml"/>
                 <qti-assessment-item-ref identifier="ESSAY" href="essay.xml" category="written"/>
                 <qti-assessment-item-ref identifier="UNOPENED" href="essay.xml"/>
               </qti-assessment-section>
             </qti-test-part>
             <qti-outcome-processing>{rules}</qti-outcome-processing>
             {feedback}
           </qti-assessment-test>"#
    ))
    .expect("the test reads");
    let essay = AssessmentItem::read(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="essay" title="Mars" time-dependent="false">
             <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>
             <qti-outcome-declaration identifier="CONTENT" cardinality="single" base-type="float" normal-minimum="-5" normal-maximum="5" external-scored="human"/>
             <qti-outcome-declaration identifier="LANGUAGE" cardinality="single" base-type="float" normal-maximum="5" external-scored="human"/>
             <qti-item-body><qti-extended-text-interaction response-identifier="RESPONSE"/></qti-item-body>
           </qti-assessment-item>"#,
    )
    .expect("the item reads");
    let i1 = Identifier::from_static("I1");
    let choice_item = individual()
        .item(&i1)
        .expect("submission/individual has the reference")
        .item()
        .clone();
    let items = BTreeMap::from([
        (i1, choice_item),
        (Identifier::from_static("ESSAY"), essay.clone()),
        (Identifier::from_static("UNOPENED"), essay),
    ]);
    TestContent::new(test, &BTreeMap::new(), items).expect("the runtime runs the test")
}

/// An ended session of `content`, a test of [`with_essay`], whose candidate
/// answered the choice rightly, for 1 point, and opened the essay where
/// `opened`.
fn ended_with_essay(content: &TestContent, opened: bool) -> TestSession {
    let mut session = TestSession::new(content, at(0), 3);
    session.begin(content, at(0)).expect("I1 begins");
    session
        .respond(content, at(1_000), &key("I1"), choice("B"))
        .expect("I1 takes a response");
    if opened {
        session
            .navigate(content, at(2_000), Move::To(key("ESSAY")))
            .expect("the essay is available");
        session.begin(content, at(2_000)).expect("the essay begins");
    }
    session
        .end_test(content, at(3_000))
        .expect("the candidate ends the test");
    session
}

/// The names of the outcomes of `session` that rest on an awaited score.
fn unsettled<'c>(session: &TestSession, content: &'c TestContent) -> Vec<&'c str> {
    session
        .unsettled_outcomes(content)
        .into_iter()
        .map(Identifier::as_str)
        .collect()
}

/// The names of the outcomes that rest on the awaited scores of an essay in a
/// test of [`with_essay`].
fn resting(declared: &[(&str, &str)], rules: &str) -> Vec<String> {
    let content = with_essay(declared, rules);
    unsettled(&ended_with_essay(&content, true), &content)
        .into_iter()
        .map(str::to_owned)
        .collect()
}

/// The `qti-variable` of `identifier`.
fn read(identifier: &str) -> String {
    format!(r#"<qti-variable identifier="{identifier}"/>"#)
}

/// Whether the variable `identifier` is at least `least`.
fn at_least(identifier: &str, least: &str) -> String {
    format!(
        "<qti-gte>{}{}</qti-gte>",
        read(identifier),
        constant("float", least)
    )
}

/// The condition that runs `rules` where `test` is true, and `otherwise`
/// where it is not.
fn when(test: &str, rules: &str, otherwise: &str) -> String {
    format!(
        "<qti-outcome-condition><qti-outcome-if>{test}{rules}</qti-outcome-if><qti-outcome-else>{otherwise}</qti-outcome-else></qti-outcome-condition>"
    )
}

/// The test of the first two scenarios.
fn reading_and_writing() -> TestContent {
    let sum = format!("<qti-sum>{}{}</qti-sum>", read("READING"), read("WRITING"));
    with_essay(
        &[
            ("READING", "float"),
            ("WRITING", "float"),
            ("SCORE", "float"),
            ("PASS", "boolean"),
        ],
        &[
            set("READING", &read("I1.SCORE")),
            set("WRITING", &read("ESSAY.CONTENT")),
            set("SCORE", &sum),
            set("PASS", &at_least("SCORE", "1")),
        ]
        .concat(),
    )
}

/// qti/test-processing#Essay beside a choice
#[test]
fn an_outcome_rests_on_the_awaited_scores_its_rules_read() {
    let content = reading_and_writing();
    let mut session = ended_with_essay(&content, true);
    assert_eq!(unsettled(&session, &content), ["WRITING", "SCORE", "PASS"]);
    // The score of another outcome settles nothing that reads this one.
    for (outcome, resting) in [
        ("LANGUAGE", &["WRITING", "SCORE", "PASS"][..]),
        ("CONTENT", &[]),
    ] {
        session
            .score_externally(
                &content,
                at(4_000),
                [ExternalScore {
                    key: Some(key("ESSAY")),
                    outcome: Identifier::from_static(outcome),
                    value: float(4.0),
                }],
            )
            .expect("the essay is externally scored");
        assert_eq!(unsettled(&session, &content), resting);
    }
}

/// `RIGHT`, which the choice decides, prints the essay's score, and `PASSED`
/// rests on it. A session that holds the current item alone reports the
/// same.
///
/// qti/test-processing#Feedback that rests on an awaited score
#[test]
fn feedback_waits_for_the_score_that_shows_it_hides_it_or_is_printed_in_it() {
    let named = |outcome: &str, value: &str| set(outcome, &constant("identifier", value));
    let rules = [
        set("WRITING", &read("ESSAY.CONTENT")),
        when(&at_least("WRITING", "3"), &named("GRADE", "passed"), ""),
        when(&at_least("I1.SCORE", "1"), &named("CHOICE", "right"), ""),
    ]
    .concat();
    let declared = [
        ("WRITING", "float"),
        ("GRADE", "identifier"),
        ("CHOICE", "identifier"),
    ];
    for access in ["during", "atEnd"] {
        let feedback = |outcome: &str, value: &str, show_hide: &str, text: &str| {
            format!(
                r#"<qti-test-feedback access="{access}" outcome-identifier="{outcome}" show-hide="{show_hide}" identifier="{value}"><qti-content-body><p>{text}</p></qti-content-body></qti-test-feedback>"#
            )
        };
        let printed = r#"Writing: <qti-printed-variable identifier="WRITING"/>"#;
        let feedback = [
            feedback("GRADE", "passed", "show", "You have passed"),
            feedback("GRADE", "passed", "hide", "You have not passed"),
            feedback("CHOICE", "right", "show", "Question 1 is right"),
            feedback("CHOICE", "right", "show", printed),
        ]
        .concat();
        let content = with_essay_and_feedback(&declared, &rules, &feedback);
        let texts = |session: &TestSession| -> Vec<String> {
            let shown = session.feedback(&content);
            let of = |xml: String| {
                let pieces = xml.split('<').filter_map(|piece| piece.split_once('>'));
                pieces.map(|(_, text)| text.trim()).collect::<String>()
            };
            shown.iter().map(|feedback| of(feedback.to_xml())).collect()
        };
        let mut session = TestSession::new(&content, at(0), 3);
        session.begin(&content, at(0)).expect("I1 begins");
        session
            .respond(&content, at(1_000), &key("I1"), choice("B"))
            .expect("I1 takes a response");
        session
            .navigate(&content, at(2_000), Move::To(key("ESSAY")))
            .expect("the essay is available");
        session
            .begin(&content, at(2_000))
            .expect("the essay begins");
        for item in ["I1", "ESSAY"] {
            session
                .submit(&content, at(3_000), &key(item))
                .expect("it is submitted");
        }
        if access == "atEnd" {
            session
                .end_test(&content, at(3_000))
                .expect("the candidate ends the test");
        }
        assert_eq!(texts(&session), ["Question 1 is right"], "{access}");
        let at_essay = TestSession::restore(
            &content,
            &held(&session.save(), &[1]),
            Restored::Held(&plan(&session, &content)),
        )
        .expect("the current item is held");
        assert_eq!(texts(&at_essay), texts(&session), "{access}");
        let score = ExternalScore {
            key: Some(key("ESSAY")),
            outcome: Identifier::from_static("CONTENT"),
            value: float(4.0),
        };
        session
            .score_externally(&content, at(4_000), [score])
            .expect("the essay is externally scored");
        let settled = ["You have passed", "Question 1 is right", "Writing: 4"];
        assert_eq!(texts(&session), settled, "{access}");
    }
}

/// The rubric block that holds the XML `held`, as `session` presents it.
fn presented(session: &TestSession, held: &str) -> TestRubricBlock {
    let section = AssessmentSection::read(&format!(
        r#"<qti-assessment-section xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="S2" title="Next" visible="true">
             <qti-rubric-block view="candidate">{held}</qti-rubric-block>
             <qti-assessment-item-ref identifier="I2" href="item-2.xml"/>
           </qti-assessment-section>"#
    ))
    .expect("the section reads");
    let mut block = section.rubric_blocks[0].clone();
    session.present_rubric_block(&mut block);
    block
}

/// `READING` is the score of the choice, and `WRITING` that of the essay.
///
/// qti/test-processing#Points so far
/// qti/test-processing#Points inside a sentence
/// qti/test-processing#Points of an essay still to be scored
#[test]
fn a_rubric_block_prints_an_outcome_as_it_is_once_it_rests_on_no_awaited_score() {
    let content = reading_and_writing();
    let read_in = |session: &TestSession, outcome: &str| {
        let printed = format!(r#"<qti-printed-variable identifier="{outcome}"/>"#);
        let after = presented(
            session,
            &format!("<qti-content-body>Points so far: </qti-content-body>{printed}"),
        );
        let inside = presented(
            session,
            &format!("<qti-content-body><p>Points so far: {printed} of 10.</p></qti-content-body>"),
        );
        let [after, inside] =
            [after, inside].map(|block| FlowStatic::write_all(&block.content_body));
        assert_eq!(inside, format!("<p>{after} of 10.</p>"));
        after
    };
    let begun = TestSession::new(&content, at(0), 3);
    assert_eq!(read_in(&begun, "READING"), "Points so far: 0");
    let mut session = ended_with_essay(&content, true);
    assert_eq!(read_in(&session, "READING"), "Points so far: 1");
    assert_eq!(read_in(&session, "WRITING"), "Points so far: ");
    let score = ExternalScore {
        key: Some(key("ESSAY")),
        outcome: Identifier::from_static("CONTENT"),
        value: float(4.0),
    };
    session
        .score_externally(&content, at(4_000), [score])
        .expect("the essay is externally scored");
    assert_eq!(read_in(&session, "WRITING"), "Points so far: 4");
}

/// The content and the catalogs of a feedback or a rubric block: two
/// verdicts, of which `GRADE` shows one, each with a card; the points of the
/// essay beside the right choice; and advice for who has not passed.
const VERDICTS: &str = r#"<qti-content-body>
  <p><qti-feedback-inline outcome-identifier="GRADE" identifier="passed" show-hide="show" data-catalog-idref="passed">You have passed.</qti-feedback-inline><qti-feedback-inline outcome-identifier="GRADE" identifier="passed" show-hide="hide" data-catalog-idref="failed">You have failed.</qti-feedback-inline></p>
  <p>Question 1 is right.<qti-feedback-inline outcome-identifier="CHOICE" identifier="right" show-hide="show"> The essay has <qti-printed-variable identifier="WRITING"/> points.</qti-feedback-inline></p>
  <div><qti-feedback-block outcome-identifier="GRADE" identifier="passed" show-hide="hide"><qti-content-body><p>Try again.</p></qti-content-body></qti-feedback-block></div>
</qti-content-body>
<qti-catalog-info>
  <qti-catalog id="passed"><qti-card support="spoken"><qti-html-content><p>Passed, spoken.</p></qti-html-content></qti-card></qti-catalog>
  <qti-catalog id="failed"><qti-card support="spoken"><qti-html-content><p>Failed, spoken.</p></qti-html-content></qti-card></qti-catalog>
</qti-catalog-info>"#;

/// The sentences of [`VERDICTS`] that `xml` holds.
fn sentences(xml: &str) -> Vec<&'static str> {
    [
        "You have passed.",
        "You have failed.",
        "Question 1 is right.",
        "The essay has 4 points.",
        "The essay has",
        "Try again.",
        "Passed, spoken.",
        "Failed, spoken.",
    ]
    .into_iter()
    .filter(|sentence| xml.contains(sentence))
    .collect()
}

/// qti/test-processing#Two verdicts in one feedback
/// qti/test-processing#Verdict in a rubric block
/// qti/test-processing#Card of a verdict that is not shown
/// qti/test-processing#Verdict that rests on an awaited score
#[test]
fn feedback_inside_test_feedback_and_a_rubric_block_is_given_as_the_outcomes_show_it() {
    let named = |outcome: &str, value: &str| set(outcome, &constant("identifier", value));
    let content = with_essay_and_feedback(
        &[
            ("WRITING", "float"),
            ("GRADE", "identifier"),
            ("CHOICE", "identifier"),
        ],
        &[
            set("WRITING", &read("ESSAY.CONTENT")),
            when(&at_least("WRITING", "3"), &named("GRADE", "passed"), ""),
            when(&at_least("I1.SCORE", "1"), &named("CHOICE", "right"), ""),
        ]
        .concat(),
        &format!(
            r#"<qti-test-feedback access="atEnd" outcome-identifier="CHOICE" show-hide="show" identifier="right">{VERDICTS}</qti-test-feedback>"#
        ),
    );
    let begun = TestSession::new(&content, at(0), 3);
    assert_eq!(
        sentences(&presented(&begun, VERDICTS).to_xml()),
        [
            "You have failed.",
            "Question 1 is right.",
            "Try again.",
            "Failed, spoken."
        ]
    );

    let mut session = ended_with_essay(&content, true);
    let told = |session: &TestSession| {
        let feedback = session.feedback(&content);
        let [feedback] = feedback.as_slice() else {
            panic!("CHOICE shows the one feedback: {feedback:?}");
        };
        let told = sentences(&feedback.to_xml());
        assert_eq!(sentences(&presented(session, VERDICTS).to_xml()), told);
        told
    };
    assert_eq!(told(&session), ["Question 1 is right."]);
    let score = ExternalScore {
        key: Some(key("ESSAY")),
        outcome: Identifier::from_static("CONTENT"),
        value: float(4.0),
    };
    session
        .score_externally(&content, at(4_000), [score])
        .expect("the essay is externally scored");
    assert_eq!(
        told(&session),
        [
            "You have passed.",
            "Question 1 is right.",
            "The essay has 4 points.",
            "The essay has",
            "Passed, spoken."
        ]
    );
}

/// qti/test-processing#Marks that an item adds to its score
#[test]
fn an_outcome_rests_on_the_awaited_scores_that_an_item_adds_to_its_own() {
    let content = test_with("outcomes-after-end/marks-added-by-the-item", |test| test);
    let mut session = TestSession::new(&content, at(0), 1);
    session.begin(&content, at(0)).expect("I1 begins");
    session
        .end_test(&content, at(1_000))
        .expect("the candidate ends the test");
    assert_eq!(unsettled(&session, &content), ["SCORE"]);
    for (outcome, resting) in [("CONTENT", &["SCORE"][..]), ("LANGUAGE", &[])] {
        let score = ExternalScore {
            key: Some(key("I1")),
            outcome: Identifier::from_static(outcome),
            value: float(1.0),
        };
        session
            .score_externally(&content, at(2_000), [score])
            .expect("a person scores the essay");
        assert_eq!(unsettled(&session, &content), resting);
    }
}

/// qti/test-processing#Marks of an item that may be tried again
#[test]
fn an_outcome_rests_on_the_awaited_scores_of_an_item_that_allows_a_further_attempt() {
    let content = test_with("outcomes-after-end/marks-added-by-the-item", |test| {
        test.replace(
            "<qti-assessment-section ",
            r#"<qti-item-session-control max-attempts="2"/><qti-assessment-section "#,
        )
    });
    let mut session = TestSession::new(&content, at(0), 1);
    session.begin(&content, at(0)).expect("I1 begins");
    session
        .submit(&content, at(1_000), &key("I1"))
        .expect("the first attempt ends");
    assert_eq!(unsettled(&session, &content), ["SCORE"]);
}

/// qti/test-processing#Essay never attempted
#[test]
fn an_essay_never_attempted_leaves_every_outcome_settled() {
    let content = reading_and_writing();
    let session = ended_with_essay(&content, false);
    assert_eq!(unsettled(&session, &content), [""; 0]);
}

/// qti/test-processing#Choice whose processing stopped
/// qti/test-processing#Outcome processing that stopped
#[test]
fn an_outcome_rests_on_processing_that_stopped() {
    let content = reading_and_writing();
    let form = ended_with_essay(&content, false).save();
    let restored =
        |form| TestSession::restore(&content, &form, Restored::All).expect("the form restores");
    let processed_again = |form| {
        let mut session = restored(form);
        let scored = session.score_externally(&content, at(4_000), []);
        scored.expect("no score is refused");
        session
    };

    let mut choice_stopped = form.clone();
    let choice = choice_stopped.items.get_mut(&0);
    let choice = choice.and_then(|item| item.session.as_mut());
    choice.expect("the choice is saved")["state"]["stoppedProcessing"] =
        json!("responseProcessing");
    assert_eq!(
        unsettled(&processed_again(choice_stopped), &content),
        ["READING", "SCORE", "PASS"]
    );

    let mut test_stopped = form;
    test_stopped.test["state"]["outcomeProcessingStopped"] = json!(true);
    assert_eq!(
        unsettled(&restored(test_stopped), &content),
        ["READING", "WRITING", "SCORE", "PASS"]
    );
}

/// Each value here is the same with both scores at 0 as with both at 5.
///
/// qti/test-processing#Values that the least and the greatest score share
#[test]
fn an_outcome_rests_on_a_score_whose_bounds_give_it_one_value() {
    let [content, language] = ["ESSAY.CONTENT", "ESSAY.LANGUAGE"].map(read);
    let difference = format!("<qti-subtract>{content}{language}</qti-subtract>");
    let in_the_middle = format!(
        "<qti-and>{}<qti-lt>{language}{}</qti-lt></qti-and>",
        at_least("ESSAY.LANGUAGE", "2"),
        constant("float", "4")
    );
    let rules = [set("GAP", &difference), set("BAND", &in_the_middle)].concat();
    assert_eq!(
        resting(&[("GAP", "float"), ("BAND", "boolean")], &rules),
        ["GAP", "BAND"]
    );
}

/// `CONTENT` passes the limit at 0, its default, and at 5, its greatest
/// value, and misses it at -1; `LANGUAGE` is 3 at neither.
///
/// qti/test-processing#Score below the one it starts with
#[test]
fn an_outcome_rests_on_a_score_that_may_be_negative_or_below_the_greatest() {
    let is_three = format!(
        r#"<qti-equal tolerance-mode="exact">{}{}</qti-equal>"#,
        read("ESSAY.LANGUAGE"),
        constant("float", "3")
    );
    let rules = [
        set("PASS", &at_least("ESSAY.CONTENT", "0")),
        set("THREE", &is_three),
    ]
    .concat();
    assert_eq!(
        resting(&[("PASS", "boolean"), ("THREE", "boolean")], &rules),
        ["PASS", "THREE"]
    );
}

/// qti/test-processing#Scores read across the items of a category
#[test]
fn an_outcome_rests_on_the_awaited_scores_among_the_test_variables_it_reads() {
    let total = |variable: &str, category: &str| {
        format!(
            r#"<qti-sum><qti-test-variables variable-identifier="{variable}" {category}/></qti-sum>"#
        )
    };
    let rules = [
        set(
            "WRITTEN",
            &total("CONTENT", r#"include-category="written""#),
        ),
        set("OTHERS", &total("CONTENT", r#"exclude-category="written""#)),
        set("CHOSEN", &total("SCORE", "")),
    ]
    .concat();
    let declared = [
        ("WRITTEN", "float"),
        ("OTHERS", "float"),
        ("CHOSEN", "float"),
    ];
    assert_eq!(resting(&declared, &rules), ["WRITTEN"]);
}

/// qti/test-processing#Awaited score that decides which rules run
#[test]
fn an_outcome_rests_on_an_awaited_score_that_decides_whether_it_is_set() {
    let declared = [
        ("LEVEL", "float"),
        ("NOTE", "float"),
        ("FIRST", "float"),
        ("LAST", "float"),
    ];
    let one = |outcome: &str| set(outcome, &constant("float", "1"));
    let passed = at_least("ESSAY.CONTENT", "3");
    let exit = "<qti-exit-test/>";
    // Set in either branch, before, and after.
    let rules = [
        one("FIRST"),
        when(&passed, &one("LEVEL"), &one("NOTE")),
        one("LAST"),
    ]
    .concat();
    assert_eq!(resting(&declared, &rules), ["LEVEL", "NOTE"]);
    // A condition that reads no awaited score leaves out the other branch.
    let right = at_least("I1.SCORE", "1");
    let rules = when(&right, &one("LEVEL"), &set("NOTE", &read("ESSAY.CONTENT")));
    assert_eq!(resting(&declared, &rules), [""; 0]);
    // What stands after a rule that may stop processing.
    let rules = [one("FIRST"), when(&passed, exit, ""), one("LAST")].concat();
    assert_eq!(resting(&declared, &rules), ["LAST"]);
    let within = when(&passed, &when(&passed, exit, ""), "");
    let rules = [one("FIRST"), within, one("LAST")].concat();
    assert_eq!(resting(&declared, &rules), ["LAST"]);
    // What stands after one that is sure to stop it.
    let rules = [exit, &set("LAST", &read("ESSAY.CONTENT"))].concat();
    assert_eq!(resting(&declared, &rules), [""; 0]);
}

#[test]
fn a_level_looked_up_from_an_awaited_score_rests_on_it() {
    let level = r#"<qti-outcome-declaration identifier="LEVEL" cardinality="single" base-type="integer">
        <qti-interpolation-table><qti-interpolation-table-entry source-value="500" target-value="2"/></qti-interpolation-table>
      </qti-outcome-declaration>"#;
    let rule = format!(
        r#"<qti-lookup-outcome-value identifier="LEVEL">{}</qti-lookup-outcome-value>"#,
        read("PU_STD")
    );
    let declared = EXTERNALLY_SCORED.to_owned() + level;
    let content = content(&declared, "", &rule).expect("the runtime runs the test");
    let mut session = TestSession::new(&content, at(0), 1);
    session.end_test(&content, at(0)).expect("the test ends");
    assert_eq!(unsettled(&session, &content), ["PU_STD", "PK_STD", "LEVEL"]);
}

/// qti/test-processing#Outcome set again from settled values
#[test]
fn an_outcome_rests_on_the_last_rule_that_is_sure_to_set_it() {
    let rules = [
        set("LEVEL", &read("ESSAY.CONTENT")),
        set("LEVEL", &constant("float", "1")),
    ]
    .concat();
    assert_eq!(resting(&[("LEVEL", "float")], &rules), [""; 0]);
}

/// The score of the essay decides whether `BONUS` is drawn, and so whether
/// `DRAWN` is the first number drawn or the second.
///
/// qti/test-processing#Number drawn while a score is awaited
#[test]
fn an_outcome_drawn_at_random_rests_on_a_score_that_decides_what_is_drawn_before_it() {
    let draw = |outcome| set(outcome, r#"<qti-random-float min="0" max="1"/>"#);
    let bonus = when(&at_least("ESSAY.CONTENT", "3"), &draw("BONUS"), "");
    let declared = [("BONUS", "float"), ("DRAWN", "float")];
    let content = with_essay(&declared, &(bonus + &draw("DRAWN")));
    assert_eq!(
        unsettled(&ended_with_essay(&content, false), &content),
        [""; 0]
    );
    let mut session = ended_with_essay(&content, true);
    assert_eq!(unsettled(&session, &content), ["BONUS", "DRAWN"]);
    let drawn = |session: &TestSession| session.outcome(&Identifier::from_static("DRAWN")).cloned();
    let awaiting = drawn(&session);
    let score = ExternalScore {
        key: Some(key("ESSAY")),
        outcome: Identifier::from_static("CONTENT"),
        value: float(4.0),
    };
    session
        .score_externally(&content, at(4_000), [score])
        .expect("the essay is externally scored");
    assert_ne!(drawn(&session), awaiting);
}

/// A number computed from the scores of the items of [`with_essay`] and its
/// outcomes `A`, `B`, and `C`.
fn number() -> impl Strategy<Value = String> {
    let constants = prop::sample::select(vec!["-1", "0", "1", "2"]);
    let variables = prop::sample::select(vec![
        "I1.SCORE",
        "ESSAY.CONTENT",
        "ESSAY.LANGUAGE",
        "UNOPENED.CONTENT",
        "A",
        "B",
        "C",
    ]);
    let every = prop::sample::select(vec!["SCORE", "CONTENT"]);
    let leaf = prop_oneof![
        2 => constants.prop_map(|value| constant("float", value)),
        6 => variables.prop_map(read),
        1 => every.prop_map(|variable| format!(
            r#"<qti-sum><qti-test-variables variable-identifier="{variable}"/></qti-sum>"#
        )),
    ];
    let operators = ["sum", "product", "min", "max", "subtract", "divide"];
    leaf.prop_recursive(2, 6, 2, move |operand| {
        let operator = prop::sample::select(operators.to_vec());
        (operator, operand.clone(), operand).prop_map(|(operator, one, other)| {
            format!("<qti-{operator}>{one}{other}</qti-{operator}>")
        })
    })
}

/// A condition on such numbers.
fn truth() -> impl Strategy<Value = String> {
    let compared = prop::sample::select(vec!["gte", "lt"]);
    let leaf = prop_oneof![
        3 => (compared, number(), number())
            .prop_map(|(operator, one, other)| format!("<qti-{operator}>{one}{other}</qti-{operator}>")),
        1 => number().prop_map(|number| format!("<qti-is-null>{number}</qti-is-null>")),
    ];
    leaf.prop_recursive(1, 3, 2, |held| {
        let joined = prop::sample::select(vec!["and", "or"]);
        prop_oneof![
            held.clone()
                .prop_map(|held| format!("<qti-not>{held}</qti-not>")),
            (joined, held.clone(), held).prop_map(|(operator, one, other)| format!(
                "<qti-{operator}>{one}{other}</qti-{operator}>"
            )),
        ]
    })
}

/// Outcome rules that set `A`, `B`, and `C`, some of them under a condition.
fn outcome_rules() -> impl Strategy<Value = String> {
    let outcome = prop::sample::select(vec!["A", "B", "C"]);
    let rule = prop_oneof![
        12 => (outcome, number()).prop_map(|(outcome, number)| set(outcome, &number)),
        1 => Just("<qti-exit-test/>".to_owned()),
    ];
    let several = |rule: BoxedStrategy<String>| {
        prop::collection::vec(rule, 0..4).prop_map(|rules| rules.concat())
    };
    let rule = rule.prop_recursive(2, 12, 6, move |rule| {
        let rules = several(rule.boxed());
        (truth(), rules.clone(), rules)
            .prop_map(|(test, rules, otherwise)| when(&test, &rules, &otherwise))
    });
    prop::collection::vec(rule, 1..5).prop_map(|rules| rules.concat())
}

proptest! {
    #[test]
    fn an_outcome_that_rests_on_no_awaited_score_is_the_same_whatever_the_scores(
        rules in outcome_rules(),
        content_score in prop::sample::select(vec![-5.0, 0.0, 0.5, 1.0, 5.0]),
        language_score in prop::sample::select(vec![0.0, 1.0, 2.0, 5.0]),
    ) {
        let content = with_essay(&[("A", "float"), ("B", "float"), ("C", "float")], &rules);
        let ended = ended_with_essay(&content, true);
        let resting = unsettled(&ended, &content);
        let mut scored = ended.clone();
        let score = |outcome, value| ExternalScore {
            key: Some(key("ESSAY")),
            outcome: Identifier::from_static(outcome),
            value: float(value),
        };
        let scores = [score("CONTENT", content_score), score("LANGUAGE", language_score)];
        prop_assert_eq!(scored.score_externally(&content, at(4_000), scores), Ok(()));
        for (outcome, value) in ended.outcomes() {
            if !resting.contains(&outcome.as_str()) {
                prop_assert_eq!(scored.outcome(outcome), Some(value), "{} is settled", outcome);
            }
        }
    }
}

/// qti/item-processing#Outcome processing without an end in sight
///
/// The test of interpretation INT-054 of the conformance suite.
#[test]
fn a_run_of_outcome_processing_that_spends_its_work_sets_nothing_and_keeps_an_external_score() {
    let long = "a".repeat(2_000);
    let repeated = format!(
        r#"<qti-container-size><qti-repeat number-repeats="65536">
             <qti-pattern-match pattern="(a{{1,999}})*b"><qti-base-value base-type="string">{long}</qti-base-value></qti-pattern-match>
           </qti-repeat></qti-container-size>"#
    );
    let scored = r#"<qti-outcome-declaration identifier="ESSAY" cardinality="single" base-type="integer" external-scored="human"/>"#;
    let content = content(
        &(integers(&["TOTAL", "SCORE"]) + scored),
        "",
        &(set("TOTAL", &constant("integer", "1")) + &set("SCORE", &repeated)),
    )
    .expect("the runtime runs the test");
    let mut session = TestSession::new(&content, at(0), 7);
    let random = session.save_test()["state"]["random"].clone();
    session
        .end_test(&content, at(1_000))
        .expect("the test ends");
    let given = VariableValue::Single(Single::Integer(4));
    let score = ExternalScore {
        key: None,
        outcome: Identifier::from_static("ESSAY"),
        value: given.clone(),
    };
    session
        .score_externally(&content, at(2_000), [score])
        .expect("the test has ended");
    assert!(session.outcome_processing_stopped());
    let outcome = |name| session.outcome(&Identifier::from_static(name));
    let default = VariableValue::Single(Single::Integer(0));
    assert_eq!(outcome("TOTAL"), Some(&default), "the first rule's");
    assert_eq!(outcome("ESSAY"), Some(&given));
    assert_eq!(session.save_test()["state"]["random"], random);
    assert_eq!(
        TestSession::restore(&content, &session.save(), Restored::All)
            .expect("the session restores"),
        session
    );
}
