//! The breaks that may not fit before the end of an examination, of which
//! staff learn before its publication, and the rooms in which somebody may
//! take longer than the test gives (`specs/platform/attempt-settings`
//! "Breaks that do not fit before the end" and "Longer time in a room").

use std::collections::BTreeMap;
use std::time::Duration;

use futures_util::TryStreamExt as _;
use provatia_kernel_client::{ContentDescription, QtiIdentifier, TimeLimits};
use provatia_qti::pnp::{AdditionalTime, PnpDocument};
use serde::Serialize;
use sqlx::PgConnection;
use sqlx::types::Json;
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::Examination;

/// The entries whose candidates are granted breaks that may not fit before
/// the end of the examination.
#[derive(Debug, Default, PartialEq, Eq, Serialize, ToSchema)]
pub(crate) struct UnfitBreaks {
    /// How many entries.
    entries: u32,
    /// When the last of them would finish, having started at `closes_at`
    /// and taken every break; absent when there is none, or when the
    /// examination states no `break_minutes`.
    #[serde(
        with = "time::serde::rfc3339::option",
        skip_serializing_if = "Option::is_none"
    )]
    #[schema(required = false, nullable = false)]
    finishes_at: Option<OffsetDateTime>,
}

/// The entries of `examination`, whose test version is `described`, whose
/// breaks may not fit before its end: none when it states no end.
///
/// # Panics
///
/// Panics if a candidate record holds no PNP document that reads, which is
/// read before it is stored.
pub(crate) async fn count_unfit(
    transaction: &mut PgConnection,
    examination: &Examination,
    described: &ContentDescription,
) -> Result<UnfitBreaks, sqlx::Error> {
    let mut unfit = UnfitBreaks::default();
    let Some(end) = examination.settings.window.ends_at() else {
        return Ok(unfit);
    };
    // A document that grants breaks holds the element's name, so no other
    // leaves the database.
    let mut documents = sqlx::query_as::<_, (String, Json<BTreeMap<String, u32>>, Option<String>)>(
        "SELECT record.pnp_document, entry.additional_seconds, entry.room
         FROM entries AS entry
         JOIN candidate_records AS record USING (organization_id, candidate_record_id)
         WHERE entry.examination_id = $1 AND entry.state <> 'withdrawn'
           AND strpos(record.pnp_document, 'breaks') > 0",
    )
    .bind(examination.id)
    .fetch(transaction);
    while let Some((document, Json(seconds), room)) = documents.try_next().await? {
        let document = PnpDocument::read(&document).expect("a candidate record's document reads");
        if !document.grants_breaks() {
            continue;
        }
        let Some(minutes) = examination.settings.break_minutes else {
            unfit.entries += 1;
            continue;
        };
        // The kernel starts no attempt with a time it cannot read.
        let additional = AdditionalTime::declared(&document).ok().flatten();
        let finished = maximum_time(described, &seconds, additional)
            .and_then(|time| time::Duration::try_from(time).ok())
            .and_then(|time| time.checked_add(time::Duration::minutes(minutes.into())))
            .and_then(|time| {
                let window = examination.settings.window_in(room.as_deref());
                window.closes_at().checked_add(time)
            });
        if let Some(finished) = finished.filter(|finished| *finished > end) {
            unfit.entries += 1;
            unfit.finishes_at = unfit.finishes_at.max(Some(finished));
        }
    }
    Ok(unfit)
}

/// A room in which somebody may take longer than the test gives everyone.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct LongerTime {
    /// The room, as staff name it.
    room: String,
    /// The longest that an attempt of one of its entries lasts, breaks
    /// included, in seconds; absent where nothing limits it.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    maximum_seconds: Option<u64>,
}

/// The rooms of `examination` in which an entry may take longer than its test
/// version, which is `described`, gives everyone, by the additional time of
/// the entry or of its candidate or by the breaks the candidate is granted,
/// in order of their names; those of `rooms` alone when given.
///
/// # Panics
///
/// Panics as [`count_unfit`] does.
pub(crate) async fn list_longer_times(
    transaction: &mut PgConnection,
    examination: &Examination,
    described: &ContentDescription,
    rooms: Option<&[String]>,
) -> Result<Vec<LongerTime>, sqlx::Error> {
    let Some(usual) = maximum_time(described, &BTreeMap::new(), None) else {
        return Ok(Vec::new());
    };
    let breaks = (examination.settings.break_minutes)
        .map(|minutes| Duration::from_mins(minutes.unsigned_abs().into()));
    // A document that gives time or breaks holds the element's name, and
    // candidates with the same needs have the same document.
    let mut needs = sqlx::query_as::<_, (String, Json<BTreeMap<String, u32>>, Option<String>)>(
        "SELECT DISTINCT entry.room, entry.additional_seconds, record.pnp_document
         FROM entries AS entry
         JOIN candidate_records AS record USING (organization_id, candidate_record_id)
         WHERE entry.examination_id = $1 AND entry.state <> 'withdrawn'
           AND entry.room IS NOT NULL AND ($2::text[] IS NULL OR entry.room = ANY($2))
           AND (entry.additional_seconds <> '{}'
                OR strpos(record.pnp_document, 'additional-testing-time') > 0
                OR strpos(record.pnp_document, 'breaks') > 0)",
    )
    .bind(examination.id)
    .bind(rooms)
    .fetch(transaction);
    let mut longest: BTreeMap<String, Option<Duration>> = BTreeMap::new();
    while let Some((room, Json(seconds), document)) = needs.try_next().await? {
        let document = document.map(|document| {
            PnpDocument::read(&document).expect("a candidate record's document reads")
        });
        // The kernel starts no attempt with a time it cannot read.
        let additional = (document.as_ref())
            .and_then(|document| AdditionalTime::declared(document).ok().flatten());
        let breaks = if document.is_some_and(|document| document.grants_breaks()) {
            breaks
        } else {
            Some(Duration::ZERO)
        };
        let lasts = maximum_time(described, &seconds, additional)
            .zip(breaks)
            .map(|(time, breaks)| time.saturating_add(breaks));
        if lasts.is_none_or(|lasts| lasts > usual) {
            longest
                .entry(room)
                .and_modify(|held| *held = held.zip(lasts).map(|(held, lasts)| held.max(lasts)))
                .or_insert(lasts);
        }
    }
    Ok((longest.into_iter())
        .map(|(room, lasts)| LongerTime {
            room,
            maximum_seconds: lasts.map(|lasts| lasts.as_secs()),
        })
        .collect())
}

/// The longest an attempt at the test `described` runs, without its breaks:
/// the test's maximum time, or that of its test parts together where each
/// has one, whichever is shorter, each with the seconds `seconds` adds to
/// it, or else with `additional`, as the kernel adds them. `None` where
/// nothing limits it.
pub(crate) fn maximum_time(
    described: &ContentDescription,
    seconds: &BTreeMap<String, u32>,
    additional: Option<AdditionalTime>,
) -> Option<Duration> {
    let structure = described.structure.as_ref()?;
    let maximum = |unit: &QtiIdentifier, limits: &TimeLimits| {
        let maximum = Duration::try_from_secs_f64(limits.maximum_seconds?).ok()?;
        match (seconds.get(unit.as_str()), additional) {
            (Some(added), _) => Some(maximum.saturating_add(Duration::from_secs((*added).into()))),
            (None, Some(additional)) => additional.adjust(maximum),
            (None, None) => Some(maximum),
        }
    };
    let test = maximum(&described.qti_identifier, &structure.time_limits);
    let parts = structure
        .parts
        .iter()
        .map(|part| maximum(&part.identifier, &part.time_limits))
        .try_fold(Duration::ZERO, |sum, part| Some(sum.saturating_add(part?)));
    [test, parts].into_iter().flatten().min()
}
