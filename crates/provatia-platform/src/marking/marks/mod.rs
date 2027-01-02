//! Marks: a marker's value for each outcome of a response to mark, with an
//! optional comment. One that its marker replaced counts no more, and one that
//! was given in other ranges than the version gives which scores the response
//! counts once a version gives them again. The module owns the table `marks`.

pub(crate) mod endpoints;
pub(crate) mod own;

use std::collections::BTreeMap;

use provatia_kernel_client::AttemptId;
use serde_json::Value;
use sqlx::PgConnection;
use sqlx::types::Json;
use time::OffsetDateTime;
use uuid::Uuid;

use super::HeldNumber;
use crate::id::{EntryId, ExaminationId, MarkId, OrganizationId, ResponseToMarkId};
use crate::marking::outcome_values::{OutcomeRanges, OutcomeValues};
use crate::marking::settings::MarkingSettings;
use crate::marking::settlements;
use crate::records::StaffActor;

/// A mark.
#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct Mark {
    /// Its identifier.
    #[sqlx(rename = "mark_id")]
    pub id: MarkId,
    /// The response it marks.
    #[sqlx(rename = "response_id")]
    pub response: ResponseToMarkId,
    /// The marker.
    #[sqlx(flatten)]
    pub marked_by: StaffActor,
    /// A value for each outcome.
    #[sqlx(rename = "outcome_values", json)]
    pub values: OutcomeValues,
    /// The range of each outcome in the version that it was given in.
    #[sqlx(rename = "outcome_ranges", json)]
    pub ranges: OutcomeRanges,
    /// What the marker noted, if anything.
    pub comment: Option<String>,
    /// Whether the marker was told that the candidate may read the comment.
    pub comment_shown: bool,
    /// When the marker gave it.
    pub marked_at: OffsetDateTime,
    /// When its marker gave another in its place, if they did.
    pub replaced_at: Option<OffsetDateTime>,
    /// The ranges in the version that scores the response, while they are
    /// others, so that it does not count.
    #[sqlx(json(nullable))]
    pub other_ranges: Option<OutcomeRanges>,
}

/// The columns of a [`Mark`], a row of `marks` named `mark`.
macro_rules! mark_columns {
    () => {
        "mark.mark_id, mark.response_id, mark.marked_by AS actor, mark.marked_by_id AS actor_id,
         mark.outcome_values, mark.outcome_ranges, mark.comment, mark.comment_shown,
         mark.marked_at, mark.replaced_at, mark.other_ranges"
    };
}

/// The condition that a mark of the response `response`, of the examination
/// `$examination`, stands as it is recorded: somebody may have read, or chosen
/// by, a result that it adds to. That is the response's own, released or, before
/// that, its candidate's to cancel.
macro_rules! stands_at_once {
    ($examination:literal) => {
        concat!(
            "((SELECT examination.results_released = 'at_completion'
                      OR examination.candidates_may_cancel
               FROM examinations AS examination WHERE examination.examination_id = ",
            $examination,
            ")
              OR (SELECT entry.released_at FROM entries AS entry
                  WHERE entry.entry_id = response.entry_id) IS NOT NULL)"
        )
    };
}
pub(crate) use stands_at_once;

/// The condition that a mark named `mark`, of the response `response`, of the
/// examination `$examination`, stands, so that only a correction changes its
/// score: it did at once, a third marker was shown it, to decide, or a score of
/// the response is corrected. An `EXISTS` could be planned as a reading of every
/// correction of the organisation, which a subquery of one row cannot.
macro_rules! stands {
    ($examination:literal) => {
        concat!(
            "(",
            crate::marking::marks::stands_at_once!($examination),
            " OR mark.adjudicated
              OR (SELECT true FROM corrections AS correction
                  WHERE correction.response_id = response.response_id
                    AND correction.other_ranges IS NULL LIMIT 1) IS NOT NULL)"
        )
    };
}
pub(crate) use stands;

/// The marks that the marker of the kind `$kind` and the identifier `$marker`
/// gave in the examination `$examination` and may still change, each as a row
/// of `mark` with its response as `response`, with the condition that ends the
/// statement's `FROM`.
macro_rules! changeable {
    ($examination:literal, $kind:literal, $marker:literal) => {
        concat!(
            "marks AS mark JOIN responses AS response USING (organization_id, response_id)
             WHERE mark.examination_id = ",
            $examination,
            " AND mark.marked_by = ",
            $kind,
            " AND mark.marked_by_id = ",
            $marker,
            " AND mark.counts AND NOT ",
            crate::marking::marks::stands!($examination)
        )
    };
}
pub(crate) use changeable;

/// Inserts `mark` in the organisation `transaction` acts for.
///
/// # Errors
///
/// Returns the database's error, a second mark of one marker for one
/// response included, unless the first counts no more.
pub async fn insert(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    mark: &Mark,
) -> Result<(), sqlx::Error> {
    let values: BTreeMap<&String, &Value> = mark
        .values
        .iter()
        .map(|(outcome, value)| (outcome, &value.0))
        .collect();
    sqlx::query(
        "INSERT INTO marks
           (organization_id, mark_id, response_id, examination_id, marked_by, marked_by_id,
            outcome_values, outcome_ranges, comment, comment_shown, marked_at, replaced_at,
            other_ranges)
         VALUES ($1, $2, $3, (SELECT examination_id FROM responses WHERE response_id = $3), $4, $5,
                 $6, $7, $8, $9, $10, $11, $12)",
    )
    .bind(organization)
    .bind(mark.id)
    .bind(mark.response)
    .bind(mark.marked_by.kind())
    .bind(mark.marked_by.uuid())
    .bind(Json(values))
    .bind(Json(&mark.ranges))
    .bind(&mark.comment)
    .bind(mark.comment_shown)
    .bind(mark.marked_at)
    .bind(mark.replaced_at)
    .bind(mark.other_ranges.as_ref().map(Json))
    .execute(transaction)
    .await?;
    Ok(())
}

/// The marks of `responses`, in the order they were given.
pub(crate) async fn list(
    transaction: &mut PgConnection,
    responses: &[ResponseToMarkId],
) -> Result<Vec<Mark>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT ",
        mark_columns!(),
        " FROM marks AS mark WHERE mark.response_id = ANY($1) ORDER BY mark.marked_at"
    ))
    .bind(responses)
    .fetch_all(transaction)
    .await
}

/// Those of the marks of `responses` that count, in the order they were
/// given.
pub(crate) async fn list_counted(
    transaction: &mut PgConnection,
    responses: &[ResponseToMarkId],
) -> Result<Vec<Mark>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT ",
        mark_columns!(),
        " FROM marks AS mark
         WHERE mark.response_id = ANY($1) AND mark.counts ORDER BY mark.marked_at"
    ))
    .bind(responses)
    .fetch_all(transaction)
    .await
}

/// A mark that counts, as its own marker finds it.
#[derive(Debug, sqlx::FromRow)]
pub(crate) struct OwnMark {
    #[sqlx(flatten)]
    pub(crate) mark: Mark,
    /// Whether it stands, so that its marker changes it no more.
    pub(crate) stands: bool,
}

/// The mark of `marker` for `response` that counts, of the organisation
/// `transaction` acts for.
pub(crate) async fn load_own(
    transaction: &mut PgConnection,
    response: ResponseToMarkId,
    marker: StaffActor,
) -> Result<Option<OwnMark>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT ",
        mark_columns!(),
        ", ",
        stands!("response.examination_id"),
        " AS stands
         FROM marks AS mark JOIN responses AS response USING (organization_id, response_id)
         WHERE response_id = $1 AND mark.marked_by = $2 AND mark.marked_by_id = $3
           AND mark.counts"
    ))
    .bind(response)
    .bind(marker.kind())
    .bind(marker.uuid())
    .fetch_optional(transaction)
    .await
}

/// A mark that a marker gave and may still change, with the response it marks.
#[derive(Debug, sqlx::FromRow)]
pub(crate) struct GivenMark {
    #[sqlx(rename = "mark_id")]
    pub(crate) id: MarkId,
    #[sqlx(rename = "response_id")]
    pub(crate) response: ResponseToMarkId,
    /// The key of its item, as the result names it.
    #[sqlx(rename = "item_key")]
    pub(crate) item: String,
    /// The item's title.
    #[sqlx(rename = "item_title")]
    pub(crate) title: String,
    /// The item's number in the test, unless each attempt may be given its
    /// items in an order of its own.
    #[sqlx(rename = "item_number", try_from = "HeldNumber")]
    pub(crate) number: Option<u32>,
    /// A value for each outcome.
    #[sqlx(rename = "outcome_values", json)]
    pub(crate) values: OutcomeValues,
    /// When the marker gave it.
    pub(crate) marked_at: OffsetDateTime,
}

/// The marks of `marker` for responses of `examination`, of the organisation
/// `transaction` acts for, that count and do not stand, the last given first:
/// at most `limit`, and with `before` those given before that mark.
pub(crate) async fn list_changeable(
    transaction: &mut PgConnection,
    marker: StaffActor,
    examination: ExaminationId,
    before: Option<Uuid>,
    limit: i64,
) -> Result<Vec<GivenMark>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT mark.mark_id, response_id, response.item_key, response.item_title,
                response.item_number, mark.outcome_values, mark.marked_at
         FROM ",
        changeable!("$4", "$1", "$2"),
        " AND ($3::uuid IS NULL OR mark.mark_id < $3) ORDER BY mark.mark_id DESC LIMIT $5"
    ))
    .bind(marker.kind())
    .bind(marker.uuid())
    .bind(before)
    .bind(examination)
    .bind(limit)
    .fetch_all(transaction)
    .await
}

/// Whether a mark of `response`, of the organisation `transaction` acts for,
/// stands as it is recorded, so that its marker cannot change it; `None` when
/// it holds no such response.
pub(crate) async fn load_stands_at_once(
    transaction: &mut PgConnection,
    response: ResponseToMarkId,
) -> Result<Option<bool>, sqlx::Error> {
    sqlx::query_scalar(concat!(
        "SELECT ",
        stands_at_once!("response.examination_id"),
        " FROM responses AS response WHERE response.response_id = $1"
    ))
    .bind(response)
    .fetch_optional(transaction)
    .await
}

/// Has `mark`, which is not stored yet, take the place of the one that its
/// marker gave the response in the same ranges before, if they did, which
/// counts no more.
pub(crate) async fn update_replaced(
    transaction: &mut PgConnection,
    mark: &Mark,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE marks SET replaced_at = $5
         WHERE response_id = $1 AND marked_by = $2 AND marked_by_id = $3
           AND outcome_ranges = $4 AND replaced_at IS NULL",
    )
    .bind(mark.response)
    .bind(mark.marked_by.kind())
    .bind(mark.marked_by.uuid())
    .bind(Json(&mark.ranges))
    .bind(mark.marked_at)
    .execute(transaction)
    .await?;
    Ok(())
}

/// Has the marks of `response` that count stand, as a third marker is shown
/// them, to decide.
pub(crate) async fn update_adjudicated(
    transaction: &mut PgConnection,
    response: ResponseToMarkId,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE marks SET adjudicated = true WHERE response_id = $1 AND counts")
        .bind(response)
        .execute(transaction)
        .await?;
    Ok(())
}

/// Has each mark of `responses`, but those that another took the place of,
/// count where it was given in the ranges that stand in the same place of
/// `ranges`, those of the version that scores the response. Returns the
/// responses of which a mark is changed.
pub(super) async fn update_ranges(
    transaction: &mut PgConnection,
    responses: &[ResponseToMarkId],
    ranges: &[Json<&OutcomeRanges>],
) -> Result<Vec<ResponseToMarkId>, sqlx::Error> {
    let mut changed = Vec::new();
    // Those that cease to count first, since a marker may have given both, and
    // has one that counts.
    for statement in [
        "UPDATE marks SET other_ranges = version.ranges
         FROM unnest($1::uuid[], $2::jsonb[]) AS version (response_id, ranges)
         WHERE marks.response_id = version.response_id AND marks.replaced_at IS NULL
           AND marks.outcome_ranges <> version.ranges
           AND marks.other_ranges IS DISTINCT FROM version.ranges
         RETURNING marks.response_id",
        "UPDATE marks SET other_ranges = NULL
         FROM unnest($1::uuid[], $2::jsonb[]) AS version (response_id, ranges)
         WHERE marks.response_id = version.response_id AND marks.replaced_at IS NULL
           AND marks.outcome_ranges = version.ranges AND marks.other_ranges IS NOT NULL
         RETURNING marks.response_id",
    ] {
        let updated: Vec<ResponseToMarkId> = sqlx::query_scalar(statement)
            .bind(responses)
            .bind(ranges)
            .fetch_all(&mut *transaction)
            .await?;
        changed.extend(updated);
    }
    Ok(changed)
}

/// The comments that the candidate of a settled response reads beside their
/// result.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub(crate) struct ShownComments {
    #[sqlx(rename = "response_id")]
    response: ResponseToMarkId,
    /// The attempt the response is of.
    #[sqlx(rename = "attempt_id", try_from = "String")]
    pub(crate) attempt: AttemptId,
    /// The item's number in the test, unless each attempt may be given its
    /// items in an order of its own.
    #[sqlx(rename = "item_number", try_from = "HeldNumber")]
    pub(crate) number: Option<u32>,
    /// In the order they were given.
    #[sqlx(skip)]
    pub(crate) comments: Vec<String>,
    /// Whether a score of the response was corrected after them.
    pub(crate) corrected: bool,
}

/// The comments that the candidate of `entry`, in an examination that shows
/// them and is marked under `settings`, reads: of each settled response that
/// has any, in the order its attempt presented them, those of the marks behind
/// its scores ([`settlements::marks_behind`]) whose markers were told that the
/// candidate may read them.
pub(crate) async fn list_shown(
    transaction: &mut PgConnection,
    entry: EntryId,
    settings: MarkingSettings,
) -> Result<Vec<ShownComments>, sqlx::Error> {
    let mut settled: Vec<ShownComments> = sqlx::query_as(
        "SELECT response.response_id, response.attempt_id, response.item_number,
                EXISTS (SELECT FROM corrections AS correction
                        WHERE correction.response_id = response.response_id
                          AND correction.other_ranges IS NULL) AS corrected
         FROM responses AS response
         WHERE response.entry_id = $1 AND response.state = 'settled'
         ORDER BY response.attempt_id, response.place",
    )
    .bind(entry)
    .fetch_all(&mut *transaction)
    .await?;
    let responses: Vec<_> = settled.iter().map(|one| one.response).collect();
    let mut marks: BTreeMap<ResponseToMarkId, Vec<Mark>> = BTreeMap::new();
    for mark in list_counted(transaction, &responses).await? {
        marks.entry(mark.response).or_default().push(mark);
    }
    for one in &mut settled {
        let given = marks.remove(&one.response).unwrap_or_default();
        one.comments = settlements::marks_behind(settings, given)
            .filter(|mark| mark.comment_shown)
            .filter_map(|mark| mark.comment)
            .collect();
    }
    settled.retain(|one| !one.comments.is_empty());
    Ok(settled)
}
