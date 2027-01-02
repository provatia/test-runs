-- Marking: the responses to mark that completed attempts create, the marks
-- markers record, and the corrections of their scores, as the design decision
-- "Marking is blind, by item, with one or two marks" describes them.

-- A response to mark: one item of the result of a completed attempt whose
-- outcomes declared externally scored await their scores, in the states
-- that `specs/platform/marking` "Responses to mark" draws, with the item's
-- title and, in a test whose order is the same for everyone, its number
-- there. The version of the item whose declarations its scores follow is
-- the kernel's to say, since a rescoring replaces it. One a marker has
-- taken is reserved to them, by kind and identifier, for 30 minutes from
-- reserved_at, comment_shown is what that marker is told: whether the
-- candidate may read their comment, and shown_ranges the range of each
-- outcome, by identifier, as they were shown the response last, in which they
-- give their mark. Those in returned_by have returned it,
-- by identifier, and are given it again only when no other response of the
-- item awaits them. One that is settling has its scores, by its marks and
-- corrections, and the kernel does not hold them yet: from scores_due_at
-- on, the queue sends them. In scored it says whether the kernel holds
-- scores of it, which stand no more once a changed mark has it await
-- adjudication again.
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
    -- Rises, among the responses of an attempt, in the order in which the
    -- candidate was given their items. The identifiers, which a marker reads,
    -- are random, and tell no order.
    place           integer     NOT NULL DEFAULT 1 CHECK (place > 0),
    state           text        NOT NULL DEFAULT 'awaiting_first' CHECK (state IN (
                                    'awaiting_first', 'awaiting_second',
                                    'awaiting_adjudication', 'settling', 'settled')),
    reserved_by     text        CHECK (reserved_by IN ('staff_member', 'platform_credential')),
    reserved_by_id  uuid,
    reserved_at     timestamptz,
    comment_shown   boolean     NOT NULL DEFAULT false,
    shown_ranges    jsonb,
    returned_by     uuid[]      NOT NULL DEFAULT '{}',
    scores_due_at   timestamptz,
    scored          boolean     NOT NULL DEFAULT false,
    PRIMARY KEY (organization_id, response_id),
    UNIQUE (organization_id, attempt_id, item_key),
    FOREIGN KEY (organization_id, examination_id) REFERENCES examinations ON DELETE CASCADE,
    FOREIGN KEY (organization_id, entry_id) REFERENCES entries ON DELETE CASCADE,
    CHECK ((reserved_by IS NULL) = (reserved_by_id IS NULL)),
    CHECK ((reserved_by IS NULL) = (reserved_at IS NULL)),
    CHECK ((state = 'settling') = (scores_due_at IS NOT NULL))
);

-- A marker takes a response of one item in a state, and the progress of an
-- examination counts them.
CREATE INDEX responses_item ON responses (organization_id, examination_id, item_key, state);
-- The examinations with a response that awaits a mark, or the kernel its
-- scores, and their entries.
CREATE INDEX responses_unsettled ON responses (organization_id, examination_id)
    WHERE state <> 'settled';
CREATE INDEX responses_entry ON responses (organization_id, entry_id);
-- The queue looks for those whose scores the kernel is to be sent.
CREATE INDEX responses_scores_due ON responses (organization_id, scores_due_at)
    WHERE scores_due_at IS NOT NULL;

CALL provatia_isolate('responses');

GRANT SELECT, INSERT,
      UPDATE (state, reserved_by, reserved_by_id, reserved_at, comment_shown, shown_ranges,
              returned_by, scores_due_at, scored)
    ON responses TO provatia_platform_organization;

-- A mark: a marker's value for each outcome of a response, by identifier,
-- each in the JSON binding of QTI values, with the range of each in
-- outcome_ranges, as the version of the item had it that the mark was given
-- in, with an optional comment, and in comment_shown whether its marker was
-- told that the candidate may read it. A
-- marker, a staff member or a platform credential, is named by its kind
-- and its identifier, as an audit record names its actor, and has one mark
-- of a response that counts. One that its marker changed stays, with the
-- time another took its place in replaced_at. While the version that scores
-- the response has other ranges, other_ranges holds them, and the mark waits
-- for a version that has its own. Neither counts. One that a third marker was
-- shown, to decide between it and another, is adjudicated, and is changed no
-- more. The examination is that of the response, for the index.
CREATE TABLE marks (
    organization_id uuid        NOT NULL,
    mark_id         uuid        NOT NULL,
    response_id     uuid        NOT NULL,
    examination_id  uuid        NOT NULL,
    marked_by       text        NOT NULL CHECK (marked_by IN ('staff_member', 'platform_credential')),
    marked_by_id    uuid        NOT NULL,
    outcome_values  jsonb       NOT NULL,
    outcome_ranges  jsonb       NOT NULL,
    comment         text        CHECK (char_length(comment) BETWEEN 1 AND 2000),
    comment_shown   boolean     NOT NULL DEFAULT false,
    marked_at       timestamptz NOT NULL,
    replaced_at     timestamptz,
    adjudicated     boolean     NOT NULL DEFAULT false,
    other_ranges    jsonb       CHECK (other_ranges <> outcome_ranges),
    counts          boolean     NOT NULL GENERATED ALWAYS AS
                                    (replaced_at IS NULL AND other_ranges IS NULL) STORED,
    PRIMARY KEY (organization_id, mark_id),
    FOREIGN KEY (organization_id, response_id) REFERENCES responses ON DELETE CASCADE
);

CREATE INDEX marks_response ON marks (organization_id, response_id);
CREATE UNIQUE INDEX marks_marker ON marks (organization_id, response_id, marked_by, marked_by_id)
    WHERE counts;
-- A marker reads the last marks they gave in an examination.
CREATE INDEX marks_last ON marks (organization_id, examination_id, marked_by, marked_by_id, mark_id)
    WHERE counts;

CALL provatia_isolate('marks');

GRANT SELECT, INSERT, UPDATE (replaced_at, adjudicated, other_ranges) ON marks
    TO provatia_platform_organization;

-- A correction: a score that replaces the one that the marks of a settled
-- response, or an earlier correction, gave an outcome, in the JSON binding of
-- QTI values, with who gave it, named as a marker is, and why. It holds the
-- range of each outcome of the response in outcome_ranges and other_ranges, as
-- a mark does, and counts with the marks that it corrects.
CREATE TABLE corrections (
    organization_id uuid        NOT NULL,
    correction_id   uuid        NOT NULL,
    response_id     uuid        NOT NULL,
    corrected_by    text        NOT NULL CHECK (corrected_by IN ('staff_member', 'platform_credential')),
    corrected_by_id uuid        NOT NULL,
    outcome         text        NOT NULL,
    value           jsonb       NOT NULL,
    outcome_ranges  jsonb       NOT NULL,
    reason          text        NOT NULL CHECK (char_length(reason) BETWEEN 1 AND 2000),
    corrected_at    timestamptz NOT NULL,
    other_ranges    jsonb       CHECK (other_ranges <> outcome_ranges),
    PRIMARY KEY (organization_id, correction_id),
    FOREIGN KEY (organization_id, response_id) REFERENCES responses ON DELETE CASCADE
);

CREATE INDEX corrections_response ON corrections (organization_id, response_id);

CALL provatia_isolate('corrections');

GRANT SELECT, INSERT, UPDATE (other_ranges) ON corrections
    TO provatia_platform_organization;

-- A marker whom an administrator chose for an examination, a staff member or
-- a platform credential, named as a mark names one: while an examination has
-- some, its responses are given to them and to administrators alone. One who
-- can mark no more stays, so that the examination is not opened to every
-- marker unseen.
CREATE TABLE examination_markers (
    organization_id uuid NOT NULL,
    examination_id  uuid NOT NULL,
    marker          text NOT NULL CHECK (marker IN ('staff_member', 'platform_credential')),
    marker_id       uuid NOT NULL,
    PRIMARY KEY (organization_id, examination_id, marker_id),
    FOREIGN KEY (organization_id, examination_id) REFERENCES examinations ON DELETE CASCADE
);

-- The examinations a marker was chosen for, which each of their lists asks.
CREATE INDEX examination_markers_marker
    ON examination_markers (organization_id, marker_id, examination_id);

CALL provatia_isolate('examination_markers');

GRANT SELECT, INSERT, DELETE ON examination_markers TO provatia_platform_organization;
