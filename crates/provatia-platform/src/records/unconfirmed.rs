//! The audit records of what is asked of the kernel and leaves nothing by
//! which the assessment platform could find it there again: the import of a
//! package, a version of a question, a passage, a question set, or a test, the
//! topic of an item, and an outcome given to the result of a CAT engine. Each
//! is stored before the kernel is asked, and goes when the request records
//! what came of it, or the kernel did not carry it out. One whose answer was
//! lost enters the audit trail, as work of the kind
//! [`Kind::UnconfirmedRecords`], so that the trail says who may have made a
//! change, and when. The module owns the table `unconfirmed_records`.

use provatia_kernel_client::RequestError;
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;
use uuid::ContextV7;

use super::{AuditRecord, StaffActor, generated_at, identifier_at};
use crate::database::{organization_transaction, read_time};
use crate::id::OrganizationId;
use crate::kernel::SETTLING_TIME;
use crate::queue::{self, Kind};
use crate::results::outcomes;

/// What the kernel answers `request` with, which `actor`, of `organization`,
/// makes under the idempotency key `kernel_key`, and which `record`
/// describes should its answer be lost. Once it succeeds, the transaction
/// that records what it did calls [`delete`].
///
/// # Errors
///
/// Returns the database's error, with which nothing was asked of the kernel,
/// or the kernel refused.
pub(crate) async fn ask<T>(
    pool: &PgPool,
    organization: OrganizationId,
    actor: StaffActor,
    kernel_key: &str,
    record: &AuditRecord,
    request: impl Future<Output = Result<T, RequestError>>,
) -> Result<Result<T, RequestError>, sqlx::Error> {
    let mut transaction = organization_transaction(pool, organization).await?;
    let first = insert(&mut transaction, organization, actor, kernel_key, record).await?;
    transaction.commit().await?;
    let answered = request.await;
    if first
        && answered
            .as_ref()
            .is_err_and(RequestError::is_not_carried_out)
    {
        let mut transaction = organization_transaction(pool, organization).await?;
        delete(&mut transaction, kernel_key).await?;
        transaction.commit().await?;
    }
    Ok(answered)
}

/// Stores `record` of what `actor`, of the organisation `organization`, which
/// `transaction` acts for, asks of the kernel now under `kernel_key`, and
/// returns whether it did: a repeat under the same key asks for what the
/// record stored first describes.
///
/// # Errors
///
/// Returns the database's error.
pub async fn insert(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    actor: StaffActor,
    kernel_key: &str,
    record: &AuditRecord,
) -> Result<bool, sqlx::Error> {
    let now = read_time(&mut *transaction).await?;
    let id = identifier_at(now, &ContextV7::new()).uuid();
    let asked_at = generated_at(id);
    let first = sqlx::query(
        "INSERT INTO unconfirmed_records
           (organization_id, kernel_key, audit_record_id, recorded_at, actor, actor_id, action,
            resource)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
         ON CONFLICT (organization_id, kernel_key) DO NOTHING",
    )
    .bind(organization)
    .bind(kernel_key)
    .bind(id)
    .bind(asked_at)
    .bind(actor.kind())
    .bind(actor.uuid())
    .bind(record.action)
    .bind(&record.resource)
    .execute(&mut *transaction)
    .await?
    .rows_affected()
        == 1;
    queue::insert(
        transaction,
        Kind::UnconfirmedRecords,
        asked_at + SETTLING_TIME,
    )
    .await?;
    Ok(first)
}

/// Deletes the record of what was asked under `kernel_key` for the
/// organisation `transaction` acts for, now that what came of it is known.
pub(crate) async fn delete(
    transaction: &mut PgConnection,
    kernel_key: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM unconfirmed_records WHERE kernel_key = $1")
        .bind(kernel_key)
        .execute(transaction)
        .await?;
    Ok(())
}

/// When the first of the records of the organisation `transaction` acts for
/// is to enter its audit trail, or `None` when it has none.
pub(crate) async fn load_due(
    transaction: &mut PgConnection,
) -> Result<Option<OffsetDateTime>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT min(recorded_at) + make_interval(secs => $1) FROM unconfirmed_records",
    )
    .bind(SETTLING_TIME.as_seconds_f64())
    .fetch_one(transaction)
    .await
}

/// Moves into the audit trail of `organization` each record of what was asked
/// [`SETTLING_TIME`] ago or earlier, whose request is no longer at work, with
/// the time at which it was asked.
pub(crate) async fn settle_each(
    pool: &PgPool,
    organization: OrganizationId,
) -> Result<(), sqlx::Error> {
    let mut transaction = organization_transaction(pool, organization).await?;
    let lost: Vec<(String, String)> = sqlx::query_as(
        "WITH lost AS (
             DELETE FROM unconfirmed_records
             WHERE recorded_at <= now() - make_interval(secs => $1)
             RETURNING organization_id, audit_record_id, recorded_at, actor, actor_id, action,
                       resource
         )
         INSERT INTO audit_records
           (organization_id, audit_record_id, recorded_at, actor, actor_id, action, resource)
         SELECT * FROM lost
         RETURNING action, resource",
    )
    .bind(SETTLING_TIME.as_seconds_f64())
    .fetch_all(&mut *transaction)
    .await?;
    outcomes::settle_unconfirmed(&mut transaction, &lost).await?;
    transaction.commit().await
}
