//! Scheduled test parts: a session enters a part no earlier than it opens,
//! leaves it at its close, later by the time added, granted, and suspended,
//! and never enters a part that closed before it started.

use std::collections::BTreeMap;
use std::time::Duration;

use provatia_qti::Identifier;
use provatia_qti::pnp::{AdditionalTime, TimeMultiplier};
use provatia_qti_runtime::{
    Context, ItemState, ItemsNeeded, Move, PartWindow, Restored, StageOutcomes, TestContent,
    TestInputError, TestSession, TestSetup, TestState, Timestamp,
};

use crate::support::{
    adaptive_section, adaptive_subtests, at, choice, held, item_ref, key, plan, points, section,
    standing, subtests, test_part,
};

/// The time of day `hours`:`minutes`:`seconds`, counted from midnight.
fn time(hours: i64, minutes: i64, seconds: i64) -> Timestamp {
    at(((hours * 60 + minutes) * 60 + seconds) * 1_000)
}

/// The schedule of `math` from `math` to `english`, the opening of
/// `english`, and of `english` from then to 02:55.
fn schedule(math: Timestamp, english: Timestamp) -> BTreeMap<Identifier, PartWindow> {
    BTreeMap::from([
        (
            Identifier::from_static("math"),
            PartWindow {
                opens: math,
                closes: english,
            },
        ),
        (
            Identifier::from_static("english"),
            PartWindow {
                opens: english,
                closes: time(2, 55, 0),
            },
        ),
    ])
}

/// A session of `content` created at `start` with the schedule of `math`
/// from 01:30 to 02:25, and the additional time `additional`.
fn scheduled(
    content: &TestContent,
    start: Timestamp,
    additional: Option<AdditionalTime>,
) -> TestSession {
    scheduled_from(content, start, time(1, 30, 0), additional)
}

/// A session of `content` created at `start` with the schedule of `math`
/// from `opens` to 02:25, and the additional time `additional`.
fn scheduled_from(
    content: &TestContent,
    start: Timestamp,
    opens: Timestamp,
    additional: Option<AdditionalTime>,
) -> TestSession {
    TestSession::with_setup(
        content,
        start,
        TestSetup {
            seed: 5,
            context: Context::default(),
            additional_time: additional,
            unit_additional_time: BTreeMap::new(),
            exposure: None,
            part_schedule: schedule(opens, time(2, 25, 0)),
        },
    )
    .expect("the setup gives no context")
}

/// The seconds left in the unit `unit` of `session` at `moment`.
fn left(
    session: &TestSession,
    content: &TestContent,
    moment: Timestamp,
    unit: &'static str,
) -> f64 {
    session
        .remaining(content, moment)
        .get(&Identifier::from_static(unit))
        .copied()
        .flatten()
        .expect("the unit runs a maximum time")
        .as_secs_f64()
}

/// kernel/candidate-session#Part ended before the next opens
#[test]
fn a_session_that_ends_a_part_waits_for_the_next_to_open() {
    let content = subtests();
    let mut session = scheduled(&content, time(1, 30, 0), None);
    session
        .end_test_part(&content, time(2, 10, 0))
        .expect("the candidate ends math");
    assert_eq!(session.state(), TestState::AwaitingOpening);
    assert_eq!(
        session.awaited_opening(),
        Some((&Identifier::from_static("english"), time(2, 25, 0)))
    );
    assert_eq!(
        standing(&session, &content),
        None,
        "no item of english is given"
    );
    assert_eq!(
        session.respond(&content, time(2, 20, 0), &key("I3"), choice("B")),
        Err(TestInputError::AwaitingOpening)
    );
    assert_eq!(session.next_expiry(&content), Some(time(2, 25, 0)));
    let ended = session
        .end_elapsed(&content, time(2, 25, 0))
        .expect("every item is held");
    assert_eq!(ended, Vec::<Identifier>::new(), "an opening ends no unit");
    assert_eq!(standing(&session, &content).as_deref(), Some("I3"));
    assert_eq!(left(&session, &content, time(2, 25, 0), "english"), 1_800.0);
}

/// kernel/candidate-session#Attempt started before the first part opens
#[test]
fn a_session_started_before_the_first_part_opens_waits_for_it() {
    let content = subtests();
    let mut session = scheduled(&content, time(1, 20, 0), None);
    assert_eq!(session.state(), TestState::AwaitingOpening);
    assert_eq!(
        session.awaited_opening(),
        Some((&Identifier::from_static("math"), time(1, 30, 0)))
    );
    session
        .end_elapsed(&content, time(1, 30, 0))
        .expect("every item is held");
    assert_eq!(standing(&session, &content).as_deref(), Some("I1"));
    assert_eq!(left(&session, &content, time(1, 30, 0), "math"), 3_300.0);
}

/// kernel/candidate-session#Time until the close
#[test]
fn a_part_ends_at_its_close_with_the_responses_given_and_the_next_begins() {
    let content = subtests();
    let mut session = scheduled(&content, time(1, 30, 0), None);
    session
        .begin(&content, time(1, 30, 0))
        .expect("the first item begins");
    session
        .respond(&content, time(1, 40, 0), &key("I1"), choice("B"))
        .expect("the first item takes a response");
    assert_eq!(left(&session, &content, time(2, 15, 0), "math"), 600.0);
    session
        .end_elapsed(&content, time(2, 25, 0))
        .expect("every item is held");
    assert_eq!(standing(&session, &content).as_deref(), Some("I3"));
    let first = session
        .item_session(&content, &key("I1"))
        .expect("the first item is presented");
    assert_eq!(first.state(), ItemState::Closed);
    assert_eq!(
        first
            .variable(&Identifier::from_static("RESPONSE"))
            .as_ref(),
        choice("B").get(&Identifier::from_static("RESPONSE"))
    );
}

/// kernel/candidate-session#Suspended across the close
#[test]
fn a_suspension_moves_the_close_of_the_part_and_of_the_next_later() {
    let content = subtests();
    let mut session = scheduled_from(&content, time(2, 0, 0), time(2, 0, 0), None);
    session
        .suspend(&content, time(2, 20, 0))
        .expect("the session is suspended");
    session
        .resume(&content, time(2, 30, 0))
        .expect("the session resumes");
    assert_eq!(standing(&session, &content).as_deref(), Some("I1"));
    assert_eq!(left(&session, &content, time(2, 30, 0), "math"), 300.0);
    assert_eq!(session.next_expiry(&content), Some(time(2, 35, 0)));
    session
        .end_elapsed(&content, time(2, 35, 0))
        .expect("every item is held");
    assert_eq!(standing(&session, &content).as_deref(), Some("I3"));
    assert_eq!(session.next_expiry(&content), Some(time(3, 5, 0)));
}

/// kernel/candidate-session#Time granted in a scheduled part
#[test]
fn time_granted_to_a_scheduled_part_moves_its_close() {
    let content = subtests();
    let mut session = scheduled(&content, time(1, 30, 0), None);
    session
        .grant_time(
            &content,
            time(2, 20, 0),
            &Identifier::from_static("math"),
            Duration::from_secs(600),
        )
        .expect("math closes at a time");
    assert_eq!(left(&session, &content, time(2, 20, 0), "math"), 900.0);
    assert_eq!(session.next_expiry(&content), Some(time(2, 35, 0)));
}

/// kernel/candidate-session#Additional testing time
/// kernel/candidate-session#Next part after additional time
#[test]
fn additional_time_extends_each_part_by_its_share_of_the_part_scheduled() {
    let content = subtests();
    let multiplier = TimeMultiplier::new(1.5).expect("1.5 is a multiplier");
    let mut session = scheduled(
        &content,
        time(1, 30, 0),
        Some(AdditionalTime::Multiplier(multiplier)),
    );
    assert_eq!(left(&session, &content, time(2, 24, 0), "math"), 1_710.0);
    assert_eq!(session.next_expiry(&content), Some(time(2, 52, 30)));
    session
        .end_elapsed(&content, time(2, 52, 30))
        .expect("every item is held");
    assert_eq!(standing(&session, &content).as_deref(), Some("I3"));
    assert_eq!(
        left(&session, &content, time(2, 52, 30), "english"),
        2_700.0
    );
    assert_eq!(session.next_expiry(&content), Some(time(3, 37, 30)));
}

/// kernel/candidate-session#Candidate late for the first part
#[test]
fn a_session_started_late_has_the_time_left_until_the_close() {
    let content = subtests();
    let session = scheduled(&content, time(2, 10, 0), None);
    assert_eq!(standing(&session, &content).as_deref(), Some("I1"));
    assert_eq!(left(&session, &content, time(2, 10, 0), "math"), 900.0);
}

#[test]
fn a_session_started_as_a_part_closes_enters_the_next() {
    let content = subtests();
    let session = scheduled(&content, time(2, 25, 0), None);
    assert_eq!(standing(&session, &content).as_deref(), Some("I3"));
}

#[test]
fn a_session_does_not_wait_for_the_opening_of_a_part_after_its_own() {
    let linear = ["linear", "individual"];
    let content = points(&[
        test_part("math", linear, &section("S1", &item_ref("I1", ""))),
        test_part(
            "english",
            linear,
            &adaptive_section("A", "", &item_ref("Q", "")),
        ),
    ]);
    let session = scheduled(&content, time(1, 30, 0), None);
    assert_eq!(standing(&session, &content).as_deref(), Some("I1"));
}

#[test]
fn the_wait_for_a_stage_counts_against_the_scheduled_part_alone() {
    let limits = r#"<qti-time-limits max-time="600"/>"#;
    let linear = ["linear", "individual"];
    let content = points(&[
        limits.to_owned(),
        test_part(
            "math",
            linear,
            &adaptive_section("A1", limits, &item_ref("I1", "")),
        ),
        test_part("english", linear, &section("S2", &item_ref("I3", ""))),
    ]);
    let session = scheduled(&content, time(1, 30, 0), None);
    assert_eq!(session.state(), TestState::AwaitingStage);
    let test_itself = content.test().identifier.clone();
    let left: Vec<(Identifier, Option<Duration>)> = session
        .timed_units(&content, time(1, 35, 0))
        .into_iter()
        .map(|unit| (unit.identifier, unit.remaining))
        .collect();
    assert_eq!(
        left,
        [
            (test_itself, Some(Duration::from_mins(10))),
            (
                Identifier::from_static("math"),
                Some(Duration::from_mins(50))
            ),
            (Identifier::from_static("A1"), Some(Duration::from_mins(10))),
        ]
    );
}

/// kernel/candidate-session#Candidate who missed a part
#[test]
fn a_session_started_after_a_part_closed_never_enters_it() {
    let content = subtests();
    let mut session = scheduled(&content, time(2, 30, 0), None);
    assert_eq!(standing(&session, &content).as_deref(), Some("I3"));
    assert_eq!(left(&session, &content, time(2, 30, 0), "english"), 1_500.0);
    session
        .end_test(&content, time(2, 40, 0))
        .expect("the candidate ends the test");
    for missed in ["I1", "I2"] {
        let item = session
            .item_session(&content, &key(missed))
            .expect("the item is presented");
        assert_eq!(item.state(), ItemState::Closed, "{missed}");
        let item_content = content
            .item(&Identifier::from_static(missed))
            .expect("the content holds the item");
        assert!(!item.responded(item_content), "{missed}");
    }
}

#[test]
fn a_session_waiting_for_a_part_restores_with_none_of_its_items() {
    let content = subtests();
    let mut session = scheduled(&content, time(1, 30, 0), None);
    session
        .begin(&content, time(1, 31, 0))
        .expect("the candidate begins I1");
    session
        .end_test_part(&content, time(2, 10, 0))
        .expect("the candidate ends math");
    let mut saved = session.save();
    saved.items.clear();
    let restored = TestSession::restore_items(&content, &saved)
        .expect("a session that presents no item needs none");
    assert_eq!(restored.state(), TestState::AwaitingOpening);
}

#[test]
fn a_session_waiting_for_a_part_next_to_an_adaptive_section_is_restored_waiting() {
    let content = adaptive_subtests();
    let a1 = Identifier::from_static("A1");
    let before_math = scheduled_from(&content, time(1, 0, 0), time(1, 30, 0), None);
    let mut after_math = scheduled(&content, time(1, 30, 0), None);
    after_math
        .stage(
            &content,
            time(1, 31, 0),
            &a1,
            &[Identifier::from_static("I1")],
            StageOutcomes::default(),
        )
        .expect("I1 is in the pool");
    after_math
        .navigate(&content, time(1, 32, 0), Move::Next)
        .expect("the stage is exhausted");
    after_math
        .no_stage(&content, time(1, 33, 0), &a1)
        .expect("the session awaits a stage of A1");
    for session in [before_math, after_math] {
        assert_eq!(session.state(), TestState::AwaitingOpening);
        let restored = TestSession::restore(&content, &session.save(), Restored::All)
            .expect("the saved session restores");
        assert_eq!(restored, session);
    }
}

#[test]
fn a_session_suspended_while_waiting_enters_the_part_with_its_whole_time_once_resumed() {
    let content = subtests();
    let mut session = scheduled(&content, time(1, 30, 0), None);
    session
        .end_test_part(&content, time(2, 10, 0))
        .expect("the candidate ends math");
    session
        .suspend(&content, time(2, 20, 0))
        .expect("a waiting session is suspended");
    assert_eq!(
        session.next_expiry(&content),
        None,
        "no part opens while suspended"
    );
    session
        .resume(&content, time(2, 30, 0))
        .expect("the session resumes");
    assert_eq!(standing(&session, &content).as_deref(), Some("I3"));
    assert_eq!(left(&session, &content, time(2, 30, 0), "english"), 1_800.0);
}

#[test]
fn a_session_suspended_while_waiting_resumes_with_the_items_it_names() {
    let content = subtests();
    let mut session = scheduled(&content, time(1, 30, 0), None);
    session
        .end_test_part(&content, time(2, 10, 0))
        .expect("the candidate ends math");
    session
        .suspend(&content, time(2, 20, 0))
        .expect("a waiting session is suspended");
    let needed = match session.items_needed_to_resume() {
        ItemsNeeded::Positions(positions) => positions,
        ItemsNeeded::Every => (0..plan(&session, &content).len()).collect(),
    };
    let keys = plan(&session, &content);
    let mut restored = TestSession::restore(
        &content,
        &held(&session.save(), &needed),
        Restored::Held(&keys),
    )
    .expect("the saved session restores with the items named");
    restored
        .resume(&content, time(2, 30, 0))
        .expect("english opened while the session was suspended");
}

/// kernel/candidate-session#Candidate disconnected at the close
#[test]
fn a_scheduled_part_closes_while_its_session_awaits_a_stage() {
    let content = adaptive_subtests();
    let mut session = scheduled(&content, time(1, 30, 0), None);
    assert_eq!(session.state(), TestState::AwaitingStage);
    assert_eq!(session.next_expiry(&content), Some(time(2, 25, 0)));
    session
        .end_elapsed(&content, time(2, 25, 0))
        .expect("every item is held");
    assert_eq!(standing(&session, &content).as_deref(), Some("I3"));
    assert_eq!(left(&session, &content, time(2, 25, 0), "english"), 1_800.0);
}
