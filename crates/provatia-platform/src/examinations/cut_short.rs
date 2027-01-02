//! The entries that the end of an examination may cut short, since their
//! additional time or breaks may not fit before it, of which staff learn
//! until its close
//! (`specs/platform/attempt-settings` "Time that does not fit before the
//! end").

use serde::Serialize;
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::ExaminationSettings;
use super::entry_times::{EntryGroup, Progress, longest_breaks};
use super::test_times::{TestTimes, TimeTerms, later};

/// The entries whose candidates may not finish before the end of the
/// examination with the additional time or the breaks they are given.
#[derive(Debug, Default, PartialEq, Eq, Serialize, ToSchema)]
pub(crate) struct CutShort {
    /// How many entries, among them, where the examination states no
    /// `break_minutes`, each whose candidate is granted breaks.
    #[schema(minimum = 0)]
    entries: i64,
    /// When the last of them would finish, having started at `closes_at`, later
    /// by a suspension, unless they started before, used the time of each test
    /// part they take, and taken every break; absent when there is none, or
    /// when nothing limits the time or the breaks of one.
    #[serde(
        with = "time::serde::rfc3339::option",
        skip_serializing_if = "Option::is_none"
    )]
    #[schema(required = false, nullable = false)]
    finishes_at: Option<OffsetDateTime>,
}

impl CutShort {
    /// Whether it is any entry.
    pub(crate) const fn is_any(&self) -> bool {
        self.entries > 0
    }
}

/// Those of `groups`, the entries of the examination of `settings`, whose
/// test has `times`, that may not finish before its end by their additional
/// time or breaks: none when it states no end, and none of those whose attempt
/// is over, or can start no more at `now`.
pub(crate) fn count(
    settings: &ExaminationSettings,
    times: &TestTimes,
    groups: &[EntryGroup],
    now: OffsetDateTime,
) -> CutShort {
    let Some(end) = settings.window.ends_at() else {
        return CutShort::default();
    };
    let mut entries = 0;
    let mut finishes_at = Some(end);
    for group in groups {
        let Some(start) = latest_start(settings, group, now) else {
            continue;
        };
        let terms = &group.terms;
        let own = latest_finish(settings, times, start, terms);
        let usual = latest_finish(settings, times, start, &terms.usual());
        let is_cut = own != usual && own.is_none_or(|own| own > end);
        if is_cut || (terms.breaks && settings.break_minutes.is_none()) {
            entries += group.entries;
            let is_limited = !settings.part_schedule.is_empty() || times.maximum(terms).is_some();
            finishes_at = finishes_at
                .zip(own.filter(|_| is_limited))
                .map(|(latest, own)| latest.max(own));
        }
    }
    CutShort {
        entries,
        finishes_at: finishes_at.filter(|_| entries > 0),
    }
}

/// When the attempts of `group`, in the examination of `settings`, started, or
/// start at the latest; `None` where they are over, or can start no more at
/// `now`.
pub(crate) fn latest_start(
    settings: &ExaminationSettings,
    group: &EntryGroup,
    now: OffsetDateTime,
) -> Option<OffsetDateTime> {
    match group.progress {
        Progress::NotStarted => {
            let closes_at = settings.window_in(group.room.as_deref()).closes_at();
            (closes_at > now).then_some(closes_at)
        }
        Progress::UnderWay(started_at) => Some(started_at),
        Progress::Over => None,
    }
}

/// When an attempt with `terms` that starts at `start` finishes at the latest,
/// with every break, as far as its time is known ([`TestTimes::known_maximum`]);
/// `None` where nothing limits it.
fn latest_finish(
    settings: &ExaminationSettings,
    times: &TestTimes,
    start: OffsetDateTime,
    terms: &TimeTerms,
) -> Option<OffsetDateTime> {
    let finish = if settings.part_schedule.is_empty() {
        later(start, times.known_maximum(terms)?)
    } else {
        times.last_close(&settings.part_schedule, terms)?
    };
    Some(later(finish, longest_breaks(settings, terms)?))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use provatia_kernel_testing::answer;
    use provatia_qti::pnp::PnpDocument;
    use serde_json::json;
    use time::macros::datetime;
    use uuid::Uuid;

    use super::*;
    use crate::examinations::context::ContextValues;
    use crate::examinations::part_schedule::ScheduledPart;
    use crate::examinations::window::Window;
    use crate::id::TestId;

    /// An examination that closes admission at 09:00, and ends at 11:00.
    fn settings(break_minutes: Option<i32>) -> ExaminationSettings {
        let window = Window::new(
            datetime!(2047-01-11 08:00 UTC),
            datetime!(2047-01-11 09:00 UTC),
            Some(datetime!(2047-01-11 11:00 UTC)),
        )
        .expect("a window");
        let test = (TestId::from(Uuid::from_u128(2)), 1);
        let title = "Algebra".parse().expect("a title");
        let mut settings = ExaminationSettings::new(title, test, window);
        settings.break_minutes = break_minutes;
        settings
    }

    /// The times of a test of one part, `P`, of `seconds`, or without a limit.
    fn times(seconds: Option<f64>) -> TestTimes {
        let limits = seconds.map_or_else(
            || json!({}),
            |maximum| json!({ "maximum_seconds": maximum }),
        );
        let described = answer(
            "ContentDescription",
            json!({ "structure": { "parts": [{ "identifier": "P", "time_limits": limits }] } }),
        );
        TestTimes::of(&serde_json::from_value(described).expect("a description"))
    }

    /// The times of a test of instructions without a limit, and of a part of
    /// `seconds`.
    fn after_instructions(seconds: f64) -> TestTimes {
        let described = answer(
            "ContentDescription",
            json!({ "structure": { "parts": [
                { "identifier": "I" },
                { "identifier": "P", "time_limits": { "maximum_seconds": seconds } },
            ] } }),
        );
        TestTimes::of(&serde_json::from_value(described).expect("a description"))
    }

    /// Two entries for each of `supports`, whose candidates' PNP documents hold
    /// it.
    fn entries(supports: &[&str]) -> Vec<EntryGroup> {
        let of = |support: &&str| {
            let document = PnpDocument::read(&format!(
                r#"<access-for-all-pnp xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0">{support}</access-for-all-pnp>"#
            ))
            .expect("the document reads");
            EntryGroup {
                room: None,
                entries: 2,
                terms: TimeTerms::new(ContextValues::default(), BTreeMap::new(), Some(&document)),
                progress: Progress::NotStarted,
            }
        };
        supports.iter().map(of).collect()
    }

    /// Before admission closes.
    const NOW: OffsetDateTime = datetime!(2047-01-11 08:30 UTC);

    const BREAKS: &str = "<environment><breaks>true</breaks></environment>";
    const HALF_MORE: &str =
        "<additional-testing-time><time-multiplier>1.5</time-multiplier></additional-testing-time>";
    const UNLIMITED: &str = "<additional-testing-time><unlimited/></additional-testing-time>";

    /// platform/attempt-settings#Breaks without a limit
    #[test]
    fn whoever_would_finish_later_than_the_end_counts_with_the_time_that_would_do() {
        let two_hours = Some(7_200.0);
        let quarter = Some(datetime!(2047-01-11 11:15 UTC));
        let hour = Some(datetime!(2047-01-11 12:00 UTC));
        for (break_minutes, seconds, supports, entries_cut, finishes_at) in [
            (Some(15), two_hours, &[BREAKS][..], 2, quarter),
            (Some(15), two_hours, &[BREAKS, HALF_MORE, ""], 4, hour),
            (Some(15), Some(3_600.0), &[BREAKS, HALF_MORE], 0, None),
            // Nobody may take a break.
            (Some(0), Some(7_260.0), &[BREAKS], 0, None),
            (None, two_hours, &[BREAKS, HALF_MORE], 4, None),
            (None, two_hours, &[UNLIMITED], 2, None),
            // Everyone goes on until the end.
            (Some(15), None, &[BREAKS, HALF_MORE, UNLIMITED], 0, None),
            (None, None, &[BREAKS, HALF_MORE], 2, None),
        ] {
            assert_eq!(
                count(
                    &settings(break_minutes),
                    &times(seconds),
                    &entries(supports),
                    NOW,
                ),
                CutShort {
                    entries: entries_cut,
                    finishes_at
                },
                "{break_minutes:?} {seconds:?} {supports:?}"
            );
        }
    }

    /// platform/attempt-settings#Additional time beside a part without a limit
    /// platform/attempt-settings#Unlimited time beside a part without a limit
    #[test]
    fn beside_a_part_without_a_limit_the_time_of_the_others_counts_and_no_time_would_surely_do() {
        for (seconds, break_minutes, support, entries_cut) in [
            // Until 11:01:30 at least, and until 11:00.
            (4_860.0, Some(15), HALF_MORE, 2),
            (4_800.0, Some(15), HALF_MORE, 0),
            (6_360.0, Some(15), BREAKS, 2),
            (6_300.0, Some(15), BREAKS, 0),
            (7_260.0, Some(15), "", 0),
            (60.0, None, BREAKS, 2),
            (60.0, Some(15), UNLIMITED, 2),
        ] {
            let cut = count(
                &settings(break_minutes),
                &after_instructions(seconds),
                &entries(&[support]),
                NOW,
            );
            let expected = CutShort {
                entries: entries_cut,
                finishes_at: None,
            };
            assert_eq!(cut, expected, "{seconds} {break_minutes:?} {support}");
        }
    }

    /// platform/attempt-settings#More time given after the publication
    /// platform/attempt-settings#End set before a candidate with more time finishes
    #[test]
    fn an_attempt_counts_from_its_start_and_no_more_once_it_is_over_or_can_start_no_more() {
        let settings = settings(None);
        let with = |progress, now| {
            let mut groups = entries(&[HALF_MORE]);
            groups[0].progress = progress;
            count(&settings, &times(Some(7_200.0)), &groups, now)
        };
        let cut = |finishes_at| CutShort {
            entries: 2,
            finishes_at: Some(finishes_at),
        };
        let at_the_close = datetime!(2047-01-11 09:00 UTC);

        let not_started = with(Progress::NotStarted, NOW);
        assert_eq!(not_started, cut(datetime!(2047-01-11 12:00 UTC)));
        let absent = with(Progress::NotStarted, at_the_close);
        assert_eq!(absent, CutShort::default());
        let since = |started_at| with(Progress::UnderWay(started_at), at_the_close);
        assert_eq!(
            since(datetime!(2047-01-11 08:20 UTC)),
            cut(datetime!(2047-01-11 11:20 UTC))
        );
        assert_eq!(since(datetime!(2047-01-11 08:00 UTC)), CutShort::default());
        assert_eq!(with(Progress::Over, NOW), CutShort::default());
    }

    /// platform/attempt-settings#Additional time in scheduled test parts
    #[test]
    fn additional_time_in_a_scheduled_part_is_counted_from_its_opening() {
        let mut settings = settings(Some(15));
        settings.part_schedule = vec![ScheduledPart {
            test_part: "P".parse().expect("an identifier"),
            opens_at: datetime!(2047-01-11 09:00 UTC),
            closes_at: datetime!(2047-01-11 11:00 UTC),
        }];
        let cut_short = |supports| count(&settings, &times(None), &entries(supports), NOW);

        assert_eq!(cut_short(&[""]), CutShort::default());
        assert_eq!(
            cut_short(&[HALF_MORE]).finishes_at,
            Some(datetime!(2047-01-11 12:00 UTC))
        );
        assert_eq!(
            cut_short(&[BREAKS]).finishes_at,
            Some(datetime!(2047-01-11 11:15 UTC))
        );
    }
}
