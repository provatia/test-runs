-- Tenancy: tenants, API credentials, and the roles the kernel acts through.
--
-- The kernel never queries as the owner of these tables. Every transaction
-- first takes one of two roles with SET LOCAL ROLE:
--
-- provatia_tenant    reads and writes tenant data, and only the rows of the
--                    tenant named by the transaction setting provatia.tenant;
--                    without that setting it sees no row.
-- provatia_directory reads which tenants there are, with the name and the
--                    state of each, and cannot read their data.
--
-- A third role, provatia_queue, owns the functions through which
-- provatia_directory claims rows of the queues of background work, and is
-- the only role besides provatia_tenant that a policy lets read a queue. A
-- fourth, provatia_metrics, owns the functions through which
-- provatia_directory reads the counts of the operational metrics and whom an
-- outage met, and a fifth, provatia_expiry, those through which it deletes
-- the idempotency keys, candidate session tokens, and events that have
-- expired. No transaction takes any of these three; their functions run as
-- them.

-- Roles belong to the whole PostgreSQL cluster, so the databases of two
-- installations on it, migrated at the same time, may each try to create
-- them: whichever is first creates them, and the other finds them made.
DO $$
BEGIN
    BEGIN
        CREATE ROLE provatia_tenant NOLOGIN NOBYPASSRLS;
    EXCEPTION WHEN duplicate_object OR unique_violation THEN
        NULL;
    END;
    BEGIN
        CREATE ROLE provatia_directory NOLOGIN NOBYPASSRLS;
    EXCEPTION WHEN duplicate_object OR unique_violation THEN
        NULL;
    END;
    BEGIN
        CREATE ROLE provatia_queue NOLOGIN NOBYPASSRLS;
    EXCEPTION WHEN duplicate_object OR unique_violation THEN
        NULL;
    END;
    BEGIN
        CREATE ROLE provatia_metrics NOLOGIN NOBYPASSRLS;
    EXCEPTION WHEN duplicate_object OR unique_violation THEN
        NULL;
    END;
    BEGIN
        CREATE ROLE provatia_expiry NOLOGIN NOBYPASSRLS;
    EXCEPTION WHEN duplicate_object OR unique_violation THEN
        NULL;
    END;
    BEGIN
        EXECUTE format('GRANT provatia_tenant, provatia_directory, provatia_queue, provatia_metrics, '
                       'provatia_expiry TO %I', current_user);
    EXCEPTION WHEN unique_violation THEN
        NULL;
    END;
END
$$;

-- Every role may use the schema by default, but not in a hardened database.
GRANT USAGE ON SCHEMA public
    TO provatia_tenant, provatia_directory, provatia_queue, provatia_metrics, provatia_expiry;

-- The tenant named by the current transaction, or NULL when none is. A
-- policy calls it in a subquery: planning computes the value of a bare call
-- and looks it up in the statistics, where a tenant that is new is missing
-- and is expected to have no rows, so that an index that finds every row of
-- the tenant passes for as cheap as any other.
CREATE FUNCTION provatia_current_tenant() RETURNS uuid
    LANGUAGE sql STABLE
    AS $$ SELECT nullif(current_setting('provatia.tenant', true), '')::uuid $$;

-- A tenant. Its requests are accepted while its state is active. The asset
-- key signs the grants of the tenant's asset URLs, and the event key encrypts
-- the positions of its event log, which is deleted up to the event numbered
-- events_deleted_to.
CREATE TABLE tenants (
    tenant_id         uuid        PRIMARY KEY,
    name              text        NOT NULL CHECK (char_length(name) BETWEEN 1 AND 255),
    state             text        NOT NULL DEFAULT 'active' CHECK (state IN ('active', 'suspended', 'deleting')),
    created_at        timestamptz NOT NULL DEFAULT now(),
    asset_key         bytea       NOT NULL CHECK (length(asset_key) = 32),
    event_key         bytea       NOT NULL CHECK (length(event_key) = 32),
    events_deleted_to bigint      NOT NULL DEFAULT 0
);

-- Each tenant that was deleted, by its identifier alone, so that the
-- collection of the object store tells an object written for it by a request
-- that outlasted the deletion from one of a tenant it does not know.
CREATE TABLE deleted_tenants (
    tenant_id uuid PRIMARY KEY
);

-- An API credential of a tenant. The secret is kept only as its SHA-256
-- digest. The credential authenticates until it is revoked or, when it has
-- an expiry time, until that time.
CREATE TABLE api_credentials (
    tenant_id     uuid        NOT NULL REFERENCES tenants (tenant_id),
    credential_id uuid        NOT NULL,
    secret_digest bytea       NOT NULL UNIQUE,
    scopes        text[]      NOT NULL,
    created_at    timestamptz NOT NULL DEFAULT now(),
    expires_at    timestamptz,
    revoked_at    timestamptz,
    PRIMARY KEY (tenant_id, credential_id)
);

ALTER TABLE tenants ENABLE ROW LEVEL SECURITY;
ALTER TABLE tenants FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON tenants
    USING (tenant_id = (SELECT provatia_current_tenant()))
    WITH CHECK (tenant_id = (SELECT provatia_current_tenant()));

CREATE POLICY directory ON tenants FOR SELECT TO provatia_directory USING (true);

ALTER TABLE deleted_tenants ENABLE ROW LEVEL SECURITY;
ALTER TABLE deleted_tenants FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON deleted_tenants
    USING (tenant_id = (SELECT provatia_current_tenant()))
    WITH CHECK (tenant_id = (SELECT provatia_current_tenant()));
CREATE POLICY directory ON deleted_tenants FOR SELECT TO provatia_directory USING (true);

ALTER TABLE api_credentials ENABLE ROW LEVEL SECURITY;
ALTER TABLE api_credentials FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON api_credentials
    USING (tenant_id = (SELECT provatia_current_tenant()))
    WITH CHECK (tenant_id = (SELECT provatia_current_tenant()));

GRANT SELECT, INSERT ON tenants, api_credentials TO provatia_tenant;
-- A tenant is deleted at the operator's command.
GRANT DELETE ON tenants, api_credentials TO provatia_tenant;
GRANT INSERT ON deleted_tenants TO provatia_tenant;
GRANT SELECT (tenant_id, name, state, created_at) ON tenants TO provatia_directory;
GRANT SELECT ON deleted_tenants TO provatia_directory;
GRANT UPDATE (state) ON tenants TO provatia_tenant;
GRANT UPDATE (revoked_at) ON api_credentials TO provatia_tenant;
GRANT EXECUTE ON FUNCTION provatia_current_tenant() TO provatia_tenant;
