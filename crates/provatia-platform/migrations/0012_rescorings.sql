-- Rescorings: the versions an examination is rescored with, and what the last
-- of them changed, as the design decision "What a rescoring changed is compared
-- once, as it ends" describes it.

-- Each version the kernel is asked to rescore an examination's delivery with,
-- from before it is asked, with who asks: of an item, or of the examination's
-- test, as the prefix of content_id says; or the item it is asked to annul,
-- without a version. asked_at is when, and last_asked_at when the request was
-- last repeated, as after an answer that was lost. One whose acceptance is
-- known, which its audit record says, has a number: its place among the
-- rescorings of the delivery that the kernel accepted, by which a result names
-- it. It goes on until examinations.rescorings_ended is as great, and is kept
-- as long as its examination: a rescoring the delivery lists and none of them
-- accounts for is one whose answer was lost, and each result says who had it
-- scored anew, and why.
CREATE TABLE rescorings (
    organization_id uuid        NOT NULL,
    rescoring_id    uuid        NOT NULL,
    examination_id  uuid        NOT NULL,
    content_id      text        NOT NULL,
    version         integer     CHECK (version > 0),
    reason          text        NOT NULL CHECK (char_length(reason) BETWEEN 1 AND 500),
    actor           text        NOT NULL CHECK (actor IN ('staff_member', 'platform_credential')),
    actor_id        uuid        NOT NULL,
    kernel_key      text        NOT NULL,
    asked_at        timestamptz NOT NULL,
    last_asked_at   timestamptz NOT NULL DEFAULT clock_timestamp(),
    number          integer     CHECK (number > 0),
    PRIMARY KEY (organization_id, rescoring_id),
    UNIQUE (organization_id, kernel_key),
    FOREIGN KEY (organization_id, examination_id) REFERENCES examinations ON DELETE CASCADE
);

CREATE INDEX rescorings_of_examination ON rescorings (organization_id, examination_id);

-- Whoever releases the results of an examination, or publishes one, is told
-- which of its questions are annulled in another.
CREATE INDEX rescorings_annulled ON rescorings (organization_id, content_id, examination_id)
    WHERE version IS NULL AND number IS NOT NULL;

CALL provatia_isolate('rescorings');

GRANT SELECT, INSERT, UPDATE (last_asked_at, number), DELETE ON rescorings
    TO provatia_platform_organization;

-- What the last rescoring of an examination that ended changed
-- (`specs/platform/rescoring` "What a rescoring changed"): when it was
-- compared, NULL before the first was, the rescorings that ended together, and
-- how many scores and ranks differ, how many results do not pass the test any
-- more, and how many do that did not, with how many of these results have gone
-- from rescoring_changes since, with their entries. held_for names the
-- rescorings asked for since what stood before the first of them was copied to
-- results_before_rescoring, one not carried out among them, and none once
-- nothing is held. to_compare names the outcomes to compare since rescorings
-- ended, until that is done: the cohort scores are computed again first.
CREATE TABLE rescoring_comparisons (
    organization_id  uuid        NOT NULL,
    examination_id   uuid        NOT NULL,
    held_for         uuid[]      NOT NULL,
    to_compare       text[],
    ended_at         timestamptz,
    rescorings       uuid[]      NOT NULL DEFAULT '{}',
    scores_changed   integer     NOT NULL DEFAULT 0 CHECK (scores_changed >= 0),
    ranks_changed    integer     NOT NULL DEFAULT 0 CHECK (ranks_changed >= 0),
    passes_lost      integer     NOT NULL DEFAULT 0 CHECK (passes_lost >= 0),
    passes_gained    integer     NOT NULL DEFAULT 0 CHECK (passes_gained >= 0),
    no_longer_listed integer     NOT NULL DEFAULT 0 CHECK (no_longer_listed >= 0),
    PRIMARY KEY (organization_id, examination_id),
    FOREIGN KEY (organization_id, examination_id) REFERENCES examinations ON DELETE CASCADE
);

CALL provatia_isolate('rescoring_comparisons');

GRANT SELECT, INSERT, DELETE,
      UPDATE (held_for, to_compare, ended_at, rescorings, scores_changed, ranks_changed,
              passes_lost, passes_gained, no_longer_listed)
      ON rescoring_comparisons
    TO provatia_platform_organization;

-- What a result held before the rescorings that have not ended: its numeric
-- outcomes, as entry_attempts keeps them, without a cohort score that was due;
-- awaited_score, whether it awaited one that a rescoring does not give, as by a
-- mark; counted, whether what the kernel held of it counted; and the rank of
-- its entry, where the entry was ranked by it. No key leads from here, or from
-- rescoring_changes, to an entry, as none does from entry_ranks.
CREATE TABLE results_before_rescoring (
    organization_id  uuid    NOT NULL,
    examination_id   uuid    NOT NULL,
    attempt_id       text    NOT NULL,
    entry_id         uuid    NOT NULL,
    numeric_outcomes jsonb   CHECK (jsonb_typeof(numeric_outcomes) = 'object'),
    awaited_score    boolean NOT NULL,
    counted          boolean NOT NULL,
    rank             integer CHECK (rank >= 1),
    PRIMARY KEY (organization_id, examination_id, attempt_id),
    FOREIGN KEY (organization_id, examination_id) REFERENCES rescoring_comparisons ON DELETE CASCADE
);

CREATE INDEX results_before_rescoring_entry ON results_before_rescoring (organization_id, entry_id);

CALL provatia_isolate('results_before_rescoring');

GRANT SELECT, INSERT, DELETE ON results_before_rescoring TO provatia_platform_organization;

-- Each result whose score, or by which the rank of its entry, the last
-- rescoring that ended changed, first those that do not pass the test any more,
-- then those that did not and do, and within each and after them those without a
-- rank before or after, and then from the greatest rise in rank to the greatest
-- fall: the numeric
-- outcomes compared, and the rank, before and after, NULL where it had none.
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
