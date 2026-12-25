//! The document of an assembled test, valid against the QTI 3.0.1 XSD,
//! with the scores of its test parts and sections, and the assemblies
//! refused before the kernel is asked.

use std::collections::HashSet;

use provatia_kernel_client::{ItemId, PlacedItem};
use provatia_platform::access::Role;
use provatia_platform::content::test_assembly::qti_document::{self, Maxima, TopicScores};
use provatia_platform::content::test_assembly::{Assembly, PartSection};
use provatia_qti::{
    AssessmentTest, BaseType, Identifier, OutcomeRule, TestPartSection, TimeLimits, View, Views,
};
use provatia_service_testing::validate_against_schema;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::instance::{Instance, SendChecked};

/// The URL of a kernel no test of this module asks.
const NO_KERNEL: &str = "http://127.0.0.1:9";

/// The identifier of an item, which no test of this module looks up.
pub(crate) const ITEM: &str = "itm_01m92pkxq2ebc9va3d6mefk9v4";

/// An assembly of one test part of two sections, whose first holds `items`
/// items, with the members of `changes` in place of its own.
pub(crate) fn assembly(items: usize, changes: &Value) -> Value {
    let mut assembly = json!({
        "title": "Algebra <1> & \"more\"",
        "navigation_mode": "nonlinear",
        "time_limit_seconds": 5400,
        "parts": [{
            "title": "Algebra",
            "sections": [
                {
                    "title": "Linear equations",
                    "shuffle": true,
                    "select": 1,
                    "items": vec![json!({ "item": ITEM }); items],
                },
                {
                    "title": "Quadratics",
                    "shuffle": false,
                    "items": [{ "item": ITEM, "version": 2 }],
                },
            ],
        }],
    });
    for (name, value) in changes.as_object().expect("an object of members") {
        assembly[name] = value.clone();
    }
    assembly
}

/// A test part of the sections `sections`.
pub(crate) fn part(sections: &Value) -> Value {
    json!({ "title": "Algebra", "sections": sections })
}

/// A section of one item.
pub(crate) fn one_item() -> Value {
    json!({ "title": "Quadratics", "items": [{ "item": ITEM }] })
}

/// The identifier and the declared maximum of each outcome of `test`.
fn maxima(test: &AssessmentTest) -> Vec<(&str, Option<f64>)> {
    test.outcome_declarations
        .iter()
        .map(|declared| {
            let maximum = declared
                .normal_maximum
                .as_ref()
                .map(|maximum| *maximum.value());
            (declared.identifier.as_str(), maximum)
        })
        .collect()
}

/// The document of `assembly`, as [`written`] writes it, once it is valid.
pub(crate) fn document_of(assembly: &Value, maxima: &[Option<f64>]) -> String {
    let document = written(assembly, maxima);
    validate_against_schema("imsqti_asiv3p0p1_v1p0.xsd", &document);
    document
}

/// The document of `assembly`, identified, of as many items as it names,
/// whose `SCORE`s declare `maxima`.
pub(crate) fn written(assembly: &Value, maxima: &[Option<f64>]) -> String {
    let mut assembly: Assembly = serde_json::from_value(assembly.clone()).expect("an assembly");
    assembly.identify(HashSet::new());
    let placed: Vec<PlacedItem> = (1..=assembly.items().count())
        .map(|number| PlacedItem {
            item: ItemId::from(ITEM.to_owned()),
            version: 1,
            path: format!("items/q{number}.xml"),
        })
        .collect();
    qti_document::document(
        Identifier::from_static("assembled"),
        &assembly,
        (&placed, &[]),
        &Maxima::of(&assembly, &[], maxima),
        None,
    )
}

/// Three items of 0.1 have the maximum 0.3, which 0.30000000000000004, the
/// sum of the floats, is not.
#[test]
fn maxima_in_tenths_add_up_to_the_decimal() {
    let assembly = json!({
        "title": "Tenths",
        "navigation_mode": "nonlinear",
        "parts": [{
            "title": "P1",
            "qti_identifier": "P1",
            "sections": [{
                "title": "S1",
                "qti_identifier": "S1",
                "items": vec![json!({ "item": ITEM }); 3],
            }],
        }],
    });
    let test = AssessmentTest::read(&document_of(&assembly, &[Some(0.1); 3])).expect("a test");
    assert_eq!(
        maxima(&test),
        [("SCORE", Some(0.3)), ("P1", Some(0.3)), ("S1", Some(0.3))]
    );
}

#[test]
fn a_pass_mark_is_declared_below_the_total_and_decided_after_every_score() {
    let mut stated = assembly(
        2,
        &json!({
            "scores_shown": { "total_label": "Total" },
            "pass_score": 2.5,
            "pass_label": "Passed",
        }),
    );
    stated["parts"][0]["sections"][0]["pass_score"] = json!(1);
    let test = AssessmentTest::read(&document_of(&stated, &[Some(1.0); 3])).expect("a test");

    let [total, pass, part, ..] = &test.outcome_declarations[..] else {
        panic!("three outcomes at least");
    };
    assert_eq!(total.identifier.as_str(), "SCORE");
    assert_eq!(pass.identifier.as_str(), "PASS");
    assert_eq!(pass.base_type, Some(BaseType::Boolean));
    assert_eq!(pass.view, Some(Views(vec![View::Candidate])));
    assert_eq!(pass.interpretation.as_deref(), Some("Passed"));
    assert_eq!(part.identifier.as_str(), "P1");
    let rules = test.outcome_processing.expect("outcome processing").rules;
    let Some(OutcomeRule::SetOutcomeValue(last)) = rules.last() else {
        panic!("the last rule sets an outcome");
    };
    assert_eq!(last.identifier.as_str(), "PASS");
}

/// The identifier, the label, and the maximum of an outcome.
type DeclaredScore = (String, Option<String>, Option<f64>);

/// The outcomes of a test of three items in one section and one in another,
/// of which the first selects when `selects`, whose items have `topics`, those
/// of the topics last.
fn outcomes_by_topic(selects: bool, topics: &[Option<&str>]) -> Option<Vec<DeclaredScore>> {
    let mut assembly: Assembly = serde_json::from_value(assembly(
        3,
        &json!({ "scores_shown": { "total_label": "Total", "each": "topic" } }),
    ))
    .expect("an assembly");
    let PartSection::Stated(section) = &mut assembly.parts[0].sections[0] else {
        panic!("a section that the assembly states");
    };
    section.select = selects.then_some(2);
    assembly.identify(HashSet::new());
    let maxima = [Some(1.0); 4];
    let topics: Vec<Option<String>> = topics
        .iter()
        .map(|topic| topic.map(str::to_owned))
        .collect();
    let scores = TopicScores::of((&assembly, &[]), None, &topics, &maxima)?;
    let placed: Vec<PlacedItem> = (1..=4)
        .map(|number| PlacedItem {
            item: ItemId::from(ITEM.to_owned()),
            version: 1,
            path: format!("items/q{number}.xml"),
        })
        .collect();
    let document = qti_document::document(
        Identifier::from_static("assembled"),
        &assembly,
        (&placed, &[]),
        &Maxima::of(&assembly, &[], &maxima),
        Some(&scores),
    );
    validate_against_schema("imsqti_asiv3p0p1_v1p0.xsd", &document);
    let test = AssessmentTest::read(&document).expect("a test");
    let declared = test.outcome_declarations.into_iter().map(|outcome| {
        let maximum = outcome.normal_maximum.map(|maximum| *maximum.value());
        (
            outcome.identifier.as_str().to_owned(),
            outcome.interpretation,
            maximum,
        )
    });
    Some(declared.collect())
}

#[test]
fn a_topic_is_scored_after_the_other_scores_in_the_order_in_which_topics_occur() {
    let topics = [
        Some("Ratios"),
        Some("Percentages"),
        Some("Ratios"),
        Some("Ratios"),
    ];

    let all = outcomes_by_topic(false, &topics).expect("every item has a topic");
    let selected = outcomes_by_topic(true, &topics).expect("every item has a topic");

    let topic = |identifier: &str, label: &str, maximum| {
        (identifier.to_owned(), Some(label.to_owned()), maximum)
    };
    assert_eq!(all[0], topic("SCORE", "Total", Some(4.0)));
    assert_eq!(
        all[all.len() - 2..],
        [
            topic("T1", "Ratios", Some(3.0)),
            topic("T2", "Percentages", Some(1.0)),
        ]
    );
    // Which items a candidate gets of a section that selects is not known.
    assert_eq!(
        selected[selected.len() - 2..],
        [
            topic("T1", "Ratios", None),
            topic("T2", "Percentages", None),
        ]
    );
    let without = [Some("Ratios"), None, None, None];
    assert_eq!(
        outcomes_by_topic(false, &without),
        None,
        "no label for them"
    );
}

/// platform/test-assembly#Two test parts
/// platform/test-assembly#Three scored sections of one test part
/// platform/test-assembly#Item without a declared maximum
#[test]
fn each_test_part_and_section_declares_its_score_with_the_sum_of_its_maxima() {
    let section = |identifier: &str, items: usize, time: Option<i32>| {
        let mut section = json!({
            "title": identifier,
            "qti_identifier": identifier,
            "items": vec![json!({ "item": ITEM }); items],
        });
        if let Some(seconds) = time {
            section["time_limit_seconds"] = json!(seconds);
        }
        section
    };
    let skd = json!({
        "title": "SKD CPNS",
        "navigation_mode": "nonlinear",
        "time_limit_seconds": 6000,
        "parts": [{
            "title": "SKD",
            "qti_identifier": "SKD",
            "sections": [section("TWK", 30, None), section("TIU", 35, None), section("TKP", 45, None)],
        }],
    });
    let test = AssessmentTest::read(&document_of(&skd, &[Some(5.0); 110])).expect("a test");
    assert_eq!(
        maxima(&test),
        [
            ("SCORE", Some(550.0)),
            ("SKD", Some(550.0)),
            ("TWK", Some(150.0)),
            ("TIU", Some(175.0)),
            ("TKP", Some(225.0)),
        ]
    );
    let [part] = test.test_parts.as_slice() else {
        panic!("one test part")
    };
    assert_eq!(
        (
            part.title.as_deref(),
            seconds_of(part.controls.time_limits.as_ref()),
            seconds_of(test.time_limits.as_ref()),
        ),
        (Some("SKD"), None, Some(6000.0))
    );

    let mut unbounded = vec![Some(1.0); 3];
    unbounded[2] = None;
    let two = json!({
        "title": "Two",
        "navigation_mode": "linear",
        "parts": [{
            "title": "P1",
            "qti_identifier": "P1",
            "sections": [section("S1", 2, Some(2550)), section("S2", 1, None)],
        }],
    });
    let test = AssessmentTest::read(&document_of(&two, &unbounded)).expect("a test");
    assert_eq!(
        maxima(&test),
        [
            ("SCORE", None),
            ("P1", None),
            ("S1", Some(2.0)),
            ("S2", None)
        ]
    );
}

/// The seconds that `limits` allow at most, if any.
fn seconds_of(limits: Option<&TimeLimits>) -> Option<f64> {
    limits?.max_time.as_ref().map(|seconds| *seconds.value())
}

/// The next test part opens when the time of the one before ends, and a
/// section whose time has ended keeps its candidates.
#[test]
fn the_time_of_a_section_alone_in_its_test_part_is_the_test_parts() {
    let timed = |seconds: i32| {
        let mut section = one_item();
        section["time_limit_seconds"] = json!(seconds);
        section
    };
    let stated = assembly(
        1,
        &json!({ "parts": [
            part(&json!([timed(2550)])),
            part(&json!([timed(600), one_item()])),
        ] }),
    );

    let test = AssessmentTest::read(&document_of(&stated, &[])).expect("a test");

    let limits: Vec<(Option<f64>, Vec<Option<f64>>)> = test
        .test_parts
        .iter()
        .map(|part| {
            let sections = part.sections.iter().map(|section| match section {
                TestPartSection::Section(section) => {
                    seconds_of(section.controls.time_limits.as_ref())
                }
                TestPartSection::SectionRef(_) => None,
            });
            (
                seconds_of(part.controls.time_limits.as_ref()),
                sections.collect(),
            )
        })
        .collect();
    assert_eq!(
        limits,
        [(Some(2550.0), vec![None]), (None, vec![Some(600.0), None])]
    );
}

/// platform/test-assembly#Section scores shown
/// The test of interpretation INT-102 of the conformance suite.
#[test]
fn the_scores_shown_to_candidates_are_declared_for_them_by_their_titles() {
    let section = |identifier: &str| {
        json!({
            "title": format!("Tes {identifier}"),
            "qti_identifier": identifier,
            "items": [{ "item": ITEM }],
        })
    };
    let skd = json!({
        "title": "SKD CPNS",
        "navigation_mode": "nonlinear",
        "scores_shown": { "total_label": "Total", "each": "section" },
        "parts": [{
            "title": "SKD",
            "qti_identifier": "SKD",
            "sections": [section("TWK"), section("TIU"), section("TKP")],
        }],
    });
    let test = AssessmentTest::read(&document_of(&skd, &[Some(5.0); 3])).expect("a test");
    let shown: Vec<(&str, Option<Views>, Option<&str>)> = test
        .outcome_declarations
        .iter()
        .map(|declared| {
            (
                declared.identifier.as_str(),
                declared.view.clone(),
                declared.interpretation.as_deref(),
            )
        })
        .collect();
    let candidate = || Some(Views(vec![View::Candidate]));
    assert_eq!(
        shown,
        [
            ("SCORE", candidate(), Some("Total")),
            ("SKD", None, None),
            ("TWK", candidate(), Some("Tes TWK")),
            ("TIU", candidate(), Some("Tes TIU")),
            ("TKP", candidate(), Some("Tes TKP")),
        ]
    );
}

/// platform/test-assembly#Identifier generated beside a stated one
#[test]
fn identifiers_generated_beside_stated_ones_are_unique_within_the_test() {
    let mut stated = part(&json!([
        { "title": "I1", "qti_identifier": "I1", "items": [{ "item": ITEM }] },
        one_item(),
    ]));
    stated["qti_identifier"] = json!("P2");
    let both = assembly(1, &json!({ "parts": [stated, part(&json!([one_item()]))] }));
    let mut identified: Assembly = serde_json::from_value(both.clone()).expect("an assembly");
    identified.identify(HashSet::new());
    let named: Vec<Option<&str>> = identified
        .parts
        .iter()
        .flat_map(|part| {
            [part.qti_identifier.as_deref()]
                .into_iter()
                .chain(part.sections.iter().map(PartSection::qti_identifier))
        })
        .collect();
    assert_eq!(
        named,
        [Some("P2"), Some("I1"), Some("S1"), Some("P1"), Some("S2")]
    );
    let test = AssessmentTest::read(&document_of(&both, &[])).expect("a test");
    let references: Vec<&str> = test
        .item_refs()
        .map(|item_ref| item_ref.identifier.as_str())
        .collect();
    assert_eq!(references, ["I2", "I3", "I4"]);
}

#[test]
fn an_assembled_document_is_valid_and_names_each_item_by_its_path() {
    let mut assembly: Assembly =
        serde_json::from_value(assembly(2, &json!({}))).expect("an assembly");
    assembly.identify(HashSet::new());
    let paths = [
        "rot_1/items/q1.xml",
        "rot_1/items/100%/q#2?.xml",
        "rot_2/pergunta número 3.xml",
    ];
    let placed = paths.map(|path| PlacedItem {
        item: ItemId::from(ITEM.to_owned()),
        version: 1,
        path: path.to_owned(),
    });
    let identifier = Identifier::from_static("algebra-1");
    let document = qti_document::document(
        identifier.clone(),
        &assembly,
        (&placed, &[]),
        &Maxima::of(&assembly, &[], &[Some(4.0), Some(0.5), Some(0.5)]),
        None,
    );
    validate_against_schema("imsqti_asiv3p0p1_v1p0.xsd", &document);

    let test = AssessmentTest::read(&document).expect("the document reads");
    assert_eq!(
        (&test.identifier, test.title.as_str()),
        (&identifier, "Algebra <1> & \"more\"")
    );
    assert_eq!(
        maxima(&test),
        [
            ("SCORE", None),
            ("P1", None),
            ("S1", None),
            ("S2", Some(0.5))
        ],
        "a section that selects has no maximum, nor what holds it"
    );
    let references: Vec<(&str, &str)> = test
        .item_refs()
        .map(|item_ref| (item_ref.identifier.as_str(), item_ref.href.as_str()))
        .collect();
    assert_eq!(
        references,
        [
            ("I1", "rot_1/items/q1.xml"),
            ("I2", "rot_1/items/100%25/q%232%3F.xml"),
            ("I3", "rot_2/pergunta%20n%C3%BAmero%203.xml"),
        ]
    );
}

/// Requests with a pass mark out of its bounds, each with the member that is
/// refused.
fn refused_pass_marks() -> Vec<(Value, &'static str)> {
    let mut named_pass = part(&json!([one_item()]));
    named_pass["qti_identifier"] = json!("PASS");
    let mut section_in_thousandths = one_item();
    section_in_thousandths["pass_score"] = json!(1.005);
    let mut section_with_least = one_item();
    section_with_least["pass_score"] = json!(1);
    let labelled = |parts: Value| assembly(1, &json!({ "pass_label": "Passed", "parts": parts }));
    vec![
        (
            assembly(1, &json!({ "pass_score": 1.005, "pass_label": "Passed" })),
            "/pass_score",
        ),
        (
            labelled(json!([part(&json!([section_in_thousandths]))])),
            "/parts/0/sections/0/pass_score",
        ),
        (
            assembly(1, &json!({ "parts": [part(&json!([section_with_least]))] })),
            "/pass_label",
        ),
        (labelled(json!([named_pass])), "/parts/0/qti_identifier"),
        (labelled(json!([part(&json!([one_item()]))])), "/pass_label"),
        (assembly(1, &json!({ "pass_score": 1 })), "/pass_label"),
        (
            assembly(1, &json!({ "pass_score": 1, "pass_label": "" })),
            "/pass_label",
        ),
    ]
}

/// Requests whose rules, times, or instructions are refused, each with the
/// member that is.
fn refused_rules() -> Vec<(Value, &'static str)> {
    let with = |place: &str, member: &str, value: Value| {
        let mut assembly = assembly(1, &json!({ "parts": [part(&json!([one_item()]))] }));
        let unit = assembly.pointer_mut(place).expect("a unit of the test");
        unit[member] = value;
        assembly
    };
    let mut tried_too_often = with("/parts/0", "rules", json!({ "tries": 101 }));
    tried_too_often["explanations_shown"] = json!("after_each_item");
    let section = "/parts/0/sections/0";
    vec![
        (
            with("/parts/0", "rules", json!({ "tries": 2 })),
            "/parts/0/rules/tries",
        ),
        (
            with(section, "rules", json!({ "may_skip": false })),
            "/parts/0/sections/0/rules/may_skip",
        ),
        (
            with(section, "rules", json!({ "may_be_incomplete": false })),
            "/parts/0/sections/0/rules/may_be_incomplete",
        ),
        (tried_too_often, "/parts/0/rules/tries"),
        (
            with(
                "",
                "instructions",
                json!("<p><script>alert(1)</script></p>"),
            ),
            "/instructions",
        ),
        (
            with(
                section,
                "instructions",
                json!(r#"<p><img src="map.png" alt="A map"/></p>"#),
            ),
            "/parts/0/sections/0/instructions",
        ),
    ]
}

/// The rules of a test part are taken by a section that states none, and
/// what neither states is left to QTI's default, but that explanations and
/// solutions may be shown.
#[test]
fn what_an_assembly_states_is_stated_in_the_words_of_qti() {
    let mut stated = assembly(1, &json!({ "least_time_seconds": 60 }));
    stated["instructions"] = json!("<p>Work &amp; think.</p>");
    stated["explanations_shown"] = json!("after_each_item");
    let part = &mut stated["parts"][0];
    part["rules"] = json!({
        "tries": 0,
        "may_be_incomplete": false,
        "may_comment": true,
        "may_read_again": false,
        "may_read_solutions": false,
    });
    part["sections"][1]["rules"] = json!({ "may_skip": false });

    let document = document_of(&stated, &[]);
    let document: String = document.lines().map(str::trim).collect();

    for written in [
        r#"<qti-time-limits min-time="60" max-time="5400"/>"#,
        r#"<qti-item-session-control max-attempts="0" show-feedback="true" allow-review="false" show-solution="false" allow-comment="true" validate-responses="true"/>"#,
        r#"<qti-item-session-control allow-skipping="false"/>"#,
        r#"<qti-rubric-block view="candidate" use="instructions"><qti-content-body><p>Work &amp; think.</p></qti-content-body></qti-rubric-block>"#,
    ] {
        assert_eq!(
            document.matches(written).count(),
            1,
            "{written} in {document}"
        );
    }
}

/// Each assembly that states a question set where it may not, with the member
/// that names why.
fn refused_question_sets() -> Vec<(Value, &'static str)> {
    let set = json!({ "question_set": "sec_01m92pkxq2ebc9va3d6mefk9v4" });
    let mut timed_set = set.clone();
    timed_set["time_limit_seconds"] = json!(600);
    let mut set_named_as_part = part(&json!([]));
    set_named_as_part["qti_identifier"] = json!("PU");
    set_named_as_part["sections"] = json!([set]);
    set_named_as_part["sections"][0]["qti_identifier"] = json!("PU");
    vec![
        (
            assembly(
                1,
                &json!({ "parts": [part(&json!([set, one_item(), set]))] }),
            ),
            "/parts/0/sections/2/question_set",
        ),
        (
            assembly(1, &json!({ "parts": [part(&json!([timed_set]))] })),
            "/parts/0/sections/0/time_limit_seconds",
        ),
        (
            assembly(
                1,
                &json!({ "parts": [part(&json!([{ "question_set": ITEM }]))] }),
            ),
            "/parts/0/sections/0/question_set",
        ),
        (
            assembly(1, &json!({ "parts": [set_named_as_part] })),
            "/parts/0/sections/0/qti_identifier",
        ),
    ]
}

/// Each assembly with a member that a template's document alone can state, or
/// that a part leaves to the test or its sections, and that member.
fn members_stated_elsewhere() -> Vec<(Value, &'static str)> {
    let table = json!([{ "points": 0, "score": 200 }]);
    let converted = json!([{ "of": [{ "part": 0 }], "table": table }]);
    let of_unit = |place: &str, member: &str| {
        let mut assembly = assembly(1, &json!({ "parts": [part(&json!([one_item()]))] }));
        let unit = assembly.pointer_mut(place).expect("a unit of the test");
        unit[member] = json!(60);
        assembly
    };
    let mut explained = assembly(1, &json!({}));
    explained["parts"][0]["rules"] = json!({ "explanations_shown": "after_test" });
    vec![
        (
            assembly(1, &json!({ "converted_scores": converted })),
            "/converted_scores",
        ),
        (
            assembly(1, &json!({ "score_table": table })),
            "/score_table",
        ),
        (
            of_unit("/parts/0", "least_time_seconds"),
            "/parts/0/least_time_seconds",
        ),
        (
            of_unit("/parts/0/sections/0", "least_time_seconds"),
            "/parts/0/sections/0/least_time_seconds",
        ),
        (
            of_unit("/parts/0/sections/0/items/0", "least_time_seconds"),
            "/parts/0/sections/0/items/0/least_time_seconds",
        ),
        (
            of_unit("/parts/0/sections/0/items/0", "time_limit_seconds"),
            "/parts/0/sections/0/items/0/time_limit_seconds",
        ),
        (
            of_unit("/parts/0", "navigation_mode"),
            "/parts/0/navigation_mode",
        ),
        (explained, "/parts/0/rules/explanations_shown"),
        (
            of_unit("/parts/0", "time_limit_seconds"),
            "/parts/0/time_limit_seconds",
        ),
        (of_unit("/parts/0", "instructions"), "/parts/0/instructions"),
        (of_unit("/parts/0", "pass_score"), "/parts/0/pass_score"),
        (of_unit("", "candidate_label"), "/candidate_label"),
        (of_unit("", "scores_by_topic"), "/scores_by_topic"),
        (
            of_unit("/parts/0", "candidate_label"),
            "/parts/0/candidate_label",
        ),
        (
            of_unit("/parts/0/sections/0", "candidate_label"),
            "/parts/0/sections/0/candidate_label",
        ),
    ]
}

/// Each assembly with a time out of its bounds, and that time.
fn refused_times() -> Vec<(Value, &'static str)> {
    let mut over_a_day = part(&json!([one_item(), one_item(), one_item()]));
    over_a_day["sections"][2]["time_limit_seconds"] = json!(86_401);
    vec![
        (
            assembly(
                1,
                &json!({ "time_limit_seconds": 600, "least_time_seconds": 900 }),
            ),
            "/least_time_seconds",
        ),
        (
            assembly(1, &json!({ "time_limit_seconds": 0 })),
            "/time_limit_seconds",
        ),
        (
            assembly(1, &json!({ "parts": [over_a_day] })),
            "/parts/0/sections/2/time_limit_seconds",
        ),
    ]
}

/// Each assembly whose `scores_shown` are refused, with the member that is.
fn refused_scores_shown() -> Vec<(Value, &'static str)> {
    let shown = |shown: Value| assembly(1, &json!({ "scores_shown": shown }));
    let named = "/scores_shown/without_topic_label";
    vec![
        (
            shown(json!({ "each": "section" })),
            "/scores_shown/total_label",
        ),
        (
            shown(json!({ "total_label": "a".repeat(101) })),
            "/scores_shown/total_label",
        ),
        (
            shown(json!({ "total_label": "Total", "each": "part" })),
            "/scores_shown/each",
        ),
        (
            shown(json!({ "total_label": "Total", "each": "topic", "without_topic_label": "" })),
            named,
        ),
        (
            shown(json!({
                "total_label": "Total",
                "each": "section",
                "without_topic_label": "Other",
            })),
            named,
        ),
    ]
}

/// Each assembly out of its bounds, with the member that names why.
fn refused_assemblies() -> Vec<(Value, &'static str)> {
    let section = |items: Value| json!({ "title": "Quadratics", "items": items });
    let named = |identifier: &str| {
        let mut named = part(&json!([one_item()]));
        named["qti_identifier"] = json!(identifier);
        named
    };
    let mut section_named_score = part(&json!([one_item()]));
    section_named_score["sections"][0]["qti_identifier"] = json!("SCORE");
    let mut section_named_as_part = named("PU");
    section_named_as_part["sections"][0]["qti_identifier"] = json!("PU");
    vec![
        (
            assembly(
                1,
                &json!({ "parts": [part(&json!([one_item()])), part(&json!([]))] }),
            ),
            "/parts/1/sections",
        ),
        (
            assembly(
                1,
                &json!({ "parts": [part(&json!([one_item(), section(json!([]))]))] }),
            ),
            "/parts/0/sections/1/items",
        ),
        (assembly(1000, &json!({})), "/parts"),
        (
            assembly(
                1,
                &json!({ "parts": vec![part(&json!(vec![one_item(); 51])); 2] }),
            ),
            "/parts",
        ),
        (assembly(1, &json!({ "parts": [] })), "/parts"),
        (assembly(1, &json!({ "title": "a".repeat(201) })), "/title"),
        (
            assembly(1, &json!({ "navigation_mode": "free" })),
            "/navigation_mode",
        ),
        (
            assembly(
                1,
                &json!({ "parts": [part(&json!([
                    { "title": "Quadratics", "select": 6, "items": vec![json!({ "item": ITEM }); 5] },
                ]))] }),
            ),
            "/parts/0/sections/0/select",
        ),
        (
            assembly(1, &json!({ "qti_identifier": "1 algebra" })),
            "/qti_identifier",
        ),
        (
            assembly(1, &json!({ "parts": [named("PU"), named("PU")] })),
            "/parts/1/qti_identifier",
        ),
        (
            assembly(1, &json!({ "parts": [section_named_score] })),
            "/parts/0/sections/0/qti_identifier",
        ),
        (
            assembly(1, &json!({ "parts": [named("SCORE")] })),
            "/parts/0/qti_identifier",
        ),
        (
            assembly(1, &json!({ "parts": [section_named_as_part] })),
            "/parts/0/sections/0/qti_identifier",
        ),
        (assembly(1, &json!({ "score_scale": "%" })), "/score_scale"),
        (
            assembly(
                1,
                &json!({ "parts": [part(&json!([section(json!([{ "item": ITEM, "version": 0 }]))]))] }),
            ),
            "/parts/0/sections/0/items/0/version",
        ),
    ]
}

/// platform/test-assembly#Set twice in one test
/// platform/test-assembly#Test part without a section
/// platform/test-assembly#Section without an item
/// platform/test-assembly#More than 100 sections
/// platform/test-assembly#More than 1,000 items
/// platform/test-assembly#Time limit of zero
/// platform/test-assembly#Time limit over 24 hours
/// platform/test-assembly#Selecting more than the section holds
/// platform/test-assembly#Two test parts of one identifier
/// platform/test-assembly#Section named SCORE
/// platform/test-assembly#Label of 101 characters
/// platform/test-assembly#Tries where answers are sent together
/// platform/test-assembly#Least time above the time limit
#[tokio::test]
async fn an_assembly_out_of_its_bounds_is_refused_naming_the_member() {
    let instance = Instance::start(NO_KERNEL).await;
    let organization = instance.database.store_organization("Northfield").await;
    let session = instance
        .staff_session(organization, "rina@example.org", &[Role::Author])
        .await;
    for (request, field) in [
        refused_assemblies(),
        refused_times(),
        members_stated_elsewhere(),
        refused_question_sets(),
        refused_pass_marks(),
        refused_scores_shown(),
        refused_rules(),
    ]
    .concat()
    {
        let answer = instance
            .with_session(Method::POST, "/v1/tests", &session)
            .json(&request)
            .send_checked()
            .await;
        assert_eq!(answer.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let problem: Value = answer.json();
        assert_eq!(problem["code"], "invalid_request");
        let fields: Vec<&Value> = problem["errors"]
            .as_array()
            .expect("the invalid fields")
            .iter()
            .map(|error| &error["field"])
            .collect();
        assert_eq!(fields, [field], "{problem}");
    }
}
