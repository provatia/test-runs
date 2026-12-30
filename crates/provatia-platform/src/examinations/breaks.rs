//! The entries whose additional time or breaks may not fit before the end of
//! an examination, of which staff learn before its publication
//! (`specs/platform/attempt-settings` "Time that does not fit before the
//! end").

use std::time::Duration;

use serde::Serialize;
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::ExaminationSettings;
use super::entry_times::EntryGroup;
use super::test_times::{TestTimes, TimeTerms, later};

/// The entries whose candidates may not finish before the end of the
/// examination with the additional time or the breaks they are given.
#[derive(Debug, Default, PartialEq, Eq, Serialize, ToSchema)]
pub(crate) struct UnfitBreaks {
    /// How many entries.
    #[schema(minimum = 0)]
    entries: i64,
    /// When the last of them would finish, having started at `closes_at`,
    /// used the time of each test part they take, and taken every break;
    /// absent when there is none, or when nothing limits the time or the
    /// breaks of one.
    #[serde(
        with = "time::serde::rfc3339::option",
        skip_serializing_if = "Option::is_none"
    )]
    #[schema(required = false, nullable = false)]
    finishes_at: Option<OffsetDateTime>,
}

/// Those of `groups`, the entries of the examination of `settings`, whose
/// test has `times`, that may not finish before its end by their additional
/// time or breaks: none when it states no end.
pub(crate) fn count_unfit(
    settings: &ExaminationSettings,
    times: &TestTimes,
    groups: &[EntryGroup],
) -> UnfitBreaks {
    let Some(end) = settings.window.ends_at() else {
        return UnfitBreaks::default();
    };
    let mut entries = 0;
    let mut finishes_at = Some(end);
    for group in groups {
        let terms = &group.terms;
        let own = latest_finish(settings, times, group, terms);
        let usual = latest_finish(settings, times, group, &terms.usual());
        let is_cut = own != usual && own.is_none_or(|own| own > end);
        if is_cut || (terms.breaks && settings.break_minutes.is_none()) {
            entries += group.entries;
            finishes_at = finishes_at.zip(own).map(|(latest, own)| latest.max(own));
        }
    }
    UnfitBreaks {
        entries,
        finishes_at: finishes_at.filter(|_| entries > 0),
    }
}

/// When an attempt with `terms` of an entry of `group` finishes at the latest,
/// with every break; `None` where nothing limits it.
fn latest_finish(
    settings: &ExaminationSettings,
    times: &TestTimes,
    group: &EntryGroup,
    terms: &TimeTerms,
) -> Option<OffsetDateTime> {
    let finish = if settings.part_schedule.is_empty() {
        let window = settings.window_in(group.room.as_deref());
        later(window.closes_at(), times.maximum(terms)?)
    } else {
        times.last_close(&settings.part_schedule, terms)?
    };
    Some(later(finish, longest_breaks(settings, terms)?))
}

/// How long the breaks of an attempt with `terms` last at most, together, in
/// the examination of `settings`; `None` where nothing limits them.
pub(super) fn longest_breaks(
    settings: &ExaminationSettings,
    terms: &TimeTerms,
) -> Option<Duration> {
    if terms.breaks {
        let minutes = settings.break_minutes?;
        Some(Duration::from_mins(minutes.unsigned_abs().into()))
    } else {
        Some(Duration::ZERO)
    }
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
            }
        };
        supports.iter().map(of).collect()
    }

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
        for (break_minutes, seconds, supports, entries_unfit, finishes_at) in [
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
                count_unfit(
                    &settings(break_minutes),
                    &times(seconds),
                    &entries(supports)
                ),
                UnfitBreaks {
                    entries: entries_unfit,
                    finishes_at
                },
                "{break_minutes:?} {seconds:?} {supports:?}"
            );
        }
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
        let unfit = |supports| count_unfit(&settings, &times(None), &entries(supports));

        assert_eq!(unfit(&[""]), UnfitBreaks::default());
        assert_eq!(
            unfit(&[HALF_MORE]).finishes_at,
            Some(datetime!(2047-01-11 12:00 UTC))
        );
        assert_eq!(
            unfit(&[BREAKS]).finishes_at,
            Some(datetime!(2047-01-11 11:15 UTC))
        );
    }
}
