//! What decides how long the attempts of an examination's entries may run: the
//! test parts each candidate chose, their additional time, and their breaks;
//! and what staff are told of it, such as the rooms in which somebody may take
//! longer (`specs/platform/attempt-settings` "Longer time in a room").

use std::collections::BTreeMap;
use std::time::Duration;

use futures_util::TryStreamExt as _;
use provatia_kernel_client::ContentDescription;
use provatia_qti::pnp::PnpDocument;
use serde::Serialize;
use sqlx::PgConnection;
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::context::ContextValues;
use super::cut_short::{self, CutShort};
use super::test_times::{TestTimes, TimeTerms, shown_seconds};
use super::{Examination, ExaminationSettings, ExaminationState};
use crate::invigilation::interventions::terminated;
use crate::staff::assignments::Coverage;

/// The entries in one room whose attempts start with the same terms.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct EntryGroup {
    /// The room, where they have one.
    pub(crate) room: Option<String>,
    /// How many they are.
    pub(crate) entries: i64,
    /// What decides how long the attempt of each may run.
    pub(crate) terms: TimeTerms,
    /// How far the attempt of each is.
    pub(crate) progress: Progress,
}

/// How far the attempts of an entry are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Progress {
    /// None goes on, and one may start, or one goes on that nothing lets run
    /// longer than others.
    NotStarted,
    /// One goes on since then.
    UnderWay(OffsetDateTime),
    /// The last is completed, and the entry may start no other.
    Over,
}

/// A group of entries as the database reads it.
#[derive(sqlx::FromRow)]
struct GroupRow {
    room: Option<String>,
    #[sqlx(try_from = "String")]
    context_values: ContextValues,
    #[sqlx(json)]
    additional_seconds: BTreeMap<String, u32>,
    document: Option<String>,
    is_over: bool,
    under_way_since: Option<OffsetDateTime>,
    entries: i64,
}

/// A room in which additional time or breaks let somebody take longer.
#[derive(Debug, PartialEq, Eq, Serialize, ToSchema)]
pub(crate) struct LongerTime {
    /// The room, as staff name it.
    room: String,
    /// The longest that an attempt of one of its entries lasts, breaks
    /// included, in seconds; absent where nothing limits it.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    maximum_seconds: Option<u64>,
}

/// What staff read of the time of the entries of an examination.
#[derive(Debug, Default)]
pub(crate) struct Told {
    /// The longest that an attempt runs without additional time, in seconds.
    pub(crate) maximum_seconds: Option<u64>,
    /// Until its close, those that may not finish before its end.
    pub(crate) cut_short: Option<CutShort>,
    /// The rooms in which additional time or breaks let somebody take longer,
    /// in order of their names, of those asked for.
    pub(crate) longer_times: Vec<LongerTime>,
}

/// What staff read of the time of the entries of `examination`, whose test is
/// `described`, with the longer times in the rooms that `rooms` covers, or in
/// none.
///
/// # Panics
///
/// Panics as [`list`] does.
pub(crate) async fn tell(
    transaction: &mut PgConnection,
    examination: &Examination,
    described: &ContentDescription,
    rooms: Option<&Coverage>,
) -> Result<Told, sqlx::Error> {
    let settings = &examination.settings;
    let times = TestTimes::of(described);
    let goes_on = examination.state != ExaminationState::Closed;
    let groups = if times.has_choice() || (goes_on && settings.window.ends_at().is_some()) {
        list(transaction, examination, &times, None).await?
    } else if let Some(covered) = rooms {
        list(transaction, examination, &times, covered.rooms()).await?
    } else {
        Vec::new()
    };
    Ok(Told {
        maximum_seconds: shown_seconds(longest_usual(settings, &times, &groups)),
        cut_short: goes_on.then(|| {
            let resumed = examination.settings_resumed();
            cut_short::count(&resumed, &times, &groups, examination.read_at)
        }),
        longer_times: rooms.map_or_else(Vec::new, |covered| {
            longer_times(settings, &times, &groups, covered)
        }),
    })
}

/// The rooms that `covered` covers in which an attempt of one of `groups`, the
/// entries of the examination of `settings`, whose test has `times`, may last
/// longer than it would without its additional time and its breaks.
fn longer_times(
    settings: &ExaminationSettings,
    times: &TestTimes,
    groups: &[EntryGroup],
    covered: &Coverage,
) -> Vec<LongerTime> {
    let mut of_rooms: BTreeMap<&str, Option<Duration>> = BTreeMap::new();
    for EntryGroup { room, terms, .. } in groups {
        let Some(room) = room.as_deref().filter(|room| covered.covers(Some(room))) else {
            continue;
        };
        let Some(usual) = times.known_maximum(&terms.usual()) else {
            continue;
        };
        let with_breaks = |time: Option<Duration>| {
            time.zip(longest_breaks(settings, terms))
                .map(|(time, breaks)| time.saturating_add(breaks))
        };
        if with_breaks(times.known_maximum(terms)).is_none_or(|lasts| lasts > usual) {
            let lasts = with_breaks(times.maximum(terms));
            (of_rooms.entry(room))
                .and_modify(|held| *held = held.zip(lasts).map(|(held, lasts)| held.max(lasts)))
                .or_insert(lasts);
        }
    }
    (of_rooms.into_iter())
        .map(|(room, lasts)| LongerTime {
            room: room.to_owned(),
            maximum_seconds: lasts.map(|lasts| lasts.as_secs()),
        })
        .collect()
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

/// The entries of `examination` that are not withdrawn, whose test has
/// `times`, in one of `rooms` alone when given: each, where candidates choose
/// among its parts, and else those with additional time or breaks, since every
/// other runs as long as the test. When an attempt started is read for these
/// alone, since each would else be a group of its own.
///
/// # Panics
///
/// Panics if a candidate record holds no PNP document that reads, which is
/// read before it is stored.
async fn list(
    transaction: &mut PgConnection,
    examination: &Examination,
    times: &TestTimes,
    rooms: Option<&[String]>,
) -> Result<Vec<EntryGroup>, sqlx::Error> {
    // A document that gives additional time or breaks holds the element's
    // name, so no other leaves the database.
    sqlx::query_as::<_, GroupRow>(concat!(
        "SELECT entry.room, entry.context_values, entry.additional_seconds, granting.document,
                attempt.completed_at IS NOT NULL AND ($4 = 1 OR ",
        terminated!("attempt"),
        "    OR (SELECT count(*) FROM entry_attempts AS made
                 WHERE made.entry_id = entry.entry_id) >= $4) AS is_over,
                CASE WHEN attempt.completed_at IS NULL
                          AND (entry.additional_seconds <> '{}' OR granting.document IS NOT NULL)
                     THEN attempt.started_at END AS under_way_since,
                count(*) AS entries
         FROM entries AS entry
         LEFT JOIN entry_attempts AS attempt USING (organization_id, attempt_id)
         LEFT JOIN candidate_records AS record
           ON record.organization_id = entry.organization_id
              AND record.candidate_record_id = entry.candidate_record_id
              AND record.pnp_document IS NOT NULL
         CROSS JOIN LATERAL (
             SELECT CASE WHEN record.pnp_document ~ 'additional-testing-time|breaks'
                         THEN record.pnp_document END
         ) AS granting (document)
         WHERE entry.examination_id = $1 AND entry.state <> 'withdrawn'
           AND ($2 OR entry.additional_seconds <> '{}' OR granting.document IS NOT NULL)
           AND ($3::text[] IS NULL OR entry.room = ANY($3))
         GROUP BY entry.room, entry.context_values, entry.additional_seconds, granting.document,
                  is_over, under_way_since",
    ))
    .bind(examination.id)
    .bind(times.has_choice())
    .bind(rooms)
    .bind(examination.settings.attempt_limit)
    .fetch(transaction)
    .map_ok(|group| {
        let document = group.document.map(|document| {
            PnpDocument::read(&document).expect("a candidate record's document reads")
        });
        let values = (examination.settings.context_values).with(&group.context_values);
        EntryGroup {
            room: group.room,
            entries: group.entries,
            terms: TimeTerms::new(values, group.additional_seconds, document.as_ref()),
            progress: match group.under_way_since {
                _ if group.is_over => Progress::Over,
                Some(since) => Progress::UnderWay(since),
                None => Progress::NotStarted,
            },
        }
    })
    .try_collect()
    .await
}

/// The longest an attempt in the examination of `settings` runs without
/// additional time, whose test has `times` and whose entries are `groups`:
/// without any, that of an entry without values of its own. `None` where
/// nothing limits it.
fn longest_usual(
    settings: &ExaminationSettings,
    times: &TestTimes,
    groups: &[EntryGroup],
) -> Option<Duration> {
    if groups.is_empty() || !times.has_choice() {
        let values = settings.context_values.clone();
        return times.maximum(&TimeTerms::new(values, BTreeMap::new(), None));
    }
    groups
        .iter()
        .map(|group| times.maximum(&group.terms.usual()))
        .reduce(|longest, usual| Some(longest?.max(usual?)))
        .flatten()
}

#[cfg(test)]
mod tests {
    use provatia_kernel_testing::answer;
    use serde_json::{Value, json};
    use time::macros::datetime;
    use uuid::Uuid;

    use super::*;
    use crate::examinations::window::Window;
    use crate::id::TestId;

    /// The times of a test of the parts `parts`.
    fn times(parts: &Value) -> TestTimes {
        let described = answer(
            "ContentDescription",
            json!({ "structure": { "parts": parts } }),
        );
        TestTimes::of(&serde_json::from_value(described).expect("a description"))
    }

    /// An examination that closes admission at 09:00.
    fn settings() -> ExaminationSettings {
        let window = Window::new(
            datetime!(2047-01-11 08:00 UTC),
            datetime!(2047-01-11 09:00 UTC),
            None,
        )
        .expect("a window");
        let test = (TestId::from(Uuid::from_u128(2)), 1);
        ExaminationSettings::new("Subjects".parse().expect("a title"), test, window)
    }

    /// platform/attempt-settings#More time for the shorter subject
    #[test]
    fn a_room_is_told_where_somebody_takes_longer_than_their_own_choice_gives() {
        let part = |part: &str, seconds: u32| {
            json!({
                "identifier": part,
                "time_limits": { "maximum_seconds": seconds },
                "chosen_by": "SUBJECTS",
            })
        };
        let times = times(&json!([part("math", 3_600), part("art", 1_800)]));
        let settings = settings();
        let group = |room: &str, subject: &str, seconds: u32| {
            let values = json!({ "SUBJECTS": { "list": { "identifier": [subject] } } });
            let Value::Object(values) = values else {
                unreachable!("an object is written")
            };
            EntryGroup {
                room: Some(room.to_owned()),
                entries: 1,
                terms: TimeTerms::new(
                    ContextValues::read(values).expect("the values read"),
                    BTreeMap::from([(subject.to_owned(), seconds)]),
                    None,
                ),
                progress: Progress::NotStarted,
            }
        };
        let groups = [
            group("Lab 1", "art", 900),
            group("Lab 1", "math", 0),
            group("Lab 2", "math", 900),
            group("Lab 2", "math", 600),
            group("Lab 3", "math", 0),
        ];

        let told = |covered: &Coverage| longer_times(&settings, &times, &groups, covered);

        let longest = |groups| longest_usual(&settings, &times, groups);
        assert_eq!(longest(&groups), Some(Duration::from_hours(1)));
        assert_eq!(longest(&[]), Some(Duration::ZERO));
        let lasting = |room: &str, seconds: u64| LongerTime {
            room: room.to_owned(),
            maximum_seconds: Some(seconds),
        };
        let of_lab_1 = Coverage::Rooms(vec!["Lab 1".to_owned()]);
        assert_eq!(told(&of_lab_1), [lasting("Lab 1", 2_700)]);
        assert_eq!(
            told(&Coverage::Every),
            [lasting("Lab 1", 2_700), lasting("Lab 2", 4_500)]
        );
    }

    /// platform/attempt-settings#More time in a room beside a part without a limit
    #[test]
    fn a_room_is_told_without_a_time_where_somebody_has_more_beside_a_part_without_a_limit() {
        let limited = json!({ "identifier": "P", "time_limits": { "maximum_seconds": 3_600 } });
        let instructions = json!({ "identifier": "I" });
        let group = |room: &str, added: &[(&str, u32)]| EntryGroup {
            room: Some(room.to_owned()),
            entries: 1,
            terms: TimeTerms::new(
                ContextValues::default(),
                (added.iter())
                    .map(|&(unit, seconds)| (unit.to_owned(), seconds))
                    .collect(),
                None,
            ),
            progress: Progress::NotStarted,
        };
        let groups = [group("Lab 1", &[("P", 1_800)]), group("Lab 2", &[])];
        let told =
            |parts: &Value| longer_times(&settings(), &times(parts), &groups, &Coverage::Every);

        let without_a_time = LongerTime {
            room: "Lab 1".to_owned(),
            maximum_seconds: None,
        };
        assert_eq!(told(&json!([&instructions, limited])), [without_a_time]);
        assert_eq!(told(&json!([instructions])), [], "nothing limits anybody");
    }
}
