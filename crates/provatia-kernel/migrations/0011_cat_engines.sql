-- CAT engines: the credentials each delivery holds for the CAT engines its
-- test references, and the key they are sealed under, the adaptive sections
-- created on them, the engine sessions of attempts, and the queue of calls
-- to the engines.

-- The identifier of the key the credentials are sealed under, which the first
-- kernel given a key records, so that one given another refuses to start. Only
-- the owner of the tables reads and writes it.
CREATE TABLE sealing_key (
    recorded boolean PRIMARY KEY DEFAULT true CHECK (recorded),
    key_id   bytea   NOT NULL CHECK (length(key_id) = 8)
);

-- The credentials of a delivery for one CAT engine: an OAuth 2.0 client,
-- its secret, and the token endpoint that grants it access tokens, sealed
-- with AES-256-GCM under the key `PROVATIA_CAT_CREDENTIAL_KEY` gives, bound
-- to the tenant, the delivery, and the engine, and sealed again when
-- another takes the key's place.
CREATE TABLE delivery_cat_engines (
    tenant_id   uuid  NOT NULL,
    delivery_id uuid  NOT NULL,
    -- The engine reference: the `href` of the `qti-adaptive-engine-ref`
    -- that names the engine.
    engine      text  NOT NULL,
    -- The 8-byte identifier of the key, a 12-byte nonce, and the
    -- ciphertext with its tag.
    credentials bytea NOT NULL,
    PRIMARY KEY (tenant_id, delivery_id, engine),
    FOREIGN KEY (tenant_id, delivery_id) REFERENCES deliveries (tenant_id, delivery_id)
);

-- An adaptive section of a delivery, as its CAT engine created it.
CREATE TABLE adaptive_sections (
    tenant_id      uuid    NOT NULL,
    delivery_id    uuid    NOT NULL,
    -- The QTI identifier of the section.
    section        text    NOT NULL,
    engine         text    NOT NULL,
    -- The identifier the engine gave the section.
    engine_section text    NOT NULL,
    -- Whether End Section was queued for it, which is done once: when the
    -- delivery is closed, has no open attempt left, and owes no engine a last
    -- report, or is deleted.
    ended          boolean NOT NULL DEFAULT false,
    PRIMARY KEY (tenant_id, delivery_id, section),
    FOREIGN KEY (tenant_id, delivery_id, engine)
        REFERENCES delivery_cat_engines (tenant_id, delivery_id, engine)
);

-- The session an engine created for an attempt in one of its adaptive
-- sections, with the session state the engine last returned.
CREATE TABLE attempt_engine_sessions (
    tenant_id      uuid NOT NULL,
    attempt_id     uuid NOT NULL,
    -- The QTI identifier of the adaptive section.
    section        text NOT NULL,
    -- The identifier the engine gave the session.
    engine_session text NOT NULL,
    -- The session state the next Submit Results carries, or NULL when the
    -- engine returned none.
    session_state  text,
    PRIMARY KEY (tenant_id, attempt_id, section),
    FOREIGN KEY (tenant_id, attempt_id) REFERENCES attempts (tenant_id, attempt_id)
);

-- The queue of calls to CAT engines: the call each attempt awaits a stage
-- from, Create Session or Submit Results; the last report, Submit Results
-- too, of a section that an attempt left in the middle of a stage; and the
-- calls that end what no longer receives results, End Session and End
-- Section, each holding what it needs of its engine, so that it outlives the
-- attempt or the delivery it ends. A worker of any instance claims a call
-- once it is due, for the time of its lease, sends it, and records the
-- answer in a transaction of the call's tenant. A call is sent at least once:
-- a worker that stops between sending it and recording its answer leaves it to
-- be sent again, with what it sent the first time; one that fails is sent
-- again after a wait.
CREATE TABLE cat_engine_calls (
    tenant_id       uuid        NOT NULL,
    call_id         uuid        NOT NULL,
    operation       text        NOT NULL
                    CHECK (operation IN ('create_session', 'submit_results', 'end_session',
                                         'end_section')),
    -- The delivery whose credentials the call carries.
    delivery_id     uuid        NOT NULL,
    -- The engine reference, the engine's credentials, sealed as
    -- `delivery_cat_engines` seals them for the delivery, and the identifier
    -- the engine gave the section.
    engine          text        NOT NULL,
    credentials     bytea       NOT NULL,
    engine_section  text        NOT NULL,
    -- The attempt that Create Session or Submit Results is of, and the QTI
    -- identifier of its adaptive section.
    attempt_id      uuid,
    section         text,
    -- Whether the attempt awaits a stage from the call.
    awaited         boolean     NOT NULL DEFAULT false,
    -- The engine session Submit Results and End Session name.
    engine_session  text,
    -- What Submit Results sends, fixed when the call is queued: the session
    -- state the engine last returned, and the item results, an array of the
    -- binding's `ItemResult`, which a rescoring replaces in a last report.
    session_state   text,
    item_results    jsonb,
    -- When the call is next to be sent, by the kernel's clock.
    due_at          timestamptz NOT NULL,
    -- Until when the worker that claimed the call holds it; another worker
    -- claims it after, as when the first stopped.
    claimed_until   timestamptz,
    -- How many times in a row it has failed, and when it first failed,
    -- which `due_at` follows 1 second after the first failure and then
    -- twice the previous wait, up to 30 seconds, or 15 minutes for a last
    -- report.
    failures        integer     NOT NULL DEFAULT 0 CHECK (failures >= 0),
    first_failed_at timestamptz,
    -- When its engine first refused it, with 400 or 404, of the refusals in a
    -- row that its last failures are; NULL where the last was another.
    first_refused_at timestamptz,
    -- How many times in a row its processing has failed short of an answer
    -- to record: the kernel holds the row back, through `claimed_until`,
    -- for longer each time.
    processing_failures integer NOT NULL DEFAULT 0 CHECK (processing_failures >= 0),
    PRIMARY KEY (tenant_id, call_id),
    CHECK ((operation IN ('create_session', 'submit_results'))
           = (attempt_id IS NOT NULL AND section IS NOT NULL)),
    CHECK (operation = 'submit_results' OR awaited = (operation = 'create_session')),
    CHECK ((operation IN ('submit_results', 'end_session')) = (engine_session IS NOT NULL)),
    CHECK ((operation = 'submit_results') = (item_results IS NOT NULL))
);

-- An attempt has at most one call in each adaptive section.
CREATE UNIQUE INDEX cat_engine_calls_attempt ON cat_engine_calls (tenant_id, attempt_id, section)
    WHERE attempt_id IS NOT NULL;
-- A claim finds the engines with calls, and of each the call it may claim
-- longest, of those that a candidate waits for or of the others.
CREATE INDEX cat_engine_calls_claims
    ON cat_engine_calls (engine, (NOT awaited OR processing_failures > 0),
                         greatest(due_at, claimed_until));
-- Credentials given anew find the calls of their delivery, and so does its
-- end, which waits for its last reports.
CREATE INDEX cat_engine_calls_delivery ON cat_engine_calls (tenant_id, delivery_id);

ALTER TABLE delivery_cat_engines ENABLE ROW LEVEL SECURITY;
ALTER TABLE delivery_cat_engines FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON delivery_cat_engines
    USING (tenant_id = (SELECT provatia_current_tenant()))
    WITH CHECK (tenant_id = (SELECT provatia_current_tenant()));

ALTER TABLE adaptive_sections ENABLE ROW LEVEL SECURITY;
ALTER TABLE adaptive_sections FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON adaptive_sections
    USING (tenant_id = (SELECT provatia_current_tenant()))
    WITH CHECK (tenant_id = (SELECT provatia_current_tenant()));

ALTER TABLE attempt_engine_sessions ENABLE ROW LEVEL SECURITY;
ALTER TABLE attempt_engine_sessions FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON attempt_engine_sessions
    USING (tenant_id = (SELECT provatia_current_tenant()))
    WITH CHECK (tenant_id = (SELECT provatia_current_tenant()));

ALTER TABLE cat_engine_calls ENABLE ROW LEVEL SECURITY;
ALTER TABLE cat_engine_calls FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON cat_engine_calls
    USING (tenant_id = (SELECT provatia_current_tenant()))
    WITH CHECK (tenant_id = (SELECT provatia_current_tenant()));

-- The credentials and sections are written when the delivery is created, and
-- deleted with it. The credentials are written again when a client gives them
-- anew or another key takes the place of theirs, and a section is marked once
-- End Section is queued for it. An engine session is written with each stage.
GRANT SELECT, INSERT, DELETE ON delivery_cat_engines, adaptive_sections TO provatia_tenant;
GRANT UPDATE (ended) ON adaptive_sections TO provatia_tenant;
GRANT UPDATE (credentials) ON delivery_cat_engines TO provatia_tenant;
GRANT SELECT, INSERT, UPDATE, DELETE ON attempt_engine_sessions, cat_engine_calls TO provatia_tenant;
