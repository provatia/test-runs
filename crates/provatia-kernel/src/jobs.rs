//! The bulk jobs a database holds: work over many attempts that a client's
//! request starts, erasing a candidate, deleting a delivery, or rescoring
//! one, which a worker of any instance finishes in the background, a slice
//! of the attempts at a time.

use uuid::Uuid;

use crate::database::{Database, Transaction, tenant_transaction};
use crate::id::{AttemptId, TenantId};
use crate::queue::Lease;

/// Extends a job's lease, as [`Lease::extend`] states.
pub(crate) const EXTEND: &str = "UPDATE bulk_jobs SET claimed_until = now() + $3
                      WHERE job_id = $1 AND claimed_until = $2 RETURNING claimed_until";

/// What a bulk job does.
#[derive(Debug)]
pub(crate) enum Job<A> {
    /// Removes the attempts of an erasure, whose `removal` names the job,
    /// all previews or not as `preview` says.
    Erasure { attempts: A, preview: bool },
    /// Removes the delivery whose `removal` names the job, with its
    /// attempts.
    DeliveryDeletion,
    /// Re-evaluates the completed attempts of the delivery whose
    /// `rescoring_job` names the job against its rescorings.
    Rescoring,
}

/// Queues `job`, the bulk job `id` of `tenant`, in the transaction that
/// asks for it.
pub(crate) async fn insert(
    transaction: &mut Transaction,
    tenant: TenantId,
    id: Uuid,
    job: Job<&[AttemptId]>,
) -> Result<(), sqlx::Error> {
    let (kind, attempts, preview) = match job {
        Job::Erasure { attempts, preview } => (
            JobKind::Erasure,
            Some(
                attempts
                    .iter()
                    .map(|attempt| attempt.uuid())
                    .collect::<Vec<_>>(),
            ),
            preview,
        ),
        Job::DeliveryDeletion => (JobKind::DeliveryDeletion, None, false),
        Job::Rescoring => (JobKind::Rescoring, None, false),
    };
    sqlx::query(
        "INSERT INTO bulk_jobs (tenant_id, job_id, kind, attempts, preview, queued_at)
         VALUES ($1, $2, $3, $4, $5, clock_timestamp())",
    )
    .bind(tenant.uuid())
    .bind(id)
    .bind(kind)
    .bind(attempts)
    .bind(preview)
    .execute(&mut **transaction)
    .await?;
    Ok(())
}

/// The bulk job `job`, if it is still queued.
pub(crate) async fn load(
    transaction: &mut Transaction,
    job: Uuid,
) -> Result<Option<Job<Vec<AttemptId>>>, sqlx::Error> {
    let stored: Option<(JobKind, Option<Vec<Uuid>>, bool)> =
        sqlx::query_as("SELECT kind, attempts, preview FROM bulk_jobs WHERE job_id = $1")
            .bind(job)
            .fetch_optional(&mut **transaction)
            .await?;
    Ok(stored.map(|(kind, attempts, preview)| match kind {
        // The table holds the attempts of every erasure, and of no other job.
        JobKind::Erasure => Job::Erasure {
            attempts: attempts
                .unwrap_or_default()
                .into_iter()
                .map(AttemptId::from)
                .collect(),
            preview,
        },
        JobKind::DeliveryDeletion => Job::DeliveryDeletion,
        JobKind::Rescoring => Job::Rescoring,
    }))
}

/// The last attempt the job `job` removed, if it removed one.
pub(crate) async fn load_removed(
    transaction: &mut Transaction,
    job: Uuid,
) -> Result<Option<AttemptId>, sqlx::Error> {
    let removed: Option<Option<Uuid>> =
        sqlx::query_scalar("SELECT removed FROM bulk_jobs WHERE job_id = $1")
            .bind(job)
            .fetch_optional(&mut **transaction)
            .await?;
    Ok(removed.flatten().map(AttemptId::from))
}

/// Records `removed` as the last attempt the job `job` removed, unless
/// another worker, once this one's lease ended, removed a later one.
pub(crate) async fn update_removed(
    transaction: &mut Transaction,
    job: Uuid,
    removed: AttemptId,
) -> Result<(), sqlx::Error> {
    // greatest() ignores NULL (PostgreSQL, "Conditional Expressions").
    sqlx::query("UPDATE bulk_jobs SET removed = greatest(removed, $2) WHERE job_id = $1")
        .bind(job)
        .bind(removed.uuid())
        .execute(&mut **transaction)
        .await?;
    Ok(())
}

/// Deletes the job `lease` holds, unless another claim holds it since the
/// lease ended; returns whether it did.
pub(crate) async fn delete(
    transaction: &mut Transaction,
    lease: &Lease,
) -> Result<bool, sqlx::Error> {
    let deleted = sqlx::query("DELETE FROM bulk_jobs WHERE job_id = $1 AND claimed_until = $2")
        .bind(lease.row)
        .bind(lease.held())
        .execute(&mut **transaction)
        .await?
        .rows_affected();
    Ok(deleted > 0)
}

/// Releases the job `lease` holds, queued again behind the jobs queued
/// since and with no failure counted, unless another claim holds it since
/// the lease ended.
pub(crate) async fn release(database: &Database, lease: &Lease) -> Result<(), sqlx::Error> {
    let mut transaction = tenant_transaction(database, lease.tenant).await?;
    sqlx::query(
        "UPDATE bulk_jobs SET claimed_until = NULL, queued_at = now(), processing_failures = 0
         WHERE job_id = $1 AND claimed_until = $2",
    )
    .bind(lease.row)
    .bind(lease.held())
    .execute(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(())
}

/// What a job does, as stored.
#[derive(Debug, Clone, Copy, sqlx::Type)]
#[sqlx(type_name = "text", rename_all = "snake_case")]
enum JobKind {
    Erasure,
    DeliveryDeletion,
    Rescoring,
}
