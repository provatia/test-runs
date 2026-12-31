-- Cross-tenant reads: the functions through which provatia_directory, which
-- reads no tenant data, claims the rows of the queues of background work,
-- counts what the gauges of the operational metrics report, finds whom an
-- outage met, and deletes what has expired, across every tenant of the
-- database.
-- Each runs as a role that a policy of its own lets read every tenant's rows
-- of the tables it reads, and of no other, and returns identifiers, counts,
-- and times alone, and with a call the reference of its CAT engine.
--
-- Each claim selects its rows in a WITH query that is MATERIALIZED, which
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
GRANT SELECT, UPDATE (claimed_until) ON attempt_deadlines, delivery_ends, bulk_jobs, cat_engine_calls
    TO provatia_queue;

-- Each claim, which the kernel calls by the name of its queue's table, takes
-- for `lease` the rows a worker may process beside those whose keys are
-- `running`, and returns the tenant of each, its identifier, the end of the
-- claim, and its key. It takes those that have been due and unclaimed longest
-- at `claimed_at`, the kernel's time.

-- Claims the deadline of one attempt that did not fail, and of one that did.
CREATE FUNCTION provatia_claim_attempt_deadlines(claimed_at timestamptz, lease interval, running text[])
    RETURNS TABLE (tenant_id uuid, attempt_id uuid, claimed_until timestamptz, key text)
    LANGUAGE sql SECURITY DEFINER SET search_path = public, pg_temp
    AS $$
        WITH due AS MATERIALIZED (
            SELECT longest.tenant_id, longest.attempt_id, failed
            FROM unnest(ARRAY[false, true]) AS failed
            CROSS JOIN LATERAL (
                SELECT queued.tenant_id, queued.attempt_id FROM public.attempt_deadlines AS queued
                WHERE (queued.processing_failures > 0) = failed
                  AND greatest(queued.due_at, queued.claimed_until) <= claimed_at
                ORDER BY greatest(queued.due_at, queued.claimed_until) LIMIT 1
                FOR UPDATE SKIP LOCKED
            ) AS longest
            WHERE failed::text <> ALL (running)
        )
        UPDATE public.attempt_deadlines AS claimed SET claimed_until = claimed_at + lease
        FROM due
        WHERE claimed.tenant_id = due.tenant_id AND claimed.attempt_id = due.attempt_id
        RETURNING claimed.tenant_id, claimed.attempt_id, claimed.claimed_until, due.failed::text
    $$;

-- Claims the end of one delivery that did not fail, and of one that did.
CREATE FUNCTION provatia_claim_delivery_ends(claimed_at timestamptz, lease interval, running text[])
    RETURNS TABLE (tenant_id uuid, delivery_id uuid, claimed_until timestamptz, key text)
    LANGUAGE sql SECURITY DEFINER SET search_path = public, pg_temp
    AS $$
        WITH due AS MATERIALIZED (
            SELECT longest.tenant_id, longest.delivery_id, failed
            FROM unnest(ARRAY[false, true]) AS failed
            CROSS JOIN LATERAL (
                SELECT queued.tenant_id, queued.delivery_id FROM public.delivery_ends AS queued
                WHERE (queued.processing_failures > 0) = failed
                  AND greatest(queued.due_at, queued.claimed_until) <= claimed_at
                ORDER BY greatest(queued.due_at, queued.claimed_until) LIMIT 1
                FOR UPDATE SKIP LOCKED
            ) AS longest
            WHERE failed::text <> ALL (running)
        )
        UPDATE public.delivery_ends AS claimed SET claimed_until = claimed_at + lease
        FROM due
        WHERE claimed.tenant_id = due.tenant_id AND claimed.delivery_id = due.delivery_id
        RETURNING claimed.tenant_id, claimed.delivery_id, claimed.claimed_until, due.failed::text
    $$;

-- Claims one bulk job that did not fail, and one that did.
CREATE FUNCTION provatia_claim_bulk_jobs(claimed_at timestamptz, lease interval, running text[])
    RETURNS TABLE (tenant_id uuid, job_id uuid, claimed_until timestamptz, key text)
    LANGUAGE sql SECURITY DEFINER SET search_path = public, pg_temp
    AS $$
        WITH due AS MATERIALIZED (
            SELECT longest.tenant_id, longest.job_id, failed
            FROM unnest(ARRAY[false, true]) AS failed
            CROSS JOIN LATERAL (
                SELECT queued.tenant_id, queued.job_id FROM public.bulk_jobs AS queued
                WHERE (queued.processing_failures > 0) = failed
                  AND greatest(queued.queued_at, queued.claimed_until) <= claimed_at
                ORDER BY greatest(queued.queued_at, queued.claimed_until) LIMIT 1
                FOR UPDATE SKIP LOCKED
            ) AS longest
            WHERE failed::text <> ALL (running)
        )
        UPDATE public.bulk_jobs AS claimed SET claimed_until = claimed_at + lease
        FROM due
        WHERE claimed.tenant_id = due.tenant_id AND claimed.job_id = due.job_id
        RETURNING claimed.tenant_id, claimed.job_id, claimed.claimed_until, due.failed::text
    $$;

-- Claims calls to CAT engines, whose key is their engine, those that no
-- candidate waits for, and those whose processing failed, after the others. A
-- worker sends 64 at once, 8 of them to one engine, both chosen values: a call
-- holds a connection to its engine, and one to the database only while it is
-- loaded and recorded, and an engine that never answers holds its 8 for their
-- 40 seconds, while the other 56 go to other engines. Each engine is found
-- after the one before it in the index of calls by engine, so that a claim
-- reads at most 16 calls of each, however many wait ("Loose indexscan" in the
-- wiki of PostgreSQL).
CREATE FUNCTION provatia_claim_cat_engine_calls(claimed_at timestamptz, lease interval, running text[])
    RETURNS TABLE (tenant_id uuid, call_id uuid, claimed_until timestamptz, key text)
    LANGUAGE sql SECURITY DEFINER SET search_path = public, pg_temp
    AS $$
        WITH RECURSIVE engines (engine) AS (
            SELECT min(call.engine) FROM public.cat_engine_calls AS call
            UNION ALL
            SELECT (SELECT min(call.engine) FROM public.cat_engine_calls AS call
                    WHERE call.engine > engines.engine)
            FROM engines WHERE engines.engine IS NOT NULL
        ), due AS MATERIALIZED (
            SELECT longest.tenant_id, longest.call_id
            FROM engines
            CROSS JOIN LATERAL (
                SELECT queued.tenant_id, queued.call_id, later, queued.claimable_at
                FROM unnest(ARRAY[false, true]) AS later
                CROSS JOIN LATERAL (
                    SELECT call.tenant_id, call.call_id,
                           greatest(call.due_at, call.claimed_until) AS claimable_at
                    FROM public.cat_engine_calls AS call
                    WHERE call.engine = engines.engine
                      AND (NOT call.awaited OR call.processing_failures > 0) = later
                      AND greatest(call.due_at, call.claimed_until) <= claimed_at
                    ORDER BY greatest(call.due_at, call.claimed_until) LIMIT 8
                    FOR UPDATE SKIP LOCKED
                ) AS queued
                ORDER BY later, queued.claimable_at
                LIMIT 8 - cardinality(array_positions(running, engines.engine))
            ) AS longest
            ORDER BY longest.later, longest.claimable_at LIMIT 64 - cardinality(running)
        )
        UPDATE public.cat_engine_calls AS claimed SET claimed_until = claimed_at + lease
        FROM due
        WHERE claimed.tenant_id = due.tenant_id AND claimed.call_id = due.call_id
        RETURNING claimed.tenant_id, claimed.call_id, claimed.claimed_until, claimed.engine
    $$;

GRANT CREATE ON SCHEMA public TO provatia_queue;
ALTER FUNCTION provatia_claim_attempt_deadlines OWNER TO provatia_queue;
ALTER FUNCTION provatia_claim_delivery_ends OWNER TO provatia_queue;
ALTER FUNCTION provatia_claim_bulk_jobs OWNER TO provatia_queue;
ALTER FUNCTION provatia_claim_cat_engine_calls OWNER TO provatia_queue;
REVOKE CREATE ON SCHEMA public FROM provatia_queue;

-- provatia_metrics reads every tenant's rows of what it counts.
CREATE POLICY metrics ON attempts FOR SELECT TO provatia_metrics USING (true);
CREATE POLICY metrics ON attempt_deadlines FOR SELECT TO provatia_metrics USING (true);
CREATE POLICY metrics ON events FOR SELECT TO provatia_metrics USING (true);
CREATE POLICY metrics ON event_reads FOR SELECT TO provatia_metrics USING (true);
CREATE POLICY metrics ON tenants FOR SELECT TO provatia_metrics USING (true);
CREATE POLICY metrics ON api_credentials FOR SELECT TO provatia_metrics USING (true);
CREATE POLICY metrics ON cat_engine_calls FOR SELECT TO provatia_metrics USING (true);
CREATE POLICY metrics ON deliveries FOR SELECT TO provatia_metrics USING (true);
GRANT SELECT ON attempts, attempt_deadlines, events, event_reads, cat_engine_calls, deliveries
    TO provatia_metrics;
GRANT SELECT (tenant_id, state) ON tenants TO provatia_metrics;
GRANT SELECT (tenant_id, credential_id, expires_at, revoked_at) ON api_credentials TO provatia_metrics;

-- The attempts in progress that no request has removed.
CREATE FUNCTION provatia_attempts_in_progress() RETURNS bigint
    LANGUAGE sql STABLE SECURITY DEFINER SET search_path = public, pg_temp
    AS $$
        SELECT count(*) FROM public.attempts
        WHERE state = 'in_progress' AND removal_job IS NULL
    $$;

-- The attempts whose deadline passed by `checked_at`, the kernel's time, and
-- is not yet applied.
CREATE FUNCTION provatia_attempts_overdue(checked_at timestamptz) RETURNS bigint
    LANGUAGE sql STABLE SECURITY DEFINER SET search_path = public, pg_temp
    AS $$
        SELECT count(*) FROM public.attempt_deadlines WHERE due_at <= checked_at
    $$;

-- For each active tenant whose event log is read, the seconds from the first
-- event that one of its API credentials has not read to `checked_at`, the
-- kernel's time, of those neither revoked nor expired by then; 0 when each
-- has read all. It reads one event of each tenant, however many wait.
CREATE FUNCTION provatia_event_lags(checked_at timestamptz) RETURNS TABLE (tenant_id uuid, seconds double precision)
    LANGUAGE sql STABLE SECURITY DEFINER SET search_path = public, pg_temp
    AS $$
        SELECT oldest.tenant_id, greatest(extract(epoch FROM checked_at - unread.occurred_at), 0)
        FROM (
            SELECT read.tenant_id, min(read.sequence) AS sequence
            FROM public.event_reads AS read
            JOIN public.tenants AS tenant USING (tenant_id)
            JOIN public.api_credentials AS credential USING (tenant_id, credential_id)
            WHERE tenant.state = 'active'
              AND credential.revoked_at IS NULL
              AND (credential.expires_at IS NULL OR credential.expires_at > checked_at)
            GROUP BY read.tenant_id
        ) AS oldest
        LEFT JOIN LATERAL (
            SELECT recorded.occurred_at FROM public.events AS recorded
            WHERE recorded.tenant_id = oldest.tenant_id AND recorded.sequence > oldest.sequence
            ORDER BY recorded.sequence LIMIT 1
        ) AS unread ON true
    $$;

-- The failures in a row of the calls to CAT engines queued and not yet
-- answered, summed.
CREATE FUNCTION provatia_cat_engine_failures() RETURNS bigint
    LANGUAGE sql STABLE SECURITY DEFINER SET search_path = public, pg_temp
    AS $$
        SELECT coalesce(sum(failures), 0) FROM public.cat_engine_calls
    $$;

-- Each tenant that is not being deleted, with its deliveries that have an open
-- attempt and end at `ends_from` or later, and before `ends_before`.
CREATE FUNCTION provatia_deliveries_ending(ends_from timestamptz, ends_before timestamptz)
    RETURNS TABLE (tenant_id uuid, deliveries uuid[])
    LANGUAGE sql STABLE SECURITY DEFINER SET search_path = public, pg_temp
    AS $$
        SELECT tenant.tenant_id, array_remove(array_agg(delivery.delivery_id), NULL)
        FROM public.tenants AS tenant LEFT JOIN public.deliveries AS delivery
            ON delivery.tenant_id = tenant.tenant_id AND delivery.removal_job IS NULL
            AND delivery.ends_at >= ends_from AND delivery.ends_at < ends_before
            AND EXISTS (
                SELECT FROM public.attempts AS attempt
                WHERE attempt.tenant_id = delivery.tenant_id AND attempt.delivery_id = delivery.delivery_id
                    AND attempt.state <> 'completed' AND attempt.removal_job IS NULL)
        WHERE tenant.state <> 'deleting'
        GROUP BY tenant.tenant_id
    $$;

GRANT CREATE ON SCHEMA public TO provatia_metrics;
ALTER FUNCTION provatia_attempts_in_progress OWNER TO provatia_metrics;
ALTER FUNCTION provatia_attempts_overdue OWNER TO provatia_metrics;
ALTER FUNCTION provatia_event_lags OWNER TO provatia_metrics;
ALTER FUNCTION provatia_cat_engine_failures OWNER TO provatia_metrics;
ALTER FUNCTION provatia_deliveries_ending OWNER TO provatia_metrics;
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
ALTER FUNCTION provatia_delete_expired_idempotency_keys OWNER TO provatia_expiry;
ALTER FUNCTION provatia_delete_expired_candidate_session_tokens OWNER TO provatia_expiry;
ALTER FUNCTION provatia_delete_expired_events OWNER TO provatia_expiry;
REVOKE CREATE ON SCHEMA public FROM provatia_expiry;

REVOKE ALL ON FUNCTION
    provatia_claim_attempt_deadlines,
    provatia_claim_delivery_ends,
    provatia_claim_bulk_jobs,
    provatia_claim_cat_engine_calls,
    provatia_attempts_in_progress,
    provatia_attempts_overdue,
    provatia_event_lags,
    provatia_cat_engine_failures,
    provatia_deliveries_ending,
    provatia_delete_expired_idempotency_keys,
    provatia_delete_expired_candidate_session_tokens,
    provatia_delete_expired_events
    FROM PUBLIC;
GRANT EXECUTE ON FUNCTION
    provatia_claim_attempt_deadlines,
    provatia_claim_delivery_ends,
    provatia_claim_bulk_jobs,
    provatia_claim_cat_engine_calls,
    provatia_attempts_in_progress,
    provatia_attempts_overdue,
    provatia_event_lags,
    provatia_cat_engine_failures,
    provatia_deliveries_ending,
    provatia_delete_expired_idempotency_keys,
    provatia_delete_expired_candidate_session_tokens,
    provatia_delete_expired_events
    TO provatia_directory;
