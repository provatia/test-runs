-- Events: an immutable event for each change of state, written in the
-- transaction that makes the change.
--
-- Events are ordered by sequence. A transaction may take a sequence and
-- commit after one that took a later one, so each holds, from before it
-- takes its first until it ends, an advisory lock whose key is a lower
-- number, and a reader reads up to the lowest number held alone
-- (docs/kernel.md, "Event visibility"). An event that becomes visible
-- therefore always follows every event already visible, so a reader that
-- stepped past a position never misses an event before it.

CREATE TABLE events (
    tenant_id     uuid        NOT NULL REFERENCES tenants (tenant_id),
    sequence      bigint      GENERATED ALWAYS AS IDENTITY,
    type          text        NOT NULL CHECK (type IN (
                                  'delivery.created', 'delivery.updated', 'delivery.closed',
                                  'delivery.rescored', 'delivery.deleted', 'delivery.removed',
                                  'attempt.started', 'attempt.suspended', 'attempt.resumed',
                                  'attempt.completed', 'candidate.erased', 'candidate.removed',
                                  'result.created', 'result.revised', 'result.finalized',
                                  'outage.ended')),
    occurred_at   timestamptz NOT NULL DEFAULT now(),
    actor         text        NOT NULL CHECK (actor IN ('credential', 'candidate', 'kernel')),
    credential_id uuid,
    resource_type text        NOT NULL CHECK (resource_type IN (
                                  'delivery', 'attempt', 'result', 'candidate', 'outage')),
    -- The resource's identifier; a candidate has none the kernel keeps, and
    -- an outage none.
    resource_id   uuid        CHECK ((resource_type IN ('candidate', 'outage')) = (resource_id IS NULL)),
    state         jsonb       NOT NULL,
    -- Whether it concerns a preview attempt: the attempt or its result.
    preview       boolean     NOT NULL,
    PRIMARY KEY (tenant_id, sequence),
    FOREIGN KEY (tenant_id, credential_id) REFERENCES api_credentials (tenant_id, credential_id),
    CHECK ((actor = 'credential') = (credential_id IS NOT NULL))
);

-- Where the statistics know one tenant alone, as that of a first large
-- customer, PostgreSQL would expect every event to be of whichever tenant
-- reads the log, and would read those of all others to find its own. It is
-- told to expect one in a thousand instead (ALTER TABLE, "n_distinct"),
-- chosen, so that a read goes by the tenant first.
ALTER TABLE events ALTER COLUMN tenant_id SET (n_distinct = 1000);

-- The expired are deleted in order.
CREATE UNIQUE INDEX events_sequence ON events (sequence);

-- The use of a tenant counts the attempts that started in a month, whose
-- events lie among those of every tenant.
CREATE INDEX events_starts ON events (tenant_id, occurred_at) WHERE type = 'attempt.started' AND NOT preview;

-- Holds a number of the events' sequence, below every one that the
-- transaction takes for its events, until it ends. Its 62 bits are the two
-- integers of an advisory lock's key, a form no other lock of the kernel has.
-- A transaction holds one, however many statements record its events: the
-- server has room for a limited number of locks, and an outage is told to
-- every tenant at once. A savepoint rolled back releases it, and forgets it,
-- with the events it was for.
CREATE FUNCTION provatia_hold_event_sequence() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
        DECLARE
            held bigint;
        BEGIN
            IF current_setting('provatia.holds_event_sequence', true) = 'true' THEN
                RETURN NULL;
            END IF;
            held := nextval('public.events_sequence_seq');
            PERFORM pg_advisory_xact_lock((held >> 31)::integer, (held & 2147483647)::integer);
            PERFORM set_config('provatia.holds_event_sequence', 'true', true);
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

-- The position of the last event each API credential read. The age of the
-- first event after it is the lag of the client that follows the log.
CREATE TABLE event_reads (
    tenant_id     uuid   NOT NULL,
    credential_id uuid   NOT NULL,
    sequence      bigint NOT NULL,
    PRIMARY KEY (tenant_id, credential_id),
    FOREIGN KEY (tenant_id, credential_id) REFERENCES api_credentials (tenant_id, credential_id)
);

ALTER TABLE events ENABLE ROW LEVEL SECURITY;
ALTER TABLE events FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON events
    USING (tenant_id = (SELECT provatia_current_tenant()))
    WITH CHECK (tenant_id = (SELECT provatia_current_tenant()));

ALTER TABLE event_reads ENABLE ROW LEVEL SECURITY;
ALTER TABLE event_reads FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON event_reads
    USING (tenant_id = (SELECT provatia_current_tenant()))
    WITH CHECK (tenant_id = (SELECT provatia_current_tenant()));

GRANT USAGE, SELECT ON SEQUENCE events_sequence_seq TO provatia_tenant;
-- Events are immutable, and deleted once they expire, by provatia_expiry
-- (0013_cross_tenant.sql), or with their tenant.
GRANT SELECT, INSERT, DELETE ON events TO provatia_tenant;
GRANT SELECT, INSERT, UPDATE, DELETE ON event_reads TO provatia_tenant;
