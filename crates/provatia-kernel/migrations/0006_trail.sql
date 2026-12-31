-- Activity trail: every action in an attempt, appended in the
-- transaction of the change it records. An entry's sequence number orders it
-- within its attempt; every write to an attempt locks the attempt record
-- first, so entries are numbered one at a time.

CREATE TABLE attempt_trail (
    tenant_id     uuid        NOT NULL,
    attempt_id    uuid        NOT NULL,
    sequence      bigint      NOT NULL CHECK (sequence > 0),
    kind          text        NOT NULL CHECK (kind IN (
                                  'item_viewed', 'response_saved', 'item_submitted', 'navigated',
                                  'suspended', 'resumed', 'reconnected', 'time_granted',
                                  'time_limit_elapsed', 'adaptive_stage_received',
                                  'cat_engine_failure', 'terminated', 'delivery_ended',
                                  'attempt_completed')),
    actor         text        NOT NULL CHECK (actor IN ('candidate', 'credential', 'kernel')),
    -- The API credential of a client's action.
    credential_id uuid,
    -- The key of the item the action concerns, as the plan holds it.
    item          text,
    revision      integer,
    -- The identifier of the request that the entry records, by which one
    -- whose answer was lost is found carried out: the one a candidate's names,
    -- or the idempotency key of a client's.
    request       text        CHECK (length(request) BETWEEN 1 AND 255),
    -- The QTI identifier of the timed unit granted time or whose maximum
    -- time elapsed, or of the adaptive section a stage was received for or
    -- its CAT engine failed, and the seconds granted.
    unit          text,
    seconds       integer     CHECK (seconds > 0),
    -- Why the attempt was suspended, where a reason was given, or what the
    -- resumption ended: its candidate's break, or an outage.
    reason        text        CHECK (reason IN ('safe_exam_browser_required', 'break', 'outage')),
    -- Since when nothing had been heard of the candidate, where the entry ended
    -- a silence (`0017_silences.sql`).
    last_heard_at timestamptz CHECK (last_heard_at < occurred_at),
    occurred_at   timestamptz NOT NULL,
    PRIMARY KEY (tenant_id, attempt_id, sequence),
    FOREIGN KEY (tenant_id, attempt_id) REFERENCES attempts (tenant_id, attempt_id),
    FOREIGN KEY (tenant_id, credential_id) REFERENCES api_credentials (tenant_id, credential_id),
    CHECK ((actor = 'credential') = (credential_id IS NOT NULL)),
    CHECK (reason IS NULL OR kind = 'suspended' OR (kind = 'resumed' AND reason IN ('break', 'outage'))),
    CHECK (kind = 'reconnected' AND last_heard_at IS NOT NULL
           OR kind <> 'reconnected' AND last_heard_at IS NULL
           OR kind IN ('suspended', 'attempt_completed'))
);

-- A candidate's request looks for its identifier, so that it reads no more
-- as the trail grows.
CREATE INDEX attempt_trail_request ON attempt_trail (tenant_id, attempt_id, request)
    WHERE request IS NOT NULL;

-- The completion of an attempt tells of its silences, and few have one.
CREATE INDEX attempt_trail_silences ON attempt_trail (tenant_id, attempt_id)
    WHERE last_heard_at IS NOT NULL;

-- Deleting an API credential checks that no entry names it, and few do.
CREATE INDEX attempt_trail_credential ON attempt_trail (tenant_id, credential_id)
    WHERE credential_id IS NOT NULL;

ALTER TABLE attempt_trail ENABLE ROW LEVEL SECURITY;
ALTER TABLE attempt_trail FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON attempt_trail
    USING (tenant_id = (SELECT provatia_current_tenant()))
    WITH CHECK (tenant_id = (SELECT provatia_current_tenant()));

-- The trail is appended to, and deleted with its attempt.
GRANT SELECT, INSERT, DELETE ON attempt_trail TO provatia_tenant;
