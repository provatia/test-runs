//! Suspension: which item sessions a suspended test session suspends and
//! resumes, and the inputs it rejects.

use std::time::Duration;

use provatia_qti_runtime::{ItemState, Move, TestContent, TestInputError, TestSession, TestState};

use crate::support::{at, choice, identifier, individual, key, test, variable};

/// The state of the session of the item `reference`.
fn item_state(session: &TestSession, content: &TestContent, reference: &'static str) -> ItemState {
    session
        .item_session(content, &key(reference))
        .expect("the item has a session")
        .state()
}

/// A session of `content` in which the candidate began `I1` at the start
/// and `I2` 10 seconds later, suspended 20 seconds after the start.
fn suspended(content: &TestContent) -> TestSession {
    let mut session = TestSession::new(content, at(0), 3);
    session.begin(content, at(0)).expect("I1 begins");
    let i2 = key("I2");
    session
        .navigate(content, at(10_000), Move::To(i2))
        .expect("I2 is available");
    session.begin(content, at(10_000)).expect("I2 begins");
    session
        .suspend(content, at(20_000))
        .expect("the session suspends");
    session
}

#[test]
fn in_an_individual_part_the_item_left_stays_suspended_until_the_candidate_returns() {
    let content = individual();
    let mut session = suspended(&content);
    assert_eq!(session.state(), TestState::Suspended);
    assert_eq!(item_state(&session, &content, "I1"), ItemState::Suspended);
    assert_eq!(item_state(&session, &content, "I2"), ItemState::Suspended);
    session
        .resume(&content, at(80_000))
        .expect("the session resumes");
    assert_eq!(
        item_state(&session, &content, "I1"),
        ItemState::Suspended,
        "the candidate left I1 before the suspension"
    );
    assert_eq!(item_state(&session, &content, "I2"), ItemState::Interacting);
    let i1 = key("I1");
    session
        .navigate(&content, at(85_000), Move::To(i1.clone()))
        .expect("I1 is available");
    session
        .submit(&content, at(90_000), &i1)
        .expect("I1 is submitted");
    let submitted = session
        .item_session(&content, &i1)
        .expect("I1 has a session");
    assert_eq!(
        submitted.duration(),
        Duration::from_secs(15),
        "10 seconds before the candidate left it and 5 after returning"
    );
}

#[test]
fn in_a_simultaneous_part_only_the_current_item_resumes() {
    let content = test("submission/simultaneous");
    let mut session = suspended(&content);
    assert_eq!(item_state(&session, &content, "I1"), ItemState::Suspended);
    assert_eq!(item_state(&session, &content, "I2"), ItemState::Suspended);
    session
        .resume(&content, at(30_000))
        .expect("the session resumes");
    assert_eq!(
        item_state(&session, &content, "I1"),
        ItemState::Suspended,
        "the candidate left I1 before the suspension"
    );
    assert_eq!(item_state(&session, &content, "I2"), ItemState::Interacting);
}

/// qti/test-processing#Answer given before a suspension
#[test]
fn a_suspended_session_takes_an_answer_given_before_with_no_time_passing() {
    let content = individual();
    let mut session = suspended(&content);
    for reference in ["I1", "I2"] {
        session
            .during_suspension(|session| {
                session.respond(&content, at(50_000), &key(reference), choice("ChoiceA"))
            })
            .expect("the item takes the answer");
        assert_eq!(
            item_state(&session, &content, reference),
            ItemState::Suspended
        );
    }
    assert_eq!(session.state(), TestState::Suspended);
    let before = session.clone();
    assert!(
        session
            .during_suspension(|session| {
                session.respond(&content, at(50_000), &key("I3"), choice("ChoiceA"))
            })
            .is_err()
    );
    assert_eq!(session, before, "an input refused changes nothing");

    session
        .resume(&content, at(80_000))
        .expect("the session resumes");
    let refused = session.during_suspension(|_| Ok(()));
    assert_eq!(refused, Err(TestInputError::NotSuspended));
    let i2 = key("I2");
    session
        .submit(&content, at(85_000), &i2)
        .expect("I2 is submitted");
    let submitted = session
        .item_session(&content, &i2)
        .expect("I2 has a session");
    assert_eq!(
        variable(&submitted, "RESPONSE"),
        Some(identifier("ChoiceA"))
    );
    assert_eq!(
        submitted.duration(),
        Duration::from_secs(15),
        "10 seconds before the suspension and 5 after it"
    );
}

/// At an adaptive item, and at one that allows a further attempt, the answer
/// begins the next attempt, as it does before a suspension.
///
/// qti/test-processing#Answer given before a suspension
#[test]
fn an_answer_after_a_submission_leaves_what_the_candidate_returns_to_as_one_before_the_suspension()
{
    for fixture in [
        "item-session-control/adaptive-feedback",
        "item-session-control/feedback-between-attempts",
    ] {
        let content = test(fixture);
        let i1 = key("I1");
        let mut before = TestSession::new(&content, at(0), 3);
        before.begin(&content, at(0)).expect("I1 begins");
        before
            .respond(&content, at(5_000), &i1, choice("Venus"))
            .expect("I1 takes an answer");
        before
            .submit(&content, at(10_000), &i1)
            .expect("I1 is submitted");
        let mut during = before.clone();
        before
            .respond(&content, at(20_000), &i1, choice("Mars"))
            .expect("I1 takes another answer");
        for session in [&mut before, &mut during] {
            session
                .suspend(&content, at(20_000))
                .expect("the session suspends");
        }
        during
            .during_suspension(|session| session.respond(&content, at(50_000), &i1, choice("Mars")))
            .expect("I1 takes the answer");
        for session in [&mut before, &mut during] {
            session
                .resume(&content, at(80_000))
                .expect("the session resumes");
        }
        assert_eq!(before, during, "{fixture}");
        during
            .submit(&content, at(90_000), &i1)
            .expect("the answer is submitted");
        assert_eq!(item_state(&during, &content, "I1"), ItemState::Closed);
    }
}

#[test]
fn a_session_suspends_once_and_resumes_only_when_suspended() {
    let content = individual();
    let mut session = TestSession::new(&content, at(0), 3);
    assert_eq!(
        session.resume(&content, at(1_000)),
        Err(TestInputError::NotSuspended)
    );
    session.begin(&content, at(0)).expect("I1 begins");
    session
        .suspend(&content, at(5_000))
        .expect("the session suspends");
    let before = session.clone();
    assert_eq!(
        session.suspend(&content, at(6_000)),
        Err(TestInputError::Suspended)
    );
    assert_eq!(
        session.navigate(&content, at(7_000), Move::Next),
        Err(TestInputError::Suspended)
    );
    assert_eq!(
        session, before,
        "a rejected input leaves the session unchanged"
    );
}
