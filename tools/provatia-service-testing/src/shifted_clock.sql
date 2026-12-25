-- Gives the database it runs in a clock of its own, off the server's by the
-- setting `test.clock_shift` of its session, such as `60 s` or `-60 s`:
-- `now()` and `clock_timestamp()` of `public` come before those of
-- `pg_catalog` in every later session, and in the defaults of the columns a
-- migration creates. `test.clock` holds by how much the clock is off, and
-- since when, so that a row added to it moves the clock of every session at
-- once, a statement that waits included, and `now()` stays, as PostgreSQL's
-- does, the moment at which the transaction began.
CREATE SCHEMA test;
GRANT USAGE ON SCHEMA test TO PUBLIC;
CREATE TABLE test.clock (since timestamptz NOT NULL, shift interval NOT NULL);
GRANT SELECT ON test.clock TO PUBLIC;
INSERT INTO test.clock VALUES ('-infinity', current_setting('test.clock_shift')::interval);
CREATE FUNCTION public.now() RETURNS timestamptz LANGUAGE sql STABLE PARALLEL SAFE
    RETURN pg_catalog.now()
        + (SELECT shift FROM test.clock WHERE since <= pg_catalog.now() ORDER BY since DESC LIMIT 1);
CREATE FUNCTION public.clock_timestamp() RETURNS timestamptz LANGUAGE sql VOLATILE PARALLEL SAFE
    RETURN pg_catalog.clock_timestamp()
        + (SELECT shift FROM test.clock ORDER BY since DESC LIMIT 1);
DO $$
BEGIN
    EXECUTE format('ALTER DATABASE %I SET search_path = public, pg_catalog', current_database());
END $$;
