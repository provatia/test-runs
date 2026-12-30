-- Results: what completed attempts produced, and the revisions of each.

-- A result: the status and the number of its current revision are columns,
-- read without its content.

CREATE TABLE results (
    tenant_id   uuid        NOT NULL,
    result_id   uuid        NOT NULL,
    attempt_id  uuid        NOT NULL,
    delivery_id uuid        NOT NULL,
    candidate   text        NOT NULL CHECK (length(candidate) BETWEEN 1 AND 255),
    -- Whether its attempt is a preview.
    preview     boolean     NOT NULL,
    status      text        NOT NULL CHECK (status IN ('pending_external_scoring', 'final')),
    revision    integer     NOT NULL CHECK (revision > 0),
    -- When the attempt completed: the end of its time, or of its delivery's,
    -- where that completed it, however late the kernel came to it.
    completed_at timestamptz NOT NULL,
    PRIMARY KEY (tenant_id, result_id),
    UNIQUE (tenant_id, attempt_id),
    FOREIGN KEY (tenant_id, attempt_id) REFERENCES attempts (tenant_id, attempt_id),
    FOREIGN KEY (tenant_id, delivery_id) REFERENCES deliveries (tenant_id, delivery_id)
);

-- The result list finds a delivery's results, those of one candidate, or
-- those with one status, in order of identifier.
CREATE INDEX results_delivery ON results (tenant_id, delivery_id, result_id);
CREATE INDEX results_delivery_candidate ON results (tenant_id, delivery_id, candidate, result_id);
CREATE INDEX results_delivery_status ON results (tenant_id, delivery_id, status, result_id);

-- A revision of a result: the first is written when the attempt completes, in
-- the same transaction, and none ever changes. Each holds what it changed
-- alone, so that a mark of one essay stores no other again: a result as of a
-- revision is the content of that one, what the first presented, and of each
-- item what the last up to it that names the item holds.
CREATE TABLE result_revisions (
    tenant_id  uuid        NOT NULL,
    result_id  uuid        NOT NULL,
    revision   integer     NOT NULL CHECK (revision > 0),
    -- Why the revision was made.
    reason     text        NOT NULL
               CHECK (reason IN ('completion', 'external_score', 'external_score_corrected',
                                 'rescored', 'last_report')),
    -- The result's status as of the revision.
    status     text        NOT NULL CHECK (status IN ('pending_external_scoring', 'final')),
    -- The content in its stored form, `src/attempts/result/stored.rs`, which
    -- carries the version of the form.
    content    jsonb       NOT NULL,
    -- What the candidate did at each item presented, in the order of the
    -- test and the same form, which nothing changes once the attempt is
    -- completed. It and the items are nearly all of a result, so in columns
    -- of their own, which a list without items does not read.
    presented  jsonb       CHECK ((presented IS NOT NULL) = (revision = 1)),
    -- What scoring gave of each item the revision changed, by its key, in the
    -- same form, null for one that the result no longer holds. The first
    -- names every item.
    items      jsonb       NOT NULL,
    -- When it was recorded, the time of its event too, by which a client knows
    -- the two for one revision.
    created_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (tenant_id, result_id, revision),
    FOREIGN KEY (tenant_id, result_id) REFERENCES results (tenant_id, result_id)
);

ALTER TABLE results ENABLE ROW LEVEL SECURITY;
ALTER TABLE results FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON results
    USING (tenant_id = (SELECT provatia_current_tenant()))
    WITH CHECK (tenant_id = (SELECT provatia_current_tenant()));

ALTER TABLE result_revisions ENABLE ROW LEVEL SECURITY;
ALTER TABLE result_revisions FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON result_revisions
    USING (tenant_id = (SELECT provatia_current_tenant()))
    WITH CHECK (tenant_id = (SELECT provatia_current_tenant()));

-- Revisions never change, and a result changes only its status and current
-- revision; a result is deleted with its attempt.
GRANT SELECT, INSERT, DELETE ON results, result_revisions TO provatia_tenant;
GRANT UPDATE (status, revision) ON results TO provatia_tenant;
