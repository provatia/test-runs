-- Outages: the times in which no instance of the kernel served the database,
-- and the kernel's time, which tells of none before they are recorded
-- (`src/outages.rs`).

-- Until when the kernel is taken to serve: 15 seconds past the last note of
-- an instance that it does, NULL before the first; and when an instance last
-- started after none had served for longer than serving instances leave between
-- their notes. The table has one row.
CREATE TABLE serving (
    noted        boolean     PRIMARY KEY DEFAULT true CHECK (noted),
    serves_until timestamptz,
    restarted_at timestamptz
);

INSERT INTO serving DEFAULT VALUES;

-- An outage, from the last note before it to the first after it. Every one is
-- kept: an attempt stands still through it when it is next read, which may be
-- months later.
CREATE TABLE outages (
    ended_at timestamptz PRIMARY KEY,
    began_at timestamptz NOT NULL CHECK (began_at < ended_at)
);

-- The kernel's time, which is PostgreSQL's clock, so that all instances
-- share it. It fails with the SQLSTATE `PV001` while more time than the
-- notes allow has passed since the last one: an outage that no instance has
-- recorded yet.
--
-- For an attempt whose time runs from `time_runs_from` on, an outage that
-- ended later comes first: `moment` is then when the attempt's time began to
-- stand still in it, and `outage_ended_at` its end, which is NULL otherwise.
--
-- The function is volatile, so that a statement that waits for the lock on
-- an attempt's row, and evaluates its select list again with the row as it is
-- then, reads the notes and the outages as they are then too: a table it
-- joins, it would read as the statement began (PostgreSQL, "Read Committed
-- Isolation Level", "Function Volatility Categories").
CREATE FUNCTION provatia_time(
    time_runs_from timestamptz DEFAULT 'infinity',
    OUT moment timestamptz,
    OUT outage_ended_at timestamptz
)
    LANGUAGE plpgsql
    AS $$
        DECLARE
            noted_until timestamptz;
            stood_from timestamptz;
        BEGIN
            -- Before the notes, one of which may be made meanwhile.
            moment := clock_timestamp();
            SELECT serving.serves_until, missed.stood_from, missed.ended_at
            INTO noted_until, stood_from, outage_ended_at
            FROM public.serving LEFT JOIN LATERAL (
                SELECT greatest(began_at, time_runs_from) AS stood_from, ended_at
                FROM public.outages WHERE ended_at > time_runs_from ORDER BY ended_at LIMIT 1
            ) AS missed ON true;
            IF moment > noted_until THEN
                RAISE EXCEPTION 'an outage of the kernel is not recorded yet' USING ERRCODE = 'PV001';
            END IF;
            moment := coalesce(stood_from, moment);
        END
    $$;

GRANT SELECT ON serving, outages TO provatia_tenant, provatia_directory;
GRANT UPDATE (serves_until, restarted_at) ON serving TO provatia_directory;
GRANT INSERT ON outages TO provatia_directory;
