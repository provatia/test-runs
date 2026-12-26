//! The breaks that may not fit before the end of an examination, of which
//! staff learn before its publication (`specs/platform/attempt-settings`
//! "Breaks that do not fit before the end").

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
