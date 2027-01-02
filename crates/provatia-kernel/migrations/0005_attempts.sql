-- Attempts: each attempt's record, plan, and item sessions, the queue of
-- their deadlines, the candidate session tokens that authorise a
-- candidate's requests, and the view of the attempts a request retrieves.

-- The attempt record: what changes as the attempt goes on. Every write to an
-- attempt first locks this row.
CREATE TABLE attempts (
    tenant_id          uuid        NOT NULL,
    attempt_id         uuid        NOT NULL,
    delivery_id        uuid        NOT NULL,
    candidate          text        NOT NULL CHECK (length(candidate) BETWEEN 1 AND 255),
    -- Whether the client started it as a preview, which marks its result
    -- and its events.
    preview            boolean     NOT NULL,
    -- The PNP document of the start, as the client sent it, or NULL for
    -- none.
    pnp_document       text        CHECK (octet_length(pnp_document) <= 65536),
    state              text        NOT NULL
                       CHECK (state IN ('in_progress', 'suspended', 'completed')),
    -- Increases when the attempt's state or the candidate's position
    -- changes, a timed unit ends, or a time limit changes other than by the
    -- passage of time: the version a candidate's waiting request states it
    -- saw.
    version            integer     NOT NULL DEFAULT 0 CHECK (version >= 0),
    -- The plan index of the item the candidate is at, or NULL once the
    -- attempt has ended.
    position           integer     CHECK (position >= 0),
    -- Why the position last changed, the attempt's end included.
    position_change    text        NOT NULL
                       CHECK (position_change IN
                              ('started', 'moved', 'time_limit_elapsed', 'ended', 'terminated',
                               'delivery_ended', 'test_part_opened', 'section_ended',
                               'section_cut_short')),
    -- Whether the attempt awaits a stage of an adaptive section from its
    -- CAT engine, suspended or not, as its test session reports it.
    awaiting_stage     boolean     NOT NULL,
    -- The scheduled test part whose opening the attempt awaits, suspended
    -- or not, with its title and opening, as `src/attempts/status.rs`
    -- writes it; NULL while it awaits none.
    awaiting_test_part jsonb,
    -- The scheduled test parts that closed before the attempt started,
    -- each with its title, as `src/attempts/status.rs` writes them.
    test_parts_closed_before_start jsonb NOT NULL DEFAULT '[]',
    -- The test-level part of the runtime's serialised test session, whose
    -- size does not grow with the number of items.
    test_session       jsonb       NOT NULL,
    -- That part as it stood when an end of the attempt could not read it, and
    -- put another in its place; NULL otherwise.
    unreadable         jsonb,
    -- The timer of each active timed unit, with the unit's title and
    -- visibility, as of the last change, in its stored form,
    -- `src/attempts/timers.rs`, which carries the version of the form: a
    -- waiting request reports the remaining times from it.
    timers             jsonb       NOT NULL,
    -- How many of its items have been presented.
    items_presented    integer     NOT NULL DEFAULT 0 CHECK (items_presented >= 0),
    -- The items that hold a response the candidate gave, a bit for each
    -- index of the plan (`src/attempts/responded.rs`): a view of one item
    -- names them all, and reads no item session but its own.
    responded          bytea       NOT NULL DEFAULT '',
    -- The items that ask for an answer, hold none, and are closed, so that
    -- they take none any more, a bit for each as in `responded`.
    closed_unanswered  bytea       NOT NULL DEFAULT '',
    -- The labels of the choices the candidate chose in each item of the
    -- plan whose only interaction is a labelled choice interaction
    -- (`src/attempts/responded.rs`), joined by a space, at its index, NULL
    -- for an item without them, which a view of one item names alike; the
    -- column is NULL where no item has any, since each save writes the row
    -- anew, an empty array with it.
    chosen_labels      text[]      CHECK (cardinality(chosen_labels) > 0),
    -- How many questions are answered of each item of the plan that stands
    -- for several (`src/attempts/responded.rs`), at its index, 0 for any
    -- other, which a view of one item tells alike; NULL where none is.
    questions_answered smallint[]  CHECK (cardinality(questions_answered) > 0),
    -- The bytes by which the candidate's changes have made its responses
    -- longer, as `src/attempts/candidate/changes.rs` counts and bounds them:
    -- less than 0 where the candidate has shortened what the content gives.
    response_bytes     bigint      NOT NULL DEFAULT 0,
    -- Whether the candidate may take breaks, as the PNP document says:
    -- read from it once, at the start.
    breaks_granted     boolean     NOT NULL,
    -- How long the breaks took together, but for the one running.
    break_milliseconds bigint      NOT NULL DEFAULT 0 CHECK (break_milliseconds >= 0),
    -- The break the candidate is on, or that a client's suspension took over:
    -- the identifier of the request that started it; NULL without one.
    break_save         text        CHECK (length(break_save) BETWEEN 1 AND 255
                                          AND (break_save IS NULL OR state = 'suspended')),
    -- When it started, or a resumption gave it back; NULL while they are on
    -- none.
    break_started_at   timestamptz CHECK (break_started_at IS NULL OR break_save IS NOT NULL),
    -- The highest `order` of the suspensions and resumptions that clients
    -- asked for with one, of which the kernel carries out none lower; 0
    -- before the first.
    order_taken        bigint      NOT NULL DEFAULT 0 CHECK (order_taken >= 0),
    -- The number of the delivery's latest rescoring when the attempt
    -- started, 0 before the first: its plan pins that rescoring's
    -- replacements and those of earlier ones.
    pinned_rescoring   integer     NOT NULL CHECK (pinned_rescoring >= 0),
    -- The number of the delivery's rescoring whose replacements the
    -- attempt's outcomes reflect: the item versions its item sessions were
    -- re-evaluated against, beyond those its plan pins.
    scored_rescoring   integer     NOT NULL CHECK (scored_rescoring >= pinned_rescoring),
    -- Those rescorings whose replacement the attempt's sessions of the item
    -- could not be re-evaluated against, which left the item's outcomes as
    -- they were: an object of the reason of each by its number; NULL for
    -- none.
    refused_rescorings jsonb       CHECK (refused_rescorings <> '{}'),
    -- The QTI identifiers of the adaptive sections a CAT engine that did not
    -- recover cut short, in the order cut; NULL for none.
    sections_cut_short text[]      CHECK (cardinality(sections_cut_short) > 0),
    -- The review policy a client gave the completed attempt, which holds in
    -- the place of its delivery's; NULL where the delivery's holds.
    review_policy      text
                       CHECK (review_policy IN ('none', 'responses', 'responses_and_solutions')),
    -- Whether an upload to it was ever begun, from when on the object store
    -- may hold objects under it, those that no candidate file names
    -- included, which its removal removes.
    uploaded           boolean     NOT NULL DEFAULT false,
    -- The bulk job that removes the attempt, from the moment a client asked
    -- for its removal, after which no request retrieves it; NULL until then.
    removal_job        uuid,
    created_at         timestamptz NOT NULL DEFAULT now(),
    -- From when on its time runs and is still to be applied: its last change
    -- while it is in progress, the limit of a break during one, and infinite
    -- while it is suspended otherwise and once it is completed. It has yet to
    -- stand still through an outage that ended later (`0016_outages.sql`).
    time_runs_from     timestamptz NOT NULL,
    PRIMARY KEY (tenant_id, attempt_id),
    FOREIGN KEY (tenant_id, delivery_id) REFERENCES deliveries (tenant_id, delivery_id)
);

-- A candidate has at most one open attempt in a delivery.
CREATE UNIQUE INDEX attempts_open ON attempts (tenant_id, delivery_id, candidate)
    WHERE state <> 'completed' AND removal_job IS NULL;

-- The attempt list finds a delivery's attempts, those of one candidate, or
-- those in one state, in order of identifier, as a rescoring finds the
-- completed attempts it re-evaluates; erasing a candidate finds the
-- candidate's attempts in every delivery, and a bulk job those it removes,
-- after the last it removed. A rescoring counts the completed attempts of
-- its delivery in the index of their state, which holds those no removal was
-- asked for, as every list by state reads them.
CREATE INDEX attempts_delivery ON attempts (tenant_id, delivery_id, attempt_id);
CREATE INDEX attempts_candidate ON attempts (tenant_id, candidate, delivery_id, attempt_id);
CREATE INDEX attempts_delivery_state ON attempts (tenant_id, delivery_id, state, attempt_id)
    WHERE removal_job IS NULL;
CREATE INDEX attempts_removal ON attempts (tenant_id, removal_job, attempt_id)
    WHERE removal_job IS NOT NULL;

-- Whether an attempt began while a version scored its delivery.
CREATE INDEX attempts_rescoring ON attempts (tenant_id, delivery_id, pinned_rescoring);

-- The attempts a request retrieves: those whose removal, and whose
-- delivery's removal, no client has asked for, through which a request
-- finds an attempt it reads. It runs with the privileges of its caller, so
-- that row-level security limits it to the caller's tenant, and names one
-- table in FROM, so that a lock taken through it locks only the attempt's
-- row (PostgreSQL, "The Locking Clause").
CREATE VIEW retrievable_attempts WITH (security_invoker = true) AS
    SELECT * FROM attempts attempt
    WHERE attempt.removal_job IS NULL
      AND EXISTS (SELECT FROM deliveries delivery
                  WHERE delivery.tenant_id = attempt.tenant_id
                    AND delivery.delivery_id = attempt.delivery_id
                    AND delivery.removal_job IS NULL);

-- The attempts that are open: not completed, and not to be removed. Whatever
-- asks whether a candidate, a delivery, or a tenant has one reads it here,
-- through the index `attempts_open`.
CREATE VIEW open_attempts WITH (security_invoker = true) AS
    SELECT * FROM attempts WHERE state <> 'completed' AND removal_job IS NULL;

-- The plan of an attempt: what it delivers of each item, in the order the test
-- presents its items, fixed when it starts and extended by each stage of an
-- adaptive section. It is one row, so that a start writes one and a request
-- that needs the plan reads one, however long the test. The item versions have
-- no foreign key: a test version pins an item of each version an attempt of
-- its delivery delivers, and the attempt refers to the delivery, so what it
-- delivers is kept without a lock on each version at every start.
CREATE TABLE attempt_plans (
    tenant_id     uuid      NOT NULL,
    attempt_id    uuid      NOT NULL,
    -- The key of each item: the identifier of its item reference, followed, in
    -- a section that selects with replacement, by the number of its instance
    -- in brackets, as `I1[2]`, since such a section makes "each element ...
    -- eligible for selection multiple times" (QTI 3.0.1 information model,
    -- section 5.129.2).
    item_keys     text[]    NOT NULL,
    item_ids      uuid[]    NOT NULL,
    item_versions integer[] NOT NULL,
    -- The instance part of each item in the runtime's serialised test session:
    -- its seed, which no change alters.
    instances     json[]    NOT NULL,
    PRIMARY KEY (tenant_id, attempt_id),
    FOREIGN KEY (tenant_id, attempt_id) REFERENCES attempts (tenant_id, attempt_id),
    CHECK (cardinality(item_keys) = cardinality(item_ids)
           AND cardinality(item_keys) = cardinality(item_versions)
           AND cardinality(item_keys) = cardinality(instances))
);

-- An item session: one item's session part of the runtime's serialised test
-- session, written when the item is first presented and when it changes, with
-- what the plan holds of the item, so that a save reads this row and not the
-- plan.
-- An item the candidate was never at has no row: the seed of its instance
-- in the plan gives its session, closed once the test, its test part, or a
-- section that holds it has ended.
--
-- Its JSON is `json`, kept as it was written, since no statement looks into it:
-- as `jsonb`, 100 sessions take PostgreSQL 1.5 times as long to write, and 2.4
-- times as long to read.
--
-- Every save updates a row, whose new version stays in the row's page, out of
-- the index, while the page has room: of the updates of 400 attempts that save
-- 15 times each, 99.8 % find it with a tenth and a half of each page left
-- free, and 97.2 % with none.
CREATE TABLE item_sessions (
    tenant_id          uuid    NOT NULL,
    attempt_id         uuid    NOT NULL,
    -- The item's index in the plan, and what the plan holds of it there.
    plan_index         integer NOT NULL CHECK (plan_index >= 0),
    item_key           text    NOT NULL,
    item_id            uuid    NOT NULL,
    item_version       integer NOT NULL,
    instance           json    NOT NULL,
    session            json    NOT NULL,
    revision           integer NOT NULL CHECK (revision >= 0),
    -- The state each portable custom interaction of the item last reported,
    -- in its stored form, `src/attempts/interaction_states.rs`, which
    -- carries the version of the form.
    interaction_states json    NOT NULL,
    -- The session and the interaction states as they stood when an end of the
    -- attempt could not read them, and put others in their place, so that
    -- whoever scores the item finds the answer; the states alone where the
    -- session could be read; NULL otherwise.
    unreadable         json,
    PRIMARY KEY (tenant_id, attempt_id, plan_index),
    FOREIGN KEY (tenant_id, attempt_id) REFERENCES attempts (tenant_id, attempt_id)
) WITH (fillfactor = 85);

-- The deadline queue: the next moment at which time alone changes an
-- attempt, which a worker of any instance claims once it has passed, for
-- the time of its lease, and applies in a transaction of the attempt's
-- tenant. The row is the only record of that moment. It has no foreign
-- key to the attempt, whose check would lock the attempt: applying a
-- delivery's end writes the deadlines of its open attempts with the
-- delivery locked, while a completion holds the attempt and waits for the
-- delivery. Removing an attempt removes its deadline.
CREATE TABLE attempt_deadlines (
    tenant_id     uuid        NOT NULL,
    attempt_id    uuid        NOT NULL,
    -- When a maximum time of the attempt elapses, a scheduled test part
    -- opens or closes, a break reaches its limit, or the delivery has ended,
    -- whichever is first, by the kernel's clock.
    due_at        timestamptz NOT NULL,
    -- Until when the worker that claimed the row holds it; another worker
    -- claims it after, as when the first stopped.
    claimed_until timestamptz,
    -- How many times in a row its processing has failed: the kernel holds
    -- the row back, through `claimed_until`, for longer each time.
    processing_failures integer NOT NULL DEFAULT 0 CHECK (processing_failures >= 0),
    PRIMARY KEY (tenant_id, attempt_id)
);

CREATE INDEX attempt_deadlines_due ON attempt_deadlines (due_at);
-- A claim takes the row it may claim longest, of those that failed or of
-- those that did not.
CREATE INDEX attempt_deadlines_claims
    ON attempt_deadlines ((processing_failures > 0), greatest(due_at, claimed_until));

-- The identifier of each request for a break that was answered, whether it
-- started one or found one running, so that a late copy of it starts none.
CREATE TABLE break_requests (
    tenant_id  uuid NOT NULL,
    attempt_id uuid NOT NULL,
    save       text NOT NULL CHECK (length(save) BETWEEN 1 AND 255),
    PRIMARY KEY (tenant_id, attempt_id, save),
    FOREIGN KEY (tenant_id, attempt_id) REFERENCES attempts (tenant_id, attempt_id)
);

-- A candidate session token, kept only as its SHA-256 digest.
CREATE TABLE candidate_session_tokens (
    tenant_id    uuid        NOT NULL,
    token_digest bytea       NOT NULL,
    attempt_id   uuid        NOT NULL,
    expires_at   timestamptz NOT NULL,
    PRIMARY KEY (tenant_id, token_digest),
    FOREIGN KEY (tenant_id, attempt_id) REFERENCES attempts (tenant_id, attempt_id)
);

-- Erasing a candidate and removing an attempt find the attempt's tokens.
CREATE INDEX candidate_session_tokens_attempt ON candidate_session_tokens (tenant_id, attempt_id);
-- The deletion of expired tokens finds them across tenants.
CREATE INDEX candidate_session_tokens_expires_at ON candidate_session_tokens (expires_at);

ALTER TABLE attempts ENABLE ROW LEVEL SECURITY;
ALTER TABLE attempts FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON attempts
    USING (tenant_id = (SELECT provatia_current_tenant()))
    WITH CHECK (tenant_id = (SELECT provatia_current_tenant()));

ALTER TABLE attempt_plans ENABLE ROW LEVEL SECURITY;
ALTER TABLE attempt_plans FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON attempt_plans
    USING (tenant_id = (SELECT provatia_current_tenant()))
    WITH CHECK (tenant_id = (SELECT provatia_current_tenant()));

ALTER TABLE item_sessions ENABLE ROW LEVEL SECURITY;
ALTER TABLE item_sessions FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON item_sessions
    USING (tenant_id = (SELECT provatia_current_tenant()))
    WITH CHECK (tenant_id = (SELECT provatia_current_tenant()));

ALTER TABLE attempt_deadlines ENABLE ROW LEVEL SECURITY;
ALTER TABLE attempt_deadlines FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON attempt_deadlines
    USING (tenant_id = (SELECT provatia_current_tenant()))
    WITH CHECK (tenant_id = (SELECT provatia_current_tenant()));

ALTER TABLE break_requests ENABLE ROW LEVEL SECURITY;
ALTER TABLE break_requests FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON break_requests
    USING (tenant_id = (SELECT provatia_current_tenant()))
    WITH CHECK (tenant_id = (SELECT provatia_current_tenant()));

ALTER TABLE candidate_session_tokens ENABLE ROW LEVEL SECURITY;
ALTER TABLE candidate_session_tokens FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON candidate_session_tokens
    USING (tenant_id = (SELECT provatia_current_tenant()))
    WITH CHECK (tenant_id = (SELECT provatia_current_tenant()));

-- Tokens are added and expire, and the answer to a request for a break stays.
-- Every row of an attempt is deleted when a bulk job removes it. A lock taken
-- through the view of retrievable attempts needs UPDATE on it.
GRANT SELECT, INSERT, UPDATE, DELETE ON attempts, attempt_plans, item_sessions TO provatia_tenant;
GRANT SELECT, INSERT, DELETE ON break_requests, candidate_session_tokens TO provatia_tenant;
GRANT SELECT, INSERT, UPDATE, DELETE ON attempt_deadlines TO provatia_tenant;
GRANT SELECT, UPDATE ON retrievable_attempts, open_attempts TO provatia_tenant;
