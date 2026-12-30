-- Candidates: the candidate records of each organisation. Whatever else
-- tells of a candidate refers to a record or to an entry of it, and goes
-- with it; docs/data-protection.md lists it.

-- A candidate record: a name, a reference such as a registration number,
-- unique within the organisation, the candidate identifier every attempt
-- of the candidate has in the kernel, random, so that it holds no part of
-- the name or the reference, and the PNP document each attempt starts
-- with, if any. name_searched and reference_searched hold the name and the
-- reference in lower case, in the order of their code points, in which the
-- texts that start with one are a range, as those of staff members do. bound
-- says that the record has entries and every one is in an examination with
-- rooms, so that an invigilator or a coordinator who is not an administrator
-- reads it only within their assignments; the triggers on entries keep it. It
-- is stored so that an index gives a page of the records such a staff member
-- reads: worked out for each read, it could cost a look at every record.
CREATE TABLE candidate_records (
    organization_id     uuid        NOT NULL REFERENCES organizations (organization_id) ON DELETE CASCADE,
    candidate_record_id uuid        NOT NULL,
    name                text        NOT NULL CHECK (char_length(name) BETWEEN 1 AND 200),
    reference           text        NOT NULL CHECK (char_length(reference) BETWEEN 1 AND 100),
    candidate           text        NOT NULL UNIQUE,
    pnp_document        text        CHECK (octet_length(pnp_document) <= 65536),
    bound               boolean     NOT NULL DEFAULT false,
    created_at          timestamptz NOT NULL DEFAULT now(),
    name_searched       text COLLATE pg_c_utf8 NOT NULL
        GENERATED ALWAYS AS (lower(name COLLATE pg_c_utf8)) STORED,
    reference_searched  text COLLATE pg_c_utf8 NOT NULL
        GENERATED ALWAYS AS (lower(reference COLLATE pg_c_utf8)) STORED,
    PRIMARY KEY (organization_id, candidate_record_id),
    CONSTRAINT candidate_records_reference UNIQUE (organization_id, reference)
);

CREATE INDEX candidate_records_name ON candidate_records (organization_id, name_searched);
-- The records every staff member reads, in order, which a page of them for
-- one bound to rooms reads besides those their assignments cover.
CREATE INDEX candidate_records_open ON candidate_records (organization_id, candidate_record_id)
    WHERE NOT bound;
CREATE INDEX candidate_records_reference_searched
    ON candidate_records (organization_id, reference_searched);
-- The few with access needs, of whom an examination tells how much longer
-- they may take.
CREATE INDEX candidate_records_needs ON candidate_records (organization_id, candidate_record_id)
    WHERE pnp_document IS NOT NULL;

CALL provatia_isolate('candidate_records');

GRANT SELECT, INSERT, UPDATE (name, reference, pnp_document, bound), DELETE
    ON candidate_records
    TO provatia_platform_organization;

-- The photo of a candidate record, in an organisation whose photos are on:
-- a JPEG of at most 400 pixels on its longer side, without the metadata of
-- the file it was made from, sealed under the key of
-- PROVATIA_PLATFORM_SECRET_KEY for its record. It is erased when the
-- organisation's retention has passed since the later of stored_at and the
-- close of the record's last examination, which is never before due_at:
-- the queue looks again at a photo once due_at has passed.
CREATE TABLE candidate_photos (
    organization_id     uuid        NOT NULL,
    candidate_record_id uuid        NOT NULL,
    photo               bytea       NOT NULL CHECK (length(photo) <= 262144),
    stored_at           timestamptz NOT NULL,
    due_at              timestamptz NOT NULL,
    PRIMARY KEY (organization_id, candidate_record_id),
    FOREIGN KEY (organization_id, candidate_record_id)
        REFERENCES candidate_records (organization_id, candidate_record_id) ON DELETE CASCADE
);

CREATE INDEX candidate_photos_due ON candidate_photos (organization_id, due_at);

CALL provatia_isolate('candidate_photos');

GRANT SELECT, INSERT, UPDATE (photo, stored_at, due_at), DELETE ON candidate_photos
    TO provatia_platform_organization;

-- A group of candidate records, such as a class, under a name unique within
-- the organisation.
CREATE TABLE candidate_groups (
    organization_id uuid        NOT NULL REFERENCES organizations (organization_id) ON DELETE CASCADE,
    group_id        uuid        NOT NULL,
    name            text        NOT NULL CHECK (char_length(name) BETWEEN 1 AND 200),
    created_at      timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (organization_id, group_id),
    CONSTRAINT candidate_groups_name UNIQUE (organization_id, name)
);

CALL provatia_isolate('candidate_groups');

GRANT SELECT, INSERT, UPDATE (name), DELETE ON candidate_groups TO provatia_platform_organization;

-- A candidate record's membership of a group; a record belongs to any
-- number of groups.
CREATE TABLE group_members (
    organization_id     uuid NOT NULL,
    group_id            uuid NOT NULL,
    candidate_record_id uuid NOT NULL,
    PRIMARY KEY (organization_id, group_id, candidate_record_id),
    FOREIGN KEY (organization_id, group_id)
        REFERENCES candidate_groups (organization_id, group_id) ON DELETE CASCADE,
    FOREIGN KEY (organization_id, candidate_record_id)
        REFERENCES candidate_records (organization_id, candidate_record_id) ON DELETE CASCADE
);

CREATE INDEX group_members_candidate_record ON group_members (organization_id, candidate_record_id);

CALL provatia_isolate('group_members');

GRANT SELECT, INSERT, DELETE ON group_members TO provatia_platform_organization;

-- An erasure: a candidate identifier the kernel is asked to erase, whose
-- candidate record is gone since accepted_at. kernel_erasure_id is the
-- identifier of the kernel's last answer, by which its event log names the
-- erasure. settled says that the answer is to a request made once no request
-- that had read the candidate record could still start an attempt; asked_at
-- is when the kernel answered last, from which the next request is due after
-- a time that doubles; the row goes once the log says that the data of that
-- erasure is removed, and with it the last trace of the candidate identifier.
CREATE TABLE erasures (
    organization_id     uuid        NOT NULL REFERENCES organizations (organization_id) ON DELETE CASCADE,
    erasure_id          uuid        NOT NULL,
    candidate_record_id uuid        NOT NULL,
    candidate           text        NOT NULL,
    accepted_at         timestamptz NOT NULL,
    asked_at            timestamptz,
    kernel_erasure_id   text,
    settled             boolean     NOT NULL DEFAULT false,
    PRIMARY KEY (organization_id, erasure_id)
);

CALL provatia_isolate('erasures');

GRANT SELECT, INSERT, UPDATE (asked_at, kernel_erasure_id, settled), DELETE ON erasures
    TO provatia_platform_organization;
