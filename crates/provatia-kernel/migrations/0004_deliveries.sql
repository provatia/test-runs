-- Deliveries: test versions made available to candidates, and the queue of
-- their ends. A delivery's test version never changes; a client changes its
-- title, review policy, end, keys of Safe Exam Browser, and, until an
-- attempt starts, the schedule of its test parts; closes it; and deletes it.

CREATE TABLE deliveries (
    tenant_id          uuid        NOT NULL REFERENCES tenants (tenant_id),
    delivery_id        uuid        NOT NULL,
    test_id            uuid        NOT NULL,
    test_version       integer     NOT NULL,
    title              text        NOT NULL,
    review_policy      text        NOT NULL
                       CHECK (review_policy IN ('none', 'responses', 'responses_and_solutions')),
    state              text        NOT NULL CHECK (state IN ('open', 'closed')),
    -- When the kernel closes the delivery and completes every attempt of it
    -- then open, by its own clock; NULL for a delivery without an end.
    ends_at            timestamptz,
    -- Whether a candidate's end waits until every question of the current
    -- test part that holds an interaction and is open is answered.
    end_waits_for_answers boolean  NOT NULL,
    -- Whether the first option a candidate chooses in a question of one
    -- choice is their final answer.
    answers_final_when_chosen boolean NOT NULL,
    -- The minutes before the end of a time limit at which its candidates
    -- are warned.
    time_warning_minutes integer   NOT NULL
                       CHECK (time_warning_minutes BETWEEN 1 AND 60),
    -- The share of its attempts, in per cent, that may draw an item while
    -- enough others remain; NULL for a delivery that draws without a limit.
    exposure_limit_percent integer CHECK (exposure_limit_percent BETWEEN 1 AND 99),
    -- How many seconds the breaks of one attempt may take together; NULL for
    -- a delivery whose breaks only the attempt's end limits.
    break_seconds      integer     CHECK (break_seconds BETWEEN 0 AND 86400),
    -- The Config Key and the Browser Exam Keys of Safe Exam Browser, in
    -- lower-case hexadecimal, against which each candidate request of an
    -- open attempt is checked; both NULL for a delivery taken in any browser.
    safe_exam_browser_config_key text CHECK (safe_exam_browser_config_key ~ '^[0-9a-f]{64}$'),
    safe_exam_browser_browser_exam_keys text[]
                       CHECK (cardinality(safe_exam_browser_browser_exam_keys) BETWEEN 1 AND 20
                              AND array_to_string(safe_exam_browser_browser_exam_keys, ' ')
                                  ~ '^[0-9a-f]{64}( [0-9a-f]{64})*$'),
    -- When each test part of its test opens and closes, in the test's
    -- order, as `src/deliveries/schedules.rs` writes it; NULL for a
    -- delivery whose parts have no schedule.
    part_schedule      jsonb,
    -- The bulk job that removes the delivery with its attempts, from the
    -- moment a client asked for its deletion, after which no request
    -- retrieves either; NULL until then.
    removal            uuid,
    -- The number of the delivery's latest rescoring, 0 before the first.
    latest_rescoring   integer     NOT NULL DEFAULT 0 CHECK (latest_rescoring >= 0),
    -- The bulk job that re-evaluates the completed attempts whose outcomes
    -- reflect an earlier rescoring; of those completed when the latest
    -- rescoring was asked for, how many it has re-evaluated, skipped, and
    -- left; and the last completed attempt it visited, in order of
    -- identifier, NULL before the first. All are NULL while no rescoring
    -- runs.
    rescoring_job      uuid,
    attempts_rescored  integer     CHECK ((rescoring_job IS NULL) = (attempts_rescored IS NULL)),
    attempts_skipped   integer     CHECK ((rescoring_job IS NULL) = (attempts_skipped IS NULL)),
    attempts_remaining integer     CHECK ((rescoring_job IS NULL) = (attempts_remaining IS NULL)),
    rescoring_visited  uuid        CHECK (rescoring_job IS NOT NULL OR rescoring_visited IS NULL),
    created_at         timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (tenant_id, delivery_id),
    FOREIGN KEY (tenant_id, test_id, test_version) REFERENCES content_versions (tenant_id, content_id, version),
    CHECK ((safe_exam_browser_config_key IS NULL) = (safe_exam_browser_browser_exam_keys IS NULL))
);

-- A rescoring of a delivery: the item version that replaces, from that
-- rescoring on, the versions of the item the delivery's test version pins
-- and earlier rescorings recorded.
CREATE TABLE delivery_replacements (
    tenant_id    uuid    NOT NULL,
    delivery_id  uuid    NOT NULL,
    rescoring    integer NOT NULL CHECK (rescoring > 0),
    item_id      uuid    NOT NULL,
    item_version integer NOT NULL,
    PRIMARY KEY (tenant_id, delivery_id, rescoring),
    FOREIGN KEY (tenant_id, delivery_id) REFERENCES deliveries (tenant_id, delivery_id),
    FOREIGN KEY (tenant_id, item_id, item_version) REFERENCES content_versions (tenant_id, content_id, version)
);

-- Deleting an item finds the rescorings that name its versions.
CREATE INDEX delivery_replacements_item ON delivery_replacements (tenant_id, item_id, item_version);

-- How many attempts of a delivery with an exposure limit have started, and
-- how many of them drew the item of each item reference, an object of
-- counts by reference. A start locks the row FOR UPDATE, so that attempts
-- started at once are drawn one after another.
CREATE TABLE delivery_exposures (
    tenant_id   uuid    NOT NULL,
    delivery_id uuid    NOT NULL,
    attempts    integer NOT NULL DEFAULT 0 CHECK (attempts >= 0),
    drawn       jsonb   NOT NULL DEFAULT '{}',
    PRIMARY KEY (tenant_id, delivery_id),
    FOREIGN KEY (tenant_id, delivery_id) REFERENCES deliveries (tenant_id, delivery_id)
);

-- The queue of deliveries' ends: a row for each delivery whose end the
-- kernel has not applied, which a worker of any instance claims once it has
-- passed, for the time of its lease, and processes in a transaction of the
-- delivery's tenant, closing the delivery and making the deadline of each
-- attempt of it then open due.
CREATE TABLE delivery_ends (
    tenant_id     uuid        NOT NULL,
    delivery_id   uuid        NOT NULL,
    -- The delivery's `ends_at`.
    due_at        timestamptz NOT NULL,
    -- Until when the worker that claimed the row holds it; another worker
    -- claims it after, as when the first stopped.
    claimed_until timestamptz,
    -- How many times in a row its processing has failed: the kernel holds
    -- the row back, through `claimed_until`, as it holds back a deadline.
    processing_failures integer NOT NULL DEFAULT 0 CHECK (processing_failures >= 0),
    PRIMARY KEY (tenant_id, delivery_id),
    FOREIGN KEY (tenant_id, delivery_id) REFERENCES deliveries (tenant_id, delivery_id)
);

CREATE INDEX delivery_ends_due ON delivery_ends (due_at);

-- The delivery list finds the deliveries in one state, or of one test, in
-- order of identifier; deleting a test finds the deliveries of its versions.
CREATE INDEX deliveries_state ON deliveries (tenant_id, state, delivery_id);
CREATE INDEX deliveries_test ON deliveries (tenant_id, test_id, delivery_id);
CREATE INDEX deliveries_removal ON deliveries (tenant_id, removal) WHERE removal IS NOT NULL;
-- A step of a rescoring job finds the delivery whose rescoring it runs.
CREATE INDEX deliveries_rescoring ON deliveries (tenant_id, rescoring_job)
    WHERE rescoring_job IS NOT NULL;

ALTER TABLE deliveries ENABLE ROW LEVEL SECURITY;
ALTER TABLE deliveries FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON deliveries
    USING (tenant_id = (SELECT provatia_current_tenant()))
    WITH CHECK (tenant_id = (SELECT provatia_current_tenant()));

ALTER TABLE delivery_ends ENABLE ROW LEVEL SECURITY;
ALTER TABLE delivery_ends FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON delivery_ends
    USING (tenant_id = (SELECT provatia_current_tenant()))
    WITH CHECK (tenant_id = (SELECT provatia_current_tenant()));

ALTER TABLE delivery_exposures ENABLE ROW LEVEL SECURITY;
ALTER TABLE delivery_exposures FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON delivery_exposures
    USING (tenant_id = (SELECT provatia_current_tenant()))
    WITH CHECK (tenant_id = (SELECT provatia_current_tenant()));

ALTER TABLE delivery_replacements ENABLE ROW LEVEL SECURITY;
ALTER TABLE delivery_replacements FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON delivery_replacements
    USING (tenant_id = (SELECT provatia_current_tenant()))
    WITH CHECK (tenant_id = (SELECT provatia_current_tenant()));

-- A request that starts an attempt, a completion, and a step of a rescoring
-- job lock the delivery's row FOR SHARE, which the grant of UPDATE on a
-- column permits. A replacement never changes, and is deleted with its
-- delivery.
GRANT SELECT, INSERT, DELETE ON deliveries, delivery_replacements TO provatia_tenant;
GRANT SELECT, INSERT, UPDATE, DELETE ON delivery_ends, delivery_exposures TO provatia_tenant;
GRANT UPDATE (title, review_policy, state, ends_at, part_schedule, removal, latest_rescoring,
              rescoring_job, attempts_rescored, attempts_skipped, attempts_remaining,
              rescoring_visited, safe_exam_browser_config_key,
              safe_exam_browser_browser_exam_keys)
    ON deliveries TO provatia_tenant;
