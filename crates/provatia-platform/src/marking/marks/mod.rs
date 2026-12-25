//! Marks: a marker's value for each outcome of a response to mark, with an
//! optional comment. A mark that settles its response is pending from
//! before the kernel is asked to take its scores until it is recorded, and
//! counts as none meanwhile ([`settlements`](super::settlements)). The
//! module owns the table `marks`.

pub(crate) mod endpoints;

use std::collections::BTreeMap;

use provatia_kernel_client::{AttemptId, QtiValue};
use serde_json::Value;
use sqlx::PgConnection;
use sqlx::types::Json;
use time::OffsetDateTime;

use super::HeldNumber;
use crate::id::{EntryId, MarkId, OrganizationId, ResponseToMarkId};
use crate::kernel::SETTLING_TIME;
use crate::queue::{self, Kind};
use crate::records::StaffActor;

/// A value for each outcome of a response, by its identifier, each in the
/// JSON binding of QTI values.
pub type OutcomeValues = BTreeMap<String, QtiValue>;

/// A mark to insert.
#[derive(Debug, Clone, PartialEq)]
pub struct NewMark<'a> {
    /// The response it marks.
    pub response: ResponseToMarkId,
    /// The marker.
    pub marker: StaffActor,
    /// A value for each outcome.
    pub values: &'a OutcomeValues,
    /// What the marker notes, if anything.
    pub comment: Option<&'a str>,
    /// Whether the marker was told that the candidate may read the comment.
    pub comment_shown: bool,
    /// Whether it awaits the kernel.
    pub pending: bool,
}

/// A mark.
#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub(crate) struct Mark {
    /// Its identifier.
    #[sqlx(rename = "mark_id")]
    pub(crate) id: MarkId,
    /// The response it marks.
    #[sqlx(rename = "response_id")]
    pub(crate) response: ResponseToMarkId,
    /// The marker.
    #[sqlx(flatten)]
    pub(crate) marker: StaffActor,
    /// A value for each outcome.
    #[sqlx(rename = "outcome_values", json)]
    pub(crate) values: OutcomeValues,
    /// What the marker noted, if anything.
    pub(crate) comment: Option<String>,
    /// When the marker gave it.
    pub(crate) recorded_at: OffsetDateTime,
}

/// The columns of a [`Mark`].
macro_rules! mark_columns {
    () => {
        "mark_id, response_id, marker AS actor, marker_id AS actor_id, outcome_values, comment,
         recorded_at"
    };
}

/// Inserts `mark` in the organisation `transaction` acts for, and returns
/// its identifier.
///
/// # Errors
///
/// Returns the database's error, a second recorded mark of one marker for
/// one response included.
pub async fn insert(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    mark: &NewMark<'_>,
) -> Result<MarkId, sqlx::Error> {
    let id = MarkId::generate();
    let recorded_at = OffsetDateTime::now_utc();
    let values: BTreeMap<&String, &Value> = mark
        .values
        .iter()
        .map(|(outcome, value)| (outcome, &value.0))
        .collect();
    sqlx::query(
        "INSERT INTO marks
           (organization_id, mark_id, response_id, marker, marker_id, outcome_values, comment,
            comment_shown, pending, recorded_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
    )
    .bind(organization)
    .bind(id)
    .bind(mark.response)
    .bind(mark.marker.kind())
    .bind(mark.marker.uuid())
    .bind(Json(values))
    .bind(mark.comment)
    .bind(mark.comment_shown)
    .bind(mark.pending)
    .bind(recorded_at)
    .execute(&mut *transaction)
    .await?;
    if mark.pending {
        queue::insert(transaction, Kind::Marks, recorded_at + SETTLING_TIME).await?;
    }
    Ok(id)
}

/// When the first of the pending marks of the organisation `transaction` acts
/// for is to be settled, or `None` when it has none.
pub(crate) async fn load_due(
    transaction: &mut PgConnection,
) -> Result<Option<OffsetDateTime>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT min(recorded_at) + make_interval(secs => $1) FROM marks WHERE pending",
    )
    .bind(SETTLING_TIME.as_seconds_f64())
    .fetch_one(transaction)
    .await
}

/// The recorded marks of `responses`, in the order they were given.
pub(crate) async fn list(
    transaction: &mut PgConnection,
    responses: &[ResponseToMarkId],
) -> Result<Vec<Mark>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT ",
        mark_columns!(),
        " FROM marks WHERE response_id = ANY($1) AND NOT pending ORDER BY mark_id"
    ))
    .bind(responses)
    .fetch_all(transaction)
    .await
}

/// A comment that the candidate of a response reads beside their result.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub(crate) struct ShownComment {
    /// The attempt the response is of.
    #[sqlx(rename = "attempt_id", try_from = "String")]
    pub(crate) attempt: AttemptId,
    /// The item's number in the test, unless each attempt may be given its
    /// items in an order of its own.
    #[sqlx(rename = "item_number", try_from = "HeldNumber")]
    pub(crate) number: Option<u32>,
    /// The comment.
    pub(crate) comment: String,
    /// Whether a score of the response was corrected after it.
    pub(crate) corrected: bool,
}

/// The comments that the candidate of `entry`, in an examination that shows
/// them, reads: of each settled response, in the order its attempt presented
/// them, the last of the marks its score came from, where its marker was told
/// that the candidate may read it. The score comes from every mark, or from
/// the third alone, the adjudicator's.
///
/// The identifiers of an attempt's responses rise in that order: they are
/// given in one call as the attempt completes, one after another as the
/// kernel's result lists its items.
pub(crate) async fn list_shown(
    transaction: &mut PgConnection,
    entry: EntryId,
) -> Result<Vec<ShownComment>, sqlx::Error> {
    sqlx::query_as(
        "SELECT response.attempt_id, response.item_number, shown.comment,
                EXISTS (SELECT FROM corrections AS correction
                        WHERE correction.response_id = response.response_id
                          AND NOT correction.pending) AS corrected
         FROM responses AS response
         CROSS JOIN LATERAL (
             SELECT mark.comment
             FROM (SELECT mark_id, comment, comment_shown,
                          row_number() OVER (ORDER BY mark_id) AS place,
                          count(*) OVER () AS marks
                   FROM marks
                   WHERE marks.response_id = response.response_id AND NOT pending) AS mark
             WHERE (mark.marks < 3 OR mark.place = 3)
               AND mark.comment_shown AND mark.comment IS NOT NULL
             ORDER BY mark.mark_id DESC LIMIT 1) AS shown
         WHERE response.entry_id = $1 AND response.state = 'settled'
         ORDER BY response.response_id",
    )
    .bind(entry)
    .fetch_all(transaction)
    .await
}

/// The pending marks of `response`, or of every response of the
/// organisation `transaction` acts for, in the order they were given.
pub(crate) async fn list_pending(
    transaction: &mut PgConnection,
    response: Option<ResponseToMarkId>,
) -> Result<Vec<Mark>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT ",
        mark_columns!(),
        " FROM marks WHERE pending AND ($1::uuid IS NULL OR response_id = $1) ORDER BY mark_id"
    ))
    .bind(response)
    .fetch_all(transaction)
    .await
}

/// Records the pending mark `mark`.
///
/// # Errors
///
/// Returns the database's error, the mark not being pending included.
pub(crate) async fn update_pending(
    transaction: &mut PgConnection,
    mark: MarkId,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE marks SET pending = false WHERE mark_id = $1 AND pending RETURNING mark_id")
        .bind(mark)
        .fetch_one(transaction)
        .await
        .map(|_| ())
}

/// Deletes the pending marks `marks`.
pub(crate) async fn delete_pending(
    transaction: &mut PgConnection,
    marks: &[MarkId],
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM marks WHERE mark_id = ANY($1) AND pending")
        .bind(marks)
        .execute(transaction)
        .await?;
    Ok(())
}

/// Deletes every pending mark of `response`.
pub(crate) async fn delete_pending_of(
    transaction: &mut PgConnection,
    response: ResponseToMarkId,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM marks WHERE response_id = $1 AND pending")
        .bind(response)
        .execute(transaction)
        .await?;
    Ok(())
}
