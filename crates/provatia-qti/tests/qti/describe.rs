//! Descriptions of documents: the outcomes, interactions, and adaptive
//! sections of items, tests, section documents, and shared stimuli, with
//! the documents they refer to.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use provatia_qti::{
    AdaptiveSection, AssessmentItem, AssessmentSection, AssessmentStimulus, AssessmentTest,
    BaseType, Cardinality, ContextVariable, Cost, Description, DocumentKind, ExternalScored,
    Identifier, InteractionKind, ItemInTest, NavigationMode, PartStructure, Penalty,
    SectionStructure, SectionsDescription, SubmissionMode, TestStructure, TimeLimitsDescription,
    View, Views,
};

use crate::support;

/// The description of an item whose body holds `body`, binding the
/// response `RESPONSE` of base type `base_type`.
fn item(identifier: &str, base_type: &str, body: &str) -> Description {
    AssessmentItem::read(&format!(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="{identifier}" title="{identifier}" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="{base_type}"/>
  <qti-item-body>{body}</qti-item-body>
</qti-assessment-item>"#
    ))
    .expect("the item reads")
    .describe()
}

/// What the sections of the test `description` describes hold.
fn sections(description: &Description) -> &SectionsDescription {
    let DocumentKind::Test(sections, _) = &description.kind else {
        panic!("a test is described")
    };
    sections
}

/// The test parts and sections of the test `description` describes.
fn structure(description: &Description) -> &TestStructure {
    let DocumentKind::Test(_, structure) = &description.kind else {
        panic!("a test is described")
    };
    structure
}

/// The item references `count`, numbered from `first`.
fn item_refs(first: usize, count: usize) -> String {
    (first..first + count).fold(String::new(), |mut references, number| {
        let _ = write!(
            references,
            r#"<qti-assessment-item-ref identifier="I{number}" href="items/{number}.xml"/>"#
        );
        references
    })
}

/// The identifiers of the item references [`item_refs`] writes.
fn identifiers(first: usize, count: usize) -> Vec<Identifier> {
    (first..first + count)
        .map(|number| format!("I{number}").parse().expect("an identifier"))
        .collect()
}

/// That of items whose documents are not given.
const NOT_GIVEN: Option<Penalty> = Some(Penalty {
    wrong_answer: Cost::NotShown,
    no_answer: Cost::NotShown,
});

/// What a test says that takes points for each wrong answer.
const BOTH_TAKE: Option<Penalty> = Some(Penalty {
    wrong_answer: Cost::NotShown,
    no_answer: Cost::Points,
});

/// A section at `depth` without a time limit of its own, holding
/// `count` item references numbered from `first`, whose items are not given.
fn untimed(
    identifier: &'static str,
    depth: usize,
    (first, count): (usize, usize),
) -> SectionStructure {
    SectionStructure {
        depth,
        identifier: Identifier::from_static(identifier),
        title: identifier.to_owned(),
        visible: true,
        time_limits: TimeLimitsDescription::default(),
        item_references: identifiers(first, count),
        presented: None,
        penalty: NOT_GIVEN,
    }
}

/// qti/content-inspection#One part of three sections
#[test]
fn a_part_of_three_sections_is_described_with_its_limit_and_their_items() {
    let section = |identifier: &str, first: usize, count: usize| {
        format!(
            r#"<qti-assessment-section identifier="{identifier}" title="{identifier}" visible="true">{}</qti-assessment-section>"#,
            item_refs(first, count)
        )
    };
    let test = AssessmentTest::read(&format!(
        r#"<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="skd" title="SKD">
  <qti-test-part identifier="SKD" navigation-mode="nonlinear" submission-mode="individual">
    <qti-time-limits max-time="6000"/>{}{}{}
  </qti-test-part>
</qti-assessment-test>"#,
        section("TWK", 1, 30),
        section("TIU", 31, 35),
        section("TKP", 66, 45),
    ))
    .expect("the test reads");
    let description = test.describe(|_, _| None, |_, _| None);
    assert_eq!(
        structure(&description),
        &TestStructure {
            time_limits: TimeLimitsDescription::default(),
            shows_solutions: false,
            penalty: None,
            parts: vec![PartStructure {
                identifier: Identifier::from_static("SKD"),
                title: None,
                navigation_mode: NavigationMode::Nonlinear,
                submission_mode: SubmissionMode::Individual,
                time_limits: TimeLimitsDescription {
                    minimum_seconds: None,
                    maximum_seconds: Some(6000.0),
                },
                chosen_by: None,
                sections: vec![
                    untimed("TWK", 0, (1, 30)),
                    untimed("TIU", 0, (31, 35)),
                    untimed("TKP", 0, (66, 45)),
                ],
            }],
        }
    );
}

/// qti/content-inspection#Section that selects
#[test]
fn a_section_that_selects_is_described_with_what_it_holds_and_presents() {
    let selecting = AssessmentSection::read(&format!(
        r#"<qti-assessment-section xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="PM" title="Penalaran Matematika" visible="true"><qti-time-limits min-time="60" max-time="2550"/><qti-selection select="20"/><qti-assessment-section identifier="INNER" title="INNER" visible="false">{}</qti-assessment-section>{}</qti-assessment-section>"#,
        item_refs(1, 2),
        item_refs(3, 40),
    ))
    .expect("the section document reads");
    let test = test(
        r#"<qti-assessment-section-ref identifier="R1" href="pm.xml"/><qti-assessment-section-ref identifier="R2" href="missing.xml"/>"#,
    );
    let description = test.describe(
        |_, _| None,
        |_, href| (href == "pm.xml").then_some(("pm.xml", &selecting)),
    );
    let described = SectionStructure {
        depth: 0,
        identifier: Identifier::from_static("PM"),
        title: "Penalaran Matematika".to_owned(),
        visible: true,
        time_limits: TimeLimitsDescription {
            minimum_seconds: Some(60.0),
            maximum_seconds: Some(2550.0),
        },
        item_references: identifiers(3, 40),
        presented: Some(20),
        penalty: NOT_GIVEN,
    };
    let inner = SectionStructure {
        visible: false,
        ..untimed("INNER", 1, (1, 2))
    };
    assert_eq!(
        structure(&description).parts[0].sections,
        [described, inner],
        "a section document that is not given is left out"
    );
}

/// qti/content-inspection#Section in which a wrong answer costs points
/// qti/content-inspection#Section that also holds rules that do not show their cost
#[test]
fn a_section_says_that_a_wrong_answer_to_an_item_it_holds_itself_takes_points() {
    let item = |wrong: &str| {
        AssessmentItem::read(&format!(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="t" time-dependent="false"><qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"><qti-mapping default-value="{wrong}"><qti-map-entry map-key="A" mapped-value="4"/></qti-mapping></qti-response-declaration><qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/><qti-response-processing template="https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/map_response.xml"/></qti-assessment-item>"#
        ))
        .expect("the item reads")
        .describe()
    };
    let (costing, plain) = (item("-1"), item("0"));
    let unsparing = Description {
        kind: DocumentKind::Item(ItemInTest {
            questions: 1,
            penalty: NOT_GIVEN,
            below_0: Vec::new(),
        }),
        ..costing.clone()
    };
    let section = |identifier: &str, held: &str| {
        format!(
            r#"<qti-assessment-section identifier="{identifier}" title="{identifier}" visible="true">{held}</qti-assessment-section>"#
        )
    };
    let outer = section("INNER", &item_refs(1, 1)) + &item_refs(2, 1);
    let last = section("LAST", &item_refs(3, 3)) + &section("MISSING", &item_refs(6, 1));
    let test = test(&(section("OUTER", &outer) + &last));
    let description = test.describe(
        |_, href| match href {
            "items/1.xml" | "items/3.xml" => Some(&costing),
            "items/4.xml" => Some(&unsparing),
            "items/6.xml" => None,
            _ => Some(&plain),
        },
        |_, _| None,
    );
    let sections = structure(&description).parts[0].sections.iter();
    let penalties = sections.map(|section| (section.identifier.as_str(), section.penalty));
    let shown = Some(Penalty {
        wrong_answer: Cost::Points,
        no_answer: Cost::Nothing,
    });
    assert_eq!(
        penalties.collect::<Vec<_>>(),
        [
            ("OUTER", None),
            ("INNER", shown),
            ("LAST", NOT_GIVEN),
            ("MISSING", NOT_GIVEN),
        ]
    );
}

/// qti/content-inspection#Quarter of a point for each wrong answer
/// qti/content-inspection#Points of a test taken by its own rules
/// qti/content-inspection#Number taken whatever the answers
#[test]
fn a_test_says_that_its_own_rules_may_take_points_for_a_wrong_answer() {
    const NUMBER_WRONG: &str = "<qti-number-incorrect/>";
    let sum = |outcome: &str| {
        format!(r#"<qti-sum><qti-test-variables variable-identifier="{outcome}"/></qti-sum>"#)
    };
    let number =
        |number: &str| format!(r#"<qti-base-value base-type="float">{number}</qti-base-value>"#);
    let scores = &sum("SCORE");
    let less = |taken: &str| format!("<qti-subtract>{scores}{taken}</qti-subtract>");
    let times = |factor: &str| {
        format!(
            "<qti-product>{}{NUMBER_WRONG}</qti-product>",
            number(factor)
        )
    };
    let weighed = |weight: &str| {
        format!(
            r#"<qti-assessment-item-ref identifier="W" href="w.xml"><qti-weight identifier="COST" value="{weight}"/></qti-assessment-item-ref>"#
        )
    };
    let penalty = |no_answer| {
        Some(Penalty {
            wrong_answer: Cost::NotShown,
            no_answer,
        })
    };
    for (items, score, expected) in [
        (String::new(), less(&times("0.25")), penalty(Cost::Points)),
        (
            String::new(),
            format!("<qti-sum>{scores}{}</qti-sum>", times("-0.25")),
            penalty(Cost::Points),
        ),
        (
            weighed("-0.25"),
            format!("<qti-integer-to-float>{NUMBER_WRONG}</qti-integer-to-float>"),
            penalty(Cost::NotShown),
        ),
        (String::new(), less(&sum("WRONG")), penalty(Cost::NotShown)),
        (weighed("-0.25"), scores.clone(), penalty(Cost::NotShown)),
        (String::new(), less(&number("-10")), penalty(Cost::NotShown)),
        (String::new(), less(&number("10")), None),
        (weighed("0.25"), scores.clone(), None),
        (
            String::new(),
            format!("<qti-integer-to-float>{NUMBER_WRONG}</qti-integer-to-float>"),
            penalty(Cost::NotShown),
        ),
    ] {
        let section = format!(
            r#"<qti-assessment-section identifier="S" title="S" visible="true">{}{items}</qti-assessment-section>"#,
            item_refs(1, 1)
        );
        let test = AssessmentTest::read(&format!(
            r#"<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="t" title="t"><qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/><qti-test-part identifier="P" navigation-mode="linear" submission-mode="individual">{section}</qti-test-part><qti-outcome-processing><qti-set-outcome-value identifier="SCORE">{score}</qti-set-outcome-value></qti-outcome-processing></qti-assessment-test>"#
        ))
        .expect("the test reads");
        let description = test.describe(|_, _| None, |_, _| None);
        assert_eq!(structure(&description).penalty, expected, "{items} {score}");
    }
}

/// The item gives the right answer 4 points in `SCORE`, and a wrong one what is
/// said in `PENALTY`, which `RAW` takes over. A second item, `I2`, takes nothing.
///
/// qti/content-inspection#Points taken in another outcome
/// qti/content-inspection#Points taken in an outcome of several names
/// qti/content-inspection#Points taken in an outcome of another item
#[test]
fn a_test_that_counts_another_outcome_of_an_item_may_take_points_where_that_is_below_0() {
    let number =
        |number: &str| format!(r#"<qti-base-value base-type="float">{number}</qti-base-value>"#);
    let set = |outcome: &str, value: &str| {
        format!(r#"<qti-set-outcome-value identifier="{outcome}">{value}</qti-set-outcome-value>"#)
    };
    let item = |wrong: &str| {
        let outcomes = ["SCORE", "PENALTY", "RAW", "MAXSCORE"].map(|outcome| {
            format!(
                r#"<qti-outcome-declaration identifier="{outcome}" cardinality="single" base-type="float"/>"#
            )
        });
        let judged = [
            (set("SCORE", &number("4")), set("SCORE", &number("0"))),
            (set("PENALTY", &number("0")), set("PENALTY", &number(wrong))),
        ]
        .map(|(right, wrong)| {
            format!(
                r#"<qti-response-condition><qti-response-if><qti-match><qti-variable identifier="RESPONSE"/><qti-correct identifier="RESPONSE"/></qti-match>{right}</qti-response-if><qti-response-else>{wrong}</qti-response-else></qti-response-condition>"#
            )
        });
        let raw = set("RAW", r#"<qti-variable identifier="PENALTY"/>"#);
        let most = set("MAXSCORE", &number("4"));
        AssessmentItem::read(&format!(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="t" time-dependent="false"><qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"><qti-correct-response><qti-value>A</qti-value></qti-correct-response></qti-response-declaration>{}<qti-response-processing>{}{raw}{most}</qti-response-processing></qti-assessment-item>"#,
            outcomes.concat(),
            judged.concat()
        ))
        .expect("the item reads")
        .describe()
    };
    let (taking, sparing) = (&item("-1"), &item("0"));
    let of_each =
        |outcome: &str| format!(r#"<qti-test-variables variable-identifier="{outcome}"/>"#);
    let of_one = |variable: &str| format!(r#"<qti-variable identifier="{variable}"/>"#);
    let named = |outcome: &str, name: &str| {
        format!(
            r#"<qti-variable-mapping source-identifier="{outcome}" target-identifier="{name}"/>"#
        )
    };
    let renamed = &named("PENALTY", "COST");
    let of_two_names = &(renamed.clone() + &named("PENALTY", "LOSS"));
    let replaced = &named("MAXSCORE", "PENALTY");
    let contested = &(named("MAXSCORE", "COST") + renamed);
    for (item, mapping, counted, expected) in [
        (taking, "", of_each("PENALTY"), NOT_GIVEN),
        (taking, "", of_one("I1.PENALTY"), NOT_GIVEN),
        (taking, "", of_one("I1.1.PENALTY"), NOT_GIVEN),
        (taking, "", of_one("I2.PENALTY"), None),
        (taking, renamed, of_one("I1.COST"), NOT_GIVEN),
        (taking, "", of_each("RAW"), NOT_GIVEN),
        (taking, renamed, of_each("COST"), NOT_GIVEN),
        (taking, renamed, of_each("PENALTY"), NOT_GIVEN),
        (taking, of_two_names, of_each("COST"), NOT_GIVEN),
        (taking, of_two_names, of_each("LOSS"), NOT_GIVEN),
        (taking, replaced, of_each("PENALTY"), None),
        (taking, contested, of_each("COST"), None),
        (taking, "", of_each("MAXSCORE"), None),
        (taking, "", String::new(), None),
        (sparing, "", of_each("PENALTY"), None),
        (sparing, "", of_each("RAW"), None),
    ] {
        let test = AssessmentTest::read(&format!(
            r#"<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="t" title="t"><qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/><qti-test-part identifier="P" navigation-mode="linear" submission-mode="individual"><qti-assessment-section identifier="S" title="S" visible="true"><qti-assessment-item-ref identifier="I1" href="i.xml">{mapping}</qti-assessment-item-ref><qti-assessment-item-ref identifier="I2" href="sparing.xml"/></qti-assessment-section></qti-test-part><qti-outcome-processing>{}</qti-outcome-processing></qti-assessment-test>"#,
            set("SCORE", &format!("<qti-sum>{}{counted}</qti-sum>", of_each("SCORE")))
        ))
        .expect("the test reads");
        let description = test.describe(
            |_, href| Some(if href == "i.xml" { item } else { sparing }),
            |_, _| None,
        );
        let structure = structure(&description);
        let of_item = structure.parts[0].sections[0].penalty;
        assert_eq!(
            (structure.penalty, of_item),
            (expected, None),
            "{mapping} {counted}"
        );
    }
}

/// What the rules of a test hold is told also where an outcome of it begins
/// below 0.
#[test]
fn a_test_that_multiplies_by_an_outcome_that_begins_below_0_may_take_points() {
    let read = |begins: &str, by: &str| {
        let test = AssessmentTest::read(&format!(
            r#"<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="t" title="t"><qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/><qti-outcome-declaration identifier="FACTOR" cardinality="single" base-type="float"><qti-default-value><qti-value>{begins}</qti-value></qti-default-value></qti-outcome-declaration><qti-test-part identifier="P" navigation-mode="linear" submission-mode="individual"><qti-assessment-section identifier="S" title="S" visible="true">{}</qti-assessment-section></qti-test-part><qti-outcome-processing><qti-set-outcome-value identifier="SCORE"><qti-product><{by} identifier="FACTOR"/><qti-sum><qti-test-variables variable-identifier="WRONG"/></qti-sum></qti-product></qti-set-outcome-value></qti-outcome-processing></qti-assessment-test>"#,
            item_refs(1, 1)
        ))
        .expect("the test reads");
        structure(&test.describe(|_, _| None, |_, _| None)).penalty
    };
    for by in ["qti-variable", "qti-default"] {
        assert_eq!(
            (read("-0.25", by), read("0.25", by)),
            (NOT_GIVEN, None),
            "{by}"
        );
    }
}

/// The rule that sets the outcome `outcome` of a test to `value`.
fn set_outcome(outcome: &str, value: &str) -> String {
    format!(r#"<qti-set-outcome-value identifier="{outcome}">{value}</qti-set-outcome-value>"#)
}

/// The rule that gives a test its right answers as a share of `of`.
fn share_of(of: &str) -> String {
    set_outcome("SCORE", &right_by(of))
}

/// The right answers divided by `of`.
fn right_by(of: &str) -> String {
    format!("<qti-divide><qti-number-correct/>{of}</qti-divide>")
}

/// The rule that evaluates `rules` where `count` is more than 0.
fn where_any(count: &str, rules: &str) -> String {
    format!(
        r#"<qti-outcome-condition><qti-outcome-if><qti-gt>{count}<qti-base-value base-type="integer">0</qti-base-value></qti-gt>{rules}</qti-outcome-if></qti-outcome-condition>"#
    )
}

/// What the description of a test of two items, each described as `item`, says
/// that its `rules` take, `table` being the lookup table of its `SCORE`.
fn penalty_by(rules: &str, table: &str, item: &Description) -> Option<Penalty> {
    let test = AssessmentTest::read(&format!(
        r#"<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="t" title="t"><qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float">{table}</qti-outcome-declaration><qti-outcome-declaration identifier="COUNT" cardinality="single" base-type="integer"/><qti-outcome-declaration identifier="SHARE" cardinality="single" base-type="float"/><qti-test-part identifier="P" navigation-mode="linear" submission-mode="individual"><qti-assessment-section identifier="S" title="S" visible="true">{}</qti-assessment-section></qti-test-part><qti-outcome-processing>{rules}</qti-outcome-processing></qti-assessment-test>"#,
        item_refs(1, 2)
    ))
    .expect("the test reads");
    let description = test.describe(|_, _| Some(item), |_, _| None);
    structure(&description).penalty
}

/// An item whose mappings give a wrong answer `given`.
fn item_that_maps(given: &str) -> Description {
    AssessmentItem::read(&format!(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="t" time-dependent="false"><qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"><qti-mapping default-value="{given}"><qti-map-entry map-key="A" mapped-value="1"/></qti-mapping></qti-response-declaration><qti-response-declaration identifier="PLACE" cardinality="single" base-type="point"><qti-area-mapping default-value="{given}"><qti-area-map-entry shape="rect" coords="0,0,9,9" mapped-value="1"/></qti-area-mapping></qti-response-declaration></qti-assessment-item>"#
    ))
    .expect("the item reads")
    .describe()
}

/// qti/content-inspection#Share of the questions answered
/// qti/content-inspection#Share of the questions attempted
/// qti/content-inspection#Share of all questions
/// qti/content-inspection#Response that a test maps
#[test]
fn a_test_that_divides_by_the_answers_or_maps_them_may_take_points() {
    const ANSWERED: &str = "<qti-number-responded/>";
    let share_of_count =
        set_outcome("COUNT", ANSWERED) + &share_of(r#"<qti-variable identifier="COUNT"/>"#);
    let share_of_whole = set_outcome(
        "SCORE",
        &format!(
            "<qti-integer-to-float><qti-integer-divide><qti-number-correct/>{ANSWERED}</qti-integer-divide></qti-integer-to-float>"
        ),
    );
    let mapped = |by: &str, response: &str| {
        let each = ["I1", "I2"].map(|item| format!(r#"<{by} identifier="{item}.{response}"/>"#));
        set_outcome("SCORE", &format!("<qti-sum>{}</qti-sum>", each.concat()))
    };
    let (taking, sparing) = (&item_that_maps("-1"), &item_that_maps("0"));
    let by_options = &mapped("qti-map-response", "RESPONSE");
    let by_areas = &mapped("qti-map-response-point", "PLACE");
    for (item, rules, expected) in [
        (sparing, &share_of(ANSWERED), NOT_GIVEN),
        (sparing, &share_of("<qti-number-presented/>"), BOTH_TAKE),
        (sparing, &share_of_whole, NOT_GIVEN),
        (sparing, &share_of_count, NOT_GIVEN),
        (sparing, &share_of("<qti-number-selected/>"), None),
        (taking, by_options, NOT_GIVEN),
        (sparing, by_options, None),
        (taking, by_areas, NOT_GIVEN),
        (sparing, by_areas, None),
    ] {
        assert_eq!(penalty_by(rules, "", item), expected, "{rules}");
    }
}

/// qti/content-inspection#Points taken where an answer is wrong
/// qti/content-inspection#Numbers told beside the score
/// qti/content-inspection#Omitted questions left out of the wrong ones
/// qti/content-inspection#Share given once a question is attempted
#[test]
fn a_test_says_that_no_answer_takes_points_where_that_reaches_its_score() {
    const WRONG: &str = "<qti-number-incorrect/>";
    const ANSWERED: &str = "<qti-number-responded/>";
    const ATTEMPTED: &str = "<qti-number-presented/>";
    const COUNT: &str = r#"<qti-variable identifier="COUNT"/>"#;
    const SHARE: &str = r#"<qti-variable identifier="SHARE"/>"#;
    let number =
        |number: &str| format!(r#"<qti-base-value base-type="float">{number}</qti-base-value>"#);
    let less = |of: &str, taken: &str| format!("<qti-subtract>{of}{taken}</qti-subtract>");
    let sum = |outcome: &str| {
        format!(r#"<qti-sum><qti-test-variables variable-identifier="{outcome}"/></qti-sum>"#)
    };
    let times =
        |factor: &str, of: &str| format!("<qti-product>{}{of}</qti-product>", number(factor));
    let score = |value: &str| set_outcome("SCORE", value);
    let count = |value: &str| set_outcome("COUNT", value);
    let share = |value: &str| set_outcome("SHARE", value);
    let points = &score(&sum("SCORE"));
    let omitted = &less(ATTEMPTED, ANSWERED);
    let below = &number("-1");
    let or_else = format!(
        r#"</qti-outcome-if><qti-outcome-else-if><qti-gt>{ANSWERED}<qti-base-value base-type="integer">0</qti-base-value></qti-gt>{points}</qti-outcome-else-if>"#
    );
    let wrong_first = where_any(WRONG, &score(below)).replace("</qti-outcome-if>", &or_else);
    for (expected, rules) in [
        (
            BOTH_TAKE,
            count(WRONG) + &score(&less(&sum("SCORE"), &times("0.25", COUNT))),
        ),
        (BOTH_TAKE, where_any(WRONG, &score(below))),
        (
            BOTH_TAKE,
            where_any(WRONG, &where_any(ANSWERED, &score(below))),
        ),
        (BOTH_TAKE, wrong_first),
        (BOTH_TAKE, where_any(ATTEMPTED, &share_of(ATTEMPTED))),
        (
            BOTH_TAKE,
            count(ANSWERED) + &count(WRONG) + &score(&less(&sum("SCORE"), COUNT)),
        ),
        (
            NOT_GIVEN,
            count(&less(WRONG, omitted)) + &score(&less(&sum("SCORE"), &times("0.25", COUNT))),
        ),
        (
            NOT_GIVEN,
            score(&less(&sum("SCORE"), &times("0.25", &less(WRONG, omitted)))),
        ),
        (
            BOTH_TAKE,
            share(&right_by(ATTEMPTED)) + &where_any(SHARE, &score(&number("1"))),
        ),
        (NOT_GIVEN, points.clone() + &count(omitted)),
        (
            NOT_GIVEN,
            where_any(&less(ATTEMPTED, "<qti-number-correct/>"), points),
        ),
        (
            NOT_GIVEN,
            points.clone() + &count(&less("<qti-number-selected/>", ATTEMPTED)),
        ),
        (NOT_GIVEN, points.clone() + &count(&less(WRONG, omitted))),
        (NOT_GIVEN, points.clone() + &share(&right_by(ATTEMPTED))),
        (NOT_GIVEN, points.clone() + &where_any(WRONG, &share(below))),
        (NOT_GIVEN, share_of(ANSWERED) + &count(WRONG)),
        (NOT_GIVEN, score(SHARE) + &share(&right_by(ATTEMPTED))),
        (NOT_GIVEN, where_any(ANSWERED, &score(below))),
        (NOT_GIVEN, where_any(ATTEMPTED, &share_of(ANSWERED))),
        (NOT_GIVEN, where_any(WRONG, &share_of(ANSWERED))),
        (
            NOT_GIVEN,
            where_any(ATTEMPTED, &score(&less(&sum("SCORE"), &sum("ERRORS")))),
        ),
        (
            NOT_GIVEN,
            where_any(ATTEMPTED, &score(&less(&sum("SCORE"), &number("-0.5")))),
        ),
    ] {
        assert_eq!(
            penalty_by(&rules, "", &item_that_maps("0")),
            expected,
            "{rules}"
        );
    }
}

/// qti/content-inspection#Share of the questions answered
/// qti/content-inspection#Table that gives less for more
/// qti/content-inspection#Table from right answers to an ability or a grade
#[test]
fn a_test_that_looks_the_answers_up_in_a_table_that_falls_may_take_points() {
    const RIGHT: &str = "<qti-number-correct/>";
    const POINTS: &str = r#"<qti-sum><qti-test-variables variable-identifier="SCORE"/></qti-sum>"#;
    let item = item_that_maps("0");
    let look_up = |of: &str| {
        format!(r#"<qti-lookup-outcome-value identifier="SCORE">{of}</qti-lookup-outcome-value>"#)
    };
    let table = |kind: &str, default: &str, entries: &[[i8; 2]]| {
        let entries = entries.iter().map(|[source, target]| {
            format!(r#"<qti-{kind}-table-entry source-value="{source}" target-value="{target}"/>"#)
        });
        let entries = entries.collect::<String>();
        format!("<qti-{kind}-table{default}>{entries}</qti-{kind}-table>")
    };
    let by_match = |default, entries: &[_]| table("match", default, entries);
    let by_bound = |default, entries: &[_]| table("interpolation", default, entries);
    let (zero, below) = (r#" default-value="0""#, r#" default-value="-1""#);
    let answered = look_up("<qti-number-responded/>");
    for (table, expected) in [
        (by_match("", &[[1, 2], [2, 1]]), NOT_GIVEN),
        (by_match("", &[[2, 2], [1, 1], [2, 0]]), None),
        (by_match(zero, &[[1, -1]]), NOT_GIVEN),
        (by_match(zero, &[[0, -1], [1, 1]]), None),
        (by_match(zero, &[[1, 1], [3, 3]]), NOT_GIVEN),
        (by_match(below, &[[0, 0], [1, 1]]), NOT_GIVEN),
        (by_bound("", &[[2, 1], [1, 2]]), NOT_GIVEN),
        (by_bound("", &[[1, 1], [2, 2]]), None),
        (by_bound(zero, &[[2, 1], [1, -1]]), NOT_GIVEN),
        (by_bound(below, &[[2, 1], [1, 0]]), None),
        (by_bound(zero, &[[1, 2], [0, -1]]), None),
    ] {
        assert_eq!(penalty_by(&answered, &table, &item), expected, "{table}");
    }
    let (rising, falling) = (
        by_match("", &[[1, 1], [2, 2]]),
        by_match("", &[[1, 2], [2, 1]]),
    );
    assert_eq!(
        penalty_by(&look_up("<qti-number-incorrect/>"), &falling, &item),
        BOTH_TAKE
    );
    let itself = set_outcome(
        "SCORE",
        "<qti-integer-to-float><qti-number-responded/></qti-integer-to-float>",
    );
    assert_eq!(penalty_by(&itself, &falling, &item), None);
    let share = answered + &share_of(r#"<qti-variable identifier="SCORE"/>"#);
    assert_eq!(penalty_by(&share, &rising, &item), NOT_GIVEN);
    for entries in [[[20, 3], [10, 0], [0, -3]], [[20, 1], [10, 3], [0, 5]]] {
        for (of, table) in [
            (RIGHT, by_match("", &entries)),
            (POINTS, by_bound("", &entries)),
        ] {
            assert_eq!(penalty_by(&look_up(of), &table, &item), None, "{table}");
        }
    }
}

/// qti/content-inspection#Solutions of one section
/// qti/content-inspection#Solutions that no review shows
#[test]
fn a_test_shows_solutions_where_the_control_in_force_for_an_item_of_it_does() {
    let control = |declared: &str| format!("<qti-item-session-control {declared}/>");
    let shown = control(r#"show-solution="true""#);
    let withheld = control(r#"show-solution="false""#);
    let unreviewed = control(r#"allow-review="false" show-solution="true""#);
    let reviewed = control(r#"allow-review="true""#);
    for (part, section, item, shows_solutions) in [
        ("", "", "", false),
        (shown.as_str(), "", "", true),
        ("", shown.as_str(), "", true),
        ("", "", shown.as_str(), true),
        (&shown, &withheld, "", false),
        (&shown, &withheld, shown.as_str(), true),
        (&unreviewed, "", "", false),
        (&unreviewed, "", &reviewed, true),
    ] {
        let document = AssessmentSection::read(&format!(
            r#"<qti-assessment-section xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="INNER" title="Inner" visible="true"><qti-assessment-item-ref identifier="I1" href="1.xml">{item}</qti-assessment-item-ref></qti-assessment-section>"#
        ))
        .expect("the section document reads");
        let test = AssessmentTest::read(&format!(
            r#"<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="T" title="T">
  <qti-test-part identifier="P" navigation-mode="nonlinear" submission-mode="simultaneous">{part}
    <qti-assessment-section identifier="S" title="S" visible="true">{section}<qti-assessment-section-ref identifier="R" href="inner.xml"/></qti-assessment-section>
  </qti-test-part>
</qti-assessment-test>"#
        ))
        .expect("the test reads");
        let description = test.describe(|_, _| None, |_, _| Some(("inner.xml", &document)));
        assert_eq!(
            structure(&description).shows_solutions,
            shows_solutions,
            "{part} {section} {item}"
        );
    }
}

/// The condition that `variable` holds the identifier `part`.
fn member(part: &str, variable: &str) -> String {
    format!(
        r#"<qti-member><qti-base-value base-type="identifier">{part}</qti-base-value><qti-variable identifier="{variable}"/></qti-member>"#
    )
}

/// The condition that `variable` is not NULL.
fn held(variable: &str) -> String {
    format!(
        r#"<qti-not><qti-is-null><qti-variable identifier="{variable}"/></qti-is-null></qti-not>"#
    )
}

/// The condition that both `first` and `second` hold.
fn both(first: &str, second: &str) -> String {
    format!("<qti-and>{first}{second}</qti-and>")
}

/// The part `PSI` with the pre-conditions `conditions`, as a test describes it
/// whose context variable `CHOSEN` takes the identifiers `default` when the
/// context gives none.
fn psi(conditions: &[String], default: &[&str]) -> PartStructure {
    let conditions = conditions
        .iter()
        .map(|condition| format!("<qti-pre-condition>{condition}</qti-pre-condition>"))
        .collect::<Vec<_>>()
        .concat();
    let values = default
        .iter()
        .map(|value| format!("<qti-value>{value}</qti-value>"))
        .collect::<Vec<_>>()
        .concat();
    let default = if values.is_empty() {
        values
    } else {
        format!("<qti-default-value>{values}</qti-default-value>")
    };
    let test = AssessmentTest::read(&format!(
        r#"<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="skb" title="SKB">
  <qti-context-declaration identifier="CHOSEN" cardinality="multiple" base-type="identifier">{default}</qti-context-declaration>
  <qti-context-declaration identifier="COHORT" cardinality="single" base-type="identifier"/>
  <qti-outcome-declaration identifier="EARNED" cardinality="multiple" base-type="identifier"/>
  <qti-test-part identifier="PSI" navigation-mode="linear" submission-mode="individual">{conditions}<qti-assessment-section identifier="S1" title="Psikotes" visible="true"/></qti-test-part>
</qti-assessment-test>"#
    ))
    .expect("the test reads");
    structure(&test.describe(|_, _| None, |_, _| None)).parts[0].clone()
}

/// qti/content-inspection#Parts a candidate chooses
#[test]
fn a_part_is_chosen_by_the_variable_its_only_condition_asks_for_it() {
    let asked = member("PSI", "CHOSEN");
    for condition in [asked.clone(), both(&held("CHOSEN"), &asked)] {
        let chosen_by = psi(&[condition], &[])
            .chosen_by
            .map(|choice| choice.variable);
        assert_eq!(chosen_by, Some(Identifier::from_static("CHOSEN")));
    }
    for conditions in [
        vec![],
        vec![asked.clone(), asked.clone()],
        vec![member("CAT", "CHOSEN")],
        vec![member("PSI", "EARNED")],
        vec![held("CHOSEN")],
        vec![both(&held("COHORT"), &asked)],
        vec![format!("<qti-not>{asked}</qti-not>")],
    ] {
        assert_eq!(psi(&conditions, &[]).chosen_by, None, "{conditions:?}");
    }
}

/// qti/content-inspection#Part that nobody chose
#[test]
fn a_part_says_whether_an_attempt_without_a_choice_is_presented_it() {
    let asked = member("PSI", "CHOSEN");
    let once_chosen = both(&held("CHOSEN"), &asked);
    for (condition, default, presented) in [
        (&asked, &[][..], false),
        (&once_chosen, &[], false),
        (&asked, &["CAT"], false),
        (&once_chosen, &["CAT", "PSI"], true),
    ] {
        let chosen_by = psi(std::slice::from_ref(condition), default).chosen_by;
        assert_eq!(
            chosen_by.map(|choice| choice.presented_unchosen),
            Some(presented),
            "{condition} {default:?}"
        );
    }
}

/// The adaptive section `identifier`, whose CAT engine is
/// `https://cat.example.org/engine`.
fn adaptive(identifier: &'static str) -> AdaptiveSection {
    AdaptiveSection {
        identifier: Identifier::from_static(identifier),
        engine: "https://cat.example.org/engine".to_owned(),
    }
}

/// A test of one part holding `sections`.
fn test(sections: &str) -> AssessmentTest {
    AssessmentTest::read(&format!(
        r#"<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="planets" title="Planets">
  <qti-test-part identifier="P" navigation-mode="linear" submission-mode="individual">{sections}</qti-test-part>
</qti-assessment-test>"#
    ))
    .expect("the test reads")
}

/// The adaptive section `identifier` choosing among `members`, with the
/// attributes of a section document's root when `root` is set.
fn adaptive_section(identifier: &str, members: &str, root: bool) -> String {
    let namespace = if root {
        r#" xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0""#
    } else {
        ""
    };
    format!(
        r#"<qti-assessment-section{namespace} identifier="{identifier}" title="Chosen for you" visible="true"><qti-adaptive-selection><qti-adaptive-engine-ref identifier="engine" href="https://cat.example.org/engine"/></qti-adaptive-selection>{members}</qti-assessment-section>"#
    )
}

/// The test of interpretation INT-157 of the conformance suite.
/// qti/content-inspection#Test with a declared score range
#[test]
fn a_tests_declared_score_range_is_described() {
    let test = AssessmentTest::read(
        r#"<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
            identifier="geography" title="Geography">
          <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float" normal-maximum="40" mastery-value="24"/>
          <qti-outcome-declaration identifier="PASSED" cardinality="single" base-type="boolean"/>
          <qti-outcome-declaration identifier="BAND" cardinality="single" base-type="integer" normal-minimum="1" normal-maximum="5"/>
          <qti-test-part identifier="P1" navigation-mode="linear" submission-mode="individual">
            <qti-assessment-section identifier="S1" title="Rivers" visible="true">
              <qti-assessment-item-ref identifier="I1" href="items/rivers.xml"/>
            </qti-assessment-section>
          </qti-test-part>
        </qti-assessment-test>"#,
    )
    .expect("the test reads");
    let description = test.describe(|_, _| None, |_, _| None);
    assert_eq!(
        (description.identifier.as_str(), description.title.as_str()),
        ("geography", "Geography")
    );
    assert_eq!(
        sections(&description).unresolved_items,
        ["items/rivers.xml"]
    );
    let score = &description.outcomes[0];
    assert_eq!(
        (
            score.identifier.as_str(),
            score.cardinality,
            score.base_type,
            score.minimum,
            score.maximum,
            score.mastery
        ),
        (
            "SCORE",
            Cardinality::Single,
            Some(BaseType::Float),
            None,
            Some(40.0),
            Some(24.0)
        )
    );
    let passed = &description.outcomes[1];
    assert_eq!(
        (passed.base_type, passed.maximum),
        (Some(BaseType::Boolean), None)
    );
    let band = &description.outcomes[2];
    assert_eq!((band.minimum, band.maximum), (Some(1.0), Some(5.0)));
    assert_eq!(
        support::kinds(&description),
        [],
        "no item is given, and a test uses no interaction of its own"
    );
}

#[test]
fn the_planets_test_is_described_with_its_score_range_and_choice_items() {
    let items: Vec<(String, Description)> = (1..=3)
        .map(|number| {
            let href = format!("items/item-{number}.xml");
            let item = AssessmentItem::read(&support::document(&format!("content/planets/{href}")))
                .expect("the item reads");
            (href, item.describe())
        })
        .collect();
    let test = AssessmentTest::read(&support::document("content/planets/test.xml"))
        .expect("the test reads");
    let description = test.describe(
        |_, href| {
            items
                .iter()
                .find(|(item_href, _)| item_href == href)
                .map(|(_, item)| item)
        },
        |_, _| None,
    );
    let [score] = &description.outcomes[..] else {
        panic!("the planets test declares one outcome")
    };
    assert_eq!(
        (
            score.identifier.as_str(),
            score.base_type,
            score.minimum,
            score.maximum
        ),
        ("SCORE", Some(BaseType::Float), None, Some(3.0))
    );
    assert_eq!(support::kinds(&description), [InteractionKind::Choice]);
    assert_eq!(
        sections(&description),
        &SectionsDescription {
            adaptive_sections: Vec::new(),
            unresolved_items: Vec::new(),
            unresolved_sections: Vec::new(),
            questions: BTreeMap::new(),
        }
    );
}

/// qti/content-inspection#Grades from the lowest bound up
/// qti/content-inspection#Two entries for one integer
#[test]
fn the_entries_of_a_lookup_table_that_no_number_reaches_are_described() {
    // The table, its entries, one that leaves out its bound with a `>`, and
    // the source values that are described.
    let cases = [
        ("interpolation", "0 E, 50 C, 8e1 A", "50, 8e1"),
        ("interpolation", "80 A, 50 C, 0 E", ""),
        ("interpolation", "80 A, 60 C, 70 B", "70"),
        ("interpolation", "80 A, 50 C, 60 C, 80 A", ""),
        ("interpolation", ">9 A, 9 B", ""),
        ("interpolation", "9 B, >9 A", "9"),
        ("interpolation", "NaN A, 5 B, -INF C", ""),
        ("interpolation", "5 B, NaN A, INF A", "NaN, INF"),
        ("match", "1 integer, 2 float, 1 float", "1"),
        ("match", "2 float, 1 float, 2 float", ""),
    ];
    for (table, entries, unreached) in cases {
        let entry = |entry: &str| {
            let (source, target) = entry.split_once(' ').expect("a source and a target");
            let (source, more) = match source.strip_prefix('>') {
                Some(source) => (source, r#" include-boundary="false""#),
                None => (source, ""),
            };
            format!(
                r#"<qti-{table}-table-entry source-value="{source}"{more} target-value="{target}"/>"#
            )
        };
        let written: String = entries.split(", ").map(entry).collect();
        let item = AssessmentItem::read(&format!(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="t" time-dependent="false">
  <qti-outcome-declaration identifier="GRADE" cardinality="single" base-type="identifier"><qti-{table}-table>{written}</qti-{table}-table></qti-outcome-declaration>
</qti-assessment-item>"#
        ))
        .unwrap_or_else(|error| panic!("{entries}: {error}"));
        let [grade] = &item.describe().outcomes[..] else {
            panic!("{entries}: one outcome is declared")
        };
        assert_eq!(grade.unreached_entries.join(", "), unreached, "{entries}");
    }
}

/// qti/content-inspection#Outcome for candidates
#[test]
fn an_outcomes_view_and_interpretation_are_described() {
    let test = AssessmentTest::read(
        r#"<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
            identifier="skd" title="SKD">
          <qti-outcome-declaration identifier="TWK" cardinality="single" base-type="float"
            view="candidate scorer" interpretation="Tes Wawasan Kebangsaan"/>
          <qti-outcome-declaration identifier="PASS" cardinality="single" base-type="boolean"/>
          <qti-test-part identifier="P1" navigation-mode="linear" submission-mode="individual">
            <qti-assessment-section identifier="S1" title="TWK" visible="true">
              <qti-assessment-item-ref identifier="I1" href="items/twk.xml"/>
            </qti-assessment-section>
          </qti-test-part>
        </qti-assessment-test>"#,
    )
    .expect("the test reads");
    let description = test.describe(|_, _| None, |_, _| None);
    let described: Vec<_> = description
        .outcomes
        .iter()
        .map(|outcome| {
            (
                outcome.identifier.as_str(),
                outcome.view.clone(),
                outcome.interpretation.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        described,
        [
            (
                "TWK",
                Some(Views(vec![View::Candidate, View::Scorer])),
                Some("Tes Wawasan Kebangsaan")
            ),
            ("PASS", None, None)
        ]
    );
}

/// qti/content-inspection#Outcome scored by a person
#[test]
fn an_outcome_scored_by_a_person_is_described_with_its_maximum() {
    let item = AssessmentItem::read(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
            identifier="essay" title="Essay" time-dependent="false">
          <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>
          <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"
            external-scored="human" normal-maximum="5"/>
          <qti-outcome-declaration identifier="FEEDBACK" cardinality="single" base-type="identifier"/>
          <qti-item-body>
            <qti-extended-text-interaction response-identifier="RESPONSE"/>
          </qti-item-body>
        </qti-assessment-item>"#,
    )
    .expect("the item reads");
    let description = item.describe();
    let scored: Vec<_> = description
        .outcomes
        .iter()
        .map(|outcome| {
            (
                outcome.identifier.as_str(),
                outcome.external_scored,
                outcome.maximum,
            )
        })
        .collect();
    assert_eq!(
        scored,
        [
            ("SCORE", Some(ExternalScored::Human), Some(5.0)),
            ("FEEDBACK", None, None)
        ]
    );
}

/// qti/content-inspection#Test with an adaptive section
#[test]
fn a_tests_adaptive_sections_and_its_items_interactions_are_described() {
    let choice = item(
        "mars",
        "identifier",
        r#"<qti-choice-interaction response-identifier="RESPONSE" max-choices="1"><qti-simple-choice identifier="MARS">Mars</qti-simple-choice><qti-simple-choice identifier="VENUS">Venus</qti-simple-choice></qti-choice-interaction>"#,
    );
    let text_entry = item(
        "moons",
        "integer",
        r#"<p>Mars has <qti-text-entry-interaction response-identifier="RESPONSE"/> moons.</p>"#,
    );
    let test = AssessmentTest::read(
        r#"<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="planets" title="Planets">
  <qti-test-part identifier="P" navigation-mode="linear" submission-mode="individual">
    <qti-assessment-section identifier="ADAPTIVE" title="Planets chosen for you" visible="true">
      <qti-adaptive-selection>
        <qti-adaptive-engine-ref identifier="engine" href="https://cat.example.org/engine"/>
      </qti-adaptive-selection>
      <qti-assessment-item-ref identifier="POOL1" href="pool/jupiter.xml"/>
      <qti-assessment-item-ref identifier="POOL2" href="pool/saturn.xml"/>
    </qti-assessment-section>
    <qti-assessment-section identifier="FIXED" title="Mars" visible="true">
      <qti-assessment-item-ref identifier="I1" href="items/mars.xml"/>
      <qti-assessment-item-ref identifier="I2" href="items/moons.xml"/>
    </qti-assessment-section>
  </qti-test-part>
</qti-assessment-test>"#,
    )
    .expect("the test reads");
    let description = test.describe(
        |_, href| match href {
            "items/mars.xml" => Some(&choice),
            "items/moons.xml" => Some(&text_entry),
            _ => None,
        },
        |_, _| None,
    );
    assert_eq!(
        sections(&description).adaptive_sections,
        [adaptive("ADAPTIVE")]
    );
    assert_eq!(
        support::kinds(&description),
        [InteractionKind::Choice, InteractionKind::TextEntry]
    );
}

#[test]
fn an_adaptive_section_of_a_referenced_section_document_is_described() {
    let pool = r#"<qti-assessment-item-ref identifier="POOL" href="pool/jupiter.xml"/>"#;
    let further = AssessmentSection::read(&adaptive_section("CAT", pool, true))
        .expect("the section document reads");
    let test = test(
        r#"<qti-assessment-section-ref identifier="CAT" href="further.xml"/><qti-assessment-section-ref identifier="R2" href="missing.xml"/>"#,
    );
    let description = test.describe(
        |_, _| None,
        |_, href| (href == "further.xml").then_some(("further.xml", &further)),
    );
    assert_eq!(
        sections(&description),
        &SectionsDescription {
            adaptive_sections: vec![adaptive("CAT")],
            unresolved_items: vec!["pool/jupiter.xml".to_owned()],
            unresolved_sections: vec!["missing.xml".to_owned()],
            questions: BTreeMap::new(),
        }
    );
}

#[test]
fn a_document_that_several_references_name_is_described_once() {
    let missing = r#"<qti-assessment-item-ref identifier="I" href="missing-item.xml"/>"#;
    let pool = AssessmentSection::read(&adaptive_section("POOL", missing, true))
        .expect("the section reads");
    let reference = |identifier: &str, href: &str| {
        format!(r#"<qti-assessment-section-ref identifier="{identifier}" href="{href}"/>"#)
    };
    let test = test(
        &[
            reference("R1", "pool.xml"),
            reference("R2", "pool.xml"),
            reference("R3", "same/../pool.xml"),
            reference("R4", "missing.xml"),
            reference("R5", "missing.xml"),
        ]
        .concat(),
    );
    let description = test.describe(
        |_, _| None,
        |_, href| href.ends_with("pool.xml").then_some(("pool", &pool)),
    );
    assert_eq!(
        *sections(&description),
        SectionsDescription {
            adaptive_sections: vec![adaptive("POOL")],
            unresolved_items: vec!["missing-item.xml".to_owned()],
            unresolved_sections: vec!["missing.xml".to_owned()],
            questions: BTreeMap::new(),
        }
    );
    assert_eq!(
        structure(&description).parts[0].sections.len(),
        1,
        "the section document stands in the place of the first reference to it"
    );
}

#[test]
fn a_section_document_that_refers_to_itself_is_described_once() {
    let again = AssessmentSection::read(
        r#"<qti-assessment-section xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="AGAIN" title="Again" visible="true"><qti-assessment-item-ref identifier="I" href="items/mars.xml"/><qti-assessment-section-ref identifier="R2" href="again.xml"/></qti-assessment-section>"#,
    )
    .expect("the section document reads");
    let test = test(r#"<qti-assessment-section-ref identifier="R" href="again.xml"/>"#);
    let description = test.describe(
        |_, _| None,
        |_, href| (href == "again.xml").then_some(("again.xml", &again)),
    );
    assert_eq!(sections(&description).unresolved_items, ["items/mars.xml"]);
}

#[test]
fn an_items_description_is_of_the_item_kind() {
    let description = item(
        "moons",
        "integer",
        r#"<p>Mars has <qti-text-entry-interaction response-identifier="RESPONSE"/> moons.</p>"#,
    );
    assert_eq!(
        (support::kinds(&description), description.kind),
        (
            vec![InteractionKind::TextEntry],
            DocumentKind::Item(ItemInTest {
                questions: 1,
                penalty: None,
                below_0: Vec::new(),
            })
        )
    );
}

#[test]
fn a_reference_is_given_with_the_section_document_that_holds_it() {
    let mars = item(
        "mars",
        "identifier",
        r#"<qti-choice-interaction response-identifier="RESPONSE" max-choices="1"><qti-simple-choice identifier="MARS">Mars</qti-simple-choice></qti-choice-interaction>"#,
    );
    let moons = item(
        "moons",
        "integer",
        r#"<p>Mars has <qti-text-entry-interaction response-identifier="RESPONSE"/> moons.</p>"#,
    );
    let further = AssessmentSection::read(
        r#"<qti-assessment-section xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="FURTHER" title="Further planets" visible="true"><qti-assessment-item-ref identifier="I2" href="item.xml"/></qti-assessment-section>"#,
    )
    .expect("the section document reads");
    let test = test(
        r#"<qti-assessment-section identifier="S" title="Planets" visible="true"><qti-assessment-item-ref identifier="I1" href="item.xml"/><qti-assessment-section-ref identifier="R" href="further/section.xml"/></qti-assessment-section>"#,
    );
    let description = test.describe(
        |document, href| match (document, href) {
            (None, "item.xml") => Some(&mars),
            (Some("further/section.xml"), "item.xml") => Some(&moons),
            _ => None,
        },
        |_, href| (href == "further/section.xml").then_some(("further/section.xml", &further)),
    );
    assert_eq!(
        support::kinds(&description),
        [InteractionKind::Choice, InteractionKind::TextEntry]
    );
}

/// qti/content-inspection#Section document and shared stimulus
#[test]
fn a_section_document_and_a_shared_stimulus_are_described() {
    let choice = item(
        "mars",
        "identifier",
        r#"<qti-choice-interaction response-identifier="RESPONSE" max-choices="1"><qti-simple-choice identifier="MARS">Mars</qti-simple-choice></qti-choice-interaction>"#,
    );
    let section = AssessmentSection::read(
        r#"<qti-assessment-section xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="moons" title="Moons" visible="true">
  <qti-assessment-item-ref identifier="I1" href="items/mars.xml"/>
</qti-assessment-section>"#,
    )
    .expect("the section document reads");
    let items = |_: Option<&str>, href: &str| (href == "items/mars.xml").then_some(&choice);
    assert_eq!(
        section.describe(items, |_, _| None),
        Description {
            kind: DocumentKind::Section(SectionsDescription {
                adaptive_sections: Vec::new(),
                unresolved_items: Vec::new(),
                unresolved_sections: Vec::new(),
                questions: BTreeMap::new(),
            }),
            identifier: Identifier::from_static("moons"),
            title: "Moons".to_owned(),
            outcomes: Vec::new(),
            interactions: choice.interactions.clone(),
            context_variables: Vec::new(),
            plays_sound: false,
        }
    );
    let stimulus = AssessmentStimulus::read(
        r#"<qti-assessment-stimulus xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="passage" title="The red planet">
  <qti-stimulus-body><p>Mars has two moons.</p></qti-stimulus-body>
</qti-assessment-stimulus>"#,
    )
    .expect("the stimulus reads");
    assert_eq!(
        stimulus.describe(),
        Description {
            kind: DocumentKind::Stimulus,
            identifier: Identifier::from_static("passage"),
            title: "The red planet".to_owned(),
            outcomes: Vec::new(),
            interactions: Vec::new(),
            context_variables: Vec::new(),
            plays_sound: false,
        }
    );
}

/// qti/content-inspection#Recording in one item of a test
/// qti/content-inspection#Spoken directions of a section document
/// qti/content-inspection#Pictures alone
#[test]
fn a_test_plays_the_sounds_of_its_items_and_its_sections() {
    let picture = item(
        "picture",
        "string",
        r#"<p><img src="mars.png" alt="Mars"/><object data="mars.svg" type="image/svg+xml">Mars</object><qti-text-entry-interaction response-identifier="RESPONSE"/></p>"#,
    );
    let sounds = [
        r#"<audio src="mars.mp3"/>"#,
        r#"<video src="mars.mp4"/>"#,
        r#"<object data="mars.mp3" type="audio/mpeg">Mars</object>"#,
        r#"<object data="mars.mp4" type="video/mp4">Mars</object>"#,
    ];
    let planets = r#"<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="planets" title="Planets">
  <qti-test-part identifier="P" navigation-mode="nonlinear" submission-mode="individual">
    <qti-assessment-section identifier="S" title="S" visible="true">
      <qti-assessment-item-ref identifier="I1" href="picture.xml"/>
      <qti-assessment-item-ref identifier="I2" href="other.xml"/>
      <qti-assessment-section-ref identifier="R" href="section.xml"/>
    </qti-assessment-section>
  </qti-test-part>
</qti-assessment-test>"#;
    let test = AssessmentTest::read(planets).expect("the test reads");
    let section = |directions: &str| {
        AssessmentSection::read(&format!(
            r#"<qti-assessment-section xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="R" title="R" visible="true">
  <qti-rubric-block view="candidate" use="instructions"><qti-content-body>{directions}</qti-content-body></qti-rubric-block>
</qti-assessment-section>"#
        ))
        .expect("the section reads")
    };
    let quiet = section("<p>Listen.</p>");
    let plays = |other: &Description, section: &AssessmentSection| {
        let items = |_: Option<&str>, href: &str| {
            Some(if href == "picture.xml" {
                &picture
            } else {
                other
            })
        };
        let described = test.describe(items, |_, _| Some(("section.xml", section)));
        described.plays_sound
    };
    assert!(!picture.plays_sound);
    assert!(!plays(&picture, &quiet));
    for sound in sounds {
        let other = item(
            "other",
            "string",
            &format!(
                r#"<div>{sound}</div><p><qti-text-entry-interaction response-identifier="RESPONSE"/></p>"#
            ),
        );
        assert!(other.plays_sound, "{sound}");
        assert!(plays(&other, &quiet), "{sound}");
        let spoken = section(&format!("<div>{sound}</div>"));
        assert!(plays(&picture, &spoken), "{sound}");
        let itself = spoken.describe(|_, _| None, |_, _| None);
        assert!(itself.plays_sound, "{sound}");
    }
    let spoken = r#"<qti-content-body><div><audio src="mars.mp3"/></div></qti-content-body>"#;
    let directions = format!(
        r#"<qti-rubric-block view="candidate" use="instructions">{spoken}</qti-rubric-block>"#
    );
    let feedback = format!(
        r#"<qti-test-feedback access="atEnd" outcome-identifier="DONE" identifier="F" show-hide="show">{spoken}</qti-test-feedback>"#
    );
    for (before, spoken) in [
        ("<qti-test-part", &directions),
        ("<qti-assessment-section ", &directions),
        ("</qti-test-part>", &feedback),
        ("</qti-assessment-test>", &feedback),
    ] {
        let document = planets.replacen(before, &format!("{spoken}{before}"), 1);
        let test = AssessmentTest::read(&document).expect("the test reads");
        let itself = test.describe(|_, _| None, |_, _| None);
        assert!(itself.plays_sound, "before {before}");
    }
}

/// A description follows the section documents one after the other, however
/// long their chain, as the stored sections of a package may refer to one
/// another without a test that would be rejected for it.
#[test]
fn a_chain_of_section_documents_is_described_whatever_its_length() {
    const DOCUMENTS: usize = 20_000;
    let document = |number: usize| {
        let next = number + 1;
        AssessmentSection::read(&format!(
            r#"<qti-assessment-section xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="S{number}" title="S" visible="true"><qti-assessment-section-ref identifier="R{next}" href="{next}"/></qti-assessment-section>"#
        ))
        .expect("the section reads")
    };
    let documents: Vec<(String, AssessmentSection)> = (0..DOCUMENTS)
        .map(|number| (number.to_string(), document(number)))
        .collect();
    let description = documents[0].1.describe(
        |_, _| None,
        |_, href| {
            let (name, section) = documents.get(href.parse::<usize>().ok()?)?;
            Some((name.as_str(), section))
        },
    );
    let DocumentKind::Section(sections) = description.kind else {
        panic!("a section is described")
    };
    assert_eq!(sections.unresolved_sections, [DOCUMENTS.to_string()]);
}

/// qti/content-inspection#Context variables of a test and its items
#[test]
fn a_tests_context_variables_are_its_own_then_those_of_its_items_each_type_once() {
    let declaring = |identifier: &str, declarations: &str| {
        AssessmentItem::read(&format!(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="{identifier}" title="{identifier}" time-dependent="false">{declarations}<qti-item-body><p>Mars</p></qti-item-body></qti-assessment-item>"#
        ))
        .expect("the item reads")
        .describe()
    };
    let first = declaring(
        "first",
        r#"<qti-context-declaration identifier="SUBJECTS" cardinality="multiple" base-type="identifier"/><qti-context-declaration identifier="COHORT" cardinality="single" base-type="string"/>"#,
    );
    let second = declaring(
        "second",
        r#"<qti-context-declaration identifier="COHORT" cardinality="single" base-type="integer"/>"#,
    );
    let further = AssessmentSection::read(
        r#"<qti-assessment-section xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="FURTHER" title="Further" visible="true"><qti-assessment-item-ref identifier="I2" href="second.xml"/></qti-assessment-section>"#,
    )
    .expect("the section document reads");
    let test = AssessmentTest::read(
        r#"<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="planets" title="Planets">
  <qti-context-declaration identifier="COHORT" cardinality="single" base-type="string"/>
  <qti-test-part identifier="P" navigation-mode="linear" submission-mode="individual">
    <qti-assessment-section identifier="S" title="Planets" visible="true"><qti-assessment-item-ref identifier="I1" href="first.xml"/><qti-assessment-section-ref identifier="R" href="further.xml"/></qti-assessment-section>
  </qti-test-part>
</qti-assessment-test>"#,
    )
    .expect("the test reads");

    let description = test.describe(
        |_, href| match href {
            "first.xml" => Some(&first),
            "second.xml" => Some(&second),
            _ => None,
        },
        |_, href| (href == "further.xml").then_some(("further.xml", &further)),
    );

    let variable = |identifier: &'static str, cardinality, base_type| ContextVariable {
        identifier: Identifier::from_static(identifier),
        cardinality,
        base_type: Some(base_type),
    };
    assert_eq!(
        description.context_variables,
        [
            variable("COHORT", Cardinality::Single, BaseType::String),
            variable("SUBJECTS", Cardinality::Multiple, BaseType::Identifier),
            variable("COHORT", Cardinality::Single, BaseType::Integer),
        ]
    );
    assert_eq!(
        first.context_variables,
        description.context_variables[..2]
            .iter()
            .rev()
            .cloned()
            .collect::<Vec<_>>()
    );
}

#[test]
fn a_test_is_described_with_the_questions_of_each_reference_to_an_item_that_is_not_one() {
    let item = |stated: &str| {
        AssessmentItem::read(&format!(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="notes" title="Notes" time-dependent="false" {stated}/>"#
        ))
        .expect("the item reads")
        .describe()
    };
    let notes = item(r#"data-questions="10""#);
    let (page, plain) = (item(r#"data-questions="0""#), item(""));
    let pool = AssessmentSection::read(&adaptive_section(
        "POOL",
        r#"<qti-assessment-item-ref identifier="I3" href="notes.xml"/>"#,
        true,
    ))
    .expect("the section reads");
    let test = test(
        r#"<qti-assessment-section identifier="S" title="Notes" visible="true"><qti-assessment-item-ref identifier="I1" href="notes.xml"/><qti-assessment-item-ref identifier="I2" href="plain.xml"/><qti-assessment-item-ref identifier="I4" href="notes.xml"/><qti-assessment-item-ref identifier="I5" href="page.xml"/></qti-assessment-section><qti-assessment-section-ref identifier="R" href="pool.xml"/>"#,
    );
    let description = test.describe(
        |_, href| {
            Some(match href {
                "notes.xml" => &notes,
                "page.xml" => &page,
                _ => &plain,
            })
        },
        |_, _| Some(("pool.xml", &pool)),
    );
    assert_eq!(
        sections(&description).questions,
        [("I1", 10), ("I3", 10), ("I4", 10), ("I5", 0)]
            .map(|(reference, questions)| (Identifier::from_static(reference), questions))
            .into()
    );
}
