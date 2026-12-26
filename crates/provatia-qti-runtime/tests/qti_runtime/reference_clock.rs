//! The time of a session beside a second computation of it: a clock that
//! goes on one second at a time and applies the sentences of the specs at
//! each, where the runtime computes with intervals. Any order of moves,
//! suspensions, stages, and grants leaves both with the same position, the
//! same time left in every unit, and the same next end.

use std::time::Duration;

use proptest::prelude::*;
use provatia_qti::Identifier;
use provatia_qti::pnp::{AdditionalTime, TimeMultiplier};
use provatia_qti_runtime::{
    Move, PartWindow, Restored, StageOutcomes, TestContent, TestSession, TestSetup, TestState,
};

use crate::support::{
    adaptive_section, at, constant, item_ref, key, points, rule, section, standing, stored_session,
    test_part,
};

/// What a candidate or a client does at a moment.
#[derive(Debug, Clone)]
enum Act {
    Next,
    EndPart,
    Suspend,
    Resume,
    /// Seconds granted to a timed unit.
    Grant(&'static str, i64),
    /// The CAT engine's answer to the call for the next stage of `A1`.
    Stage,
}

/// The acts of a session, each some seconds after the one before.
fn acts(units: &'static [&'static str]) -> impl Strategy<Value = Vec<(i64, Act)>> {
    let act = prop_oneof![
        2 => Just(Act::Next),
        1 => Just(Act::EndPart),
        2 => Just(Act::Suspend),
        3 => Just(Act::Resume),
        3 => Just(Act::Stage),
        2 => (prop::sample::select(units), 1i64..600)
            .prop_map(|(unit, seconds)| Act::Grant(unit, seconds)),
    ];
    prop::collection::vec((0i64..500, act), 0..14)
}

/// Gives `act` to `session` at `second`, and returns whether it takes it.
fn apply(session: &mut TestSession, content: &TestContent, second: i64, act: &Act) -> bool {
    let moment = at(second * 1_000);
    match act {
        Act::Next => session.navigate(content, moment, Move::Next),
        Act::EndPart => session.end_test_part(content, moment),
        Act::Suspend => session.suspend(content, moment),
        Act::Resume => session.resume(content, moment),
        Act::Grant(unit, seconds) => session.grant_time(
            content,
            moment,
            &Identifier::from_static(unit),
            Duration::from_secs(seconds.unsigned_abs()),
        ),
        Act::Stage => {
            let given = usize::from(session.position_of(&key("I1")).is_some())
                + usize::from(session.position_of(&key("I2")).is_some());
            let items: Vec<Identifier> = ["I1", "I2"]
                .get(given)
                .map(|item| Identifier::from_static(item))
                .into_iter()
                .collect();
            let section = Identifier::from_static("A1");
            session.stage(content, moment, &section, &items, StageOutcomes::default())
        }
    }
    .is_ok()
}

/// The seconds left in `unit` of `session` at `second`, where the candidate
/// is in it and it has a maximum time.
fn left(
    session: &TestSession,
    content: &TestContent,
    second: i64,
    unit: &'static str,
) -> Option<i64> {
    session
        .remaining(content, at(second * 1_000))
        .get(&Identifier::from_static(unit))
        .copied()
        .flatten()
        .map(|left| i64::try_from(left.as_millis()).expect("a short time"))
        .map(|milliseconds| {
            assert_eq!(milliseconds % 1_000, 0, "every time given is whole seconds");
            milliseconds / 1_000
        })
}

/// The parts of a schedule, with the places a candidate comes to in each in
/// turn: none in one that its pre-condition skips.
type Parts = Vec<(&'static str, &'static [&'static str])>;

/// The places of `math`, a section of two items, or an adaptive section whose
/// engine gives a stage of each and then one of none: before each, the
/// candidate waits at `A1`.
const MATH: [&[&str]; 2] = [&["I1", "I2"], &["A1", "I1", "A1", "I2", "A1"]];

/// The test of the parts `math`, adaptive when `is_adaptive`, `science`, when
/// `has_skipped`, whose pre-condition is false, and `english`; and the places
/// of each.
fn scheduled_parts(is_adaptive: bool, has_skipped: bool) -> (TestContent, Parts) {
    let linear = ["linear", "individual"];
    let held = item_ref("I1", "") + &item_ref("I2", "");
    let math = if is_adaptive {
        adaptive_section("A1", "", &held)
    } else {
        section("S1", &held)
    };
    let never = rule("qti-pre-condition", "", &constant("boolean", "false"));
    let written: [(_, String, Option<&[&str]>); 3] = [
        ("math", math, Some(MATH[usize::from(is_adaptive)])),
        (
            "science",
            never + &section("S3", &item_ref("I4", "")),
            has_skipped.then_some(&[]),
        ),
        ("english", section("S2", &item_ref("I3", "")), Some(&["I3"])),
    ];
    let mut content = Vec::new();
    let mut parts = Vec::new();
    for (part, held, places) in written {
        if let Some(places) = places {
            content.push(test_part(part, linear, &held));
            parts.push((part, places));
        }
    }
    (points(&content), parts)
}

/// Where the clock of a schedule has a candidate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    /// Waiting for the part to open.
    Awaiting(usize),
    /// At an item of the part, which closes at the second given, or past the
    /// last, which the candidate leaves once resumed.
    In {
        part: usize,
        item: usize,
        closes: i64,
    },
    Ended,
}

/// The clock of a delivery with a `part_schedule`
/// (`specs/kernel/candidate-session`): each part's opening and close, the
/// seconds its additional time and grants add, and the place of a candidate.
#[derive(Debug, Clone)]
struct ScheduleClock {
    parts: Parts,
    windows: Vec<(i64, i64)>,
    added: Vec<i64>,
    now: i64,
    suspended: bool,
    place: Place,
}

impl ScheduleClock {
    fn started(parts: Parts, windows: Vec<(i64, i64)>, added: Vec<i64>, now: i64) -> Self {
        let mut clock = Self {
            parts,
            windows,
            added,
            now,
            suspended: false,
            place: Place::Ended,
        };
        let started = clock.windows.iter().position(|&(_, closes)| now < closes);
        clock.come_to(started.unwrap_or(clock.windows.len()));
        // "Attempt started after a test part opened": no time is added.
        if let Place::In { part, closes, .. } = &mut clock.place
            && Some(*part) == started
        {
            *closes = clock.windows[*part].1 + clock.added[*part];
        }
        clock
    }

    /// The candidate comes to `part`: they pass one whose pre-condition skips
    /// it, wait until another opens, and have the whole of its time where
    /// something held them past its opening.
    fn come_to(&mut self, part: usize) {
        self.place = match self.windows.get(part) {
            None => Place::Ended,
            Some(_) if self.parts[part].1.is_empty() => return self.come_to(part + 1),
            Some(&(opens, _)) if self.now < opens => Place::Awaiting(part),
            Some(&(opens, closes)) => Place::In {
                part,
                item: 0,
                closes: closes + (self.now - opens) + self.added[part],
            },
        };
    }

    /// What is due at this second.
    fn settle(&mut self) {
        while !self.suspended {
            match self.place {
                Place::Awaiting(part) if self.now >= self.windows[part].0 => self.come_to(part),
                Place::In { part, closes, .. } if self.now >= closes => self.come_to(part + 1),
                _ => break,
            }
        }
    }

    fn pass(&mut self, seconds: i64) {
        for _ in 0..seconds {
            self.now += 1;
            if let (true, Place::In { closes, .. }) = (self.suspended, &mut self.place) {
                *closes += 1;
            }
            self.settle();
        }
    }

    fn act(&mut self, act: &Act) {
        if self.place == Place::Ended {
            return;
        }
        match (act, &mut self.place) {
            (Act::Suspend, _) => self.suspended = true,
            (Act::Resume, Place::In { part, item, .. }) if *item == self.parts[*part].1.len() => {
                let next = *part + 1;
                self.suspended = false;
                self.come_to(next);
            }
            (Act::Resume, _) => {
                self.suspended = false;
                self.settle();
            }
            // A stage that comes while the session is suspended is taken, and
            // presented once it resumes.
            (Act::Stage, Place::In { part, item, .. })
                if self.parts[*part].1.get(*item) == Some(&"A1") =>
            {
                *item += 1;
                if *item == self.parts[*part].1.len() && !self.suspended {
                    let next = *part + 1;
                    self.come_to(next);
                }
            }
            (Act::Grant(unit, seconds), place) => {
                let granted = self
                    .parts
                    .iter()
                    .position(|(part, _)| part == unit)
                    .expect("a part");
                match place {
                    Place::In { part, closes, .. } if *part == granted => *closes += seconds,
                    Place::In { part, .. } | Place::Awaiting(part) if *part <= granted => {
                        self.added[granted] += seconds;
                    }
                    _ => {}
                }
            }
            (Act::Next | Act::EndPart, Place::In { part, item, .. })
                if self.parts[*part].1.get(*item) == Some(&"A1") => {}
            (Act::Next, Place::In { part, item, .. }) if !self.suspended => {
                if *item + 1 < self.parts[*part].1.len() {
                    *item += 1;
                } else {
                    let next = *part + 1;
                    self.come_to(next);
                }
            }
            (Act::EndPart, Place::In { part, .. }) if !self.suspended => {
                let next = *part + 1;
                self.come_to(next);
            }
            (Act::Next | Act::EndPart | Act::Stage, _) => {}
        }
    }
}

proptest! {
    /// kernel/candidate-session#Part ended before the next opens
    /// kernel/candidate-session#Suspended across the close
    /// kernel/candidate-session#Next part after additional time
    /// kernel/candidate-session#Next part after a gap in the schedule
    #[test]
    fn a_schedule_runs_as_a_clock_of_single_seconds_runs_it(
        spans in prop::array::uniform3((0i64..8, 1i64..15)),
        start in 0i64..2_000,
        additional in prop::sample::select(vec![None, Some(1.25), Some(1.5), Some(2.0)]),
        named in prop::option::of(0i64..900),
        (is_adaptive, has_skipped) in any::<(bool, bool)>(),
        acts in acts(&["math", "english"]),
    ) {
        let (content, parts) = scheduled_parts(is_adaptive, has_skipped);
        // Each part opens some minutes after the one before it closes.
        let mut closed = 0;
        let windows: Vec<(i64, i64)> = parts
            .iter()
            .zip(spans)
            .map(|(_, (gap, length))| {
                let opens = closed + gap * 60;
                closed = opens + length * 60;
                (opens, closed)
            })
            .collect();
        // No attempt starts once the last part has closed.
        let start = start % closed;
        // The multiples are whole quarters, so a share of whole minutes is
        // whole seconds.
        let share = |(opens, closes): (i64, i64)| match additional {
            Some(1.25) => (closes - opens) / 4,
            Some(1.5) => (closes - opens) / 2,
            Some(_) => closes - opens,
            None => 0,
        };
        let mut added: Vec<i64> = windows.iter().map(|window| share(*window)).collect();
        added[0] = named.unwrap_or(added[0]);
        let mut clock = ScheduleClock::started(parts.clone(), windows.clone(), added, start);
        let part_schedule = parts
            .iter()
            .zip(&windows)
            .map(|((part, _), (opens, closes))| {
                let window = PartWindow {
                    opens: at(opens * 1_000),
                    closes: at(closes * 1_000),
                };
                (Identifier::from_static(part), window)
            })
            .collect();
        let setup = TestSetup {
            additional_time: additional.map(|factor| {
                AdditionalTime::Multiplier(TimeMultiplier::new(factor).expect("a multiplier"))
            }),
            unit_additional_time: named
                .map(|seconds| {
                    let added = Duration::from_secs(seconds.unsigned_abs());
                    (Identifier::from_static("math"), added)
                })
                .into_iter()
                .collect(),
            part_schedule,
            ..TestSetup::new(5)
        };
        let mut session = TestSession::with_setup(&content, at(start * 1_000), setup)
            .expect("the setup gives no context");

        // A last wait past every close ends both.
        for (wait, act) in acts.into_iter().chain([(1, Act::Resume), (30_000, Act::Resume)]) {
            clock.pass(wait);
            clock.act(&act);
            session.end_elapsed(&content, at(clock.now * 1_000)).expect("every item is held");
            apply(&mut session, &content, clock.now, &act);
            // The kernel stores the session and reads it back between inputs.
            session = TestSession::restore(&content, &stored_session(&session.save()), Restored::All)
                .expect("the saved session restores");

            match clock.place {
                Place::Ended => prop_assert_eq!(session.state(), TestState::Closed),
                Place::Awaiting(part) => {
                    let (awaited, opens) = session.awaited_opening().expect("a part is awaited");
                    prop_assert_eq!(awaited.as_str(), parts[part].0);
                    prop_assert_eq!(opens, at(windows[part].0 * 1_000));
                }
                Place::In { part, item, closes } => {
                    let (name, items) = parts[part];
                    if let Some(item) = items.get(item) {
                        let place = standing(&session, &content);
                        prop_assert_eq!(place.as_deref(), Some(*item));
                    }
                    prop_assert_eq!(left(&session, &content, clock.now, name), Some(closes - clock.now));
                }
            }
            let due = match clock.place {
                _ if clock.suspended => None,
                Place::Ended => None,
                Place::Awaiting(part) => Some(windows[part].0),
                Place::In { closes, .. } => Some(closes),
            };
            prop_assert_eq!(session.next_expiry(&content), due.map(|second| at(second * 1_000)));
        }
        prop_assert_eq!(session.state(), TestState::Closed);
    }
}

/// The timed units of [`nested`]: the test, its part, and its sections with
/// the items of each.
const SECTIONS: [(&str, &[&str]); 2] = [("S1", &["I1", "I2"]), ("S2", &["I3", "I4"])];

/// The units a grant may name, each at its place in the maxima of a
/// [`UnitClock`].
const UNITS: [&str; 4] = ["test", "P", "S1", "S2"];

/// A test of one linear part of [`SECTIONS`], with the maximum seconds
/// `maxima` of the units of [`UNITS`], in their order.
fn nested(maxima: [Option<i64>; 4]) -> TestContent {
    let limit = |maximum: Option<i64>| {
        maximum.map_or_else(String::new, |seconds| {
            format!(r#"<qti-time-limits max-time="{seconds}"/>"#)
        })
    };
    let sections: String = SECTIONS
        .iter()
        .zip(&maxima[2..])
        .map(|((name, items), maximum)| {
            let items: String = items.iter().map(|item| item_ref(item, "")).collect();
            section(name, &(limit(*maximum) + &items))
        })
        .collect();
    let part = test_part(
        "P",
        ["linear", "individual"],
        &(limit(maxima[1]) + &sections),
    );
    points(&[limit(maxima[0]) + &part])
}

/// The clock of a test of nested maximum times
/// (`specs/qti/test-processing` "Maximum time limits"): the seconds spent in
/// each unit of [`UNITS`], and the item the candidate is at.
#[derive(Debug, Clone)]
struct UnitClock {
    maxima: [Option<i64>; 4],
    spent: [i64; 4],
    now: i64,
    suspended: bool,
    /// The section and the item in it, `None` once the test has ended.
    place: Option<(usize, usize)>,
}

impl UnitClock {
    /// Whether the unit at `unit` in [`UNITS`] holds the candidate.
    fn holds(&self, unit: usize) -> bool {
        self.place
            .is_some_and(|(section, _)| unit < 2 || unit - 2 == section)
    }

    fn settle(&mut self) {
        for unit in 0..UNITS.len() {
            if self.holds(unit)
                && self.maxima[unit].is_some_and(|maximum| self.spent[unit] >= maximum)
            {
                self.place = (unit == 2).then_some((1, 0));
            }
        }
    }

    fn pass(&mut self, seconds: i64) {
        for _ in 0..seconds {
            self.now += 1;
            if self.suspended {
                continue;
            }
            for unit in 0..UNITS.len() {
                self.spent[unit] += i64::from(self.holds(unit));
            }
            self.settle();
        }
    }

    fn act(&mut self, act: &Act) {
        let Some((section, item)) = self.place else {
            return;
        };
        match act {
            Act::Suspend => self.suspended = true,
            Act::Resume => self.suspended = false,
            Act::Grant(unit, seconds) => {
                let unit = UNITS.iter().position(|name| name == unit).expect("a unit");
                if unit < 2 || unit - 2 >= section {
                    self.maxima[unit] = self.maxima[unit].map(|maximum| maximum + seconds);
                }
            }
            Act::EndPart if !self.suspended => self.place = None,
            Act::Next if !self.suspended => {
                self.place = match (section, item) {
                    (section, 0) => Some((section, 1)),
                    (0, _) => Some((1, 0)),
                    _ => None,
                };
            }
            Act::Next | Act::EndPart | Act::Stage => {}
        }
    }
}

fn maximum() -> impl Strategy<Value = Option<i64>> {
    prop::option::weighted(0.7, 1i64..1_500)
}

proptest! {
    /// qti/test-processing#Suspended interval
    /// qti/test-processing#Ten minutes added to a section
    #[test]
    fn nested_maximum_times_run_as_a_clock_of_single_seconds_runs_them(
        maxima in [maximum(), maximum(), maximum(), maximum()],
        acts in acts(&UNITS),
    ) {
        let content = nested(maxima);
        let test = content.test().identifier.clone();
        let mut session = TestSession::new(&content, at(0), 5);
        let mut clock = UnitClock {
            maxima,
            spent: [0; 4],
            now: 0,
            suspended: false,
            place: Some((0, 0)),
        };
        for (wait, act) in acts {
            clock.pass(wait);
            clock.act(&act);
            session.end_elapsed(&content, at(clock.now * 1_000)).expect("every item is held");
            match act {
                Act::Grant("test", seconds) => {
                    let granted = Duration::from_secs(seconds.unsigned_abs());
                    session.grant_time(&content, at(clock.now * 1_000), &test, granted).ok();
                }
                Act::Stage => {}
                act => {
                    apply(&mut session, &content, clock.now, &act);
                }
            }

            let Some((section, item)) = clock.place else {
                prop_assert_eq!(session.state(), TestState::Closed);
                break;
            };
            let place = standing(&session, &content);
            prop_assert_eq!(place.as_deref(), Some(SECTIONS[section].1[item]));
            let remaining = session.remaining(&content, at(clock.now * 1_000));
            let mut soonest = None;
            for unit in (0..UNITS.len()).filter(|unit| clock.holds(*unit)) {
                let expected = clock.maxima[unit].map(|maximum| maximum - clock.spent[unit]);
                let name = if unit == 0 { test.as_str() } else { UNITS[unit] };
                let reported = remaining[&name.parse::<Identifier>().expect("an identifier")]
                    .map(|left| left.as_secs_f64());
                prop_assert_eq!(
                    reported,
                    expected.map(|seconds| Duration::from_secs(seconds.unsigned_abs()).as_secs_f64())
                );
                soonest = soonest.into_iter().chain(expected).min();
            }
            let due = soonest.filter(|_| !clock.suspended).map(|left| at((clock.now + left) * 1_000));
            prop_assert_eq!(session.next_expiry(&content), due);
        }
    }

    /// A clock set back takes no time off what was spent, and counts on
    /// from where it was set: the time spent is the sum of the steps
    /// forward between the inputs accepted.
    #[test]
    fn a_clock_set_back_counts_on_from_where_it_was_set(
        moments in prop::collection::vec(0i64..2_000, 1..12),
    ) {
        let maximum = 1_000_000;
        let content = nested([Some(maximum), None, None, None]);
        let test = content.test().identifier.clone();
        let mut session = TestSession::new(&content, at(0), 5);
        let (mut now, mut spent) = (0, 0);
        for moment in moments {
            session
                .grant_time(&content, at(moment * 1_000), &test, Duration::ZERO)
                .expect("the test runs");
            spent += (moment - now).max(0);
            now = moment;
            let left = session.remaining(&content, at(now * 1_000))[&test];
            prop_assert_eq!(
                left,
                Some(Duration::from_secs((maximum - spent).unsigned_abs()))
            );
        }
    }
}
