//! Outcome processing: the expressions over a test's items, lookup tables,
//! the end of a run, when outcome processing may wait, and an external score
//! after the test has ended.

use std::collections::BTreeMap;

use proptest::prelude::*;
use provatia_qti::content::{FlowStatic, TestRubricBlock};
use provatia_qti::{
    AssessmentItem, AssessmentSection, AssessmentTest, OutcomeRule, Single, VariableValue,
};
use provatia_qti_runtime::{
    ItemInput, ItemInputError, ItemState, ItemSupportError, Move, Restored, TestContent,
    TestContentError, TestInputError, TestSession, TestSupportError,
};
use serde_json::json;

use crate::sitting::{Sitting, name};
use crate::support::{
    adaptive_section, at, constant, held, individual, integer, item_ref, key, plan, points, rule,
    section, test_part, test_with,
};

const NULL: VariableValue = VariableValue::Null;
const SCORES: &str = r#"<qti-test-variables variable-identifier="SCORE"/>"#;

fn float(value: f64) -> VariableValue {
    VariableValue::Single(Single::Float(value))
}

/// The declaration of a single outcome of each of `outcomes`, with `held`.
fn declared(base_type: &str, outcomes: &[&str], held: &str) -> String {
    let one = |outcome: &&str| {
        format!(
            r#"<qti-outcome-declaration identifier="{outcome}" cardinality="single" base-type="{base_type}">{held}</qti-outcome-declaration>"#
        )
    };
    outcomes.iter().map(one).collect()
}

fn integers(outcomes: &[&str]) -> String {
    declared("integer", outcomes, "")
}

/// A rule that sets `outcome` to `expression`.
fn set(outcome: &str, expression: &str) -> String {
    format!(r#"<qti-set-outcome-value identifier="{outcome}">{expression}</qti-set-outcome-value>"#)
}

fn read(variable: &str) -> String {
    format!(r#"<qti-variable identifier="{variable}"/>"#)
}

fn at_least(variable: &str, least: &str) -> String {
    format!(
        "<qti-gte>{}{}</qti-gte>",
        read(variable),
        constant("float", least)
    )
}

/// The condition that runs `rules` where `test` is true, and `otherwise` where not.
fn when(test: &str, rules: &str, otherwise: &str) -> String {
    format!(
        "<qti-outcome-condition><qti-outcome-if>{test}{rules}</qti-outcome-if><qti-outcome-else>{otherwise}</qti-outcome-else></qti-outcome-condition>"
    )
}

/// A test that declares `outcomes`, holds `parts`, and ends in `rules` and `feedback`.
fn whole(outcomes: &str, parts: &str, rules: &str, feedback: &str) -> AssessmentTest {
    let text = format!(
        r#"<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="t" title="T">{outcomes}{parts}<qti-outcome-processing>{rules}</qti-outcome-processing>{feedback}</qti-assessment-test>"#
    );
    AssessmentTest::read(&text).expect("the test reads")
}

/// An item that is scored, or declares, as `held` says.
fn item(held: &str) -> AssessmentItem {
    let text = format!(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="I" time-dependent="{}">{held}</qti-assessment-item>"#,
        held.contains("POINTS")
    );
    AssessmentItem::read(&text).expect("the item reads")
}

fn built(
    test: AssessmentTest,
    items: &[(&str, AssessmentItem)],
) -> Result<TestContent, TestContentError> {
    let items = items
        .iter()
        .map(|(reference, item)| (name(reference), item.clone()));
    TestContent::new(test, &BTreeMap::new(), items.collect())
}

/// The choice item `reference` of `submission/individual`.
fn choice_item(reference: &str) -> AssessmentItem {
    individual()
        .item(&name(reference))
        .expect("a choice")
        .item()
        .clone()
}

/// A test of three items: in section `S1`, `I1` and `I2`, the choice items
/// of `submission/individual`; in section `S2`, `I3`, which has no
/// response, takes time, and scores 2, with an integer `POINTS` of 3.
fn test(outcomes: &str, conditions: &str, rules: &str) -> AssessmentTest {
    let sections = section("S1", &(item_ref("I1", "") + &item_ref("I2", "")))
        + &section("S2", &item_ref("I3", ""));
    let part = test_part(
        "P1",
        ["nonlinear", "individual"],
        &(conditions.to_owned() + &sections),
    );
    whole(outcomes, &part, rules, "")
}

fn content_of(test: AssessmentTest) -> Result<TestContent, TestContentError> {
    let default = |value: &str| {
        format!("<qti-default-value><qti-value>{value}</qti-value></qti-default-value>")
    };
    let fixed = declared("float", &["SCORE"], &default("2"))
        + &declared("integer", &["POINTS"], &default("3"))
            .replace("base-type", r#"normal-maximum="5" base-type"#);
    built(
        test,
        &[
            ("I1", choice_item("I1")),
            ("I2", choice_item("I2")),
            ("I3", item(&fixed)),
        ],
    )
}

fn content(outcomes: &str, conditions: &str, rules: &str) -> TestContent {
    content_of(test(outcomes, conditions, rules)).expect("the runtime runs the test")
}

/// A session of the test whose candidate has answered `I1` correctly and
/// `I2` incorrectly, submitting each, and left `I3` unattempted.
fn answered(outcomes: &str, rules: &str) -> Sitting {
    let sitting = Sitting::new(content(outcomes, "", rules), 3);
    sitting
        .answer("I1", "B")
        .submit("I1")
        .answer("I2", "A")
        .submit("I2")
}

/// The ended session of a test of which nothing was answered.
fn unanswered(content: TestContent) -> Sitting {
    Sitting::new(content, 3).end()
}

#[test]
fn outcome_processing_reads_the_duration_of_a_time_dependent_item_alone() {
    let spent_on = |item: &str| {
        content_of(test(
            &declared("duration", &["SPENT"], ""),
            "",
            &set("SPENT", &read(&format!("{item}.duration"))),
        ))
    };
    let refused = TestSupportError::OutcomeProcessing(ItemSupportError::Duration);
    assert_eq!(
        spent_on("I1").map(drop),
        Err(TestContentError::Unsupported(refused))
    );
    let mut sitting =
        Sitting::new(spent_on("I3").expect("the runtime runs the test"), 3).open("I3");
    sitting
        .session
        .end_test(&sitting.content, at(2_000))
        .expect("it ends");
    assert_eq!(
        sitting.outcome("SPENT"),
        VariableValue::Single(Single::Duration(2.0))
    );
}

#[test]
fn test_variables_keep_integers_and_filter_by_base_type() {
    let sum =
        |held: &str| format!("<qti-sum><qti-test-variables variable-identifier={held}/></qti-sum>");
    let rules =
        set("POINTS", &sum(r#""POINTS""#)) + &set("NONE", &sum(r#""SCORE" base-type="integer""#));
    let sitting = answered(&integers(&["POINTS", "NONE"]), &rules);
    assert_eq!(
        sitting.outcome("POINTS"),
        integer(3),
        "the integers stay integers"
    );
    assert_eq!(sitting.outcome("NONE"), NULL);
}

/// The test of interpretation INT-109 of the conformance suite.
#[test]
fn a_run_starts_from_the_defaults_looks_up_a_table_and_sets_no_value_of_another_type() {
    let table = r#"<qti-match-table><qti-match-table-entry source-value="2" target-value="0.6"/></qti-match-table>"#;
    let zero = "<qti-default-value><qti-value>0</qti-value></qti-default-value>";
    let outcomes = declared("float", &["SCALED"], table)
        + &declared("integer", &["RUNS"], zero)
        + &integers(&["WRONG"]);
    let rules = [
        r#"<qti-lookup-outcome-value identifier="SCALED"><qti-number-presented/></qti-lookup-outcome-value>"#,
        &set(
            "RUNS",
            &format!(
                "<qti-sum>{}{}</qti-sum>",
                read("RUNS"),
                constant("integer", "1")
            ),
        ),
        &set("WRONG", &read("I3.SCORE")),
    ];
    let sitting = answered(&outcomes, &rules.concat());
    assert_eq!(
        sitting.outcome("SCALED"),
        float(0.6),
        "the entry of 2 items presented"
    );
    assert_eq!(
        sitting.outcome("RUNS"),
        integer(1),
        "each run starts from the defaults, after two submissions as after one"
    );
    assert_eq!(
        sitting.outcome("WRONG"),
        NULL,
        "a float does not set an integer"
    );
}

/// Reading a test cannot tell what its items declare, so building its content does.
#[test]
fn a_rule_names_only_variables_the_items_declare() {
    let built = |expression: &str| {
        content_of(test(
            &integers(&["N", "FIGURES"]),
            "",
            &set("N", expression),
        ))
        .map(drop)
    };
    assert_eq!(built(&read("I3.POINTS")), Ok(()));
    assert!(matches!(
        built(&read("I1.POINTS")),
        Err(TestContentError::Unsupported(_))
    ));
    assert_eq!(
        built(r#"<qti-random-integer min="1" max="FIGURES"/>"#),
        Ok(()),
        "an outcome gives a parameter"
    );
}

/// The rules after a condition set the rest of the scores, and
/// `qti-exit-test` ends them all from inside one.
#[test]
fn the_rules_after_a_condition_run_unless_a_rule_inside_it_exits() {
    let one = constant("integer", "1");
    for (inside, expected) in [
        (&*set("INSIDE", &one), [1, 1, 1]),
        ("<qti-exit-test/>", [1, 0, 0]),
    ] {
        let rules = set("BEFORE", &one)
            + &when(&constant("boolean", "true"), inside, "")
            + &set("AFTER", &one);
        let sitting = answered(&integers(&["BEFORE", "INSIDE", "AFTER"]), &rules);
        assert_eq!(
            ["BEFORE", "INSIDE", "AFTER"].map(|outcome| sitting.outcome(outcome)),
            expected.map(integer)
        );
    }
}

#[test]
fn an_item_attempted_without_a_response_is_presented_and_not_responded_to() {
    let counts = ["presented", "responded", "incorrect"];
    let rules = counts.map(|count| set(count, &format!("<qti-number-{count}/>")));
    let sitting = Sitting::new(content(&integers(&counts), "", &rules.concat()), 3)
        .open("I1")
        .submit("I1");
    assert_eq!(
        counts.map(|count| sitting.outcome(count)),
        [1, 0, 1].map(integer)
    );
}

/// An item that scores 2 where it is given no response, and declares no
/// correct response: never reached, its 2 points are in the total, and
/// answered, it is not counted as wrong.
#[test]
fn an_item_never_reached_is_scored_and_one_without_a_correct_response_never_wrong() {
    let blank = item(&format!(
        r#"<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"/>{}
           <qti-item-body><qti-choice-interaction response-identifier="RESPONSE"><qti-simple-choice identifier="A">A</qti-simple-choice></qti-choice-interaction></qti-item-body>
           <qti-response-processing><qti-response-condition><qti-response-if><qti-is-null>{}</qti-is-null>{}</qti-response-if></qti-response-condition></qti-response-processing>"#,
        declared("float", &["SCORE"], ""),
        read("RESPONSE"),
        set("SCORE", &constant("float", "2")),
    ));
    let part = |n: u8| {
        test_part(
            &format!("P{n}"),
            ["linear", "individual"],
            &section(&format!("S{n}"), &item_ref(&format!("I{n}"), "")),
        )
    };
    let rules = set("TOTAL", &format!("<qti-sum>{SCORES}</qti-sum>"))
        + &set("WRONG", "<qti-number-incorrect/>");
    let test = whole(
        &(declared("float", &["TOTAL"], "") + &integers(&["WRONG"])),
        &(part(1) + &part(2)),
        &rules,
        "",
    );
    let content =
        built(test, &[("I1", blank.clone()), ("I2", blank)]).expect("the runtime runs the test");
    let sitting = Sitting::new(content, 1).answer("I1", "A").end();
    assert_eq!(
        (sitting.outcome("TOTAL"), sitting.outcome("WRONG")),
        (float(2.0), integer(0))
    );
}

/// `I3` gives its integer `POINTS` under the name of the floats the other items
/// score, and not its `SCORE`, to which a second mapping gives the same name.
///
/// The test of interpretation INT-160 of the conformance suite.
#[test]
fn integers_among_floats_are_summed_as_floats() {
    let all = declared("float", &["ALL"], "").replace("single", "multiple");
    let rules = set("SUM", &format!("<qti-sum>{SCORES}</qti-sum>")) + &set("ALL", SCORES);
    let mapping = &["POINTS", "SCORE"]
        .map(|outcome| {
            format!(
                r#"<qti-variable-mapping source-identifier="{outcome}" target-identifier="SCORE"/>"#
            )
        })
        .concat();
    let test = test(&(declared("float", &["SUM"], "") + &all), "", &rules).to_xml();
    let test = test.replace(
        r#"identifier="I3" href="item.xml"/>"#,
        &format!(r#"identifier="I3" href="item.xml">{mapping}</qti-assessment-item-ref>"#),
    );
    assert!(test.contains(mapping));
    let sitting = unanswered(
        content_of(AssessmentTest::read(&test).expect("the test reads"))
            .expect("the runtime runs it"),
    );
    assert_eq!(sitting.outcome("SUM"), float(3.0));
    assert_eq!(
        sitting.outcome("ALL"),
        VariableValue::Multiple([0.0, 0.0, 3.0].map(Single::Float).to_vec())
    );
}

#[test]
fn qti_default_reads_the_default_of_each_outcome_and_context_variable_of_the_test() {
    let string = |outcome: &str, default: &str| {
        declared(
            "string",
            &[outcome],
            &format!("<qti-default-value><qti-value>{default}</qti-value></qti-default-value>"),
        )
    };
    let context =
        |variable: &str, default: &str| string(variable, default).replace("outcome", "context");
    let outcomes = [
        context("REGION", "EU"),
        context("COHORT", "B2"),
        string("GRADE", "none"),
        string("FOUND", ""),
    ]
    .concat();
    for (of, default) in [("COHORT", "B2"), ("REGION", "EU"), ("GRADE", "none")] {
        let sitting = unanswered(content(
            &outcomes,
            "",
            &set("FOUND", &format!(r#"<qti-default identifier="{of}"/>"#)),
        ));
        assert_eq!(
            sitting.outcome("FOUND"),
            VariableValue::Single(Single::String(default.to_owned())),
            "{of}"
        );
    }
}

/// qti/test-processing#Number drawn before a score
/// qti/test-processing#Number drawn before a pre-condition that draws
#[test]
fn each_run_of_outcome_processing_draws_the_same_numbers() {
    let draw = r#"<qti-random-integer min="1" max="1000000"/>"#;
    let drawing = rule(
        "qti-pre-condition",
        "",
        &format!("<qti-gte>{draw}{}</qti-gte>", constant("integer", "0")),
    );
    let test = test(&(integers(&["N"]) + EXTERNALLY_SCORED), "", &set("N", draw)).to_xml();
    let test = test.replace("nonlinear", "linear").replace(
        r#"identifier="I2" href="item.xml"/>"#,
        &format!(r#"identifier="I2" href="item.xml">{drawing}</qti-assessment-item-ref>"#),
    );
    let content = content_of(AssessmentTest::read(&test).expect("the test reads"))
        .expect("the runtime runs the test");
    let random = |sitting: &Sitting| sitting.session.save_test()["state"]["random"].clone();
    let mut sitting = Sitting::new(content, 3);
    let created = random(&sitting);
    sitting = sitting.open("I1").submit("I1");
    let first = sitting.outcome("N");
    assert_ne!(first, NULL);
    assert_eq!(random(&sitting), created, "conditions draw undisturbed");
    sitting
        .session
        .navigate(&sitting.content, at(0), Move::Next)
        .expect("I2 follows");
    assert_ne!(random(&sitting), created, "the pre-condition draws");
    sitting = sitting.open("I2").submit("I2");
    assert_eq!(sitting.outcome("N"), first, "after the pre-condition");
    sitting = sitting.end();
    sitting.session = sitting.restored();
    sitting = sitting.score("", "PU_STD", float(1.0));
    assert_eq!(sitting.outcome("N"), first, "after the score");
    let version = sitting
        .content
        .item(&name("I1"))
        .expect("the test has I1")
        .clone();
    sitting
        .session
        .reevaluate(&sitting.content, at(0), &key("I1"), &version)
        .expect("the version that scored I1");
    assert_eq!(sitting.outcome("N"), first, "after the re-evaluation");
}

/// A pre-condition holding the item subset of outcome processing, as code
/// may build one that reading rejects.
#[test]
fn the_item_operators_run_in_outcome_processing_only() {
    let condition = "<qti-pre-condition><qti-is-null><qti-null/></qti-is-null></qti-pre-condition>";
    let mut moved = test(
        &integers(&["N"]),
        condition,
        &set("N", "<qti-number-correct/>"),
    );
    let rules = &moved
        .outcome_processing
        .as_ref()
        .expect("it has rules")
        .rules;
    let OutcomeRule::SetOutcomeValue(counted) = &rules[0] else {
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
    let mut sitting =
        Sitting::new(crate::support::test("outcomes-after-end/external-score"), 1).open("I1");
    let two = |item| (item, "SCORE", float(2.0));
    let wrong = ItemInputError::WrongState {
        input: ItemInput::ExternalScore,
        state: ItemState::Initial,
    };
    assert_eq!(
        sitting.try_score(&[two("I2")]),
        Err(TestInputError::Item(wrong)),
        "I2 is not closed"
    );
    sitting = sitting.end();
    let ended = sitting.session.clone();
    assert_eq!(
        sitting.try_score(&[two("I2"), two("I9")]),
        Err(TestInputError::UnknownItem(key("I9")))
    );
    assert_eq!(
        sitting.session, ended,
        "the score of I2 is not taken either"
    );
}

/// Outcome processing waits only where no run before the last can change
/// what the last gives: it draws nothing, and stays within its work, which
/// a repetition, a pattern, a search, or a container or text of any length
/// may pass.
#[test]
fn outcome_processing_that_draws_or_may_spend_its_work_does_not_wait() {
    let waits = |expression: &str| {
        content(&integers(&["SCORE"]), "", &set("SCORE", expression)).outcomes_wait()
    };
    let one = constant("integer", "1");
    let sum = |held: &str| format!("<qti-sum>{held}</qti-sum>");
    let size = |held: &str| format!("<qti-container-size>{held}</qti-container-size>");
    let several = |held: &str| format!("<qti-multiple>{held}</qti-multiple>");
    let ordered = |held: &str| format!("<qti-ordered>{held}</qti-ordered>");
    let numbered =
        |variable: &str| format!(r#"<qti-index n="{variable}">{}</qti-index>"#, ordered(&one));
    // Each of 1,300 sums of 1,300 constants evaluates 1,301 expressions.
    let wide = sum(&one.repeat(1_300));
    // Each of 1,000 constants takes the work of its 800 bytes besides.
    let long = constant("string", &"a".repeat(800));
    for (does_wait, expression) in [
        (true, sum(SCORES)),
        (
            true,
            format!(
                "<qti-round>{}</qti-round>",
                sum(&SCORES.replace("/>", r#" base-type="float"/>"#))
            ),
        ),
        (true, "<qti-number-correct/>".to_owned()),
        (true, read("I3.POINTS")),
        (true, numbered("I3.POINTS")),
        (true, size(&several(&read("I1.completionStatus")))),
        (true, wide.clone()),
        (false, r#"<qti-random-integer min="1" max="6"/>"#.to_owned()),
        (
            false,
            sum(&format!(
                "{one}<qti-random>{}</qti-random>",
                several(&one.repeat(2))
            )),
        ),
        (
            false,
            sum(&format!(
                r#"<qti-repeat number-repeats="3">{one}</qti-repeat>"#
            )),
        ),
        (false, numbered("I1.RESPONSE")),
        (false, size(&several(&read("I1.RESPONSE")))),
        (
            false,
            size(r#"<qti-test-variables variable-identifier="RESPONSE" base-type="identifier"/>"#),
        ),
        (
            false,
            size(&ordered(&format!(
                "<qti-contains>{}</qti-contains>",
                ordered(&one).repeat(2)
            ))),
        ),
        (
            false,
            size(&ordered(&format!(
                r#"<qti-pattern-match pattern="a+">{}</qti-pattern-match>"#,
                constant("string", "a")
            ))),
        ),
        (false, sum(&wide.repeat(3))),
        (false, size(&several(&long.repeat(1_000)))),
    ] {
        assert_eq!(waits(&expression), does_wait, "{expression:.300}");
    }
    // Containers whose values have no bound: an outcome's, and the context's.
    let of_many = |declaration: String, variable: &str| {
        content(
            &(declaration.replace("single", "multiple") + &integers(&["SCORE"])),
            "",
            &set("SCORE", &size(&read(variable))),
        )
        .outcomes_wait()
    };
    assert!(!of_many(integers(&["SCORES"]), "SCORES"));
    assert!(!of_many(
        declared("string", &["REGION"], "").replace("outcome", "context"),
        "REGION"
    ));
    let mapped = test_with("outcome-processing/total-score", |test| {
        test.replace(
            "</qti-outcome-processing>",
            &(set("SCORE", r#"<qti-map-response identifier="I3.RESPONSE"/>"#)
                + "</qti-outcome-processing>"),
        )
    });
    assert!(!mapped.outcomes_wait(), "the values mapped have no bound");
}

/// The test of interpretation INT-093 of the conformance suite.
#[test]
fn an_item_variable_is_named_through_the_longest_reference_that_begins_it() {
    let content = test_with("outcome-processing/total-score", |test| {
        let test = test
            .replacen(r#""I1""#, r#""A""#, 1)
            .replacen(r#""I2""#, r#""A.B""#, 1);
        let (head, _) = test
            .split_once("<qti-outcome-processing>")
            .expect("it has rules");
        format!(
            "{head}<qti-outcome-processing>{}</qti-outcome-processing></qti-assessment-test>",
            set("SCORE", &read("A.B.SCORE"))
        )
    });
    assert!(content.item(&name("A.B")).is_some());
}

/// Test feedback with access `during`, a rubric block that prints one or
/// holds feedback that one shows, a pre-condition, a branch rule, a template
/// default, and a CAT engine read the outcomes before the test ends.
#[test]
fn outcome_processing_whose_outcomes_are_read_before_the_end_does_not_wait() {
    for (access, waits) in [("atEnd", true), ("during", false)] {
        let feedback = test_with("test-feedback/during", |test| {
            test.replace(r#"access="during""#, &format!(r#"access="{access}""#))
        });
        assert_eq!(feedback.outcomes_wait(), waits, "{access}");
    }
    let is_true = constant("boolean", "true");
    let condition = rule("qti-pre-condition", "", &is_true);
    assert!(
        !content(
            &integers(&["SCORE"]),
            &condition,
            &set("SCORE", "<qti-number-correct/>")
        )
        .outcomes_wait()
    );

    let branch = rule("qti-branch-rule", r#"target="I3""#, &is_true);
    let default = rule(
        "qti-template-default",
        r#"template-identifier="POINTS""#,
        &constant("integer", "5"),
    );
    let adaptive = adaptive_section("A", "", &item_ref("Q", ""));
    let printing = r#"<qti-rubric-block view="candidate"><qti-content-body>Points: </qti-content-body><qti-printed-variable identifier="TOTAL"/></qti-rubric-block>"#;
    for (read_by, [of_test, of_part, of_section, first, second, last], waits) in [
        ("nothing", [""; 6], true),
        ("a branch rule", ["", "", "", &branch, "", ""], false),
        ("a template default", ["", "", "", "", &default, ""], false),
        (
            "the engine of a section",
            ["", "", "", "", "", &adaptive],
            false,
        ),
        ("a block of the test", [printing, "", "", "", "", ""], false),
        ("a block of a part", ["", printing, "", "", "", ""], false),
        (
            "a block of a section",
            ["", "", printing, "", "", ""],
            false,
        ),
    ] {
        let items = [
            of_section,
            &item_ref("I1", first),
            &item_ref("I2", second),
            &item_ref("I3", ""),
        ]
        .concat();
        let part = test_part(
            "P1",
            ["linear", "individual"],
            &[of_part, &section("S", &items), last].concat(),
        );
        assert_eq!(
            points(&[of_test.to_owned(), part]).outcomes_wait(),
            waits,
            "read by {read_by}"
        );
    }

    let verdict = r#"outcome-identifier="GRADE" identifier="passed" show-hide="show""#;
    for (held, waits) in [
        ("Points: ", true),
        (
            r#"<p><qti-printed-variable identifier="GRADE"/></p>"#,
            false,
        ),
        (
            &*format!("<p><qti-feedback-inline {verdict}>Passed</qti-feedback-inline></p>"),
            false,
        ),
        (
            &*format!(
                "<div><qti-feedback-block {verdict}><qti-content-body>Passed</qti-content-body></qti-feedback-block></div>"
            ),
            false,
        ),
    ] {
        let block = format!(
            r#"<qti-rubric-block view="candidate"><qti-content-body>{held}</qti-content-body></qti-rubric-block>"#
        );
        let graded = content(
            &declared("identifier", &["GRADE"], ""),
            &block,
            &set("GRADE", &constant("identifier", "passed")),
        );
        assert_eq!(graded.outcomes_wait(), waits, "{held}");
    }
}

/// The work of a run is bounded by the items a session presents, which a
/// selection with replacement repeats.
#[test]
fn outcome_processing_over_a_selection_with_replacement_waits_while_its_work_is_bounded() {
    for (count, waits) in [(300, true), (5_000_000, false)] {
        let selecting = test_with("outcome-processing/total-score", |test| {
            test.replacen("<qti-assessment-item-ref ", &format!(r#"<qti-selection select="{count}" with-replacement="true"/><qti-assessment-item-ref "#), 1)
        });
        assert_eq!(selecting.outcomes_wait(), waits, "{count}");
    }
}

/// qti/test-processing#Last instance of two
/// qti/test-processing#Instance never presented
#[test]
fn a_variable_of_an_item_selected_twice_is_that_of_the_last_submitted_together() {
    for (mode, select, unnumbered) in [
        ("simultaneous", 2, float(1.0)),
        ("simultaneous", 3, float(1.0)),
        ("individual", 2, NULL),
    ] {
        let selection = format!(r#"<qti-selection select="{select}" with-replacement="true"/>"#);
        let part = test_part(
            "P1",
            ["nonlinear", mode],
            &section("S1", &(selection + &item_ref("I1", ""))),
        );
        let rules = [
            ("LAST", "I1.SCORE"),
            ("FIRST", "I1.1.SCORE"),
            ("SECOND", "I1.2.SCORE"),
        ]
        .map(|(outcome, variable)| set(outcome, &read(variable)));
        let test = whole(
            &declared("float", &["LAST", "FIRST", "SECOND"], ""),
            &part,
            &rules.concat(),
            "",
        );
        let content = built(test, &[("I1", choice_item("I1"))]).expect("the runtime runs the test");
        let sitting = Sitting::new(content, 1)
            .open("I1[1]")
            .answer("I1[2]", "B")
            .end();
        assert_eq!(
            ["LAST", "FIRST", "SECOND"].map(|outcome| sitting.outcome(outcome)),
            [unnumbered, float(0.0), float(1.0)],
            "{mode} {select}"
        );
    }
}

/// Two test outcomes scored outside the test, and `TOTAL`, which rules set.
const EXTERNALLY_SCORED: &str = r#"<qti-outcome-declaration identifier="PU_STD" cardinality="single" base-type="float" external-scored="externalMachine"/>
    <qti-outcome-declaration identifier="PK_STD" cardinality="single" base-type="float" external-scored="externalMachine"/>
    <qti-outcome-declaration identifier="TOTAL" cardinality="single" base-type="float"/>"#;

/// The test of interpretation INT-096 of the conformance suite.
///
/// qti/test-processing#Rules read the external score
#[test]
fn rules_read_the_external_scores_of_test_outcomes() {
    let sum = format!("<qti-sum>{}{}</qti-sum>", read("PU_STD"), read("PK_STD"));
    let mut sitting = unanswered(content(EXTERNALLY_SCORED, "", &set("TOTAL", &sum)));
    assert_eq!(sitting.awaited(), ["PU_STD", "PK_STD"]);
    assert_eq!(sitting.unsettled(), ["PU_STD", "PK_STD", "TOTAL"]);
    assert_eq!(sitting.outcome("PU_STD"), float(0.0), "its default");
    let scores = [("", "PU_STD", float(541.29)), ("", "PK_STD", float(612.40))];
    sitting
        .try_score(&scores)
        .expect("the outcomes are externally scored");
    assert_eq!(sitting.outcome("TOTAL"), float(541.29 + 612.40));
    assert_eq!(sitting.outcome("PU_STD"), float(541.29));
    assert_eq!(sitting.awaited(), [""; 0]);
    sitting.session = sitting.restored();
    assert_eq!(sitting.awaited(), [""; 0]);
}

/// The test of interpretation INT-096 of the conformance suite.
///
/// qti/test-processing#Rule that sets an externally scored outcome
#[test]
fn a_rule_leaves_an_externally_scored_test_outcome_as_scored() {
    let rules = set("PU_STD", &constant("float", "10")) + &set("TOTAL", &read("PU_STD"));
    let sitting = unanswered(content(EXTERNALLY_SCORED, "", &rules));
    assert_eq!(sitting.unsettled(), ["PU_STD", "PK_STD", "TOTAL"]);
    let scored = sitting.score("", "PU_STD", float(541.29));
    assert_eq!(
        ["PU_STD", "TOTAL"].map(|outcome| scored.outcome(outcome)),
        [float(541.29), float(541.29)]
    );
}

/// qti/test-processing#Scores supplied together
#[test]
fn a_test_outcome_takes_an_external_score_of_its_type_once_the_test_has_ended() {
    let mut sitting = Sitting::new(content(EXTERNALLY_SCORED, "", ""), 1);
    let one = |outcome, value| ("", outcome, value);
    assert_eq!(
        sitting.try_score(&[one("PU_STD", float(1.0))]),
        Err(TestInputError::NotEnded)
    );
    sitting = sitting.end();
    let ended = sitting.session.clone();
    assert_eq!(
        sitting.try_score(&[one("TOTAL", float(1.0))]),
        Err(TestInputError::NotExternallyScored(name("TOTAL")))
    );
    assert_eq!(
        sitting.try_score(&[one("PU_STD", float(1.0)), one("PK_STD", integer(1))]),
        Err(TestInputError::WrongType(name("PK_STD")))
    );
    assert_eq!(sitting.session, ended, "all are taken or none");
    assert_eq!(
        sitting.score("", "PU_STD", NULL).awaited(),
        ["PK_STD"],
        "NULL settles the outcome"
    );
}

/// qti/test-processing#Corrected table over an item that draws
#[test]
fn an_ended_test_is_evaluated_again_with_a_corrected_table_and_its_items_stay() {
    let drawing = item(
        &(integers(&["DRAWN"])
            + "<qti-response-processing>"
            + &set("DRAWN", r#"<qti-random-integer max="1000000"/>"#)
            + "</qti-response-processing>"),
    );
    let scored = |target: &str, further: &str| {
        let table = format!(
            r#"<qti-interpolation-table><qti-interpolation-table-entry source-value="1" target-value="{target}"/></qti-interpolation-table>"#
        );
        let rules = r#"<qti-lookup-outcome-value identifier="SCALED"><qti-number-presented/></qti-lookup-outcome-value>"#;
        let part = test_part(
            "P1",
            ["nonlinear", "individual"],
            &section("S1", &item_ref("I1", "")),
        );
        let test = whole(
            &(declared("integer", &["SCALED"], &table) + further),
            &part,
            rules,
            "",
        );
        built(test, &[("I1", drawing.clone())]).expect("the test is supported")
    };
    let level = declared(
        "string",
        &["LEVEL"],
        "<qti-default-value><qti-value>B1</qti-value></qti-default-value>",
    );
    let mut sitting = Sitting::new(scored("50", ""), 7).open("I1").end();
    let drawn = |sitting: &Sitting| {
        sitting
            .session
            .item_session(&sitting.content, &key("I1"))
            .expect("the test presents I1")
            .into_owned()
    };
    let before = drawn(&sitting);
    assert_eq!(sitting.outcome("SCALED"), integer(50));
    sitting.content = scored("57", &level);
    sitting
        .session
        .reevaluate_outcomes(&sitting.content, at(2_000))
        .expect("the content is the session's");
    assert_eq!(sitting.outcome("SCALED"), integer(57));
    assert_eq!(
        sitting.outcome("LEVEL"),
        VariableValue::Single(Single::String("B1".to_owned())),
        "an outcome declared anew"
    );
    assert_eq!(drawn(&sitting), before);
    assert_eq!(sitting.restored(), sitting.session);
}

/// A test of a choice, `I1`, and an essay of the category `written`, whose
/// `CONTENT` and `LANGUAGE` a person scores, and of the same essay again,
/// `UNOPENED`, with the outcomes `outcomes`, each with its base type.
fn with_essay(outcomes: &[(&str, &str)], rules: &str, feedback: &str) -> TestContent {
    let outcomes: String = outcomes
        .iter()
        .map(|(outcome, base_type)| declared(base_type, &[outcome], ""))
        .collect();
    let essay = item(
        r#"<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>
           <qti-outcome-declaration identifier="CONTENT" cardinality="single" base-type="float" normal-minimum="-5" normal-maximum="5" external-scored="human"/>
           <qti-outcome-declaration identifier="LANGUAGE" cardinality="single" base-type="float" normal-maximum="5" external-scored="human"/>
           <qti-item-body><qti-extended-text-interaction response-identifier="RESPONSE"/></qti-item-body>"#,
    );
    let written = item_ref("ESSAY", "").replace(" href", r#" category="written" href"#);
    let part = test_part(
        "P1",
        ["nonlinear", "individual"],
        &section(
            "S1",
            &[item_ref("I1", ""), written, item_ref("UNOPENED", "")].concat(),
        ),
    );
    let items = [
        ("I1", choice_item("I1")),
        ("ESSAY", essay.clone()),
        ("UNOPENED", essay),
    ];
    built(whole(&outcomes, &part, rules, feedback), &items).expect("the runtime runs the test")
}

/// A session whose candidate answered the choice rightly, for 1 point, and
/// opened the essay.
fn wrote(content: TestContent) -> Sitting {
    Sitting::new(content, 3).answer("I1", "B").open("ESSAY")
}

/// `READING`, the score of the choice, `WRITING`, that of the essay, their
/// sum, and whether it passes.
fn reading_and_writing() -> TestContent {
    let sum = format!("<qti-sum>{}{}</qti-sum>", read("READING"), read("WRITING"));
    let rules = [
        set("READING", &read("I1.SCORE")),
        set("WRITING", &read("ESSAY.CONTENT")),
        set("SCORE", &sum),
        set("PASS", &at_least("SCORE", "1")),
    ];
    with_essay(
        &[
            ("READING", "float"),
            ("WRITING", "float"),
            ("SCORE", "float"),
            ("PASS", "boolean"),
        ],
        &rules.concat(),
        "",
    )
}

/// The score of another outcome settles nothing that reads this one.
///
/// qti/test-processing#Essay beside a choice
/// qti/test-processing#Essay never attempted
#[test]
fn an_outcome_rests_on_the_awaited_scores_its_rules_read() {
    let sitting = wrote(reading_and_writing()).end();
    assert_eq!(sitting.unsettled(), ["WRITING", "SCORE", "PASS"]);
    let sitting = sitting.score("ESSAY", "LANGUAGE", float(4.0));
    assert_eq!(sitting.unsettled(), ["WRITING", "SCORE", "PASS"]);
    assert_eq!(
        sitting.score("ESSAY", "CONTENT", float(4.0)).unsettled(),
        [""; 0]
    );
    let unopened = Sitting::new(reading_and_writing(), 3)
        .answer("I1", "B")
        .end();
    assert_eq!(unopened.unsettled(), [""; 0], "an essay never attempted");
}

/// `WRITING`, `GRADE`, passed from 3 points of the essay, and `CHOICE`,
/// right for the choice, with `feedback`.
fn graded(feedback: &str) -> TestContent {
    let named = |outcome: &str, value: &str| set(outcome, &constant("identifier", value));
    let rules = [
        set("WRITING", &read("ESSAY.CONTENT")),
        when(&at_least("WRITING", "3"), &named("GRADE", "passed"), ""),
        when(&at_least("I1.SCORE", "1"), &named("CHOICE", "right"), ""),
    ];
    with_essay(
        &[
            ("WRITING", "float"),
            ("GRADE", "identifier"),
            ("CHOICE", "identifier"),
        ],
        &rules.concat(),
        feedback,
    )
}

/// `CHOICE`, which the choice decides, prints the essay's score, and `GRADE`
/// rests on it. A session that holds the current item alone reports the same.
///
/// qti/test-processing#Feedback that rests on an awaited score
#[test]
fn feedback_waits_for_the_score_that_shows_it_hides_it_or_is_printed_in_it() {
    for access in ["during", "atEnd"] {
        let feedback = [
            ("GRADE", "passed", "show", "You have passed"),
            ("GRADE", "passed", "hide", "You have not passed"),
            ("CHOICE", "right", "show", "Question 1 is right"),
            ("CHOICE", "right", "show", r#"Writing: <qti-printed-variable identifier="WRITING"/>"#),
        ]
        .map(|(outcome, value, show, text)| format!(r#"<qti-test-feedback access="{access}" outcome-identifier="{outcome}" show-hide="{show}" identifier="{value}"><qti-content-body><p>{text}</p></qti-content-body></qti-test-feedback>"#));
        let mut sitting = wrote(graded(&feedback.concat()))
            .submit("I1")
            .submit("ESSAY");
        if access == "atEnd" {
            sitting = sitting.end();
        }
        let texts = |session: &TestSession, content: &TestContent| -> Vec<String> {
            let of = |xml: String| {
                xml.split('<')
                    .filter_map(|piece| piece.split_once('>'))
                    .map(|(_, text)| text.trim())
                    .collect()
            };
            session
                .feedback(content)
                .iter()
                .map(|feedback| of(feedback.to_xml()))
                .collect()
        };
        let Sitting { content, session } = &sitting;
        assert_eq!(texts(session, content), ["Question 1 is right"], "{access}");
        let at_essay = TestSession::restore(
            content,
            &held(&session.save(), &[1]),
            Restored::Held(&plan(session, content)),
        );
        assert_eq!(
            texts(&at_essay.expect("the current item is held"), content),
            ["Question 1 is right"],
            "{access}"
        );
        let scored = sitting.score("ESSAY", "CONTENT", float(4.0));
        assert_eq!(
            texts(&scored.session, &scored.content),
            ["You have passed", "Question 1 is right", "Writing: 4"],
            "{access}"
        );
    }
}

/// The rubric block that holds the XML `held`, as `session` presents it.
fn presented(session: &TestSession, held: &str) -> TestRubricBlock {
    let block = format!(r#"<qti-rubric-block view="candidate">{held}</qti-rubric-block>"#);
    let text = section("S2", &(block + &item_ref("I2", ""))).replacen(
        ' ',
        r#" xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" "#,
        1,
    );
    let mut block = AssessmentSection::read(&text)
        .expect("the section reads")
        .rubric_blocks[0]
        .clone();
    session.present_rubric_block(&mut block);
    block
}

/// qti/test-processing#Points so far
/// qti/test-processing#Points inside a sentence
/// qti/test-processing#Points of an essay still to be scored
#[test]
fn a_rubric_block_prints_an_outcome_as_it_is_once_it_rests_on_no_awaited_score() {
    let read_in = |sitting: &Sitting, outcome: &str| {
        let printed = format!(r#"<qti-printed-variable identifier="{outcome}"/>"#);
        let [after, inside] = [
            format!("<qti-content-body>Points so far: </qti-content-body>{printed}"),
            format!("<qti-content-body><p>Points so far: {printed} of 10.</p></qti-content-body>"),
        ]
        .map(|held| FlowStatic::write_all(&presented(&sitting.session, &held).content_body));
        assert_eq!(inside, format!("<p>{after} of 10.</p>"));
        after
    };
    assert_eq!(
        read_in(&Sitting::new(reading_and_writing(), 3), "READING"),
        "Points so far: 0"
    );
    let sitting = wrote(reading_and_writing()).end();
    assert_eq!(read_in(&sitting, "READING"), "Points so far: 1");
    assert_eq!(read_in(&sitting, "WRITING"), "Points so far: ");
    assert_eq!(
        read_in(&sitting.score("ESSAY", "CONTENT", float(4.0)), "WRITING"),
        "Points so far: 4"
    );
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
    let all = [
        "You have passed.",
        "You have failed.",
        "Question 1 is right.",
        "The essay has 4 points.",
        "The essay has",
        "Try again.",
        "Passed, spoken.",
        "Failed, spoken.",
    ];
    all.into_iter()
        .filter(|sentence| xml.contains(sentence))
        .collect()
}

/// qti/test-processing#Two verdicts in one feedback
/// qti/test-processing#Verdict in a rubric block
/// qti/test-processing#Card of a verdict that is not shown
/// qti/test-processing#Verdict that rests on an awaited score
#[test]
fn feedback_inside_test_feedback_and_a_rubric_block_is_given_as_the_outcomes_show_it() {
    let feedback = format!(
        r#"<qti-test-feedback access="atEnd" outcome-identifier="CHOICE" show-hide="show" identifier="right">{VERDICTS}</qti-test-feedback>"#
    );
    let begun = Sitting::new(graded(&feedback), 3);
    assert_eq!(
        sentences(&presented(&begun.session, VERDICTS).to_xml()),
        [
            "You have failed.",
            "Question 1 is right.",
            "Try again.",
            "Failed, spoken."
        ]
    );
    let told = |sitting: &Sitting| {
        let feedback = sitting.session.feedback(&sitting.content);
        assert_eq!(feedback.len(), 1, "CHOICE shows the one feedback");
        let told = sentences(&feedback[0].to_xml());
        assert_eq!(
            sentences(&presented(&sitting.session, VERDICTS).to_xml()),
            told
        );
        told
    };
    let sitting = wrote(graded(&feedback)).end();
    assert_eq!(told(&sitting), ["Question 1 is right."]);
    let scored = sitting.score("ESSAY", "CONTENT", float(4.0));
    assert_eq!(
        told(&scored),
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
/// qti/test-processing#Marks of an item that may be tried again
#[test]
fn an_outcome_rests_on_the_awaited_scores_that_an_item_adds_to_its_own() {
    let added = "outcomes-after-end/marks-added-by-the-item";
    let ended = Sitting::new(test_with(added, |test| test), 1)
        .open("I1")
        .end();
    assert_eq!(ended.unsettled(), ["SCORE"]);
    let marked = ended.score("I1", "CONTENT", float(1.0));
    assert_eq!(marked.unsettled(), ["SCORE"]);
    assert_eq!(
        marked.score("I1", "LANGUAGE", float(1.0)).unsettled(),
        [""; 0]
    );
    let twice = test_with(added, |test| {
        test.replace(
            "<qti-assessment-section ",
            r#"<qti-item-session-control max-attempts="2"/><qti-assessment-section "#,
        )
    });
    assert_eq!(
        Sitting::new(twice, 1).open("I1").submit("I1").unsettled(),
        ["SCORE"],
        "a further attempt is allowed"
    );
}

/// qti/test-processing#Choice whose processing stopped
/// qti/test-processing#Outcome processing that stopped
#[test]
fn an_outcome_rests_on_processing_that_stopped() {
    let mut sitting = Sitting::new(reading_and_writing(), 3)
        .answer("I1", "B")
        .end();
    let form = sitting.session.save();
    let mut stopped = form.clone();
    let choice = stopped
        .items
        .get_mut(&0)
        .and_then(|item| item.session.as_mut());
    choice.expect("the choice is saved")["state"]["stoppedProcessing"] =
        json!("responseProcessing");
    let restore = |form, content: &TestContent| {
        TestSession::restore(content, form, Restored::All).expect("the form restores")
    };
    sitting.session = restore(&stopped, &sitting.content);
    sitting.try_score(&[]).expect("no score is refused");
    assert_eq!(sitting.unsettled(), ["READING", "SCORE", "PASS"]);
    let mut stopped = form;
    stopped.test["state"]["outcomeProcessingStopped"] = json!(true);
    sitting.session = restore(&stopped, &sitting.content);
    assert_eq!(sitting.unsettled(), ["READING", "WRITING", "SCORE", "PASS"]);
}

/// Which outcomes rest on the awaited scores of the essay, for each way the
/// rules may read them.
///
/// qti/test-processing#Values that the least and the greatest score share
/// qti/test-processing#Score below the one it starts with
/// qti/test-processing#Scores read across the items of a category
/// qti/test-processing#Awaited score that decides which rules run
/// qti/test-processing#Outcome set again from settled values
#[test]
fn an_outcome_rests_on_a_score_that_may_change_it() {
    let [content, language] = ["ESSAY.CONTENT", "ESSAY.LANGUAGE"].map(read);
    let one = |outcome: &str| set(outcome, &constant("float", "1"));
    let total = |variable: &str, category: &str| {
        format!(
            r#"<qti-sum><qti-test-variables variable-identifier="{variable}" {category}/></qti-sum>"#
        )
    };
    let floats = ["A", "B", "C", "D"].map(|outcome| (outcome, "float"));
    let outcomes = [&floats[..], &[("P", "boolean")]].concat();
    let passed = at_least("ESSAY.CONTENT", "3");
    let exit = "<qti-exit-test/>";
    let below_four = format!("<qti-lt>{language}{}</qti-lt>", constant("float", "4"));
    let is_three = format!(
        r#"<qti-equal tolerance-mode="exact">{language}{}</qti-equal>"#,
        constant("float", "3")
    );
    for (why, rules, resting) in [
        (
            "both at 0 as both at 5",
            vec![set(
                "A",
                &format!("<qti-subtract>{content}{language}</qti-subtract>"),
            )],
            vec!["A"],
        ),
        (
            "in the middle",
            vec![set(
                "P",
                &format!(
                    "<qti-and>{}{below_four}</qti-and>",
                    at_least("ESSAY.LANGUAGE", "2")
                ),
            )],
            vec!["P"],
        ),
        (
            "missed at -1 alone",
            vec![set("P", &at_least("ESSAY.CONTENT", "0"))],
            vec!["P"],
        ),
        ("at neither bound", vec![set("P", &is_three)], vec!["P"]),
        (
            "of the category",
            vec![set("A", &total("CONTENT", r#"include-category="written""#))],
            vec!["A"],
        ),
        (
            "of no category",
            vec![set("A", &total("CONTENT", r#"exclude-category="written""#))],
            vec![],
        ),
        ("of the choice", vec![set("A", &total("SCORE", ""))], vec![]),
        (
            "set in either branch, before, and after",
            vec![one("A"), when(&passed, &one("B"), &one("C")), one("D")],
            vec!["B", "C"],
        ),
        (
            "in a branch left out",
            vec![when(
                &at_least("I1.SCORE", "1"),
                &one("A"),
                &set("B", &content),
            )],
            vec![],
        ),
        (
            "after a rule that may stop",
            vec![one("A"), when(&passed, exit, ""), one("D")],
            vec!["D"],
        ),
        (
            "after one within another",
            vec![
                one("A"),
                when(&passed, &when(&passed, exit, ""), ""),
                one("D"),
            ],
            vec!["D"],
        ),
        (
            "after one sure to stop",
            vec![exit.to_owned(), set("D", &content)],
            vec![],
        ),
        ("set again", vec![set("A", &content), one("A")], vec![]),
    ] {
        assert_eq!(
            wrote(with_essay(&outcomes, &rules.concat(), ""))
                .end()
                .unsettled(),
            resting,
            "{why}"
        );
    }
}

#[test]
fn a_level_looked_up_from_an_awaited_score_rests_on_it() {
    let table = r#"<qti-interpolation-table><qti-interpolation-table-entry source-value="500" target-value="2"/></qti-interpolation-table>"#;
    let rule = format!(
        r#"<qti-lookup-outcome-value identifier="LEVEL">{}</qti-lookup-outcome-value>"#,
        read("PU_STD")
    );
    let content = content(
        &(EXTERNALLY_SCORED.to_owned() + &declared("integer", &["LEVEL"], table)),
        "",
        &rule,
    );
    assert_eq!(
        unanswered(content).unsettled(),
        ["PU_STD", "PK_STD", "LEVEL"]
    );
}

/// The score of the essay decides whether `BONUS` is drawn, and so whether
/// `DRAWN` is the first number drawn or the second.
///
/// qti/test-processing#Number drawn while a score is awaited
#[test]
fn an_outcome_drawn_at_random_rests_on_a_score_that_decides_what_is_drawn_before_it() {
    let draw = |outcome| set(outcome, r#"<qti-random-float min="0" max="1"/>"#);
    let rules = when(&at_least("ESSAY.CONTENT", "3"), &draw("BONUS"), "") + &draw("DRAWN");
    let content = with_essay(&[("BONUS", "float"), ("DRAWN", "float")], &rules, "");
    assert_eq!(
        Sitting::new(content.clone(), 3)
            .answer("I1", "B")
            .end()
            .unsettled(),
        [""; 0]
    );
    let sitting = wrote(content).end();
    assert_eq!(sitting.unsettled(), ["BONUS", "DRAWN"]);
    let awaiting = sitting.outcome("DRAWN");
    assert_ne!(
        sitting
            .score("ESSAY", "CONTENT", float(4.0))
            .outcome("DRAWN"),
        awaiting
    );
}

/// A number computed from the scores of the items of [`with_essay`] and its
/// outcomes `A`, `B`, and `C`.
fn number() -> impl Strategy<Value = String> {
    let variables = [
        "I1.SCORE",
        "ESSAY.CONTENT",
        "ESSAY.LANGUAGE",
        "UNOPENED.CONTENT",
        "A",
        "B",
        "C",
    ];
    let leaf = prop_oneof![
        2 => prop::sample::select(vec!["-1", "0", "1", "2"]).prop_map(|value| constant("float", value)),
        6 => prop::sample::select(variables.to_vec()).prop_map(read),
        1 => prop::sample::select(vec!["SCORE", "CONTENT"]).prop_map(|variable| format!(
            r#"<qti-sum><qti-test-variables variable-identifier="{variable}"/></qti-sum>"#
        )),
    ];
    leaf.prop_recursive(2, 6, 2, |operand| {
        let operator =
            prop::sample::select(vec!["sum", "product", "min", "max", "subtract", "divide"]);
        (operator, operand.clone(), operand).prop_map(|(operator, one, other)| {
            format!("<qti-{operator}>{one}{other}</qti-{operator}>")
        })
    })
}

/// A condition on such numbers.
fn truth() -> impl Strategy<Value = String> {
    let leaf = prop_oneof![
        3 => (prop::sample::select(vec!["gte", "lt"]), number(), number()).prop_map(|(operator, one, other)| format!("<qti-{operator}>{one}{other}</qti-{operator}>")),
        1 => number().prop_map(|number| format!("<qti-is-null>{number}</qti-is-null>")),
    ];
    leaf.prop_recursive(1, 3, 2, |held| {
        prop_oneof![
            held.clone()
                .prop_map(|held| format!("<qti-not>{held}</qti-not>")),
            (prop::sample::select(vec!["and", "or"]), held.clone(), held).prop_map(
                |(operator, one, other)| format!("<qti-{operator}>{one}{other}</qti-{operator}>")
            ),
        ]
    })
}

/// Outcome rules that set `A`, `B`, and `C`, some of them under a condition.
fn outcome_rules() -> impl Strategy<Value = String> {
    let rule = prop_oneof![
        12 => (prop::sample::select(vec!["A", "B", "C"]), number()).prop_map(|(outcome, number)| set(outcome, &number)),
        1 => Just("<qti-exit-test/>".to_owned()),
    ];
    let rule = rule.prop_recursive(2, 12, 6, |rule| {
        let rules = prop::collection::vec(rule, 0..4)
            .prop_map(|rules| rules.concat())
            .boxed();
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
        let ended = wrote(with_essay(&[("A", "float"), ("B", "float"), ("C", "float")], &rules, "")).end();
        let settled: Vec<_> = ["A", "B", "C"].into_iter().filter(|outcome| !ended.unsettled().contains(outcome)).collect();
        let before: Vec<_> = settled.iter().map(|outcome| ended.outcome(outcome)).collect();
        let scored = ended.score("ESSAY", "CONTENT", float(content_score)).score("ESSAY", "LANGUAGE", float(language_score));
        let after: Vec<_> = settled.iter().map(|outcome| scored.outcome(outcome)).collect();
        prop_assert_eq!(after, before, "{:?} are settled", settled);
    }
}

/// qti/item-processing#Outcome processing without an end in sight
///
/// The test of interpretation INT-054 of the conformance suite.
#[test]
fn a_run_of_outcome_processing_that_spends_its_work_sets_nothing_and_keeps_an_external_score() {
    let long = constant("string", &"a".repeat(2_000));
    let repeated = format!(
        r#"<qti-container-size><qti-repeat number-repeats="65536"><qti-pattern-match pattern="(a{{1,999}})*b">{long}</qti-pattern-match></qti-repeat></qti-container-size>"#
    );
    let essay = integers(&["ESSAY"]).replace("base-type", r#"external-scored="human" base-type"#);
    let rules = set("TOTAL", &constant("integer", "1")) + &set("SCORE", &repeated);
    let begun = Sitting::new(
        content(&(integers(&["TOTAL", "SCORE"]) + &essay), "", &rules),
        7,
    );
    let random = begun.session.save_test()["state"]["random"].clone();
    let sitting = begun.end().score("", "ESSAY", integer(4));
    assert!(sitting.session.outcome_processing_stopped());
    assert_eq!(sitting.outcome("TOTAL"), integer(0), "the first rule's");
    assert_eq!(sitting.outcome("ESSAY"), integer(4));
    assert_eq!(sitting.session.save_test()["state"]["random"], random);
    assert_eq!(sitting.restored(), sitting.session);
}
