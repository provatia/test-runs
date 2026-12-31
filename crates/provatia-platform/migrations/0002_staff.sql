-- Staff: the staff members of each organisation, the sign-in links with
-- which a staff member sets a password and enrols in two-step
-- verification, their staff sessions, and the counts of their failed
-- sign-ins; and the platform credentials of the organisation's clients.

-- A staff member, with the roles that give their staff sessions scopes and
-- the locale they chose for the staff interface, none until they choose one;
-- the Argon2id hash of their password, in the PHC string format, once they
-- have set one; and once they have enrolled, their two-step verification
-- secret, sealed under the key of PROVATIA_PLATFORM_SECRET_KEY, with the last
-- time step whose one-time password was accepted, which is not accepted
-- again. A deactivated staff member keeps their row, so that every record
-- naming them still does, and cannot sign in until they are activated again.
-- One whose email address and display name an administrator removed has
-- neither, and stays deactivated. name_searched and email_address_searched
-- are what the list of staff members is searched by, as candidate records
-- are: in lower case, in the order of their code points, in which the texts
-- that start with one are a range. The collation gives both, whatever the
-- database's locale is: lower() of the locale C leaves every letter outside
-- ASCII as it is.
CREATE TABLE staff_members (
    organization_id        uuid        NOT NULL REFERENCES organizations (organization_id) ON DELETE CASCADE,
    staff_member_id        uuid        NOT NULL,
    email_address          text        CHECK (char_length(email_address) BETWEEN 3 AND 254),
    display_name           text        CHECK (char_length(display_name) BETWEEN 1 AND 200),
    roles                  text[]      NOT NULL CHECK (
        cardinality(roles) > 0
        AND roles <@ ARRAY[
            'administrator', 'author', 'invigilator', 'coordinator', 'marker', 'results'
        ]
    ),
    locale                 text        CHECK (locale IN ('en', 'id')),
    password_hash          text,
    totp_secret            bytea,
    totp_last_step         bigint,
    deactivated_at         timestamptz,
    created_at             timestamptz NOT NULL DEFAULT now(),
    name_searched          text COLLATE pg_c_utf8
        GENERATED ALWAYS AS (lower(display_name COLLATE pg_c_utf8)) STORED,
    email_address_searched text COLLATE pg_c_utf8
        GENERATED ALWAYS AS (lower(email_address COLLATE pg_c_utf8)) STORED,
    PRIMARY KEY (organization_id, staff_member_id),
    CHECK ((totp_secret IS NULL) = (totp_last_step IS NULL)),
    CHECK ((email_address IS NULL) = (display_name IS NULL)),
    CHECK (display_name IS NOT NULL OR deactivated_at IS NOT NULL)
);

-- An email address belongs to one staff member of the installation,
-- compared without regard to case. The search of an organisation's staff
-- members reads this index too.
CREATE UNIQUE INDEX staff_members_email_address ON staff_members (email_address_searched);
CREATE INDEX staff_members_name ON staff_members (organization_id, name_searched);

CALL provatia_isolate('staff_members');

GRANT SELECT, INSERT, UPDATE (
    email_address, display_name, roles, locale, password_hash, totp_secret, totp_last_step,
    deactivated_at
) ON staff_members TO provatia_platform_organization;

-- A sign-in names an email address and no organisation, so the directory
-- role finds the staff member of an address, and reads nothing else of
-- them.
CREATE POLICY email_address_lookup ON staff_members FOR SELECT TO provatia_platform_directory
    USING (true);
GRANT SELECT (organization_id, staff_member_id, email_address_searched) ON staff_members
    TO provatia_platform_directory;

-- The sign-in link of a staff member, kept as the SHA-256 digest of its
-- secret until the enrolment it leads to completes or it expires: an
-- invitation, issued with the staff member, or again by an import to one who
-- has not enrolled, or a reset, issued later. The two-step verification secret
-- disclosed through it waits here, sealed as the staff member's is, until a
-- code it gives confirms the enrolment.
CREATE TABLE sign_in_links (
    organization_id uuid        NOT NULL,
    staff_member_id uuid        NOT NULL,
    kind            text        NOT NULL CHECK (kind IN ('invitation', 'reset')),
    secret_digest   bytea       NOT NULL UNIQUE,
    expires_at      timestamptz NOT NULL,
    totp_secret     bytea,
    PRIMARY KEY (organization_id, staff_member_id),
    FOREIGN KEY (organization_id, staff_member_id) REFERENCES staff_members ON DELETE CASCADE
);

CALL provatia_isolate('sign_in_links');

GRANT SELECT, INSERT, UPDATE (totp_secret), DELETE ON sign_in_links
    TO provatia_platform_organization;

-- A staff session, kept as the SHA-256 digest of its secret, which ends 1
-- hour after its last request and 12 hours after it started, or when the
-- staff member ends it. last_request_at is at most a minute before the last
-- request. confirmed_at is when the staff member last gave their password and
-- a one-time password in it, which replaces its secret but for the sign-in,
-- and user_agent what the browser said of itself when they signed in.
CREATE TABLE staff_sessions (
    staff_session_id uuid       PRIMARY KEY,
    organization_id uuid        NOT NULL,
    staff_member_id uuid        NOT NULL,
    secret_digest   bytea       NOT NULL UNIQUE,
    started_at      timestamptz NOT NULL DEFAULT now(),
    last_request_at timestamptz NOT NULL DEFAULT now(),
    confirmed_at    timestamptz NOT NULL DEFAULT now(),
    user_agent      text,
    FOREIGN KEY (organization_id, staff_member_id) REFERENCES staff_members ON DELETE CASCADE
);

CREATE INDEX staff_sessions_staff_member ON staff_sessions (organization_id, staff_member_id);

CALL provatia_isolate('staff_sessions');

GRANT SELECT, INSERT, UPDATE (secret_digest, last_request_at, confirmed_at), DELETE
    ON staff_sessions
    TO provatia_platform_organization;

-- The count of a staff member's consecutive failed sign-ins from a browser,
-- one for each device cookie of theirs, and one, whose device_cookie_digest
-- is null, for the browsers that present none. A device cookie is kept as
-- the SHA-256 digest of its secret; a browser holds it for 90 days from the
-- sign-in or the use of a sign-in link that gave it, and it authorises no
-- request. A count refuses its sign-ins until sign_ins_refused_until, and
-- from the hundredth until a reset; the audit record of the current refusal
-- is written once, at the first sign-in it refuses.
CREATE TABLE sign_in_counts (
    organization_id        uuid        NOT NULL,
    staff_member_id        uuid        NOT NULL,
    device_cookie_digest   bytea       UNIQUE,
    expires_at             timestamptz,
    failed_sign_ins        integer     NOT NULL DEFAULT 0 CHECK (failed_sign_ins BETWEEN 0 AND 100),
    sign_ins_refused_until timestamptz,
    refusal_recorded       boolean     NOT NULL DEFAULT false,
    UNIQUE NULLS NOT DISTINCT (organization_id, staff_member_id, device_cookie_digest),
    FOREIGN KEY (organization_id, staff_member_id) REFERENCES staff_members ON DELETE CASCADE,
    CHECK ((device_cookie_digest IS NULL) = (expires_at IS NULL))
);

CALL provatia_isolate('sign_in_counts');

GRANT SELECT, INSERT, UPDATE (failed_sign_ins, sign_ins_refused_until, refusal_recorded), DELETE
    ON sign_in_counts TO provatia_platform_organization;

-- A platform credential: the secret a client of an organisation, such as a
-- proctoring service, sends to the staff endpoints as a bearer token,
-- with a name, its scopes, and an optional expiry, kept as the SHA-256
-- digest of its secret. A revoked credential keeps its row, so that every
-- record naming it still does, and authenticates no request.
CREATE TABLE platform_credentials (
    organization_id        uuid        NOT NULL REFERENCES organizations (organization_id) ON DELETE CASCADE,
    platform_credential_id uuid        NOT NULL,
    name                   text        NOT NULL CHECK (char_length(name) BETWEEN 1 AND 200),
    scopes                 text[]      NOT NULL CHECK (
        cardinality(scopes) > 0
        AND scopes <@ ARRAY[
            'content:read', 'content:write', 'candidates:read', 'candidates:write',
            'examinations:read', 'examinations:write', 'entries:write', 'admission:write',
            'invigilation:read', 'invigilation:write', 'coordination:write', 'marks:read',
            'marks:write', 'results:read', 'results:release', 'results:write', 'records:delete',
            'events:read', 'audit:read'
        ]
    ),
    secret_digest          bytea       NOT NULL UNIQUE,
    expires_at             timestamptz,
    revoked_at             timestamptz,
    created_at             timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (organization_id, platform_credential_id)
);

CALL provatia_isolate('platform_credentials');

GRANT SELECT, INSERT, UPDATE (revoked_at) ON platform_credentials
    TO provatia_platform_organization;
