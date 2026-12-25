//! Saved and restored sessions behave as the sessions they were saved from.

use std::collections::BTreeMap;
use std::time::Duration;

use provatia_qti::{File, Identifier, Single, VariableValue};
use provatia_qti_runtime::{
    Context, ExternalScore, ItemKey, ItemSession, ItemState, Move, PartWindow, RestoreError,
    Restored, SavedItem, SavedTestSession, StoppedProcessing, TestContent, TestInputError,
    TestSession, TestSetup, TestState,
};
use serde_json::{Value as Json, json};

use crate::support::{
    self, at, choice, held, individual, individual_with, key, plan, restore_failure, stored,
    stored_session, test_part,
};

/// The item `reference` of section `S1`, with no category, saved in the form
/// of version 1 with its `seed` and `session` part.
fn item_of_section_1(reference: &'static str, seed: u64, session: Json) -> SavedItem {
    SavedItem {
        reference: Identifier::from_static(reference),
        instance: json!({
            "version": 1,
            "state": { "sections": ["S1"], "seed": seed },
        }),
        session: Some(session),
    }
}

/// The form of version 1 of a session, seeded with `seed`, of an item of
/// [`individual`] attempted once, with the members `differing` gives. Its
/// item draws nothing, so the state of its random source is its seed.
fn saved_choice_session(seed: u64, differing: Json) -> Json {
    let mut state = json!({
        "numAttempts": 1,
        "completionStatus": "unknown",
        "choiceOrders": { "RESPONSE": ["A", "B", "C"] },
        "randomState": seed,
        "qtiContext": "null",
        "validateResponses": false,
        "maxAttempts": 1,
        "seed": seed,
    });
    if let (Json::Object(state), Json::Object(differing)) = (&mut state, differing) {
        state.extend(differing);
    }
    json!({ "version": 1, "state": state })
}

#[test]
fn a_saved_session_has_the_form_of_version_1() {
    let content = individual();
    let mut session = TestSession::new(&content, at(0), 3);
    session
        .begin(&content, at(0))
        .expect("the first item begins");
    session
        .respond(&content, at(5_000), &key("I1"), choice("B"))
        .expect("the response is recorded");
    session
        .submit(&content, at(9_250), &key("I1"))
        .expect("the first item is submitted");
    session
        .navigate(&content, at(10_000), Move::Next)
        .expect("the next item is available");
    session
        .begin(&content, at(12_000))
        .expect("the second item begins");
    let sessions = [
        saved_choice_session(
            12_918_135_221_727_111_561,
            json!({
                "state": "closed",
                "responses": { "RESPONSE": { "single": { "identifier": "B" } } },
                "given": ["RESPONSE"],
                "outcomes": { "SCORE": { "single": { "float": 1.0 } } },
                "stoppedInteracting": 1_767_603_609_250_i64,
                "durationMilliseconds": 9_250,
            }),
        ),
        saved_choice_session(
            11_307_387_092_600_937_729,
            json!({
                "state": "interacting",
                "responses": { "RESPONSE": "null" },
                "outcomes": { "SCORE": { "single": { "float": 0.0 } } },
                "interactingSince": 1_767_603_612_000_i64,
                "durationMilliseconds": 0,
            }),
        ),
    ];
    let instances = [
        ("I1", 12_918_135_221_727_111_561_u64),
        ("I2", 11_307_387_092_600_937_729),
    ];
    let form = SavedTestSession {
        test: json!({
            "version": 1,
            "state": {
                "state": "interacting",
                "testPart": "P1",
                "position": 1,
                "planLength": 2,
                "outcomes": { "SCORE": { "single": { "float": 1.0 } } },
                "random": 2_092_789_425_003_139_053_u64,
                "clock": 1_767_603_612_000_i64,
                "testDurationMilliseconds": 12_000,
                "durationMilliseconds": { "P1": 12_000, "S1": 12_000 },
                "suspended": false,
                "testGrantedMilliseconds": 0,
                "processed": true,
                "given": [[0, 2]],
            },
        }),
        items: instances
            .into_iter()
            .zip(sessions)
            .enumerate()
            .map(|(position, ((reference, seed), session))| {
                (position, item_of_section_1(reference, seed, session))
            })
            .collect(),
    };
    assert_eq!(
        session.save(),
        form,
        "the session saves in the form of version 1"
    );
    assert_eq!(
        TestSession::restore(&content, &form, Restored::All).expect("the form restores"),
        session
    );
    session
        .end_test(&content, at(15_000))
        .expect("the test ends");
    assert_eq!(session.save_test()["state"]["state"], "closed");
}

/// A database keeps a session as text, which another process reads.
#[test]
fn a_saved_score_reads_back_from_text_as_the_float_it_was() {
    let content = individual();
    let mut session = TestSession::new(&content, at(0), 3);
    session
        .begin(&content, at(0))
        .expect("the first item begins");
    let saved = session.save();
    for divisor in 1..=100 {
        let score = 1.0 / f64::from(divisor);
        let mut saved = saved.clone();
        saved.test["state"]["outcomes"]["SCORE"]["single"]["float"] = json!(score);
        let text = saved.test.to_string();
        saved.test = serde_json::from_str(&text).expect("the form is JSON");
        let restored =
            TestSession::restore(&content, &saved, Restored::All).expect("the form restores");
        assert_eq!(
            restored.outcome(&Identifier::from_static("SCORE")),
            Some(&VariableValue::Single(Single::Float(score))),
            "1 / {divisor}"
        );
    }
}

/// What of the form no file of the corpus holds: the schedule of the test
/// parts, the time added to a unit, the external scores of the test's
/// outcomes, and a URI. A file has a test of its own.
#[test]
fn a_scheduled_session_with_an_external_score_has_the_form_of_version_1() {
    let content = individual_with(|test| {
        let (head, _) = test
            .split_once("<qti-test-part")
            .expect("the test has a part");
        let parts = [("P1", "S1", "I1"), ("P2", "S2", "I2")].map(|(part, section, item)| {
            let reference = support::item_ref(item, "");
            test_part(
                part,
                ["linear", "individual"],
                &support::section(section, &reference),
            )
        });
        format!(
            r#"{head}<qti-outcome-declaration identifier="LINK" cardinality="single" base-type="uri"><qti-default-value><qti-value>moons.html</qti-value></qti-default-value></qti-outcome-declaration>
               <qti-outcome-declaration identifier="RATING" cardinality="single" base-type="float" external-scored="human"/>{}</qti-assessment-test>"#,
            parts.concat()
        )
    });
    let [first, second, rating] = ["P1", "P2", "RATING"].map(Identifier::from_static);
    let window = |opens, closes| PartWindow {
        opens: at(opens),
        closes: at(closes),
    };
    let setup = TestSetup {
        seed: 3,
        context: Context::default(),
        additional_time: None,
        unit_additional_time: BTreeMap::from([(second.clone(), Duration::from_secs(30))]),
        exposure: None,
        part_schedule: BTreeMap::from([
            (first, window(0, 60_000)),
            (second, window(90_000, 150_000)),
        ]),
    };
    let mut session =
        TestSession::with_setup(&content, at(20_000), setup).expect("the setup is the test's");
    session
        .end_test_part(&content, at(25_000))
        .expect("the candidate ends the part");
    let waiting = session.save_test()["state"].clone();
    assert_eq!(
        json!([
            waiting["partSchedule"],
            waiting["startedLate"],
            waiting["opening"],
            waiting["unitAdditionalMilliseconds"],
            waiting["outcomes"]["LINK"],
        ]),
        json!([
            {
                "P1": { "opens": 1_767_603_600_000_i64, "closes": 1_767_603_660_000_i64 },
                "P2": { "opens": 1_767_603_690_000_i64, "closes": 1_767_603_750_000_i64 },
            },
            ["P1", 40_000],
            [1, "P2"],
            { "P2": 30_000 },
            { "single": { "uri": "moons.html" } },
        ])
    );
    session
        .end_elapsed(&content, at(90_000))
        .expect("the second part opens");
    session
        .end_test(&content, at(100_000))
        .expect("the candidate ends the test");
    let two = VariableValue::Single(Single::Float(2.0));
    let score = ExternalScore {
        key: None,
        outcome: rating,
        value: two,
    };
    session
        .score_externally(&content, at(110_000), [score])
        .expect("the outcome is externally scored");
    assert_eq!(
        session.save_test()["state"]["externalScores"],
        json!({ "RATING": { "single": { "float": 2.0 } } })
    );
}

/// What of the form says that processing stopped, which no file of the
/// corpus holds either.
#[test]
fn a_session_whose_processing_stopped_has_the_form_of_version_1() {
    let content = individual();
    let mut session = TestSession::new(&content, at(0), 3);
    session
        .begin(&content, at(0))
        .expect("the first item begins");
    let mut form = session.save();
    form.test["state"]["outcomeProcessingStopped"] = json!(true);
    let item = form
        .items
        .get_mut(&0)
        .and_then(|item| item.session.as_mut())
        .expect("the first item is saved");
    item["state"]["stoppedProcessing"] = json!("responseProcessing");
    let restored = TestSession::restore(&content, &form, Restored::All).expect("the form restores");
    assert!(restored.outcome_processing_stopped());
    assert_eq!(
        restored
            .item_session(&content, &key("I1"))
            .and_then(|item| item.stopped_processing()),
        Some(StoppedProcessing::Response)
    );
    assert_eq!(restored.save(), form);
}

/// Every save of an attempt writes its test-level part and the part of the
/// item answered, so a member that holds nothing is not written. Their
/// lengths after one choice are held at what was measured (design decision
/// "Budgets are chosen before they are measured, and measured from the first
/// item on"): the seed and the times are fixed, so the count is exact.
#[test]
fn a_session_after_one_choice_saves_in_as_many_bytes_as_were_measured() {
    let content = individual();
    let mut session = TestSession::new(&content, at(0), 3);
    session
        .begin(&content, at(0))
        .expect("the first item begins");
    session
        .respond(&content, at(5_000), &key("I1"), choice("B"))
        .expect("the response is recorded");
    let saved = session.save();
    let item = saved.items[&0]
        .session
        .as_ref()
        .expect("the item answered has a session");
    let length = |part: &Json| part.to_string().len();
    assert_eq!((length(&saved.test), length(item)), (343, 437));
    assert_eq!(
        TestSession::restore(&content, &saved, Restored::All).expect("the session restores"),
        session
    );
}

/// qti/test-processing#Test-level part of a shorter test
#[test]
fn the_test_level_part_does_not_grow_with_the_number_of_items() {
    let without_second = individual_with(|test| {
        test.replace(
            r#"<qti-assessment-item-ref identifier="I2" href="item-2.xml"/>"#,
            "",
        )
    });
    let saved = |content: &TestContent| TestSession::new(content, at(0), 3).save();
    let (two, mut one) = (saved(&individual()), saved(&without_second));
    assert_eq!(one.test["state"]["planLength"], json!(1));
    one.test["state"]["planLength"] = json!(2);
    assert_eq!(one.test["state"]["given"], json!([[0, 1]]));
    one.test["state"]["given"] = json!([[0, 2]]);
    assert_eq!(two.test, one.test);
    assert_eq!((two.items.len(), one.items.len()), (2, 1));
}

#[test]
fn an_item_session_never_needed_is_derived_from_its_seed_as_created() {
    let content = individual();
    let mut created = TestSession::new(&content, at(0), 3);
    created
        .navigate(&content, at(0), Move::Next)
        .expect("the next item is available");
    let saved = held(&created.save(), &[1]);
    let keys = plan(&created, &content);
    let mut restored = TestSession::restore(&content, &saved, Restored::Held(&keys))
        .expect("the session restores");
    created
        .begin(&content, at(0))
        .expect("the second item begins");
    restored
        .begin(&content, at(0))
        .expect("the second item begins");
    assert_eq!(restored.save_item_session(1), created.save_item_session(1));
    assert_eq!(created.sessions_held().collect::<Vec<_>>(), [1]);
    let parts = created.save();
    assert_eq!(created.save_item_session(0), None, "I1 was never begun");
    assert_eq!(created.save_item_session(1), parts.items[&1].session);
    assert_eq!(
        created.save_instance(1).as_ref(),
        Some(&parts.items[&1].instance)
    );
    assert_eq!(created.save_instance(2), None);
}

/// qti/test-processing#Input needing an item not restored
#[test]
fn an_input_needing_an_item_not_restored_is_rejected() {
    let content = individual();
    let mut created = TestSession::new(&content, at(0), 3);
    created
        .begin(&content, at(0))
        .expect("the first item begins");
    let saved = held(&created.save(), &[1]);
    let keys = plan(&created, &content);
    let restore = || {
        TestSession::restore(&content, &saved, Restored::Held(&keys)).expect("the session restores")
    };
    let mut restored = restore();
    let first = key("I1");
    assert_eq!(
        restored.begin(&content, at(0)),
        Err(TestInputError::NotRestored(first.clone()))
    );
    assert_eq!(
        restored.end_test(&content, at(0)),
        Err(TestInputError::NotRestored(first))
    );
    assert_eq!(restored.save(), restore().save());
}

/// qti/test-processing#Input needing an item not restored
#[test]
fn a_session_restored_with_only_its_items_rejects_an_input_once_a_time_limit_has_elapsed() {
    let content = support::test("time-limits/test-part-maximum");
    let mut created = TestSession::new(&content, at(0), 5);
    created.begin(&content, at(0)).expect("I1 begins");
    let saved = held(&created.save(), &[0]);
    let restore =
        || TestSession::restore_items(&content, &saved).expect("the session restores with I1");
    let mut restored = restore();
    assert_eq!(
        restored.respond(&content, at(121_000), &key("I1"), choice("B")),
        Err(TestInputError::PlanNotRestored),
        "ending the part needs every item"
    );
    assert_eq!(restored, restore());
    restored
        .respond(&content, at(60_000), &key("I1"), choice("B"))
        .expect("the part's time has not elapsed");
    created
        .respond(&content, at(60_000), &key("I1"), choice("B"))
        .expect("the part's time has not elapsed");
    assert_eq!(restored.save_item_session(0), created.save_item_session(0));
    assert_eq!(restored.save_test(), created.save_test());
}

/// Without its plan, a session cannot tell where an item it does not hold
/// stands, so one whose test has ended, which presents no current item,
/// restores with no item and rejects an input as ended.
#[test]
fn a_session_whose_test_has_ended_restores_with_only_its_items_holding_none() {
    let content = individual();
    let mut ended = TestSession::new(&content, at(0), 0);
    ended
        .end_test_part(&content, at(0))
        .expect("the test part ends");
    assert_eq!(ended.state(), TestState::Closed);
    let mut restored = TestSession::restore_items(&content, &held(&ended.save(), &[]))
        .expect("the session restores with no item");
    let before = restored.clone();
    assert_eq!(
        restored.respond(&content, at(0), &key("I1"), choice("B")),
        Err(TestInputError::Closed)
    );
    assert_eq!(restored, before);
}

/// qti/test-processing#Restore without the current item
#[test]
fn a_session_restored_with_only_its_items_needs_the_item_at_its_position_while_the_candidate_interacts()
 {
    let content = individual();
    let mut session = TestSession::new(&content, at(0), 3);
    assert!(
        TestSession::restore_items(&content, &held(&session.save(), &[1])).is_ok(),
        "a session not begun runs no timer"
    );
    session.begin(&content, at(0)).expect("the test begins");
    let without_current = held(&session.save(), &[1]);
    assert!(matches!(
        TestSession::restore_items(&content, &without_current)
            .map(|_| ())
            .expect_err("the timers need the current item"),
        RestoreError::PlanGap(0)
    ));
    session
        .terminate(&content, at(1_000))
        .expect("the test ends");
    assert!(
        TestSession::restore_items(&content, &held(&session.save(), &[1])).is_ok(),
        "an ended test runs no timer"
    );
}

/// qti/test-processing#Selection with replacement
#[test]
fn an_instance_of_a_reference_selected_with_replacement_restores_alone_by_its_key() {
    let content = support::test("selection/with-replacement");
    let third = key("I1[3]");
    let mut created = TestSession::new(&content, at(0), 1);
    created
        .navigate(&content, at(0), Move::To(third.clone()))
        .expect("the third instance is available");
    created
        .begin(&content, at(0))
        .expect("the third instance begins");
    let mut restored = TestSession::restore_items(&content, &held(&created.save(), &[2]))
        .expect("the session restores with the third instance");
    let response = || {
        BTreeMap::from([(
            Identifier::from_static("RESPONSE"),
            VariableValue::Single(Single::Integer(12)),
        )])
    };
    created
        .respond(&content, at(5_000), &third, response())
        .expect("the third instance takes a response");
    restored
        .respond(&content, at(5_000), &third, response())
        .expect("the third instance takes a response");
    assert_eq!(restored.save_item_session(2), created.save_item_session(2));
    let second = key("I1[2]");
    assert_eq!(
        restored.respond(&content, at(6_000), &second, response()),
        Err(TestInputError::NotRestored(second)),
        "the session knows only the key of the instance it holds"
    );
}

/// qti/test-processing#Shuffled session restored
#[test]
fn a_session_of_a_shuffled_section_restores_with_its_items_out_of_document_order() {
    let content = support::test("ordering/shuffle-with-fixed");
    let shuffled = (0..64)
        .map(|seed| TestSession::new(&content, at(0), seed))
        .find(|session| {
            plan(session, &content)
                .iter()
                .map(|key| key.reference.as_str())
                .ne(["I1", "I2", "I3", "I4"])
        })
        .expect("a seed shuffles the section");
    let restored = TestSession::restore(&content, &shuffled.save(), Restored::All)
        .unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(plan(&restored, &content), plan(&shuffled, &content));
}

#[test]
fn floats_that_are_not_finite_survive_saving() {
    let item = support::item("choice/single-selection");
    let mut saved = ItemSession::new(&item, 3).save();
    saved["state"]["outcomes"]["SCORE"] = json!({ "single": { "float": "-INF" } });
    let session = ItemSession::restore(&item, &saved).expect("the session restores");
    assert_eq!(
        session.variable(&Identifier::from_static("SCORE")),
        Some(VariableValue::Single(Single::Float(f64::NEG_INFINITY)))
    );
    assert_eq!(session.save(), saved);
}

#[test]
fn a_file_is_saved_by_its_reference_media_type_and_name() {
    let item = support::item("upload/accepted-type");
    let mut session = ItemSession::new(&item, 3);
    session.begin(&item, at(0)).expect("the attempt begins");
    let essay = VariableValue::Single(Single::File(File {
        reference: "uploads/essay".to_owned(),
        media_type: "application/pdf".parse().expect("the media type is one"),
        name: Some("essay.pdf".to_owned()),
    }));
    session
        .respond(&item, [(Identifier::from_static("RESPONSE"), essay)].into())
        .expect("the file is recorded");
    let saved = session.save();
    assert_eq!(
        saved["state"]["responses"]["RESPONSE"],
        json!({ "single": { "file": {
            "reference": "uploads/essay",
            "mediaType": "application/pdf",
            "name": "essay.pdf",
        } } })
    );
    assert_eq!(
        ItemSession::restore(&item, &stored(&saved)).expect("the session restores"),
        session
    );
}

#[test]
fn a_session_of_a_test_that_selects_its_items_restores_some_with_its_plan() {
    let content = support::test("selection/with-replacement");
    let mut session = TestSession::new(&content, at(0), 3);
    session
        .begin(&content, at(0))
        .expect("the first item begins");
    let saved = stored_session(&session.save());
    assert_eq!(
        TestSession::restore(&content, &saved, Restored::All).expect("the session restores"),
        session
    );
    let keys = plan(&session, &content);
    let mut restored = TestSession::restore(&content, &held(&saved, &[0]), Restored::Held(&keys))
        .expect("the plan gives the order of the items");
    let three = BTreeMap::from([(
        Identifier::from_static("RESPONSE"),
        VariableValue::Single(Single::Integer(3)),
    )]);
    restored
        .respond(&content, at(5_000), &keys[0], three.clone())
        .expect("the first item takes a response");
    session
        .respond(&content, at(5_000), &keys[0], three)
        .expect("the first item takes a response");
    assert_eq!(restored.save_test(), session.save_test());
    assert_eq!(restored.save_item_session(0), session.save_item_session(0));
    let repeated: Vec<ItemKey> = keys.iter().map(|_| keys[0].clone()).collect();
    assert!(matches!(
        TestSession::restore(&content, &held(&saved, &[0]), Restored::Held(&repeated))
            .map(|_| ())
            .expect_err("a plan names each item once")
            ,
        RestoreError::ReferenceMismatch(reference) if reference == keys[0].reference
    ));
    assert!(matches!(
        restore_failure(&content, &held(&saved, &[0, 1, 3])),
        RestoreError::PlanGap(2)
    ));
}

#[test]
fn a_suspended_session_restores_suspended() {
    let content = individual();
    let mut session = TestSession::new(&content, at(0), 3);
    session
        .begin(&content, at(0))
        .expect("the first item begins");
    session
        .suspend(&content, at(5_000))
        .expect("the session suspends");
    let saved = stored_session(&session.save());
    let restored =
        TestSession::restore(&content, &saved, Restored::All).expect("the session restores");
    assert_eq!(restored, session);
    assert_eq!(restored.state(), TestState::Suspended);
    let mut test = saved.test.clone();
    test["state"]["state"] = json!("suspended");
    let marked = SavedTestSession {
        test,
        ..saved.clone()
    };
    assert!(matches!(
        TestSession::restore(&content, &marked, Restored::All),
        Err(error) if matches!(error, RestoreError::Malformed(_))
    ));
    let mut test = saved.test.clone();
    test["state"]["state"] = json!("closed");
    let suspended_and_ended = SavedTestSession { test, ..saved };
    assert!(matches!(
        restore_failure(&content, &suspended_and_ended),
        RestoreError::Lifecycle
    ));
}

/// The second and third item, never reached, hold no session before the end
/// and none after it: their sessions follow from their instances.
///
/// qti/test-processing#Test ended before its last item
#[test]
fn an_item_never_reached_is_saved_without_a_session_and_restored_closed() {
    let content = support::linear_total();
    let mut session = TestSession::new(&content, at(0), 5);
    session
        .begin(&content, at(0))
        .expect("the first item begins");
    session
        .end_test(&content, at(1_000))
        .expect("the test ends");
    let saved = stored_session(&session.save());
    let held: Vec<usize> = saved
        .items
        .iter()
        .filter(|(_, item)| item.session.is_some())
        .map(|(position, _)| *position)
        .collect();
    assert_eq!(held, [0]);
    let restored =
        TestSession::restore(&content, &saved, Restored::All).expect("the session restores");
    let zero = VariableValue::Single(Single::Float(0.0));
    for key in plan(&restored, &content) {
        let item = restored
            .item_session(&content, &key)
            .expect("the session presents the item");
        assert_eq!(item.state(), ItemState::Closed, "{key}");
        assert_eq!(
            item.variable(&Identifier::from_static("SCORE")),
            Some(zero.clone()),
            "{key}"
        );
    }
}
