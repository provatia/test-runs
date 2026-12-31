-- Score reports: each organisation's report keys, the reports of its
-- released results, and the entries whose reports are due to be checked
-- against their results (`specs/platform/score-reports`).

-- An organisation's report key, an Ed25519 key whose identifier is the
-- `kid` of each statement it signs. Its private part, in PKCS #8, is sealed
-- under the key of PROVATIA_PLATFORM_SECRET_KEY until the key is revoked,
-- which erases it; its public part, 32 bytes, stays for the key set. The
-- newest key created at least a minute ago signs, or the oldest while none
-- is, so that a rotation reaches every instance after the new key is
-- published.
CREATE TABLE report_keys (
    organization_id uuid        NOT NULL REFERENCES organizations (organization_id) ON DELETE CASCADE,
    report_key_id   uuid        NOT NULL,
    private_key     bytea,
    public_key      bytea       NOT NULL CHECK (length(public_key) = 32),
    created_at      timestamptz NOT NULL,
    revoked_at      timestamptz,
    PRIMARY KEY (organization_id, report_key_id),
    CHECK ((private_key IS NULL) = (revoked_at IS NOT NULL))
);

CALL provatia_isolate('report_keys');

GRANT SELECT, INSERT, UPDATE (private_key, revoked_at) ON report_keys
    TO provatia_platform_organization;

-- A report of the completed attempt attempt_id of an entry, by its number,
-- 16 symbols of the alphabet of access codes, unique in the installation.
-- While issued it holds what it shows, as the API writes it, and its
-- statement, the JSON Web Signature of report_key_id; signed_again_at is
-- when a revocation of the key that first signed it had it signed again.
-- A withdrawn report keeps its number and its times alone.
CREATE TABLE score_reports (
    organization_id uuid        NOT NULL,
    report_number   text        PRIMARY KEY CHECK (report_number ~ '^[0-9A-HJKMNP-TV-Z]{16}$'),
    entry_id        uuid        NOT NULL,
    attempt_id      text        NOT NULL,
    held            jsonb       CHECK (jsonb_typeof(held) = 'object'),
    statement       text,
    report_key_id   uuid,
    issued_at       timestamptz NOT NULL,
    signed_again_at timestamptz,
    withdrawn_at    timestamptz,
    FOREIGN KEY (organization_id, entry_id) REFERENCES entries ON DELETE CASCADE,
    FOREIGN KEY (organization_id, report_key_id) REFERENCES report_keys ON DELETE CASCADE,
    CHECK ((withdrawn_at IS NULL) = (held IS NOT NULL)
           AND (held IS NULL) = (statement IS NULL)
           AND (statement IS NULL) = (report_key_id IS NULL))
);

-- An attempt has one issued report, which its checks look up; the reports
-- of an entry are listed with it, each with the one of its attempt that it
-- replaced; and those a key signed are found by its revocation and its
-- publication.
CREATE UNIQUE INDEX score_reports_issued ON score_reports (organization_id, attempt_id)
    WHERE withdrawn_at IS NULL;
CREATE INDEX score_reports_entry ON score_reports (organization_id, entry_id, attempt_id);
CREATE INDEX score_reports_key ON score_reports (organization_id, report_key_id);

CALL provatia_isolate('score_reports');

GRANT SELECT, INSERT,
      UPDATE (held, statement, report_key_id, signed_again_at, withdrawn_at)
    ON score_reports TO provatia_platform_organization;

-- A report number names no organisation, so the directory role finds the
-- organisation of a number, and reads nothing else of it.
CREATE POLICY report_lookup ON score_reports FOR SELECT TO provatia_platform_directory
    USING (true);
GRANT SELECT (organization_id, report_number) ON score_reports TO provatia_platform_directory;

-- An entry of an examination with reports whose reports are to be checked
-- against its results, queued in the transaction of each change of what a
-- report holds or of whether one is issued; changes counts the changes
-- since it was queued, so that a check deletes it only when none came
-- while it read the kernel.
CREATE TABLE due_reports (
    organization_id uuid    NOT NULL,
    entry_id        uuid    NOT NULL,
    changes         integer NOT NULL DEFAULT 1 CHECK (changes >= 1),
    PRIMARY KEY (organization_id, entry_id),
    FOREIGN KEY (organization_id, entry_id) REFERENCES entries ON DELETE CASCADE
);

CALL provatia_isolate('due_reports');

GRANT SELECT, INSERT, UPDATE (changes), DELETE ON due_reports
    TO provatia_platform_organization;
