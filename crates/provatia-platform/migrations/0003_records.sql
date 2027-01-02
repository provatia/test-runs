-- Records: the audit trail and the event log of each organisation, both
-- written in the transaction of the change they describe (design decision
-- "Events and audit records are two tables of rows that nothing changes").
-- The audit trail lives as long as the organisation, an event for 90 days.

-- An audit record: who asked for what, and when. The actor is a staff
-- member or a platform credential, by identifier, or the operator, and
-- the resource is named by its identifier as the API writes it. Its time
-- is the one its UUIDv7 identifier holds, so that the trail's order by
-- identifier is the order of its times. A change to an examination, or to
-- the additional time of an entry, names the fields it changed. No role may
-- change or delete one.
CREATE TABLE audit_records (
    organization_id uuid        NOT NULL REFERENCES organizations (organization_id) ON DELETE CASCADE,
    audit_record_id uuid        NOT NULL,
    recorded_at     timestamptz NOT NULL,
    actor           text        NOT NULL CHECK (actor IN (
                                    'staff_member', 'platform_credential', 'operator')),
    actor_id        uuid        CHECK ((actor = 'operator') = (actor_id IS NULL)),
    action          text        NOT NULL,
    resource        text        NOT NULL,
    changes         jsonb,
    PRIMARY KEY (organization_id, audit_record_id)
);

-- The trail of an actor, of an action, and of a resource, each in order of
-- identifier; a range of times is one of identifiers.
CREATE INDEX audit_records_actor ON audit_records (organization_id, actor_id, audit_record_id);
CREATE INDEX audit_records_action ON audit_records (organization_id, action, audit_record_id);
CREATE INDEX audit_records_resource ON audit_records (organization_id, resource, audit_record_id);

CALL provatia_isolate('audit_records');

GRANT SELECT, INSERT ON audit_records TO provatia_platform_organization;

-- The audit record of what is asked of the kernel under kernel_key and cannot
-- be found there again, from before the kernel is asked until what came of it
-- is recorded or it is known not to be carried out. One whose answer was lost
-- enters the trail, with the time and the identifier it has here, at due_at,
-- when no request for it is at work any more.
CREATE TABLE unconfirmed_records (
    organization_id uuid        NOT NULL REFERENCES organizations (organization_id) ON DELETE CASCADE,
    kernel_key      text        NOT NULL,
    audit_record_id uuid        NOT NULL,
    recorded_at     timestamptz NOT NULL,
    due_at          timestamptz NOT NULL,
    actor           text        NOT NULL CHECK (actor IN ('staff_member', 'platform_credential')),
    actor_id        uuid        NOT NULL,
    action          text        NOT NULL,
    resource        text        NOT NULL,
    PRIMARY KEY (organization_id, kernel_key)
);

CALL provatia_isolate('unconfirmed_records');

GRANT SELECT, INSERT, DELETE ON unconfirmed_records TO provatia_platform_organization;

-- An event: a change of state, with the state of the resource after it.
-- Events are ordered by sequence and read as the kernel's are
-- (docs/kernel.md, "Event visibility"), so that a reader never misses one
-- whose transaction committed after that of a later one.
CREATE TABLE events (
    organization_id uuid        NOT NULL REFERENCES organizations (organization_id) ON DELETE CASCADE,
    sequence        bigint      GENERATED ALWAYS AS IDENTITY,
    type            text        NOT NULL CHECK (type IN (
                                    'candidate.created', 'candidate.changed', 'candidate.erased',
                                    'examination.created', 'examination.changed',
                                    'examination.published', 'examination.closed',
                                    'examination.rescored', 'examination.deleted', 'entry.added',
                                    'entry.withdrawn', 'entry.reinstated', 'entry.deleted',
                                    'entry.waiting', 'entry.admitted', 'entry.refused',
                                    'entry.completed', 'incident.recorded',
                                    'response.created', 'response.awaiting_adjudication',
                                    'response.settled', 'response.reopened', 'score.corrected',
                                    'result.cancelled', 'results.released',
                                    'content.versioned', 'content.deleted', 'attempt.started',
                                    'attempt.suspended', 'attempt.resumed', 'attempt.time_granted',
                                    'attempt.terminated', 'attempt.termination_lifted',
                                    'result.finalized', 'result.revised')),
    occurred_at     timestamptz NOT NULL DEFAULT now(),
    actor           text        NOT NULL CHECK (actor IN (
                                    'staff_member', 'platform_credential', 'candidate', 'operator',
                                    'assessment_platform')),
    actor_id        uuid        CHECK (
                                    (actor IN ('staff_member', 'platform_credential'))
                                    = (actor_id IS NOT NULL)),
    resource        text        NOT NULL,
    state           jsonb       NOT NULL,
    PRIMARY KEY (organization_id, sequence)
);

CALL provatia_isolate('events');

-- Holds a number of the events' sequence, below those the statement that
-- fires the trigger then takes, until the transaction ends. Its 62 bits are the
-- two integers of an advisory lock's key, a form no other lock of the
-- assessment platform has; a savepoint rolled back releases it with the
-- events it was for.
CREATE FUNCTION provatia_hold_event_sequence() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
        DECLARE
            held CONSTANT bigint := nextval('public.events_sequence_seq');
        BEGIN
            PERFORM pg_advisory_xact_lock((held >> 31)::integer, (held & 2147483647)::integer);
            RETURN NULL;
        END
    $$;

CREATE TRIGGER hold_sequence BEFORE INSERT ON events
    FOR EACH STATEMENT EXECUTE FUNCTION provatia_hold_event_sequence();

-- The sequence up to which every event is committed or will never be, for a
-- statement that begins after this one: the last one taken, or the lowest
-- held. The last taken is read first, so that a transaction that takes a
-- later one, unseen among the locks, records events after it; and a
-- transaction releases its locks once its events are visible (PostgreSQL 17,
-- src/backend/access/transam/xact.c, CommitTransaction).
CREATE FUNCTION provatia_event_horizon() RETURNS bigint
    LANGUAGE plpgsql
    AS $$
        DECLARE
            last_taken CONSTANT bigint := (SELECT last_value FROM public.events_sequence_seq);
        BEGIN
            RETURN least(last_taken, (
                SELECT min((classid::bigint << 31) + objid::bigint) FROM pg_locks
                WHERE locktype = 'advisory' AND objsubid = 2
                  AND database = (SELECT oid FROM pg_database WHERE datname = current_database())));
        END
    $$;

-- The queue deletes the expired; no role may change an event.
GRANT SELECT, INSERT, DELETE ON events TO provatia_platform_organization;
GRANT USAGE, SELECT ON SEQUENCE events_sequence_seq TO provatia_platform_organization;
