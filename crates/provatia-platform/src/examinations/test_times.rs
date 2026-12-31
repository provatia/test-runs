//! How long an attempt at a test may run, by the test parts that its
//! candidate takes and the time added to each (`specs/platform/admission`
//! "Test parts that a candidate takes").

use std::collections::BTreeMap;
use std::time::Duration;

use provatia_kernel_client::ContentDescription;
use provatia_qti::pnp::{AdditionalTime, PnpDocument};
use time::OffsetDateTime;

use super::context::ContextValues;
use super::part_schedule::ScheduledPart;

/// What decides, beside its test, how long an attempt may run.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct TimeTerms {
    /// The values of context variables it starts with, which choose among the
    /// test parts.
    values: ContextValues,
    /// The seconds its entry adds to each timed unit named.
    seconds: BTreeMap<String, u32>,
    /// What its candidate's PNP document adds to the others, if anything.
    additional: Option<AdditionalTime>,
    /// Whether that document grants breaks.
    pub(crate) breaks: bool,
}

impl TimeTerms {
    /// Those of an attempt that starts with `values`, the `seconds` of its
    /// entry, and the PNP document `document`.
    pub(crate) fn new(
        values: ContextValues,
        seconds: BTreeMap<String, u32>,
        document: Option<&PnpDocument>,
    ) -> Self {
        Self {
            values,
            seconds,
            // The kernel starts no attempt with a time it cannot read.
            additional: document
                .and_then(|document| AdditionalTime::declared(document).ok())
                .flatten(),
            breaks: document.is_some_and(PnpDocument::grants_breaks),
        }
    }

    /// These, without additional time and breaks.
    pub(crate) fn usual(&self) -> Self {
        Self::new(self.values.clone(), BTreeMap::new(), None)
    }

    /// `time`, the maximum time of `unit` or how long it is scheduled, as the
    /// kernel extends it: by the seconds that name the unit, or else by the
    /// document's additional time. `None` where that is unlimited.
    fn extended(&self, unit: &str, time: Duration) -> Option<Duration> {
        match (self.seconds.get(unit), self.additional) {
            (Some(added), _) => Some(time.saturating_add(Duration::from_secs((*added).into()))),
            (None, Some(additional)) => additional.adjust(time),
            (None, None) => Some(time),
        }
    }
}

/// The maximum times of a test and of its test parts, and which candidates
/// take each part.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TestTimes {
    /// The test's QTI identifier.
    test: String,
    /// The test's own maximum time, where it has one.
    maximum: Option<Duration>,
    /// Its parts, in order.
    parts: Vec<PartTime>,
}

/// The maximum time of a test part, and which candidates take it.
#[derive(Debug, Clone, PartialEq)]
struct PartTime {
    /// Its QTI identifier.
    part: String,
    /// Its maximum time, where it has one.
    maximum: Option<Duration>,
    /// The context variable whose value names it for a candidate; `None` for
    /// a part that everyone takes.
    chosen_by: Option<String>,
    /// Whether a candidate for whom that has no value takes it.
    presented_unchosen: bool,
}

impl TestTimes {
    /// Those of the test `described`.
    pub(crate) fn of(described: &ContentDescription) -> Self {
        let maximum = |seconds: Option<f64>| Duration::try_from_secs_f64(seconds?).ok();
        let structure = described.structure.as_ref();
        Self {
            test: described.qti_identifier.as_str().to_owned(),
            maximum: structure.and_then(|test| maximum(test.time_limits.maximum_seconds)),
            parts: structure
                .iter()
                .flat_map(|test| &test.parts)
                .map(|part| PartTime {
                    part: part.identifier.as_str().to_owned(),
                    maximum: maximum(part.time_limits.maximum_seconds),
                    chosen_by: part.chosen_by.as_ref().map(|by| by.as_str().to_owned()),
                    presented_unchosen: part.presented_unchosen == Some(true),
                })
                .collect(),
        }
    }

    /// Whether candidates choose among its parts, so that the time of one may
    /// differ from that of another.
    pub(crate) fn has_choice(&self) -> bool {
        self.parts.iter().any(|part| part.chosen_by.is_some())
    }

    /// Whether an attempt with `terms` is presented the test part `part`.
    pub(crate) fn presents(&self, part: &str, terms: &TimeTerms) -> bool {
        self.parts_of(terms).any(|taken| taken.part == part)
    }

    /// The parts that an attempt with `terms` is presented.
    fn parts_of(&self, terms: &TimeTerms) -> impl Iterator<Item = &PartTime> {
        self.parts.iter().filter(|part| {
            let Some(variable) = &part.chosen_by else {
                return true;
            };
            match terms.values.identifiers(variable) {
                Some(mut chosen) => chosen.any(|chosen| chosen == part.part),
                None => part.presented_unchosen,
            }
        })
    }

    /// The longest an attempt with `terms` runs without its breaks: the test's
    /// maximum time, or those of the parts it is presented together where each
    /// has one, whichever is shorter; none at all where it is presented no
    /// part. `None` where nothing limits it.
    pub(crate) fn maximum(&self, terms: &TimeTerms) -> Option<Duration> {
        self.together(self.parts_of(terms), terms)
    }

    /// What is known of [`Self::maximum()`]: where parts without a maximum time
    /// leave the whole without one, that of the other parts together. `None`
    /// where nothing limits any, or `terms` leave one of these unlimited.
    pub(crate) fn known_maximum(&self, terms: &TimeTerms) -> Option<Duration> {
        let whole = self.maximum(terms);
        if whole.is_some() || self.maximum.is_some() {
            return whole;
        }
        let limited = self.parts_of(terms).filter(|part| part.maximum.is_some());
        let mut limited = limited.peekable();
        limited.peek()?;
        self.together(limited, terms)
    }

    /// The longest that any attempt runs without additional time and breaks:
    /// that of a candidate who takes every part.
    pub(crate) fn maximum_of_all(&self) -> Option<Duration> {
        self.together(self.parts.iter(), &TimeTerms::default())
    }

    /// The test's maximum time, or those of `parts` together where each has
    /// one, whichever is shorter, as `terms` extend them.
    fn together<'p>(
        &self,
        mut parts: impl Iterator<Item = &'p PartTime>,
        terms: &TimeTerms,
    ) -> Option<Duration> {
        let test = self
            .maximum
            .and_then(|maximum| terms.extended(&self.test, maximum));
        let parts = parts.try_fold(Duration::ZERO, |sum, part| {
            Some(sum.saturating_add(terms.extended(&part.part, part.maximum?)?))
        });
        [test, parts].into_iter().flatten().min()
    }

    /// When the last part of `schedule`, that of the test, closes for an
    /// attempt with `terms` that stays in each part until then: the kernel
    /// keeps a part open for an attempt as long as it is scheduled, with the
    /// time added to it, from when the attempt enters it. `None` where nothing
    /// limits it.
    pub(crate) fn last_close(
        &self,
        schedule: &[ScheduledPart],
        terms: &TimeTerms,
    ) -> Option<OffsetDateTime> {
        let mut closed = None;
        for part in schedule {
            if self.presents(part.test_part.as_str(), terms) {
                let entered = closed.max(Some(part.opens_at))?;
                let scheduled = Duration::try_from(part.closes_at - part.opens_at).ok()?;
                let open = terms.extended(part.test_part.as_str(), scheduled)?;
                closed = Some(later(entered, open));
            }
        }
        closed
    }
}

/// `maximum`, how long an attempt runs at most, in whole seconds as a reader is
/// told it: nothing of an attempt that is presented no part.
pub(crate) fn shown_seconds(maximum: Option<Duration>) -> Option<u64> {
    maximum
        .map(|time| time.as_secs())
        .filter(|seconds| *seconds > 0)
}

/// The time `by` after `instant`, or the last there is.
pub(crate) fn later(instant: OffsetDateTime, by: Duration) -> OffsetDateTime {
    instant.saturating_add(time::Duration::try_from(by).unwrap_or(time::Duration::MAX))
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    /// The terms of an attempt whose `SUBJECTS` name `chosen`, or are not
    /// given, with `seconds` and the additional testing time `time` of a PNP
    /// document.
    fn terms(chosen: Option<&[&str]>, seconds: &[(&str, u32)], time: &str) -> TimeTerms {
        let values = chosen.map_or_else(
            || json!({}),
            |chosen| json!({ "SUBJECTS": { "list": { "identifier": chosen } } }),
        );
        let Value::Object(values) = values else {
            unreachable!("an object is written")
        };
        let document = PnpDocument::read(&format!(
            r#"<access-for-all-pnp xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0">{time}</access-for-all-pnp>"#
        ))
        .expect("the document reads");
        TimeTerms::new(
            ContextValues::read(values).expect("the values read"),
            seconds
                .iter()
                .map(|&(unit, seconds)| (unit.to_owned(), seconds))
                .collect(),
            Some(&document),
        )
    }

    /// The additional testing time that `declared` declares.
    fn additional(declared: &str) -> String {
        format!("<additional-testing-time>{declared}</additional-testing-time>")
    }

    /// The times of a test of `maximum` seconds, of the parts `math`, of 60,
    /// and `art`, of 40, which candidates choose, and `core`, of 30. Whoever is
    /// given no choice takes the first two where they are `presented_unchosen`.
    fn times(maximum: Option<u64>, presented_unchosen: bool) -> TestTimes {
        let part = |part: &str, seconds: u64| PartTime {
            part: part.to_owned(),
            maximum: Some(Duration::from_secs(seconds)),
            chosen_by: (part != "core").then(|| "SUBJECTS".to_owned()),
            presented_unchosen,
        };
        TestTimes {
            test: "T".to_owned(),
            maximum: maximum.map(Duration::from_secs),
            parts: vec![part("math", 60), part("art", 40), part("core", 30)],
        }
    }

    /// platform/admission#Subjects that an entry or its examination names
    /// platform/admission#Candidate who chose nothing
    /// platform/admission#Time beside a part without a limit
    #[test]
    fn an_attempt_lasts_as_long_as_the_parts_its_candidate_takes() {
        let seconds = |times: &TestTimes, chosen: Option<&[&str]>| {
            times
                .maximum(&terms(chosen, &[], ""))
                .map(|time| time.as_secs())
        };
        for presented_unchosen in [false, true] {
            let times = times(None, presented_unchosen);
            assert_eq!(seconds(&times, Some(&["art"])), Some(70));
            assert_eq!(seconds(&times, Some(&["art", "math"])), Some(130));
            let unchosen = if presented_unchosen { 130 } else { 30 };
            assert_eq!(seconds(&times, None), Some(unchosen));
            assert_eq!(seconds(&times, Some(&[])), Some(30));
        }
        let of_all = times(None, false).maximum_of_all();
        assert_eq!(of_all, Some(Duration::from_secs(130)));
        // The test ends at its own time, though its parts would last longer.
        assert_eq!(
            seconds(&times(Some(90), false), Some(&["math", "art"])),
            Some(90)
        );
        assert_eq!(seconds(&times(Some(90), false), Some(&["art"])), Some(70));

        let mut open = times(None, false);
        open.parts[0].maximum = None;
        assert_eq!(seconds(&open, Some(&["math"])), None);
        let known = |test: &TestTimes, chosen: &[&str], time: &str| {
            let time = test.known_maximum(&terms(Some(chosen), &[], time))?;
            Some(time.as_secs())
        };
        let twice = additional("<time-multiplier>2</time-multiplier>");
        let unlimited = additional("<unlimited/>");
        assert_eq!(known(&open, &["math"], ""), Some(30));
        assert_eq!(known(&open, &["math", "art"], &twice), Some(140));
        assert_eq!(known(&open, &["math"], &unlimited), None);
        assert_eq!(known(&open, &["art"], ""), Some(70), "each has a limit");
        open.maximum = Some(Duration::from_secs(90));
        assert_eq!(known(&open, &["math"], ""), Some(90), "the test has one");
        let named = terms(Some(&["math"]), &[("core", 5)], &unlimited);
        assert_eq!(open.known_maximum(&named), None, "the test has none now");
        open.maximum = None;
        assert_eq!(seconds(&open, Some(&["art"])), Some(70));
        assert_eq!(open.maximum_of_all(), None);
        open.parts.pop();
        assert_eq!(known(&open, &["math"], ""), None, "nothing has a limit");
        assert_eq!(seconds(&open, Some(&[])), Some(0));
        assert_eq!(shown_seconds(open.maximum(&terms(None, &[], ""))), None);
    }

    #[test]
    fn the_seconds_that_name_a_unit_stand_in_the_place_of_the_documents_time() {
        let times = times(None, false);
        let seconds = |added: &[(&str, u32)], time: &str| {
            let time = times.maximum(&terms(Some(&["art"]), added, time))?;
            Some(time.as_secs())
        };
        let twice = additional("<time-multiplier>2</time-multiplier>");
        assert_eq!(seconds(&[], &twice), Some(140));
        assert_eq!(seconds(&[("art", 5)], &twice), Some(45 + 60));
        assert_eq!(seconds(&[("math", 500)], ""), Some(70));
        assert_eq!(seconds(&[], &additional("<unlimited/>")), None);
    }

    /// platform/attempt-settings#Additional time in scheduled test parts
    #[test]
    fn a_scheduled_part_closes_later_by_the_time_added_to_it_and_to_the_one_before() {
        let at = |seconds: i64| OffsetDateTime::UNIX_EPOCH + time::Duration::seconds(seconds);
        let part = |part: &str, opens: i64, closes: i64| ScheduledPart {
            test_part: part.parse().expect("an identifier"),
            opens_at: at(opens),
            closes_at: at(closes),
        };
        let schedule = [
            part("math", 0, 100),
            part("art", 100, 200),
            part("core", 250, 350),
        ];
        let last = |chosen: &[&str], added: &[(&str, u32)], time: &str| {
            times(None, false).last_close(&schedule, &terms(Some(chosen), added, time))
        };
        let longer = additional("<time-multiplier>1.5</time-multiplier>");
        assert_eq!(last(&["math", "art"], &[], ""), Some(at(350)));
        // math until 150, art until 300, and core until 450.
        assert_eq!(last(&["math", "art"], &[], &longer), Some(at(450)));
        // art opens at 100, and closes at 250, as core opens.
        assert_eq!(last(&["art"], &[], &longer), Some(at(400)));
        assert_eq!(last(&["art"], &[("art", 100)], ""), Some(at(400)));
        assert_eq!(last(&["art"], &[], &additional("<unlimited/>")), None);
    }
}
