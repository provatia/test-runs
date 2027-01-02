-- Cohort scoring: the computations of the cohort scores an examination
-- states, which its own row holds.

-- The computations of an examination's cohort scores, from the first that
-- was due. One is due from due_at, and at work from started_at for as long as
-- a worker holds the organisation's row of queued_work, so that one that
-- failed, or whose instance stopped half-way, is not.
-- The last ended at ended_at, and wrote every score unless it was refused,
-- with the code refusal and the attempt the refusal names, if any; it is
-- forgotten once another is due. A row that is neither due nor ended waits for
-- an attempt that is open or awaits a mark, or for a score on its way to the
-- kernel. Of one that wrote every score, scale holds how many candidates each
-- standardised score compares, with the mean and the standard deviation of its
-- source, and NULL for each ability, in the order of the examination's cohort
-- scores: once a result is released, a changed entry has its own scores
-- computed by it (entries.cohort_scores_due_at), and refusal then says why the
-- last of those was refused, or why an entry was left out. The actor asked for
-- the one that is due, for the reason given, until it ends.
CREATE TABLE cohort_computations (
    organization_id uuid        NOT NULL,
    examination_id  uuid        NOT NULL,
    due_at          timestamptz,
    started_at      timestamptz,
    ended_at        timestamptz,
    refusal         text        CHECK (refusal IN ('no_completed_attempts', 'source_missing')),
    refused_attempt text,
    scale           jsonb       CHECK (jsonb_typeof(scale) = 'array'),
    actor           text        CHECK (actor IN ('staff_member', 'platform_credential')),
    actor_id        uuid        CHECK ((actor IS NULL) = (actor_id IS NULL)),
    reason          text        CHECK (char_length(reason) BETWEEN 1 AND 500),
    PRIMARY KEY (organization_id, examination_id),
    FOREIGN KEY (organization_id, examination_id) REFERENCES examinations ON DELETE CASCADE,
    CHECK (num_nonnulls(refusal, scale) = 0 OR ended_at IS NOT NULL),
    CHECK (refusal IS NOT NULL OR refused_attempt IS NULL)
);

-- The queue looks for the computations due, and the examinations awaiting
-- the staff for those refused.
CREATE INDEX cohort_computations_due ON cohort_computations (organization_id, due_at)
    WHERE due_at IS NOT NULL;
CREATE INDEX cohort_computations_refused ON cohort_computations (organization_id, examination_id)
    WHERE refusal IS NOT NULL;

CALL provatia_isolate('cohort_computations');

GRANT SELECT, INSERT, DELETE,
      UPDATE (due_at, started_at, ended_at, refusal, refused_attempt, scale, actor, actor_id,
              reason)
    ON cohort_computations TO provatia_platform_organization;

-- The scales on which the results of an examination counted, as
-- cohort_computations.scale writes one: the last before its first release, and
-- each other one computed since, by whose request, if by any, and why.
CREATE TABLE cohort_scales (
    organization_id uuid        NOT NULL,
    examination_id  uuid        NOT NULL,
    computed_at     timestamptz NOT NULL,
    actor           text        CHECK (actor IN ('staff_member', 'platform_credential')),
    actor_id        uuid        CHECK ((actor IS NULL) = (actor_id IS NULL)),
    reason          text        CHECK (char_length(reason) BETWEEN 1 AND 500),
    scale           jsonb       NOT NULL CHECK (jsonb_typeof(scale) = 'array'),
    PRIMARY KEY (organization_id, examination_id, computed_at),
    FOREIGN KEY (organization_id, examination_id) REFERENCES cohort_computations ON DELETE CASCADE
);

CALL provatia_isolate('cohort_scales');

GRANT SELECT, INSERT, DELETE ON cohort_scales TO provatia_platform_organization;
