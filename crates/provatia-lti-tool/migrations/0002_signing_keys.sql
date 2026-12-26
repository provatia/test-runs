-- Signing keys: the keys the tool signs with and publishes in its key set.

-- Each key as PKCS #8 PEM, sealed under the key of PROVATIA_LTI_SECRET_KEY
-- for its row, with when it was stored, which decides when it
-- signs and how long it is published.
CREATE TABLE signing_keys (
    signing_key_id bigint      GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    private_key    bytea       NOT NULL,
    created_at     timestamptz NOT NULL DEFAULT now()
);

-- The keys are the tool's, of no registration: the directory reads,
-- stores, and deletes them, seals them again under another key, and locks
-- the table to store the first. It takes a key's identifier before it
-- stores the key, which is sealed for it.
GRANT SELECT, INSERT, DELETE, UPDATE (private_key) ON signing_keys TO provatia_lti_directory;
GRANT USAGE ON SEQUENCE signing_keys_signing_key_id_seq TO provatia_lti_directory;
