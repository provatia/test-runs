//! For each learning platform, the position in its tenant's event log after
//! which the tool reads next, and the scores of the events read that the tool
//! has not published: for each line item and user, the latest of the latest
//! attempt that has one. Each function is one statement or one transaction,
//! so none holds a lock while the tool makes a request.

use std::time::Duration;

use provatia_kernel_client::{AttemptId, DeliveryId, EventPosition};
use reqwest::Url;
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;

use super::Unrecorded;
use super::results::ResultRevision;
use crate::attempts;
use crate::database::registration_transaction;
use crate::id::RegistrationId;
use crate::starts;

/// When a score whose publication failed is tried again
/// (`specs/lti/score-publication` "Learning platform temporarily
/// unavailable").
pub const RETRIES: RetrySchedule = RetrySchedule {
    first_wait: Duration::from_mins(1),
    longest_wait: Duration::from_hours(1),
    period: Duration::from_hours(7 * 24),
};

/// A score to publish: of the result of `attempt`, as of the event at
/// `occurred_at`.
#[derive(Debug, PartialEq)]
pub struct PendingScore {
    /// The attempt whose result the event concerns.
    pub attempt: AttemptId,
    /// When the event was recorded, the earliest timestamp the score may
    /// carry.
    pub occurred_at: OffsetDateTime,
}

/// The tool's identifier of a pending score.
#[derive(Debug, PartialEq)]
pub struct PendingScoreId(i64);

/// A pending score that this instance has claimed.
#[derive(Debug, PartialEq)]
pub struct ClaimedScore {
    /// The pending score's identifier.
    pub id: PendingScoreId,
    /// The registration of its learning platform.
    pub registration_id: RegistrationId,
    /// The deployment of the attempt's latest launch with the line item when
    /// its event was read.
    pub deployment_id: String,
    /// The line item the score goes to, which a launch of the attempt
    /// declared.
    pub line_item: Url,
    /// The learner's subject claim, the score's user.
    pub subject: String,
    /// The attempt and time to publish the score of.
    pub score: PendingScore,
    /// Whether it was held together with others, which an answer of the
    /// learning platform to its publication ends.
    pub after_hold: bool,
}

/// When a score whose publication failed is tried again, or the scores held
/// together: after `first_wait`, then after twice the previous wait up to
/// `longest_wait`, until `period` has passed since the first failure.
#[derive(Debug)]
pub struct RetrySchedule {
    pub(crate) first_wait: Duration,
    pub(crate) longest_wait: Duration,
    pub(crate) period: Duration,
}

/// What the kernel held once and holds no more.
#[derive(Debug, Default)]
pub struct Gone {
    /// Attempts, such as those of a candidate it erased.
    pub attempts: Vec<AttemptId>,
    /// The deliveries deleted, each with every attempt of it.
    pub deliveries: Vec<DeliveryId>,
}

impl Gone {
    fn is_empty(&self) -> bool {
        self.attempts.is_empty() && self.deliveries.is_empty()
    }
}

/// What became of a score whose publication failed.
#[derive(Debug, PartialEq)]
pub enum Retry {
    /// It is held back until it is next tried.
    Scheduled,
    /// Its schedule's period has passed since its first failure, so it was
    /// deleted.
    Expired,
    /// A later score of its line item and user replaced it while it was
    /// published, or it was deleted with its attempt, so the failure was not
    /// recorded.
    Replaced,
}

/// The position stored for the learning platform of `registration_id`, or
/// `None` to read from the log's beginning.
///
/// # Errors
///
/// Returns a failure of the database.
pub async fn load_position(
    pool: &PgPool,
    registration_id: RegistrationId,
) -> Result<Option<EventPosition>, sqlx::Error> {
    let mut transaction = registration_transaction(pool, registration_id).await?;
    let stored: Option<String> =
        sqlx::query_scalar("SELECT position FROM event_positions WHERE registration_id = $1")
            .bind(registration_id.0)
            .fetch_optional(&mut *transaction)
            .await?;
    transaction.commit().await?;
    Ok(stored.map(EventPosition::from))
}

/// Moves the position of `registration_id`'s learning platform from `read`,
/// the position the events were read after, to `next`, records the attempts
/// of `unrecorded` and deletes its launches settled, deletes the attempts that
/// are `gone`, and adds the scores of `results`, in kernel order, as `insert`
/// does, in one transaction. A deleted attempt takes its pending scores and
/// its line items along, whichever learning platform it was launched through.
/// Returns `false`, having changed nothing, when the stored position is no
/// longer `read` because another instance moved it first, so that each event
/// is applied once.
///
/// # Errors
///
/// Returns a failure of the database.
pub async fn update_position(
    pool: &PgPool,
    registration_id: RegistrationId,
    read: Option<&EventPosition>,
    next: &EventPosition,
    results: &[ResultRevision],
    gone: &Gone,
    unrecorded: &Unrecorded,
) -> Result<bool, sqlx::Error> {
    let mut transaction = registration_transaction(pool, registration_id).await?;
    let moved = sqlx::query(
        "INSERT INTO event_positions (registration_id, position) VALUES ($1, $3)
         ON CONFLICT (registration_id) DO UPDATE SET position = excluded.position
         WHERE event_positions.position IS NOT DISTINCT FROM $2",
    )
    .bind(registration_id.0)
    .bind(read.map(EventPosition::as_str))
    .bind(next.as_str())
    .execute(&mut *transaction)
    .await?
    .rows_affected()
        == 1;
    if !moved {
        return Ok(false);
    }
    if !unrecorded.attempts.is_empty() {
        starts::record(&mut transaction, &unrecorded.attempts).await?;
    }
    // Before the scores are added, so that a deleted attempt gets none.
    if !gone.is_empty() {
        attempts::delete(&mut transaction, &gone.attempts, &gone.deliveries).await?;
    }
    insert(&mut transaction, registration_id, results).await?;
    // After the attempts, the order in which a launch that ends locks them.
    if !unrecorded.settled.is_empty() {
        starts::delete(&mut transaction, &unrecorded.settled).await?;
    }
    if !gone.is_empty() || unrecorded.is_deletion_missed {
        starts::update_deletions(&mut transaction, registration_id).await?;
    }
    transaction.commit().await?;
    Ok(true)
}

/// Has whatever else adds scores for the learning platform of
/// `registration_id` wait until the transaction of `connection` ends, as the
/// move of its position does: [`insert`] finds the score of a later attempt
/// only once it is committed.
///
/// # Errors
///
/// Returns a failure of the database.
pub(crate) async fn lock(
    connection: &mut PgConnection,
    registration_id: RegistrationId,
) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT FROM event_positions WHERE registration_id = $1 FOR UPDATE")
        .bind(registration_id.0)
        .execute(connection)
        .await
        .map(drop)
}

/// Adds the scores of `results`, in kernel order, to those pending of the
/// learning platform of `registration_id`, for which `connection` acts: one
/// for each line item an attempt was last launched with through it that was
/// not given the score of that revision, or of a later one, before. A line
/// item that had a score of a later attempt of the user is given none, for
/// which `connection` keeps others from adding scores, by the move of the
/// position or by [`lock`]. A score replaces the pending one of its line item
/// and user, ending its hold after a failure.
///
/// # Errors
///
/// Returns a failure of the database.
pub(crate) async fn insert(
    connection: &mut PgConnection,
    registration_id: RegistrationId,
    results: &[ResultRevision],
) -> Result<(), sqlx::Error> {
    let mut attempts = Vec::new();
    let mut revisions = Vec::new();
    let mut times = Vec::new();
    for result in results {
        attempts.push(result.attempt.as_str());
        revisions.push(i64::from(result.revision));
        times.push(result.made_at);
    }
    // The attempts are locked first, as by their deletion, so that another
    // registration's follower has either deleted one or waits. One statement
    // may change a row once: of the results of one attempt, the last in kernel
    // order is kept, and of the scores of one line item and user, that of the
    // latest attempt.
    sqlx::query(
        "WITH results AS (
             SELECT DISTINCT ON (attempt_id) attempt_id, revision, made_at
             FROM unnest($2::text[], $3::bigint[], $4::timestamptz[]) WITH ORDINALITY
                 AS results (attempt_id, revision, made_at, kernel_order)
             ORDER BY attempt_id, kernel_order DESC
         ), launched AS MATERIALIZED (
             SELECT attempt_id, subject, created_at, revision, made_at
             FROM attempts JOIN results USING (attempt_id)
             ORDER BY attempt_id FOR KEY SHARE OF attempts
         ), scored AS (
             UPDATE attempt_line_items AS given SET scored_revision = revision, scored_at = made_at
             FROM launched
             WHERE given.attempt_id = launched.attempt_id AND registration_id = $1
                 AND (scored_revision IS NULL OR scored_revision < revision OR scored_at < made_at)
             RETURNING given.attempt_id, deployment_id, line_item, subject, created_at, made_at
         )
         INSERT INTO pending_scores
             (registration_id, deployment_id, line_item, subject, attempt_id, occurred_at)
         SELECT DISTINCT ON (line_item, subject)
             $1, deployment_id, line_item, subject, attempt_id, made_at
         FROM scored
         WHERE NOT EXISTS (
             SELECT FROM attempts AS later JOIN attempt_line_items AS given USING (attempt_id)
             WHERE later.subject = scored.subject AND later.created_at > scored.created_at
                 AND given.line_item = scored.line_item AND given.scored_revision IS NOT NULL)
         ORDER BY line_item, subject, created_at DESC
         ON CONFLICT ON CONSTRAINT pending_scores_score DO UPDATE
         SET deployment_id = excluded.deployment_id, attempt_id = excluded.attempt_id,
             occurred_at = excluded.occurred_at, queued_at = excluded.queued_at,
             retry_at = '-infinity', failures = 0, first_failed_at = NULL",
    )
    .bind(registration_id.0)
    .bind(attempts)
    .bind(revisions)
    .bind(times)
    .execute(connection)
    .await
    .map(drop)
}

/// A claimed score as its row reads: the members of [`ClaimedScore`], but for
/// the registration.
type ClaimedRow = (i64, String, String, String, String, OffsetDateTime, bool);

/// Claims for `lease` a pending score of `registration_id` that is neither
/// claimed nor held back after a failure, and returns it: the earliest of
/// those that never failed, or else the one whose wait ended first; none that
/// is held with others of its deployment or its learning platform.
///
/// # Errors
///
/// Returns a failure of the database, or a stored line item that does not
/// parse as a URL.
pub async fn update_claim(
    pool: &PgPool,
    registration_id: RegistrationId,
    lease: Duration,
) -> Result<Option<ClaimedScore>, sqlx::Error> {
    let mut transaction = registration_transaction(pool, registration_id).await?;
    let claimed: Option<ClaimedRow> = sqlx::query_as(
        "UPDATE pending_scores SET claimed_until = now() + make_interval(secs => $2)
         WHERE pending_score_id = (
             SELECT pending_score_id FROM pending_scores
             WHERE registration_id = $1 AND claimed_until < now() AND retry_at <= now()
                 AND NOT EXISTS (SELECT FROM publication_holds AS held
                                 WHERE held.registration_id = $1 AND held_until > now()
                                     AND coalesce(held.deployment_id = pending_scores.deployment_id, true))
             ORDER BY retry_at, pending_score_id LIMIT 1
             FOR UPDATE SKIP LOCKED)
         RETURNING pending_score_id, deployment_id, line_item, subject, attempt_id, occurred_at,
             EXISTS (SELECT FROM publication_holds AS held
                     WHERE held.registration_id = $1
                         AND coalesce(held.deployment_id = pending_scores.deployment_id, true))",
    )
    .bind(registration_id.0)
    .bind(lease.as_secs_f64())
    .fetch_optional(&mut *transaction)
    .await?;
    transaction.commit().await?;
    claimed
        .map(
            |(id, deployment_id, line_item, subject, attempt, occurred_at, after_hold)| {
                Ok(ClaimedScore {
                    id: PendingScoreId(id),
                    registration_id,
                    deployment_id,
                    line_item: Url::parse(&line_item)
                        .map_err(|error| sqlx::Error::Decode(Box::new(error)))?,
                    subject,
                    score: PendingScore {
                        attempt: AttemptId::from(attempt),
                        occurred_at,
                    },
                    after_hold,
                })
            },
        )
        .transpose()
}

/// How long until a pending score of `registration_id` that is claimed, held
/// back after a failure, or held with others may be claimed next, if any is
/// at a finite time; a score that may be claimed now counts for none, since
/// only a concurrent statement keeps it from a claim.
///
/// # Errors
///
/// Returns a failure of the database.
pub async fn load_next_wait(
    pool: &PgPool,
    registration_id: RegistrationId,
) -> Result<Option<Duration>, sqlx::Error> {
    let mut transaction = registration_transaction(pool, registration_id).await?;
    let seconds: Option<f64> = sqlx::query_scalar(
        "SELECT extract(epoch FROM min(claimable_at) - now())::float8
         FROM (SELECT greatest(claimed_until, retry_at,
                   (SELECT max(held_until) FROM publication_holds AS held
                    WHERE held.registration_id = $1
                        AND coalesce(held.deployment_id = pending_scores.deployment_id, true))) AS claimable_at
               FROM pending_scores
               WHERE registration_id = $1) AS waiting
         WHERE claimable_at > now() AND isfinite(claimable_at)",
    )
    .bind(registration_id.0)
    .fetch_one(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(seconds.map(Duration::from_secs_f64))
}

/// Records that the publication of `claimed` failed: deletes it once
/// `schedule`'s period has passed since its first failure, and otherwise
/// holds it back for the wait `schedule` gives its count of failures. When a
/// later score has replaced it, only ends the claim, so that the later
/// score is published next.
///
/// # Errors
///
/// Returns a failure of the database.
pub async fn update_failure(
    pool: &PgPool,
    claimed: &ClaimedScore,
    schedule: &RetrySchedule,
) -> Result<Retry, sqlx::Error> {
    // The updates see the rows the delete returns, and change no row the
    // delete removed; each statement's condition is checked again against
    // a row a concurrent replacement changed.
    let mut transaction = registration_transaction(pool, claimed.registration_id).await?;
    let (expired, scheduled): (bool, bool) = sqlx::query_as(
        "WITH expired AS (
             DELETE FROM pending_scores
             WHERE pending_score_id = $1 AND attempt_id = $2 AND occurred_at = $3
                 AND first_failed_at <= now() - make_interval(secs => $4)
             RETURNING pending_score_id
         ), scheduled AS (
             UPDATE pending_scores
             SET failures = failures + 1,
                 first_failed_at = coalesce(first_failed_at, now()),
                 claimed_until = '-infinity',
                 retry_at = now() + make_interval(secs => least($5 * power(2, failures), $6))
             WHERE pending_score_id = $1 AND attempt_id = $2 AND occurred_at = $3
                 AND NOT EXISTS (SELECT FROM expired)
             RETURNING pending_score_id
         ), released AS (
             UPDATE pending_scores SET claimed_until = '-infinity'
             WHERE pending_score_id = $1 AND (attempt_id, occurred_at) IS DISTINCT FROM ($2, $3)
             RETURNING pending_score_id
         )
         SELECT EXISTS (SELECT FROM expired), EXISTS (SELECT FROM scheduled)",
    )
    .bind(claimed.id.0)
    .bind(claimed.score.attempt.as_str())
    .bind(claimed.score.occurred_at)
    .bind(schedule.period.as_secs_f64())
    .bind(schedule.first_wait.as_secs_f64())
    .bind(schedule.longest_wait.as_secs_f64())
    .fetch_one(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(match (expired, scheduled) {
        (true, _) => Retry::Expired,
        (false, true) => Retry::Scheduled,
        (false, false) => Retry::Replaced,
    })
}

/// Holds together every score of `deployment` on the learning platform of
/// `claimed`, or every score of that learning platform for `None`, since the
/// publication of `claimed` failed for a cause they share, for the wait
/// `schedule` gives the holds in a row, and ends the claim, the score then
/// following those not tried. The failure counts as the first of each score
/// held that had none, and each whose first is longer ago than `schedule`'s
/// period is deleted, but for those another publication has claimed.
///
/// Returns the attempts of those deleted, or `None`, having only ended the
/// claim, when the scores are held already, as once another publication at
/// the same time failed for the same cause.
///
/// # Errors
///
/// Returns a failure of the database.
pub async fn update_hold(
    pool: &PgPool,
    claimed: &ClaimedScore,
    deployment: Option<&str>,
    schedule: &RetrySchedule,
) -> Result<Option<Vec<AttemptId>>, sqlx::Error> {
    let registration_id = claimed.registration_id;
    let mut transaction = registration_transaction(pool, registration_id).await?;
    // Placed behind the scores not tried, so that the next one tried is
    // another, which a learning platform that answers for every line item but
    // this one takes. It is locked before any other score: the statements
    // below pass over the scores that a read of the event log is replacing,
    // so that neither transaction waits for the other, and the next hold takes
    // those.
    sqlx::query(
        "UPDATE pending_scores SET claimed_until = '-infinity', retry_at = now()
         WHERE pending_score_id = $1",
    )
    .bind(claimed.id.0)
    .execute(&mut *transaction)
    .await?;
    // The holds in a row have no bound, and 2 to the power of 1,024 has no
    // double: after 30 of them, every wait is the longest.
    let held = sqlx::query(
        "INSERT INTO publication_holds (registration_id, held_until, failures, deployment_id)
         VALUES ($1, now() + make_interval(secs => $2), 1, $4)
         ON CONFLICT ON CONSTRAINT publication_holds_scores DO UPDATE
         SET held_until = now() + make_interval(
                 secs => least($2 * power(2, least(publication_holds.failures, 30)), $3)),
             failures = publication_holds.failures + 1
         WHERE publication_holds.held_until <= now()",
    )
    .bind(registration_id.0)
    .bind(schedule.first_wait.as_secs_f64())
    .bind(schedule.longest_wait.as_secs_f64())
    .bind(deployment)
    .execute(&mut *transaction)
    .await?
    .rows_affected()
        == 1;
    let expired = if held {
        let expired: Vec<String> = sqlx::query_scalar(
            "DELETE FROM pending_scores WHERE pending_score_id IN (
                 SELECT pending_score_id FROM pending_scores
                 WHERE registration_id = $1 AND coalesce(deployment_id = $3, true)
                     AND first_failed_at <= now() - make_interval(secs => $2) AND claimed_until < now()
                 FOR UPDATE SKIP LOCKED)
             RETURNING attempt_id",
        )
        .bind(registration_id.0)
        .bind(schedule.period.as_secs_f64())
        .bind(deployment)
        .fetch_all(&mut *transaction)
        .await?;
        sqlx::query(
            "UPDATE pending_scores SET first_failed_at = now() WHERE pending_score_id IN (
                 SELECT pending_score_id FROM pending_scores
                 WHERE registration_id = $1 AND coalesce(deployment_id = $2, true)
                     AND first_failed_at IS NULL
                 FOR UPDATE SKIP LOCKED)",
        )
        .bind(registration_id.0)
        .bind(deployment)
        .execute(&mut *transaction)
        .await?;
        Some(expired.into_iter().map(AttemptId::from).collect())
    } else {
        None
    };
    transaction.commit().await?;
    Ok(expired)
}

/// Ends the claim on `claimed`, whose publication the kernel refused since
/// the tenant is suspended, and forgets the failures of every score of
/// `registration_id`, so that none is deleted for a period that the
/// suspension took part of.
///
/// # Errors
///
/// Returns a failure of the database.
pub async fn update_suspended(
    pool: &PgPool,
    registration_id: RegistrationId,
    claimed: &ClaimedScore,
) -> Result<(), sqlx::Error> {
    let mut transaction = registration_transaction(pool, registration_id).await?;
    sqlx::query(
        "UPDATE pending_scores SET claimed_until = '-infinity' WHERE pending_score_id = $1",
    )
    .bind(claimed.id.0)
    .execute(&mut *transaction)
    .await?;
    // In this order, and passing over locked scores, as `update_hold`.
    sqlx::query(
        "UPDATE pending_scores SET failures = 0, first_failed_at = NULL
         WHERE pending_score_id IN (
             SELECT pending_score_id FROM pending_scores
             WHERE registration_id = $1 AND first_failed_at IS NOT NULL
             FOR UPDATE SKIP LOCKED)",
    )
    .bind(registration_id.0)
    .execute(&mut *transaction)
    .await?;
    transaction.commit().await
}

/// Ends the holds on the scores of `claimed`'s learning platform and of its
/// deployment, whose publication the learning platform answered.
///
/// # Errors
///
/// Returns a failure of the database.
pub async fn delete_holds(pool: &PgPool, claimed: &ClaimedScore) -> Result<(), sqlx::Error> {
    let mut transaction = registration_transaction(pool, claimed.registration_id).await?;
    sqlx::query(
        "DELETE FROM publication_holds
         WHERE registration_id = $1 AND coalesce(deployment_id = $2, true)",
    )
    .bind(claimed.registration_id.0)
    .bind(&claimed.deployment_id)
    .execute(&mut *transaction)
    .await?;
    transaction.commit().await
}

/// Deletes `claimed`, which is not tried again. When a later score has
/// replaced it, only ends the claim, so that the later score is published
/// next.
///
/// # Errors
///
/// Returns a failure of the database.
pub async fn delete(pool: &PgPool, claimed: &ClaimedScore) -> Result<(), sqlx::Error> {
    let mut transaction = registration_transaction(pool, claimed.registration_id).await?;
    sqlx::query(
        "WITH deleted AS (
             DELETE FROM pending_scores
             WHERE pending_score_id = $1 AND attempt_id = $2 AND occurred_at = $3
         )
         UPDATE pending_scores SET claimed_until = '-infinity'
         WHERE pending_score_id = $1 AND (attempt_id, occurred_at) IS DISTINCT FROM ($2, $3)",
    )
    .bind(claimed.id.0)
    .bind(claimed.score.attempt.as_str())
    .bind(claimed.score.occurred_at)
    .execute(&mut *transaction)
    .await?;
    transaction.commit().await
}
