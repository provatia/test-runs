-- Deliveries: test versions made available to candidates, and the queue of
-- their ends. A delivery's test version never changes; a client changes its
-- title, review policy, end, keys of Safe Exam Browser, credentials of its
-- CAT engines, and, until an attempt starts, the schedule of its test parts;
-- rescores it; closes it; and deletes it.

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
    -- The minutes before the end of a time limit at which its candidates
    -- are warned.
    time_warning_minutes integer   NOT NULL
                       CHECK (time_warning_minutes BETWEEN 1 AND 60),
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
    removal_job        uuid,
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
    -- How often the credentials of its CAT engines were given anew, which
    -- its entity tag covers in their place, since no answer holds them.
    engine_credential_changes integer NOT NULL DEFAULT 0 CHECK (engine_credential_changes >= 0),
    created_at         timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (tenant_id, delivery_id),
    FOREIGN KEY (tenant_id, test_id, test_version) REFERENCES content_versions (tenant_id, content_id, version),
    CHECK ((safe_exam_browser_config_key IS NULL) = (safe_exam_browser_browser_exam_keys IS NULL))
);

-- A rescoring of a delivery: the item version that replaces, from that
-- rescoring on, the versions of the item the delivery's test version pins
-- and earlier rescorings recorded; or the version of the delivery's test
-- whose scoring replaces that of the version delivered.
CREATE TABLE delivery_replacements (
    tenant_id   uuid    NOT NULL,
    delivery_id uuid    NOT NULL,
    rescoring   integer NOT NULL CHECK (rescoring > 0),
    content_id  uuid    NOT NULL,
    version     integer NOT NULL,
    -- Whether the item is annulled: every answer to it has the points of
    -- the version, which scored it before, and no version is replaced.
    annulled    boolean NOT NULL,
    -- Whether it is an item version that the test version of the same
    -- request pins, recorded before that one, and not one asked for alone.
    with_test   boolean NOT NULL,
    -- The idempotency key of the request that asked for it, if it had one.
    request     text    CHECK (length(request) BETWEEN 1 AND 255),
    PRIMARY KEY (tenant_id, delivery_id, rescoring),
    FOREIGN KEY (tenant_id, delivery_id) REFERENCES deliveries (tenant_id, delivery_id),
    FOREIGN KEY (tenant_id, content_id, version) REFERENCES content_versions (tenant_id, content_id, version)
);

-- Deleting a content object finds the rescorings that name its versions.
CREATE INDEX delivery_replacements_content ON delivery_replacements (tenant_id, content_id, version);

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
    -- the row back, through `claimed_until`, for longer each time.
    processing_failures integer NOT NULL DEFAULT 0 CHECK (processing_failures >= 0),
    PRIMARY KEY (tenant_id, delivery_id),
    FOREIGN KEY (tenant_id, delivery_id) REFERENCES deliveries (tenant_id, delivery_id)
);

CREATE INDEX delivery_ends_due ON delivery_ends (due_at);
-- A claim takes the row it may claim longest, of those that failed or of
-- those that did not.
CREATE INDEX delivery_ends_claims
    ON delivery_ends ((processing_failures > 0), greatest(due_at, claimed_until));

-- The delivery list finds the deliveries in one state, or of one test, in
-- order of identifier; deleting a test finds the deliveries of its versions.
CREATE INDEX deliveries_state ON deliveries (tenant_id, state, delivery_id);
CREATE INDEX deliveries_test ON deliveries (tenant_id, test_id, delivery_id);
CREATE INDEX deliveries_removal ON deliveries (tenant_id, removal_job)
    WHERE removal_job IS NOT NULL;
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
GRANT SELECT, INSERT, UPDATE, DELETE ON delivery_ends TO provatia_tenant;
GRANT UPDATE (title, review_policy, state, ends_at, part_schedule, removal_job, latest_rescoring,
              rescoring_job, attempts_rescored, attempts_skipped, attempts_remaining,
              rescoring_visited, safe_exam_browser_config_key,
              safe_exam_browser_browser_exam_keys, engine_credential_changes)
    ON deliveries TO provatia_tenant;
