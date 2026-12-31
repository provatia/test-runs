-- Cohort scoring: the computations of the cohort scores an examination
-- states, which its own row holds.

-- The computations of an examination's cohort scores, from the first that
-- was due. One is due from due_at, and at work from started_at for as long as
-- a worker holds the organisation's row of queued_work, so that one that
-- failed, or whose instance stopped half-way, is not.
-- The last ended at ended_at, and wrote every score unless it was refused,
-- with the code refusal and the item or the attempt the refusal names; it is
-- forgotten once another is due. A row that is neither due nor ended waits for
-- an attempt that is open or awaits a mark. Of one that wrote every score,
-- scale holds the mean and the standard deviation of each source, in the order
-- of the examination's cohort scores: once a result is released, a changed
-- entry has its own scores computed by it (entries.cohort_scores_due_at), and
-- refusal then says why the last of those was refused.
CREATE TABLE cohort_computations (
    organization_id uuid        NOT NULL,
    examination_id  uuid        NOT NULL,
    due_at          timestamptz,
    started_at      timestamptz,
    ended_at        timestamptz,
    refusal         text        CHECK (refusal IN (
                                    'no_completed_attempts', 'item_parameters_missing',
                                    'source_missing', 'score_out_of_range')),
    refused_item    text,
    refused_attempt text,
    scale           jsonb       CHECK (jsonb_typeof(scale) = 'array'),
    PRIMARY KEY (organization_id, examination_id),
    FOREIGN KEY (organization_id, examination_id) REFERENCES examinations ON DELETE CASCADE,
    CHECK (num_nonnulls(refusal, scale) = 0 OR ended_at IS NOT NULL),
    CHECK (refusal IS NOT NULL OR num_nulls(refused_item, refused_attempt) = 2)
);

-- The queue looks for the computations due, and the examinations awaiting
-- the staff for those refused.
CREATE INDEX cohort_computations_due ON cohort_computations (organization_id, due_at)
    WHERE due_at IS NOT NULL;
CREATE INDEX cohort_computations_refused ON cohort_computations (organization_id, examination_id)
    WHERE refusal IS NOT NULL;

CALL provatia_isolate('cohort_computations');

GRANT SELECT, INSERT, DELETE,
      UPDATE (due_at, started_at, ended_at, refusal, refused_item, refused_attempt,
              scale)
    ON cohort_computations TO provatia_platform_organization;
