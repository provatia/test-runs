//! Any sequence of inputs gives the same session when it is replayed, and
//! when the session is saved and restored between them, whole or with only
//! the items an input needs.

use std::collections::BTreeMap;

use proptest::prelude::*;
use provatia_qti::pnp::{AdditionalTime, TimeMultiplier};
use provatia_qti::{Identifier, NavigationMode, Single, TestPartSection, VariableValue};
use provatia_qti_runtime::{
    ExternalScore, ItemContent, ItemKey, ItemSession, ItemsNeeded, Move, PartWindow, Plan,
    Restored, StageOutcomes, TestContent, TestInputError, TestSession, TestSetup, TestState,
    Timestamp,
};

use crate::support::{
    self, at, choice, constant, held, individual, item_ref, key, plan, points, rule, section,
    stored, stored_session, test_part,
};

/// The choices a respond step selects from, by its index.
const CHOICES: [&str; 4] = ["A", "B", "C", "D"];

/// The runtime fixtures whose tests the property tests run, one for each
/// way a session moves on: individual and simultaneous submission, linear
/// navigation with time limits, branch rules, and pre-conditions, selection
/// with and without replacement, shuffling, selection with shuffling,
/// a section drawn again, suspension, and an adaptive section.
const TESTS: [&str; 12] = [
    "submission/individual",
    "selection/variable-of-instances-simultaneous",
    "time-limits/section-maximum",
    "branch-rule/section",
    "pre-condition/section-skipped",
    "pre-condition/section-drawn-again",
    "selection/four-of-ten",
    "selection/with-replacement",
    "ordering/shuffle-with-fixed",
    "selection/fixed-after-selection",
    "suspension/test-time",
    "adaptive-section/two-stages",
];

/// The number of tests the property tests run: those of [`TESTS`], and
/// four more that [`content_of`] names.
const TEST_COUNT: usize = TESTS.len() + 4;

/// The content of the test `test` of [`TESTS`], or, past its end, of
/// `outcome-processing/total-score` navigated in linear mode, where each
/// move submits an item and the test's outcome processing may wait, and of
/// the two test parts of [`support::subtests`],
/// [`support::adaptive_subtests`], and [`limited`], which [`session_of`]
/// schedules; each part of it navigated in nonlinear mode where
/// `is_nonlinear`.
fn content_of(test: usize, is_nonlinear: bool) -> TestContent {
    let content = match test.checked_sub(TESTS.len()) {
        None => support::test(TESTS[test]),
        Some(0) => support::linear_total(),
        Some(1) => support::subtests(),
        Some(2) => support::adaptive_subtests(),
        Some(_) => limited(),
    };
    if is_nonlinear {
        navigated_freely(&content)
    } else {
        content
    }
}

/// A test whose units hold one another and are timed each in its own way,
/// and whose second part submits its items together, where the first gave a
/// point.
fn limited() -> TestContent {
    let limits = |limits: &str| format!("<qti-time-limits {limits}/>");
    let when = |variable: &str| {
        let holds = format!(
            r#"<qti-gte><qti-variable identifier="{variable}"/>{}</qti-gte>"#,
            constant("integer", "1")
        );
        rule("qti-pre-condition", "", &holds)
    };
    let inner = section(
        "S2",
        &(when("I1.EARNED")
            + &limits(r#"max-time="90" allow-late-submission="true""#)
            + &item_ref("I2", &limits(r#"max-time="45""#))
            + &item_ref("I3", "")),
    );
    let outer = section(
        "S1",
        &(limits(r#"min-time="20" max-time="240""#) + &item_ref("I1", "") + &inner),
    );
    let last = item_ref(
        "I4",
        &limits(r#"max-time="60" allow-late-submission="true""#),
    );
    points(&[
        test_part(
            "math",
            ["linear", "individual"],
            &(limits(r#"max-time="400" allow-late-submission="true""#)
                + &outer
                + &section("S3", &last)),
        ),
        test_part(
            "english",
            ["nonlinear", "simultaneous"],
            &(when("TOTAL") + &section("S4", &(item_ref("I5", "") + &item_ref("I6", "")))),
        ),
    ])
}

/// The test of `content`, each part of it navigated in nonlinear mode.
fn navigated_freely(content: &TestContent) -> TestContent {
    let mut test = content.test().clone();
    let items = test
        .item_refs()
        .filter_map(|item_ref| {
            let item = content.item(&item_ref.identifier)?.item().clone();
            Some((item_ref.identifier.clone(), item))
        })
        .collect();
    for part in &mut test.test_parts {
        part.navigation_mode = NavigationMode::Nonlinear;
    }
    TestContent::new(test, &BTreeMap::new(), items).expect("every reference has an item")
}

/// The identifier of the test part that holds the item reference `item`.
fn part_of<'c>(content: &'c TestContent, item: &Identifier) -> Option<&'c Identifier> {
    let holds = |section: &TestPartSection| match section {
        TestPartSection::Section(section) => {
            let mut held = section.item_refs().into_iter();
            held.any(|item_ref| item_ref.identifier == *item)
        }
        TestPartSection::SectionRef(_) => false,
    };
    let mut parts = content.test().test_parts.iter();
    let part = parts.find(|part| part.sections.iter().any(holds))?;
    Some(&part.identifier)
}

/// A session of `content`, the content of the test `test`, created from
/// `seed`: one whose first part opens a minute after it is created, and
/// whose second opens as the first closes ten minutes later, for the tests
/// of two test parts, with additional time of which their share is no whole
/// number of milliseconds.
fn session_of(test: usize, content: &TestContent, seed: u64) -> TestSession {
    if test < TESTS.len() + 1 {
        return TestSession::new(content, at(0), seed);
    }
    let window = |opens: i64| PartWindow {
        opens: at(opens * 60_000),
        closes: at((opens + 10) * 60_000),
    };
    let part_schedule = BTreeMap::from([
        (Identifier::from_static("math"), window(1)),
        (Identifier::from_static("english"), window(11)),
    ]);
    let multiplier = TimeMultiplier::new(1.333_333_3).expect("a multiplier");
    let setup = TestSetup {
        additional_time: Some(AdditionalTime::Multiplier(multiplier)),
        part_schedule,
        ..TestSetup::new(seed)
    };
    TestSession::with_setup(content, at(0), setup).expect("the setup gives no context")
}

/// An input to a session; choices beyond the item's three name an unknown
/// choice, which the session rejects.
#[derive(Debug, Clone)]
enum Step {
    Begin,
    Respond(usize),
    Submit,
    Next,
    Previous,
    /// To the item presented at this index, modulo the number presented.
    To(usize),
    EndTestPart,
    EndTest,
    Suspend,
    Resume,
    /// A stage of the section awaited, of the first eight item references
    /// of the test whose bits the mask sets.
    Stage(u8),
    NoStage,
    /// The answer to the first last report owed, or to one of `S1` where none
    /// is.
    LastOutcomes,
    /// Seconds granted to the section `S1`.
    Grant(u16),
    Terminate,
    Comment,
    /// A play of the media of an interaction bound to `RESPONSE`.
    Play,
    /// An external score of the `SCORE` of the item presented at this index,
    /// modulo the number presented.
    Score(usize),
    /// The re-evaluation of the item presented at this index, modulo the
    /// number presented, against its own item.
    Reevaluate(usize),
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        Just(Step::Begin),
        (0usize..4).prop_map(Step::Respond),
        Just(Step::Submit),
        Just(Step::Next),
        Just(Step::Previous),
        (0usize..12).prop_map(Step::To),
        Just(Step::EndTestPart),
        Just(Step::EndTest),
        Just(Step::Suspend),
        Just(Step::Resume),
        any::<u8>().prop_map(Step::Stage),
        Just(Step::NoStage),
        Just(Step::LastOutcomes),
        (0u16..600).prop_map(Step::Grant),
        Just(Step::Terminate),
        Just(Step::Comment),
        Just(Step::Play),
        (0usize..12).prop_map(Step::Score),
        (0usize..12).prop_map(Step::Reevaluate),
    ]
}

/// The key of the item `session` stands at; a session that stands at none
/// rejects an input whatever item it names.
fn current<P: Plan>(session: &TestSession<P>, content: &TestContent) -> ItemKey {
    session
        .position(content)
        .map_or_else(|| key("I1"), |position| position.key.clone())
}

/// Applies a step, returning whether the session accepts it; `content`
/// carries from then on the version of an item the session is re-evaluated
/// against.
fn apply_to_test(
    session: &mut TestSession,
    content: &mut TestContent,
    step: &Step,
    at: Timestamp,
) -> Result<(), TestInputError> {
    let s1 = Identifier::from_static("S1");
    let awaited = session
        .stage_request(content)
        .map_or_else(|| s1.clone(), |request| request.section);
    let current = current(session, content);
    let presented = |session: &TestSession, content: &TestContent, index: usize| {
        let keys = plan(session, content);
        keys.get(index % keys.len().max(1)).cloned()
    };
    match step {
        Step::Begin => session.begin(content, at),
        Step::Respond(index) => session.respond(content, at, &current, choice(CHOICES[*index])),
        Step::Submit => session.submit(content, at, &current),
        Step::Next => session.navigate(content, at, Move::Next),
        Step::Previous => session.navigate(content, at, Move::Previous),
        Step::To(index) => {
            let presented: Vec<ItemKey> = session
                .presented_items(content)
                .map(|(key, _)| key.clone())
                .collect();
            match presented.get(index % presented.len().max(1)) {
                Some(key) => session.navigate(content, at, Move::To(key.clone())),
                None => Ok(()),
            }
        }
        Step::EndTestPart => session.end_test_part(content, at),
        Step::EndTest => session.end_test(content, at),
        Step::Suspend => session.suspend(content, at),
        Step::Resume => session.resume(content, at),
        Step::Stage(mask) => {
            let items: Vec<Identifier> = content
                .test()
                .item_refs()
                .take(8)
                .enumerate()
                .filter(|(bit, _)| mask & (1 << bit) != 0)
                .map(|(_, item_ref)| item_ref.identifier.clone())
                .collect();
            session.stage(content, at, &awaited, &items, StageOutcomes::default())
        }
        Step::NoStage => session.no_stage(content, at, &awaited),
        Step::LastOutcomes => {
            let reports = session.last_reports(content);
            let section = reports.first().map_or(&s1, |report| &report.section);
            session.last_outcomes(content, at, section, StageOutcomes::default())
        }
        Step::Grant(seconds) => session.grant_time(
            content,
            at,
            &s1,
            std::time::Duration::from_secs(u64::from(*seconds)),
        ),
        Step::Terminate => session.terminate(content, at),
        Step::Comment => {
            session.comment(content, at, &current, "The second choice looks misprinted.")
        }
        Step::Play => session.play(content, at, &current, &Identifier::from_static("RESPONSE")),
        Step::Score(index) => match presented(session, content, *index) {
            Some(key) => session.score_externally(
                content,
                at,
                [ExternalScore {
                    key: Some(key),
                    outcome: Identifier::from_static("SCORE"),
                    value: VariableValue::Single(Single::Float(1.0)),
                }],
            ),
            None => Ok(()),
        },
        Step::Reevaluate(index) => match presented(session, content, *index) {
            Some(key) => {
                let version = content
                    .item(&key.reference)
                    .expect("the test has the item")
                    .clone();
                session.reevaluate(content, at, &key, &version)?;
                *content = content
                    .with_item_version(&key.reference, version)
                    .expect("the test has the item");
                Ok(())
            }
            None => Ok(()),
        },
    }
}

/// Applies a step that changes only the current item, as a session
/// restored with only its items takes it, returning whether the session
/// accepts it; `None` for another step.
fn apply_to_items<P: Plan>(
    session: &mut TestSession<P>,
    content: &TestContent,
    step: &Step,
    at: Timestamp,
) -> Option<Result<(), TestInputError>> {
    let current = current(session, content);
    match step {
        Step::Respond(index) => {
            Some(session.respond(content, at, &current, choice(CHOICES[*index])))
        }
        Step::Comment => {
            Some(session.comment(content, at, &current, "The second choice looks misprinted."))
        }
        Step::Play => {
            Some(session.play(content, at, &current, &Identifier::from_static("RESPONSE")))
        }
        _ => None,
    }
}

/// The positions of the items a caller restores for `step` of `session`, a
/// session of `content`: those the session names for a move, a submission,
/// and a resumption, and otherwise the current item.
fn needed(session: &TestSession, content: &TestContent, step: &Step) -> Vec<usize> {
    let keys = plan(session, content);
    let position = current(session, content);
    let named = match step {
        Step::Next => session.items_needed(content, &Move::Next),
        Step::Previous => session.items_needed(content, &Move::Previous),
        Step::To(chosen) => match keys.get(chosen % keys.len().max(1)) {
            Some(key) => session.items_needed(content, &Move::To(key.clone())),
            None => ItemsNeeded::Every,
        },
        Step::Submit => session.items_needed_to_submit(content, &position),
        Step::Resume => session.items_needed_to_resume(),
        _ => ItemsNeeded::Positions(
            keys.iter()
                .position(|planned| *planned == position)
                .into_iter()
                .collect(),
        ),
    };
    match named {
        ItemsNeeded::Positions(positions) => positions,
        ItemsNeeded::Every => (0..keys.len()).collect(),
    }
}

fn apply_to_item(session: &mut ItemSession, item: &ItemContent, step: &Step, at: Timestamp) {
    let _ignored = match step {
        Step::Begin => session.begin(item, at),
        Step::Respond(index) => session.respond(item, choice(CHOICES[*index])),
        Step::Submit | Step::EndTest | Step::EndTestPart | Step::Terminate => {
            session.submit(item, at)
        }
        Step::Suspend => session.suspend(item, at),
        Step::Resume => session.resume(item, at),
        Step::Next
        | Step::Previous
        | Step::To(_)
        | Step::Stage(_)
        | Step::NoStage
        | Step::LastOutcomes
        | Step::Grant(_)
        | Step::Comment
        | Step::Play
        | Step::Score(_)
        | Step::Reevaluate(_) => Ok(()),
    };
}

/// The times of steps `gaps` milliseconds apart.
fn timestamps(gaps: &[u32]) -> Vec<Timestamp> {
    gaps.iter()
        .scan(0i64, |elapsed, gap| {
            *elapsed += i64::from(*gap);
            Some(at(*elapsed))
        })
        .collect()
}

proptest! {
    /// Both sessions take the steps before the split, so a replay that
    /// differs from the first run fails it too.
    ///
    /// qti/test-processing#Restore mid-test
    /// qti/test-processing#Replaying a test session
    #[test]
    fn a_test_session_restored_at_any_point_continues_identically(
        test in 0usize..TEST_COUNT,
        is_nonlinear in any::<bool>(),
        steps in prop::collection::vec((step(), 0u32..120_000), 0..30),
        split in 0usize..30,
        seed in any::<u64>(),
    ) {
        let base = content_of(test, is_nonlinear);
        let times = timestamps(&steps.iter().map(|(_, gap)| *gap).collect::<Vec<_>>());
        let split = split.min(steps.len());

        let mut content = base.clone();
        let mut original = session_of(test, &content, seed);
        for ((step, _), at) in steps.iter().zip(&times) {
            let _accepted = apply_to_test(&mut original, &mut content, step, *at);
        }

        let mut content = base.clone();
        let mut resumed = session_of(test, &content, seed);
        for ((step, _), at) in steps[..split].iter().zip(&times) {
            let _accepted = apply_to_test(&mut resumed, &mut content, step, *at);
        }
        let saved = stored_session(&resumed.save());
        let mut resumed = TestSession::restore(&content, &saved, Restored::All)
            .expect("a saved session restores");
        for ((step, _), at) in steps[split..].iter().zip(&times[split..]) {
            let _accepted = apply_to_test(&mut resumed, &mut content, step, *at);
        }
        prop_assert_eq!(original, resumed);
    }

    /// An answer, a comment, or a play that arrives during a suspension is
    /// taken where it would have been taken as the suspension began, and
    /// what the candidate returns to is the same.
    ///
    /// qti/test-processing#Answer given before a suspension
    #[test]
    fn a_change_taken_during_a_suspension_leaves_the_session_as_one_taken_before_it(
        test in 0usize..TEST_COUNT,
        is_nonlinear in any::<bool>(),
        steps in prop::collection::vec((step(), 0u32..120_000), 0..30),
        change in prop_oneof![
            (0usize..4).prop_map(Step::Respond),
            Just(Step::Comment),
            Just(Step::Play),
        ],
        gaps in (0u32..120_000, 0u32..90_000, 0u32..600_000),
        seed in any::<u64>(),
    ) {
        let mut content = content_of(test, is_nonlinear);
        let mut before = session_of(test, &content, seed);
        let mut gaps_of_all: Vec<u32> = steps.iter().map(|(_, gap)| *gap).collect();
        gaps_of_all.extend([gaps.0, gaps.1, gaps.2]);
        let times = timestamps(&gaps_of_all);
        for ((step, _), at) in steps.iter().zip(&times) {
            let _accepted = apply_to_test(&mut before, &mut content, step, *at);
        }
        let &[.., suspended_at, arrived_at, resumed_at] = times.as_slice() else {
            unreachable!("three times follow the steps");
        };
        // What has elapsed by then has ended for both.
        let _elapsed = before.end_elapsed(&content, suspended_at);
        let mut during = before.clone();
        let given = apply_to_test(&mut before, &mut content, &change, suspended_at);
        let suspended = before.suspend(&content, suspended_at);
        prop_assert_eq!(&suspended, &during.suspend(&content, suspended_at));
        if suspended.is_ok() {
            let unchanged = during.clone();
            let taken = during.during_suspension(|session| {
                apply_to_test(session, &mut content.clone(), &change, arrived_at)
            });
            prop_assert_eq!(taken.is_ok(), given.is_ok(), "{:?} and {:?}", taken, given);
            if taken.is_err() {
                prop_assert_eq!(&during, &unchanged);
            }
            for session in [&mut before, &mut during] {
                session.resume(&content, resumed_at).expect("the session resumes");
            }
            prop_assert_eq!(before, during);
        }
    }

    /// Every item given has its number, from 1 on without a gap, and the
    /// last number stated for a test part is that of its last item once the
    /// part has ended.
    #[test]
    fn the_number_of_a_question_never_changes(
        test in 0usize..TEST_COUNT,
        is_nonlinear in any::<bool>(),
        steps in prop::collection::vec((step(), 0u32..120_000), 0..30),
        seed in any::<u64>(),
    ) {
        let mut content = content_of(test, is_nonlinear);
        let times = timestamps(&steps.iter().map(|(_, gap)| *gap).collect::<Vec<_>>());
        let mut session = session_of(test, &content, seed);
        let mut stated: BTreeMap<ItemKey, usize> = BTreeMap::new();
        let mut last_of_part = BTreeMap::new();
        for ((step, _), at) in steps.iter().zip(&times) {
            let numbers = session.question_numbers(&content);
            let given: BTreeMap<ItemKey, usize> = plan(&session, &content)
                .into_iter()
                .zip(numbers)
                .filter_map(|(key, number)| Some((key, *number?.start())))
                .collect();
            for (key, number) in &stated {
                prop_assert_eq!(given.get(key), Some(number), "{}", key);
            }
            let mut counted: Vec<usize> = given.values().copied().collect();
            counted.sort_unstable();
            prop_assert_eq!(counted, (1..=given.len()).collect::<Vec<_>>());
            if let Some(position) = session.position(&content) {
                prop_assert!(given.contains_key(position.key), "{} has a number", position.key);
                if let Some(last) = session.last_question_number(&content) {
                    let before = last_of_part.insert(position.test_part.clone(), last);
                    prop_assert!(before.is_none_or(|before| before == last));
                }
            }
            for (part, last) in &last_of_part {
                let in_part = given.iter().filter(|(key, _)| {
                    part_of(&content, &key.reference) == Some(part)
                });
                let greatest = in_part.map(|(_, number)| *number).max();
                if session.test_part() != part || session.state() == TestState::Closed {
                    prop_assert_eq!(greatest, Some(*last), "{}", part);
                }
            }
            stated = given;
            let _accepted = apply_to_test(&mut session, &mut content, step, *at);
        }
    }

    /// qti/test-processing#Restore mid-test
    /// qti/test-processing#Submission of a session restored with some items
    /// qti/test-processing#Input needing an item not restored
    #[test]
    fn a_test_session_restored_with_the_items_each_input_needs_continues_identically(
        test in 0usize..TEST_COUNT,
        is_nonlinear in any::<bool>(),
        steps in prop::collection::vec((step(), 0u32..120_000), 0..30),
        seed in any::<u64>(),
    ) {
        let base = content_of(test, is_nonlinear);
        let times = timestamps(&steps.iter().map(|(_, gap)| *gap).collect::<Vec<_>>());
        let mut original_content = base.clone();
        let mut content = base;
        let mut original = session_of(test, &content, seed);
        let mut stored = stored_session(&original.save());
        for ((step, _), at) in steps.iter().zip(&times) {
            let _accepted = apply_to_test(&mut original, &mut original_content, step, *at);
            // As a caller does: restore the items the input needs, with the
            // plan, and every item when the session rejects the input for
            // lacking one; then store the parts the input left.
            let mut every = TestSession::restore(&content, &stored, Restored::All)
                .expect("a saved session restores");
            let keys = plan(&every, &content);
            let some = held(&stored, &needed(&every, &content, step));
            let mut restored = TestSession::restore(&content, &some, Restored::Held(&keys))
                .expect("a saved session restores with some of its items");
            let before = restored.clone();
            if let Err(TestInputError::NotRestored(_)) = apply_to_test(&mut restored, &mut content, step, *at) {
                prop_assert_eq!(&restored, &before);
                let named = matches!(
                    step,
                    Step::Next | Step::Previous | Step::To(_) | Step::Submit | Step::Resume
                );
                let elapsed = every.next_expiry(&content).is_some_and(|expiry| expiry <= *at);
                prop_assert!(!named || elapsed, "{:?} names the items it needs", step);
                let _accepted = apply_to_test(&mut every, &mut content, step, *at);
                stored = stored_session(&every.save());
            } else {
                let changed = stored_session(&restored.save());
                stored.test = changed.test;
                stored.items.extend(changed.items);
            }
        }
        let mut resumed = TestSession::restore(&content, &stored, Restored::All)
            .expect("the parts stored restore");
        prop_assert_eq!(original.save().items, resumed.save().items);
        // Outcome processing that waits has run by the end of the test.
        if content.outcomes_wait() {
            let end = times.last().copied().unwrap_or(at(0));
            prop_assert_eq!(
                original.terminate(&original_content, end),
                resumed.terminate(&content, end)
            );
        }
        prop_assert_eq!(original, resumed);
    }

    /// qti/test-processing#Restore mid-test
    /// qti/test-processing#Input needing an item not restored
    #[test]
    fn a_test_session_restored_with_only_its_items_takes_their_inputs_identically(
        test in 0usize..TEST_COUNT,
        is_nonlinear in any::<bool>(),
        steps in prop::collection::vec((step(), 0u32..120_000), 0..30),
        seed in any::<u64>(),
    ) {
        let base = content_of(test, is_nonlinear);
        let times = timestamps(&steps.iter().map(|(_, gap)| *gap).collect::<Vec<_>>());
        let mut original_content = base.clone();
        let mut content = base;
        let mut original = session_of(test, &content, seed);
        let mut stored = stored_session(&original.save());
        for ((step, _), at) in steps.iter().zip(&times) {
            let _accepted = apply_to_test(&mut original, &mut original_content, step, *at);
            // As a caller does: restore the items an input to them needs
            // without the plan, and every item, with it, for another input
            // and for one the session rejects for lacking them.
            let mut every = TestSession::restore(&content, &stored, Restored::All)
                .expect("a saved session restores");
            let some = held(&stored, &needed(&every, &content, step));
            let mut restored = TestSession::restore_items(&content, &some)
                .expect("a saved session restores with only some of its items");
            let before = restored.clone();
            match apply_to_items(&mut restored, &content, step, *at) {
                Some(Err(TestInputError::PlanNotRestored)) => {
                    prop_assert_eq!(&restored, &before);
                    let _accepted = apply_to_test(&mut every, &mut content, step, *at);
                    stored = stored_session(&every.save());
                }
                Some(_) => {
                    let changed = stored_session(&restored.save());
                    stored.test = changed.test;
                    stored.items.extend(changed.items);
                }
                None => {
                    let _accepted = apply_to_test(&mut every, &mut content, step, *at);
                    stored = stored_session(&every.save());
                }
            }
        }
        let resumed = TestSession::restore(&content, &stored, Restored::All)
            .expect("the parts stored restore");
        prop_assert_eq!(original, resumed);
    }

    /// Of what the termination leaves, only the questions it still gives are
    /// not read from the saved walk. That no time was spent in a unit is
    /// recorded by one and not by the other, which read alike.
    ///
    /// qti/test-processing#Open session with its test parts out of order
    #[test]
    fn a_session_restored_as_ended_is_as_its_termination_leaves_it(
        test in 0usize..TEST_COUNT,
        is_nonlinear in any::<bool>(),
        steps in prop::collection::vec((step(), 0u32..120_000), 0..30),
        seed in any::<u64>(),
    ) {
        let mut content = content_of(test, is_nonlinear);
        let times = timestamps(&steps.iter().map(|(_, gap)| *gap).collect::<Vec<_>>());
        let mut session = session_of(test, &content, seed);
        for ((step, _), at) in steps.iter().zip(&times) {
            let _accepted = apply_to_test(&mut session, &mut content, step, *at);
        }
        let saved = stored_session(&session.save());
        // Where the clock stands still, any moment ends the session alike.
        let clock = saved.test["state"]["clock"].as_i64().unwrap_or(0);
        let last_input = Timestamp::from_unix_milliseconds(clock);
        if session.terminate(&content, last_input).is_ok() {
            let (ended, lost) = TestSession::restore_ended(&content, &saved)
                .expect("a session that restores restores as ended");
            prop_assert!(lost.is_empty(), "{:?}", lost);
            let left = |session: &TestSession| {
                let mut saved = session.save();
                let _given = saved.test["state"]["given"].take();
                let mut spent = saved.test["state"]["durationMilliseconds"].take();
                if let Some(units) = spent.as_object_mut() {
                    units.retain(|_, milliseconds| *milliseconds != 0);
                }
                (saved, spent.as_object().cloned().unwrap_or_default())
            };
            prop_assert_eq!(left(&ended), left(&session));
        }
    }

    #[test]
    fn an_item_session_restored_at_any_point_continues_identically(
        steps in prop::collection::vec((step(), 0u32..120_000), 0..12),
        split in 0usize..12,
        seed in any::<u64>(),
    ) {
        let content = individual();
        let item = content
            .item(&Identifier::from_static("I1"))
            .expect("the test has I1");
        let times = timestamps(&steps.iter().map(|(_, gap)| *gap).collect::<Vec<_>>());
        let split = split.min(steps.len());

        let mut original = ItemSession::new(item, seed);
        for ((step, _), at) in steps.iter().zip(&times) {
            apply_to_item(&mut original, item, step, *at);
        }
        let mut resumed = ItemSession::new(item, seed);
        for ((step, _), at) in steps[..split].iter().zip(&times) {
            apply_to_item(&mut resumed, item, step, *at);
        }
        let mut resumed = ItemSession::restore(item, &stored(&resumed.save()))
            .expect("a saved session restores");
        for ((step, _), at) in steps[split..].iter().zip(&times[split..]) {
            apply_to_item(&mut resumed, item, step, *at);
        }
        prop_assert_eq!(original, resumed);
    }
}
