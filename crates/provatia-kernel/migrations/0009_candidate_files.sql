-- Candidate files: the files candidates upload as responses, whose bytes the
-- object store holds under the attempt.

-- A candidate file, written in the transaction of the save that records it
-- as a response, and never changed.
CREATE TABLE candidate_files (
    tenant_id  uuid        NOT NULL,
    file_id    uuid        NOT NULL,
    attempt_id uuid        NOT NULL,
    -- The media type the upload declared, with which the file is served.
    media_type text        NOT NULL,
    -- The length of its bytes, which the use of the tenant adds up.
    size       bigint      NOT NULL CHECK (size >= 0),
    PRIMARY KEY (tenant_id, file_id),
    FOREIGN KEY (tenant_id, attempt_id) REFERENCES attempts (tenant_id, attempt_id)
);

-- Removing an attempt finds its files.
CREATE INDEX candidate_files_attempt ON candidate_files (tenant_id, attempt_id);

ALTER TABLE candidate_files ENABLE ROW LEVEL SECURITY;
ALTER TABLE candidate_files FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON candidate_files
    USING (tenant_id = (SELECT provatia_current_tenant()))
    WITH CHECK (tenant_id = (SELECT provatia_current_tenant()));

-- A candidate file never changes, and is deleted once a save replaces or
-- clears it, or with its attempt.
GRANT SELECT, INSERT, DELETE ON candidate_files TO provatia_tenant;
