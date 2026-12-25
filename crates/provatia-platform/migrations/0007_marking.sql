-- Marking: the responses to mark that completed attempts create, the marks
-- markers record, the corrections of their scores, and the rescorings of an
-- examination, as the design decision "Marking is blind, by item, with one
-- or two marks" describes them.

-- A response to mark: one item of the result of a completed attempt whose
-- outcomes declared externally scored await their scores, in the states of
-- that design decision, with the item's title and, in a test whose order is the
-- same for everyone, its number there. The version of the item whose
-- declarations its scores follow is the kernel's to say, since a rescoring
-- replaces it. One a marker has taken is reserved to them, by kind and
-- identifier, for 30 minutes from reserved_at, and comment_shown is what
-- that marker is told: whether the candidate may read their comment.
CREATE TABLE responses (
    organization_id uuid        NOT NULL,
    response_id     uuid        NOT NULL,
    examination_id  uuid        NOT NULL,
    entry_id        uuid        NOT NULL,
    attempt_id      text        NOT NULL,
    item_key        text        NOT NULL,
    item_title      text        NOT NULL,
    item_number     integer     CHECK (item_number > 0),
    outcomes        text[]      NOT NULL CHECK (cardinality(outcomes) > 0),
    state           text        NOT NULL DEFAULT 'awaiting_first' CHECK (state IN (
                                    'awaiting_first', 'awaiting_second',
                                    'awaiting_adjudication', 'settled')),
    reserved_by     text        CHECK (reserved_by IN ('staff_member', 'platform_credential')),
    reserved_by_id  uuid,
    reserved_at     timestamptz,
    comment_shown   boolean     NOT NULL DEFAULT false,
    PRIMARY KEY (organization_id, response_id),
    UNIQUE (organization_id, attempt_id, item_key),
    FOREIGN KEY (organization_id, examination_id) REFERENCES examinations ON DELETE CASCADE,
    FOREIGN KEY (organization_id, entry_id) REFERENCES entries ON DELETE CASCADE,
    CHECK ((reserved_by IS NULL) = (reserved_by_id IS NULL)),
    CHECK ((reserved_by IS NULL) = (reserved_at IS NULL))
);

-- A marker takes a response of one item in a state, and the progress of an
-- examination counts them.
CREATE INDEX responses_item ON responses (organization_id, examination_id, item_key, state);
-- The examinations with a response that awaits a mark, and their entries.
CREATE INDEX responses_unsettled ON responses (organization_id, examination_id)
    WHERE state <> 'settled';
CREATE INDEX responses_entry ON responses (organization_id, entry_id);

CALL provatia_isolate('responses');

GRANT SELECT, INSERT,
      UPDATE (state, reserved_by, reserved_by_id, reserved_at, comment_shown) ON responses
    TO provatia_platform_organization;

-- A mark: a marker's value for each outcome of a response, by identifier,
-- each in the JSON binding of QTI values, with an optional comment, and in
-- comment_shown whether its marker was told that the candidate may read it. A
-- marker, a staff member or a platform credential, is named by its kind
-- and its identifier, as an audit record names its actor, and marks a
-- response once. A mark whose values settle its response is pending from
-- before the kernel is asked to take the scores until it is recorded, and
-- counts as no mark meanwhile: a request the kernel did not answer leaves
-- one, which the queue records or deletes.
CREATE TABLE marks (
    organization_id uuid        NOT NULL,
    mark_id         uuid        NOT NULL,
    response_id     uuid        NOT NULL,
    marker          text        NOT NULL CHECK (marker IN ('staff_member', 'platform_credential')),
    marker_id       uuid        NOT NULL,
    outcome_values  jsonb       NOT NULL,
    comment         text        CHECK (char_length(comment) BETWEEN 1 AND 2000),
    comment_shown   boolean     NOT NULL DEFAULT false,
    pending         boolean     NOT NULL,
    recorded_at     timestamptz NOT NULL,
    PRIMARY KEY (organization_id, mark_id),
    FOREIGN KEY (organization_id, response_id) REFERENCES responses ON DELETE CASCADE
);

CREATE INDEX marks_response ON marks (organization_id, response_id);
CREATE UNIQUE INDEX marks_marker ON marks (organization_id, response_id, marker, marker_id)
    WHERE NOT pending;
-- The queue looks for pending marks, which are few, every 15 seconds.
CREATE INDEX marks_pending ON marks (organization_id) WHERE pending;

CALL provatia_isolate('marks');

GRANT SELECT, INSERT, DELETE, UPDATE (pending) ON marks TO provatia_platform_organization;

-- A correction: a score that replaces the one the kernel holds for an
-- outcome of a settled response, in the JSON binding of QTI values, with who
-- gave it, named as a marker is, and why. It is pending as a mark is, from
-- before the kernel is asked until it is recorded, and one of a response is
-- at a time.
CREATE TABLE corrections (
    organization_id uuid        NOT NULL,
    correction_id   uuid        NOT NULL,
    response_id     uuid        NOT NULL,
    corrector       text        NOT NULL CHECK (corrector IN ('staff_member', 'platform_credential')),
    corrector_id    uuid        NOT NULL,
    outcome         text        NOT NULL,
    value           jsonb       NOT NULL,
    reason          text        NOT NULL CHECK (char_length(reason) BETWEEN 1 AND 2000),
    pending         boolean     NOT NULL,
    recorded_at     timestamptz NOT NULL,
    PRIMARY KEY (organization_id, correction_id),
    FOREIGN KEY (organization_id, response_id) REFERENCES responses ON DELETE CASCADE
);

CREATE INDEX corrections_response ON corrections (organization_id, response_id);
CREATE UNIQUE INDEX corrections_pending ON corrections (organization_id, response_id)
    WHERE pending;

CALL provatia_isolate('corrections');

GRANT SELECT, INSERT, DELETE, UPDATE (pending, recorded_at) ON corrections TO provatia_platform_organization;

-- Each version the kernel is asked to rescore an examination's delivery with,
-- from before it is asked, with who asks: of an item, or of the examination's
-- test, as the prefix of content_id says. One the kernel accepted has
-- recorded_at, the time its audit record was written, and stays as long as
-- its examination, so that a rescoring the delivery lists and none of them
-- accounts for is one whose answer was lost.
CREATE TABLE rescorings (
    organization_id uuid        NOT NULL,
    rescoring_id    uuid        NOT NULL,
    examination_id  uuid        NOT NULL,
    content_id      text        NOT NULL,
    version         integer     NOT NULL CHECK (version > 0),
    actor           text        NOT NULL CHECK (actor IN ('staff_member', 'platform_credential')),
    actor_id        uuid        NOT NULL,
    kernel_key      text        NOT NULL,
    asked_at        timestamptz NOT NULL,
    recorded_at     timestamptz,
    PRIMARY KEY (organization_id, rescoring_id),
    UNIQUE (organization_id, kernel_key),
    FOREIGN KEY (organization_id, examination_id) REFERENCES examinations ON DELETE CASCADE
);

CREATE INDEX rescorings_of_examination ON rescorings (organization_id, examination_id);

CALL provatia_isolate('rescorings');

GRANT SELECT, INSERT, UPDATE (asked_at, recorded_at), DELETE ON rescorings
    TO provatia_platform_organization;
