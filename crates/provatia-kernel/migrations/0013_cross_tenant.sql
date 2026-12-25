-- Cross-tenant reads: the functions through which provatia_directory, which
-- reads no tenant data, claims the rows of the queues of background work,
-- counts what the gauges of the operational metrics report, and deletes what
-- has expired, across every tenant of the database.
-- Each runs as a role that a policy of its own lets read every tenant's rows
-- of the tables it reads, and of no other, and returns identifiers and
-- counts alone.
--
-- Each claim selects its row in a WITH query that is MATERIALIZED, which
-- PostgreSQL then calculates once ("Common Table Expression Materialization"
-- in its documentation of WITH queries): a selection with SKIP LOCKED
-- that the update joined with the queue could run again for each row the
-- update scans, passing over the rows the update already changed, and claim
-- every row that is due.
--
-- Each function runs as its owner, with pg_temp searched last as "Writing
-- SECURITY DEFINER Functions Safely" in the documentation of CREATE
-- FUNCTION advises, and only provatia_directory may call it. A new owner
-- must hold CREATE on the function's schema (ALTER FUNCTION), which each
-- role holds only while it takes its functions.

-- provatia_queue reads and claims every tenant's queued rows.
CREATE POLICY claim ON attempt_deadlines TO provatia_queue USING (true) WITH CHECK (true);
CREATE POLICY claim ON delivery_ends TO provatia_queue USING (true) WITH CHECK (true);
CREATE POLICY claim ON bulk_jobs TO provatia_queue USING (true) WITH CHECK (true);
CREATE POLICY claim ON cat_engine_calls TO provatia_queue USING (true) WITH CHECK (true);
GRANT SELECT, UPDATE ON attempt_deadlines, delivery_ends, bulk_jobs, cat_engine_calls TO provatia_queue;

-- Claims for `lease` the earliest deadline that has passed by `claimed_at`,
-- the kernel's time, and that no claim holds, and returns its tenant, its
-- attempt, and the end of the claim.
CREATE FUNCTION provatia_claim_deadline(claimed_at timestamptz, lease interval)
    RETURNS TABLE (tenant_id uuid, attempt_id uuid, claimed_until timestamptz)
    LANGUAGE sql SECURITY DEFINER SET search_path = public, pg_temp
    AS $$
        WITH due AS MATERIALIZED (
            SELECT due.tenant_id, due.attempt_id FROM public.attempt_deadlines AS due
            WHERE due.due_at <= claimed_at
              AND (due.claimed_until IS NULL OR due.claimed_until <= claimed_at)
            ORDER BY due.due_at LIMIT 1
            FOR UPDATE SKIP LOCKED
        )
        UPDATE public.attempt_deadlines AS claimed SET claimed_until = claimed_at + lease
        FROM due
        WHERE claimed.tenant_id = due.tenant_id AND claimed.attempt_id = due.attempt_id
        RETURNING claimed.tenant_id, claimed.attempt_id, claimed.claimed_until
    $$;

-- Claims for `lease` the earliest end of a delivery that has passed by
-- `claimed_at`, the kernel's time, and that no claim holds, and returns its
-- tenant, its delivery, and the end of the claim.
CREATE FUNCTION provatia_claim_delivery_end(claimed_at timestamptz, lease interval)
    RETURNS TABLE (tenant_id uuid, delivery_id uuid, claimed_until timestamptz)
    LANGUAGE sql SECURITY DEFINER SET search_path = public, pg_temp
    AS $$
        WITH due AS MATERIALIZED (
            SELECT due.tenant_id, due.delivery_id FROM public.delivery_ends AS due
            WHERE due.due_at <= claimed_at
              AND (due.claimed_until IS NULL OR due.claimed_until <= claimed_at)
            ORDER BY due.due_at LIMIT 1
            FOR UPDATE SKIP LOCKED
        )
        UPDATE public.delivery_ends AS claimed SET claimed_until = claimed_at + lease
        FROM due
        WHERE claimed.tenant_id = due.tenant_id AND claimed.delivery_id = due.delivery_id
        RETURNING claimed.tenant_id, claimed.delivery_id, claimed.claimed_until
    $$;

-- Claims for `lease` the job queued longest that no claim holds at
-- `claimed_at`, the kernel's time, and returns its tenant, the job, and the
-- end of the claim.
CREATE FUNCTION provatia_claim_job(claimed_at timestamptz, lease interval)
    RETURNS TABLE (tenant_id uuid, job_id uuid, claimed_until timestamptz)
    LANGUAGE sql SECURITY DEFINER SET search_path = public, pg_temp
    AS $$
        WITH queued AS MATERIALIZED (
            SELECT queued.tenant_id, queued.job_id FROM public.bulk_jobs AS queued
            WHERE queued.claimed_until IS NULL OR queued.claimed_until <= claimed_at
            ORDER BY queued.queued_at LIMIT 1
            FOR UPDATE SKIP LOCKED
        )
        UPDATE public.bulk_jobs AS claimed SET claimed_until = claimed_at + lease
        FROM queued
        WHERE claimed.tenant_id = queued.tenant_id AND claimed.job_id = queued.job_id
        RETURNING claimed.tenant_id, claimed.job_id, claimed.claimed_until
    $$;

-- Claims for `lease` the call due earliest by `claimed_at`, the kernel's
-- time, that no claim holds and whose engine is none of `busy`, the
-- engines whose calls the claiming worker sends as many of at once as it
-- may, and returns its tenant, the call, the end of the claim, and the
-- engine. It reads the first due call of each engine that is not busy, each
-- engine found after the one before it in the index of calls by engine, so
-- that it passes over no call of a busy one ("Loose indexscan" in the wiki of
-- PostgreSQL).
CREATE FUNCTION provatia_claim_cat_engine_call(claimed_at timestamptz, lease interval, busy text[])
    RETURNS TABLE (tenant_id uuid, call_id uuid, claimed_until timestamptz, engine text)
    LANGUAGE sql SECURITY DEFINER SET search_path = public, pg_temp
    AS $$
        WITH RECURSIVE engines (engine) AS (
            SELECT min(call.engine) FROM public.cat_engine_calls AS call
            UNION ALL
            SELECT (SELECT min(call.engine) FROM public.cat_engine_calls AS call
                    WHERE call.engine > engines.engine)
            FROM engines WHERE engines.engine IS NOT NULL
        ), due AS MATERIALIZED (
            SELECT earliest.tenant_id, earliest.call_id
            FROM engines
            CROSS JOIN LATERAL (
                SELECT call.tenant_id, call.call_id, call.due_at
                FROM public.cat_engine_calls AS call
                WHERE call.engine = engines.engine AND call.due_at <= claimed_at
                  AND (call.claimed_until IS NULL OR call.claimed_until <= claimed_at)
                ORDER BY call.due_at LIMIT 1
                FOR UPDATE SKIP LOCKED
            ) AS earliest
            WHERE engines.engine <> ALL (busy)
            ORDER BY earliest.due_at LIMIT 1
        )
        UPDATE public.cat_engine_calls AS claimed SET claimed_until = claimed_at + lease
        FROM due
        WHERE claimed.tenant_id = due.tenant_id AND claimed.call_id = due.call_id
        RETURNING claimed.tenant_id, claimed.call_id, claimed.claimed_until, claimed.engine
    $$;

GRANT CREATE ON SCHEMA public TO provatia_queue;
ALTER FUNCTION provatia_claim_deadline(timestamptz, interval) OWNER TO provatia_queue;
ALTER FUNCTION provatia_claim_delivery_end(timestamptz, interval) OWNER TO provatia_queue;
ALTER FUNCTION provatia_claim_job(timestamptz, interval) OWNER TO provatia_queue;
ALTER FUNCTION provatia_claim_cat_engine_call(timestamptz, interval, text[]) OWNER TO provatia_queue;
REVOKE CREATE ON SCHEMA public FROM provatia_queue;

-- provatia_metrics reads every tenant's rows of what it counts.
CREATE POLICY metrics ON attempts FOR SELECT TO provatia_metrics USING (true);
CREATE POLICY metrics ON attempt_deadlines FOR SELECT TO provatia_metrics USING (true);
CREATE POLICY metrics ON events FOR SELECT TO provatia_metrics USING (true);
CREATE POLICY metrics ON event_reads FOR SELECT TO provatia_metrics USING (true);
CREATE POLICY metrics ON api_credentials FOR SELECT TO provatia_metrics USING (true);
CREATE POLICY metrics ON cat_engine_calls FOR SELECT TO provatia_metrics USING (true);
GRANT SELECT ON attempts, attempt_deadlines, events, event_reads, cat_engine_calls TO provatia_metrics;
GRANT SELECT (tenant_id, credential_id, expires_at, revoked_at) ON api_credentials TO provatia_metrics;

-- The attempts in progress that no request has removed.
CREATE FUNCTION provatia_attempts_in_progress() RETURNS bigint
    LANGUAGE sql STABLE SECURITY DEFINER SET search_path = public, pg_temp
    AS $$
        SELECT count(*) FROM public.attempts
        WHERE state = 'in_progress' AND removal IS NULL
    $$;

-- The attempts with a time limit that elapsed by `checked_at`, the kernel's
-- time, and that no worker has applied since.
CREATE FUNCTION provatia_attempts_overdue(checked_at timestamptz) RETURNS bigint
    LANGUAGE sql STABLE SECURITY DEFINER SET search_path = public, pg_temp
    AS $$
        SELECT count(*) FROM public.attempt_deadlines WHERE due_at <= checked_at
    $$;

-- For each tenant, the events recorded after the oldest position that an
-- API credential of the tenant read that is neither revoked nor expired by
-- `checked_at`, the kernel's time, counted up to `most`. The count reads one
-- index entry per event it counts, so a client that stopped following costs
-- no more than `most`, and nothing once its credential has ended.
CREATE FUNCTION provatia_event_lags(checked_at timestamptz, most bigint) RETURNS TABLE (tenant_id uuid, lag bigint)
    LANGUAGE sql STABLE SECURITY DEFINER SET search_path = public, pg_temp
    AS $$
        SELECT oldest.tenant_id,
               (SELECT count(*) FROM (
                    SELECT FROM public.events AS recorded
                    WHERE recorded.tenant_id = oldest.tenant_id
                      AND recorded.sequence > oldest.sequence
                    LIMIT most
                ) AS counted)
        FROM (
            SELECT DISTINCT ON (read.tenant_id) read.tenant_id, read.sequence
            FROM public.event_reads AS read
            JOIN public.api_credentials AS credential USING (tenant_id, credential_id)
            WHERE credential.revoked_at IS NULL
              AND (credential.expires_at IS NULL OR credential.expires_at > checked_at)
            ORDER BY read.tenant_id, read.sequence
        ) AS oldest
    $$;

-- The calls to CAT engines queued and not yet answered, and the failures
-- in a row of each, summed.
CREATE FUNCTION provatia_cat_engine_calls() RETURNS TABLE (pending bigint, failed bigint)
    LANGUAGE sql STABLE SECURITY DEFINER SET search_path = public, pg_temp
    AS $$
        SELECT count(*), coalesce(sum(failures), 0) FROM public.cat_engine_calls
    $$;

GRANT CREATE ON SCHEMA public TO provatia_metrics;
ALTER FUNCTION provatia_attempts_in_progress() OWNER TO provatia_metrics;
ALTER FUNCTION provatia_attempts_overdue(timestamptz) OWNER TO provatia_metrics;
ALTER FUNCTION provatia_event_lags(timestamptz, bigint) OWNER TO provatia_metrics;
ALTER FUNCTION provatia_cat_engine_calls() OWNER TO provatia_metrics;
REVOKE CREATE ON SCHEMA public FROM provatia_metrics;

-- provatia_expiry reads and deletes every tenant's expired idempotency keys,
-- candidate session tokens, and events, and records of each tenant up to
-- where its events are deleted. Selecting rows FOR UPDATE, which passes over
-- those a request holds, needs UPDATE of one column besides SELECT (the
-- documentation of SELECT, "Description"); the role updates no key or token.
CREATE POLICY expiry ON idempotency_keys TO provatia_expiry USING (true);
CREATE POLICY expiry ON candidate_session_tokens TO provatia_expiry USING (true);
CREATE POLICY expiry ON events TO provatia_expiry USING (true);
CREATE POLICY expiry ON tenants TO provatia_expiry USING (true);
GRANT SELECT, DELETE ON idempotency_keys, candidate_session_tokens, events TO provatia_expiry;
GRANT SELECT (tenant_id, events_deleted_to), UPDATE (events_deleted_to) ON tenants TO provatia_expiry;
GRANT UPDATE (tenant_id) ON idempotency_keys, candidate_session_tokens TO provatia_expiry;

-- Deletes at most `most` idempotency keys first used before
-- `created_before`, which no request honours, and returns how many. It finds
-- them through the index of their age and deletes them by their place in the
-- table, which their lock keeps: a plan made without the value of `most`
-- would read every key to join with them.
CREATE FUNCTION provatia_delete_expired_idempotency_keys(created_before timestamptz, most integer)
    RETURNS bigint
    LANGUAGE sql SECURITY DEFINER SET search_path = public, pg_temp
    AS $$
        WITH deleted AS (
            DELETE FROM public.idempotency_keys
            WHERE ctid = ANY (ARRAY(
                SELECT ctid FROM public.idempotency_keys
                WHERE created_at < created_before
                ORDER BY created_at LIMIT most
                FOR UPDATE SKIP LOCKED
            ))
            RETURNING 1
        )
        SELECT count(*) FROM deleted
    $$;

-- Deletes at most `most` candidate session tokens that expired by
-- `expired_by`, the kernel's time, and returns how many, as
-- provatia_delete_expired_idempotency_keys does.
CREATE FUNCTION provatia_delete_expired_candidate_session_tokens(expired_by timestamptz, most integer)
    RETURNS bigint
    LANGUAGE sql SECURITY DEFINER SET search_path = public, pg_temp
    AS $$
        WITH deleted AS (
            DELETE FROM public.candidate_session_tokens
            WHERE ctid = ANY (ARRAY(
                SELECT ctid FROM public.candidate_session_tokens
                WHERE expires_at <= expired_by
                ORDER BY expires_at LIMIT most
                FOR UPDATE SKIP LOCKED
            ))
            RETURNING 1
        )
        SELECT count(*) FROM deleted
    $$;

-- Deletes at most `most` events recorded before `recorded_before`, the
-- earliest first and none after one it keeps, so that each tenant's log
-- stays whole from its first event on, and returns how many. While the first
-- event is to be kept, it reads that one alone. It deletes by place in the
-- table too, which nothing changes for an event.
CREATE FUNCTION provatia_delete_expired_events(recorded_before timestamptz, most integer)
    RETURNS bigint
    LANGUAGE sql SECURITY DEFINER SET search_path = public, pg_temp
    AS $$
        WITH oldest AS MATERIALIZED (
            SELECT ctid AS place, sequence, occurred_at FROM public.events
            WHERE (SELECT occurred_at FROM public.events ORDER BY sequence LIMIT 1) < recorded_before
            ORDER BY sequence LIMIT most
        ), expired AS MATERIALIZED (
            SELECT place, bool_and(occurred_at < recorded_before) OVER (ORDER BY sequence) AS deletable
            FROM oldest
        ), deleted AS (
            DELETE FROM public.events
            WHERE ctid = ANY (ARRAY(SELECT place FROM expired WHERE deletable))
            RETURNING tenant_id, sequence
        ), moved AS (
            UPDATE public.tenants AS tenant SET events_deleted_to = last.sequence
            FROM (SELECT tenant_id, max(sequence) AS sequence FROM deleted GROUP BY tenant_id) AS last
            WHERE tenant.tenant_id = last.tenant_id
        )
        SELECT count(*) FROM deleted
    $$;

GRANT CREATE ON SCHEMA public TO provatia_expiry;
ALTER FUNCTION provatia_delete_expired_idempotency_keys(timestamptz, integer) OWNER TO provatia_expiry;
ALTER FUNCTION provatia_delete_expired_candidate_session_tokens(timestamptz, integer) OWNER TO provatia_expiry;
ALTER FUNCTION provatia_delete_expired_events(timestamptz, integer) OWNER TO provatia_expiry;
REVOKE CREATE ON SCHEMA public FROM provatia_expiry;

REVOKE ALL ON FUNCTION provatia_claim_deadline(timestamptz, interval), provatia_claim_delivery_end(timestamptz, interval),
                       provatia_claim_job(timestamptz, interval),
                       provatia_claim_cat_engine_call(timestamptz, interval, text[]), provatia_attempts_in_progress(),
                       provatia_attempts_overdue(timestamptz), provatia_event_lags(timestamptz, bigint),
                       provatia_cat_engine_calls(), provatia_delete_expired_idempotency_keys(timestamptz, integer),
                       provatia_delete_expired_candidate_session_tokens(timestamptz, integer),
                       provatia_delete_expired_events(timestamptz, integer)
    FROM PUBLIC;
GRANT EXECUTE ON FUNCTION provatia_claim_deadline(timestamptz, interval), provatia_claim_delivery_end(timestamptz, interval),
                          provatia_claim_job(timestamptz, interval),
                          provatia_claim_cat_engine_call(timestamptz, interval, text[]), provatia_attempts_in_progress(),
                          provatia_attempts_overdue(timestamptz), provatia_event_lags(timestamptz, bigint),
                          provatia_cat_engine_calls(), provatia_delete_expired_idempotency_keys(timestamptz, integer),
                          provatia_delete_expired_candidate_session_tokens(timestamptz, integer),
                          provatia_delete_expired_events(timestamptz, integer)
    TO provatia_directory;
