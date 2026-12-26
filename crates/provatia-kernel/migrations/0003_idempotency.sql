-- Idempotency keys: the key of each of a tenant's requests that create or
-- act on a resource, and of each such request of the operator, with the
-- request's hash and the resource, as `src/api/idempotency.rs` claims them,
-- and the version of a content object that the request stored.

CREATE TABLE idempotency_keys (
    tenant_id    uuid        NOT NULL REFERENCES tenants (tenant_id),
    key          text        NOT NULL,
    request_hash bytea       NOT NULL,
    resource_id  uuid        NOT NULL,
    version      integer,
    created_at   timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (tenant_id, key)
);

-- The deletion of expired keys finds them across tenants.
CREATE INDEX idempotency_keys_created_at ON idempotency_keys (created_at);
-- An erasure, once its data is removed, removes the key of the request
-- that asked for it, which it finds by the erasure.
CREATE INDEX idempotency_keys_resource ON idempotency_keys (tenant_id, resource_id);

ALTER TABLE idempotency_keys ENABLE ROW LEVEL SECURITY;
ALTER TABLE idempotency_keys FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON idempotency_keys
    USING (tenant_id = (SELECT provatia_current_tenant()))
    WITH CHECK (tenant_id = (SELECT provatia_current_tenant()));

-- A request claims an expired key anew, and the number of a version is known
-- only once the key is claimed.
GRANT SELECT, INSERT, UPDATE (request_hash, resource_id, version, created_at), DELETE
    ON idempotency_keys TO provatia_tenant;

-- The operator's keys, apart from every tenant's. Only the database named
-- main uses it.
CREATE TABLE operator_idempotency_keys (
    key          text        PRIMARY KEY,
    request_hash bytea       NOT NULL,
    resource_id  uuid        NOT NULL,
    created_at   timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX operator_idempotency_keys_created_at ON operator_idempotency_keys (created_at);

GRANT SELECT, INSERT, UPDATE (request_hash, resource_id, created_at), DELETE
    ON operator_idempotency_keys TO provatia_directory;
