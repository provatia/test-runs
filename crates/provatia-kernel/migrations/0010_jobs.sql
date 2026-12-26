-- Bulk jobs: work over many rows that a client's request starts and a
-- worker finishes in the background.

-- A bulk job: an erasure, which removes the attempts whose `removal_job` names
-- it; a delivery's deletion, which removes the delivery whose `removal_job`
-- names it with the delivery's attempts; or a rescoring, which re-evaluates
-- the completed attempts of the delivery whose `rescoring_job` names it. A
-- worker of any instance claims it for the time of its lease, works on a
-- slice of its attempts, in transactions of its tenant, and queues it again
-- behind the jobs queued since, until no attempt is left.
CREATE TABLE bulk_jobs (
    tenant_id     uuid        NOT NULL REFERENCES tenants (tenant_id),
    job_id        uuid        NOT NULL,
    kind          text        NOT NULL CHECK (kind IN ('erasure', 'delivery_deletion', 'rescoring')),
    -- The attempts an erasure removes, which the event recording its end
    -- lists; NULL for any other job.
    attempts      uuid[]      CHECK ((kind = 'erasure') = (attempts IS NOT NULL)),
    -- Whether every attempt an erasure removes is a preview, which the
    -- event recording its end states; false for any other job, whose events
    -- concern no attempt.
    preview       boolean     NOT NULL,
    -- The last attempt an erasure or a delivery's deletion removed, in order
    -- of identifier, after which it finds the next, so that it passes no
    -- index entry of the attempts it deleted; NULL before the first. A
    -- delivery keeps the last attempt its rescoring visited.
    last_removed  uuid,
    -- When the job last joined the queue, which claims follow in order.
    queued_at     timestamptz NOT NULL,
    -- Until when the worker that claimed the job holds it; another worker
    -- claims it after, as when the first stopped.
    claimed_until timestamptz,
    -- How many times in a row its processing has failed: the kernel holds
    -- the row back, through `claimed_until`, for longer each time.
    processing_failures integer NOT NULL DEFAULT 0 CHECK (processing_failures >= 0),
    PRIMARY KEY (tenant_id, job_id)
);

-- A claim takes the job it may claim longest, of those that failed or of
-- those that did not.
CREATE INDEX bulk_jobs_claims
    ON bulk_jobs ((processing_failures > 0), greatest(queued_at, claimed_until));

ALTER TABLE bulk_jobs ENABLE ROW LEVEL SECURITY;
ALTER TABLE bulk_jobs FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON bulk_jobs
    USING (tenant_id = (SELECT provatia_current_tenant()))
    WITH CHECK (tenant_id = (SELECT provatia_current_tenant()));

GRANT SELECT, INSERT, UPDATE, DELETE ON bulk_jobs TO provatia_tenant;
