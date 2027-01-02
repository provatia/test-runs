//! Sessions re-evaluated against another version of an item, and the content
//! that carries it.

use std::collections::BTreeMap;
use std::sync::Arc;

use provatia_qti::{AssessmentTest, Identifier, Single, VariableValue};
use provatia_qti_runtime::{
    AnnulmentError, ItemKey, ItemVersionError, Move, RestoreError, Restored, StoppedProcessing,
    TestContent, TestInputError, TestSession, TestState,
};

use crate::support::{
    at, choice, constant, individual, integer, item_from, item_ref, item_with, key, plan, points,
    rule, section, test, test_part,
};

/// An item whose correct response is `B`.
const ITEM: &str = include_str!(
    "../../../../conformance/fixtures/runtime/outcome-processing/total-score/item.xml"
);

const LINEAR: [&str; 2] = ["linear", "individual"];

/// A test that presents the item `I1`, which `item` writes, and then `I2`,
/// the same with nothing changed: `rules` stands in the reference of the
/// first, `condition` in that of the second, and the outcome `TOTAL` is the
/// value of `total`.
fn content_of(item: &str, [rules, condition, total]: [&str; 3]) -> TestContent {
    let sections =
        section("S1", &item_ref("I1", rules)) + &section("S2", &item_ref("I2", condition));
    content_in(&test_part("P", LINEAR, &sections), [item, ITEM], total)
}

/// A test of the parts `parts`, which present the items `I1` and `I2`, which
/// `items` write, its outcome `TOTAL` the value of `total`.
fn content_in(parts: &str, items: [&str; 2], total: &str) -> TestContent {
    let test = format!(
        r#"<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="T" title="T">
             <qti-outcome-declaration identifier="TOTAL" cardinality="single" base-type="float"/>
             {parts}
             <qti-outcome-processing>
               <qti-set-outcome-value identifier="TOTAL">{total}</qti-set-outcome-value>
             </qti-outcome-processing>
           </qti-assessment-test>"#
    );
    let references = ["I1", "I2"].map(Identifier::from_static);
    let items = items.map(|item| Arc::new(item_from(item)));
    let test = AssessmentTest::read(&test).expect("the test reads");
    TestContent::with_items(
        test,
        &BTreeMap::new(),
        references.into_iter().zip(items).collect(),
    )
    .expect("the runtime runs the test")
}

/// The candidate answers `A` to `I1` alone.
///
/// qti/test-processing#Correct answers counted after the key is corrected
/// qti/test-processing#Points of a response the test maps
#[test]
fn outcome_processing_after_a_re_evaluation_reads_what_the_version_declares() {
    let correct = |choice: &str| {
        let value = format!("<qti-value>{choice}</qti-value>");
        ITEM.replace("<qti-value>B</qti-value>", &value)
    };
    let bounded = |maximum: &str| {
        let bounds = format!(r#"base-type="float" normal-maximum="{maximum}"/>"#);
        ITEM.replace(r#"base-type="float"/>"#, &bounds)
    };
    let mapped = |points: &str| {
        let mapping = format!(
            r#"</qti-correct-response><qti-mapping><qti-map-entry map-key="A" mapped-value="{points}"/></qti-mapping>"#
        );
        ITEM.replace("</qti-correct-response>", &mapping)
    };
    for (total, item, version, before, after) in [
        (
            r#"<qti-sum><qti-number-correct/><qti-base-value base-type="float">0</qti-base-value></qti-sum>"#,
            correct("B"),
            correct("A"),
            0.0,
            1.0,
        ),
        (
            r#"<qti-sum><qti-outcome-maximum section-identifier="S1" outcome-identifier="SCORE"/></qti-sum>"#,
            bounded("1"),
            bounded("2"),
            1.0,
            2.0,
        ),
        (
            r#"<qti-map-response identifier="I1.RESPONSE"/>"#,
            mapped("1"),
            mapped("2"),
            1.0,
            2.0,
        ),
    ] {
        let content = content_of(&item, ["", "", total]);
        let first = key("I1");
        let mut session = TestSession::new(&content, at(0), 7);
        session.begin(&content, at(0)).expect("I1 begins");
        session
            .respond(&content, at(0), &first, choice("A"))
            .expect("I1 is open");
        session.end_test(&content, at(0)).expect("the test ends");
        let outcome = Identifier::from_static("TOTAL");
        let points = |points| Some(VariableValue::Single(Single::Float(points)));
        assert_eq!(
            session.outcome(&outcome).cloned(),
            points(before),
            "{total}"
        );
        session
            .reevaluate(&content, at(0), &first, &item_from(&version))
            .expect("the version declares the same variables");
        assert_eq!(session.outcome(&outcome).cloned(), points(after), "{total}");
    }
}

/// The item `I1`, worth 5 points for `B`, is annulled once the attempt has
/// ended, and before one starts.
///
/// qti/test-processing#Item annulled for each candidate it was given to
/// qti/test-processing#Annulled item that declares its difficulty
/// qti/test-processing#Annulled item on another route
#[test]
fn an_annulled_item_has_its_points_for_each_candidate_it_was_given_to() {
    let mapped = r#"</qti-correct-response><qti-mapping><qti-map-entry map-key="B" mapped-value="5"/></qti-mapping>"#;
    let difficulty = r#"<qti-outcome-declaration identifier="DIFFICULTY" cardinality="single" base-type="float" normal-maximum="3"><qti-default-value><qti-value>0.5</qti-value></qti-default-value></qti-outcome-declaration>"#;
    let item = ITEM
        .replace(
            r#"base-type="float"/>"#,
            &format!(r#"base-type="float" normal-maximum="5"/>{difficulty}"#),
        )
        .replace("</qti-correct-response>", mapped)
        .replace("match_correct", "map_response");
    let worth_5 = Arc::new(item_from(&item));
    let annulled = worth_5.annulled(&worth_5);
    let annulled = Arc::new(annulled.expect("its score has a greatest value"));
    let first = key("I1");
    let never = rule(
        "qti-pre-condition",
        "",
        &format!(
            "<qti-match>{}{}</qti-match>",
            constant("integer", "1"),
            constant("integer", "2")
        ),
    );
    let outcome = Identifier::from_static("TOTAL");
    let sum = r#"<qti-sum><qti-test-variables variable-identifier="SCORE"/></qti-sum>"#;
    let declared = r#"<qti-variable identifier="I1.DIFFICULTY"/>"#;
    let right = r#"<qti-sum><qti-number-correct/><qti-base-value base-type="float">0</qti-base-value></qti-sum>"#;
    let wrong = r#"<qti-sum><qti-number-incorrect/><qti-base-value base-type="float">0</qti-base-value></qti-sum>"#;
    for (condition, answer, [before, points], is_right) in [
        ("", Some("B"), [5.0, 5.0], [1.0, 0.0]),
        ("", Some("A"), [0.0, 5.0], [1.0, 0.0]),
        ("", None, [0.0, 5.0], [1.0, 0.0]),
        (&*never, None, [0.0, 0.0], [0.0, 0.0]),
    ] {
        for (total, scored) in [
            (sum, points),
            (declared, 0.5),
            (right, is_right[0]),
            (wrong, is_right[1]),
        ] {
            let content = content_of(&item, [condition, "", total]);
            let ended = |content: &TestContent| {
                let mut session = TestSession::new(content, at(0), 7);
                if let Some(answer) = answer {
                    session.begin(content, at(0)).expect("I1 begins");
                    session
                        .respond(content, at(0), &first, choice(answer))
                        .expect("I1 is open");
                }
                session.end_test(content, at(0)).expect("the test ends");
                session
            };
            let read = |session: &TestSession| match session.outcome(&outcome) {
                Some(VariableValue::Single(Single::Float(total))) => *total,
                other => panic!("TOTAL is {other:?}"),
            };
            let mut session = ended(&content);
            if total == sum {
                assert_eq!(read(&session), before, "{answer:?}");
            }
            session
                .reevaluate(&content, at(0), &first, &annulled)
                .expect("the item is annulled");
            assert_eq!(read(&session), scored, "{condition:?}, {answer:?}, {total}");
            let carrying = content
                .with_item_version(&first.reference, Arc::clone(&annulled))
                .expect("the test runs with the item");
            let restored = TestSession::restore(&carrying, &session.save(), Restored::All);
            assert_eq!(restored.expect("the session restores"), session);
            let items = [
                (first.reference.clone(), Arc::clone(&annulled)),
                (Identifier::from_static("I2"), Arc::new(item_from(ITEM))),
            ];
            let started_after =
                TestContent::with_items(content.test().clone(), &BTreeMap::new(), items.into())
                    .expect("the runtime runs the test");
            assert_eq!(
                read(&ended(&started_after)),
                scored,
                "{condition:?}, {answer:?}, {total}, annulled before the start"
            );
        }
    }
}

/// Three candidates give no answer: one goes on from `I1`, one ends the test
/// there, and one before they open it. A gate stands before `I2`, which is
/// annulled: the rule of the last item of a test part, or a pre-condition
/// that reads what `I1` gives whoever leaves it as it is.
///
/// qti/test-processing#Annulled item behind a gate
#[test]
fn an_annulled_item_gives_its_points_to_nobody_a_gate_would_have_kept_from_it() {
    let total = |comparison: &str, points: &str| {
        let points = constant("float", points);
        format!(r#"<{comparison}><qti-variable identifier="TOTAL"/>{points}</{comparison}>"#)
    };
    let bounded = r#"base-type="float" normal-maximum="5"/>"#;
    let worth_5 = ITEM.replace(r#"base-type="float"/>"#, bounded);
    let leaving = rule(
        "qti-branch-rule",
        r#"target="EXIT_TEST""#,
        &total("qti-lt", "1"),
    );
    let of_part = test_part("P1", LINEAR, &section("S1", &item_ref("I1", &leaving)))
        + &test_part("P2", LINEAR, &section("S2", &item_ref("I2", "")));
    let entered_from = |points: &str| {
        let condition = rule("qti-pre-condition", "", &total("qti-gte", points));
        let items = item_ref("I1", "") + &item_ref("I2", &condition);
        test_part("P", LINEAR, &section("S", &items))
    };
    let costing = ITEM.replace(
        r#"<qti-response-processing template="https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/match_correct.xml"/>"#,
        r#"<qti-response-processing><qti-response-condition><qti-response-if>
             <qti-is-null><qti-variable identifier="RESPONSE"/></qti-is-null>
             <qti-set-outcome-value identifier="SCORE"><qti-base-value base-type="float">-1</qti-base-value></qti-set-outcome-value>
           </qti-response-if></qti-response-condition></qti-response-processing>"#,
    );
    let answered = ITEM.replace(
        "<qti-correct-response>",
        "<qti-default-value><qti-value>B</qti-value></qti-default-value><qti-correct-response>",
    );
    let sum = r#"<qti-sum><qti-test-variables variable-identifier="SCORE"/></qti-sum>"#;
    let second = key("I2");
    for (gate, parts, item, given) in [
        ("the rule of the last item", of_part, ITEM, false),
        ("an item left empty", entered_from("0"), &costing, false),
        ("a default response", entered_from("1"), &answered, true),
    ] {
        let content = content_in(&parts, [item, &worth_5], sum);
        let item = Arc::new(item_from(&worth_5));
        let annulled = item
            .annulled(&item)
            .expect("its score has a greatest value");
        for (opens, goes_on) in [(true, true), (true, false), (false, false)] {
            let mut session = TestSession::new(&content, at(0), 7);
            if opens {
                session.begin(&content, at(0)).expect("I1 begins");
            }
            if goes_on {
                session
                    .navigate(&content, at(0), Move::Next)
                    .expect("I1 may be left empty");
            }
            if session.state() != TestState::Closed {
                session.end_test(&content, at(0)).expect("the test ends");
            }
            session
                .reevaluate(&content, at(0), &second, &annulled)
                .expect("the item is annulled");
            let carrying = content
                .with_item_version(&second.reference, annulled.clone())
                .expect("the test runs with the item");
            let has_points = session.annulled_items(&carrying).next().is_some();
            assert_eq!(has_points, given, "{gate}, {opens}, {goes_on}");
            let score = session
                .item_session(&carrying, &second)
                .and_then(|item| item.variable(&Identifier::from_static("SCORE")));
            let points = if given { 5.0 } else { 0.0 };
            let points = VariableValue::Single(Single::Float(points));
            assert_eq!(score, Some(points), "{gate}, {opens}, {goes_on}");
        }
    }
}

/// The points of an annulled item rest on none of its processing, and those
/// of a version that takes its place do again.
///
/// qti/test-processing#Annulled item whose processing stopped
#[test]
fn an_annulled_item_whose_template_processing_stopped_has_its_points_and_awaits_none() {
    let text = "a".repeat(1_600);
    let item = ITEM.replace(
        r#"base-type="float"/>"#,
        &format!(
            r#"base-type="float" normal-maximum="5"/>
               <qti-template-declaration identifier="COPIES" cardinality="ordered" base-type="string"/>
               <qti-template-processing>
                 <qti-set-template-value identifier="COPIES"><qti-repeat number-repeats="65536"><qti-base-value base-type="string">{text}</qti-base-value></qti-repeat></qti-set-template-value>
               </qti-template-processing>"#
        ),
    );
    let stopping = Arc::new(item_from(&item));
    let annulled = stopping.annulled(&stopping);
    let annulled = Arc::new(annulled.expect("its score has a greatest value"));
    let sum = r#"<qti-sum><qti-test-variables variable-identifier="SCORE"/></qti-sum>"#;
    let content = content_of(&item, ["", "", sum]);
    let first = key("I1");
    let total = Identifier::from_static("TOTAL");
    let scored = |session: &TestSession, content: &TestContent| {
        let item = session.item_session(content, &first);
        (
            session.outcome(&total).cloned(),
            item.expect("I1 was given").stopped_processing(),
            session.unsettled_outcomes(content).len(),
        )
    };
    let points = |points| Some(VariableValue::Single(Single::Float(points)));
    let awaited = (points(0.0), Some(StoppedProcessing::Template), 1);

    let mut session = TestSession::new(&content, at(0), 7);
    session.begin(&content, at(0)).expect("I1 begins");
    session
        .respond(&content, at(0), &first, choice("A"))
        .expect("I1 is open");
    session.end_test(&content, at(0)).expect("the test ends");
    assert_eq!(scored(&session, &content), awaited);

    session
        .reevaluate(&content, at(0), &first, &annulled)
        .expect("the item is annulled");
    let carrying = content
        .with_item_version(&first.reference, annulled)
        .expect("the test runs with the item");
    assert_eq!(scored(&session, &carrying), (points(5.0), None, 0));

    session
        .reevaluate(&carrying, at(0), &first, &stopping)
        .expect("the version declares the same variables");
    let carrying = content
        .with_item_version(&first.reference, stopping)
        .expect("the test runs with the item");
    assert_eq!(scored(&session, &carrying), awaited);
}

/// qti/test-processing#Item that names no greatest score
#[test]
fn an_item_without_a_greatest_score_or_scored_by_a_person_is_not_annulled() {
    let score = Identifier::from_static("SCORE");
    let bounded = |more: &str| {
        let declared = format!(r#"base-type="float" normal-maximum="5"{more}/>"#);
        ITEM.replace(r#"base-type="float"/>"#, &declared)
    };
    let penalty = r#"/><qti-outcome-declaration identifier="PENALTY" cardinality="single" base-type="float" normal-maximum="1""#;
    let penalized = bounded(penalty).replace(
        r#"<qti-response-processing template="https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/match_correct.xml"/>"#,
        &format!(
            r#"<qti-response-processing>
                 <qti-set-outcome-value identifier="SCORE">{}</qti-set-outcome-value>
                 <qti-set-outcome-value identifier="PENALTY">{}</qti-set-outcome-value>
               </qti-response-processing>"#,
            constant("float", "0"),
            constant("float", "1")
        ),
    );
    let unscored = ITEM
        .replace(
            r#"<qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>"#,
            r#"<qti-outcome-declaration identifier="DIFFICULTY" cardinality="single" base-type="float" normal-maximum="3"/>"#,
        )
        .replace(
            r#"<qti-response-processing template="https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/match_correct.xml"/>"#,
            "",
        );
    for (item, refused) in [
        (
            ITEM.to_owned(),
            AnnulmentError::NoHighestScore(score.clone()),
        ),
        (
            bounded(r#" external-scored="human""#),
            AnnulmentError::ScoredExternally(score),
        ),
        (
            penalized,
            AnnulmentError::NoHighestScore(Identifier::from_static("PENALTY")),
        ),
        (unscored, AnnulmentError::NoScore),
    ] {
        let item = Arc::new(item_from(&item));
        assert_eq!(item.annulled(&item).map(drop), Err(refused));
    }
}

/// qti/test-processing#Version that renames the score
#[test]
fn a_version_that_declares_an_outcome_otherwise_or_not_at_all_is_rejected() {
    let sum = r#"<qti-sum><qti-test-variables variable-identifier="SCORE"/></qti-sum>"#;
    let processing = r#"<qti-response-processing template="https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/match_correct.xml"/>"#;
    let score = r#"identifier="SCORE" cardinality="single" base-type="float""#;
    let points = r#"identifier="POINTS" cardinality="single" base-type="float""#;
    let declaring = |other: &str| ITEM.replace(processing, "").replace(score, other);
    let first = key("I1");
    for (outcome, declared, other) in [
        ("SCORE", score, points),
        (
            "POINTS",
            points,
            r#"identifier="POINTS" cardinality="single" base-type="integer""#,
        ),
        (
            "POINTS",
            points,
            r#"identifier="POINTS" cardinality="multiple" base-type="float""#,
        ),
    ] {
        let content = content_of(&declaring(declared), ["", "", sum]);
        let mut session = TestSession::new(&content, at(0), 7);
        session.end_test(&content, at(0)).expect("the test ends");
        let before = session.clone();
        let version = item_from(&declaring(other));
        let rejection = ItemVersionError::Outcome {
            reference: first.reference.clone(),
            outcome: Identifier::from_static(outcome),
        };
        assert_eq!(
            session.reevaluate(&content, at(0), &first, &version),
            Err(TestInputError::ItemVersion(rejection.clone())),
            "{other}"
        );
        assert_eq!(session, before, "{other}");
        let carried = content.with_item_version(&first.reference, version);
        assert_eq!(carried.map(drop), Err(rejection), "{other}");
    }
}

/// qti/test-processing#Version without the explanation
#[test]
fn a_version_may_lack_the_outcome_that_shows_an_explanation_where_no_rule_reads_it() {
    let explained = ITEM
        .replace(
            "<qti-item-body>",
            r#"<qti-outcome-declaration identifier="FEEDBACK" cardinality="single" base-type="identifier">
                 <qti-default-value><qti-value>WHY</qti-value></qti-default-value>
               </qti-outcome-declaration>
               <qti-item-body>"#,
        )
        .replace(
            "</qti-item-body>",
            r#"<qti-feedback-block outcome-identifier="FEEDBACK" identifier="WHY" show-hide="show"><qti-content-body><p>3</p></qti-content-body></qti-feedback-block></qti-item-body>"#,
        );
    let version = item_from(&ITEM.replace("<qti-value>B<", "<qti-value>A<"));
    let first = key("I1");
    let sum = r#"<qti-sum><qti-test-variables variable-identifier="SCORE"/></qti-sum>"#;
    let content = content_of(&explained, ["", "", sum]);
    let mut session = TestSession::new(&content, at(0), 7);
    session.begin(&content, at(0)).expect("I1 begins");
    session
        .respond(&content, at(0), &first, choice("A"))
        .expect("I1 is open");
    session.end_test(&content, at(0)).expect("the test ends");
    session
        .reevaluate(&content, at(0), &first, &version)
        .expect("nothing but the explanation is gone");
    let versioned = content
        .with_item_version(&first.reference, version.clone())
        .expect("no rule of the test reads the explanation");
    assert_eq!(
        session.outcome(&Identifier::from_static("TOTAL")),
        Some(&VariableValue::Single(Single::Float(1.0)))
    );
    let restored = TestSession::restore(&versioned, &session.save(), Restored::All)
        .expect("the session restores with the version");
    assert_eq!(restored, session);

    let shown = constant("identifier", "WHY");
    let reading =
        format!(r#"<qti-match><qti-variable identifier="I1.FEEDBACK"/>{shown}</qti-match>"#);
    let content = content_of(
        &explained,
        ["", &rule("qti-pre-condition", "", &reading), sum],
    );
    let refused = content.with_item_version(&first.reference, version);
    assert!(
        matches!(refused, Err(ItemVersionError::Test(_))),
        "{refused:?}"
    );
}

#[test]
fn a_session_reevaluated_against_a_version_with_another_outcome_runs_and_restores_with_it() {
    let content = individual();
    let first = key("I1");
    let version = item_from(
        &include_str!("../../../../conformance/fixtures/runtime/submission/individual/item.xml")
            .replacen(
                "<qti-outcome-declaration",
                r#"<qti-outcome-declaration identifier="BONUS" cardinality="single" base-type="float"/>
                   <qti-outcome-declaration"#,
                1,
            ),
    );
    let mut session = TestSession::new(&content, at(0), 3);
    session
        .end_test(&content, at(1_000))
        .expect("the test ends");
    session
        .reevaluate(&content, at(2_000), &first, &version)
        .expect("the version declares the same responses");
    let versioned = content
        .with_item_version(&first.reference, version.clone())
        .expect("the test has I1");
    let before = session.clone();
    assert_eq!(
        session.reevaluate(&content, at(3_000), &first, &version),
        Err(TestInputError::OtherContent),
        "the content no longer carries the item the session runs"
    );
    assert_eq!(session, before);
    session
        .reevaluate(&versioned, at(3_000), &first, &version)
        .expect("the content carries the version");
    let restored = TestSession::restore(&versioned, &session.save(), Restored::All)
        .expect("the session restores with the version");
    assert_eq!(restored, session);
    let mut unchanged = TestSession::new(&content, at(0), 3);
    unchanged
        .end_test(&content, at(1_000))
        .expect("the test ends");
    let same = content
        .item(&first.reference)
        .expect("the test has I1")
        .clone();
    let carrying = content
        .with_item_version(&first.reference, same)
        .expect("the test has I1");
    let unversioned = TestSession::restore(&carrying, &unchanged.save(), Restored::All)
        .map(|_| ())
        .expect_err("no item of the session was re-evaluated");
    assert!(matches!(
        unversioned,
        RestoreError::ItemVersion(reference) if reference == first.reference
    ));
    let unversioned = TestSession::restore_items(&carrying, &unchanged.save())
        .map(|_| ())
        .expect_err("no item held was re-evaluated");
    assert!(matches!(
        unversioned,
        RestoreError::ItemVersion(reference) if reference == first.reference
    ));
}

/// The version declares what the item it replaces does, as one with only its
/// correct response mended.
#[test]
fn a_session_runs_with_the_version_of_an_item_it_was_reevaluated_against_and_no_other() {
    let content = individual();
    let first = key("I1");
    let version = content
        .item(&first.reference)
        .expect("the test has I1")
        .clone();
    let versioned = content
        .with_item_version(&first.reference, version.clone())
        .expect("the test has I1");
    let mut session = TestSession::new(&content, at(0), 3);
    session
        .end_test(&content, at(1_000))
        .expect("the test ends");
    assert_eq!(
        session
            .clone()
            .reevaluate(&versioned, at(2_000), &first, &version),
        Err(TestInputError::OtherContent),
        "the session was not re-evaluated against the version"
    );
    session
        .reevaluate(&content, at(2_000), &first, &version)
        .expect("the version declares the same variables");
    assert_eq!(
        session
            .clone()
            .reevaluate(&content, at(3_000), &first, &version),
        Err(TestInputError::OtherContent),
        "the session no longer runs the item the content was built with"
    );
    session
        .reevaluate(&versioned, at(3_000), &first, &version)
        .expect("the content carries the version");
}

#[test]
fn the_other_instances_of_an_item_reevaluated_once_run_and_restore_with_its_version() {
    let content = test("selection/with-replacement");
    let mut session = TestSession::new(&content, at(0), 3);
    let keys: Vec<ItemKey> = session
        .presented_items(&content)
        .map(|(key, _)| key.clone())
        .collect();
    let (first, second) = (&keys[0], &keys[1]);
    session
        .begin(&content, at(0))
        .expect("the first instance begins");
    session
        .submit(&content, at(1_000), first)
        .expect("the first instance is submitted");
    let version = content
        .item(&first.reference)
        .expect("the test has I1")
        .clone();
    session
        .reevaluate(&content, at(2_000), first, &version)
        .expect("the first instance is closed");
    let versioned = content
        .with_item_version(&first.reference, version)
        .expect("the test has I1");
    session
        .navigate(&versioned, at(3_000), Move::To(second.clone()))
        .expect("the second instance takes input with the version");
    session
        .begin(&versioned, at(3_000))
        .expect("the second instance begins");
    let restored = TestSession::restore(&versioned, &session.save(), Restored::All)
        .expect("one instance of I1 was re-evaluated");
    assert_eq!(restored, session);
    let mut saved = session.save();
    saved.items.remove(&0);
    let plan = keys.clone();
    TestSession::restore(&versioned, &saved, Restored::Held(&plan))
        .expect("the re-evaluated instance may be left out");
    let lacking = TestSession::restore(&content, &session.save(), Restored::All)
        .map(|_| ())
        .expect_err("the content lacks the version");
    assert!(matches!(
        lacking,
        RestoreError::ItemVersion(reference) if reference == first.reference
    ));
}

/// The candidate answers `A` to both instances of `I1`, whose correct
/// response is `B`; it is `A` in the first version and `B` again in the
/// second, and each declares an outcome that the item before it does not.
///
/// qti/test-processing#Item drawn twice corrected by a version with another outcome
#[test]
fn each_instance_of_an_item_is_reevaluated_against_versions_with_another_outcome() {
    let selection = r#"<qti-selection select="2" with-replacement="true"/>"#;
    let drill = section("S1", &[selection, &item_ref("I1", "")].concat());
    let content = points(&[test_part("P1", ["nonlinear", "individual"], &drill)]);
    let mut session = TestSession::new(&content, at(0), 3);
    let keys = plan(&session, &content);
    for key in &keys {
        session
            .navigate(&content, at(0), Move::To(key.clone()))
            .expect("the part is nonlinear");
        session.begin(&content, at(0)).expect("the instance begins");
        session
            .respond(&content, at(0), key, choice("A"))
            .expect("the instance is open");
        session
            .submit(&content, at(0), key)
            .expect("the instance is open");
    }
    let mut carried = content;
    for (correct, outcomes, total) in [("A", &["BONUS"][..], 2), ("B", &["BONUS", "MALUS"], 0)] {
        let version = item_with("test-structure/template-default-nonlinear", |item| {
            let declared: Vec<String> = outcomes
                .iter()
                .map(|outcome| {
                    format!(r#"<qti-outcome-declaration identifier="{outcome}" cardinality="single" base-type="float"/>"#)
                })
                .collect();
            item.replace(
                "<qti-value>B</qti-value>",
                &format!("<qti-value>{correct}</qti-value>"),
            )
            .replacen(
                "<qti-outcome-declaration",
                &(declared.concat() + "<qti-outcome-declaration"),
                1,
            )
        });
        session
            .reevaluate(&carried, at(0), &keys[0], &version)
            .expect("the version declares the same responses");
        carried = carried
            .with_item_version(&keys[0].reference, version.clone())
            .expect("the version declares the outcomes delivered");
        session
            .reevaluate(&carried, at(0), &keys[1], &version)
            .expect("the other instance is of the item before the version");
        let counted = session.outcome(&Identifier::from_static("TOTAL"));
        assert_eq!(counted, Some(&integer(total)), "{correct}");
        let restored = TestSession::restore(&carried, &session.save(), Restored::All)
            .expect("the session restores with the version");
        assert_eq!(restored, session, "{correct}");
    }
}

/// The test of interpretation INT-082 of the conformance suite.
///
/// qti/test-processing#Version that retypes a variable with a template default
#[test]
fn a_version_that_retypes_a_variable_with_a_template_default_is_rejected() {
    let default = rule(
        "qti-template-default",
        r#"template-identifier="POINTS""#,
        &constant("integer", "5"),
    );
    let drill = section("S1", &item_ref("I1", &default));
    let content = points(&[test_part("P1", ["nonlinear", "individual"], &drill)]);
    let version = item_with("test-structure/template-default-nonlinear", |item| {
        item.replace(
            r#"identifier="POINTS" cardinality="single" base-type="integer""#,
            r#"identifier="POINTS" cardinality="single" base-type="float""#,
        )
        .replace(
            r#"<qti-variable identifier="POINTS"/>"#,
            r#"<qti-truncate><qti-variable identifier="POINTS"/></qti-truncate>"#,
        )
    });
    let first = key("I1");
    let mut session = TestSession::new(&content, at(0), 3);
    session.begin(&content, at(0)).expect("I1 begins");
    session
        .submit(&content, at(0), &first)
        .expect("I1 is submitted");
    let before = session.clone();
    assert_eq!(
        session.reevaluate(&content, at(0), &first, &version),
        Err(TestInputError::ItemVersion(
            ItemVersionError::TemplateDefault {
                reference: Identifier::from_static("I1"),
                template: Identifier::from_static("POINTS"),
            }
        ))
    );
    assert_eq!(session, before);
}

/// A template default, a branch rule, a pre-condition, and outcome
/// processing each read the template variable `N` of `I1`.
#[test]
fn a_version_must_declare_each_variable_that_a_rule_of_the_test_reads() {
    let one = constant("float", "1");
    let reading = r#"<qti-variable identifier="I1.N"/>"#;
    let equal = format!("<qti-equal>{reading}{one}</qti-equal>");
    let default = rule("qti-template-default", r#"template-identifier="N""#, &one);
    let branch = rule("qti-branch-rule", r#"target="EXIT_TEST""#, &equal);
    let condition = rule("qti-pre-condition", "", &equal);
    let declaring = ITEM.replace(
        "<qti-item-body>",
        r#"<qti-template-declaration identifier="N" cardinality="single" base-type="float"/><qti-item-body>"#,
    );
    let reference = Identifier::from_static("I1");
    for rules in [
        [&*default, "", &*one],
        [&branch, "", &one],
        ["", &condition, &one],
        ["", "", reading],
    ] {
        let content = content_of(&declaring, rules);
        assert!(
            content
                .with_item_version(&reference, item_from(&declaring))
                .is_ok()
        );
        let lacking = content.with_item_version(&reference, item_from(ITEM));
        assert!(
            matches!(
                lacking,
                Err(ItemVersionError::Test(_) | ItemVersionError::TemplateDefault { .. })
            ),
            "{rules:?}"
        );
    }
    let absent = Identifier::from_static("I9");
    let content = content_of(ITEM, ["", "", &one]);
    assert_eq!(
        content
            .with_item_version(&absent, item_from(ITEM))
            .map(drop),
        Err(ItemVersionError::UnknownReference(absent))
    );
}
