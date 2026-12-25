//! Sessions re-evaluated against another version of an item, and the content
//! that carries it.

use provatia_qti::Identifier;
use provatia_qti_runtime::{
    ItemKey, ItemVersionError, Move, RestoreError, Restored, TestInputError, TestSession,
};

use crate::support::{at, individual, key, test};

#[test]
fn a_session_reevaluated_against_a_version_with_another_outcome_runs_and_restores_with_it() {
    let content = individual();
    let first = key("I1");
    let version = crate::support::item_from(
        &include_str!("../../../../conformance/fixtures/runtime/submission/individual/item-1.xml")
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

#[test]
fn a_version_must_declare_the_template_variables_its_reference_gives_defaults_of() {
    let content = test("test-structure/template-default-nonlinear");
    let reference = Identifier::from_static("I1");
    let declaring = content.item(&reference).expect("the test has I1").clone();
    assert!(content.with_item_version(&reference, declaring).is_ok());
    let lacking = individual()
        .item(&reference)
        .expect("the test has I1")
        .clone();
    assert_eq!(
        content
            .with_item_version(&reference, lacking.clone())
            .map(drop),
        Err(ItemVersionError::TemplateDefault(Identifier::from_static(
            "POINTS"
        )))
    );
    let absent = Identifier::from_static("I9");
    assert_eq!(
        content.with_item_version(&absent, lacking).map(drop),
        Err(ItemVersionError::UnknownReference(absent))
    );
}
