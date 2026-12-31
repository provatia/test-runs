//! The launches of learners whose attempt the kernel may have started and
//! the tool has not recorded. A launch is stored here before it asks the
//! kernel for anything, and leaves in the transaction that records its
//! attempt or in a later one, so that whoever reads an event of an attempt
//! finds one or the other, however long the launch takes. One whose launch
//! never ends is settled an hour after it began.

use std::time::Duration;

use provatia_kernel_client::{AttemptId, CandidateId, DeliveryId};
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;

use crate::attempts::LaunchedAttempt;
use crate::database::registration_transaction;
use crate::id::RegistrationId;

/// How long after it began a launch that has not ended was cut off: longer
/// than any can run, whose requests each end within a minute. An event read
/// after the launch began finds its attempt at once, so that of its scores
/// only one whose event was read before waits for this.
const LONGEST_LAUNCH: Duration = Duration::from_hours(1);

/// The tool's identifier of a learner's launches under way in a delivery.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct StartId(i64);

/// An attempt, and when the kernel started it.
pub(crate) type StartedAttempt = (AttemptId, OffsetDateTime);

/// A learner's launches under way in a delivery.
#[derive(Debug)]
pub(crate) struct Start {
    pub(crate) id: StartId,
    pub(crate) delivery: DeliveryId,
    pub(crate) candidate: CandidateId,
    /// How many there are.
    launches: i32,
}

/// A launch under way, as the launch itself holds it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Launching {
    pub(crate) start: StartId,
    /// How many deletions had been read when the kernel last held the attempt
    /// to record.
    pub(crate) deletions: i32,
}

/// Which launches under way are asked for.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Starts<'a> {
    /// All of the learning platform.
    All,
    /// Those of these candidates.
    Of(&'a [CandidateId]),
    /// Those cut off, the latest of which began over [`LONGEST_LAUNCH`] ago.
    CutOff,
}

/// Stores that a launch of `launched` through the learning platform of
/// `registration_id` is about to ask the kernel for an attempt of
/// `candidate` in `delivery`. Several of one learner share a row, which
/// keeps what the latest declared.
///
/// # Errors
///
/// Returns a failure of the database.
pub(crate) async fn insert(
    pool: &PgPool,
    registration_id: RegistrationId,
    (delivery, candidate): (&DeliveryId, &CandidateId),
    launched: &LaunchedAttempt,
) -> Result<Launching, sqlx::Error> {
    let mut transaction = registration_transaction(pool, registration_id).await?;
    let (id, deletions) = sqlx::query_as(
        "INSERT INTO launch_starts
             (registration_id, candidate, delivery_id, deployment_id, subject, line_item, launches)
         VALUES ($1, $2, $3, $4, $5, $6, 1)
         ON CONFLICT ON CONSTRAINT launch_starts_learner DO UPDATE
         SET deployment_id = excluded.deployment_id, line_item = excluded.line_item,
             launches = launch_starts.launches + 1, started_at = now()
         RETURNING launch_start_id, deletions",
    )
    .bind(registration_id.0)
    .bind(candidate.as_str())
    .bind(delivery.as_str())
    .bind(&launched.deployment_id)
    .bind(&launched.subject)
    .bind(launched.line_item.as_ref().map(reqwest::Url::as_str))
    .fetch_one(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(Launching {
        start: StartId(id),
        deletions,
    })
}

/// How many deletions have been read since `start` was stored, whose row
/// stays locked until the transaction of `connection` ends; `None` once it
/// is settled.
///
/// # Errors
///
/// Returns a failure of the database.
pub(crate) async fn load_deletions(
    connection: &mut PgConnection,
    start: StartId,
) -> Result<Option<i32>, sqlx::Error> {
    sqlx::query_scalar("SELECT deletions FROM launch_starts WHERE launch_start_id = $1 FOR UPDATE")
        .bind(start.0)
        .fetch_optional(connection)
        .await
}

/// Tells each launch under way through the learning platform of
/// `registration_id` that the attempt it is about to record may be deleted.
///
/// # Errors
///
/// Returns a failure of the database.
pub(crate) async fn update_deletions(
    connection: &mut PgConnection,
    registration_id: RegistrationId,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE launch_starts SET deletions = deletions + 1 WHERE registration_id = $1")
        .bind(registration_id.0)
        .execute(connection)
        .await
        .map(drop)
}

/// Ends one launch of `start`, whose attempt is recorded, by the transaction
/// of `connection` at the latest, or for which the kernel started none, and
/// deletes the row with its last.
///
/// # Errors
///
/// Returns a failure of the database.
pub(crate) async fn end(connection: &mut PgConnection, start: StartId) -> Result<(), sqlx::Error> {
    // A row that another launch's end has locked is compared again as that
    // leaves it.
    sqlx::query(
        "MERGE INTO launch_starts USING (VALUES ($1::bigint)) AS ended (id) ON launch_start_id = id
         WHEN MATCHED AND launches = 1 THEN DELETE
         WHEN MATCHED THEN UPDATE SET launches = launches - 1",
    )
    .bind(start.0)
    .execute(connection)
    .await
    .map(drop)
}

/// Those of `attempts` that the tool has not recorded, through any learning
/// platform of the tenant, if a launch through that of `registration_id` is
/// under way; else none.
///
/// # Errors
///
/// Returns a failure of the database.
pub(crate) async fn load_unrecorded(
    pool: &PgPool,
    registration_id: RegistrationId,
    attempts: &[&str],
) -> Result<Vec<AttemptId>, sqlx::Error> {
    let mut transaction = registration_transaction(pool, registration_id).await?;
    let unrecorded: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT attempt_id FROM unnest($2::text[]) AS named (attempt_id)
         WHERE EXISTS (SELECT FROM launch_starts WHERE registration_id = $1)
             AND NOT EXISTS (SELECT FROM attempts WHERE attempts.attempt_id = named.attempt_id)",
    )
    .bind(registration_id.0)
    .bind(attempts)
    .fetch_all(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(unrecorded.into_iter().map(AttemptId::from).collect())
}

/// The launches under way through the learning platform of
/// `registration_id` that `starts` asks for.
///
/// # Errors
///
/// Returns a failure of the database.
pub(crate) async fn list(
    pool: &PgPool,
    registration_id: RegistrationId,
    starts: Starts<'_>,
) -> Result<Vec<Start>, sqlx::Error> {
    let candidates: Option<Vec<&str>> = match starts {
        Starts::Of(candidates) => Some(candidates.iter().map(CandidateId::as_str).collect()),
        Starts::All | Starts::CutOff => None,
    };
    let least_age = match starts {
        Starts::CutOff => LONGEST_LAUNCH,
        Starts::All | Starts::Of(_) => Duration::ZERO,
    };
    let mut transaction = registration_transaction(pool, registration_id).await?;
    let rows: Vec<(i64, String, String, i32)> = sqlx::query_as(
        "SELECT launch_start_id, delivery_id, candidate, launches FROM launch_starts
         WHERE registration_id = $1 AND ($2::text[] IS NULL OR candidate = ANY($2))
             AND started_at <= now() - make_interval(secs => $3)",
    )
    .bind(registration_id.0)
    .bind(candidates)
    .bind(least_age.as_secs_f64())
    .fetch_all(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(rows
        .into_iter()
        .map(|(id, delivery, candidate, launches)| Start {
            id: StartId(id),
            delivery: DeliveryId::from(delivery),
            candidate: CandidateId::from(candidate),
            launches,
        })
        .collect())
}

/// Records each of `attempts` as launched by the launch under way beside it.
/// One recorded meanwhile stays as it is, and so does one whose launch has
/// ended, which recorded it.
///
/// # Errors
///
/// Returns a failure of the database.
pub(crate) async fn record(
    connection: &mut PgConnection,
    attempts: &[(StartedAttempt, StartId)],
) -> Result<(), sqlx::Error> {
    let ids: Vec<&str> = attempts.iter().map(|((id, _), _)| id.as_str()).collect();
    let times: Vec<OffsetDateTime> = attempts.iter().map(|((_, at), _)| *at).collect();
    let starts: Vec<i64> = attempts.iter().map(|(_, start)| start.0).collect();
    sqlx::query(
        "WITH launched AS (
             SELECT attempt_id, created_at, registration_id, delivery_id, deployment_id, subject,
                 line_item
             FROM unnest($1::text[], $2::timestamptz[], $3::bigint[])
                 AS started (attempt_id, created_at, launch_start_id)
             JOIN launch_starts USING (launch_start_id)
         ), recorded AS (
             INSERT INTO attempts (attempt_id, registration_id, delivery_id, subject, created_at)
             SELECT attempt_id, registration_id, delivery_id, subject, created_at FROM launched
             ON CONFLICT (attempt_id) DO NOTHING
             RETURNING attempt_id
         )
         INSERT INTO attempt_line_items (attempt_id, line_item, registration_id, deployment_id)
         SELECT attempt_id, line_item, registration_id, deployment_id
         FROM launched JOIN recorded USING (attempt_id)
         WHERE line_item IS NOT NULL",
    )
    .bind(ids)
    .bind(times)
    .bind(starts)
    .execute(connection)
    .await
    .map(drop)
}

/// Deletes `starts`, which are settled, but for those a launch has joined or
/// left since they were listed.
///
/// # Errors
///
/// Returns a failure of the database.
pub(crate) async fn delete(
    connection: &mut PgConnection,
    starts: &[Start],
) -> Result<(), sqlx::Error> {
    let (ids, launches): (Vec<i64>, Vec<i32>) = starts
        .iter()
        .map(|start| (start.id.0, start.launches))
        .unzip();
    sqlx::query(
        "DELETE FROM launch_starts
         USING unnest($1::bigint[], $2::integer[]) AS listed (id, launches)
         WHERE launch_start_id = listed.id AND launch_starts.launches = listed.launches",
    )
    .bind(ids)
    .bind(launches)
    .execute(connection)
    .await
    .map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registrations::tests::register;
    use provatia_lti_tool_testing::ToolDatabase;
    use provatia_service_testing::wait_for_locks;

    /// Two launches of one learner share a row, which the last to end
    /// deletes, also where they end at once; one settled between them stays,
    /// since it was listed with fewer launches.
    #[tokio::test]
    async fn the_launches_of_a_learner_share_a_row_until_the_last_has_ended() {
        let database = ToolDatabase::create().await;
        let pool = &database.pool;
        let registration = register(pool, "client-1").await;
        let (delivery, candidate) = (
            DeliveryId::from("dlv_01m92q79rwft48nwwxbdjt2j29".to_owned()),
            CandidateId::from("candidate-1".to_owned()),
        );
        let launched = LaunchedAttempt {
            deployment_id: "deployment-1".to_owned(),
            subject: "learner-1".to_owned(),
            line_item: None,
        };
        let begin = async || {
            insert(pool, registration, (&delivery, &candidate), &launched)
                .await
                .expect("a launch under way")
        };
        let left = async || {
            list(pool, registration, Starts::All)
                .await
                .expect("the launches under way")
        };
        let first = begin().await;
        let listed = left().await;
        assert_eq!(begin().await, first);

        for (settled, still_left) in [(listed, 1), (Vec::new(), 0)] {
            let mut transaction = registration_transaction(pool, registration)
                .await
                .expect("a transaction");
            delete(&mut transaction, &settled)
                .await
                .expect("a deletion of the row as it was listed");
            end(&mut transaction, first.start).await.expect("an end");
            transaction.commit().await.expect("a commit");
            assert_eq!(left().await.len(), still_left);
        }

        begin().await;
        let start = begin().await.start;
        let ending = async || {
            let mut transaction = registration_transaction(pool, registration).await?;
            end(&mut transaction, start).await?;
            Ok::<_, sqlx::Error>(transaction)
        };
        let one = ending().await.expect("an end");
        let (committed, other) = tokio::join!(
            async {
                wait_for_locks(pool, 1).await;
                one.commit().await
            },
            async { ending().await?.commit().await }
        );
        committed.expect("a commit");
        other.expect("the other end");
        assert_eq!(left().await.len(), 0);
    }
}
