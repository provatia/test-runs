-- Organisations: the organisation directory, each organisation's own row,
-- and the roles the assessment platform acts through.
--
-- The assessment platform never queries as the owner of these tables.
-- Every transaction first takes one of two roles with SET LOCAL ROLE:
--
-- provatia_platform_organization  reads and writes an organisation's data,
--                                 and only the rows of the organisation
--                                 the transaction setting
--                                 provatia_platform.organization names;
--                                 without that setting it sees no row.
-- provatia_platform_directory     reads and writes what a request that
--                                 names no organisation looks up, the
--                                 organisation directory first, and cannot
--                                 read an organisation's data.
--
-- A third role, provatia_platform_metrics, owns the function through which
-- provatia_platform_directory reads the count of an operational metric over
-- every organisation. No transaction takes it; its function runs as it.

-- Roles belong to the whole PostgreSQL cluster, so the databases on one
-- cluster, migrated at the same time, may each try to create them:
-- whichever is first creates them, and the others find them made. A grant,
-- even of a membership held, waits until every transaction that granted
-- the role has ended, so a user who may act as the three is granted none.
-- One who has just created them, and is no superuser, holds them with the
-- right to grant them alone (PostgreSQL documentation, "Role Attributes").
DO $$
BEGIN
    BEGIN
        CREATE ROLE provatia_platform_organization NOLOGIN NOBYPASSRLS;
    EXCEPTION WHEN duplicate_object OR unique_violation THEN
        NULL;
    END;
    BEGIN
        CREATE ROLE provatia_platform_directory NOLOGIN NOBYPASSRLS;
    EXCEPTION WHEN duplicate_object OR unique_violation THEN
        NULL;
    END;
    BEGIN
        CREATE ROLE provatia_platform_metrics NOLOGIN NOBYPASSRLS;
    EXCEPTION WHEN duplicate_object OR unique_violation THEN
        NULL;
    END;
    IF pg_has_role('provatia_platform_organization', 'SET')
        AND pg_has_role('provatia_platform_directory', 'SET')
        AND pg_has_role('provatia_platform_metrics', 'SET') THEN
        RETURN;
    END IF;
    BEGIN
        EXECUTE format('GRANT provatia_platform_organization, provatia_platform_directory, '
                       'provatia_platform_metrics TO %I', current_user);
    EXCEPTION WHEN unique_violation THEN
        NULL;
    END;
END
$$;

-- Every role may use the schema by default, but not in a hardened database.
GRANT USAGE ON SCHEMA public
    TO provatia_platform_organization, provatia_platform_directory, provatia_platform_metrics;

-- The organisation named by the current transaction, or NULL when none is.
-- A policy calls it in a subquery: planning computes the value of a bare
-- call and looks it up in the statistics, where an organisation that is new
-- is missing and is expected to have no rows, so that an index that finds
-- every row of the organisation passes for as cheap as any other.
CREATE FUNCTION provatia_current_organization() RETURNS uuid
    LANGUAGE sql STABLE
    AS $$ SELECT nullif(current_setting('provatia_platform.organization', true), '')::uuid $$;

-- Each organisation, with its name and the identifier of the kernel's
-- tenant it is bound to, as the kernel writes it; a tenant is bound to one
-- organisation. Every row of an organisation refers, through the table
-- organizations, to its row here, each foreign key ON DELETE CASCADE, so
-- that deleting the row removes everything the assessment platform stores
-- of the organisation; a cascade deletes rows whatever row-level security
-- lets the deleting role see.
CREATE TABLE organization_directory (
    organization_id uuid        PRIMARY KEY,
    name            text        NOT NULL CHECK (char_length(name) BETWEEN 1 AND 200),
    tenant_id       text        NOT NULL UNIQUE,
    created_at      timestamptz NOT NULL DEFAULT now()
);

-- Limits the table `isolated`, each row of which carries its organisation's
-- identifier, to the rows of the organisation the transaction names.
CREATE PROCEDURE provatia_isolate(isolated regclass) LANGUAGE plpgsql AS $$
BEGIN
    EXECUTE format('ALTER TABLE %s ENABLE ROW LEVEL SECURITY', isolated);
    EXECUTE format('ALTER TABLE %s FORCE ROW LEVEL SECURITY', isolated);
    EXECUTE format('CREATE POLICY organization_isolation ON %s '
                   'USING (organization_id = (SELECT provatia_current_organization())) '
                   'WITH CHECK (organization_id = (SELECT provatia_current_organization()))',
                   isolated);
END
$$;

-- An organisation, whose row every other row of it refers to, with the
-- API credential of its tenant, which each request to the kernel carries,
-- sealed under the key of PROVATIA_PLATFORM_SECRET_KEY, the AES-256 key
-- that encrypts the positions of its event log, which is deleted up to the
-- event numbered events_deleted_to, and what an administrator set: where
-- they turned on its candidates' photos, the days each is held after its
-- last examination, and where they gave closed examinations a retention, the
-- days each is kept after its close, with when and by whom that was last
-- changed, a staff member of staff_members, whose rows never go before the
-- organisation's.
CREATE TABLE organizations (
    organization_id   uuid    PRIMARY KEY REFERENCES organization_directory (organization_id) ON DELETE CASCADE,
    api_credential    bytea   NOT NULL,
    event_key         bytea   NOT NULL CHECK (length(event_key) = 32),
    events_deleted_to bigint  NOT NULL DEFAULT 0,
    photo_retention_days integer CHECK (photo_retention_days BETWEEN 1 AND 1095),
    examination_retention_days integer CHECK (examination_retention_days BETWEEN 30 AND 3650),
    examination_retention_set_at timestamptz,
    examination_retention_set_by uuid,
    CHECK (num_nulls(examination_retention_days, examination_retention_set_at,
                     examination_retention_set_by) IN (0, 3))
);

-- An organisation's transaction reads the name of its own organisation; the
-- directory role reads and writes every row.
CALL provatia_isolate('organization_directory');
CREATE POLICY directory ON organization_directory TO provatia_platform_directory
    USING (true) WITH CHECK (true);
GRANT SELECT, INSERT, UPDATE (name), DELETE ON organization_directory
    TO provatia_platform_directory;
GRANT SELECT (organization_id, name) ON organization_directory TO provatia_platform_organization;

CALL provatia_isolate('organizations');

GRANT SELECT, INSERT, UPDATE (api_credential, events_deleted_to, photo_retention_days,
                              examination_retention_days, examination_retention_set_at,
                              examination_retention_set_by)
    ON organizations TO provatia_platform_organization;
GRANT EXECUTE ON FUNCTION provatia_current_organization() TO provatia_platform_organization;

-- The identifier of the key the database's secrets are sealed
-- under, which the first command that reads PROVATIA_PLATFORM_SECRET_KEY
-- records, so that a command given another key refuses to start. A
-- command reads it as the database's owner, before any request.
CREATE TABLE sealing_key (
    recorded boolean PRIMARY KEY DEFAULT true CHECK (recorded),
    key_id   bytea   NOT NULL CHECK (length(key_id) = 8)
);
