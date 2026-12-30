//! What decides how long the attempts of an examination's entries may run: the
//! test parts each candidate chose, their additional time, and their breaks.

use std::collections::BTreeMap;
use std::time::Duration;

use futures_util::TryStreamExt as _;
use provatia_kernel_client::ContentDescription;
use provatia_qti::pnp::PnpDocument;
use sqlx::PgConnection;

use super::breaks::{self, UnfitBreaks};
use super::context::ContextValues;
use super::test_times::{TestTimes, TimeTerms, shown_seconds};
use super::{Examination, ExaminationSettings, ExaminationState};

/// The entries in one room whose attempts start with the same terms.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct EntryGroup {
    /// The room, where they have one.
    pub(crate) room: Option<String>,
    /// How many they are.
    pub(crate) entries: i64,
    /// What decides how long the attempt of each may run.
    pub(crate) terms: TimeTerms,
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
    entries: i64,
}

/// What staff read of the time of the entries of `examination`, whose test is
/// `described`: the longest that an attempt runs without additional time, in
/// seconds, and of a draft those that may not finish before its end.
///
/// # Panics
///
/// Panics as [`list`] does.
pub(crate) async fn tell(
    transaction: &mut PgConnection,
    examination: &Examination,
    described: &ContentDescription,
) -> Result<(Option<u64>, Option<UnfitBreaks>), sqlx::Error> {
    let settings = &examination.settings;
    let times = TestTimes::of(described);
    let is_draft = examination.state == ExaminationState::Draft;
    let groups = if times.has_choice() || (is_draft && settings.window.ends_at().is_some()) {
        list(transaction, examination, &times).await?
    } else {
        Vec::new()
    };
    let longest = longest_usual(settings, &times, &groups);
    let unfit = is_draft.then(|| breaks::count_unfit(settings, &times, &groups));
    Ok((shown_seconds(longest), unfit))
}

/// The entries of `examination` that are not withdrawn, whose test has
/// `times`: each, where candidates choose among its parts, and else those with
/// additional time or breaks, since every other runs as long as the test.
///
/// # Panics
///
/// Panics if a candidate record holds no PNP document that reads, which is
/// read before it is stored.
async fn list(
    transaction: &mut PgConnection,
    examination: &Examination,
    times: &TestTimes,
) -> Result<Vec<EntryGroup>, sqlx::Error> {
    // A document that gives additional time or breaks holds the element's
    // name, so no other leaves the database.
    sqlx::query_as::<_, GroupRow>(
        "SELECT entry.room, entry.context_values, entry.additional_seconds, granting.document,
                count(*) AS entries
         FROM entries AS entry
         JOIN candidate_records AS record USING (organization_id, candidate_record_id)
         CROSS JOIN LATERAL (
             SELECT CASE WHEN record.pnp_document ~ 'additional-testing-time|breaks'
                         THEN record.pnp_document END
         ) AS granting (document)
         WHERE entry.examination_id = $1 AND entry.state <> 'withdrawn'
           AND ($2 OR entry.additional_seconds <> '{}' OR granting.document IS NOT NULL)
         GROUP BY entry.room, entry.context_values, entry.additional_seconds, granting.document",
    )
    .bind(examination.id)
    .bind(times.has_choice())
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
