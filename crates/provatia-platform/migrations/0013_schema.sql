-- Schema: the compatibility each applied migration declares with the
-- releases of earlier schema versions, as the kernel's 0012_schema.sql has it.
-- Only the owner of the tables reads and writes it.

CREATE TABLE schema_compatibility (
    version                   bigint PRIMARY KEY,
    oldest_compatible_version bigint NOT NULL CHECK (oldest_compatible_version < version)
);
