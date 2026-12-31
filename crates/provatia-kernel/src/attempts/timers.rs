//! The time an attempt has left: the remaining time of each active timed
//! unit, which every response to the candidate carries, kept in the
//! attempt record with each unit's title and visibility so that following
//! the attempt restores no session.

use std::time::Duration;

use provatia_qti::Identifier;
use provatia_qti_runtime::{
    ItemState, Plan, TestContent, TestSession, TestState, TimedUnitKind as RuntimeUnitKind,
    Timestamp,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::status::part_number;
use crate::api::problem::ApiError;
use crate::timestamps::timestamp;

/// The version of the stored form of [`Timers`].
const FORM_VERSION: u32 = 1;

/// The time left in an active timed unit.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub(crate) struct RemainingTime {
    /// What the unit is: the end of the test ends the attempt, and that of a
    /// test part, or of a section or an item in one navigated in linear mode,
    /// moves the candidate on, or ends the attempt where nothing follows.
    /// Elsewhere the candidate stays at the closed item.
    unit: TimedUnitKind,
    /// The unit's QTI identifier: that of the test, the current test part,
    /// a section holding the current item, or its item reference.
    #[schema(value_type = String)]
    identifier: Identifier,
    /// The unit's title: the test's, the test part's where it declares one,
    /// the section's, and for an item reference that of the item it
    /// references, which the candidate is not told, since it may tell the
    /// answer.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    title: Option<String>,
    /// The place of a test part among those of the test, counted from 1, by
    /// which a candidate knows one that declares no title; no other unit has
    /// one.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, minimum = 1)]
    number: Option<usize>,
    /// The seconds left, to the millisecond, before the unit's maximum time
    /// elapses.
    #[schema(minimum = 0)]
    seconds: f64,
    /// Whether the time runs. It stands still while the attempt is suspended
    /// or awaits the opening of a test part; while it awaits a stage, but for
    /// that of a scheduled test part; and in an item that is not open.
    running: bool,
}

provatia_api::named_values! {
    /// The kinds of timed unit.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) enum TimedUnitKind("a kind of timed unit", "The kinds of timed unit.") {
        Test = "test",
        TestPart = "test_part",
        Section = "section",
        Item = "item",
    }
}

impl From<RuntimeUnitKind> for TimedUnitKind {
    fn from(kind: RuntimeUnitKind) -> Self {
        match kind {
            RuntimeUnitKind::Test => Self::Test,
            RuntimeUnitKind::TestPart => Self::TestPart,
            RuntimeUnitKind::Section => Self::Section,
            RuntimeUnitKind::Item => Self::Item,
        }
    }
}

/// The timers of an attempt's active timed units: the test, the current
/// test part, the sections holding the current item, outermost first, and
/// its item reference, in that order, where a maximum time applies, until
/// the test ends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Timers {
    units: Vec<UnitTimer>,
    /// The time until the time limits of the test and of its test parts have
    /// ended the attempt, as [`TestSession::latest_end`] has it; `None` where
    /// they need not end it.
    until_ended: Option<Timer>,
}

impl Timers {
    /// The timers of `session` of `content` at `at`. The timers of the
    /// test, its part, and its sections run while the candidate takes the
    /// test, a scheduled part's also while a stage is awaited, and the
    /// item's while its attempt is open.
    pub(super) fn of<P: Plan>(
        session: &TestSession<P>,
        content: &TestContent,
        at: OffsetDateTime,
    ) -> Self {
        if session.state() == TestState::Closed {
            return Self {
                units: Vec::new(),
                until_ended: None,
            };
        }
        let taking = session.state() == TestState::Interacting;
        // While a stage is awaited, the only maximum time that elapses is
        // that of a scheduled part.
        let part_running = taking
            || session.state() == TestState::AwaitingStage
                && session.next_expiry(content).is_some();
        let now = timestamp(at);
        let item_running = session
            .position(content)
            .and_then(|position| session.item_session(content, position.key))
            .is_some_and(|item| item.state() == ItemState::Interacting);
        // The opening of a test part comes nearer while it is awaited.
        let nears_end = taking || session.state() == TestState::AwaitingOpening;
        let until_ended = session
            .latest_end(content, now)
            .map(|end| Timer::until(end, now, nears_end));
        let units = session
            .timed_units(content, now)
            .into_iter()
            .filter_map(|unit| {
                let left = unit.remaining?;
                let running = match unit.kind {
                    RuntimeUnitKind::Test | RuntimeUnitKind::Section => taking,
                    RuntimeUnitKind::TestPart => part_running,
                    RuntimeUnitKind::Item => item_running,
                };
                let timer = Timer::until(after(now, left), now, running);
                let number = (unit.kind == RuntimeUnitKind::TestPart)
                    .then(|| part_number(content, &unit.identifier));
                Some(UnitTimer {
                    kind: unit.kind.into(),
                    unit: unit.identifier,
                    title: unit.title.map(str::to_owned),
                    number,
                    visible: unit.visible,
                    timer,
                })
            })
            .collect();
        Self { units, until_ended }
    }

    /// Whether `ends_at` comes before the time limits of the test and of its
    /// test parts can have ended the attempt, were it to run on from `now`
    /// without a stop.
    pub(super) fn outlast(&self, ends_at: OffsetDateTime, now: OffsetDateTime) -> bool {
        let now = timestamp(now);
        self.until_ended
            .is_none_or(|timer| timestamp(ends_at).since(now) < timer.left_at(now))
    }

    /// The time left at `now` in each unit, those the candidate does not
    /// see included.
    pub(super) fn remaining_at(&self, now: OffsetDateTime) -> Vec<RemainingTime> {
        self.units
            .iter()
            .map(|timer| timer.remaining_at(timestamp(now)))
            .collect()
    }

    /// The time left at `now` in each unit the candidate sees, which leaves
    /// out a section whose `visible` is false, and the title of an item, which
    /// may tell the answer.
    pub(super) fn shown_at(&self, now: OffsetDateTime) -> Vec<RemainingTime> {
        self.units
            .iter()
            .filter(|timer| timer.visible)
            .map(|timer| {
                let mut shown = timer.remaining_at(timestamp(now));
                if timer.kind == TimedUnitKind::Item {
                    shown.title = None;
                }
                shown
            })
            .collect()
    }

    /// The timers in their stored form, which carries its version.
    pub(super) fn stored(&self) -> Value {
        let form = StoredTimers {
            version: FORM_VERSION,
            timers: self
                .units
                .iter()
                .map(|timer| StoredUnit {
                    kind: timer.kind,
                    unit: timer.unit.clone(),
                    title: timer.title.clone(),
                    number: timer.number,
                    visible: timer.visible,
                    timer: timer.timer.into(),
                })
                .collect(),
            until_ended: self.until_ended.map(StoredTimer::from),
        };
        serde_json::to_value(form).expect("timers serialise")
    }

    /// The timers `stored` holds in their stored form.
    ///
    /// # Errors
    ///
    /// Returns a 500 problem when `stored` is not a form of this version.
    pub(super) fn from_stored(stored: Value) -> Result<Self, ApiError> {
        let unusable = || ApiError::unusable_stored("attempt", "its timers are not in their form");
        let form: StoredTimers = serde_json::from_value(stored).map_err(|_| unusable())?;
        if form.version != FORM_VERSION {
            return Err(unusable());
        }
        let units = form
            .timers
            .into_iter()
            .map(|stored| UnitTimer {
                kind: stored.kind,
                unit: stored.unit,
                title: stored.title,
                number: stored.number,
                visible: stored.visible,
                timer: stored.timer.into(),
            })
            .collect();
        Ok(Self {
            units,
            until_ended: form.until_ended.map(Timer::from),
        })
    }
}

/// The timer of one timed unit, with what names the unit.
#[derive(Debug, Clone, PartialEq, Eq)]
struct UnitTimer {
    kind: TimedUnitKind,
    /// The unit's QTI identifier.
    unit: Identifier,
    /// The unit's title, where it has one.
    title: Option<String>,
    /// The place of a test part in the test, counted from 1.
    number: Option<usize>,
    /// Whether the candidate sees the unit.
    visible: bool,
    timer: Timer,
}

impl UnitTimer {
    /// The time left in the unit at `now`, to the millisecond.
    fn remaining_at(&self, now: Timestamp) -> RemainingTime {
        RemainingTime {
            unit: self.kind,
            identifier: self.unit.clone(),
            title: self.title.clone(),
            number: self.number,
            seconds: Duration::from_millis(milliseconds(self.timer.left_at(now))).as_secs_f64(),
            running: matches!(self.timer, Timer::Running { .. }),
        }
    }
}

/// The timer of one timed unit, or of the attempt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Timer {
    /// Running: the unit's maximum time elapses at this moment, which may
    /// lie past the latest an `OffsetDateTime` holds.
    Running { elapses_at: Timestamp },
    /// Standing still with this time left.
    Stopped { remaining: Duration },
}

impl Timer {
    /// The timer that elapses at `end`, as seen at `now`, or that has the time
    /// until then left unless it is `running`.
    fn until(end: Timestamp, now: Timestamp, running: bool) -> Self {
        if running {
            Self::Running { elapses_at: end }
        } else {
            Self::Stopped {
                remaining: end.since(now),
            }
        }
    }

    /// The time left at `now`.
    fn left_at(self, now: Timestamp) -> Duration {
        match self {
            Self::Running { elapses_at } => elapses_at.since(now),
            Self::Stopped { remaining } => remaining,
        }
    }
}

/// The timers of an attempt as stored, in the order of their units.
#[derive(Serialize, Deserialize)]
struct StoredTimers {
    version: u32,
    timers: Vec<StoredUnit>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    until_ended: Option<StoredTimer>,
}

/// The timer of one unit as stored, with the unit's kind, identifier,
/// title, number, and visibility.
#[derive(Serialize, Deserialize)]
struct StoredUnit {
    kind: TimedUnitKind,
    unit: Identifier,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    number: Option<usize>,
    visible: bool,
    #[serde(flatten)]
    timer: StoredTimer,
}

/// One timer as stored.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum StoredTimer {
    /// Running, its unit's maximum time elapsing at this moment, in
    /// milliseconds since the Unix epoch.
    #[serde(rename = "elapses_at_milliseconds")]
    ElapsesAt(Timestamp),
    /// Standing still, with this many milliseconds left.
    #[serde(rename = "remaining_milliseconds")]
    Remaining(u64),
}

impl From<Timer> for StoredTimer {
    fn from(timer: Timer) -> Self {
        match timer {
            Timer::Running { elapses_at } => Self::ElapsesAt(elapses_at),
            Timer::Stopped { remaining } => Self::Remaining(milliseconds(remaining)),
        }
    }
}

impl From<StoredTimer> for Timer {
    fn from(stored: StoredTimer) -> Self {
        match stored {
            StoredTimer::ElapsesAt(elapses_at) => Self::Running { elapses_at },
            StoredTimer::Remaining(milliseconds) => Self::Stopped {
                remaining: Duration::from_millis(milliseconds),
            },
        }
    }
}

/// The seconds from `now` until `end`, to the millisecond, 0 once `end`
/// has passed.
pub(super) fn seconds_until(end: OffsetDateTime, now: OffsetDateTime) -> f64 {
    let left = Duration::try_from(end - now).unwrap_or(Duration::ZERO);
    Duration::from_millis(milliseconds(left)).as_secs_f64()
}

/// The time `left` after `now`, or the latest a timestamp holds when that is
/// earlier.
fn after(now: Timestamp, left: Duration) -> Timestamp {
    let since_epoch = now.since(Timestamp::from_unix_milliseconds(0));
    let milliseconds = milliseconds(since_epoch.saturating_add(left));
    Timestamp::from_unix_milliseconds(i64::try_from(milliseconds).unwrap_or(i64::MAX))
}

/// `duration` in whole milliseconds, the precision of the runtime's time.
fn milliseconds(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// The timers of a test titled "The planets", running 20 minutes from `at`,
    /// of its second part, untitled, running 15 minutes, of its invisible
    /// section `hidden`, running 10 minutes, and of the reference `I1` to an
    /// item titled "Red planet", stopped with 90.5 seconds left. The test's time
    /// ends the attempt.
    fn planets(at: OffsetDateTime) -> Timers {
        let units = vec![
            UnitTimer {
                kind: TimedUnitKind::Test,
                unit: Identifier::from_static("planets"),
                title: Some("The planets".to_owned()),
                number: None,
                visible: true,
                timer: Timer::Running {
                    elapses_at: timestamp(at + time::Duration::minutes(20)),
                },
            },
            UnitTimer {
                kind: TimedUnitKind::TestPart,
                unit: Identifier::from_static("P2"),
                title: None,
                number: Some(2),
                visible: true,
                timer: Timer::Running {
                    elapses_at: timestamp(at + time::Duration::minutes(15)),
                },
            },
            UnitTimer {
                kind: TimedUnitKind::Section,
                unit: Identifier::from_static("hidden"),
                title: Some("Hidden".to_owned()),
                number: None,
                visible: false,
                timer: Timer::Running {
                    elapses_at: timestamp(at + time::Duration::minutes(10)),
                },
            },
            UnitTimer {
                kind: TimedUnitKind::Item,
                unit: Identifier::from_static("I1"),
                title: Some("Red planet".to_owned()),
                number: None,
                visible: true,
                timer: Timer::Stopped {
                    remaining: Duration::from_millis(90_500),
                },
            },
        ];
        Timers {
            units,
            until_ended: Some(Timer::Running {
                elapses_at: timestamp(at + time::Duration::minutes(20)),
            }),
        }
    }

    fn remaining(
        unit: TimedUnitKind,
        identifier: &'static str,
        title: &str,
        (seconds, running): (f64, bool),
    ) -> RemainingTime {
        RemainingTime {
            unit,
            identifier: Identifier::from_static(identifier),
            title: Some(title.to_owned()),
            number: None,
            seconds,
            running,
        }
    }

    /// The time left in the untitled second part of [`planets`].
    fn second_part(seconds: f64) -> RemainingTime {
        RemainingTime {
            title: None,
            number: Some(2),
            ..remaining(TimedUnitKind::TestPart, "P2", "", (seconds, true))
        }
    }

    #[test]
    fn timers_are_stored_in_version_1_of_their_form() {
        let at = OffsetDateTime::from_unix_timestamp(1_767_603_600).expect("a time");
        let timers = planets(at);
        let stored = timers.stored();
        assert_eq!(
            stored,
            json!({
                "version": 1,
                "timers": [
                    {
                        "kind": "test",
                        "unit": "planets",
                        "title": "The planets",
                        "visible": true,
                        "elapses_at_milliseconds": 1_767_604_800_000_i64
                    },
                    {
                        "kind": "test_part",
                        "unit": "P2",
                        "number": 2,
                        "visible": true,
                        "elapses_at_milliseconds": 1_767_604_500_000_i64
                    },
                    {
                        "kind": "section",
                        "unit": "hidden",
                        "title": "Hidden",
                        "visible": false,
                        "elapses_at_milliseconds": 1_767_604_200_000_i64
                    },
                    {
                        "kind": "item",
                        "unit": "I1",
                        "title": "Red planet",
                        "visible": true,
                        "remaining_milliseconds": 90_500
                    }
                ],
                "until_ended": { "elapses_at_milliseconds": 1_767_604_800_000_i64 }
            })
        );
        assert_eq!(Timers::from_stored(stored).expect("the form reads"), timers);
    }

    #[test]
    fn timers_stored_in_another_version_of_their_form_are_refused() {
        assert!(Timers::from_stored(json!({ "version": 2, "timers": [] })).is_err());
    }

    #[test]
    fn a_time_beyond_the_latest_timestamp_is_the_latest_timestamp() {
        let now = Timestamp::from_unix_milliseconds(1_767_603_600_000);
        assert_eq!(
            after(now, Duration::from_millis(1_500)),
            Timestamp::from_unix_milliseconds(1_767_603_601_500)
        );
        assert_eq!(
            after(now, Duration::MAX),
            Timestamp::from_unix_milliseconds(i64::MAX)
        );
    }

    #[test]
    fn a_running_timer_counts_down_and_a_stopped_one_stands_still() {
        let at = OffsetDateTime::from_unix_timestamp(1_767_603_600).expect("a time");
        let timers = planets(at);
        let later = at + time::Duration::minutes(5);
        assert_eq!(
            timers.remaining_at(later),
            [
                remaining(TimedUnitKind::Test, "planets", "The planets", (900.0, true)),
                second_part(600.0),
                remaining(TimedUnitKind::Section, "hidden", "Hidden", (300.0, true)),
                remaining(TimedUnitKind::Item, "I1", "Red planet", (90.5, false)),
            ]
        );
        assert_eq!(
            timers.remaining_at(at + time::Duration::hours(1))[0].seconds,
            0.0,
            "an elapsed timer has no time left"
        );
    }

    /// kernel/candidate-session#End weeks after the time limits of the test parts
    #[test]
    fn timers_outlast_an_end_that_comes_before_they_end_the_attempt() {
        let at = OffsetDateTime::from_unix_timestamp(1_767_603_600).expect("a time");
        let minutes = |minutes| at + time::Duration::minutes(minutes);
        let running = planets(at);
        assert!(running.outlast(minutes(19), at));
        assert!(!running.outlast(minutes(20), at));
        assert!(!running.outlast(minutes(20), minutes(5)));
        let stopped = Timers {
            until_ended: Some(Timer::Stopped {
                remaining: Duration::from_mins(20),
            }),
            ..planets(at)
        };
        assert!(!stopped.outlast(minutes(24), minutes(4)));
        assert!(stopped.outlast(minutes(24), minutes(5)));
        let unlimited = Timers {
            until_ended: None,
            ..planets(at)
        };
        assert!(unlimited.outlast(minutes(50_000), at));
    }

    #[test]
    fn the_candidate_is_shown_no_invisible_section_and_no_title_of_an_item() {
        let at = OffsetDateTime::from_unix_timestamp(1_767_603_600).expect("a time");
        let item = RemainingTime {
            title: None,
            ..remaining(TimedUnitKind::Item, "I1", "Red planet", (90.5, false))
        };
        assert_eq!(
            planets(at).shown_at(at),
            [
                remaining(
                    TimedUnitKind::Test,
                    "planets",
                    "The planets",
                    (1_200.0, true)
                ),
                second_part(900.0),
                item,
            ]
        );
    }
}
