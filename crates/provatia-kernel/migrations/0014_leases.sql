-- Leases: the work that one kernel instance of an installation does at a
-- time, for every instance, which the instance holding its lease does
-- until the lease ends. Only the database named main uses it.

-- A lease, held by the instance `holder` until `held_until`, by the
-- kernel's clock; another instance takes it once it has ended, as when its
-- holder stopped.
CREATE TABLE leases (
    name       text        PRIMARY KEY CHECK (name IN ('gauges', 'object_store_collection', 'expiry')),
    holder     uuid        NOT NULL,
    held_until timestamptz NOT NULL,
    -- When the work's last run ended, by the kernel's clock, for work done
    -- at an interval: the next run begins once the interval has passed
    -- since. NULL before the first run, and for work done continuously.
    ran_at     timestamptz
);

GRANT SELECT, INSERT, UPDATE ON leases TO provatia_directory;
