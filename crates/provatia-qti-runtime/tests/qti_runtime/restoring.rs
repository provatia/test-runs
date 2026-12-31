//! Why a saved session does not restore with the content given: a version or
//! a shape this build does not read, a plan that is not whole or not of the
//! test, and a state no input leaves.

use std::collections::BTreeMap;

use provatia_qti::{AssessmentItem, Identifier, Single, VariableValue};
use provatia_qti_runtime::{
    AnnulmentError, ExternalScore, ItemContent, ItemInputError, ItemSession, ItemState, LostPart,
    Move, RestoreError, Restored, SavedTestSession, StoppedProcessing, TestContent, TestInputError,
    TestSession,
};
use serde_json::{Value as Json, json};

use crate::support::{
    self, at, choice, held, individual, individual_with, key, plan, restore_failure,
    stored_session, unsettled,
};

/// Why `saved`, a session whose walk through the test is out of order, does
/// not restore, though each of its parts restores as ended.
fn walk_failure(content: &TestContent, saved: &SavedTestSession) -> RestoreError {
    let (_, lost) = restored_as_ended(content, saved);
    assert!(lost.is_empty(), "{lost:?}");
    restore_failure(content, saved)
}

/// The session of `saved` restored as ended, and what of it did not restore.
fn restored_as_ended(
    content: &TestContent,
    saved: &SavedTestSession,
) -> (TestSession, Vec<LostPart>) {
    TestSession::restore_ended(content, saved).expect("the session restores as ended")
}

/// A session of [`individual`] whose candidate has answered both items right,
/// and submitted neither.
fn both_answered(content: &TestContent) -> TestSession {
    let mut session = TestSession::new(content, at(0), 3);
    for (item, begun, answered) in [("I1", 0, 5_000), ("I2", 5_000, 9_000)] {
        session.begin(content, at(begun)).expect("the item begins");
        session
            .respond(content, at(answered), &key(item), choice("B"))
            .expect("the item takes the answer");
        if item == "I1" {
            session
                .navigate(content, at(answered), Move::Next)
                .expect("the candidate moves on");
        }
    }
    session
}

/// The test's `SCORE` in `session`.
fn score(session: &TestSession) -> Option<&VariableValue> {
    session.outcome(&Identifier::from_static("SCORE"))
}

#[test]
fn a_session_restored_with_only_its_items_rejects_keys_no_plan_of_its_test_holds() {
    let content = individual();
    let session = TestSession::new(&content, at(0), 3);
    let restore_failure = |saved: &SavedTestSession| {
        TestSession::restore_items(&content, saved)
            .map(|_| ())
            .expect_err("the keys belong to no plan")
    };
    let mut repeated = session.save();
    repeated
        .items
        .get_mut(&1)
        .expect("the test has I2")
        .reference = Identifier::from_static("I1");
    assert!(matches!(
        restore_failure(&repeated),
        RestoreError::ReferenceMismatch(reference) if reference.as_str() == "I1"
    ));
    let mut elsewhere = held(&session.save(), &[1]);
    elsewhere
        .items
        .get_mut(&1)
        .expect("the test has I2")
        .reference = Identifier::from_static("I1");
    assert!(
        matches!(
            restore_failure(&elsewhere),
            RestoreError::ReferenceMismatch(reference) if reference.as_str() == "I1"
        ),
        "the content fixes I1 at the first position"
    );
}

/// qti/test-processing#Saved session naming an item the test lacks
#[test]
fn a_session_saved_with_other_content_is_rejected_naming_what_the_content_lacks() {
    let content = individual();
    let mut session = TestSession::new(&content, at(0), 3);
    session
        .navigate(&content, at(0), Move::To(key("I2")))
        .expect("the second item is available");
    let without_second = individual_with(|test| {
        test.replace(
            r#"<qti-assessment-item-ref identifier="I2" href="item.xml"/>"#,
            "",
        )
    });
    let error = TestSession::restore(&without_second, &session.save(), Restored::All)
        .map(|_| ())
        .expect_err("the session names I2");
    assert!(matches!(
        &error,
        RestoreError::UnknownReference(reference) if reference.as_str() == "I2"
    ));
    assert_eq!(
        error.to_string(),
        "the saved session names I2, which the test's content lacks"
    );
}

/// qti/test-processing#Saved session naming a section as an item reference
#[test]
fn a_section_saved_as_an_item_reference_is_rejected_naming_it() {
    let content = individual();
    let session = TestSession::new(&content, at(0), 3);
    let mut saved = session.save();
    saved.items.get_mut(&0).expect("the test has I1").reference = Identifier::from_static("S1");
    assert!(matches!(
        restore_failure(&content, &saved),
        RestoreError::UnknownReference(reference) if reference.as_str() == "S1"
    ));
}

/// qti/test-processing#Saved session presenting an item at another position
/// qti/test-processing#Saved session lacking an item
#[test]
fn a_session_presenting_the_items_otherwise_than_the_content_is_rejected_naming_the_item() {
    let content = individual();
    let session = TestSession::new(&content, at(0), 3);
    let mut repeated = session.save();
    repeated
        .items
        .get_mut(&1)
        .expect("the test has I2")
        .reference = Identifier::from_static("I1");
    assert!(matches!(
        restore_failure(&content, &repeated),
        RestoreError::ReferenceMismatch(reference) if reference.as_str() == "I1"
    ));
    let mut missing = session.save();
    missing.items.remove(&1);
    assert!(matches!(
        restore_failure(&content, &missing),
        RestoreError::MissingReference(reference) if reference.as_str() == "I2"
    ));
    assert!(
        TestSession::restore(
            &content,
            &missing,
            Restored::Held(&plan(&session, &content))
        )
        .is_ok(),
        "a session restored with some of its items may lack the others"
    );
}

/// qti/test-processing#Saved session lacking its last item
#[test]
fn a_session_lacking_the_last_item_of_its_plan_is_rejected() {
    let content = support::test("ordering/shuffle-with-fixed");
    let mut saved = TestSession::new(&content, at(0), 3).save();
    saved.items.remove(&3);
    let error = TestSession::restore(&content, &saved, Restored::All)
        .map(|_| ())
        .expect_err("the plan has four items");
    assert!(matches!(error, RestoreError::PlanGap(3)), "{error}");
    let keys = plan(&TestSession::new(&content, at(0), 3), &content);
    let error = TestSession::restore(&content, &saved, Restored::Held(&keys[..3]))
        .map(|_| ())
        .expect_err("the plan restored has three items");
    assert!(
        matches!(
            error,
            RestoreError::PlanLength {
                saved: 4,
                restored: 3
            }
        ),
        "{error}"
    );
}

/// The reference is named only where the content alone decides which item
/// stood at the position.
#[test]
fn a_session_lacking_an_item_between_others_is_rejected_naming_it_where_the_order_is_fixed() {
    let lacking_second = |shuffled: &str| {
        let items = ["I1", "I2", "I3"]
            .map(|item| support::item_ref(item, ""))
            .concat();
        let held = support::section("S1", &(shuffled.to_owned() + &items));
        let content = support::points(&[support::test_part("P1", ["linear", "individual"], &held)]);
        let mut saved = TestSession::new(&content, at(0), 3).save();
        saved.items.remove(&1);
        restore_failure(&content, &saved)
    };
    let fixed = lacking_second("");
    assert!(
        matches!(&fixed, RestoreError::MissingReference(item) if item.as_str() == "I2"),
        "{fixed}"
    );
    let shuffled = lacking_second(r#"<qti-ordering shuffle="true"/>"#);
    assert!(matches!(shuffled, RestoreError::PlanGap(1)), "{shuffled}");
}

/// qti/item-processing#Saved variable the item does not declare
#[test]
fn an_item_session_holding_an_undeclared_variable_is_rejected_naming_it() {
    let item = support::item("choice/single-selection");
    let session = ItemSession::new(&item, 3);
    let mut saved = session.save();
    saved["state"]["outcomes"]["HINT"] = json!({ "single": { "boolean": true } });
    let error = ItemSession::restore(&item, &saved)
        .map(|_| ())
        .expect_err("the item declares no HINT");
    assert!(matches!(
        &error,
        RestoreError::UndeclaredVariable(variable) if variable.as_str() == "HINT"
    ));
    assert_eq!(
        error.to_string(),
        "the saved session holds HINT, which the content does not declare"
    );
}

/// qti/item-processing#Saved session lacking a declared variable
#[test]
fn an_item_session_missing_a_declared_variable_is_rejected_naming_it() {
    let item = support::item("choice/single-selection");
    let session = ItemSession::new(&item, 3);
    let mut saved = session.save();
    saved["state"]["outcomes"]
        .as_object_mut()
        .expect("the outcomes are an object")
        .remove("SCORE");
    let error = ItemSession::restore(&item, &saved)
        .map(|_| ())
        .expect_err("the item declares SCORE");
    assert!(matches!(
        &error,
        RestoreError::MissingVariable(variable) if variable.as_str() == "SCORE"
    ));
    assert_eq!(
        error.to_string(),
        "the saved session holds no value of SCORE, which the content declares"
    );
}

/// qti/test-processing#Saved test outcome the test does not declare
/// qti/test-processing#Saved test outcome of another base type
/// qti/test-processing#Saved session lacking a test outcome
#[test]
fn a_test_session_whose_outcomes_differ_from_the_declarations_is_rejected_naming_them() {
    let content = individual();
    let session = TestSession::new(&content, at(0), 3);
    let mut undeclared = session.save();
    undeclared.test["state"]["outcomes"]["BONUS"] = json!({ "single": { "float": 1.0 } });
    assert!(matches!(
        restore_failure(&content, &undeclared),
        RestoreError::UndeclaredVariable(variable) if variable.as_str() == "BONUS"
    ));
    let mut mistyped = session.save();
    mistyped.test["state"]["outcomes"]["SCORE"] = json!({ "single": { "integer": 1 } });
    assert!(matches!(
        restore_failure(&content, &mistyped),
        RestoreError::MistypedVariable(variable) if variable.as_str() == "SCORE"
    ));
    let mut missing = session.save();
    missing.test["state"]["outcomes"] = json!({});
    assert!(matches!(
        restore_failure(&content, &missing),
        RestoreError::MissingVariable(variable) if variable.as_str() == "SCORE"
    ));
}

/// qti/item-processing#Saved value of another base type
#[test]
fn an_item_session_holding_a_value_of_another_base_type_is_rejected_naming_it() {
    let item = support::item("choice/single-selection");
    let mut session = ItemSession::new(&item, 3);
    session.begin(&item, at(0)).expect("the attempt begins");
    session
        .respond(&item, choice("ChoiceA"))
        .expect("the response is recorded");
    let text = ItemContent::new(
        AssessmentItem::read(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="Planets" time-dependent="false">
                 <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>
                 <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
               </qti-assessment-item>"#,
        )
        .expect("the item reads"),
    ).expect("the runtime runs the item");
    let error = ItemSession::restore(&text, &session.save())
        .map(|_| ())
        .expect_err("RESPONSE holds an identifier");
    assert!(matches!(
        &error,
        RestoreError::MistypedVariable(variable) if variable.as_str() == "RESPONSE"
    ));
}

/// qti/item-processing#Saved order naming a missing choice
#[test]
fn an_item_session_ordering_a_choice_the_interaction_lacks_is_rejected_naming_it() {
    let item = support::item("choice/single-selection");
    let session = ItemSession::new(&item, 3);
    let mut saved = session.save();
    saved["state"]["choiceOrders"]["RESPONSE"] =
        json!(["ChoiceA", "ChoiceB", "ChoiceC", "ChoiceD"]);
    let error = ItemSession::restore(&item, &saved)
        .map(|_| ())
        .expect_err("the interaction has no ChoiceD");
    assert!(matches!(
        &error,
        RestoreError::UnknownChoice { response, choice }
            if response.as_str() == "RESPONSE" && choice.as_str() == "ChoiceD"
    ));
    for order in [
        json!(["ChoiceA", "ChoiceA", "ChoiceC"]),
        json!(["ChoiceA", "ChoiceB", "ChoiceC", "ChoiceA"]),
    ] {
        let mut repeated = session.save();
        repeated["state"]["choiceOrders"]["RESPONSE"] = order;
        assert!(matches!(
            ItemSession::restore(&item, &repeated).map(|_| ()),
            Err(RestoreError::ChoiceOrder(response)) if response.as_str() == "RESPONSE"
        ));
    }
}

#[test]
fn an_item_session_lacking_the_order_of_a_choice_interaction_is_rejected_naming_it() {
    let item = support::item("choice/single-selection");
    let session = ItemSession::new(&item, 3);
    let mut saved = session.save();
    saved["state"]["choiceOrders"] = json!({});
    let error = ItemSession::restore(&item, &saved)
        .map(|_| ())
        .expect_err("the item has a choice interaction bound to RESPONSE");
    assert!(matches!(
        &error,
        RestoreError::ChoiceOrder(response) if response.as_str() == "RESPONSE"
    ));
}

#[test]
fn a_form_of_another_version_or_a_misplaced_part_is_rejected() {
    let content = individual();
    let mut session = TestSession::new(&content, at(0), 3);
    session
        .begin(&content, at(0))
        .expect("the first item begins");
    let saved = session.save();

    let mut misplaced = saved.clone();
    misplaced.items.insert(2, saved.items[&0].clone());
    assert!(matches!(
        restore_failure(&content, &misplaced),
        RestoreError::ItemOutsideTest {
            position: 2,
            items: 2
        }
    ));
    for (given, what) in [
        (json!([[0, 3]]), "a third item given"),
        (json!([[1, 2]]), "the current item not given"),
        (
            json!([[0, 1], [u64::MAX, 2]]),
            "a run that ends before it begins",
        ),
    ] {
        let mut misgiven = saved.clone();
        misgiven.test["state"]["given"] = given;
        let failure = walk_failure(&content, &misgiven);
        assert!(
            matches!(failure, RestoreError::PositionOutsideTest),
            "{what}: {failure}"
        );
    }
    let mut drawn = saved.clone();
    drawn.test["state"]["draws"] = json!({ "2": 1 });
    assert!(matches!(
        walk_failure(&content, &drawn),
        RestoreError::PositionOutsideTest
    ));
    let mut outside = saved.clone();
    outside.test["state"]["position"] = 2.into();
    assert!(matches!(
        walk_failure(&content, &outside),
        RestoreError::PositionOutsideTest
    ));
    let mut later_instance = saved.clone();
    later_instance
        .items
        .get_mut(&1)
        .expect("the test has I2")
        .instance["version"] = 2.into();
    assert!(matches!(
        restore_failure(&content, &later_instance),
        RestoreError::Version(2)
    ));

    let item = content
        .item(&Identifier::from_static("I1"))
        .expect("the test has I1");
    let item_failure = |part: Json| {
        ItemSession::restore(item, &part)
            .map(|_| ())
            .expect_err("the part does not restore")
    };
    let first = saved.items[&0]
        .session
        .clone()
        .expect("the first item's session has been needed");
    let mut later = first.clone();
    later["version"] = 2.into();
    assert!(matches!(item_failure(later), RestoreError::Version(2)));
    assert!(matches!(
        item_failure(json!({ "state": {} })),
        RestoreError::NoVersion
    ));
    assert!(matches!(
        item_failure(json!({ "version": 1 })),
        RestoreError::NoState
    ));
    let mut malformed = first;
    malformed["state"] = "interacting".into();
    assert!(matches!(
        item_failure(malformed),
        RestoreError::Malformed(_)
    ));
}

/// An item that declares the context variable `LEVEL`, the response
/// `RESPONSE`, the outcome `SCORE`, the outcome `THETA` for a CAT engine to
/// set, and the template variable `A`, and processes nothing.
fn declaring() -> ItemContent {
    support::item_from(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="saved" title="Saved" time-dependent="false">
             <qti-context-declaration identifier="LEVEL" cardinality="single" base-type="integer"/>
             <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="integer"/>
             <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
             <qti-outcome-declaration identifier="THETA" cardinality="single" base-type="float" external-scored="externalMachine"/>
             <qti-template-declaration identifier="A" cardinality="single" base-type="integer"/>
           </qti-assessment-item>"#,
    )
}

/// Whether `session` of [`declaring`], saved with the members `edits` of its
/// state replaced, restores.
fn restore_edited(session: &ItemSession, edits: &[(&str, Json)]) -> Result<(), RestoreError> {
    let mut saved = session.save();
    for (member, value) in edits {
        saved["state"][*member] = value.clone();
    }
    ItemSession::restore(&declaring(), &saved).map(drop)
}

#[test]
fn an_item_session_in_no_state_its_lifecycle_reaches_is_rejected() {
    let item = declaring();
    let initial = crate::attempts::allowing(&item, 1);
    let mut open = initial.clone();
    open.begin(&item, at(0)).expect("the attempt begins");
    let mut suspended = open.clone();
    suspended
        .suspend(&item, at(1_000))
        .expect("the attempt is suspended");
    let mut closed = open.clone();
    closed.submit(&item, at(1_000)).expect("the attempt ends");
    let mut awaiting = crate::attempts::allowing(&item, 2);
    awaiting.begin(&item, at(0)).expect("the attempt begins");
    awaiting.submit(&item, at(1_000)).expect("the attempt ends");
    let mut last = awaiting.clone();
    last.begin(&item, at(2_000))
        .expect("the last attempt begins");

    for session in [&initial, &open, &suspended, &closed, &awaiting, &last] {
        assert!(restore_edited(session, &[]).is_ok());
    }
    let uncounted = json!("uncounted");
    assert!(
        restore_edited(&open, &[("endedAttempt", uncounted.clone())]).is_ok(),
        "an attempt not counted leaves the one allowed"
    );
    assert!(
        restore_edited(&initial, &[("state", json!("closed"))]).is_ok(),
        "an item never attempted may close"
    );
    let since = open.save()["state"]["interactingSince"].clone();
    for (session, member, value) in [
        (&initial, "numAttempts", i64::MAX.into()),
        (&initial, "durationMilliseconds", 5_000.into()),
        (&initial, "completionStatus", "unknown".into()),
        (&initial, "endedAttempt", uncounted.clone()),
        (&initial, "interactingSince", since.clone()),
        (&initial, "numAttempts", 1.into()),
        (&open, "interactingSince", Json::Null),
        (&open, "externallyScored", json!(["SCORE"])),
        (&open, "endedAttempt", "counted".into()),
        (&suspended, "interactingSince", since.clone()),
        (&suspended, "numAttempts", 0.into()),
        (&closed, "endedAttempt", uncounted),
        (&closed, "interactingSince", since),
        (&last, "numAttempts", 3.into()),
        (&last, "maxAttempts", 1.into()),
    ] {
        assert!(
            matches!(
                restore_edited(session, &[(member, value.clone())]),
                Err(RestoreError::Lifecycle)
            ),
            "{member} {value}"
        );
    }
}

#[test]
fn an_item_session_holding_values_the_item_does_not_declare_or_of_another_type_is_rejected() {
    let item = declaring();
    let mut closed = crate::attempts::allowing(&item, 1);
    closed.begin(&item, at(0)).expect("the attempt begins");
    closed.submit(&item, at(1_000)).expect("the attempt ends");
    let five = json!({ "single": { "integer": 5 } });
    for (member, variable) in [
        ("correctResponses", "SCORE"),
        ("correctResponses", "GONE"),
        ("defaults", "LEVEL"),
        ("defaults", "GONE"),
        ("engineOutcomes", "SCORE"),
    ] {
        assert!(
            matches!(
                restore_edited(&closed, &[(member, json!({ variable: five }))]),
                Err(RestoreError::UndeclaredVariable(undeclared)) if undeclared.as_str() == variable
            ),
            "{member} {variable}"
        );
    }
    for (member, variable) in [("defaults", "SCORE"), ("engineOutcomes", "THETA")] {
        assert!(
            matches!(
                restore_edited(&closed, &[(member, json!({ variable: five }))]),
                Err(RestoreError::MistypedVariable(mistyped)) if mistyped.as_str() == variable
            ),
            "{member} {variable}"
        );
    }
    for member in ["externallyScored", "given"] {
        assert!(
            matches!(
                restore_edited(&closed, &[(member, json!(["GONE"]))]),
                Err(RestoreError::UndeclaredVariable(variable)) if variable.as_str() == "GONE"
            ),
            "{member}"
        );
    }
    let text = json!({ "string": "t" });
    for fields in [
        json!([["testIdentifier", text], ["other", text]]),
        json!([["testIdentifier", text], ["candidateIdentifier", { "integer": 5 }]]),
        json!([["testIdentifier", text], ["testIdentifier", text]]),
    ] {
        assert!(
            matches!(
                restore_edited(&closed, &[("qtiContext", json!({ "record": fields }))]),
                Err(RestoreError::MistypedVariable(variable)) if variable.as_str() == "QTI_CONTEXT"
            ),
            "{fields}"
        );
    }
}

#[test]
fn a_session_whose_engine_outcomes_or_adaptive_sections_differ_from_the_content_is_rejected() {
    let content = support::test("adaptive-section/two-stages");
    let session = TestSession::new(&content, at(0), 1);
    let saved = stored_session(&session.save());
    let with_test = |edit: &dyn Fn(&mut Json)| {
        let mut test = saved.test.clone();
        edit(&mut test["state"]);
        SavedTestSession {
            test,
            ..saved.clone()
        }
    };
    let reserved = with_test(&|state| {
        state["engineOutcomes"] = json!({ "duration": { "single": { "float": 1.0 } } });
    });
    assert!(matches!(
        restore_failure(&content, &reserved),
        RestoreError::UndeclaredVariable(outcome) if outcome.as_str() == "duration"
    ));
    let mistyped = with_test(&|state| {
        state["engineOutcomes"] = json!({ "THETA": { "single": { "integer": 1 } } });
    });
    assert!(matches!(
        restore_failure(&content, &mistyped),
        RestoreError::MistypedVariable(outcome) if outcome.as_str() == "THETA"
    ));
    let missing = with_test(&|state| {
        state["adaptive"] = json!([]);
        state["phase"] = json!("interacting");
    });
    assert!(matches!(
        restore_failure(&content, &missing),
        RestoreError::MissingReference(section) if section.as_str() == "S1"
    ));
    let beyond = with_test(&|state| state["adaptive"][0]["position"] = json!(99));
    assert!(matches!(
        walk_failure(&content, &beyond),
        RestoreError::PositionOutsideTest
    ));
    let reported_beyond = with_test(&|state| state["adaptive"][0]["reported"] = json!(99));
    assert!(matches!(
        walk_failure(&content, &reported_beyond),
        RestoreError::PositionOutsideTest
    ));
    let unasked = with_test(&|state| state["adaptive"][0]["requested"] = Json::Null);
    assert!(matches!(
        restore_failure(&content, &unasked),
        RestoreError::Lifecycle
    ));
    let other_part = with_test(&|state| state["adaptive"][0]["testPart"] = json!("P2"));
    assert!(
        matches!(
            restore_failure(&content, &other_part),
            RestoreError::ReferenceMismatch(section) if section.as_str() == "S1"
        ),
        "the content has S1, in another test part"
    );
    let unknown = with_test(&|state| state["adaptive"][0]["section"] = json!("S9"));
    assert!(matches!(
        restore_failure(&content, &unknown),
        RestoreError::UnknownReference(section) if section.as_str() == "S9"
    ));
}

#[test]
fn a_session_positioned_in_another_test_part_than_its_own_is_rejected_naming_the_part() {
    let content = support::test("test-structure/two-test-parts");
    let session = TestSession::new(&content, at(0), 1);
    let saved = stored_session(&session.save());
    let in_part = |part: &str| {
        let mut test = saved.test.clone();
        test["state"]["testPart"] = json!(part);
        SavedTestSession {
            test,
            ..saved.clone()
        }
    };
    assert!(
        matches!(
            restore_failure(&content, &in_part("P2")),
            RestoreError::ReferenceMismatch(part) if part.as_str() == "P2"
        ),
        "the content has P2, after the part of the position"
    );
    assert!(matches!(
        restore_failure(&content, &in_part("P9")),
        RestoreError::UnknownReference(part) if part.as_str() == "P9"
    ));
}

/// The adaptive section that ends `P1` stands at the position of `I2`, the
/// first item of `P2`.
#[test]
fn a_session_answering_an_item_past_the_adaptive_section_that_ends_its_part_is_rejected() {
    let linear = ["linear", "individual"];
    let first = support::section("S1", &support::item_ref("I1", ""))
        + &support::adaptive_section("A", "", &support::item_ref("Q", ""));
    let second = support::section("S2", &support::item_ref("I2", ""));
    let content = support::points(&[
        support::test_part("P1", linear, &first),
        support::test_part("P2", linear, &second),
    ]);
    let session = TestSession::new(&content, at(0), 1);
    let beyond = edited(&session, |state| state["position"] = json!(1));
    assert!(matches!(
        restore_failure(&content, &beyond),
        RestoreError::ReferenceMismatch(part) if part.as_str() == "P1"
    ));
}

/// `session`, saved, with `edit` applied to the state of its test-level
/// part.
fn edited(session: &TestSession, edit: impl Fn(&mut Json)) -> SavedTestSession {
    let mut saved = session.save();
    edit(&mut saved.test["state"]);
    saved
}

#[test]
fn a_session_naming_a_timed_unit_the_content_lacks_is_rejected_naming_it() {
    let content = individual();
    let session = TestSession::new(&content, at(0), 3);
    for (member, value) in [
        ("partsEnded", json!(["P9"])),
        ("partsEnded", json!(["S9"])),
        ("durationMilliseconds", json!({ "S9": 1 })),
        ("ended", json!(["S9"])),
        ("grantedMilliseconds", json!({ "S9": 1 })),
    ] {
        let saved = edited(&session, |state| state[member] = value.clone());
        assert!(
            matches!(
                restore_failure(&content, &saved),
                RestoreError::UnknownReference(unknown) if value.to_string().contains(unknown.as_str())
            ),
            "{member} {value}"
        );
    }
    let known = edited(&session, |state| {
        state["grantedMilliseconds"] = json!({ "P1": 1, "S1": 1, "I1": 1 });
    });
    assert!(TestSession::restore(&content, &known, Restored::All).is_ok());
}

#[test]
fn template_defaults_the_item_does_not_declare_or_of_another_type_are_rejected() {
    let content = support::test("test-structure/template-default-nonlinear");
    let saved = TestSession::new(&content, at(0), 3).save();
    let with = |defaults: Json| {
        let mut saved = saved.clone();
        let first = saved.items.get_mut(&0).expect("the test has I1");
        first.instance["state"]["templateDefaults"] = defaults;
        saved
    };
    assert!(matches!(
        restore_failure(&content, &with(json!({ "WEIGHT": { "single": { "integer": 5 } } }))),
        RestoreError::UndeclaredVariable(template) if template.as_str() == "WEIGHT"
    ));
    assert!(matches!(
        restore_failure(&content, &with(json!({ "POINTS": { "single": { "float": 5.0 } } }))),
        RestoreError::MistypedVariable(template) if template.as_str() == "POINTS"
    ));
}

/// The sections of the first part shuffle, so the content does not fix the
/// place of each item, and still the parts follow one another.
///
/// qti/test-processing#Open session with its test parts out of order
#[test]
fn an_open_session_whose_parts_are_out_of_order_restores_as_ended_alone() {
    let content = support::test_with("test-structure/two-test-parts", |test| {
        test.replacen(
            r#"visible="true">"#,
            r#"visible="true"><qti-ordering shuffle="true"/>"#,
            1,
        )
    });
    let mut session = TestSession::new(&content, at(0), 3);
    for (item, begun, answered) in [("I1", 0, 5_000), ("I2", 5_000, 9_000)] {
        session.begin(&content, at(begun)).expect("the item begins");
        session
            .respond(&content, at(answered), &key(item), choice("B"))
            .expect("the item takes the answer");
        if item == "I1" {
            session
                .end_test_part(&content, at(answered))
                .expect("the first part ends");
        }
    }
    let saved = session.save();
    let mut reordered = saved.clone();
    reordered.items.insert(0, saved.items[&1].clone());
    reordered.items.insert(1, saved.items[&0].clone());
    assert!(matches!(
        restore_failure(&content, &reordered),
        RestoreError::ReferenceMismatch(reference) if reference == saved.items[&0].reference
    ));

    let (ended, lost) = restored_as_ended(&content, &reordered);
    assert!(lost.is_empty(), "{lost:?}");
    session
        .terminate(&content, at(9_000))
        .expect("an open session is terminated");
    for ended in [&ended, &session] {
        assert_eq!(
            score(ended),
            Some(&VariableValue::Single(Single::Float(2.0)))
        );
    }
    for item in ["I1", "I2"] {
        assert_eq!(
            ended.item_session(&content, &key(item)),
            session.item_session(&content, &key(item))
        );
    }
    let restored = TestSession::restore(&content, &ended.save(), Restored::All);
    assert_eq!(restored.expect("an ended session restores"), ended);
}

/// qti/test-processing#Session of an item that does not restore
#[test]
fn a_session_ends_with_the_answers_of_every_item_that_restores() {
    let content = individual();
    let mut saved = both_answered(&content).save();
    let first = saved.items.get_mut(&0).expect("the test has I1");
    first.session = Some(json!({ "version": 0 }));
    assert!(matches!(
        restore_failure(&content, &saved),
        RestoreError::Version(0)
    ));

    let (mut ended, lost) = restored_as_ended(&content, &saved);
    assert!(
        matches!(
            &lost[..],
            [LostPart {
                item: Some(0),
                error: RestoreError::Version(0)
            }]
        ),
        "{lost:?}"
    );
    let item = |session: &TestSession, item| {
        let session = session.item_session(&content, &key(item));
        let session = session.expect("the test has the item");
        (
            session.state(),
            session.num_attempts(),
            session.stopped_processing(),
        )
    };
    assert_eq!(
        [item(&ended, "I1"), item(&ended, "I2")],
        [
            (ItemState::Closed, 1, Some(StoppedProcessing::Response)),
            (ItemState::Closed, 1, None),
        ]
    );
    assert_eq!(
        score(&ended),
        Some(&VariableValue::Single(Single::Float(1.0)))
    );
    assert_eq!(
        ended.unsettled_outcomes(&content),
        [&Identifier::from_static("SCORE")]
    );
    let restored = TestSession::restore(&content, &ended.save(), Restored::All);
    assert_eq!(restored.expect("an ended session restores"), ended);

    // A version would score the item as one not answered.
    let version = content
        .item(&Identifier::from_static("I1"))
        .expect("the test has I1");
    let refused = ended.reevaluate(&content, at(10_000), &key("I1"), version);
    assert_eq!(
        refused,
        Err(TestInputError::Item(ItemInputError::LostResponses))
    );
}

/// The test of [`individual`] with `item` in the place of both its items, and
/// an outcome for each way to read the answer to an item: the sum of the
/// scores, the count of each kind, and what a variable of either item holds.
fn read_in_each_way(item: &str) -> TestContent {
    let read = |variable: &str| format!(r#"<qti-variable identifier="{variable}"/>"#);
    let outcomes = [
        ("RIGHT", "integer", "<qti-number-correct/>".to_owned()),
        ("WRONG", "integer", "<qti-number-incorrect/>".to_owned()),
        ("TRIED", "integer", "<qti-number-presented/>".to_owned()),
        ("ANSWERED", "integer", "<qti-number-responded/>".to_owned()),
        ("GIVEN", "integer", "<qti-number-selected/>".to_owned()),
        ("FIRST", "identifier", read("I1.RESPONSE")),
        ("ATTEMPTS", "integer", read("I1.numAttempts")),
        (
            "ALL_ATTEMPTS",
            "integer",
            r#"<qti-sum><qti-test-variables variable-identifier="numAttempts"/></qti-sum>"#
                .to_owned(),
        ),
        ("SECOND", "identifier", read("I2.RESPONSE")),
    ];
    let declared = |(outcome, base_type, _): &(&str, &str, String)| {
        format!(
            r#"<qti-outcome-declaration identifier="{outcome}" cardinality="single" base-type="{base_type}"/>"#
        )
    };
    let set = |(outcome, _, value): &(&str, &str, String)| {
        format!(r#"<qti-set-outcome-value identifier="{outcome}">{value}</qti-set-outcome-value>"#)
    };
    let declarations: String = outcomes.iter().map(declared).collect();
    let rules: String = outcomes.iter().map(set).collect();
    let edited = individual_with(|test| {
        test.replace("<qti-test-part", &format!("{declarations}<qti-test-part"))
            .replace(
                "<qti-outcome-processing>",
                &format!("<qti-outcome-processing>{rules}"),
            )
    });
    let item = AssessmentItem::read(item).expect("the item reads");
    let items = ["I1", "I2"].map(|it| (Identifier::from_static(it), item.clone()));
    TestContent::new(edited.test().clone(), &BTreeMap::new(), items.into())
        .expect("the test takes the item")
}

/// The session of `content`, [`read_in_each_way`], whose candidate answered
/// both items right, restored as ended where the first is of a version no
/// library writes.
fn first_answer_lost(content: &TestContent) -> TestSession {
    let mut saved = both_answered(content).save();
    let first = saved.items.get_mut(&0).expect("the test has I1");
    first.session = Some(json!({ "version": 0 }));
    let (ended, lost) = restored_as_ended(content, &saved);
    assert_eq!(lost.len(), 1);
    ended
}

/// The points of the right answer to the item of [`individual`].
const POINTS: &str = r#"<qti-map-response identifier="RESPONSE"/>"#;
/// The mark of the essay beside it.
const MARK: &str = r#"<qti-variable identifier="ESSAY"/>"#;

/// The item of [`individual`] whose right answer has 2 points, and whose
/// `SCORE`, 5 at most, is the sum of `parts`; one of them may be [`MARK`].
fn scored_by(parts: &str) -> String {
    let essay = r#"<qti-outcome-declaration identifier="ESSAY" cardinality="single" base-type="float" external-scored="human" normal-maximum="3"/>"#;
    let essay = if parts.contains(MARK) { essay } else { "" };
    let item = support::document("submission/individual/item.xml").replace(
        "</qti-response-declaration>",
        r#"<qti-mapping><qti-map-entry map-key="B" mapped-value="2"/></qti-mapping></qti-response-declaration>"#,
    ).replace(
        r#"base-type="float"/>"#,
        &format!(r#"base-type="float" normal-maximum="5"/>{essay}"#),
    );
    let (item, _) = item
        .split_once("<qti-response-processing")
        .expect("the item has response processing");
    format!(
        r#"{item}<qti-response-processing><qti-set-outcome-value identifier="SCORE"><qti-sum>{parts}</qti-sum></qti-set-outcome-value></qti-response-processing></qti-assessment-item>"#
    )
}

/// qti/test-processing#Counts of an item whose responses are lost
#[test]
fn what_a_test_reads_of_a_lost_answer_is_awaited_until_the_item_is_annulled() {
    let content = read_in_each_way(&scored_by(POINTS));
    let mut ended = first_answer_lost(&content);
    let awaited = [
        "SCORE",
        "RIGHT",
        "WRONG",
        "TRIED",
        "ANSWERED",
        "FIRST",
        "ATTEMPTS",
        "ALL_ATTEMPTS",
    ];
    assert_eq!(unsettled(&ended, &content), awaited);
    let restored = TestSession::restore(&content, &ended.save(), Restored::All);
    assert_eq!(restored.expect("an ended session restores"), ended);

    let item = content
        .shared_item(&Identifier::from_static("I1"))
        .expect("the test has I1");
    let annulled = item.annulled(item).expect("the item can be annulled");
    ended
        .reevaluate(&content, at(10_000), &key("I1"), &annulled)
        .expect("the item is annulled");
    let content = content
        .with_item_version(&Identifier::from_static("I1"), annulled)
        .expect("the test takes the item annulled");
    assert_eq!(unsettled(&ended, &content), Vec::<&str>::new());
    assert_eq!(
        score(&ended),
        Some(&VariableValue::Single(Single::Float(7.0)))
    );
    assert_eq!(
        ended.outcome(&Identifier::from_static("RIGHT")),
        Some(&support::integer(2))
    );
}

/// The session of `content` that [`first_answer_lost`] gives, once a person
/// has given each essay the mark 3.
fn marked(content: &TestContent) -> TestSession {
    let mut ended = first_answer_lost(content);
    let marks = ["I1", "I2"].map(|item| ExternalScore {
        key: Some(key(item)),
        outcome: Identifier::from_static("ESSAY"),
        value: VariableValue::Single(Single::Float(3.0)),
    });
    ended
        .score_externally(content, at(10_000), marks)
        .expect("a person marks the essays");
    ended
}

/// How the processing of the first item of `session` stopped, and its `SCORE`.
fn first_item(
    session: &TestSession,
    content: &TestContent,
) -> (Option<StoppedProcessing>, Option<VariableValue>) {
    let item = session.item_session(content, &key("I1"));
    let item = item.expect("the test has the item");
    (item.stopped_processing(), support::variable(&item, "SCORE"))
}

/// qti/test-processing#Mark beside a lost answer
#[test]
fn a_mark_settles_no_score_that_counts_a_lost_answer_too() {
    let content = read_in_each_way(&scored_by(&format!("{POINTS}{MARK}")));
    let ended = marked(&content);
    assert_eq!(
        first_item(&ended, &content),
        (
            Some(StoppedProcessing::Response),
            Some(VariableValue::Single(Single::Float(0.0)))
        )
    );
    let item = ended.item_session(&content, &key("I1"));
    let item = item.expect("the test has the item");
    let content_of_item = content.shared_item(&Identifier::from_static("I1"));
    let content_of_item = content_of_item.expect("the test has I1");
    assert_eq!(
        item.unsettled_outcomes(content_of_item),
        [&Identifier::from_static("SCORE")].into()
    );
    assert!(unsettled(&ended, &content).contains(&"SCORE"));
    assert_eq!(
        content_of_item.annulled(content_of_item).err(),
        Some(AnnulmentError::ScoredExternally(Identifier::from_static(
            "ESSAY"
        )))
    );
}

/// qti/test-processing#Lost essay that a person marks
#[test]
fn a_mark_settles_the_score_that_counts_it_alone_though_the_answer_is_lost() {
    let content = read_in_each_way(&scored_by(MARK));
    let awaited = unsettled(&first_answer_lost(&content), &content);
    assert!(awaited.contains(&"ANSWERED"), "{awaited:?}");
    assert!(awaited.contains(&"FIRST"), "{awaited:?}");

    let ended = marked(&content);
    assert_eq!(
        first_item(&ended, &content),
        (None, Some(VariableValue::Single(Single::Float(3.0))))
    );
    assert_eq!(unsettled(&ended, &content), Vec::<&str>::new());
}

/// The item of [`individual`] without response processing.
fn unprocessed() -> String {
    let item = support::document("submission/individual/item.xml");
    let (item, _) = item
        .split_once("<qti-response-processing")
        .expect("the item has response processing");
    format!("{item}</qti-assessment-item>")
}

/// The test of [`individual`] with [`unprocessed`] in the place of both its
/// items, whose outcome processing ends with `rules`.
fn processed_by_the_test(rules: &str) -> TestContent {
    let edited = individual_with(|test| {
        test.replace(
            "</qti-outcome-processing>",
            &format!("{rules}</qti-outcome-processing>"),
        )
    });
    let item = AssessmentItem::read(&unprocessed()).expect("the item reads");
    let items = ["I1", "I2"].map(|it| (Identifier::from_static(it), item.clone()));
    TestContent::new(edited.test().clone(), &BTreeMap::new(), items.into())
        .expect("the test takes the item")
}

/// qti/test-processing#Lost answer that the test scores itself
#[test]
fn what_a_test_scores_itself_of_a_lost_answer_is_awaited_until_the_item_is_annulled() {
    let point = |item: &str| {
        format!(
            r#"<qti-outcome-condition><qti-outcome-if><qti-match><qti-variable identifier="{item}.RESPONSE"/><qti-base-value base-type="identifier">B</qti-base-value></qti-match><qti-set-outcome-value identifier="SCORE"><qti-sum><qti-variable identifier="SCORE"/><qti-base-value base-type="float">1</qti-base-value></qti-sum></qti-set-outcome-value></qti-outcome-if></qti-outcome-condition>"#
        )
    };
    let content = processed_by_the_test(&(point("I1") + &point("I2")));
    let mut ended = first_answer_lost(&content);
    assert_eq!(first_item(&ended, &content).0, None);
    assert_eq!(unsettled(&ended, &content), ["SCORE"]);
    let counted = read_in_each_way(&unprocessed());
    let counts = unsettled(&first_answer_lost(&counted), &counted);
    assert!(counts.contains(&"ANSWERED"), "{counts:?}");

    let first = Identifier::from_static("I1");
    let item = content.shared_item(&first).expect("the test has I1");
    let worth_5 = read_in_each_way(&scored_by(POINTS));
    let version = worth_5.item(&first).expect("the test has I1");
    let annulled = item.annulled(version).expect("the item can be annulled");
    ended
        .reevaluate(&content, at(10_000), &key("I1"), &annulled)
        .expect("the item is annulled");
    let content = content
        .with_item_version(&first, annulled)
        .expect("the test takes the item annulled");
    assert_eq!(unsettled(&ended, &content), Vec::<&str>::new());
    assert_eq!(
        score(&ended),
        Some(&VariableValue::Single(Single::Float(6.0)))
    );
}

/// qti/test-processing#Lost answer that nothing scores
#[test]
fn a_lost_answer_that_neither_its_item_nor_the_test_reads_is_not_awaited() {
    let content = processed_by_the_test("");
    let ended = first_answer_lost(&content);
    assert_eq!(first_item(&ended, &content).0, None);
    assert_eq!(unsettled(&ended, &content), Vec::<&str>::new());
}

/// qti/test-processing#Lost page of instructions
#[test]
fn a_lost_page_of_instructions_awaits_nothing() {
    let individual = individual_with(|test| {
        test.replace(
            "<qti-test-part",
            r#"<qti-outcome-declaration identifier="ANSWERED" cardinality="single" base-type="integer"/><qti-test-part"#,
        )
        .replace(
            "</qti-outcome-processing>",
            r#"<qti-set-outcome-value identifier="ANSWERED"><qti-number-responded/></qti-set-outcome-value></qti-outcome-processing>"#,
        )
    });
    let question = individual.shared_item(&Identifier::from_static("I2"));
    let question = question.expect("the test has I2").item().clone();
    for adaptive in [false, true] {
        let page = format!(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="page" title="Instructions" adaptive="{adaptive}" time-dependent="false"><qti-item-body><p>Read each question.</p></qti-item-body></qti-assessment-item>"#
        );
        let page = AssessmentItem::read(&page).expect("the page reads");
        let items = [("I1", page), ("I2", question.clone())]
            .map(|(reference, item)| (Identifier::from_static(reference), item));
        let content = TestContent::new(individual.test().clone(), &BTreeMap::new(), items.into());
        let content = content.expect("the test takes the page");
        let mut session = TestSession::new(&content, at(0), 3);
        session.begin(&content, at(0)).expect("the page begins");
        session
            .navigate(&content, at(5_000), Move::Next)
            .expect("the candidate moves on");
        session
            .begin(&content, at(5_000))
            .expect("the question begins");
        session
            .respond(&content, at(9_000), &key("I2"), choice("B"))
            .expect("the question takes the answer");
        let mut saved = session.save();
        let first = saved.items.get_mut(&0).expect("the test has I1");
        first.session = Some(json!({ "version": 0 }));

        let (ended, lost) = restored_as_ended(&content, &saved);

        assert_eq!(lost.len(), 1);
        let page = ended.item_session(&content, &key("I1"));
        let page = page.expect("the test has the page");
        assert!(page.responses_lost());
        assert_eq!(page.stopped_processing(), None);
        assert_eq!(unsettled(&ended, &content), Vec::<&str>::new());
        assert_eq!(
            score(&ended),
            Some(&VariableValue::Single(Single::Float(1.0)))
        );
        let restored = TestSession::restore(&content, &ended.save(), Restored::All);
        assert_eq!(restored.expect("an ended session restores"), ended);
    }
}

/// qti/test-processing#Test-level part that does not restore
#[test]
fn a_session_ends_with_its_answers_where_its_test_level_part_does_not_restore() {
    let content = individual();
    let session = both_answered(&content);
    let malformed = edited(&session, |state| state["position"] = json!("I2"));
    let unknown = edited(&session, |state| state["ended"] = json!(["S9"]));
    for saved in [malformed, unknown] {
        let (mut ended, lost) = restored_as_ended(&content, &saved);
        assert!(
            matches!(&lost[..], [LostPart { item: None, .. }]),
            "{lost:?}"
        );
        for item in ["I1", "I2"] {
            let session = ended.item_session(&content, &key(item));
            let session = session.expect("the test has the item");
            assert_eq!(
                support::variable(&session, "SCORE"),
                Some(VariableValue::Single(Single::Float(1.0)))
            );
        }
        assert!(ended.outcome_processing_stopped());
        assert_eq!(
            score(&ended),
            Some(&VariableValue::Single(Single::Float(0.0)))
        );
        let restored = TestSession::restore(&content, &ended.save(), Restored::All);
        assert_eq!(restored.expect("an ended session restores"), ended);

        // A version of the test scores the items' answers.
        ended
            .reevaluate_outcomes(&content, at(10_000))
            .expect("the outcomes are processed again");
        assert!(!ended.outcome_processing_stopped());
        assert_eq!(
            score(&ended),
            Some(&VariableValue::Single(Single::Float(2.0)))
        );
    }
}

/// An instance that does not restore gives no session to end.
#[test]
fn a_session_whose_plan_is_not_the_tests_does_not_end() {
    let content = individual();
    let mut saved = both_answered(&content).save();
    let first = saved.items.get_mut(&0).expect("the test has I1");
    first.reference = Identifier::from_static("I9");
    assert!(matches!(
        TestSession::restore_ended(&content, &saved),
        Err(RestoreError::UnknownReference(reference)) if reference.as_str() == "I9"
    ));
}

#[test]
fn adaptive_sections_placed_out_of_their_order_are_rejected() {
    let linear = ["linear", "individual"];
    let adaptive = |section: &str, item: &str| {
        support::adaptive_section(section, "", &support::item_ref(item, ""))
    };
    let held = [
        adaptive("A", "Q1"),
        support::section("S", &support::item_ref("I1", "")),
        adaptive("B", "Q2"),
    ];
    let content = support::points(&[support::test_part("P1", linear, &held.concat())]);
    let session = TestSession::new(&content, at(0), 1);
    let swapped = edited(&session, |state| {
        state["position"] = json!(1);
        state["adaptive"][0]["position"] = json!(1);
        state["adaptive"][1]["position"] = json!(0);
    });
    assert!(matches!(
        walk_failure(&content, &swapped),
        RestoreError::PositionOutsideTest
    ));
}
