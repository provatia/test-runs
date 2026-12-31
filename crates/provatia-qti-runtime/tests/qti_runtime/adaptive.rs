//! Adaptive sections: the stages a session rejects, what it accepts while
//! it awaits one, a section its pre-condition skips, a branch rule passes,
//! or its maximum time ends, and a session saved while it waits.

use std::collections::BTreeMap;

use provatia_qti::{Identifier, Single, VariableValue};
use provatia_qti_runtime::{
    ItemInput, ItemInputError, ItemState, Move, Restored, StageOutcomes, TestInputError,
    TestSession, TestState,
};

use serde_json::json;

use crate::support::{
    adaptive_section, adaptive_subtests, at, by_reference, choice, constant, identifiers, item_ref,
    key, points, rule, section, standing, test, test_part, test_with,
};

#[test]
fn a_stage_of_an_item_presented_already_a_section_not_awaited_or_a_mistyped_outcome_is_rejected() {
    let content = test("adaptive-section/two-stages");
    let s1 = Identifier::from_static("S1");
    let mut session = TestSession::new(&content, at(0), 1);
    session
        .stage(
            &content,
            at(1_000),
            &s1,
            &identifiers(&["q1"]),
            StageOutcomes::default(),
        )
        .expect("q1 is in the pool");
    session.begin(&content, at(2_000)).expect("q1 begins");
    session
        .submit(&content, at(3_000), &key("q1"))
        .expect("q1 is submitted");
    session
        .navigate(&content, at(4_000), Move::Next)
        .expect("the stage is exhausted");
    let before = session.clone();
    let rejected = [
        (
            session.stage(
                &content,
                at(5_000),
                &s1,
                &identifiers(&["q1"]),
                StageOutcomes::default(),
            ),
            TestInputError::OutsidePool(Identifier::from_static("q1")),
        ),
        (
            session.stage(
                &content,
                at(5_000),
                &s1,
                &identifiers(&["q2", "q2"]),
                StageOutcomes::default(),
            ),
            TestInputError::OutsidePool(Identifier::from_static("q2")),
        ),
        (
            session.stage(
                &content,
                at(5_000),
                &Identifier::from_static("S2"),
                &[],
                StageOutcomes::default(),
            ),
            TestInputError::NotAwaiting(Identifier::from_static("S2")),
        ),
        (
            session.stage(
                &content,
                at(5_000),
                &s1,
                &[],
                StageOutcomes {
                    test: BTreeMap::from([(
                        Identifier::from_static("THETA"),
                        VariableValue::Single(Single::Integer(1)),
                    )]),
                    ..StageOutcomes::default()
                },
            ),
            TestInputError::StageOutcome(Identifier::from_static("THETA")),
        ),
    ];
    for (result, failure) in rejected {
        assert_eq!(result, Err(failure));
    }
    assert_eq!(
        session, before,
        "a rejected stage leaves the session as it was"
    );
    assert_eq!(session.state(), TestState::AwaitingStage);
}

#[test]
fn a_stage_moves_the_draws_of_a_section_after_it_on() {
    let unanswered = r#"<qti-lt><qti-variable identifier="TOTAL"/><qti-base-value base-type="integer">2</qti-base-value></qti-lt>"#;
    let one = rule("qti-pre-condition", "", unanswered) + &item_ref("I1", "");
    let selection = r#"<qti-selection select="2" with-replacement="true"/>"#;
    let sections = adaptive_section("A", "", &item_ref("Q", ""))
        + &section("S", &(selection.to_owned() + &section("N", &one)));
    let content = points(&[test_part("P1", ["linear", "individual"], &sections)]);
    let adaptive = Identifier::from_static("A");
    let mut session = TestSession::new(&content, at(0), 1);
    let outcomes = StageOutcomes::default();
    session
        .stage(
            &content,
            at(1_000),
            &adaptive,
            &identifiers(&["Q"]),
            outcomes,
        )
        .expect("the stage comes");
    let mut stood = Vec::new();
    while let Some(item) = standing(&session, &content) {
        if session.state() == TestState::AwaitingStage {
            session
                .no_stage(&content, at(2_000), &adaptive)
                .expect("no other stage comes");
            continue;
        }
        session.begin(&content, at(2_000)).expect("the item begins");
        session
            .respond(&content, at(2_000), &key(&item), choice("B"))
            .expect("the item takes an answer");
        session
            .navigate(&content, at(2_000), Move::Next)
            .expect("the candidate goes on");
        stood.push(item);
    }
    assert_eq!(stood, ["Q", "I1[1]"]);
}

/// The item declares its outcome `WEIGHT` as a float.
#[test]
fn an_item_outcome_of_a_stage_of_another_type_is_rejected() {
    let content = test("adaptive-section/item-outcomes");
    let [item, outcome] = ["Q1", "WEIGHT"].map(Identifier::from_static);
    let weight = VariableValue::Single(Single::Integer(1));
    let outcomes = StageOutcomes {
        items: BTreeMap::from([(item.clone(), BTreeMap::from([(outcome.clone(), weight)]))]),
        ..StageOutcomes::default()
    };
    let mut session = TestSession::new(&content, at(0), 1);
    assert_eq!(
        session.stage(
            &content,
            at(1_000),
            &Identifier::from_static("A"),
            &identifiers(&["Q1"]),
            outcomes,
        ),
        Err(TestInputError::StageItemOutcome { item, outcome })
    );
}

/// The item declares a response variable, and every item has the context
/// and the built-in variables: none of them is the engine's to set.
#[test]
fn an_item_outcome_of_a_stage_that_names_another_variable_of_the_item_is_ignored() {
    let content = test("adaptive-section/item-outcomes");
    let first = Identifier::from_static("Q1");
    let new = TestSession::new(&content, at(0), 1);
    let staged = |of_item| {
        let mut session = new.clone();
        session
            .stage(
                &content,
                at(1_000),
                &Identifier::from_static("A"),
                std::slice::from_ref(&first),
                StageOutcomes {
                    items: BTreeMap::from([(first.clone(), of_item)]),
                    ..StageOutcomes::default()
                },
            )
            .expect("Q1 is in the pool");
        session
    };
    for variable in ["RESPONSE", "QTI_CONTEXT", "numAttempts"] {
        let value = VariableValue::Single(Single::Integer(1));
        let named = BTreeMap::from([(Identifier::from_static(variable), value)]);
        assert_eq!(staged(named), staged(BTreeMap::new()), "{variable}");
    }
}

/// Each section's engine selects from the pool of its own section, and an
/// item of another is in no plan yet.
///
/// qti/test-processing#Item outside the pool
#[test]
fn a_stage_of_an_item_of_another_sections_pool_is_rejected() {
    let held = adaptive_section("A1", "", &item_ref("q1", ""))
        + &adaptive_section("A2", "", &item_ref("q2", ""));
    let content = points(&[test_part("P1", ["linear", "individual"], &held)]);
    let mut session = TestSession::new(&content, at(0), 1);
    let before = session.clone();
    let first = Identifier::from_static("A1");
    assert_eq!(
        session.stage(
            &content,
            at(1_000),
            &first,
            &identifiers(&["q2"]),
            StageOutcomes::default()
        ),
        Err(TestInputError::OutsidePool(Identifier::from_static("q2")))
    );
    assert_eq!(session, before);
}

#[test]
fn a_session_awaiting_a_stage_takes_no_candidate_input_and_has_no_position() {
    let content = test("adaptive-section/two-stages");
    let mut session = TestSession::new(&content, at(0), 1);
    assert!(session.position(&content).is_none());
    let moves = session.moves(&content, at(0));
    assert!(!moves.next && !moves.end_test, "{moves:?}");
    assert_eq!(
        session.begin(&content, at(1_000)),
        Err(TestInputError::AwaitingStage)
    );
    let restored = TestSession::restore(&content, &session.save(), Restored::All)
        .expect("the session restores");
    assert_eq!(restored, session);
    assert_eq!(
        restored
            .stage_request(&content)
            .map(|request| request.section),
        Some(Identifier::from_static("S1"))
    );
}

#[test]
fn an_adaptive_section_whose_pre_condition_is_false_is_skipped() {
    let content = test_with("adaptive-section/two-stages", |test| {
        test.replace(
            "<qti-adaptive-selection>",
            r#"<qti-pre-condition><qti-base-value base-type="boolean">false</qti-base-value></qti-pre-condition>
               <qti-adaptive-selection>"#,
        )
    });
    let session = TestSession::new(&content, at(0), 1);
    assert_eq!(session.state(), TestState::Interacting);
    assert_eq!(session.stage_request(&content), None);
    assert_eq!(
        session
            .position(&content)
            .map(|position| position.key.reference.clone()),
        Some(Identifier::from_static("z1"))
    );
}

/// The session awaits the first stage of `S1`, whose part presents nothing
/// else, and then the one after `q2`.
#[test]
fn a_session_awaiting_a_stage_restores_and_so_does_one_terminated_there() {
    let content = test("adaptive-section/waiting-excluded");
    let restores = |session: &TestSession| {
        let restored = TestSession::restore(&content, &session.save(), Restored::All)
            .expect("the session restores");
        assert_eq!(restored, *session);
    };
    let mut session = TestSession::new(&content, at(0), 1);
    for stage in [None, Some("q2")] {
        if let Some(item) = stage {
            session
                .stage(
                    &content,
                    at(1_000),
                    &Identifier::from_static("S1"),
                    &identifiers(&[item]),
                    StageOutcomes::default(),
                )
                .expect("q2 is in the pool");
            session
                .navigate(&content, at(2_000), Move::Next)
                .expect("the stage is exhausted");
        }
        assert_eq!(session.state(), TestState::AwaitingStage);
        restores(&session);
        let mut terminated = session.clone();
        terminated
            .terminate(&content, at(3_000))
            .expect("a session awaiting a stage is terminated");
        assert_eq!(terminated.state(), TestState::Closed);
        restores(&terminated);
    }
}

#[test]
fn a_session_closed_by_the_end_of_its_last_adaptive_section_restores() {
    let content = test("adaptive-section/waiting-excluded");
    let s1 = Identifier::from_static("S1");
    let mut session = TestSession::new(&content, at(0), 1);
    session
        .stage(
            &content,
            at(1_000),
            &s1,
            &identifiers(&["q2"]),
            StageOutcomes::default(),
        )
        .expect("q2 is in the pool");
    session
        .navigate(&content, at(2_000), Move::Next)
        .expect("the stage is exhausted");
    session
        .stage(&content, at(3_000), &s1, &[], StageOutcomes::default())
        .expect("the engine returns no further items");
    assert_eq!(session.state(), TestState::Closed);
    let restored = TestSession::restore(&content, &session.save(), Restored::All)
        .expect("the session restores where the section ended it");
    assert_eq!(restored, session);
}

/// qti/test-processing#Input needing an item not restored
#[test]
fn a_stage_its_absence_and_the_resumption_past_it_need_every_item() {
    let content = test("adaptive-section/two-stages");
    let section = Identifier::from_static("S1");
    let awaiting = TestSession::new(&content, at(0), 1);
    let mut passed = awaiting.clone();
    passed.suspend(&content, at(0)).expect("it suspends");
    passed
        .no_stage(&content, at(0), &section)
        .expect("S1 is awaited");
    let lacking = |session: &TestSession| {
        let mut saved = session.save();
        saved.items.clear();
        TestSession::restore(&content, &saved, Restored::Held(&[key("z1")]))
            .expect("the session restores with no item")
    };
    let [mut awaiting, mut passed] = [&awaiting, &passed].map(lacking);
    let needed = Err(TestInputError::NotRestored(key("z1")));
    let stage = identifiers(&["q1"]);
    assert_eq!(
        awaiting.stage(&content, at(0), &section, &stage, StageOutcomes::default()),
        needed
    );
    assert_eq!(awaiting.no_stage(&content, at(0), &section), needed);
    assert_eq!(awaiting.state(), TestState::AwaitingStage);
    assert_eq!(passed.resume(&content, at(0)), needed);
    assert_eq!(passed.state(), TestState::Suspended);
}

#[test]
fn a_section_cut_short_that_ends_its_part_ends_the_test_and_one_not_awaited_is_refused() {
    let content = test("adaptive-section/waiting-excluded");
    let mut session = TestSession::new(&content, at(0), 1);
    let other = Identifier::from_static("S9");
    assert_eq!(
        session.no_stage(&content, at(1_000), &other),
        Err(TestInputError::NotAwaiting(other))
    );
    session
        .no_stage(&content, at(2_000), &Identifier::from_static("S1"))
        .expect("the session awaits a stage of S1");
    assert_eq!(
        session.state(),
        TestState::Closed,
        "S1 is the part's last section"
    );
    assert_eq!(session.stage_request(&content), None);
}

/// The candidate answers `q1`, passes `q2`, and comes back to both once the
/// engine has ended the section, which has a minute, or no stage has come.
///
/// qti/test-processing#Items of an ended adaptive section
#[test]
fn the_items_of_an_adaptive_section_of_a_nonlinear_part_close_as_it_ends() {
    let content = test_with("adaptive-section/two-stages", |test| {
        test.replace(r#""linear""#, r#""nonlinear""#).replace(
            "<qti-adaptive-selection>",
            r#"<qti-time-limits max-time="60"/><qti-adaptive-selection>"#,
        )
    });
    let s1 = Identifier::from_static("S1");
    let stage = |session: &mut TestSession, items: &[&'static str]| {
        let items = identifiers(items);
        session
            .stage(&content, at(0), &s1, &items, StageOutcomes::default())
            .expect("the session awaits a stage of S1");
    };
    let mut ended = TestSession::new(&content, at(0), 1);
    stage(&mut ended, &["q1", "q2"]);
    ended.begin(&content, at(0)).expect("q1 begins");
    ended
        .respond(&content, at(0), &key("q1"), choice("B"))
        .expect("q1 takes a response");
    for left in ["q1", "q2"] {
        ended
            .navigate(&content, at(0), Move::Next)
            .unwrap_or_else(|error| panic!("{left}: {error}"));
    }
    let mut cut_short = ended.clone();
    stage(&mut ended, &[]);
    cut_short
        .no_stage(&content, at(0), &s1)
        .expect("the session awaits a stage of S1");
    for mut session in [ended, cut_short] {
        assert_eq!(standing(&session, &content).as_deref(), Some("z1"));
        for item in ["q1", "q2"] {
            session
                .navigate(&content, at(0), Move::To(key(item)))
                .expect("the candidate may look at the item");
            let closed = |input| {
                Err(TestInputError::Item(ItemInputError::WrongState {
                    input,
                    state: ItemState::Closed,
                }))
            };
            assert_eq!(session.begin(&content, at(0)), closed(ItemInput::Begin));
            assert_eq!(
                session.respond(&content, at(0), &key(item), choice("A")),
                closed(ItemInput::Respond)
            );
        }
        let q1 = session.item_session(&content, &key("q1"));
        let score = Identifier::from_static("SCORE");
        assert_eq!(
            q1.and_then(|q1| q1.variable(&score)),
            Some(VariableValue::Single(Single::Float(1.0)))
        );
        let timed = session.timed_units(&content, at(0));
        assert!(timed.iter().all(|unit| unit.identifier != s1), "{timed:?}");
        assert_eq!(session.next_expiry(&content), None);
        let restored = TestSession::restore(&content, &session.save(), Restored::All)
            .expect("the session restores");
        assert_eq!(restored, session);
    }
}

/// qti/test-processing#Score of an ended adaptive section
#[test]
fn the_scores_of_an_ended_adaptive_section_count_before_its_simultaneous_part_ends() {
    let content = test_with("adaptive-section/two-stages", |test| {
        test.replace(r#""linear""#, r#""nonlinear""#)
            .replace(r#""individual""#, r#""simultaneous""#)
            .replace(
                "<qti-test-part",
                r#"<qti-outcome-declaration identifier="TOTAL" cardinality="single" base-type="float"/><qti-test-part"#,
            )
            .replace(
                "</qti-assessment-test>",
                r#"<qti-outcome-processing><qti-set-outcome-value identifier="TOTAL"><qti-sum><qti-test-variables variable-identifier="SCORE"/></qti-sum></qti-set-outcome-value></qti-outcome-processing></qti-assessment-test>"#,
            )
    });
    let [s1, total] = ["S1", "TOTAL"].map(Identifier::from_static);
    let scored = VariableValue::Single(Single::Float(1.0));
    let stage = |session: &mut TestSession, items: &[&'static str]| {
        let items = identifiers(items);
        session
            .stage(&content, at(0), &s1, &items, StageOutcomes::default())
            .expect("the session awaits a stage of S1");
    };
    let mut session = TestSession::new(&content, at(0), 1);
    stage(&mut session, &["q1", "q2"]);
    session.begin(&content, at(0)).expect("q1 begins");
    session
        .respond(&content, at(0), &key("q1"), choice("B"))
        .expect("q1 takes a response");
    for left in ["q1", "q2"] {
        session
            .navigate(&content, at(0), Move::Next)
            .unwrap_or_else(|error| panic!("{left}: {error}"));
    }
    assert_ne!(session.outcome(&total), Some(&scored));
    stage(&mut session, &[]);
    assert_eq!(standing(&session, &content).as_deref(), Some("z1"));
    assert_eq!(session.outcome(&total), Some(&scored));
}

#[test]
fn a_session_terminated_while_awaiting_a_stage_that_ends_its_part_restores() {
    let linear = ["linear", "individual"];
    let content = points(&[
        test_part(
            "P1",
            linear,
            &adaptive_section("A1", "", &(item_ref("I1", "") + &item_ref("I2", ""))),
        ),
        test_part("P2", linear, &section("S2", &item_ref("I3", ""))),
    ]);
    let a1 = Identifier::from_static("A1");
    let mut session = TestSession::new(&content, at(0), 1);
    session
        .stage(
            &content,
            at(1_000),
            &a1,
            &identifiers(&["I1"]),
            StageOutcomes::default(),
        )
        .expect("I1 is in the pool");
    session
        .navigate(&content, at(2_000), Move::Next)
        .expect("the stage is exhausted");
    session
        .terminate(&content, at(3_000))
        .expect("a session awaiting a stage is terminated");
    let restored = TestSession::restore(&content, &session.save(), Restored::All)
        .expect("the session restores where the delivery system ended it");
    assert_eq!(restored, session);
}

#[test]
fn a_session_ended_in_the_part_after_an_adaptive_section_restores_with_no_item() {
    let content = adaptive_subtests();
    let mut session = TestSession::new(&content, at(0), 1);
    session
        .no_stage(&content, at(1_000), &Identifier::from_static("A1"))
        .expect("the session awaits a stage of A1");
    assert_eq!(standing(&session, &content).as_deref(), Some("I3"));
    session
        .end_test(&content, at(2_000))
        .expect("the candidate ends the test");
    let mut saved = session.save();
    saved.items.clear();
    TestSession::restore_items(&content, &saved)
        .expect("a session that holds no item restores as one closed");
}

/// qti/test-processing#Suspended while awaiting a stage
#[test]
fn a_session_suspended_while_awaiting_a_stage_awaits_it_again_when_resumed() {
    let content = test("adaptive-section/two-stages");
    let mut session = TestSession::new(&content, at(0), 1);
    let request = session.stage_request(&content);
    session
        .suspend(&content, at(1_000))
        .expect("a session awaiting a stage suspends");
    assert_eq!(session.state(), TestState::Suspended);
    assert!(session.position(&content).is_none());
    assert_eq!(
        session.stage_request(&content),
        request,
        "the stage is still awaited"
    );
    let other = Identifier::from_static("S2");
    assert_eq!(
        session.no_stage(&content, at(2_000), &other),
        Err(TestInputError::NotAwaiting(other))
    );
    let restored = TestSession::restore(&content, &session.save(), Restored::All)
        .expect("the session restores suspended while it awaits a stage");
    assert_eq!(restored, session);
    session
        .resume(&content, at(60_000))
        .expect("the session resumes");
    assert_eq!(session.state(), TestState::AwaitingStage);
    assert_eq!(session.stage_request(&content), request);
}

/// qti/test-processing#Stage supplied while suspended
#[test]
fn a_stage_supplied_while_suspended_is_presented_once_the_session_resumes() {
    let content = test("adaptive-section/two-stages");
    let mut session = TestSession::new(&content, at(0), 1);
    let section = Identifier::from_static("S1");
    session
        .suspend(&content, at(1_000))
        .expect("the session suspends");
    session
        .stage(
            &content,
            at(2_000),
            &section,
            &identifiers(&["q2"]),
            StageOutcomes::default(),
        )
        .expect("a suspended session takes the stage it awaits");
    assert_eq!(session.state(), TestState::Suspended);
    assert_eq!(session.stage_request(&content), None);
    assert_eq!(
        session.begin(&content, at(3_000)),
        Err(TestInputError::Suspended)
    );
    session
        .resume(&content, at(10_000))
        .expect("the session resumes");
    assert_eq!(
        session
            .position(&content)
            .map(|position| position.key.reference.clone()),
        Some(Identifier::from_static("q2"))
    );
}

#[test]
fn a_section_ended_while_suspended_is_moved_past_once_the_session_resumes() {
    let content = test("adaptive-section/two-stages");
    let mut session = TestSession::new(&content, at(0), 1);
    let section = Identifier::from_static("S1");
    session
        .suspend(&content, at(1_000))
        .expect("the session suspends");
    session
        .no_stage(&content, at(2_000), &section)
        .expect("a suspended session takes the news that no stage will come");
    assert_eq!(session.state(), TestState::Suspended);
    assert_eq!(session.stage_request(&content), None);
    assert_eq!(
        session.finished_adaptive_sections(),
        std::slice::from_ref(&section)
    );
    assert_eq!(
        session.no_stage(&content, at(3_000), &section),
        Err(TestInputError::NotAwaiting(section.clone()))
    );
    let restored = TestSession::restore(&content, &session.save(), Restored::All)
        .expect("the session restores with its section ended");
    assert_eq!(restored, session);
    session
        .resume(&content, at(10_000))
        .expect("the session resumes");
    assert_eq!(
        session
            .position(&content)
            .map(|position| position.key.reference.clone()),
        Some(Identifier::from_static("z1")),
        "the item that follows the section"
    );
}

/// `adaptive-section/two-stages` with ten seconds for `S1`, its test part
/// navigated in `mode`, in which `q1` of `S1` was begun when the time passed.
#[test]
fn an_adaptive_section_whose_maximum_time_elapsed_asks_for_no_further_stage() {
    for mode in ["linear", "nonlinear"] {
        let content = test_with("adaptive-section/two-stages", |test| {
            test.replace(
                "<qti-adaptive-selection>",
                r#"<qti-time-limits max-time="10"/><qti-adaptive-selection>"#,
            )
            .replace(r#""linear""#, &format!(r#""{mode}""#))
        });
        let s1 = Identifier::from_static("S1");
        let stage = identifiers(&["q1"]);
        let mut session = TestSession::new(&content, at(0), 1);
        session
            .stage(&content, at(0), &s1, &stage, StageOutcomes::default())
            .expect("q1 is in the pool");
        session.begin(&content, at(1_000)).expect("q1 begins");
        assert_eq!(session.end_elapsed(&content, at(10_000)), Ok(vec![s1]));
        if mode == "nonlinear" {
            session
                .navigate(&content, at(11_000), Move::Next)
                .expect("the candidate moves on from the closed q1");
        }
        assert_eq!(
            standing(&session, &content).as_deref(),
            Some("z1"),
            "{mode}"
        );
    }
}

/// The part `P1` holds `a1` in a section, the adaptive sections `A1` and
/// `A2`, and `z1`; `P2` the adaptive section `A3` alone; and `P3` `z2` and,
/// at the end of the test, the adaptive section `A4`. The
/// branch rules of `a1`, `A1`, and `P1` lead where a case gives them a
/// target, no engine has a stage, and the candidate moves on from each item.
/// A rule that targets `q2`, an item of `A2`, is ignored.
///
/// qti/test-processing#Branch rule into an adaptive section
#[test]
fn a_branch_rule_leads_past_the_adaptive_sections_before_its_target_and_no_further() {
    let content = |item: &str, section_rule: &str, part: &str| {
        let branch = |target: &str| match target {
            "" => String::new(),
            target => rule(
                "qti-branch-rule",
                &format!(r#"target="{target}""#),
                &constant("boolean", "true"),
            ),
        };
        let linear = ["linear", "individual"];
        let first = [
            branch(part),
            section("S0", &item_ref("a1", &branch(item))),
            adaptive_section("A1", &branch(section_rule), &item_ref("q1", "")),
            adaptive_section("A2", "", &item_ref("q2", "")),
            section("S1", &item_ref("z1", "")),
        ];
        points(&[
            test_part("P1", linear, &first.concat()),
            test_part(
                "P2",
                linear,
                &adaptive_section("A3", "", &item_ref("q3", "")),
            ),
            test_part(
                "P3",
                linear,
                &(section("S2", &item_ref("z2", ""))
                    + &adaptive_section("A4", "", &item_ref("q4", ""))),
            ),
        ])
    };
    for (item, section, part, path) in [
        ("", "", "", "a1 A1 A2 z1 A3 z2 A4"),
        ("A2", "", "", "a1 A2 z1 A3 z2 A4"),
        ("z1", "", "", "a1 z1 A3 z2 A4"),
        ("S1", "", "", "a1 z1 A3 z2 A4"),
        ("q2", "", "", "a1 A1 A2 z1 A3 z2 A4"),
        ("EXIT_SECTION", "", "", "a1 A1 A2 z1 A3 z2 A4"),
        ("EXIT_TESTPART", "", "", "a1 A3 z2 A4"),
        ("EXIT_TEST", "", "", "a1"),
        ("", "A2", "", "a1 A1 A2 z1 A3 z2 A4"),
        ("", "z1", "", "a1 A1 z1 A3 z2 A4"),
        ("", "q2", "", "a1 A1 A2 z1 A3 z2 A4"),
        ("", "EXIT_SECTION", "", "a1 A1 A2 z1 A3 z2 A4"),
        ("", "EXIT_TESTPART", "", "a1 A1 A3 z2 A4"),
        ("", "EXIT_TEST", "", "a1 A1"),
        ("", "", "P2", "a1 A1 A2 z1 A3 z2 A4"),
        ("", "", "P3", "a1 A1 A2 z1 z2 A4"),
        ("", "", "EXIT_SECTION", "a1 A1 A2 z1 A3 z2 A4"),
        ("", "", "EXIT_TESTPART", "a1 A1 A2 z1 A3 z2 A4"),
        ("", "", "EXIT_TEST", "a1 A1 A2 z1"),
    ] {
        let content = content(item, section, part);
        let mut session = TestSession::new(&content, at(0), 1);
        let mut stood = Vec::new();
        while let Some(stands) = standing(&session, &content) {
            let now = at(1_000);
            let left = match session.stage_request(&content) {
                Some(request) => session.no_stage(&content, now, &request.section),
                None => session.navigate(&content, now, Move::Next),
            };
            left.unwrap_or_else(|error| panic!("{stands} is left: {error}"));
            stood.push(stands);
        }
        assert_eq!(session.state(), TestState::Closed);
        if path.ends_with("A3 z2 A4") {
            let ended = &session.save_test()["state"]["partsEnded"];
            assert_eq!(*ended, json!(["P1", "P2", "P3"]));
        }
        assert_eq!(
            stood.join(" "),
            path,
            "a1 to {item:?}, A1 to {section:?}, P1 to {part:?}"
        );
    }
}

/// The rule of `A` exits the test part, whose last item is `z`.
#[test]
fn an_adaptive_section_is_left_by_its_rule_once_no_stage_follows() {
    let exit = rule(
        "qti-branch-rule",
        r#"target="EXIT_TESTPART""#,
        &constant("boolean", "true"),
    );
    let pool = item_ref("q1", "") + &item_ref("q2", "");
    let held = adaptive_section("A", &exit, &pool) + &section("S", &item_ref("z", ""));
    let content = points(&[test_part("P", ["linear", "individual"], &held)]);
    let section = Identifier::from_static("A");
    let mut session = TestSession::new(&content, at(0), 1);
    for item in ["q1", "q2"] {
        assert_eq!(standing(&session, &content).as_deref(), Some("A"));
        session
            .stage(
                &content,
                at(0),
                &section,
                &identifiers(&[item]),
                StageOutcomes::default(),
            )
            .expect("the item is in the pool");
        assert_eq!(standing(&session, &content).as_deref(), Some(item));
        session
            .navigate(&content, at(0), Move::Next)
            .expect("the item is left");
    }
    session
        .no_stage(&content, at(0), &section)
        .expect("the section awaits a stage");
    assert_eq!(session.state(), TestState::Closed);
}

#[test]
fn a_branch_rule_to_a_part_of_an_adaptive_section_alone_passes_the_items_between() {
    let to_last = rule(
        "qti-branch-rule",
        r#"target="P3""#,
        &constant("boolean", "true"),
    );
    let linear = ["linear", "individual"];
    let content = points(&[
        test_part(
            "P1",
            linear,
            &(to_last + &section("S1", &item_ref("z1", ""))),
        ),
        test_part("P2", linear, &section("S2", &item_ref("z2", ""))),
        test_part("P3", linear, &adaptive_section("A", "", &item_ref("q", ""))),
    ]);
    let mut session = TestSession::new(&content, at(0), 1);
    session
        .navigate(&content, at(0), Move::Next)
        .expect("z1 ends P1");
    assert_eq!(standing(&session, &content).as_deref(), Some("A"));
}

#[test]
fn a_part_left_before_its_last_adaptive_section_does_not_ask_for_a_stage_of_it() {
    let exit = rule(
        "qti-branch-rule",
        r#"target="EXIT_TESTPART""#,
        &constant("boolean", "true"),
    );
    let linear = ["linear", "individual"];
    let first =
        section("S1", &item_ref("z1", &exit)) + &adaptive_section("A", "", &item_ref("q", ""));
    let content = points(&[
        test_part("P1", linear, &first),
        test_part("P2", linear, &section("S2", &item_ref("z2", ""))),
    ]);
    let mut session = TestSession::new(&content, at(0), 1);
    session
        .navigate(&content, at(0), Move::Next)
        .expect("z1 leaves P1");
    assert_eq!(standing(&session, &content).as_deref(), Some("z2"));
}

/// qti/test-processing#Adaptive section document of another identifier
#[test]
fn an_adaptive_section_document_runs_as_the_section_in_the_place_of_its_reference() {
    let (a2, reference) = (Identifier::from_static("A2"), Identifier::from_static("R"));
    let (to_section, to_reference) = (r#"target="A2""#, r#"target="R""#);
    for (rule_holds, path) in [("false", "a1 A1 A2 q2 A2 z1"), ("true", "a1 A2 q2 A2 z1")] {
        let branch = rule(
            "qti-branch-rule",
            to_section,
            &constant("boolean", rule_holds),
        );
        let sections = [
            section("S0", &item_ref("a1", &branch)),
            adaptive_section("A1", "", &item_ref("q1", "")),
            adaptive_section("A2", "", &item_ref("q2", "")),
            section("S1", &item_ref("z1", "")),
        ];
        let inline = points(&[test_part(
            "P1",
            ["linear", "individual"],
            &sections.concat(),
        )]);
        let included = by_reference(&inline, &a2, &reference, |test| test);
        let targeted = by_reference(&inline, &a2, &reference, |test| {
            test.replace(to_section, to_reference)
        });
        for content in [&inline, &included, &targeted] {
            let mut session = TestSession::new(content, at(0), 1);
            let mut stood = Vec::new();
            while let Some(stands) = standing(&session, content) {
                let now = at(1_000);
                let left = match session.stage_request(content) {
                    Some(request) if request.section == a2 && !stood.contains(&"q2".to_owned()) => {
                        session.stage(
                            content,
                            now,
                            &a2,
                            &identifiers(&["q2"]),
                            StageOutcomes::default(),
                        )
                    }
                    Some(request) => session.no_stage(content, now, &request.section),
                    None => session.navigate(content, now, Move::Next),
                };
                left.unwrap_or_else(|error| panic!("{stands} is left: {error}"));
                stood.push(stands);
            }
            assert_eq!(stood.join(" "), path, "{}", content.test().to_xml());
        }
    }
}

#[test]
fn a_section_whose_maximum_time_elapses_leads_into_the_adaptive_section_that_ends_the_part() {
    let content = test_with("adaptive-section/two-stages", |test| {
        let first = r#"<qti-assessment-section identifier="S0" title="Timed" visible="true">
                         <qti-time-limits max-time="10"/>
                         <qti-assessment-item-ref identifier="a1" href="item.xml"/>
                       </qti-assessment-section><qti-assessment-section identifier="S1""#;
        let (kept, _) = test
            .split_once(r#"<qti-assessment-section identifier="S2""#)
            .expect("the test has S2");
        let kept = kept.replace(r#"<qti-assessment-section identifier="S1""#, first);
        format!("{kept}</qti-test-part></qti-assessment-test>")
    });
    let mut session = TestSession::new(&content, at(0), 1);
    session
        .end_elapsed(&content, at(10_000))
        .expect("every item is held");
    assert_eq!(standing(&session, &content).as_deref(), Some("S1"));
}

/// qti/test-processing#Outcome that names a variable of an item
#[test]
fn an_outcome_of_a_stage_that_names_a_variable_of_an_item_or_a_duration_is_ignored() {
    let content = test("adaptive-section/two-stages");
    let mut session = TestSession::new(&content, at(0), 1);
    let reported = [
        "THETA",
        "q1.SCORE",
        "q1.1.SCORE",
        "duration",
        "P1.duration",
        "S1.duration",
        "S9.duration",
    ];
    let value = VariableValue::Single(Single::Float(5.0));
    let test = reported.map(|name| (Identifier::from_static(name), value.clone()));
    session
        .stage(
            &content,
            at(1_000),
            &Identifier::from_static("S1"),
            &identifiers(&["q1"]),
            StageOutcomes {
                test: test.into(),
                ..StageOutcomes::default()
            },
        )
        .expect("q1 is in the pool");
    let set = session.outcomes().filter(|(_, held)| **held == value);
    let set: Vec<&str> = set.map(|(name, _)| name.as_str()).collect();
    assert_eq!(set, ["S9.duration", "THETA"], "the test has no S9");
}

/// The candidate moves on from `q1`, and from `z1`, which follows the section
/// and ends the test.
///
/// qti/test-processing#Outcome a CAT engine has set
/// qti/test-processing#Estimate that is no finite number
#[test]
fn an_outcome_awaits_an_external_score_unless_the_value_an_engine_reported_last_is_one() {
    let content = test("adaptive-section/two-stages");
    let theta = Identifier::from_static("THETA");
    let float = |value| VariableValue::Single(Single::Float(value));
    for (last, awaiting) in [
        (float(0.6), vec![]),
        (float(f64::INFINITY), vec![&theta]),
        (VariableValue::Null, vec![&theta]),
    ] {
        let mut session = TestSession::new(&content, at(0), 1);
        assert_eq!(session.awaiting_external_test_scores(&content), [&theta]);
        for (estimate, items) in [(float(0.4), vec!["q1"]), (last.clone(), vec![])] {
            session
                .stage(
                    &content,
                    at(2_000),
                    &Identifier::from_static("S1"),
                    &identifiers(&items),
                    StageOutcomes {
                        test: BTreeMap::from([(theta.clone(), estimate)]),
                        ..StageOutcomes::default()
                    },
                )
                .expect("the session awaits a stage");
            session
                .navigate(&content, at(2_000), Move::Next)
                .expect("the session presents an item");
        }
        assert_eq!(session.state(), TestState::Closed);
        assert_eq!(
            session.awaiting_external_test_scores(&content),
            awaiting,
            "{last:?}"
        );
    }
}

#[test]
fn a_stage_for_a_test_that_has_ended_is_refused_as_such() {
    let content = test("adaptive-section/two-stages");
    let section = Identifier::from_static("S1");
    let mut session = TestSession::new(&content, at(0), 1);
    session
        .terminate(&content, at(0))
        .expect("the delivery system ends the test");
    assert_eq!(
        session.no_stage(&content, at(0), &section),
        Err(TestInputError::Closed)
    );
}
