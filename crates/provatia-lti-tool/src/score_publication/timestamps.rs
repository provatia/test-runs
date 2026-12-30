//! The latest timestamp a score was sent with, for each attempt and line
//! item. Assignment and Grade Services 2.0, section 3.4.9, requires the
//! timestamps of one line item and user to be strictly increasing, and a
//! score sent again after a failure or a stop is a new update. They are a
//! second apart, since a learning platform may keep whole seconds: Moodle
//! answers 409 to a second score of one second.

use sqlx::PgPool;
use time::OffsetDateTime;

use super::queue::ClaimedScore;
use crate::database::registration_transaction;
use crate::id::RegistrationId;

/// Records and returns the timestamp to send `claimed` with: the time of
/// its event, to the millisecond, or 1 s after the latest timestamp sent
/// for its line item and user on the learning platform of
/// `registration_id` when that time is earlier. It is recorded before the
/// score is sent, so that a score the learning platform accepted is never
/// sent again with the same timestamp. Returns `None`, recording nothing,
/// when the score has no points, unless `has_points`, and none was sent
/// before that it would clear, or when the tool no longer holds the score's
/// attempt, whose line item the statement locks, so that an erasure either
/// precedes it or deletes what it recorded.
///
/// # Errors
///
/// Returns a failure of the database.
pub(super) async fn update(
    pool: &PgPool,
    registration_id: RegistrationId,
    claimed: &ClaimedScore,
    has_points: bool,
) -> Result<Option<OffsetDateTime>, sqlx::Error> {
    let mut transaction = registration_transaction(pool, registration_id).await?;
    let sent_at = sqlx::query_scalar(
        "WITH latest AS (
             SELECT max(sent_at) + interval '1 second' AS next
             FROM attempts JOIN attempt_line_items AS sent USING (attempt_id)
             WHERE sent.registration_id = $1 AND subject = $3 AND line_item = $2
         )
         UPDATE attempt_line_items
         SET sent_at = greatest(date_trunc('milliseconds', $5), latest.next,
                                attempt_line_items.sent_at + interval '1 second')
         FROM latest
         WHERE attempt_id = $4 AND line_item = $2 AND ($6 OR latest.next IS NOT NULL)
         RETURNING sent_at",
    )
    .bind(registration_id.0)
    .bind(claimed.line_item.as_str())
    .bind(&claimed.subject)
    .bind(claimed.score.attempt.as_str())
    .bind(claimed.score.occurred_at)
    .bind(has_points)
    .fetch_optional(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(sent_at)
}
