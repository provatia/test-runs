-- Outages: the times in which no instance of the assessment platform served,
-- before the record of which it judges nothing by an hour (`src/outages.rs`),
-- and those of the kernel, as its event log told of them.

-- Until when the assessment platform is taken to serve: 15 seconds past the
-- last note of an instance that it does, NULL before the first; and when an
-- instance last started after none had served for longer than serving instances
-- leave between their notes. The table has one row.
CREATE TABLE serving (
    noted        boolean     PRIMARY KEY DEFAULT true CHECK (noted),
    serves_until timestamptz,
    restarted_at timestamptz
);

INSERT INTO serving DEFAULT VALUES;

GRANT SELECT ON serving TO provatia_platform_organization, provatia_platform_directory;
GRANT UPDATE (serves_until, restarted_at) ON serving TO provatia_platform_directory;

-- The time by which the hours of an examination are judged: when the
-- transaction began, by PostgreSQL's clock. It fails with the SQLSTATE `PV001`
-- while more time than the notes allow has passed since the last one: an
-- outage that no instance has recorded yet, after which the hours move.
CREATE FUNCTION provatia_time() RETURNS timestamptz
    LANGUAGE plpgsql
    AS $$
        BEGIN
            IF clock_timestamp() > (SELECT serves_until FROM public.serving) THEN
                RAISE EXCEPTION 'an outage is not recorded yet' USING ERRCODE = 'PV001';
            END IF;
            RETURN now();
        END
    $$;

-- The outages of the kernel, during which the time of every attempt of the
-- organisation stood still.
CREATE TABLE kernel_outages (
    organization_id uuid        NOT NULL REFERENCES organizations (organization_id) ON DELETE CASCADE,
    ended_at        timestamptz NOT NULL,
    began_at        timestamptz NOT NULL CHECK (began_at < ended_at),
    PRIMARY KEY (organization_id, ended_at)
);

CALL provatia_isolate('kernel_outages');

GRANT SELECT, INSERT ON kernel_outages TO provatia_platform_organization;
