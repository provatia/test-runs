//! Test sessions: the inputs they take and reject, their outcomes, and what
//! they show of an item.

use std::collections::BTreeMap;
use std::time::Duration;

use provatia_qti::{
    AssessmentItem, AssessmentTest, Identifier, ItemControl, Single, VariableValue,
};
use provatia_qti_runtime::{
    ExternalScore, ItemInput, ItemInputError, ItemKey, ItemKeyError, ItemState, Move, Restored,
    TestContent, TestInputError, TestSession, TestSetup, TestState,
};

use crate::support::{
    at, by_reference, choice, constant, individual, individual_with, integer, item_ref, key,
    points, rule, section, test, test_part, test_with,
};

/// A test of the two items of `submission/individual` that `I1` and `I2` name,
/// and a third, `I3`, whose `SCORE` is 2 whatever the candidate does, with
/// the outcome processing `rules`.
fn scored_test(rules: &str) -> TestContent {
    scored_test_with(rules, str::to_owned)
}

/// The test of [`scored_test`] with the outcome processing `rules`, its
/// third item's text edited by `edit`.
fn scored_test_with(rules: &str, edit: impl Fn(&str) -> String) -> TestContent {
    let test = AssessmentTest::read(&format!(
        r#"<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="scored" title="Planets">
             <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
             <qti-outcome-declaration identifier="TOTAL" cardinality="single" base-type="float"/>
             <qti-test-part identifier="P1" navigation-mode="nonlinear" submission-mode="individual">
               <qti-assessment-section identifier="S1" title="Planets" visible="true">
                 <qti-assessment-item-ref identifier="I1" href="item-1.xml"/>
                 <qti-assessment-item-ref identifier="I2" href="item-2.xml"/>
                 <qti-assessment-item-ref identifier="I3" href="item-3.xml"/>
               </qti-assessment-section>
             </qti-test-part>
             <qti-outcome-processing>{rules}</qti-outcome-processing>
           </qti-assessment-test>"#
    ))
    .expect("the test reads");
    let fixture = individual();
    let [i1, i2, i3] = ["I1", "I2", "I3"].map(Identifier::from_static);
    let item = |reference: &Identifier| {
        fixture
            .item(reference)
            .expect("submission/individual has the reference")
            .item()
            .clone()
    };
    let two = AssessmentItem::read(&edit(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="two" title="Two" time-dependent="false">
             <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float">
               <qti-default-value><qti-value>2</qti-value></qti-default-value>
             </qti-outcome-declaration>
           </qti-assessment-item>"#,
    ))
    .expect("the item reads");
    let items = BTreeMap::from([(i1.clone(), item(&i1)), (i2.clone(), item(&i2)), (i3, two)]);
    TestContent::new(test, &BTreeMap::new(), items).expect("every reference has an item")
}

/// kernel/candidate-session#Different items in two tabs
#[test]
fn an_item_left_takes_responses_and_stays_suspended_its_time_standing_still() {
    let content = individual();
    let mut session = TestSession::new(&content, at(0), 7);
    session
        .begin(&content, at(0))
        .expect("the first item begins");
    let second = key("I2");
    let not_begun = Err(TestInputError::Item(ItemInputError::WrongState {
        input: ItemInput::Respond,
        state: ItemState::Initial,
    }));
    assert_eq!(
        session.respond(&content, at(500), &second, choice("A")),
        not_begun,
        "an item the candidate has not reached takes no response"
    );
    session
        .navigate(&content, at(1_000), Move::Next)
        .expect("the next item is available");

    let first = key("I1");
    session
        .respond(&content, at(4_000), &first, choice("A"))
        .expect("the first item, begun and left, takes a response");
    let left = session
        .item_session(&content, &first)
        .expect("the test has I1");
    assert_eq!(left.state(), ItemState::Suspended);
    assert_eq!(
        left.duration(),
        Duration::from_secs(1),
        "the time from its beginning to the move away"
    );
    let recorded = session
        .item_session(&content, &first)
        .and_then(|item| item.variable(&Identifier::from_static("RESPONSE")));
    assert_eq!(
        recorded,
        Some(VariableValue::Single(Single::Identifier(
            Identifier::from_static("A")
        )))
    );

    let before = session.clone();
    assert_eq!(
        session.respond(&content, at(5_000), &second, choice("A")),
        not_begun,
        "an item whose attempt has not begun takes no response"
    );
    assert_eq!(
        session, before,
        "the rejected input creates no session of the item"
    );
    assert_eq!(session.save(), before.save());
    let unknown = key("I9");
    assert_eq!(
        session.respond(&content, at(5_000), &unknown, choice("A")),
        Err(TestInputError::UnknownItem(unknown))
    );
}

#[test]
fn an_input_with_content_whose_item_is_not_the_sessions_is_rejected_and_changes_nothing() {
    let content = scored_test("");
    let renamed = scored_test_with("", |item| {
        item.replace(r#"identifier="two""#, r#"identifier="three""#)
    });
    let mut session = TestSession::new(&content, at(0), 7);
    for reference in ["I1", "I3"] {
        session
            .navigate(&content, at(0), Move::To(key(reference)))
            .expect("the test has the item");
        session.begin(&content, at(0)).expect("the item begins");
    }
    let before = session.clone();
    let other = Err(TestInputError::OtherContent);
    let third = key("I3");
    assert_eq!(session.submit(&renamed, at(1_000), &third), other);
    assert_eq!(
        session.respond(&renamed, at(1_000), &third, BTreeMap::new()),
        other
    );
    assert_eq!(session.end_test(&renamed, at(1_000)), other);
    assert_eq!(session, before);
}

#[test]
fn a_null_operand_makes_the_sum_null_and_processing_continues() {
    let content = scored_test(
        r#"<qti-set-outcome-value identifier="SCORE">
             <qti-sum>
               <qti-test-variables variable-identifier="SCORE"/>
               <qti-test-variables variable-identifier="BONUS"/>
             </qti-sum>
           </qti-set-outcome-value>
           <qti-set-outcome-value identifier="TOTAL">
             <qti-sum><qti-test-variables variable-identifier="SCORE"/></qti-sum>
           </qti-set-outcome-value>"#,
    );
    let mut session = TestSession::new(&content, at(0), 7);
    session.end_test(&content, at(0)).expect("the test ends");
    assert_eq!(
        session.outcome(&Identifier::from_static("SCORE")),
        Some(&VariableValue::Null),
        "no item has BONUS, so its operand is NULL"
    );
    assert_eq!(
        session.outcome(&Identifier::from_static("TOTAL")),
        Some(&VariableValue::Single(Single::Float(2.0))),
        "the rule after the NULL sum runs"
    );
}

#[test]
fn an_item_of_a_simultaneous_part_is_not_submitted_on_its_own() {
    let content = test("submission/simultaneous");
    let mut session = TestSession::new(&content, at(0), 7);
    session
        .begin(&content, at(0))
        .expect("the first item begins");
    session
        .respond(&content, at(1_000), &key("I1"), choice("B"))
        .expect("the response is recorded");
    let before = session.clone();
    let first = key("I1");
    let together = Err(TestInputError::Simultaneous);
    assert_eq!(session.submit(&content, at(2_000), &first), together);
    let hint = Identifier::from_static("HINT");
    assert_eq!(
        session.end_attempt(&content, at(2_000), &first, &hint),
        together
    );
    assert_eq!(session, before);
}

/// The test of `submission/individual` whose part declares the item session
/// control `control`.
fn controlled(control: &str) -> TestContent {
    individual_with(|test| {
        test.replace(
            r#"submission-mode="individual">"#,
            &format!(r#"submission-mode="individual">{control}"#),
        )
    })
}

#[test]
fn a_comment_is_restored_with_its_item_session() {
    let content = controlled(r#"<qti-item-session-control allow-comment="true"/>"#);
    let mut session = TestSession::new(&content, at(0), 7);
    session
        .comment(
            &content,
            at(0),
            &key("I1"),
            "The second choice looks misprinted.",
        )
        .expect("comments are allowed");
    let first = key("I1");
    let restored = TestSession::restore(&content, &session.save(), Restored::All)
        .expect("the session restores");
    assert_eq!(
        restored
            .item_session(&content, &first)
            .expect("the test has I1")
            .comment(),
        Some("The second choice looks misprinted.")
    );
}

/// An item never attempted is processed when its test ends, and may set
/// `completionStatus` then.
#[test]
fn an_item_never_attempted_restores_whatever_its_processing_set() {
    let content = scored_test_with("", |item| {
        item.replace(
            "</qti-assessment-item>",
            r#"<qti-response-processing>
                 <qti-set-outcome-value identifier="completionStatus"><qti-base-value base-type="identifier">completed</qti-base-value></qti-set-outcome-value>
               </qti-response-processing></qti-assessment-item>"#,
        )
    });
    let mut session = TestSession::new(&content, at(0), 7);
    session.begin(&content, at(0)).expect("the attempt begins");
    session
        .end_test(&content, at(1_000))
        .expect("the test ends");
    let third = key("I3");
    let version = content
        .item(&third.reference)
        .expect("the test has I3")
        .clone();
    session
        .reevaluate(&content, at(2_000), &third, &version)
        .expect("the item is closed");
    let content = content
        .with_item_version(&third.reference, version)
        .expect("the test has I3");
    assert_eq!(
        TestSession::restore(&content, &session.save(), Restored::All).expect("it restores"),
        session
    );
}

#[test]
fn a_comment_on_an_item_of_another_test_part_is_rejected() {
    let content = test_with("test-structure/two-test-parts", |test| {
        test.replace(
            r#"submission-mode="individual">"#,
            r#"submission-mode="individual"><qti-item-session-control allow-comment="true"/>"#,
        )
    });
    let mut session = TestSession::new(&content, at(0), 7);
    let keys: Vec<ItemKey> = session
        .presented_items(&content)
        .map(|(key, _)| key.clone())
        .collect();
    let (first, last) = (&keys[0], &keys[keys.len() - 1]);
    session
        .comment(&content, at(0), first, "A part is missing.")
        .expect("the item is of the current part");
    let before = session.clone();
    assert_eq!(
        session.comment(&content, at(0), last, "A part is missing."),
        Err(TestInputError::NotCurrent(last.clone()))
    );
    assert_eq!(session, before);
}

#[test]
fn an_item_key_reads_back_from_the_text_it_writes() {
    for text in ["I1", "I1[1]", "I1[2]", "q-7[4294967295]"] {
        let key: ItemKey = text.parse().expect("the text is a key");
        assert_eq!(key.to_string(), text);
    }
    for text in [
        "",
        "1st",
        "I1[0]",
        "I1[02]",
        "I1[+2]",
        "I1[2",
        "I1]",
        "I1[]",
        "I1[4294967296]",
    ] {
        assert_eq!(text.parse::<ItemKey>(), Err(ItemKeyError), "{text:?}");
    }
}

#[test]
fn an_item_with_no_item_session_control_has_the_defaults_of_the_information_model() {
    let content = individual();
    let mut session = TestSession::new(&content, at(0), 7);
    assert_eq!(
        session.item_control(&content, &key("I1")),
        Some(ItemControl {
            max_attempts: 1,
            show_feedback: false,
            allow_review: true,
            show_solution: false,
            allow_comment: false,
            allow_skipping: true,
            validate_responses: false,
        })
    );
    assert_eq!(
        session.comment(&content, at(0), &key("I1"), "Two answers look right."),
        Err(TestInputError::Comment(key("I1")))
    );
}

/// An input given to a session, by its name.
type NamedInput = (
    &'static str,
    fn(&mut TestSession, &TestContent) -> Result<(), TestInputError>,
);

/// Each input of the candidate to the first item of
/// [`individual`], and to the session.
const CANDIDATE_INPUTS: [NamedInput; 9] = [
    ("begin", |session, content| session.begin(content, at(0))),
    ("respond", |session, content| {
        session.respond(content, at(0), &key("I1"), choice("B"))
    }),
    ("submit", |session, content| {
        session.submit(content, at(0), &key("I1"))
    }),
    ("play", |session, content| {
        session.play(
            content,
            at(0),
            &key("I1"),
            &Identifier::from_static("RESPONSE"),
        )
    }),
    ("comment", |session, content| {
        session.comment(content, at(0), &key("I1"), "Two answers look right.")
    }),
    ("navigate", |session, content| {
        session.navigate(content, at(0), Move::Next)
    }),
    ("end_test_part", |session, content| {
        session.end_test_part(content, at(0))
    }),
    ("end_test", |session, content| {
        session.end_test(content, at(0))
    }),
    ("end_attempt", |session, content| {
        session.end_attempt(content, at(0), &key("I1"), &Identifier::from_static("HINT"))
    }),
];

#[test]
fn the_first_input_accepted_makes_the_session_interacting() {
    let comments = r#"<qti-item-session-control allow-comment="true"/>"#;
    for mode in ["linear", "nonlinear"] {
        let content = individual_with(|test| {
            test.replace(
                r#"submission-mode="individual">"#,
                &format!(r#"submission-mode="individual">{comments}"#),
            )
            .replace(
                r#"navigation-mode="nonlinear""#,
                &format!(r#"navigation-mode="{mode}""#),
            )
        });
        for (name, input) in CANDIDATE_INPUTS {
            let mut session = TestSession::new(&content, at(0), 7);
            assert_eq!(session.state(), TestState::Initial);
            // Neither an attempt not begun takes a response or an end, nor
            // does the item offer a hint.
            let rejected = ["respond", "submit", "play", "end_attempt"].contains(&name);
            assert_eq!(input(&mut session, &content).is_err(), rejected, "{name}");
            let state = match name {
                _ if rejected => TestState::Initial,
                "end_test" | "end_test_part" => TestState::Closed,
                _ => TestState::Interacting,
            };
            assert_eq!(session.state(), state, "{name} in a {mode} part");
        }
    }
}

/// qti/test-processing#Input while suspended
#[test]
fn a_session_suspended_or_ended_rejects_each_input_of_the_candidate() {
    let content = controlled(r#"<qti-item-session-control allow-comment="true"/>"#);
    let mut suspended = TestSession::new(&content, at(0), 7);
    suspended.begin(&content, at(0)).expect("I1 begins");
    suspended
        .suspend(&content, at(0))
        .expect("the session suspends");
    let mut ended = suspended.clone();
    ended.terminate(&content, at(0)).expect("the test ends");
    for (session, failure) in [
        (suspended, TestInputError::Suspended),
        (ended, TestInputError::Closed),
    ] {
        let moves = session.moves(&content, at(0));
        assert!(
            !moves.next && !moves.previous && !moves.end_test_part && !moves.end_test,
            "{moves:?}"
        );
        assert!(moves.items.is_empty() && !moves.next_submits, "{moves:?}");
        for (name, input) in CANDIDATE_INPUTS {
            let mut given = session.clone();
            assert_eq!(input(&mut given, &content), Err(failure.clone()), "{name}");
            assert_eq!(given, session, "{name}");
        }
    }
}

/// An input given to a session, with what the test holds.
type Input<'i> = &'i dyn Fn(&mut TestSession) -> Result<(), TestInputError>;

/// qti/test-processing#Input needing an item not restored
#[test]
fn an_input_that_reads_every_item_rejects_a_session_that_lacks_one() {
    // Feedback during the test reads the outcomes of each submission.
    let content = test("test-feedback/during");
    let mut session = TestSession::new(&content, at(0), 7);
    session
        .begin(&content, at(0))
        .expect("the first item begins");
    let keys: Vec<ItemKey> = session
        .presented_items(&content)
        .map(|(key, _)| key.clone())
        .collect();
    let mut saved = session.save();
    let last = keys.len() - 1;
    saved.items.remove(&last);
    let restored = TestSession::restore(&content, &saved, Restored::Held(&keys))
        .expect("the session restores without its last item");
    let lacking = Err(TestInputError::NotRestored(keys[last].clone()));
    let score = || VariableValue::Single(Single::Float(1.0));
    let version = content
        .item(&keys[0].reference)
        .expect("the test has the item")
        .clone();
    let hint = Identifier::from_static("HINT");
    let inputs: [(&str, Input<'_>); 8] = [
        ("submit", &|session| {
            session.submit(&content, at(0), &keys[0])
        }),
        ("end_attempt", &|session| {
            session.end_attempt(&content, at(0), &keys[0], &hint)
        }),
        ("end_test_part", &|session| {
            session.end_test_part(&content, at(0))
        }),
        ("end_test", &|session| session.end_test(&content, at(0))),
        ("navigate", &|session| {
            session.navigate(&content, at(0), Move::To(keys[last].clone()))
        }),
        ("terminate", &|session| session.terminate(&content, at(0))),
        ("score_externally", &|session| {
            let score = ExternalScore {
                key: Some(keys[0].clone()),
                outcome: Identifier::from_static("SCORE"),
                value: score(),
            };
            session.score_externally(&content, at(0), [score])
        }),
        ("reevaluate", &|session| {
            session.reevaluate(&content, at(0), &keys[0], &version)
        }),
    ];
    for (name, input) in inputs {
        let mut given = restored.clone();
        assert_eq!(input(&mut given), lacking, "{name}");
        assert_eq!(given, restored, "{name}");
    }
}

#[test]
fn a_session_terminated_while_suspended_scores_the_response_held_and_counts_no_more_time() {
    let content = individual();
    let mut session = TestSession::new(&content, at(0), 7);
    session.begin(&content, at(0)).expect("I1 begins");
    session
        .respond(&content, at(1_000), &key("I1"), choice("B"))
        .expect("I1 takes a response");
    session
        .suspend(&content, at(2_000))
        .expect("the session suspends");
    session
        .terminate(&content, at(60_000))
        .expect("the delivery system ends the test");
    let item = session
        .item_session(&content, &key("I1"))
        .expect("the test has I1");
    assert_eq!(item.duration(), Duration::from_secs(2));
    assert_eq!(
        session.outcome(&Identifier::from_static("SCORE")),
        Some(&VariableValue::Single(Single::Float(1.0)))
    );
    assert_eq!(
        session.save_test()["state"]["testDurationMilliseconds"],
        2_000
    );
}

#[test]
fn a_session_with_no_item_left_to_present_has_ended_when_it_is_created() {
    let content = test_with("branch-rule/later-item", |test| {
        test.replacen(
            "<qti-assessment-section ",
            &format!(
                "<qti-pre-condition>{}</qti-pre-condition><qti-assessment-section ",
                constant("boolean", "false")
            ),
            1,
        )
    });
    let session = TestSession::new(&content, at(0), 7);
    assert_eq!(session.state(), TestState::Closed);
    let first = session
        .item_session(&content, &key("I1"))
        .expect("the test has I1");
    assert_eq!(first.state(), ItemState::Closed);
    assert_eq!(
        session.outcome(&Identifier::from_static("TOTAL")),
        Some(&VariableValue::Single(Single::Float(0.0))),
        "outcome processing has run"
    );
}

/// qti/test-processing#Section document in the place of its reference
/// qti/test-processing#Section document left by its own rule
#[test]
fn a_session_of_a_section_document_is_that_of_the_section_in_the_place_of_its_reference() {
    let exit = rule(
        "qti-branch-rule",
        r#"target="EXIT_SECTION""#,
        &constant("boolean", "true"),
    );
    let limits = r#"<qti-time-limits max-time="60"/>"#;
    let left = section("S2", &(exit + limits + &item_ref("I1", ""))) + &item_ref("I2", "");
    let left = points(&[test_part(
        "P1",
        ["linear", "individual"],
        &(section("S1", &left) + &section("S3", &item_ref("I3", ""))),
    )]);
    let s2 = Identifier::from_static("S2");
    for inline in [test("ordering/invisible-section-mixed"), left] {
        for reference in ["S2", "R"].map(Identifier::from_static) {
            let included = by_reference(&inline, &s2, &reference, |test| test);
            for seed in 0..50 {
                let mut sessions =
                    [&inline, &included].map(|content| TestSession::new(content, at(0), seed));
                let mut is_moving = true;
                while is_moving {
                    let [in_place, by_reference] = &sessions;
                    assert_eq!(by_reference.save(), in_place.save(), "{reference}");
                    assert_eq!(
                        by_reference.timed_units(&included, at(0)),
                        in_place.timed_units(&inline, at(0)),
                        "{reference}"
                    );
                    for (session, content) in sessions.iter_mut().zip([&inline, &included]) {
                        is_moving = session.navigate(content, at(0), Move::Next).is_ok();
                    }
                }
            }
        }
    }
}

/// qti/test-processing#Section named by its reference
#[test]
fn the_reference_of_a_section_document_names_the_section_it_includes() {
    let held = [
        r#"<qti-time-limits max-time="60"/>"#,
        &item_ref("I1", ""),
        &item_ref("I2", ""),
    ];
    let sections = section("S2", &held.concat()) + &section("S3", &item_ref("I3", ""));
    let inline = points(&[test_part("P1", ["linear", "individual"], &sections)]);
    let [s2, reference] = ["S2", "R"].map(Identifier::from_static);
    let content = by_reference(&inline, &s2, &reference, |test| {
        test.replace(
            r#"<qti-test-variables variable-identifier="EARNED"/>"#,
            r#"<qti-number-presented section-identifier="R"/>"#,
        )
        .replace(
            "<qti-test-part ",
            r#"<qti-outcome-declaration identifier="SPENT" cardinality="single" base-type="duration"/><qti-test-part "#,
        )
        .replace(
            "<qti-outcome-processing>",
            r#"<qti-outcome-processing><qti-set-outcome-value identifier="SPENT"><qti-variable identifier="R.duration"/></qti-set-outcome-value>"#,
        )
    });
    let minute = Duration::from_mins(1);
    let mut session = TestSession::with_setup(
        &content,
        at(0),
        TestSetup {
            unit_additional_time: BTreeMap::from([(reference.clone(), minute)]),
            ..TestSetup::new(5)
        },
    )
    .expect("the setup gives no context");
    session
        .grant_time(&content, at(0), &reference, minute)
        .expect("S2 has a maximum time");
    for unit in [&s2, &reference] {
        assert_eq!(session.maximum_time(&content, unit), Some(3 * minute));
    }
    session.begin(&content, at(0)).expect("I1 begins");
    session.end_test(&content, at(5_000)).expect("it ends");
    let outcome = |name| session.outcome(&Identifier::from_static(name)).cloned();
    assert_eq!(outcome("TOTAL"), Some(integer(1)), "I1 alone was presented");
    let spent = VariableValue::Single(Single::Duration(5.0));
    assert_eq!(outcome("SPENT"), Some(spent));
}
