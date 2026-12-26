//! Marks: a marker's value for each outcome of a response to mark, with an
//! optional comment. One whose scores the kernel refused counts as none
//! ([`settlements`](super::settlements)). The module owns the table `marks`.

pub(crate) mod endpoints;

use std::collections::BTreeMap;

use provatia_kernel_client::AttemptId;
use serde_json::Value;
use sqlx::PgConnection;
use sqlx::types::Json;
use time::OffsetDateTime;

use super::HeldNumber;
use crate::id::{EntryId, MarkId, OrganizationId, ResponseToMarkId};
use crate::marking::outcome_values::OutcomeValues;
use crate::marking::settlements::Refusal;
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
    /// What the marker noted, if anything.
    pub comment: Option<String>,
    /// Whether the marker was told that the candidate may read the comment.
    pub comment_shown: bool,
    /// When the marker gave it.
    pub marked_at: OffsetDateTime,
    /// Why the kernel refused its scores, if it did.
    pub refusal: Option<String>,
}

/// Inserts `mark` in the organisation `transaction` acts for.
///
/// # Errors
///
/// Returns the database's error, a second mark of one marker for one
/// response included, unless the kernel refused the first.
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
    // What the kernel refused before stays refused under every version.
    sqlx::query(
        "WITH marks_before AS (
             UPDATE marks SET refused_version = NULL
             WHERE response_id = $3 AND refused_version IS NOT NULL),
         corrections_before AS (
             UPDATE corrections SET refused_version = NULL
             WHERE response_id = $3 AND refused_version IS NOT NULL)
         INSERT INTO marks
           (organization_id, mark_id, response_id, marked_by, marked_by_id, outcome_values,
            comment, comment_shown, marked_at, refusal)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
    )
    .bind(organization)
    .bind(mark.id)
    .bind(mark.response)
    .bind(mark.marked_by.kind())
    .bind(mark.marked_by.uuid())
    .bind(Json(values))
    .bind(&mark.comment)
    .bind(mark.comment_shown)
    .bind(mark.marked_at)
    .bind(&mark.refusal)
    .execute(transaction)
    .await?;
    Ok(())
}

/// The marks of `responses`, in the order they were given.
pub(crate) async fn list(
    transaction: &mut PgConnection,
    responses: &[ResponseToMarkId],
) -> Result<Vec<Mark>, sqlx::Error> {
    sqlx::query_as(
        "SELECT mark_id, response_id, marked_by AS actor, marked_by_id AS actor_id,
                outcome_values, comment, comment_shown, marked_at, refusal
         FROM marks WHERE response_id = ANY($1) ORDER BY marked_at",
    )
    .bind(responses)
    .fetch_all(transaction)
    .await
}

/// Those of the marks of `response` that count, in the order they were
/// given.
pub(crate) async fn list_counted(
    transaction: &mut PgConnection,
    response: ResponseToMarkId,
) -> Result<Vec<Mark>, sqlx::Error> {
    let mut marks = list(transaction, &[response]).await?;
    marks.retain(|mark| mark.refusal.is_none());
    Ok(marks)
}

/// Has each of `marks` count no more, whose scores the kernel refused as
/// `refusal` says.
pub(crate) async fn update_refusal(
    transaction: &mut PgConnection,
    marks: &[MarkId],
    refusal: &Refusal,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE marks SET refusal = $2, refused_version = $3 WHERE mark_id = ANY($1)")
        .bind(marks)
        .bind(&refusal.why)
        .bind(refusal.version)
        .execute(transaction)
        .await?;
    Ok(())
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
                          AND correction.refusal IS NULL) AS corrected
         FROM responses AS response
         CROSS JOIN LATERAL (
             SELECT mark.comment
             FROM (SELECT comment, comment_shown,
                          row_number() OVER (ORDER BY marked_at) AS place,
                          count(*) OVER () AS marks
                   FROM marks
                   WHERE marks.response_id = response.response_id AND refusal IS NULL) AS mark
             WHERE (mark.marks < 3 OR mark.place = 3)
               AND mark.comment_shown AND mark.comment IS NOT NULL
             ORDER BY mark.place DESC LIMIT 1) AS shown
         WHERE response.entry_id = $1 AND response.state = 'settled'
         ORDER BY response.response_id",
    )
    .bind(entry)
    .fetch_all(transaction)
    .await
}
