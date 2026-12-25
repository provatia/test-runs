//! Sessions re-evaluated against another version of an item, and the content
//! that carries it.

use std::collections::BTreeMap;
use std::sync::Arc;

use provatia_qti::{AssessmentTest, Identifier, Single, VariableValue};
use provatia_qti_runtime::{
    ItemKey, ItemVersionError, Move, RestoreError, Restored, TestContent, TestInputError,
    TestSession,
};

use crate::support::{
    at, choice, constant, individual, integer, item_from, item_ref, item_with, key, plan, points,
    rule, section, test, test_part,
};

/// An item whose correct response is `B`.
const ITEM: &str = include_str!(
    "../../../../conformance/fixtures/runtime/outcome-processing/total-score/item.xml"
);

/// A test that presents the item `I1`, which `item` writes, and then `I2`,
/// the same with nothing changed: `rules` stands in the reference of the
/// first, `condition` in that of the second, and the outcome `TOTAL` is the
/// value of `total`.
fn content_of(item: &str, [rules, condition, total]: [&str; 3]) -> TestContent {
    let sections =
        section("S1", &item_ref("I1", rules)) + &section("S2", &item_ref("I2", condition));
    let part = test_part("P", ["linear", "individual"], &sections);
    let test = format!(
        r#"<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="T" title="T">
             <qti-outcome-declaration identifier="TOTAL" cardinality="single" base-type="float"/>
             {part}
             <qti-outcome-processing>
               <qti-set-outcome-value identifier="TOTAL">{total}</qti-set-outcome-value>
             </qti-outcome-processing>
           </qti-assessment-test>"#
    );
    let items = [("I1", item), ("I2", ITEM)].map(|(reference, item)| {
        (
            Identifier::from_static(reference),
            Arc::new(item_from(item)),
        )
    });
    let test = AssessmentTest::read(&test).expect("the test reads");
    TestContent::with_items(test, &BTreeMap::new(), items.into())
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

/// Both instances of `I1` have their template defaults as their part begins,
/// and the second begins after the first was re-evaluated.
///
/// qti/test-processing#Template default of a variable that a corrected item declares otherwise
#[test]
fn a_session_restores_with_a_version_that_declares_a_defaulted_variable_otherwise() {
    let five = constant("integer", "5");
    let default = rule(
        "qti-template-default",
        r#"template-identifier="POINTS""#,
        &five,
    );
    let selection = r#"<qti-selection select="2" with-replacement="true"/>"#;
    let drill = section("S1", &[selection, &item_ref("I1", &default)].concat());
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
    let mut session = TestSession::new(&content, at(0), 3);
    let keys = plan(&session, &content);
    session
        .begin(&content, at(0))
        .expect("the first instance begins");
    session
        .submit(&content, at(0), &keys[0])
        .expect("the first instance is submitted");
    session
        .reevaluate(&content, at(0), &keys[0], &version)
        .expect("nothing the candidate was shown differs");
    let versioned = content
        .with_item_version(&keys[0].reference, version)
        .expect("the version declares POINTS");
    let restored = |session: &TestSession| {
        TestSession::restore(&versioned, &session.save(), Restored::All)
            .expect("the session restores with the version")
    };
    assert_eq!(restored(&session), session);
    session
        .navigate(&versioned, at(0), Move::To(keys[1].clone()))
        .expect("the part is nonlinear");
    session
        .begin(&versioned, at(0))
        .expect("the second instance begins");
    assert_eq!(restored(&session), session, "with an item begun since");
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
            matches!(lacking, Err(ItemVersionError::Test(_))),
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
