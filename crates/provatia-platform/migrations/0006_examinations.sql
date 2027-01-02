-- Examinations: each examination of an organisation, with its window and
-- what its candidates read after the release; its entries, their access
-- codes, their attempts, and the entry tokens with which a candidate's
-- browser follows one; and what the kernel is asked of its delivery.

-- An examination: one version of a test of the item bank, as the kernel
-- identifies them, offered within its window. It is a draft until it is
-- published, which names the delivery the kernel created for it. Its results
-- are released by staff, or as each attempt is completed, as results_released
-- says; where its candidates read the solutions, solutions_shown says whether
-- they read them from the close, or as each result is released, and is NULL
-- where they read none. end_changes counts the changes of the delivery's end,
-- schedule, and Browser Exam Keys that the assessment platform has recorded, by
-- which a request that asked the kernel for one sees that another was recorded
-- meanwhile. One marker marks each of its responses, or two do, as markers
-- says, and then two marks no further apart than tolerance give the score
-- resolution names. Its attempts start with context_values, the JSON text of an
-- object that holds the value of each context variable it states, as text,
-- since jsonb writes a number in digits alone, whatever its exponent.
-- cohort_scores holds the cohort scores it states (`cohort_scoring`), and rank
-- the outcomes it ranks its entries by and whether its candidates read their
-- rank, as the API writes it, NULL where it ranks none. admission says who
-- admits its entries: an invigilator, or the acceptance of the access code
-- itself, and device_check what its candidates check before Start: nothing,
-- their sound, or their sound and microphone. end_waits_for_answers says
-- whether a candidate's end waits until every question is answered, and
-- time_warning_minutes how many minutes before the end of a time limit a
-- candidate is warned, and break_minutes how long the breaks of one attempt may
-- take together, NULL for no limit, which its delivery is created with;
-- part_schedule holds when each test part of its test opens and closes, as the
-- API writes it, an empty array for none, which its delivery is created with
-- and changed to until an attempt starts; rooms holds the rooms it names, each
-- with hours of its own or none, as a request gives them, and has_rooms whether
-- one of its entries has a room, named here or not, as the triggers on entries
-- keep it. Its candidates start only with its start code (`start_codes`) where
-- it states start_code_minutes, the minutes after which the code changes.
-- offered_supports is the PNP document of the supports it offers every
-- candidate as options, which each attempt starts with beside the candidate
-- record's own (`examinations/supports.rs`), or NULL. suspended_at is since
-- when an invigilator has suspended every attempt, NULL once they are resumed:
-- until then no candidate starts one, and its admission does not end
-- (`provatia_admission_end`). intervened_at holds when the last request of
-- each kind over many attempts began, such as under "suspension" for every
-- attempt and under "suspension:Lab 2" for those of that room, by which the
-- later of two decides (`invigilation::interventions`). Where
-- candidates_may_cancel, the candidate of each completed attempt keeps or
-- cancels its result until the close. Its score board is public while
-- score_board holds, which the directory finds by the examination's identifier
-- alone. Where score_reports holds, each final result it releases is issued as
-- a score report (`score_reports`), and where marker_comments_shown its
-- candidates read the comments whose markers were told so (`marking::marks`).
-- An examination taken in Safe Exam Browser lists, by its publication, the
-- Browser Exam Keys of the versions of the browser its candidates run, in
-- lower-case hexadecimal; its publication writes its configuration and the
-- configuration's Config Key, which its delivery holds. A browser computes its
-- key from the configuration, so keys_config_key is the Config Key of the one
-- that staff had downloaded last as they listed the keys, and
-- downloaded_config_key that of the one they have downloaded last since.
-- scored_test_version is the later version of its test whose scoring gives its
-- results, once a rescoring with it has ended. closed_at is when it was
-- closed, and last_released_at when one of its results was released last
-- since.
CREATE TABLE examinations (
    organization_id uuid        NOT NULL REFERENCES organizations (organization_id) ON DELETE CASCADE,
    examination_id  uuid        NOT NULL,
    title           text        NOT NULL CHECK (char_length(title) BETWEEN 1 AND 200),
    test_id         text        NOT NULL,
    test_version    integer     NOT NULL CHECK (test_version >= 1),
    opens_at        timestamptz NOT NULL,
    closes_at       timestamptz NOT NULL CHECK (closes_at > opens_at),
    ends_at         timestamptz CHECK (ends_at >= closes_at),
    attempt_limit   integer     NOT NULL CHECK (attempt_limit BETWEEN 1 AND 10),
    markers         integer     NOT NULL CHECK (markers IN (1, 2)),
    tolerance       double precision CHECK (tolerance >= 0),
    resolution      text        CHECK (resolution IN ('higher', 'mean')),
    candidates_read text        NOT NULL CHECK (candidates_read IN (
                                    'nothing', 'score', 'score_and_responses',
                                    'score_responses_and_solutions')),
    admission       text        NOT NULL DEFAULT 'invigilator'
                                CHECK (admission IN ('invigilator', 'automatic')),
    device_check    text        NOT NULL DEFAULT 'none'
                                CHECK (device_check IN ('none', 'sound', 'sound_and_microphone')),
    end_waits_for_answers boolean NOT NULL DEFAULT false,
    break_minutes   integer     CHECK (break_minutes BETWEEN 0 AND 1440),
    start_code_minutes integer CHECK (start_code_minutes BETWEEN 5 AND 120),
    part_schedule   jsonb       NOT NULL DEFAULT '[]' CHECK (jsonb_typeof(part_schedule) = 'array'),
    rooms           jsonb       NOT NULL DEFAULT '[]' CHECK (jsonb_typeof(rooms) = 'array'),
    time_warning_minutes integer NOT NULL DEFAULT 5
                         CHECK (time_warning_minutes BETWEEN 1 AND 60),
    offered_supports text  CHECK (octet_length(offered_supports) <= 8192),
    results_released text       NOT NULL DEFAULT 'by_staff'
                                CHECK (results_released IN ('by_staff', 'at_completion')),
    solutions_shown text        CHECK (solutions_shown IN ('at_close', 'at_completion')),
    candidates_may_cancel boolean NOT NULL DEFAULT false,
    state           text        NOT NULL DEFAULT 'draft'
                                CHECK (state IN ('draft', 'published', 'closed')),
    delivery_id     text,
    end_changes     integer     NOT NULL DEFAULT 0,
    rescorings_ended integer    CHECK (rescorings_ended >= 0),
    scored_test_version integer CHECK (scored_test_version > 0),
    suspended_at    timestamptz,
    intervened_at   jsonb       NOT NULL DEFAULT '{}' CHECK (jsonb_typeof(intervened_at) = 'object'),
    has_rooms       boolean     NOT NULL DEFAULT false,
    context_values  text        NOT NULL,
    cohort_scores   jsonb       NOT NULL DEFAULT '[]' CHECK (jsonb_typeof(cohort_scores) = 'array'),
    rank            jsonb       CHECK (jsonb_typeof(rank) = 'object'),
    score_board     boolean     NOT NULL DEFAULT false,
    score_reports   boolean     NOT NULL DEFAULT false,
    marker_comments_shown boolean NOT NULL DEFAULT false,
    safe_exam_browser boolean   NOT NULL DEFAULT false,
    browser_exam_keys text[]    NOT NULL DEFAULT '{}'
                    CHECK (cardinality(browser_exam_keys) <= 20
                           AND array_to_string(browser_exam_keys, ' ')
                               ~ '^([0-9a-f]{64}( [0-9a-f]{64})*)?$'),
    safe_exam_browser_configuration bytea CHECK (octet_length(safe_exam_browser_configuration) <= 16384),
    safe_exam_browser_config_key text CHECK (safe_exam_browser_config_key ~ '^[0-9a-f]{64}$'),
    downloaded_config_key text  CHECK (downloaded_config_key ~ '^[0-9a-f]{64}$'),
    keys_config_key text        CHECK (keys_config_key ~ '^[0-9a-f]{64}$'),
    closed_at       timestamptz,
    last_released_at timestamptz,
    created_at      timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (organization_id, examination_id),
    CHECK ((state = 'draft') = (delivery_id IS NULL)),
    CHECK ((markers = 2) = (tolerance IS NOT NULL) AND (markers = 2) = (resolution IS NOT NULL)),
    CHECK ((candidates_read = 'score_responses_and_solutions') = (solutions_shown IS NOT NULL)),
    CHECK (NOT candidates_may_cancel OR candidates_read <> 'nothing'),
    CHECK (NOT score_reports OR candidates_read <> 'nothing'),
    CHECK (NOT marker_comments_shown OR candidates_read <> 'nothing'),
    CHECK (safe_exam_browser OR cardinality(browser_exam_keys) = 0),
    CHECK (state = 'draft' OR NOT safe_exam_browser OR cardinality(browser_exam_keys) > 0),
    CHECK (NOT safe_exam_browser OR admission = 'invigilator'),
    CHECK ((safe_exam_browser_configuration IS NULL) = (safe_exam_browser_config_key IS NULL)),
    CHECK (safe_exam_browser OR safe_exam_browser_config_key IS NULL)
);

-- An event of the kernel names a delivery, and the events of each page are
-- looked up by theirs. The examinations in a state are listed in order of
-- identifier, and the queue looks through the published ones for those whose
-- admission ends. The examinations that offer a test are counted by it, and
-- listed in order of identifier. The queue takes those closed first, whose
-- retention passes first.
CREATE UNIQUE INDEX examinations_delivery ON examinations (organization_id, delivery_id);
CREATE INDEX examinations_state ON examinations (organization_id, state, examination_id);
CREATE INDEX examinations_test ON examinations (organization_id, test_id, examination_id);
CREATE INDEX examinations_closed ON examinations (organization_id, closed_at, examination_id)
    WHERE closed_at IS NOT NULL;

CALL provatia_isolate('examinations');

-- When the admission of an examination, or of a room of it, ends that closes at
-- `closes_at`, by the hours it holds: then, or, suspended since `suspended_at`,
-- before it closed, 24 hours later and by the time the examination ends, as
-- `Window::held_since` has it for one that is read.
CREATE FUNCTION provatia_admission_end(
    closes_at timestamptz, ends_at timestamptz, suspended_at timestamptz
) RETURNS timestamptz
    LANGUAGE sql STABLE
    RETURN CASE WHEN suspended_at <= closes_at
                THEN least(closes_at + interval '24 hours', ends_at)
                ELSE closes_at END;

-- An examination that is deleted while rows of it are left, in whose name, and
-- whether its retention had passed, so that the candidate records it leaves
-- go too. No statement of the organisation finds the examination from then
-- on, which the queue deletes last, after its entries
-- (`examinations/deletion.rs`).
CREATE TABLE examination_deletions (
    organization_id uuid    NOT NULL,
    examination_id  uuid    NOT NULL,
    expired         boolean NOT NULL,
    actor           text    NOT NULL CHECK (actor IN ('staff_member', 'platform_credential')),
    actor_id        uuid    NOT NULL,
    PRIMARY KEY (organization_id, examination_id),
    FOREIGN KEY (organization_id, examination_id) REFERENCES examinations ON DELETE CASCADE
);

CALL provatia_isolate('examination_deletions');

GRANT SELECT, INSERT, DELETE ON examination_deletions TO provatia_platform_organization;

-- An array, which a statement reads once, however many examinations it reads.
CREATE POLICY not_deleted ON examinations AS RESTRICTIVE TO provatia_platform_organization
    USING (examination_id <> ALL (ARRAY(SELECT examination_id FROM examination_deletions)));

-- A score board names no organisation, so the directory role finds the
-- organisation of an examination whose board is on, and reads nothing else
-- of it.
CREATE POLICY score_board_lookup ON examinations FOR SELECT TO provatia_platform_directory
    USING (score_board);
GRANT SELECT (organization_id, examination_id, score_board) ON examinations
    TO provatia_platform_directory;

GRANT SELECT, INSERT, DELETE,
      UPDATE (title, test_id, test_version, opens_at, closes_at, ends_at, attempt_limit,
              markers, tolerance, resolution, candidates_read, admission, end_waits_for_answers,
              time_warning_minutes, offered_supports, results_released, solutions_shown,
              candidates_may_cancel, state, delivery_id, end_changes, rescorings_ended,
              scored_test_version, suspended_at, intervened_at, has_rooms, context_values,
              cohort_scores, rank, score_board, score_reports, marker_comments_shown,
              break_minutes, part_schedule, rooms, device_check, safe_exam_browser,
              browser_exam_keys, safe_exam_browser_configuration, safe_exam_browser_config_key,
              downloaded_config_key, keys_config_key, start_code_minutes, closed_at,
              last_released_at)
    ON examinations TO provatia_platform_organization;

-- The QTI identifier of each item the test version of a published or a
-- closed examination pins, written with its publication from the
-- description of that version, which never changes, as its test version
-- does not once it is published. An examination read alone finds through
-- the identifiers of its own items the other examinations that can present
-- them, reading no row of an item it does not share.
CREATE TABLE examination_items (
    organization_id uuid NOT NULL,
    examination_id  uuid NOT NULL,
    qti_identifier  text NOT NULL,
    PRIMARY KEY (organization_id, examination_id, qti_identifier),
    FOREIGN KEY (organization_id, examination_id) REFERENCES examinations ON DELETE CASCADE
);

CREATE INDEX examination_items_item ON examination_items (organization_id, qti_identifier, examination_id);

CALL provatia_isolate('examination_items');

GRANT SELECT, INSERT ON examination_items TO provatia_platform_organization;

-- An entry: one candidate record placed in one examination, at most once. Its
-- access code is sealed under the key of PROVATIA_PLATFORM_SECRET_KEY, so that
-- it can be printed again, and kept as a digest keyed by that key too, by which
-- the entry page finds the entry: an access code has 60 bits, few enough that
-- an unkeyed digest of each would be reversed by trying every code. No two
-- entries of the installation have one code. attempt_id is the attempt in the
-- kernel its candidate last started. Its results were released at released_at
-- by released_by, after which its candidate reads what the examination lets
-- candidates read; a release is never withdrawn. The assessment platform, which
-- no identifier names, releases an entry of an examination whose results are
-- released as each attempt is completed. From held_at on, held_by holds them
-- back, for hold_reason where they gave one, so that no release takes them but
-- one that names the entry; the four columns stay after it. A published examination gives each
-- entry its number, drawn at random from 1 to 999,999 with its access code and
-- never changed, by which a page that names no candidate shows the entry. Its
-- attempts start with context_values, as the examination's are written, in the
-- place of the examination's value of each variable it names, and with the
-- whole seconds additional_seconds adds to each timed unit it names, by the
-- unit's identifier. A start that has read them holds them while starting_until
-- stands, so that no change of them is lost: until that time it waits for the
-- kernel's answer, and past it has none, so that a change first asks the kernel
-- whether it started the attempt. It holds in outcomes the scores that come
-- from elsewhere, as that of an earlier stage, by the test outcome's
-- identifier, each with who gave it and why; from outcomes_due_at on, the queue
-- sends them to the kernel for its completed attempts. From
-- cohort_scores_due_at on, the queue computes its own cohort scores by the
-- scale that stands: infinity while they wait for a mark, for a score from
-- elsewhere, or for its reinstatement, and once a computation was refused for
-- it. cohort_score_bounded says that one of those written lay beyond a bound of
-- its outcome, which it holds instead. Its candidate sits in room, as staff
-- name it, or in none; an examination one of whose entries has a room binds an
-- invigilator or a coordinator who is not an administrator to the entries their
-- assignments cover.
CREATE TABLE entries (
    organization_id     uuid        NOT NULL,
    entry_id            uuid        NOT NULL,
    examination_id      uuid        NOT NULL,
    candidate_record_id uuid        NOT NULL,
    state               text        NOT NULL DEFAULT 'absent' CHECK (state IN (
                                        'absent', 'waiting', 'admitted', 'refused',
                                        'completed', 'withdrawn')),
    access_code         bytea,
    access_code_digest  bytea       UNIQUE,
    attempt_id          text,
    released_at         timestamptz,
    released_by         text        CHECK (released_by IN (
                                        'staff_member', 'platform_credential',
                                        'assessment_platform')),
    released_by_id      uuid,
    held_at             timestamptz,
    held_by             text        CHECK (held_by IN ('staff_member', 'platform_credential')),
    held_by_id          uuid,
    hold_reason         text        CHECK (char_length(hold_reason) BETWEEN 1 AND 500),
    context_values      text        NOT NULL DEFAULT '{}',
    additional_seconds  jsonb       NOT NULL DEFAULT '{}'
                                    CHECK (jsonb_typeof(additional_seconds) = 'object'),
    outcomes            jsonb       NOT NULL DEFAULT '{}' CHECK (jsonb_typeof(outcomes) = 'object'),
    outcomes_due_at     timestamptz,
    cohort_scores_due_at timestamptz,
    cohort_score_bounded boolean    NOT NULL DEFAULT false,
    starting_until      timestamptz,
    number              integer     CHECK (number BETWEEN 1 AND 999999),
    room                text        CHECK (char_length(room) BETWEEN 1 AND 100),
    created_at          timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (organization_id, entry_id),
    UNIQUE (organization_id, examination_id, candidate_record_id),
    FOREIGN KEY (organization_id, examination_id) REFERENCES examinations ON DELETE CASCADE,
    FOREIGN KEY (organization_id, candidate_record_id) REFERENCES candidate_records ON DELETE CASCADE,
    UNIQUE (organization_id, examination_id, number),
    CHECK ((access_code IS NULL) = (access_code_digest IS NULL)),
    CHECK ((released_at IS NULL) = (released_by IS NULL)),
    CHECK ((released_by = 'assessment_platform') = (released_by_id IS NULL)),
    CHECK (num_nulls(held_at, held_by, held_by_id) IN (0, 3)),
    CHECK (hold_reason IS NULL OR held_at IS NOT NULL)
);

-- The pages of an examination's entries, in order of identifier.
CREATE INDEX entries_examination ON entries (organization_id, examination_id, entry_id);
-- The pages of those in one state, as an observation of the examination
-- lists those who stand so.
CREATE INDEX entries_state ON entries (organization_id, examination_id, state, entry_id);
CREATE INDEX entries_candidate_record ON entries (organization_id, candidate_record_id);
-- The rooms of an examination, and the entries of one.
CREATE INDEX entries_room ON entries (organization_id, examination_id, room, candidate_record_id)
    WHERE room IS NOT NULL;
-- The entries of an examination that await an admission or a release.
CREATE INDEX entries_awaiting ON entries (organization_id, examination_id)
    WHERE state = 'waiting' OR state = 'completed' AND released_at IS NULL;
-- The first release of an examination, which fixes some of its settings.
CREATE INDEX entries_released ON entries (organization_id, examination_id, released_at)
    WHERE released_at IS NOT NULL;

-- The queue looks for the entries whose scores from elsewhere the kernel is
-- to be sent.
CREATE INDEX entries_outcomes_due ON entries (organization_id, outcomes_due_at)
    WHERE outcomes_due_at IS NOT NULL;
-- And for those whose own cohort scores are to be computed.
CREATE INDEX entries_cohort_scores_due
    ON entries (organization_id, examination_id, cohort_scores_due_at)
    WHERE cohort_scores_due_at IS NOT NULL;
-- How many of an examination hold a bound in the place of a cohort score.
CREATE INDEX entries_cohort_score_bounded ON entries (organization_id, examination_id)
    WHERE cohort_score_bounded;

CALL provatia_isolate('entries');

GRANT SELECT, INSERT, DELETE,
      UPDATE (state, access_code, access_code_digest, attempt_id, released_at, released_by,
              released_by_id, held_at, held_by, held_by_id, hold_reason, context_values,
              additional_seconds, outcomes, outcomes_due_at, cohort_scores_due_at,
              cohort_score_bounded, starting_until, number, room)
    ON entries TO provatia_platform_organization;

-- An assignment of a staff member to an examination, or to one room of it,
-- which an administrator gives, or the creation of the examination: in an
-- examination one of whose entries has a room, an invigilator or a
-- coordinator who is not an administrator acts on and reads the entries
-- their assignments cover alone. An empty room stands for the whole
-- examination.
CREATE TABLE staff_assignments (
    organization_id uuid NOT NULL,
    staff_member_id uuid NOT NULL,
    examination_id  uuid NOT NULL,
    room            text NOT NULL CHECK (char_length(room) <= 100),
    PRIMARY KEY (organization_id, staff_member_id, examination_id, room),
    FOREIGN KEY (organization_id, staff_member_id) REFERENCES staff_members ON DELETE CASCADE,
    FOREIGN KEY (organization_id, examination_id) REFERENCES examinations ON DELETE CASCADE
);

CREATE INDEX staff_assignments_examination ON staff_assignments (organization_id, examination_id);

CALL provatia_isolate('staff_assignments');

GRANT SELECT, INSERT, DELETE ON staff_assignments TO provatia_platform_organization;

-- Keeps has_rooms of the examinations, and bound of the candidate records,
-- whose entries a statement adds, removes, or gives another room: an
-- examination has rooms while one of its entries has one, and a record is
-- bound while it has entries and each is in an examination with rooms. What
-- they are worked out from is locked first, the examinations and then the
-- records, each in the order of their identifiers: of two changes at once
-- the later waits, and its next statement sees the earlier. An entry the
-- directory role deletes goes with its organisation, records and all.
CREATE FUNCTION provatia_bind_records() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
    DECLARE
        records uuid[];
        examined uuid[];
    BEGIN
        IF current_user = 'provatia_platform_directory' THEN
            RETURN NULL;
        END IF;
        CASE TG_OP
            WHEN 'INSERT' THEN
                SELECT array_agg(candidate_record_id), array_agg(DISTINCT examination_id)
                INTO records, examined
                FROM after;
            WHEN 'DELETE' THEN
                SELECT array_agg(candidate_record_id), array_agg(DISTINCT examination_id)
                INTO records, examined
                FROM before;
            ELSE
                -- No join: its plan, made for the one entry that a session
                -- changed first and kept, would pair each of many with each.
                SELECT array_agg(candidate_record_id), array_agg(DISTINCT examination_id)
                INTO records, examined
                FROM (SELECT candidate_record_id, examination_id, room FROM after
                      EXCEPT SELECT candidate_record_id, examination_id, room FROM before) AS moved;
        END CASE;
        IF records IS NULL THEN
            RETURN NULL;
        END IF;
        PERFORM FROM examinations WHERE examination_id = ANY(examined)
        ORDER BY examination_id FOR NO KEY UPDATE;
        -- Where the rooms of an examination began or ended, so did what binds
        -- each of its records.
        WITH turned AS (
            UPDATE examinations AS examination SET has_rooms = NOT has_rooms
            WHERE examination_id = ANY(examined)
              AND has_rooms <> EXISTS (SELECT FROM entries AS entry
                                       WHERE entry.examination_id = examination.examination_id
                                         AND entry.room IS NOT NULL)
            RETURNING examination_id)
        SELECT records || array_agg(candidate_record_id) INTO records
        FROM entries JOIN turned USING (examination_id);
        PERFORM FROM candidate_records WHERE candidate_record_id = ANY(records)
        ORDER BY candidate_record_id FOR NO KEY UPDATE;
        UPDATE candidate_records AS record SET bound = NOT bound
        WHERE candidate_record_id = ANY(records)
          AND bound <> coalesce((SELECT bool_and(has_rooms)
                                 FROM entries JOIN examinations USING (examination_id)
                                 WHERE entries.candidate_record_id = record.candidate_record_id),
                                false);
        RETURN NULL;
    END
    $$;

CREATE TRIGGER bind_added AFTER INSERT ON entries
    REFERENCING NEW TABLE AS after
    FOR EACH STATEMENT EXECUTE FUNCTION provatia_bind_records();
CREATE TRIGGER bind_removed AFTER DELETE ON entries
    REFERENCING OLD TABLE AS before
    FOR EACH STATEMENT EXECUTE FUNCTION provatia_bind_records();
CREATE TRIGGER bind_moved AFTER UPDATE ON entries
    REFERENCING OLD TABLE AS before NEW TABLE AS after
    FOR EACH STATEMENT EXECUTE FUNCTION provatia_bind_records();

-- An access code names no organisation, so the directory role finds the
-- entry of a code's digest, and reads nothing else of it.
CREATE POLICY access_code_lookup ON entries FOR SELECT TO provatia_platform_directory
    USING (true);
GRANT SELECT (organization_id, entry_id, access_code_digest) ON entries
    TO provatia_platform_directory;

-- The examinations of an organisation with an entry waiting are listed a page
-- at a time through this index, and by the room of the entry for whoever is
-- assigned to rooms.
CREATE INDEX entries_waiting ON entries (organization_id, examination_id, room)
    WHERE state = 'waiting';
-- Marking leaves out the responses of an entry that is withdrawn.
CREATE INDEX entries_withdrawn ON entries (organization_id, entry_id) WHERE state = 'withdrawn';

-- The move of an entry to another examination, with its reason, as a
-- candidate taken ill is moved to a make-up examination: the entry withdrawn,
-- the entry of the same candidate record added to the other examination, and
-- the attempt that the move completed, if one was open. It is of the entry
-- moved: it names the examination and its title as they were at the move, and
-- outlives the entry added, whose deletion leaves to_entry_id null and lets
-- the entry be moved again. No role changes one.
CREATE TABLE entry_moves (
    organization_id uuid        NOT NULL,
    entry_id        uuid        NOT NULL,
    to_entry_id     uuid,
    to_examination_id uuid      NOT NULL,
    to_title        text        NOT NULL,
    reason          text        NOT NULL CHECK (char_length(reason) BETWEEN 1 AND 500),
    completed_attempt_id text,
    actor           text        NOT NULL CHECK (actor IN ('staff_member', 'platform_credential')),
    actor_id        uuid        NOT NULL,
    moved_at        timestamptz NOT NULL,
    PRIMARY KEY (organization_id, entry_id, moved_at),
    UNIQUE (organization_id, to_entry_id),
    FOREIGN KEY (organization_id, entry_id) REFERENCES entries ON DELETE CASCADE,
    FOREIGN KEY (organization_id, to_entry_id) REFERENCES entries (organization_id, entry_id)
        ON DELETE SET NULL (to_entry_id)
);

CALL provatia_isolate('entry_moves');

GRANT SELECT, INSERT ON entry_moves TO provatia_platform_organization;

-- What a request made of an entry, withdrawn or reinstated, by which event,
-- and the reason it gave, which one after the close always has. A move that
-- withdraws its entry is a row of entry_moves alone.
CREATE TABLE entry_withdrawals (
    organization_id uuid        NOT NULL,
    entry_id        uuid        NOT NULL,
    event_type      text        NOT NULL
                                CHECK (event_type IN ('entry.withdrawn', 'entry.reinstated')),
    reason          text        CHECK (char_length(reason) BETWEEN 1 AND 500),
    actor           text        NOT NULL CHECK (actor IN ('staff_member', 'platform_credential')),
    actor_id        uuid        NOT NULL,
    occurred_at     timestamptz NOT NULL,
    PRIMARY KEY (organization_id, entry_id, occurred_at),
    FOREIGN KEY (organization_id, entry_id) REFERENCES entries ON DELETE CASCADE
);

CALL provatia_isolate('entry_withdrawals');

GRANT SELECT, INSERT ON entry_withdrawals TO provatia_platform_organization;

-- A score from elsewhere that a request gave an entry, or the entry from which
-- it was taken along, in the JSON binding of QTI values, with who gave it and
-- why, if the request said so. The last of an outcome is the one that the entry
-- holds, until a cohort score stands for it. taken_along_from is the title, as
-- it was then, of the examination of the entry from which it was taken along.
CREATE TABLE entry_scores (
    organization_id uuid        NOT NULL,
    entry_id        uuid        NOT NULL,
    outcome         text        NOT NULL,
    value           jsonb       NOT NULL,
    given_by        text        NOT NULL,
    reason          text        CHECK (char_length(reason) BETWEEN 1 AND 2000),
    given_at        timestamptz NOT NULL,
    taken_along_from text,
    PRIMARY KEY (organization_id, entry_id, outcome, given_at),
    FOREIGN KEY (organization_id, entry_id) REFERENCES entries ON DELETE CASCADE
);

CALL provatia_isolate('entry_scores');

GRANT SELECT, INSERT ON entry_scores TO provatia_platform_organization;

-- An attempt an entry's candidate started. An event of the kernel names the
-- attempt, by which its entry is found, whichever attempt the entry's candidate
-- started since. started_at is when the kernel started it, by whose order the
-- entry's attempts are numbered, and grants_breaks whether the PNP document it
-- was started with grants its candidate breaks, which are read from the kernel
-- as it is completed. admitted_at is when the assessment platform recorded it.
-- It is open while completed_at is NULL, which the kernel's event that it is
-- completed sets to the moment it completed, and a move of its entry to its own
-- time. finalized_at is when its result was first read as final since it last
-- was not, and is NULL while it is not. attempt_end is how it ended, as the
-- kernel says, where a termination may be the close of its examination, and as
-- of the end of its examination for a move of its entry; NULL until then, and
-- where the kernel deleted the event before it was read. chosen is what its
-- candidate did with its result where the examination offers the choice: a
-- cancelled one is not released. cancelled_values holds the values it was
-- cancelled on, those of numeric_outcomes that are its scores and awaited
-- nothing: where it holds others since, it may be kept after all.
-- numeric_outcomes holds the value of each test outcome of its result that
-- awaits nothing and is a number, or a boolean as 1 or 0, by identifier, as of
-- the result's revision result_revision, so that a rank is computed without the
-- kernel. A release waits for the score of each test outcome of
-- awaiting_outcomes, as of that revision, and for a rescoring where
-- processing_stopped: the kernel stopped the processing of an item, or of the
-- test, at the bound on its work, or could not read an answer that the test
-- scores. sections_cut_short names the sections that a failure of their CAT
-- engine ended early, and silences the times in which nothing was heard of its
-- candidate, as the kernel's event that it is completed gives them, both of
-- which the report of the examination lists. scores_left says that a rescoring
-- left a score as it was, that of an item it could not score again or one that
-- a CAT engine computed, and skipped that the last rescoring could not use what
-- the kernel stores of the attempt, which kept its result. outcomes_digest is
-- the SHA-256 digest of every outcome of the test and of its items as of that
-- revision, and told_digest that of the outcomes with which the event log last
-- said that the result is final; NULL where it never did, or has said since
-- that the result changed and is final no more.
CREATE TABLE entry_attempts (
    organization_id uuid        NOT NULL,
    attempt_id      text        NOT NULL,
    entry_id        uuid        NOT NULL,
    started_at      timestamptz NOT NULL,
    grants_breaks   boolean     NOT NULL DEFAULT false,
    admitted_at     timestamptz NOT NULL DEFAULT now(),
    completed_at    timestamptz,
    attempt_end     text        CHECK (attempt_end IN ('ended', 'time_limit_elapsed',
                                                       'terminated', 'delivery_ended',
                                                       'section_ended', 'section_cut_short')),
    finalized_at    timestamptz,
    chosen          text        CHECK (chosen IN ('kept', 'cancelled')),
    cancelled_values jsonb      CHECK (jsonb_typeof(cancelled_values) = 'object'),
    result_revision integer     CHECK (result_revision >= 1),
    numeric_outcomes jsonb      CHECK (jsonb_typeof(numeric_outcomes) = 'object'),
    awaiting_outcomes text[]    NOT NULL DEFAULT '{}',
    processing_stopped boolean  NOT NULL DEFAULT false,
    scores_left     boolean     NOT NULL DEFAULT false,
    skipped         boolean     NOT NULL DEFAULT false,
    sections_cut_short text[]   NOT NULL DEFAULT '{}',
    silences        jsonb       CHECK (jsonb_typeof(silences) = 'array'),
    not_rescored    boolean     NOT NULL GENERATED ALWAYS AS (scores_left OR skipped) STORED,
    outcomes_digest bytea,
    told_digest     bytea,
    PRIMARY KEY (organization_id, attempt_id),
    FOREIGN KEY (organization_id, entry_id) REFERENCES entries ON DELETE CASCADE,
    CHECK (chosen IS NULL OR completed_at IS NOT NULL),
    CHECK (cancelled_values IS NULL OR chosen = 'cancelled'),
    CHECK ((result_revision IS NULL) = (numeric_outcomes IS NULL)),
    CHECK ((result_revision IS NULL) = (outcomes_digest IS NULL)),
    CHECK (attempt_end IS NULL OR completed_at IS NOT NULL)
);

CREATE INDEX entry_attempts_entry ON entry_attempts (organization_id, entry_id);
-- Marking leaves out the responses of a result that its candidate cancelled.
CREATE INDEX entry_attempts_cancelled ON entry_attempts (organization_id, attempt_id)
    WHERE chosen = 'cancelled';

CALL provatia_isolate('entry_attempts');

GRANT SELECT, INSERT,
      UPDATE (completed_at, attempt_end, finalized_at, chosen, cancelled_values,
              result_revision, numeric_outcomes, awaiting_outcomes, processing_stopped, scores_left, skipped,
              sections_cut_short, outcomes_digest, told_digest, silences)
    ON entry_attempts TO provatia_platform_organization;

-- The ranks of an examination that states a rank (`specs/platform/ranks`
-- "Rank"): how many of its entries are ranked and how many are still to be,
-- and the rank of each, by the attempt it is ranked by; where the rank states a
-- cut ("Cut by rank"), whether each is within it and how many are, NULL
-- otherwise. They were computed at computed_at, NULL before the first time; a
-- change of what they depend on sets due_at, when the queue computes them
-- again, which the computation clears (`results/ranks.rs`). final_ranks holds
-- what each entry had when the ranks were last final ("Final rank"), and since
-- when that is another than the final one before it, NULL while it is the
-- first. No key leads from entry_ranks or final_ranks to an entry, whose
-- deletion would lock rows a computation writes; the next one leaves the entry
-- out. erased holds of each entry whose candidate was erased while it was
-- ranked ("Erased candidates in a rank") an object of the scores that the rank
-- compares and, where it is true, the outcome of eligibility of its cut, by
-- outcome, in the order of their values, and nothing that tells whose they are;
-- they are counted in ranked and within_cut.
CREATE TABLE rankings (
    organization_id uuid        NOT NULL,
    examination_id  uuid        NOT NULL,
    ranked          integer     NOT NULL CHECK (ranked >= 0),
    to_rank         integer     NOT NULL DEFAULT 0 CHECK (to_rank >= 0),
    is_final        boolean     NOT NULL DEFAULT false,
    within_cut      integer     CHECK (within_cut BETWEEN 0 AND ranked),
    erased          jsonb       NOT NULL DEFAULT '[]',
    due_at          timestamptz,
    computed_at     timestamptz,
    PRIMARY KEY (organization_id, examination_id),
    CHECK (NOT is_final OR to_rank = 0),
    FOREIGN KEY (organization_id, examination_id) REFERENCES examinations ON DELETE CASCADE
);

-- The queue looks for the ranks due.
CREATE INDEX rankings_due ON rankings (organization_id, due_at) WHERE due_at IS NOT NULL;

CALL provatia_isolate('rankings');

GRANT SELECT, INSERT, DELETE,
      UPDATE (ranked, to_rank, is_final, within_cut, erased, due_at, computed_at) ON rankings
    TO provatia_platform_organization;

CREATE TABLE entry_ranks (
    organization_id uuid    NOT NULL,
    entry_id        uuid    NOT NULL,
    examination_id  uuid    NOT NULL,
    attempt_id      text    NOT NULL,
    rank            integer NOT NULL CHECK (rank >= 1),
    within_cut      boolean,
    -- What of the result the rank was computed from.
    basis           text    NOT NULL,
    PRIMARY KEY (organization_id, entry_id),
    FOREIGN KEY (organization_id, examination_id) REFERENCES rankings ON DELETE CASCADE
);

CREATE INDEX entry_ranks_examination ON entry_ranks (organization_id, examination_id);

CALL provatia_isolate('entry_ranks');

GRANT SELECT, INSERT, DELETE, UPDATE (attempt_id, rank, within_cut, basis) ON entry_ranks
    TO provatia_platform_organization;

CREATE TABLE final_ranks (
    organization_id uuid        NOT NULL,
    entry_id        uuid        NOT NULL,
    examination_id  uuid        NOT NULL,
    rank            integer     NOT NULL CHECK (rank >= 1),
    within_cut      boolean,
    changed_at      timestamptz,
    PRIMARY KEY (organization_id, entry_id),
    FOREIGN KEY (organization_id, examination_id) REFERENCES rankings ON DELETE CASCADE
);

CREATE INDEX final_ranks_examination ON final_ranks (organization_id, examination_id);

CALL provatia_isolate('final_ranks');

GRANT SELECT, INSERT, DELETE, UPDATE (rank, within_cut, changed_at) ON final_ranks
    TO provatia_platform_organization;

-- How often the questions of an examination were answered right
-- (`results/right_answers.rs`): in to_check those whose keys are in doubt and a
-- few others, with how many opened each and how many chose what, in unchecked
-- how many say nothing of theirs, and nothing of any candidate; in confirmed
-- the keys that staff said are right, and in doubted how many in doubt are
-- left; and whether a wrong option was chosen more often than the right one in
-- more than three quarters. The close, the end of a rescoring, and, a day
-- ahead, an attempt that ends while results are released at completion or
-- candidates may cancel theirs set due_at. The queue then counts the results the
-- kernel holds, in the order of their entries, and keeps in counted what it has
-- counted up to the entry counted_to. An attempt that ends meanwhile, which the
-- count may have passed, sets next_due_at. The end of the count moves that to
-- due_at, and clears what it counted.
CREATE TABLE right_answers (
    organization_id uuid        NOT NULL,
    examination_id  uuid        NOT NULL,
    due_at          timestamptz,
    next_due_at     timestamptz,
    counted_to      uuid,
    counted         jsonb       NOT NULL DEFAULT '[]',
    to_check        jsonb       NOT NULL DEFAULT '[]',
    unchecked       jsonb       NOT NULL DEFAULT '[]',
    confirmed       jsonb       NOT NULL DEFAULT '[]',
    doubted         integer     NOT NULL DEFAULT 0,
    wrong_options_lead boolean  NOT NULL DEFAULT false,
    PRIMARY KEY (organization_id, examination_id),
    FOREIGN KEY (organization_id, examination_id) REFERENCES examinations ON DELETE CASCADE
);

-- The queue looks for the counts due.
CREATE INDEX right_answers_due ON right_answers (organization_id, due_at) WHERE due_at IS NOT NULL;

-- The list of what awaits staff looks for the keys in doubt.
CREATE INDEX right_answers_doubted ON right_answers (organization_id, examination_id)
    WHERE doubted > 0;

CALL provatia_isolate('right_answers');

GRANT SELECT, INSERT, DELETE,
    UPDATE (due_at, next_due_at, counted_to, counted, to_check, unchecked, confirmed,
            doubted, wrong_options_lead)
    ON right_answers TO provatia_platform_organization;

-- The event that an access code made an entry wait, that it was admitted, or
-- that it was refused, kept with the entry, whose record lists it after the
-- event log has let it go. The time is that of the insertion, as of a
-- withdrawal and a move: by the time its transaction began, a request that
-- waited for another would stand before it in the record.
CREATE TABLE admission_records (
    organization_id uuid        NOT NULL,
    entry_id        uuid        NOT NULL,
    sequence        bigint      GENERATED ALWAYS AS IDENTITY,
    type            text        NOT NULL CHECK (type IN (
                                    'entry.waiting', 'entry.admitted', 'entry.refused')),
    occurred_at     timestamptz NOT NULL DEFAULT clock_timestamp(),
    actor           text        NOT NULL,
    actor_id        uuid,
    attempt_id      text,
    PRIMARY KEY (organization_id, entry_id, sequence),
    FOREIGN KEY (organization_id, entry_id) REFERENCES entries ON DELETE CASCADE
);

CALL provatia_isolate('admission_records');

GRANT SELECT, INSERT ON admission_records TO provatia_platform_organization;

-- An entry token, kept as the SHA-256 digest of its secret, which a
-- candidate's browser receives for an accepted access code and which
-- expires 12 hours after it is issued. Its standing says what it is good
-- for: of an entry, at most one waits, and at most one is admitted. It holds
-- the attempt once its browser has started or taken one with it.
CREATE TABLE entry_tokens (
    organization_id uuid        NOT NULL,
    secret_digest   bytea       NOT NULL,
    entry_id        uuid        NOT NULL,
    standing        text        NOT NULL CHECK (standing IN (
                                    'waiting', 'admitted', 'reading',
                                    'refused', 'completed', 'replaced')),
    holds_attempt   boolean     NOT NULL DEFAULT false,
    expires_at      timestamptz NOT NULL,
    PRIMARY KEY (organization_id, secret_digest),
    FOREIGN KEY (organization_id, entry_id) REFERENCES entries ON DELETE CASCADE
);

CREATE UNIQUE INDEX entry_tokens_of_entry ON entry_tokens (organization_id, entry_id, standing)
    WHERE standing IN ('waiting', 'admitted');
CREATE INDEX entry_tokens_entry ON entry_tokens (organization_id, entry_id);
-- The queue deletes the expired, and looks for the first to expire.
CREATE INDEX entry_tokens_expiry ON entry_tokens (organization_id, expires_at);

CALL provatia_isolate('entry_tokens');

GRANT SELECT, INSERT, UPDATE (standing, holds_attempt), DELETE ON entry_tokens TO provatia_platform_organization;

-- Each request the assessment platform makes of the kernel to change the
-- end, the schedule, or the Browser Exam Keys of a published examination's
-- delivery, to close it, or to delete that of a closed examination, from
-- before it is made until what came of it is recorded, with who asked for the
-- change, so that one whose answer was lost is recorded too. The assessment
-- platform itself, which no identifier names, asks for the close of an
-- examination with no attempt open after its closes_at. An expiry is the
-- deletion of the delivery of an examination whose retention has passed,
-- which the queue asks for in the name of who set the retention. asked_at is
-- the time that the audit record of a request holds whose answer was lost.
-- From due_at on no request is at work on it, and the queue settles it.
CREATE TABLE kernel_requests (
    organization_id   uuid        NOT NULL,
    kernel_request_id uuid        NOT NULL,
    examination_id    uuid        NOT NULL,
    asked             text        NOT NULL CHECK (asked IN ('end', 'close', 'deletion', 'expiry')),
    actor             text        NOT NULL CHECK (actor IN (
                                      'staff_member', 'platform_credential', 'assessment_platform')),
    actor_id          uuid,
    asked_at          timestamptz NOT NULL DEFAULT clock_timestamp(),
    due_at            timestamptz NOT NULL,
    PRIMARY KEY (organization_id, kernel_request_id),
    FOREIGN KEY (organization_id, examination_id) REFERENCES examinations ON DELETE CASCADE,
    CHECK ((actor = 'assessment_platform') = (actor_id IS NULL))
);

CREATE INDEX kernel_requests_examination ON kernel_requests (organization_id, examination_id);

CALL provatia_isolate('kernel_requests');

GRANT SELECT, INSERT, DELETE ON kernel_requests TO provatia_platform_organization;

-- Each request of the kernel for an examination's delivery, from before it is
-- made until the examination names the delivery, so that a delivery whose
-- answer was lost, or whose draft was changed meanwhile, is found by the test
-- and the examination and deleted. From due_at on no repeat of its request is
-- answered with the delivery, and the queue settles it. A publication
-- outlives its examination, so it refers to none.
CREATE TABLE publications (
    organization_id uuid        NOT NULL REFERENCES organizations (organization_id) ON DELETE CASCADE,
    publication_id  uuid        NOT NULL,
    examination_id  uuid        NOT NULL,
    test_id         text        NOT NULL,
    due_at          timestamptz NOT NULL,
    PRIMARY KEY (organization_id, publication_id)
);

CALL provatia_isolate('publications');

GRANT SELECT, INSERT, DELETE ON publications TO provatia_platform_organization;
