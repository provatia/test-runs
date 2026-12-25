//! The bulk job queue: work over many attempts that a client's request
//! starts, erasing a candidate, deleting a delivery, or rescoring one,
//! which a [`Worker`](crate::queue::Worker) of any instance finishes in the
//! background. Each claim works on a slice of the job's attempts, in
//! transactions of the job's tenant, and queues the job again behind the
//! jobs queued since, so that the jobs of every tenant take turns; once no
//! attempt is left, the job ends: an erasure and a deletion record that the
//! data is removed, and a rescoring that its attempts are re-evaluated.

use std::sync::Arc;

use uuid::Uuid;

use crate::attempts::{erasure, removal, rescoring};
use crate::content::cache::ContentCache;
use crate::database::{Database, Transaction, tenant_transaction};
use crate::deliveries::{self, rescorings};
use crate::id::{AttemptId, DeliveryId, TenantId};
use crate::queue::{Lease, ProcessingFailure, Queue};
use crate::storage::Storage;

/// The attempts one claim of a job works on before the job is queued again:
/// a job queued behind another waits for the work on at most this many. A
/// removal deletes their rows in one transaction, and a rescoring
/// re-evaluates each in one of its own.
const SLICE: usize = 10;

/// Extends a job's lease, as [`Lease::extend`] states.
const EXTEND: &str = "UPDATE bulk_jobs SET claimed_until = now() + $3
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

/// The bulk job queue of a database, whose jobs remove candidate files from
/// a store and restore attempts with the content of a cache.
#[derive(Debug)]
pub(crate) struct BulkJobs {
    pub(crate) storage: Storage,
    pub(crate) content: Arc<ContentCache>,
}

impl BulkJobs {
    /// Removes the next [`SLICE`] attempts of the job `lease` holds, those
    /// of `removed` after the last one it removed: every object under each
    /// to which an upload was begun, the bytes of its candidate files and of
    /// uploads no row names, then every row of them all, in the transaction
    /// that records how far the job is. Running it again after a failure
    /// removes what is left of them.
    async fn remove_slice(
        &self,
        database: &Database,
        lease: &mut Lease,
        removed: Removed,
    ) -> Result<Worked, ProcessingFailure> {
        let (tenant, job) = (lease.tenant, lease.row);
        let mut transaction = tenant_transaction(database, tenant).await?;
        let after = load_removed(&mut transaction, job).await?;
        let slice = match removed {
            Removed::ByJob => removal::list_by_removal(&mut transaction, job, after, SLICE).await?,
            Removed::Delivery(delivery) => {
                removal::list_by_delivery(&mut transaction, delivery, after, SLICE).await?
            }
        };
        transaction.commit().await?;
        // The objects go first, since no transaction is held across a
        // request to the object store, and are found again by their place
        // under the attempt when the removal is run again.
        for attempt in slice.iter().filter(|attempt| attempt.uploaded) {
            if !lease.extend(database, EXTEND).await? {
                return Ok(Worked::LeaseLost);
            }
            self.storage.delete_files(tenant, attempt.id).await?;
        }
        if let Some(last) = slice.last() {
            if !lease.extend(database, EXTEND).await? {
                return Ok(Worked::LeaseLost);
            }
            let attempts: Vec<AttemptId> = slice.iter().map(|attempt| attempt.id).collect();
            let mut transaction = tenant_transaction(database, tenant).await?;
            removal::delete(&mut transaction, &attempts).await?;
            update_removed(&mut transaction, job, last.id).await?;
            transaction.commit().await?;
        }
        Ok(if slice.len() < SLICE {
            Worked::Last
        } else {
            Worked::Slice
        })
    }

    /// Re-evaluates the next [`SLICE`] attempts of the rescoring whose job
    /// `lease` holds.
    async fn rescore_slice(
        &self,
        database: &Database,
        lease: &mut Lease,
    ) -> Result<Worked, ProcessingFailure> {
        let (tenant, job) = (lease.tenant, lease.row);
        for _ in 0..SLICE {
            if !lease.extend(database, EXTEND).await? {
                return Ok(Worked::LeaseLost);
            }
            let mut transaction = tenant_transaction(database, tenant).await?;
            let next = match rescorings::load_by_rescoring(&mut transaction, job).await? {
                Some(rescoring) => rescoring::load_next(&mut transaction, rescoring)
                    .await?
                    .map(|attempt| (rescoring, attempt)),
                None => None,
            };
            transaction.commit().await?;
            let Some((rescoring, attempt)) = next else {
                return Ok(Worked::Last);
            };
            rescoring::rescore_attempt(database, &self.content, tenant, rescoring, attempt).await?;
        }
        Ok(Worked::Slice)
    }
}

impl Queue for BulkJobs {
    const NAME: &'static str = "bulk_jobs";

    const CLAIM: &'static str =
        "SELECT tenant_id, job_id, claimed_until FROM provatia_claim_job(now(), $1)";

    const RELEASE: &'static str = "UPDATE bulk_jobs SET claimed_until = NULL
                                   WHERE job_id = $1 AND claimed_until = $2";

    const FAIL: &'static str = "UPDATE bulk_jobs
                                SET processing_failures = processing_failures + 1,
                                    claimed_until = now()
                                        + least($3 * power(2, least(processing_failures, 30)), $4)
                                WHERE job_id = $1 AND claimed_until = $2
                                RETURNING processing_failures";

    /// Works on up to [`SLICE`] attempts of the claimed job, extending its
    /// lease before each re-evaluation, before each attempt whose objects it
    /// removes, and before it deletes the rows of a slice, and then queues
    /// the job again, or ends it when none is left. A worker whose lease
    /// another claim took stops; an attempt it was working on is taken up
    /// again from where it stands.
    async fn process(
        &self,
        database: &Database,
        lease: &mut Lease,
    ) -> Result<(), ProcessingFailure> {
        let (tenant, job) = (lease.tenant, lease.row);
        let mut transaction = tenant_transaction(database, tenant).await?;
        let Some(stored) = load(&mut transaction, job).await? else {
            // Another worker ended the job once this lease ended.
            return Ok(());
        };
        let removed = match &stored {
            Job::Erasure { .. } => Some(Removed::ByJob),
            Job::DeliveryDeletion => {
                match deliveries::deletion::load_by_removal(&mut transaction, job).await? {
                    Some(delivery) => Some(Removed::Delivery(delivery)),
                    // Another worker deleted the delivery, and ended the job
                    // in the same transaction.
                    None => return Ok(()),
                }
            }
            Job::Rescoring => {
                if rescorings::load_by_rescoring(&mut transaction, job)
                    .await?
                    .is_none()
                {
                    // A client asked for the delivery's deletion, which
                    // leaves nothing to rescore.
                    delete(&mut transaction, lease).await?;
                    transaction.commit().await?;
                    return Ok(());
                }
                None
            }
        };
        transaction.commit().await?;
        let worked = match removed {
            Some(removed) => self.remove_slice(database, lease, removed).await?,
            None => self.rescore_slice(database, lease).await?,
        };
        match worked {
            Worked::Slice => release(database, lease).await,
            Worked::Last => end(database, lease, stored).await,
            Worked::LeaseLost => Ok(()),
        }
    }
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

/// The attempts a job removes.
#[derive(Debug, Clone, Copy)]
enum Removed {
    /// Those whose removal names the job.
    ByJob,
    /// Those of a delivery whose deletion was asked for.
    Delivery(DeliveryId),
}

/// What a claim of a job came to.
#[derive(Debug)]
enum Worked {
    /// It worked on a slice, after which attempts may be left.
    Slice,
    /// It left no attempt.
    Last,
    /// Another claim took the job.
    LeaseLost,
}

/// The bulk job `job`, if it is still queued.
async fn load(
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

/// What a job does, as stored.
#[derive(Debug, Clone, Copy, sqlx::Type)]
#[sqlx(type_name = "text", rename_all = "snake_case")]
enum JobKind {
    Erasure,
    DeliveryDeletion,
    Rescoring,
}

/// The last attempt the job `job` removed, if it removed one.
async fn load_removed(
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
async fn update_removed(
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

/// Ends `stored`, the job `lease` holds, which no attempt is left for, in
/// one transaction of its tenant: deletes it and records the end of what it
/// does, unless another claim holds it since the lease ended. A rescoring
/// recorded since the last step leaves attempts to re-evaluate, and the job
/// is queued again.
async fn end(
    database: &Database,
    lease: &Lease,
    stored: Job<Vec<AttemptId>>,
) -> Result<(), ProcessingFailure> {
    let (tenant, job) = (lease.tenant, lease.row);
    let mut transaction = tenant_transaction(database, tenant).await?;
    if let Job::Rescoring = stored {
        // The delivery's row stays locked until the job ends, so that a
        // rescoring recorded meanwhile waits and then queues a job of its
        // own.
        if let Some(rescoring) = rescorings::load_by_rescoring(&mut transaction, job).await?
            && rescoring::load_next(&mut transaction, rescoring)
                .await?
                .is_some()
        {
            transaction.commit().await?;
            return release(database, lease).await;
        }
    }
    if !delete(&mut transaction, lease).await? {
        return Ok(());
    }
    match stored {
        Job::Erasure { attempts, preview } => {
            erasure::end(&mut transaction, tenant, job, &attempts, preview).await?;
        }
        Job::DeliveryDeletion => {
            deliveries::deletion::end_removal(&mut transaction, tenant, job).await?;
        }
        Job::Rescoring => rescorings::end_rescoring(&mut transaction, tenant, job).await?,
    }
    transaction.commit().await?;
    Ok(())
}

/// Deletes the job `lease` holds, unless another claim holds it since the
/// lease ended; returns whether it did.
async fn delete(transaction: &mut Transaction, lease: &Lease) -> Result<bool, sqlx::Error> {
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
async fn release(database: &Database, lease: &Lease) -> Result<(), ProcessingFailure> {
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
