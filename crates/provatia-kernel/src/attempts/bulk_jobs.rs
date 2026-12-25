//! The bulk job queue: work over many attempts that a client's request
//! starts, erasing a candidate, deleting a delivery, or rescoring one,
//! which a [`Worker`](crate::queue::Worker) of any instance finishes in the
//! background. Each claim works on a slice of the job's attempts, in
//! transactions of the job's tenant, and queues the job again behind the
//! jobs queued since, so that the jobs of every tenant take turns; once no
//! attempt is left, the job ends: an erasure and a deletion record that the
//! data is removed, and a rescoring that its attempts are re-evaluated.

use std::sync::Arc;

use super::{erasure, removal, rescoring};
use crate::content::cache::ContentCache;
use crate::database::{Database, tenant_transaction};
use crate::deliveries::{self, rescorings};
use crate::id::{AttemptId, DeliveryId};
use crate::jobs::{self, Job};
use crate::queue::{Lease, ProcessingFailure, Queue};
use crate::storage::Storage;

/// The attempts one claim of a job works on before the job is queued again:
/// a job queued behind another waits for the work on at most this many. A
/// removal deletes their rows in one transaction, and a rescoring
/// re-evaluates each in one of its own.
const SLICE: usize = 10;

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
        let after = jobs::load_removed(&mut transaction, job).await?;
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
            if !lease.extend(database, jobs::EXTEND).await? {
                return Ok(Worked::LeaseLost);
            }
            self.storage.delete_files(tenant, attempt.id).await?;
        }
        if let Some(last) = slice.last() {
            if !lease.extend(database, jobs::EXTEND).await? {
                return Ok(Worked::LeaseLost);
            }
            let attempts: Vec<AttemptId> = slice.iter().map(|attempt| attempt.id).collect();
            let mut transaction = tenant_transaction(database, tenant).await?;
            removal::delete(&mut transaction, &attempts).await?;
            jobs::update_removed(&mut transaction, job, last.id).await?;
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
            if !lease.extend(database, jobs::EXTEND).await? {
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
        let Some(stored) = jobs::load(&mut transaction, job).await? else {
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
                    jobs::delete(&mut transaction, lease).await?;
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
            Worked::Slice => Ok(jobs::release(database, lease).await?),
            Worked::Last => end(database, lease, stored).await,
            Worked::LeaseLost => Ok(()),
        }
    }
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
            return Ok(jobs::release(database, lease).await?);
        }
    }
    if !jobs::delete(&mut transaction, lease).await? {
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
