-- Registrations: the learning platforms the tool is registered with, and
-- the roles the tool acts through.
--
-- The tool never queries as the owner of these tables. Every transaction
-- first takes one of two roles with SET LOCAL ROLE:
--
-- provatia_lti_registration  reads and writes a registration's data, and
--                            only the rows of the registration the
--                            transaction setting provatia_lti.registration
--                            names, or of its tenant where the kernel's
--                            identifiers are the tenant's; without that
--                            setting it sees no row.
-- provatia_lti_directory     reads and writes what is looked up before a
--                            registration is known: the registrations by
--                            issuer, a waiting login by its state, a deep
--                            linking session and a learner's choice by
--                            their identifiers, each of the three once
--                            expired, the signing keys, the identifier of
--                            the key they are sealed under, and the count
--                            of the scores waiting; and none of a
--                            registration's secrets.

-- Roles belong to the whole PostgreSQL cluster, so the databases on one
-- cluster, migrated at the same time, may each try to create them:
-- whichever is first creates them, and the others find them made.
DO $$
BEGIN
    BEGIN
        CREATE ROLE provatia_lti_registration NOLOGIN NOBYPASSRLS;
    EXCEPTION WHEN duplicate_object OR unique_violation THEN
        NULL;
    END;
    BEGIN
        CREATE ROLE provatia_lti_directory NOLOGIN NOBYPASSRLS;
    EXCEPTION WHEN duplicate_object OR unique_violation THEN
        NULL;
    END;
    BEGIN
        EXECUTE format('GRANT provatia_lti_registration, provatia_lti_directory TO %I',
                       current_user);
    EXCEPTION WHEN unique_violation THEN
        NULL;
    END;
END
$$;

-- Every role may use the schema by default, but not in a hardened database.
GRANT USAGE ON SCHEMA public TO provatia_lti_registration, provatia_lti_directory;

-- The registration named by the current transaction, or NULL when none is.
-- A policy calls it in a subquery, so that it is computed once for a
-- statement and not looked up in the statistics as a constant.
CREATE FUNCTION provatia_lti_current_registration() RETURNS bigint
    LANGUAGE sql STABLE
    AS $$ SELECT nullif(current_setting('provatia_lti.registration', true), '')::bigint $$;

-- Each registration is bound to one tenant of the kernel by the API
-- credential the tool uses for it, whose tenant tenant_id names.
--
-- token_audience: the audience of the client assertions, where the learning
-- platform names another than its token endpoint.
-- api_credential: sealed under the key of PROVATIA_LTI_SECRET_KEY for its
-- registration and tenant.
CREATE TABLE registrations (
    registration_id   bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    issuer            text   NOT NULL,
    client_id         text   NOT NULL,
    tenant_id         text   NOT NULL,
    key_set_url       text   NOT NULL,
    authorization_url text   NOT NULL,
    token_url         text   NOT NULL,
    token_audience    text,
    api_credential    bytea  NOT NULL,
    UNIQUE (issuer, client_id)
);

-- The tenant of the registration the current transaction names, as the
-- registration's own row, which only that transaction sees, gives it.
CREATE FUNCTION provatia_lti_current_tenant() RETURNS text
    LANGUAGE sql STABLE
    AS $$ SELECT tenant_id FROM registrations
          WHERE registration_id = provatia_lti_current_registration() $$;

-- Limits the table `isolated`, each row of which carries its registration's
-- identifier, to the rows of the registration the transaction names.
CREATE PROCEDURE provatia_lti_isolate(isolated regclass) LANGUAGE plpgsql AS $$
BEGIN
    EXECUTE format('ALTER TABLE %s ENABLE ROW LEVEL SECURITY', isolated);
    EXECUTE format('ALTER TABLE %s FORCE ROW LEVEL SECURITY', isolated);
    EXECUTE format('CREATE POLICY registration_isolation ON %s '
                   'USING (registration_id = (SELECT provatia_lti_current_registration())) '
                   'WITH CHECK (registration_id = (SELECT provatia_lti_current_registration()))',
                   isolated);
END
$$;

-- Limits the table `isolated`, each row of which carries the tenant of the
-- kernel identifiers it holds, to the rows of the tenant of the
-- registration the transaction names: two registrations of one tenant
-- share a learner's attempts.
CREATE PROCEDURE provatia_lti_isolate_tenant(isolated regclass) LANGUAGE plpgsql AS $$
BEGIN
    EXECUTE format('ALTER TABLE %s ENABLE ROW LEVEL SECURITY', isolated);
    EXECUTE format('ALTER TABLE %s FORCE ROW LEVEL SECURITY', isolated);
    EXECUTE format('CREATE POLICY tenant_isolation ON %s '
                   'USING (tenant_id = (SELECT provatia_lti_current_tenant())) '
                   'WITH CHECK (tenant_id = (SELECT provatia_lti_current_tenant()))',
                   isolated);
END
$$;

CALL provatia_lti_isolate('registrations');

-- The directory finds a registration by its issuer and client identifier,
-- lists them for the followers of event logs, and registers a learning
-- platform, whose identifier it takes first, since the credential is sealed
-- for it; it reads no credential and no endpoint.
CREATE POLICY directory_lookup ON registrations FOR SELECT TO provatia_lti_directory USING (true);
CREATE POLICY directory_registration ON registrations FOR INSERT TO provatia_lti_directory
    WITH CHECK (true);

GRANT SELECT (registration_id, issuer, client_id), INSERT ON registrations TO provatia_lti_directory;
GRANT USAGE ON SEQUENCE registrations_registration_id_seq TO provatia_lti_directory;
GRANT SELECT, DELETE,
    UPDATE (key_set_url, authorization_url, token_url, token_audience, api_credential)
    ON registrations TO provatia_lti_registration;
GRANT EXECUTE ON FUNCTION provatia_lti_current_registration(), provatia_lti_current_tenant()
    TO provatia_lti_registration;

-- The deployments of the tool on a learning platform that the tool accepts
-- messages for.
CREATE TABLE deployments (
    registration_id bigint NOT NULL REFERENCES registrations (registration_id) ON DELETE CASCADE,
    deployment_id   text   NOT NULL,
    PRIMARY KEY (registration_id, deployment_id)
);

CALL provatia_lti_isolate('deployments');

GRANT SELECT, INSERT, DELETE ON deployments TO provatia_lti_registration;

-- The identifier of the key the database's secrets are sealed under, which
-- the first command that reads PROVATIA_LTI_SECRET_KEY records, so that a
-- command given another key refuses to run.
CREATE TABLE sealing_key (
    recorded boolean PRIMARY KEY DEFAULT true CHECK (recorded),
    key_id   bytea   NOT NULL CHECK (length(key_id) = 8)
);

GRANT SELECT, INSERT, UPDATE (key_id) ON sealing_key TO provatia_lti_directory;
