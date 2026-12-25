-- Schema: the compatibility each applied migration declares with the
-- kernels of earlier schema versions, which a migration records with a
-- statement of its own and a starting kernel reads.

-- A migration that declares that a kernel of schema version
-- oldest_compatible_version or later may serve the database it leaves. A
-- migration without a row is served only by a kernel whose schema version
-- includes it. Only the owner of the tables reads and writes it.
CREATE TABLE schema_compatibility (
    version                   bigint PRIMARY KEY,
    oldest_compatible_version bigint NOT NULL CHECK (oldest_compatible_version < version)
);
