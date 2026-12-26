-- Marking: the responses to mark that completed attempts create, the marks
-- markers record, the corrections of their scores, and the rescorings of an
-- examination with what they changed, as the design decisions "Marking is
-- blind, by item, with one or two marks" and "What a rescoring changed is
-- compared once, as it ends" describe them.

-- A response to mark: one item of the result of a completed attempt whose
-- outcomes declared externally scored await their scores, in the states of
-- that design decision, with the item's title and, in a test whose order is the
-- same for everyone, its number there. The version of the item whose
-- declarations its scores follow is the kernel's to say, since a rescoring
-- replaces it. One a marker has taken is reserved to them, by kind and
-- identifier, for 30 minutes from reserved_at, and comment_shown is what
-- that marker is told: whether the candidate may read their comment. Those in
-- returned_by have returned it, by identifier, and are given it again only
-- when no other response of the item awaits them. One that is settling has
-- its scores, by its marks and corrections, and the kernel does not hold them
-- yet: from scores_due_at on, the queue sends them.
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
                                    'awaiting_adjudication', 'settling', 'settled')),
    reserved_by     text        CHECK (reserved_by IN ('staff_member', 'platform_credential')),
    reserved_by_id  uuid,
    reserved_at     timestamptz,
    comment_shown   boolean     NOT NULL DEFAULT false,
    returned_by     uuid[]      NOT NULL DEFAULT '{}',
    scores_due_at   timestamptz,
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
      UPDATE (state, reserved_by, reserved_by_id, reserved_at, comment_shown, returned_by,
              scores_due_at)
    ON responses TO provatia_platform_organization;

-- A mark: a marker's value for each outcome of a response, by identifier,
-- each in the JSON binding of QTI values, with an optional comment, and in
-- comment_shown whether its marker was told that the candidate may read it. A
-- marker, a staff member or a platform credential, is named by its kind
-- and its identifier, as an audit record names its actor, and marks a
-- response once. One whose scores the kernel refused holds why in refusal,
-- and counts as none.
CREATE TABLE marks (
    organization_id uuid        NOT NULL,
    mark_id         uuid        NOT NULL,
    response_id     uuid        NOT NULL,
    marker          text        NOT NULL CHECK (marker IN ('staff_member', 'platform_credential')),
    marker_id       uuid        NOT NULL,
    outcome_values  jsonb       NOT NULL,
    comment         text        CHECK (char_length(comment) BETWEEN 1 AND 2000),
    comment_shown   boolean     NOT NULL DEFAULT false,
    recorded_at     timestamptz NOT NULL,
    refusal         text,
    PRIMARY KEY (organization_id, mark_id),
    FOREIGN KEY (organization_id, response_id) REFERENCES responses ON DELETE CASCADE
);

CREATE INDEX marks_response ON marks (organization_id, response_id);
CREATE UNIQUE INDEX marks_marker ON marks (organization_id, response_id, marker, marker_id)
    WHERE refusal IS NULL;

CALL provatia_isolate('marks');

GRANT SELECT, INSERT, UPDATE (refusal) ON marks TO provatia_platform_organization;

-- A correction: a score that replaces the one that the marks of a settled
-- response, or an earlier correction, gave an outcome, in the JSON binding of
-- QTI values, with who gave it, named as a marker is, and why. One whose
-- score the kernel refused says why in refusal, as a mark does.
CREATE TABLE corrections (
    organization_id uuid        NOT NULL,
    correction_id   uuid        NOT NULL,
    response_id     uuid        NOT NULL,
    corrector       text        NOT NULL CHECK (corrector IN ('staff_member', 'platform_credential')),
    corrector_id    uuid        NOT NULL,
    outcome         text        NOT NULL,
    value           jsonb       NOT NULL,
    reason          text        NOT NULL CHECK (char_length(reason) BETWEEN 1 AND 2000),
    recorded_at     timestamptz NOT NULL,
    refusal         text,
    PRIMARY KEY (organization_id, correction_id),
    FOREIGN KEY (organization_id, response_id) REFERENCES responses ON DELETE CASCADE
);

CREATE INDEX corrections_response ON corrections (organization_id, response_id);

CALL provatia_isolate('corrections');

GRANT SELECT, INSERT, UPDATE (refusal) ON corrections TO provatia_platform_organization;

-- Each version the kernel is asked to rescore an examination's delivery with,
-- from before it is asked, with who asks: of an item, or of the examination's
-- test, as the prefix of content_id says; or the item it is asked to annul,
-- with a reason in place of a version. One the kernel accepted has
-- recorded_at, the time its audit record was written, and stays as long as
-- its examination, so that a rescoring the delivery lists and none of them
-- accounts for is one whose answer was lost.
CREATE TABLE rescorings (
    organization_id uuid        NOT NULL,
    rescoring_id    uuid        NOT NULL,
    examination_id  uuid        NOT NULL,
    content_id      text        NOT NULL,
    version         integer     CHECK (version > 0),
    reason          text        CHECK (char_length(reason) BETWEEN 1 AND 500),
    actor           text        NOT NULL CHECK (actor IN ('staff_member', 'platform_credential')),
    actor_id        uuid        NOT NULL,
    kernel_key      text        NOT NULL,
    asked_at        timestamptz NOT NULL,
    recorded_at     timestamptz,
    PRIMARY KEY (organization_id, rescoring_id),
    UNIQUE (organization_id, kernel_key),
    CHECK (num_nonnulls(version, reason) = 1),
    FOREIGN KEY (organization_id, examination_id) REFERENCES examinations ON DELETE CASCADE
);

CREATE INDEX rescorings_of_examination ON rescorings (organization_id, examination_id);

CALL provatia_isolate('rescorings');

GRANT SELECT, INSERT, UPDATE (asked_at, recorded_at), DELETE ON rescorings
    TO provatia_platform_organization;

-- What the last rescoring of an examination that ended changed
-- (`specs/platform/rescoring` "What a rescoring changed"): when it was
-- compared, NULL before the first was, the rescorings that ended together, and
-- how many scores and ranks differ. held_for names the rescorings asked for
-- since what stood before the first of them was copied to
-- results_before_rescoring, one the kernel refused among them, and none once
-- nothing is held. to_compare names the outcomes to compare since rescorings
-- ended, until that is done: the cohort scores are computed again first.
CREATE TABLE rescoring_comparisons (
    organization_id uuid        NOT NULL,
    examination_id  uuid        NOT NULL,
    held_for        uuid[]      NOT NULL,
    to_compare      text[],
    ended_at        timestamptz,
    rescorings      uuid[]      NOT NULL DEFAULT '{}',
    scores_changed  integer     NOT NULL DEFAULT 0 CHECK (scores_changed >= 0),
    ranks_changed   integer     NOT NULL DEFAULT 0 CHECK (ranks_changed >= 0),
    PRIMARY KEY (organization_id, examination_id),
    FOREIGN KEY (organization_id, examination_id) REFERENCES examinations ON DELETE CASCADE
);

CALL provatia_isolate('rescoring_comparisons');

GRANT SELECT, INSERT, DELETE,
      UPDATE (held_for, to_compare, ended_at, rescorings, scores_changed, ranks_changed)
      ON rescoring_comparisons
    TO provatia_platform_organization;

-- What a result held before the rescorings that have not ended: its numeric
-- outcomes, as entry_attempts keeps them, NULL where its processing had
-- stopped, and the rank of its entry, where the entry was ranked by it. No key
-- leads from here, or from rescoring_changes, to an entry, as none does from
-- entry_ranks.
CREATE TABLE results_before_rescoring (
    organization_id  uuid    NOT NULL,
    examination_id   uuid    NOT NULL,
    attempt_id       text    NOT NULL,
    entry_id         uuid    NOT NULL,
    numeric_outcomes jsonb   CHECK (jsonb_typeof(numeric_outcomes) = 'object'),
    rank             integer CHECK (rank >= 1),
    PRIMARY KEY (organization_id, examination_id, attempt_id),
    FOREIGN KEY (organization_id, examination_id) REFERENCES rescoring_comparisons ON DELETE CASCADE
);

CREATE INDEX results_before_rescoring_entry ON results_before_rescoring (organization_id, entry_id);

CALL provatia_isolate('results_before_rescoring');

GRANT SELECT, INSERT, DELETE ON results_before_rescoring TO provatia_platform_organization;

-- Each result whose score, or by which the rank of its entry, the last
-- rescoring that ended changed, from the greatest gain of a rank to the
-- greatest loss: the numeric outcomes compared, and the rank, before and
-- after, NULL where it had none.
CREATE TABLE rescoring_changes (
    organization_id uuid    NOT NULL,
    examination_id  uuid    NOT NULL,
    position        integer NOT NULL CHECK (position >= 1),
    attempt_id      text    NOT NULL,
    entry_id        uuid    NOT NULL,
    scores_before   jsonb   CHECK (jsonb_typeof(scores_before) = 'object'),
    scores_after    jsonb   CHECK (jsonb_typeof(scores_after) = 'object'),
    rank_before     integer CHECK (rank_before >= 1),
    rank_after      integer CHECK (rank_after >= 1),
    PRIMARY KEY (organization_id, examination_id, position),
    FOREIGN KEY (organization_id, examination_id) REFERENCES rescoring_comparisons ON DELETE CASCADE
);

CREATE INDEX rescoring_changes_entry ON rescoring_changes (organization_id, entry_id);

CALL provatia_isolate('rescoring_changes');

GRANT SELECT, INSERT, DELETE ON rescoring_changes TO provatia_platform_organization;
