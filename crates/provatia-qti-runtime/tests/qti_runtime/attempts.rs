//! The attempts at an item: how each begins and ends, the time it takes, and
//! the scores supplied once the session is closed.

use std::collections::BTreeMap;

use provatia_qti::{
    AssessmentItem, AssessmentTest, BaseType, Cardinality, ExternalScored, Identifier, Single,
    VariableValue,
};
use provatia_qti_runtime::{
    BrokenConstraint, Feedback, InvalidResponse, ItemContent, ItemInput, ItemInputError,
    ItemSession, ItemSetup, ItemState, Move, RefusedResponse, RestoreError, TestContent,
    TestInputError, TestSession, Violation,
};

use crate::support::{
    self, at, choice, identifier, integer, item_ref, key, section, setup, test_part, variable,
};

/// The identifiers of the modal feedback `session` makes visible.
fn modal_feedback(session: &ItemSession, item: &ItemContent) -> Vec<Identifier> {
    session
        .presented(item, Feedback::Shown)
        .modal_feedbacks
        .into_iter()
        .map(|modal| modal.identifier)
        .collect()
}

/// A session of `item` that allows `max_attempts` attempts.
pub(crate) fn allowing(item: &ItemContent, max_attempts: u32) -> ItemSession {
    ItemSession::with_setup(
        item,
        ItemSetup {
            max_attempts,
            ..setup()
        },
    )
    .expect("the setup is the item's")
}

/// An item whose response processing adds 1 to `TRIES` and draws `DRAWN`.
fn counting() -> ItemContent {
    support::item_from(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="counting" title="Counting" time-dependent="false">
             <qti-outcome-declaration identifier="TRIES" cardinality="single" base-type="integer"/>
             <qti-outcome-declaration identifier="DRAWN" cardinality="single" base-type="integer"/>
             <qti-response-processing>
               <qti-set-outcome-value identifier="TRIES"><qti-sum><qti-variable identifier="TRIES"/><qti-base-value base-type="integer">1</qti-base-value></qti-sum></qti-set-outcome-value>
               <qti-set-outcome-value identifier="DRAWN"><qti-random-integer max="1000000"/></qti-set-outcome-value>
             </qti-response-processing>
           </qti-assessment-item>"#,
    )
}

/// qti/item-processing#Input with another item
#[test]
fn an_input_with_the_content_of_another_item_is_rejected_and_changes_nothing() {
    let item = support::item("choice/single-selection");
    let renamed = support::item_with("choice/single-selection", |item| {
        item.replace(
            r#"identifier="choice-single-selection""#,
            r#"identifier="choice-renamed""#,
        )
    });
    let hinted = support::item_with("choice/single-selection", |item| {
        item.replace(
            "<qti-item-body>",
            r#"<qti-outcome-declaration identifier="HINT" cardinality="single" base-type="boolean"/><qti-item-body>"#,
        )
    });
    let mut session = ItemSession::new(&item, 1);
    let any = Identifier::from_static("RESPONSE");
    let assert_rejected = |session: &ItemSession| {
        for content in [&renamed, &hinted] {
            let mut given = session.clone();
            let results = [
                given.begin(content, at(5_000)),
                given.respond(content, choice("ChoiceA")),
                given.play(content, &any),
                given.submit(content, at(5_000)),
                given.end_attempt(content, at(5_000), &any),
                given.suspend(content, at(5_000)),
                given.resume(content, at(5_000)),
                given.score_externally(content, &any, integer(1)),
                given.reevaluate(content, &item, &item),
            ];
            for (input, result) in results.into_iter().enumerate() {
                assert_eq!(result, Err(ItemInputError::OtherContent), "input {input}");
            }
            assert_eq!(given, *session);
        }
    };
    assert_rejected(&session);
    session.begin(&item, at(5_000)).expect("the attempt begins");
    assert_rejected(&session);
    session
        .suspend(&item, at(6_000))
        .expect("the attempt is suspended");
    assert_rejected(&session);
    session
        .resume(&item, at(7_000))
        .expect("the attempt resumes");
    session.submit(&item, at(8_000)).expect("the attempt ends");
    assert_rejected(&session);
}

/// qti/item-processing#Hint after a wrong answer
/// qti/item-processing#Completion set by response processing
#[test]
fn an_adaptive_item_stays_open_with_its_outcomes_until_response_processing_completes_it() {
    let item = support::item("adaptive/hint-then-completion");
    let mut session = ItemSession::new(&item, 1);
    session.begin(&item, at(0)).expect("the attempt begins");
    session
        .respond(&item, choice("Venus"))
        .expect("the response is recorded");
    session.submit(&item, at(2_000)).expect("the attempt ends");
    assert_eq!(session.state(), ItemState::Interacting);
    assert!(!session.awaits_submission());
    assert_eq!(variable(&session, "WRONG"), Some(integer(1)));
    assert_eq!(
        modal_feedback(&session, &item),
        [Identifier::from_static("hint")]
    );
    assert_eq!(
        ItemSession::restore(&item, &session.save()).expect("a session between attempts restores"),
        session
    );

    session
        .respond(&item, choice("Mars"))
        .expect("the response begins the next attempt");
    assert_eq!(session.num_attempts(), 2);
    assert_eq!(modal_feedback(&session, &item), Vec::<Identifier>::new());
    session.submit(&item, at(4_000)).expect("the attempt ends");
    assert_eq!(session.state(), ItemState::Closed);
    assert_eq!(
        variable(&session, "SCORE"),
        Some(VariableValue::Single(Single::Float(0.5))),
        "the outcome WRONG carried into the second attempt"
    );
    assert_eq!(
        variable(&session, "completionStatus"),
        Some(identifier("completed"))
    );
    assert_eq!(
        session.duration(),
        std::time::Duration::from_secs(4),
        "the clock runs between attempts"
    );
}

/// qti/item-processing#Next attempt without a beginning
#[test]
fn a_play_and_the_end_of_an_attempt_begin_the_next_attempt() {
    let item = support::item_with("media/plays", |text| {
        text.replace(r#"adaptive="false""#, r#"adaptive="true""#)
    });
    let mut session = ItemSession::new(&item, 1);
    session.begin(&item, at(0)).expect("the attempt begins");
    session.submit(&item, at(1_000)).expect("the attempt ends");
    session
        .play(&item, &Identifier::from_static("LISTENING"))
        .expect("the media plays");
    assert_eq!(session.num_attempts(), 2);
    assert!(session.awaits_submission());
    session.submit(&item, at(3_000)).expect("the attempt ends");
    session
        .submit(&item, at(4_000))
        .expect("a third attempt begins and ends");
    assert_eq!(session.num_attempts(), 3);
}

/// qti/item-processing#Hint without using an attempt
#[test]
fn an_attempt_ended_through_an_end_attempt_interaction_that_does_not_count_it_is_not_counted() {
    let item = support::item("end-attempt/hint-in-a-test");
    let hint = Identifier::from_static("HINT");
    let response = Identifier::from_static("RESPONSE");
    let mut session = ItemSession::new(&item, 1);
    session.begin(&item, at(0)).expect("the attempt begins");
    let before = session.clone();
    assert_eq!(
        session.end_attempt(&item, at(1_000), &response),
        Err(ItemInputError::NoEndAttempt(response.clone()))
    );
    assert_eq!(
        session.respond(
            &item,
            BTreeMap::from([(hint.clone(), VariableValue::Single(Single::Boolean(true)))])
        ),
        Err(ItemInputError::Responses(vec![RefusedResponse {
            variable: hint.clone(),
            invalid: InvalidResponse::EndAttempt,
        }]))
    );
    assert_eq!(session, before);
    session
        .end_attempt(&item, at(2_000), &hint)
        .expect("the attempt ends through the hint");
    assert_eq!(
        variable(&session, "HINT"),
        Some(VariableValue::Single(Single::Boolean(true)))
    );
    assert_eq!(variable(&session, "ADVICE"), Some(identifier("Rust")));
    session
        .begin(&item, at(3_000))
        .expect("the next attempt begins");
    assert_eq!(session.num_attempts(), 1);

    session.submit(&item, at(5_000)).expect("the attempt ends");
    assert_eq!(
        variable(&session, "HINT"),
        Some(VariableValue::Single(Single::Boolean(false))),
        "the default submission sets the end-attempt variable to false"
    );
    assert_eq!(session.state(), ItemState::Closed);
}

/// A linear test of the item of `end-attempt/hint-in-a-test` twice, asking for
/// a choice, with the item session control `control`. Its hint does not count,
/// and the test's `SEEN` is what it reads of the first.
fn hinted(control: &str) -> TestContent {
    let item = support::item_with("end-attempt/hint-in-a-test", |item| {
        item.replace(r#"base-type="string""#, r#"base-type="identifier""#)
            .replace(
                r#"<p>The red planet is <qti-text-entry-interaction response-identifier="RESPONSE" pattern-mask="[A-Z][a-z]+"/>.</p>"#,
                r#"<qti-choice-interaction response-identifier="RESPONSE" min-choices="1">
                     <qti-simple-choice identifier="Venus">Venus</qti-simple-choice>
                     <qti-simple-choice identifier="Mars">Mars</qti-simple-choice>
                   </qti-choice-interaction>"#,
            )
    });
    let items = ["I1", "I2"]
        .map(|reference| item_ref(reference, ""))
        .concat();
    let part = test_part(
        "P1",
        ["linear", "individual"],
        &format!(
            "<qti-item-session-control {control}/>{}",
            section("S1", &items)
        ),
    );
    let test = AssessmentTest::read(&format!(
        r#"<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="hinted" title="Hinted">
             <qti-outcome-declaration identifier="SEEN" cardinality="single" base-type="identifier"/>{part}
             <qti-outcome-processing><qti-set-outcome-value identifier="SEEN">
               <qti-variable identifier="I1.RESPONSE"/>
             </qti-set-outcome-value></qti-outcome-processing>
           </qti-assessment-test>"#
    ))
    .expect("the test reads");
    let items = ["I1", "I2"]
        .map(|reference| (Identifier::from_static(reference), item.item().clone()))
        .into();
    TestContent::new(test, &BTreeMap::new(), items).expect("the runtime runs the test")
}

/// qti/test-processing#Skipping not allowed
/// qti/test-processing#Moving on with a response that breaks a validated constraint
///
/// The test of interpretation INT-083 of the conformance suite.
#[test]
fn a_hint_that_does_not_count_opens_no_way_past_an_item_that_asks_for_an_answer() {
    let hint = Identifier::from_static("HINT");
    for control in [r#"allow-skipping="false""#, r#"validate-responses="true""#] {
        let content = hinted(control);
        let mut session = TestSession::new(&content, at(0), 1);
        session.begin(&content, at(0)).expect("I1 begins");
        session
            .end_attempt(&content, at(1_000), &key("I1"), &hint)
            .expect("the hint is given");
        let before = session.clone();
        let rejected = session.navigate(&content, at(2_000), Move::Next);
        assert!(
            matches!(
                rejected,
                Err(TestInputError::Skipped(_) | TestInputError::Item(_))
            ),
            "{control}: {rejected:?}"
        );
        assert_eq!(session, before);
    }
}

/// qti/item-processing#Answer kept after a hint
/// qti/test-processing#Answer changed after it was submitted
///
/// The test of interpretations INT-028 and INT-095 of the conformance suite.
#[test]
fn an_answer_kept_after_a_hint_is_submitted_only_when_the_item_is_left() {
    let content = hinted(r#"max-attempts="0""#);
    let first = key("I1");
    let hint = Identifier::from_static("HINT");
    let seen = |session: &TestSession| {
        let seen = Identifier::from_static("SEEN");
        session.outcome(&seen).cloned()
    };
    let mut asked = TestSession::new(&content, at(0), 1);
    asked.begin(&content, at(0)).expect("I1 begins");
    asked
        .respond(&content, at(1_000), &first, choice("Venus"))
        .expect("the first answer is taken");
    asked
        .end_attempt(&content, at(2_000), &first, &hint)
        .expect("the hint is given");
    assert_eq!(seen(&asked), Some(VariableValue::Null), "nothing submitted");
    asked
        .submit(&content, at(3_000), &first)
        .expect("the first answer is submitted");
    asked
        .respond(&content, at(4_000), &first, choice("Mars"))
        .expect("a further attempt changes the answer");
    for at in [at(5_000), at(6_000)] {
        asked
            .end_attempt(&content, at, &first, &hint)
            .expect("the hint is given again");
        assert_eq!(seen(&asked), Some(identifier("Venus")));
    }
    let mut left = asked.clone();
    left.navigate(&content, at(7_000), Move::Next)
        .expect("the move submits I1");
    let mut ended = asked;
    ended
        .end_test(&content, at(7_000))
        .expect("the end of the test closes I1");
    for session in [left, ended] {
        assert_eq!(seen(&session), Some(identifier("Mars")));
        let item = session
            .item_session(&content, &first)
            .expect("the test has I1");
        assert_eq!(item.state(), ItemState::Closed);
        assert_eq!(item.num_attempts(), 2);
        assert_eq!(
            [variable(&item, "HINT"), variable(&item, "SCORE")],
            [
                Some(VariableValue::Single(Single::Boolean(false))),
                Some(VariableValue::Single(Single::Float(1.0)))
            ]
        );
    }
}

/// `item`, the text of the fixture `end-attempt/response-variables`, no longer
/// adaptive, and its `HINT` not counting the attempt it ends.
fn hint_not_counted(item: &str) -> String {
    item.replace(r#"adaptive="true""#, r#"adaptive="false""#)
        .replace(r#"title="Hint""#, r#"title="Hint" count-attempt="false""#)
}

/// The test of interpretation INT-046 of the conformance suite.
#[test]
fn an_item_that_is_not_adaptive_allows_a_further_attempt_only_after_one_not_counted() {
    let uncounted = support::item_with("end-attempt/response-variables", |text| {
        hint_not_counted(&text)
    });
    let hint = Identifier::from_static("HINT");
    let unsure = Identifier::from_static("UNSURE");
    let mut session = ItemSession::new(&uncounted, 1);
    session
        .begin(&uncounted, at(0))
        .expect("the attempt begins");
    session
        .end_attempt(&uncounted, at(1_000), &hint)
        .expect("the attempt ends through Hint");
    assert_eq!(session.state(), ItemState::Interacting);
    session
        .end_attempt(&uncounted, at(2_000), &unsure)
        .expect("the attempt ends through Submit as unsure");
    assert_eq!(session.state(), ItemState::Closed);
    assert_eq!(session.num_attempts(), 1);
}

#[test]
fn each_attempt_at_an_item_that_is_not_adaptive_starts_from_the_default_outcomes() {
    let item = counting();
    for (max_attempts, attempts) in [(1, 1), (2, 2), (0, 5)] {
        let mut session = allowing(&item, max_attempts);
        session.begin(&item, at(0)).expect("the attempt begins");
        let mut drawn = Vec::new();
        for attempt in 1..=attempts {
            session
                .submit(&item, at(attempt * 1_000))
                .expect("the attempt ends");
            assert_eq!(variable(&session, "TRIES"), Some(integer(1)));
            drawn.push(variable(&session, "DRAWN"));
            assert_eq!(
                ItemSession::restore(&item, &session.save()).expect("the session restores"),
                session
            );
        }
        drawn.dedup();
        assert_eq!(
            drawn.len(),
            usize::try_from(attempts).expect("few"),
            "each draws on"
        );
        assert_eq!(session.num_attempts(), attempts);
        assert_eq!(
            session.state() == ItemState::Closed,
            max_attempts > 0,
            "{max_attempts}"
        );
    }
}

#[test]
fn the_submissions_left_go_down_with_each_that_counts_and_end_with_the_session() {
    let item = support::item_with("end-attempt/response-variables", |text| {
        hint_not_counted(&text)
    });
    let mut session = allowing(&item, 2);
    let mut left = vec![session.submissions_left(&item)];
    session.begin(&item, at(0)).expect("the attempt begins");
    left.push(session.submissions_left(&item));
    session
        .end_attempt(&item, at(1_000), &Identifier::from_static("HINT"))
        .expect("the hint is asked for");
    left.push(session.submissions_left(&item));
    session.submit(&item, at(2_000)).expect("the first ends");
    left.push(session.submissions_left(&item));
    session.begin(&item, at(3_000)).expect("the second begins");
    left.push(session.submissions_left(&item));
    session.submit(&item, at(4_000)).expect("the second ends");
    left.push(session.submissions_left(&item));
    assert_eq!(left, [2, 2, 2, 1, 1, 0].map(Some));

    assert_eq!(allowing(&item, 0).submissions_left(&item), None);
    let adaptive = support::item("end-attempt/response-variables");
    assert_eq!(allowing(&adaptive, 2).submissions_left(&adaptive), None);
}

/// The test of interpretation INT-028 of the conformance suite.
#[test]
fn validate_responses_checks_an_attempt_end_that_counts_and_not_one_that_does_not() {
    let item = support::item_with("end-attempt/response-variables", |text| {
        hint_not_counted(&text).replace(
            r#"<p>The red planet is <qti-text-entry-interaction response-identifier="RESPONSE"/>.</p>"#,
            r#"<qti-extended-text-interaction response-identifier="RESPONSE" min-strings="1"/>"#,
        )
    });
    let mut session = ItemSession::with_setup(
        &item,
        ItemSetup {
            validate_responses: true,
            ..setup()
        },
    )
    .expect("the setup is the item's");
    session.begin(&item, at(0)).expect("the attempt begins");
    session
        .end_attempt(&item, at(1_000), &Identifier::from_static("HINT"))
        .expect("an attempt not counted is no submission to validate");
    let before = session.clone();
    let violation = Err(ItemInputError::Constraints(vec![BrokenConstraint {
        variable: Identifier::from_static("RESPONSE"),
        violation: Violation::TooFewStrings(1),
    }]));
    assert_eq!(
        session.end_attempt(&item, at(2_000), &Identifier::from_static("UNSURE")),
        violation
    );
    assert_eq!(session.submit(&item, at(3_000)), violation);
    assert_eq!(session, before);
    assert!(session.requires_response(&item));
    assert!(!ItemSession::new(&item, 3).requires_response(&item));
}

/// The test of interpretation INT-083 of the conformance suite.
#[test]
fn an_end_attempt_interaction_left_unchosen_is_no_response() {
    let item = support::item("end-attempt/response-variables");
    let mut session = ItemSession::new(&item, 3);
    session.begin(&item, at(0)).expect("the attempt begins");
    session.submit(&item, at(1_000)).expect("the attempt ends");
    assert_eq!(
        session.variable(&Identifier::from_static("HINT")),
        Some(VariableValue::Single(Single::Boolean(false)))
    );
    assert!(!session.responded(&item), "no text and no button");
}

/// The test of interpretation INT-100 of the conformance suite.
#[test]
fn a_play_answers_an_item_only_where_it_asks_nothing_else() {
    let listened = support::item("media/plays");
    let asked = support::item_with("media/plays", |text| {
        text.replace(
            "  <qti-item-body>",
            r#"  <qti-response-declaration identifier="CHOICE" cardinality="single" base-type="identifier"/>
  <qti-item-body>
    <qti-choice-interaction response-identifier="CHOICE" max-choices="1">
      <qti-simple-choice identifier="A">A</qti-simple-choice>
      <qti-simple-choice identifier="B">B</qti-simple-choice>
    </qti-choice-interaction>"#,
        )
    });
    let listening = Identifier::from_static("LISTENING");
    let mut answers = Vec::new();
    for item in [&listened, &asked] {
        let mut session = ItemSession::new(item, 3);
        session.begin(item, at(0)).expect("the attempt begins");
        session.play(item, &listening).expect("the play is counted");
        answers.push((session.responded(item), session.answered(item)));
    }
    assert_eq!(answers, [(true, true), (true, false)]);
    let mut session = ItemSession::new(&asked, 3);
    session.begin(&asked, at(0)).expect("the attempt begins");
    session
        .play(&asked, &listening)
        .expect("the play is counted");
    session
        .respond(
            &asked,
            BTreeMap::from([(Identifier::from_static("CHOICE"), identifier("A"))]),
        )
        .expect("the choice is recorded");
    assert!(session.answered(&asked));
}

/// The test of interpretation INT-100 of the conformance suite.
/// kernel/candidate-session#Hint asked for
#[test]
fn a_hint_asked_for_answers_an_item_only_where_it_asks_nothing_else() {
    let asked = support::item("end-attempt/response-variables");
    let alone = support::item_with("end-attempt/response-variables", |text| {
        text.replace(
            r#"<qti-text-entry-interaction response-identifier="RESPONSE"/>"#,
            "Mars",
        )
    });
    let answers = [&asked, &alone].map(|item| {
        let mut session = allowing(item, 2);
        session.begin(item, at(0)).expect("the attempt begins");
        session
            .end_attempt(item, at(1_000), &Identifier::from_static("HINT"))
            .expect("the hint is asked for");
        (session.responded(item), session.answered(item))
    });
    assert_eq!(answers, [(true, false), (true, true)]);
}

/// The test of interpretation INT-124 of the conformance suite.
/// kernel/candidate-session#More values than questions
/// kernel/candidate-session#Recording played
#[test]
fn as_many_questions_are_answered_as_values_are_given_and_no_more_than_the_item_states() {
    let notes = |stated: &str| {
        support::item_from(&format!(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
                identifier="notes" title="Notes" time-dependent="false" {stated}>
              <qti-response-declaration identifier="PLAYS" cardinality="single" base-type="integer"/>
              <qti-response-declaration identifier="GAP" cardinality="single" base-type="integer"/>
              <qti-response-declaration identifier="TYPED" cardinality="single" base-type="string"/>
              <qti-response-declaration identifier="HELD" cardinality="single" base-type="string">
                <qti-default-value><qti-value>Mars</qti-value></qti-default-value>
              </qti-response-declaration>
              <qti-response-declaration identifier="TWO" cardinality="multiple" base-type="identifier"/>
              <qti-item-body>
                <qti-media-interaction response-identifier="PLAYS" autostart="false">
                  <audio src="notes.mp3"/>
                </qti-media-interaction>
                <p><qti-text-entry-interaction response-identifier="GAP" string-identifier="TYPED"/>
                  <qti-text-entry-interaction response-identifier="HELD"/></p>
                <qti-choice-interaction response-identifier="TWO" max-choices="0">
                  <qti-simple-choice identifier="A">A</qti-simple-choice>
                  <qti-simple-choice identifier="B">B</qti-simple-choice>
                  <qti-simple-choice identifier="C">C</qti-simple-choice>
                </qti-choice-interaction>
              </qti-item-body>
            </qti-assessment-item>"#
        ))
    };
    let four = notes(r#"data-questions="4""#);
    let mut session = ItemSession::new(&four, 1);
    session.begin(&four, at(0)).expect("the attempt begins");
    session
        .play(&four, &Identifier::from_static("PLAYS"))
        .expect("the play is counted");
    let mut answered = vec![session.questions_answered(&four)];
    let chosen = |choices: &[&'static str]| {
        let chosen = choices
            .iter()
            .map(|choice| Single::Identifier(Identifier::from_static(choice)));
        BTreeMap::from([(
            Identifier::from_static("TWO"),
            VariableValue::Multiple(chosen.collect()),
        )])
    };
    let typed = BTreeMap::from([
        (Identifier::from_static("GAP"), integer(17)),
        (
            Identifier::from_static("TYPED"),
            VariableValue::Single(Single::String("17".to_owned())),
        ),
    ]);
    for responses in [typed, chosen(&["A"]), chosen(&["A", "B", "C"])] {
        session
            .respond(&four, responses)
            .expect("the responses are recorded");
        answered.push(session.questions_answered(&four));
    }
    assert_eq!(answered, [0, 2, 3, 4]);
    for (stated, questions) in [
        ("", 1),
        (r#"data-questions="999""#, 999),
        (r#"data-questions="1000""#, 1),
        (r#"data-questions="0""#, 0),
        (r#"data-questions="+4""#, 1),
        (r#"data-questions="four""#, 1),
    ] {
        assert_eq!(notes(stated).item().questions(), questions, "{stated}");
    }
}

/// "The default value of the response variable is always ignored" (QTI 3.0.1
/// information model, section 5.45).
#[test]
fn the_default_of_an_end_attempt_interactions_variable_is_ignored() {
    let item = support::item("end-attempt/response-variables");
    let mut session = ItemSession::new(&item, 1);
    session.begin(&item, at(0)).expect("the attempt begins");
    assert_eq!(variable(&session, "HINT"), Some(VariableValue::Null));
    session
        .end_attempt(&item, at(1_000), &Identifier::from_static("HINT"))
        .expect("the attempt ends through the interaction");
    assert!(session.responded(&item), "the candidate chose to skip");
}

/// qti/item-processing#Suspended interval in an item session
#[test]
fn a_suspended_session_takes_no_response_and_its_clock_stands_still() {
    let item = support::item("item-session/lifecycle");
    let mut session = ItemSession::new(&item, 1);
    session.begin(&item, at(0)).expect("the attempt begins");
    session
        .suspend(&item, at(40_000))
        .expect("the attempt is suspended");
    let suspended = session.clone();
    for (rejected, input) in [
        (
            session.respond(&item, choice("ChoiceB")),
            ItemInput::Respond,
        ),
        (session.submit(&item, at(60_000)), ItemInput::Submit),
        (session.suspend(&item, at(70_000)), ItemInput::Suspend),
    ] {
        assert_eq!(
            rejected,
            Err(ItemInputError::WrongState {
                input,
                state: ItemState::Suspended,
            })
        );
    }
    assert_eq!(session, suspended);
    session
        .resume(&item, at(100_000))
        .expect("the attempt resumes");
    for (rejected, input) in [
        (session.begin(&item, at(100_000)), ItemInput::Begin),
        (session.resume(&item, at(100_000)), ItemInput::Resume),
    ] {
        assert_eq!(
            rejected,
            Err(ItemInputError::WrongState {
                input,
                state: ItemState::Interacting,
            })
        );
    }
    session
        .submit(&item, at(120_000))
        .expect("the attempt ends");
    assert_eq!(
        variable(&session, "duration"),
        Some(VariableValue::Single(Single::Duration(60.0)))
    );
}

/// qti/item-processing#Essay awaiting a human score
/// qti/item-processing#External score supplied
#[test]
fn response_processing_leaves_externally_scored_outcomes_to_their_scorers() {
    // Response processing would set both outcomes to 3; it sets only BONUS.
    let item = ItemContent::new(
        AssessmentItem::read(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="essay" title="Mars" time-dependent="false">
                 <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>
                 <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float" external-scored="human"/>
                 <qti-outcome-declaration identifier="RATING" cardinality="single" base-type="integer" external-scored="externalMachine"/>
                 <qti-outcome-declaration identifier="BONUS" cardinality="single" base-type="float"/>
                 <qti-item-body><qti-extended-text-interaction response-identifier="RESPONSE"/></qti-item-body>
                 <qti-response-processing>
                   <qti-set-outcome-value identifier="SCORE"><qti-base-value base-type="float">3</qti-base-value></qti-set-outcome-value>
                   <qti-set-outcome-value identifier="BONUS"><qti-base-value base-type="float">3</qti-base-value></qti-set-outcome-value>
                 </qti-response-processing>
               </qti-assessment-item>"#,
        )
        .expect("the item reads"),
    ).expect("the runtime runs the item");
    let (score, rating) = (
        Identifier::from_static("SCORE"),
        Identifier::from_static("RATING"),
    );
    let four = VariableValue::Single(Single::Float(4.0));
    let mut session = ItemSession::new(&item, 1);
    session.begin(&item, at(0)).expect("the attempt begins");
    assert_eq!(session.awaiting_external_scores(&item), []);
    assert_eq!(
        session.score_externally(&item, &score, four.clone()),
        Err(ItemInputError::WrongState {
            input: ItemInput::ExternalScore,
            state: ItemState::Interacting,
        })
    );
    session.submit(&item, at(5_000)).expect("the attempt ends");
    assert_eq!(
        variable(&session, "SCORE"),
        Some(VariableValue::Single(Single::Float(0.0)))
    );
    assert_eq!(
        variable(&session, "BONUS"),
        Some(VariableValue::Single(Single::Float(3.0)))
    );
    assert_eq!(
        session.awaiting_external_scores(&item),
        [
            (&score, ExternalScored::Human),
            (&rating, ExternalScored::ExternalMachine)
        ]
    );
    let closed = session.clone();
    let bonus = Identifier::from_static("BONUS");
    for (outcome, value, failure) in [
        (
            &bonus,
            four.clone(),
            ItemInputError::NotExternallyScored(bonus.clone()),
        ),
        (
            &score,
            integer(4),
            ItemInputError::WrongType {
                variable: score.clone(),
                cardinality: Cardinality::Single,
                base_type: Some(BaseType::Float),
            },
        ),
        (
            &score,
            VariableValue::Null,
            ItemInputError::NullExternalScore(score.clone()),
        ),
    ] {
        assert_eq!(
            session.score_externally(&item, outcome, value),
            Err(failure),
            "{outcome}"
        );
    }
    assert_eq!(session, closed);
    session
        .score_externally(&item, &score, four.clone())
        .expect("a human score is supplied");
    assert_eq!(variable(&session, "SCORE"), Some(four));
    assert_eq!(
        session.awaiting_external_scores(&item),
        [(&rating, ExternalScored::ExternalMachine)]
    );
    let restored = ItemSession::restore(&item, &session.save()).expect("the session restores");
    assert_eq!(restored, session);
    let mut saved = session.save();
    saved["state"]["externallyScored"] = serde_json::json!(["BONUS"]);
    assert!(matches!(
        ItemSession::restore(&item, &saved).map(|_| ()),
        Err(RestoreError::UndeclaredVariable(outcome)) if outcome.as_str() == "BONUS"
    ));
}
