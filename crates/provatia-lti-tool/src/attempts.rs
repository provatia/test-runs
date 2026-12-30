//! The attempts learners launched, and the line items their scores go to,
//! until the kernel erases their candidate or deletes their delivery.

use provatia_kernel_client::{AttemptId, DeliveryId};
use reqwest::Url;
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;

use crate::database::registration_transaction;
use crate::id::RegistrationId;

/// A launched attempt: its learner and the line item their scores go to.
#[derive(Debug, Clone)]
pub(crate) struct LaunchedAttempt {
    /// The deployment of the latest launch.
    pub(crate) deployment_id: String,
    /// The learner's subject claim, the user identifier of their scores.
    pub(crate) subject: String,
    /// The URL of the line item the latest launch declared, if it declared
    /// one.
    pub(crate) line_item: Option<Url>,
}

/// An attempt as it is recorded.
#[derive(Debug, sqlx::FromRow)]
pub(crate) struct RecordedAttempt {
    pub(crate) attempt_id: String,
    /// The learner's subject claim.
    pub(crate) subject: String,
    /// When the kernel started it.
    pub(crate) created_at: OffsetDateTime,
    /// The URLs of the line items its scores go to.
    pub(crate) line_items: Vec<String>,
}

/// Stores that `attempt`, which the kernel started in `delivery` at
/// `created_at` for the learner whose subject claim is `subject`, was launched
/// last through the learning platform of `registration_id`, for which
/// `connection` acts, in place of an earlier launch's registration: two
/// registrations of one issuer on one tenant give a learner the same candidate,
/// and so the same attempt. The attempt is of the registration's tenant, which
/// its row records.
///
/// # Errors
///
/// Returns a failure of the database.
pub(crate) async fn insert(
    connection: &mut PgConnection,
    registration_id: RegistrationId,
    (attempt, delivery, created_at): (&AttemptId, &DeliveryId, OffsetDateTime),
    subject: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO attempts (attempt_id, registration_id, delivery_id, subject, created_at)
         VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (attempt_id) DO UPDATE SET registration_id = excluded.registration_id",
    )
    .bind(attempt.as_str())
    .bind(registration_id.0)
    .bind(delivery.as_str())
    .bind(subject)
    .bind(created_at)
    .execute(connection)
    .await
    .map(drop)
}

/// Records that the scores of `attempt` go to `line_item` too, from now on
/// through `deployment_id` of the learning platform of `registration_id`, for
/// which `connection` acts. Returns whether they did not go there through
/// it before.
///
/// # Errors
///
/// Returns a failure of the database.
pub(crate) async fn insert_line_item(
    connection: &mut PgConnection,
    registration_id: RegistrationId,
    attempt: &AttemptId,
    deployment_id: &str,
    line_item: &Url,
) -> Result<bool, sqlx::Error> {
    let recorded_through: Option<i64> = sqlx::query_scalar(
        "WITH recorded AS (
             SELECT registration_id FROM attempt_line_items WHERE attempt_id = $1 AND line_item = $2
         )
         INSERT INTO attempt_line_items (attempt_id, line_item, registration_id, deployment_id)
         VALUES ($1, $2, $3, $4)
         ON CONFLICT (attempt_id, line_item) DO UPDATE
         SET registration_id = excluded.registration_id, deployment_id = excluded.deployment_id
         RETURNING (SELECT registration_id FROM recorded)",
    )
    .bind(attempt.as_str())
    .bind(line_item.as_str())
    .bind(registration_id.0)
    .bind(deployment_id)
    .fetch_one(connection)
    .await?;
    Ok(recorded_through != Some(registration_id.0))
}

/// The attempts launched last through the learning platform of
/// `registration_id`, and those with a line item whose scores go through it,
/// in the order of their identifiers.
///
/// # Errors
///
/// Returns a failure of the database.
pub(crate) async fn list(
    pool: &PgPool,
    registration_id: RegistrationId,
) -> Result<Vec<AttemptId>, sqlx::Error> {
    let mut transaction = registration_transaction(pool, registration_id).await?;
    let launched: Vec<String> = sqlx::query_scalar(
        "SELECT attempt_id FROM attempts WHERE registration_id = $1
         UNION SELECT attempt_id FROM attempt_line_items WHERE registration_id = $1
         ORDER BY attempt_id",
    )
    .bind(registration_id.0)
    .fetch_all(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(launched.into_iter().map(AttemptId::from).collect())
}

/// Those of `attempts` that are recorded, in the order of their identifiers,
/// each with the line items that its scores go to through the learning
/// platform of `registration_id`.
///
/// # Errors
///
/// Returns a failure of the database.
pub(crate) async fn load(
    pool: &PgPool,
    registration_id: RegistrationId,
    attempts: &[AttemptId],
) -> Result<Vec<RecordedAttempt>, sqlx::Error> {
    let mut transaction = registration_transaction(pool, registration_id).await?;
    let recorded = sqlx::query_as(
        "SELECT attempt_id, subject, created_at,
             ARRAY(SELECT line_item FROM attempt_line_items AS given
                   WHERE given.attempt_id = attempts.attempt_id AND given.registration_id = $1
                   ORDER BY line_item) AS line_items
         FROM attempts WHERE attempt_id = ANY($2) ORDER BY attempt_id",
    )
    .bind(registration_id.0)
    .bind(attempts.iter().map(AttemptId::as_str).collect::<Vec<_>>())
    .fetch_all(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(recorded)
}

/// Deletes `attempts` and every attempt of `deliveries`, with the subject
/// claims of their learners, their waiting scores, and their line items,
/// through `connection`, which acts for a registration of their tenant.
///
/// # Errors
///
/// Returns a failure of the database.
pub(crate) async fn delete(
    connection: &mut PgConnection,
    attempts: &[AttemptId],
    deliveries: &[DeliveryId],
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM attempts WHERE attempt_id = ANY($1) OR delivery_id = ANY($2)")
        .bind(attempts.iter().map(AttemptId::as_str).collect::<Vec<_>>())
        .bind(
            deliveries
                .iter()
                .map(DeliveryId::as_str)
                .collect::<Vec<_>>(),
        )
        .execute(connection)
        .await
        .map(drop)
}
