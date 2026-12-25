//! The retention of closed examinations: the days after its close at which
//! each is deleted, which an organisation has only once an administrator
//! gives it one, of 30 to 3,650 days. None is deleted sooner than
//! [`NOTICE`] after the retention was last changed, so that one given by
//! mistake is taken away in time. The queue's worker deletes them
//! ([`deletion`](super::deletion)), as work of the kind [`Kind::Deletions`],
//! queued at the close and at each change of the retention, due when the
//! first passes: an organisation costs nothing until then. The module owns
//! the columns `examination_retention_*` of the table `organizations`.

use serde::Serialize;
use sqlx::PgConnection;
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::id::{ExaminationId, StaffMemberId};
use crate::queue::{self, Kind};

/// The days of a retention, at least and at most: a month, in which a
/// result is marked, released, and asked about, and ten years, beyond which
/// one that is meant to end is a slip of the keyboard. Chosen.
pub const DAYS: std::ops::RangeInclusive<i32> = 30..=3650;

/// How long after the last change of the retention the first examination is
/// deleted at the earliest.
pub const NOTICE: time::Duration = time::Duration::days(7);

/// The time from the first deletion within which others are counted with it.
const COUNTED_WITH_THE_FIRST: time::Duration = time::Duration::days(1);

/// When the retention of a closed examination has passed, in SQL over
/// `examinations` and its row of `organizations`, with the seconds of
/// [`NOTICE`] as `$1`. It keeps the order of `closed_at`, so that the
/// examinations closed first are those deleted first.
macro_rules! passes_at {
    () => {
        "greatest(closed_at + make_interval(days => examination_retention_days),
                  examination_retention_set_at + make_interval(secs => $1))"
    };
}

/// Gives the organisation `transaction` acts for the retention `days`, set
/// by the administrator `set_by`, or with `None` takes it away, and returns
/// whether that changed it.
///
/// # Errors
///
/// Returns the database's error.
pub async fn update(
    transaction: &mut PgConnection,
    days: Option<i32>,
    set_by: StaffMemberId,
) -> Result<bool, sqlx::Error> {
    let changed = sqlx::query(
        "UPDATE organizations
         SET examination_retention_days = $1,
             examination_retention_set_at = CASE WHEN $1 IS NOT NULL THEN $2 END,
             examination_retention_set_by = CASE WHEN $1 IS NOT NULL THEN $3 END
         WHERE examination_retention_days IS DISTINCT FROM $1",
    )
    .bind(days)
    .bind(OffsetDateTime::now_utc())
    .bind(set_by.uuid())
    .execute(&mut *transaction)
    .await?
    .rows_affected()
        > 0;
    if changed {
        queue_first(transaction).await?;
    }
    Ok(changed)
}

/// Queues the deletion of the closed examination of the organisation
/// `transaction` acts for whose retention passes first, if they have one.
/// The retention stays until the transaction ends, so that a change of it
/// finds an examination `transaction` closes, or is found here.
///
/// # Errors
///
/// Returns the database's error.
pub async fn queue_first(transaction: &mut PgConnection) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT FROM organizations FOR SHARE")
        .execute(&mut *transaction)
        .await?;
    if let Some(due) = load_due(transaction).await? {
        queue::insert(transaction, Kind::Deletions, due).await?;
    }
    Ok(())
}

/// When the first retention of a closed examination of the organisation
/// `transaction` acts for passes, or `None` when they have none or none is
/// closed.
///
/// # Errors
///
/// Returns the database's error.
pub async fn load_due(
    transaction: &mut PgConnection,
) -> Result<Option<OffsetDateTime>, sqlx::Error> {
    sqlx::query_scalar(concat!(
        "SELECT ",
        passes_at!(),
        " FROM organizations,
               (SELECT closed_at FROM examinations WHERE closed_at IS NOT NULL
                ORDER BY closed_at LIMIT 1) AS first
          WHERE examination_retention_days IS NOT NULL"
    ))
    .bind(NOTICE.as_seconds_f64())
    .fetch_optional(transaction)
    .await
}

/// When the retention of the examination `examination`, of the organisation
/// `transaction` acts for, passes, or `None` when it has none.
///
/// # Errors
///
/// Returns the database's error.
pub async fn load_passing(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<Option<OffsetDateTime>, sqlx::Error> {
    sqlx::query_scalar(concat!(
        "SELECT ",
        passes_at!(),
        " FROM examinations, organizations
          WHERE examination_id = $2 AND closed_at IS NOT NULL
              AND examination_retention_days IS NOT NULL"
    ))
    .bind(NOTICE.as_seconds_f64())
    .bind(examination.uuid())
    .fetch_optional(transaction)
    .await
}

/// The first `limit` closed examinations of the organisation `transaction`
/// acts for whose retention has passed at `now` and whose deletion is not
/// under way, each with the administrator who set it.
///
/// # Errors
///
/// Returns the database's error.
pub async fn list_passed(
    transaction: &mut PgConnection,
    now: OffsetDateTime,
    limit: i64,
) -> Result<Vec<(ExaminationId, StaffMemberId)>, sqlx::Error> {
    let passed: Vec<(Uuid, Uuid)> = sqlx::query_as(concat!(
        "SELECT examination_id, examination_retention_set_by
         FROM organizations,
              (SELECT examination_id, closed_at FROM examinations
               WHERE closed_at IS NOT NULL
                   AND NOT EXISTS (
                       SELECT FROM kernel_requests AS asked
                       WHERE asked.examination_id = examinations.examination_id
                           AND asked.asked = 'expiry')
               ORDER BY closed_at, examination_id LIMIT $3) AS first
         WHERE examination_retention_days IS NOT NULL AND ",
        passes_at!(),
        " <= $2
         ORDER BY closed_at, examination_id"
    ))
    .bind(NOTICE.as_seconds_f64())
    .bind(now)
    .bind(limit)
    .fetch_all(transaction)
    .await?;
    Ok(passed
        .into_iter()
        .map(|(examination, set_by)| {
            (
                ExaminationId::from(examination),
                StaffMemberId::from(set_by),
            )
        })
        .collect())
}

/// The closed examination that is deleted first, once its retention has
/// passed.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct NextExaminationDeletion {
    /// When it is deleted at the earliest.
    #[serde(with = "time::serde::rfc3339")]
    deletes_at: OffsetDateTime,
    /// The examination.
    examination: ExaminationId,
    /// Its title.
    title: String,
    /// The closed examinations deleted within 24 hours from then, it
    /// included.
    #[schema(minimum = 1)]
    count: i64,
}

/// The first deletion of a closed examination of the organisation
/// `transaction` acts for, or `None` when they have no retention or none is
/// closed.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn load_next(
    transaction: &mut PgConnection,
) -> Result<Option<NextExaminationDeletion>, sqlx::Error> {
    let next: Option<(OffsetDateTime, Uuid, String, i64)> = sqlx::query_as(concat!(
        "WITH closed AS (
             SELECT examination_id, title, closed_at, ",
        passes_at!(),
        " AS deletes_at
             FROM examinations, organizations
             WHERE closed_at IS NOT NULL AND examination_retention_days IS NOT NULL)
         SELECT deletes_at, examination_id, title,
                (SELECT count(*) FROM closed
                 WHERE closed.deletes_at < first.deletes_at + make_interval(secs => $2))
         FROM closed AS first ORDER BY closed_at, examination_id LIMIT 1"
    ))
    .bind(NOTICE.as_seconds_f64())
    .bind(COUNTED_WITH_THE_FIRST.as_seconds_f64())
    .fetch_optional(transaction)
    .await?;
    Ok(next.map(
        |(deletes_at, examination, title, count)| NextExaminationDeletion {
            deletes_at,
            examination: ExaminationId::from(examination),
            title,
            count,
        },
    ))
}
