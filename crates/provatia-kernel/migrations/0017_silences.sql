-- Silences: when each open attempt was last heard of, and since when nothing
-- was heard of one in progress (`src/attempts/silences.rs`).

-- When the candidate of an open attempt last sent a request, as of the last
-- time an instance wrote what it had heard, or, if later, 30 seconds after one
-- that a busy instance refused, or when the attempt was started or resumed. It
-- is unlogged, so that what is written of every candidate again and again
-- costs no write-ahead log: a server that crashed, and a replica that takes
-- its place, begin with it empty, and learn it from the next request of each
-- candidate. A row goes with the attempt's end.
CREATE UNLOGGED TABLE heard_attempts (
    tenant_id  uuid        NOT NULL,
    attempt_id uuid        NOT NULL,
    heard_at   timestamptz NOT NULL,
    -- No reference to `attempts`, whose check would wait for the lock that a
    -- change of the attempt holds.
    PRIMARY KEY (tenant_id, attempt_id)
) WITH (fillfactor = 70);

ALTER TABLE heard_attempts ENABLE ROW LEVEL SECURITY;
ALTER TABLE heard_attempts FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON heard_attempts
    USING (tenant_id = (SELECT provatia_current_tenant()))
    WITH CHECK (tenant_id = (SELECT provatia_current_tenant()));

GRANT SELECT, INSERT, UPDATE, DELETE ON heard_attempts TO provatia_tenant;

-- Since when an attempt last heard of at `heard_at` is cut off as of `moment`,
-- or NULL where it is not: a page that is connected asks again within 60
-- seconds of it, which an instance writes within 20. During an outage nobody
-- could be heard, so that one who was not cut off as it began is waited for
-- from its end.
CREATE FUNCTION provatia_silence(heard_at timestamptz, moment timestamptz)
    RETURNS timestamptz
    LANGUAGE plpgsql STABLE
    AS $$
        DECLARE
            silence CONSTANT interval := '90 seconds';
            outage record;
        BEGIN
            FOR outage IN
                SELECT began_at, ended_at FROM public.outages
                WHERE ended_at > heard_at AND moment - heard_at > silence
                ORDER BY ended_at
            LOOP
                IF outage.began_at - heard_at <= silence THEN
                    heard_at := outage.ended_at;
                END IF;
            END LOOP;
            RETURN CASE WHEN moment - heard_at > silence THEN heard_at END;
        END
    $$;
