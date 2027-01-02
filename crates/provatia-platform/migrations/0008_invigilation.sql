-- Invigilation: the interventions in an entry's attempt, the incidents
-- recorded of it, the breaks its candidate took, the start codes and the quit
-- passwords of examinations, and the signatures of their reports.

-- Each suspension, resumption, grant of time, and termination of an entry's
-- attempt that the kernel is asked for, from before it is asked, with who
-- asks, but the termination of the attempts still open at a close. One the
-- kernel carried out has recorded_at, the time its records were written, and
-- stays as long as its entry, since the kernel's activity trail names the
-- organisation's API credential for every one.
CREATE TABLE interventions (
    organization_id uuid        NOT NULL,
    intervention_id uuid        NOT NULL,
    entry_id        uuid        NOT NULL,
    attempt_id      text        NOT NULL,
    -- The order of the requests, which the kernel is told of a suspension and
    -- of a resumption: it rises from one to the next, since each is stored
    -- with its entry locked, and none has that of one deleted.
    sequence        bigint      GENERATED ALWAYS AS IDENTITY,
    kind            text        NOT NULL CHECK (kind IN (
                                    'suspension', 'resumption', 'resumption_keeping_break',
                                    'time_grant', 'termination')),
    -- Whom a suspension suspended the attempt with. That of fewer holds it
    -- while one of more is taken back.
    extent          text        CHECK (extent IN ('entry', 'room', 'examination')),
    unit            text,
    seconds         integer,
    -- What the assessment platform makes it for, where no one asked: it
    -- suspends an attempt at a request of its candidate from outside Safe
    -- Exam Browser, or one started while every attempt of its examination
    -- was being suspended, which it resumes where they were resumed first;
    -- and a move of the entry completes it, which is no termination anyone
    -- asked for.
    cause           text        CHECK (cause IN (
                                    'outside_safe_exam_browser', 'examination_suspended',
                                    'examination_resumed', 'move')),
    actor           text        NOT NULL CHECK (actor IN (
                                    'staff_member', 'platform_credential', 'assessment_platform')),
    actor_id        uuid        CHECK ((actor = 'assessment_platform') = (actor_id IS NULL)),
    -- Why whoever asked for a termination did.
    stated_reason   text,
    kernel_key      text        NOT NULL,
    asked_at        timestamptz NOT NULL,
    recorded_at     timestamptz,
    -- Since when a termination counts no more, and who lifted it, and why.
    lifted_at       timestamptz,
    lifted_by       text        CHECK (lifted_by IN ('staff_member', 'platform_credential')),
    lifted_by_id    uuid,
    lifting_reason  text        CHECK (char_length(lifting_reason) BETWEEN 1 AND 500),
    PRIMARY KEY (organization_id, intervention_id),
    UNIQUE (organization_id, kernel_key),
    FOREIGN KEY (organization_id, entry_id) REFERENCES entries ON DELETE CASCADE,
    CHECK ((kind = 'suspension') = (extent IS NOT NULL)),
    CHECK ((kind = 'time_grant') = (unit IS NOT NULL AND seconds IS NOT NULL)),
    CHECK (cause IS NULL OR kind = CASE cause WHEN 'move' THEN 'termination'
                                              WHEN 'examination_resumed' THEN 'resumption'
                                              ELSE 'suspension' END),
    CHECK ((actor = 'assessment_platform') = (cause IS NOT NULL AND cause <> 'move')),
    CHECK ((kind = 'termination' AND cause IS NULL) = (stated_reason IS NOT NULL)),
    CHECK (num_nulls(lifted_at, lifted_by, lifted_by_id, lifting_reason) IN (0, 4)),
    CHECK (lifted_at IS NULL OR stated_reason IS NOT NULL)
);

CREATE INDEX interventions_of_entry ON interventions (organization_id, entry_id, asked_at);
CREATE INDEX interventions_unrecorded ON interventions (organization_id, attempt_id)
    WHERE recorded_at IS NULL;

CALL provatia_isolate('interventions');

GRANT SELECT, INSERT, DELETE,
      UPDATE (asked_at, recorded_at, lifted_at, lifted_by, lifted_by_id, lifting_reason)
    ON interventions TO provatia_platform_organization;

-- What an invigilator or a proctoring service records of an entry, or, with
-- none, of a room, or, with neither, of a whole examination. Nothing changes
-- it but the renaming of its room, and it goes with its entry or its
-- examination.
CREATE TABLE incidents (
    organization_id uuid             NOT NULL,
    incident_id     uuid             NOT NULL,
    examination_id  uuid             NOT NULL,
    entry_id        uuid,
    room            text,
    attempt_id      text,
    text            text             NOT NULL,
    severity        double precision CHECK (severity BETWEEN 0 AND 1),
    code            text,
    recorder        text             NOT NULL CHECK (recorder IN ('staff_member', 'platform_credential')),
    recorder_id     uuid             NOT NULL,
    occurred_at     timestamptz      NOT NULL,
    recorded_at     timestamptz      NOT NULL,
    PRIMARY KEY (organization_id, incident_id),
    CHECK (entry_id IS NULL OR room IS NULL),
    CHECK (entry_id IS NOT NULL OR attempt_id IS NULL),
    FOREIGN KEY (organization_id, examination_id) REFERENCES examinations ON DELETE CASCADE,
    FOREIGN KEY (organization_id, entry_id) REFERENCES entries ON DELETE CASCADE
);

-- The incidents of an examination, those of an entry, and those of no entry,
-- in the order of the times they occurred.
CREATE INDEX incidents_of_examination
    ON incidents (organization_id, examination_id, occurred_at, incident_id);
CREATE INDEX incidents_of_entry ON incidents (organization_id, entry_id, occurred_at, incident_id);
CREATE INDEX incidents_of_rooms
    ON incidents (organization_id, examination_id, occurred_at, incident_id)
    WHERE entry_id IS NULL;

CALL provatia_isolate('incidents');

GRANT SELECT, INSERT, UPDATE (room) ON incidents TO provatia_platform_organization;

-- A break the candidate of an entry took from its attempt, as the kernel's
-- activity trail holds it once the attempt is completed, with what ended
-- it: the candidate, the kernel at the limit of breaks or at an end of the
-- attempt, or who intervened. The report of the examination alone reads it,
-- since it tells of what the candidate is granted.
CREATE TABLE entry_breaks (
    organization_id uuid        NOT NULL,
    entry_id        uuid        NOT NULL,
    attempt_id      text        NOT NULL,
    started_at      timestamptz NOT NULL,
    ended_at        timestamptz NOT NULL CHECK (ended_at >= started_at),
    ended_by        text        NOT NULL CHECK (ended_by IN (
                                    'candidate', 'kernel', 'staff_member',
                                    'platform_credential', 'assessment_platform')),
    ended_by_id     uuid        CHECK ((ended_by IN ('staff_member', 'platform_credential'))
                                       = (ended_by_id IS NOT NULL)),
    PRIMARY KEY (organization_id, entry_id, attempt_id, started_at),
    FOREIGN KEY (organization_id, entry_id) REFERENCES entries ON DELETE CASCADE
);

CALL provatia_isolate('entry_breaks');

GRANT SELECT, INSERT ON entry_breaks TO provatia_platform_organization;

-- The start code of an examination that states start_code_minutes, from its
-- first release: the secret of 32 random bytes from which the code of each
-- period is drawn, sealed under the key of PROVATIA_PLATFORM_SECRET_KEY for
-- the examination alone, and when it was released, from which the periods
-- are counted. A release whose secret no longer opens, as after the loss of
-- the key, draws another.
CREATE TABLE start_codes (
    organization_id uuid        NOT NULL,
    examination_id  uuid        NOT NULL,
    sealed_secret   bytea       NOT NULL,
    released_at     timestamptz NOT NULL,
    PRIMARY KEY (organization_id, examination_id),
    FOREIGN KEY (organization_id, examination_id) REFERENCES examinations ON DELETE CASCADE
);

CALL provatia_isolate('start_codes');

GRANT SELECT, INSERT, UPDATE (sealed_secret, released_at) ON start_codes
    TO provatia_platform_organization;

-- The quit password of an examination taken in Safe Exam Browser, sealed
-- under the key of PROVATIA_PLATFORM_SECRET_KEY for the examination alone. It
-- is drawn for the draft and stays, since the published configuration holds
-- its SHA-256; a draft whose password no longer opens, as after the loss of
-- the key, is given another.
CREATE TABLE quit_passwords (
    organization_id uuid  NOT NULL,
    examination_id  uuid  NOT NULL,
    sealed_password bytea NOT NULL,
    PRIMARY KEY (organization_id, examination_id),
    FOREIGN KEY (organization_id, examination_id) REFERENCES examinations ON DELETE CASCADE
);

CALL provatia_isolate('quit_passwords');

GRANT SELECT, INSERT, UPDATE (sealed_password) ON quit_passwords
    TO provatia_platform_organization;

-- A signature of the report of an examination or of a room of it by a staff
-- member, with the display name they had, which stays once theirs is removed,
-- and the SHA-256 digest of that report as it stood, without its signatures,
-- by which the report says whether it still holds what was signed. No role
-- changes or deletes one.
CREATE TABLE report_signatures (
    organization_id uuid        NOT NULL,
    examination_id  uuid        NOT NULL,
    -- The room whose report was signed, or null for the whole.
    room            text,
    staff_member_id uuid        NOT NULL,
    signer_name     text        NOT NULL,
    signed_at       timestamptz NOT NULL,
    digest          bytea       NOT NULL CHECK (octet_length(digest) = 32),
    PRIMARY KEY (organization_id, examination_id, staff_member_id, signed_at),
    FOREIGN KEY (organization_id, examination_id) REFERENCES examinations ON DELETE CASCADE,
    FOREIGN KEY (organization_id, staff_member_id) REFERENCES staff_members ON DELETE CASCADE
);

-- The signatures of a staff member, which go with them.
CREATE INDEX report_signatures_staff_member
    ON report_signatures (organization_id, staff_member_id);

CALL provatia_isolate('report_signatures');

GRANT SELECT, INSERT ON report_signatures TO provatia_platform_organization;
