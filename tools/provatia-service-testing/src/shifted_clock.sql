-- Sets the clock of the database it runs in off the server's by the setting
-- `test.clock_shift` of its session, such as `60 s` or `-60 s`: `now()` and
-- `clock_timestamp()` of `public` come before those of `pg_catalog` in every
-- later session, and in the defaults of the columns a migration creates.
CREATE OR REPLACE FUNCTION public.now() RETURNS timestamptz LANGUAGE sql STABLE PARALLEL SAFE
    RETURN pg_catalog.now() + current_setting('test.clock_shift')::interval;
CREATE OR REPLACE FUNCTION public.clock_timestamp() RETURNS timestamptz LANGUAGE sql VOLATILE PARALLEL SAFE
    RETURN pg_catalog.clock_timestamp() + current_setting('test.clock_shift')::interval;
DO $$
BEGIN
    EXECUTE format('ALTER DATABASE %I SET search_path = public, pg_catalog', current_database());
    EXECUTE format('ALTER DATABASE %I SET test.clock_shift = %L', current_database(),
                   current_setting('test.clock_shift'));
END $$;
