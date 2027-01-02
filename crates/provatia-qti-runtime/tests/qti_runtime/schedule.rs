//! Scheduled test parts: a session enters a part no earlier than it opens,
//! leaves it at its close, later by the time added, granted, and suspended,
//! and never enters a part that closed before it started.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use provatia_qti::Identifier;
use provatia_qti::pnp::{AdditionalTime, TimeMultiplier};
use provatia_qti_runtime::{
    ItemState, ItemsNeeded, Move, PartWindow, Restored, StageOutcomes, TestContent, TestInputError,
    TestSession, TestSetup, TestState, Timestamp,
};

use crate::support::{
    adaptive_section, adaptive_subtests, at, choice, constant, held, item_ref, key, plan, points,
    rule, section, standing, subtests, test_part,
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
            additional_time: additional,
            part_schedule: schedule(opens, time(2, 25, 0)),
            ..TestSetup::new(5)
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

#[test]
fn a_part_that_ended_shows_its_feedback_at_the_end_alone_while_the_next_awaits_its_opening() {
    let feedback = |access: &str| {
        format!(
            r#"<qti-test-feedback access="{access}" outcome-identifier="LEVEL" show-hide="hide" identifier="high"><qti-content-body><p>{access}</p></qti-content-body></qti-test-feedback>"#
        )
    };
    let modes = ["nonlinear", "individual"];
    let math = section("S1", &item_ref("I1", "")) + &feedback("during") + &feedback("atEnd");
    let level = r#"<qti-outcome-declaration identifier="LEVEL" cardinality="single" base-type="identifier"/>"#;
    let content = points(&[
        level.to_owned() + &test_part("math", modes, &math),
        test_part("english", modes, &section("S2", &item_ref("I2", ""))),
    ]);
    let shown = |session: &TestSession| -> Vec<String> {
        let feedback = session.feedback(&content).into_iter();
        feedback.map(|shown| shown.access.to_string()).collect()
    };
    let mut session = scheduled(&content, time(1, 30, 0), None);
    session.begin(&content, time(1, 31, 0)).expect("I1 begins");
    session
        .submit(&content, time(1, 32, 0), &key("I1"))
        .expect("I1 is submitted");
    assert_eq!(shown(&session), ["during"]);
    session
        .end_test_part(&content, time(2, 10, 0))
        .expect("the candidate ends math");
    assert_eq!(session.state(), TestState::AwaitingOpening);
    assert_eq!(shown(&session), ["atEnd"]);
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

/// The 55 minutes `math` may declare are those it is scheduled for.
///
/// kernel/candidate-session#Time granted in a scheduled part
#[test]
fn time_granted_to_a_scheduled_part_or_to_the_test_in_it_moves_the_close_of_the_part() {
    let limits = |seconds: u32| format!(r#"<qti-time-limits max-time="{seconds}"/>"#);
    for (declared, unit, left_in_math) in [
        ("", "math", 900.0),
        ("", "test-structure-template-default-nonlinear", 900.0),
        (&*limits(3_300), "math", 900.0),
        (
            &*limits(3_300),
            "test-structure-template-default-nonlinear",
            300.0,
        ),
    ] {
        let modes = ["linear", "individual"];
        let math = declared.to_owned() + &section("S1", &item_ref("I1", ""));
        let content = points(&[
            limits(18_000) + &test_part("math", modes, &math),
            test_part("english", modes, &section("S2", &item_ref("I2", ""))),
        ]);
        let mut session = scheduled(&content, time(1, 30, 0), None);
        let (now, unit) = (time(2, 20, 0), Identifier::from_static(unit));
        session
            .grant_time(&content, now, &unit, Duration::from_secs(600))
            .expect("the unit has a maximum time");
        assert_eq!(
            left(&session, &content, now, "math"),
            left_in_math,
            "{unit} {declared}"
        );
        session
            .end_test_part(&content, time(2, 24, 0))
            .expect("the candidate ends math");
        session
            .end_elapsed(&content, time(2, 25, 0))
            .expect("english opens");
        assert_eq!(left(&session, &content, time(2, 25, 0), "english"), 1_800.0);
    }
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

/// Three parts of one item each, or, `adaptive`, of an adaptive section,
/// which open at 0, 100, and 200 seconds, the second under `condition`; and a
/// session of them created at 0 with the seed `seed`.
fn three_parts(condition: &str, adaptive: bool, seed: u64) -> (TestContent, TestSession) {
    let linear = ["linear", "individual"];
    let held = |name: &str, item: &str| {
        if adaptive {
            adaptive_section(name, "", &item_ref(item, ""))
        } else {
            section(name, &item_ref(item, ""))
        }
    };
    let content = points(&[
        test_part("P1", linear, &section("S1", &item_ref("I1", ""))),
        test_part("P2", linear, &(condition.to_owned() + &held("S2", "I2"))),
        test_part("P3", linear, &held("S3", "I3")),
    ]);
    let windows = ["P1", "P2", "P3"].into_iter().zip([0, 100, 200]);
    let window = |opens: i64| PartWindow {
        opens: at(opens * 1_000),
        closes: at((opens + 100) * 1_000),
    };
    let setup = TestSetup {
        part_schedule: windows
            .map(|(part, opens)| (Identifier::from_static(part), window(opens)))
            .collect(),
        ..TestSetup::new(seed)
    };
    let session = TestSession::with_setup(&content, at(0), setup).expect("it gives no context");
    (content, session)
}

/// qti/test-processing#Pre-condition on a scheduled test part
#[test]
fn a_session_awaits_the_first_part_that_the_pre_conditions_allow() {
    let never = rule("qti-pre-condition", "", &constant("boolean", "false"));
    for (adaptive, first) in [(false, "I3"), (true, "S3")] {
        let (content, mut session) = three_parts(&never, adaptive, 5);
        session
            .end_test_part(&content, at(50_000))
            .expect("the candidate ends P1");
        for moment in [50_000, 100_000, 199_999] {
            session
                .end_elapsed(&content, at(moment))
                .expect("every item is held");
            assert_eq!(
                session.awaited_opening(),
                Some((&Identifier::from_static("P3"), at(200_000))),
                "at {moment} ms"
            );
        }
        session
            .end_elapsed(&content, at(200_000))
            .expect("every item is held");
        assert_eq!(standing(&session, &content).as_deref(), Some(first));
    }
}

/// A part that opens and presents nothing gives way to the next, which has
/// yet to open.
#[test]
fn a_session_awaits_the_part_after_one_whose_only_item_is_skipped() {
    let linear = ["linear", "individual"];
    let never = rule("qti-pre-condition", "", &constant("boolean", "false"));
    let content = points(&[
        test_part("math", linear, &section("S1", &item_ref("I1", &never))),
        test_part("english", linear, &section("S2", &item_ref("I2", ""))),
    ]);
    let session = scheduled(&content, time(1, 30, 0), None);
    let (part, _) = session.awaited_opening().expect("math presents nothing");
    assert_eq!(part.as_str(), "english");
}

/// Whether `P2` is given is drawn once, as `P1` ends.
#[test]
fn the_pre_condition_of_a_part_awaited_is_not_evaluated_again_as_it_opens() {
    let drawn = format!(
        r#"<qti-equal tolerance-mode="exact"><qti-random-integer min="0" max="1"/>{}</qti-equal>"#,
        constant("integer", "0")
    );
    let drawn = rule("qti-pre-condition", "", &drawn);
    let mut awaited_both = BTreeSet::new();
    for seed in 0..24 {
        let (content, mut session) = three_parts(&drawn, false, seed);
        session
            .end_test_part(&content, at(50_000))
            .expect("the candidate ends P1");
        let (part, opens) = session.awaited_opening().expect("neither part has opened");
        let first = if part.as_str() == "P2" { "I2" } else { "I3" };
        awaited_both.insert(first);
        session
            .end_elapsed(&content, opens)
            .expect("every item is held");
        assert_eq!(
            standing(&session, &content).as_deref(),
            Some(first),
            "with the seed {seed}"
        );
    }
    assert_eq!(awaited_both.len(), 2, "either part is drawn");
}

#[test]
fn a_minimum_time_holds_a_part_whose_next_has_yet_to_open() {
    let minimum = r#"<qti-time-limits min-time="60"/>"#;
    let linear = ["linear", "individual"];
    for (of_part, of_section) in [(minimum, ""), ("", minimum)] {
        let held = section("S1", &(of_section.to_owned() + &item_ref("I1", "")));
        let content = points(&[
            test_part("math", linear, &(of_part.to_owned() + &held)),
            test_part("english", linear, &section("S2", &item_ref("I2", ""))),
        ]);
        let mut session = scheduled(&content, time(1, 30, 0), None);
        session.begin(&content, time(1, 30, 0)).expect("I1 begins");
        assert_eq!(
            session.navigate(&content, time(1, 30, 10), Move::Next),
            Err(TestInputError::MinimumTime(Duration::from_secs(50)))
        );
        session
            .navigate(&content, time(1, 31, 0), Move::Next)
            .expect("the minimum time has passed");
        assert_eq!(session.state(), TestState::AwaitingOpening);
    }
}

/// qti/test-processing#Time for a section that has ended
#[test]
fn no_time_is_granted_to_a_part_passed_by_while_the_next_has_yet_to_open() {
    let never = rule("qti-pre-condition", "", &constant("boolean", "false"));
    let (content, mut session) = three_parts(&never, false, 5);
    session
        .end_test_part(&content, at(50_000))
        .expect("the candidate ends P1");
    let minute = Duration::from_secs(60);
    let mut grant = |part: &'static str| {
        session.grant_time(&content, at(60_000), &Identifier::from_static(part), minute)
    };
    let ended = |part| Err(TestInputError::UnitEnded(Identifier::from_static(part)));
    assert_eq!(grant("P1"), ended("P1"));
    assert_eq!(grant("P2"), ended("P2"));
    assert_eq!(grant("P3"), Ok(()));
}

/// `math` is passed by as it opens at 01:30, and `english` opens at 02:25.
///
/// qti/test-processing#Time for a section that has ended
#[test]
fn no_time_is_granted_to_a_first_part_passed_by_in_either_navigation_mode() {
    let never = rule("qti-pre-condition", "", &constant("boolean", "false"));
    let math = Identifier::from_static("math");
    for navigation in ["linear", "nonlinear"] {
        let part = |name, held: &str| test_part(name, [navigation, "individual"], held);
        let content = points(&[
            part(
                "math",
                &(never.clone() + &section("S1", &item_ref("I1", ""))),
            ),
            part("english", &section("S2", &item_ref("I2", ""))),
        ]);
        let mut session = scheduled(&content, time(1, 30, 0), None);
        assert_eq!(session.state(), TestState::AwaitingOpening);
        let minute = Duration::from_secs(60);
        assert_eq!(
            session.grant_time(&content, time(1, 31, 0), &math, minute),
            Err(TestInputError::UnitEnded(math.clone())),
            "{navigation}"
        );
    }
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

/// The candidate waits five minutes for the first stage and has its item for
/// ten; 40 minutes are the time the part itself declares.
///
/// qti/test-processing#Waiting for an adaptive stage in a scheduled test part
#[test]
fn the_wait_for_a_stage_brings_the_close_of_the_part_nearer_and_takes_no_other_time() {
    let limits = |seconds: u32| format!(r#"<qti-time-limits max-time="{seconds}"/>"#);
    let linear = ["linear", "individual"];
    let a1 = Identifier::from_static("A1");
    for (declared, waiting, answering, ends) in [
        (String::new(), 3_000.0, 2_400.0, time(2, 25, 0)),
        (limits(2_400), 2_400.0, 1_800.0, time(2, 15, 0)),
    ] {
        let math = declared.clone() + &adaptive_section("A1", &limits(3_600), &item_ref("I1", ""));
        let content = points(&[
            limits(3_600),
            test_part("math", linear, &math),
            test_part("english", linear, &section("S2", &item_ref("I3", ""))),
        ]);
        let test_itself = "test-structure-template-default-nonlinear";
        let mut session = scheduled(&content, time(1, 30, 0), None);
        assert_eq!(session.next_expiry(&content), Some(time(2, 25, 0)));
        let units = [test_itself, "math", "A1"];
        let at_five = units.map(|unit| left(&session, &content, time(1, 35, 0), unit));
        assert_eq!(at_five, [3_600.0, waiting, 3_600.0], "waiting {declared}");
        session
            .stage(
                &content,
                time(1, 35, 0),
                &a1,
                &[Identifier::from_static("I1")],
                StageOutcomes::default(),
            )
            .expect("I1 is in the pool");
        let at_ten = units.map(|unit| left(&session, &content, time(1, 45, 0), unit));
        assert_eq!(
            at_ten,
            [3_000.0, answering, 3_000.0],
            "answering {declared}"
        );
        assert_eq!(session.next_expiry(&content), Some(ends), "{declared}");
    }
}

/// qti/test-processing#Late submission allowed
#[test]
fn a_scheduled_part_that_allows_late_submission_expires_as_it_closes() {
    let late = r#"<qti-time-limits max-time="2400" allow-late-submission="true"/>"#;
    let individual = ["linear", "individual"];
    let math = late.to_owned() + &section("S1", &item_ref("I1", ""));
    let content = points(&[
        test_part("math", individual, &math),
        test_part("english", individual, &section("S2", &item_ref("I3", ""))),
    ]);
    let mut session = scheduled(&content, time(1, 30, 0), None);
    session
        .begin(&content, time(1, 30, 0))
        .expect("the candidate begins I1");
    assert_eq!(
        session.maximum_time(&content, &Identifier::from_static("math")),
        Some(Duration::from_mins(40)),
        "the lesser of its 40 minutes and the 55 that it is open"
    );
    let ended = session.end_elapsed(&content, time(2, 11, 0));
    assert_eq!(ended, Ok(Vec::new()), "its 40 minutes ended at 02:10");
    assert_eq!(session.next_expiry(&content), Some(time(2, 25, 0)));
}

/// kernel/candidate-session#End of the last scheduled test part
#[test]
fn the_latest_end_of_a_session_is_the_close_of_its_last_scheduled_part() {
    let individual = ["linear", "individual"];
    let math = r#"<qti-time-limits max-time="2400"/>"#.to_owned();
    let content = points(&[
        test_part(
            "math",
            individual,
            &(math + &section("S1", &item_ref("I1", ""))),
        ),
        test_part("english", individual, &section("S2", &item_ref("I3", ""))),
    ]);
    let mut session = scheduled(&content, time(1, 30, 0), None);
    session
        .begin(&content, time(1, 30, 0))
        .expect("the candidate begins I1");
    let close = Some(time(2, 55, 0));
    assert_eq!(session.latest_end(&content, time(1, 40, 0)), close);
    session
        .navigate(&content, time(1, 50, 0), Move::Next)
        .expect("the candidate leaves math");
    assert_eq!(session.state(), TestState::AwaitingOpening);
    assert_eq!(session.latest_end(&content, time(2, 0, 0)), close);
    session
        .end_elapsed(&content, time(2, 25, 0))
        .expect("english opens");
    assert_eq!(standing(&session, &content).as_deref(), Some("I3"));
    assert_eq!(session.latest_end(&content, time(2, 30, 0)), close);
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
        session.suspend(&content, time(2, 21, 0)),
        Err(TestInputError::Suspended)
    );
    assert_eq!(
        session.during_suspension(|_| Ok(())),
        Err(TestInputError::Suspended),
        "the candidate is at no item"
    );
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

/// kernel/candidate-session#Last item of a linear test
#[test]
fn the_last_item_ends_the_test_where_an_adaptive_part_closed_before_the_session_started() {
    let content = adaptive_subtests();
    let session = scheduled(&content, time(2, 30, 0), None);
    assert_eq!(standing(&session, &content).as_deref(), Some("I3"));
    assert!(session.moves(&content, time(2, 30, 0)).next_ends_test);
}
