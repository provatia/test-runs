-- Examinations: each examination of an organisation, with its window and
-- what its candidates read after the release; its entries, their access
-- codes, their attempts, and the entry tokens with which a candidate's
-- browser follows one; and what the kernel is asked of its delivery.

-- An examination: one version of a test of the item bank, as the kernel
-- identifies them, offered within its window. It is a draft until it is
-- published, which names the delivery the kernel created for it. Its
-- results are released by staff, or as each attempt is completed, as
-- results_released says; where its candidates read the solutions,
-- solutions_shown says whether they read them from the close, or as each
-- result is released, and is NULL where they read none. end_changes
-- counts the changes of the delivery's end, schedule, and Browser Exam Keys
-- the assessment platform has recorded, by which a request that asked the kernel for one
-- sees that another was recorded meanwhile. One marker marks each of its
-- responses, or two do, as markers says, and then two marks no further
-- apart than tolerance give the score resolution names. Its attempts start with
-- context_values, the JSON text of an object that holds the value of each
-- context variable it states, as text, since jsonb writes a number in digits
-- alone, whatever its exponent.
-- cohort_scores holds the cohort scores it states (`cohort_scoring`), and rank
-- the outcomes it ranks its entries by and whether its candidates read
-- their rank, as the API writes it, NULL where it ranks none. admission
-- says who admits its entries: an invigilator, or the acceptance of the
-- access code itself, and device_check what its candidates check before
-- Start: nothing, their sound, or their sound and microphone.
-- end_waits_for_answers says whether a candidate's end
-- waits until every question is answered, and time_warning_minutes how
-- many minutes before the end of a time limit a candidate is warned, and
-- answers_final_when_chosen whether the first option a candidate chooses
-- in a question of one choice is their final answer, and
-- break_minutes how long the breaks of one attempt may take together, NULL
-- for no limit, which its delivery is created with; part_schedule holds
-- when each test part of its test opens and closes, as the API writes it,
-- an empty array for none, which its delivery is created with and changed
-- to until an attempt starts; room_hours holds the hours of its rooms, as
-- the API writes them. Its candidates start only
-- with its start code (`start_codes`) where it states start_code_minutes,
-- the minutes after which the code changes. offered_supports is the PNP document of
-- the supports it offers every candidate as options, which each attempt
-- starts with beside the candidate record's own (`examinations/supports.rs`),
-- or NULL. It is suspended from a suspension of every attempt until their
-- resumption, while no candidate starts an attempt. Where
-- candidates_may_cancel, the candidate of each completed attempt keeps or
-- cancels its result until the close. Its score board is public while
-- score_board holds, which the directory finds by the examination's
-- identifier alone. Where score_reports holds, each final result it
-- releases is issued as a score report (`score_reports`), and where
-- marker_comments_shown its candidates read the comments whose markers were
-- told so (`marking::marks`). An examination
-- taken in Safe Exam Browser lists, by its publication, the Browser Exam
-- Keys of the versions of the browser its candidates run, in lower-case
-- hexadecimal; its publication writes its configuration and the
-- configuration's Config Key, which its delivery holds.
-- scored_test_version is the later version of its test whose scoring gives
-- its results, once a rescoring with it has ended. closed_at is when it was
-- closed.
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
    resolution      text        CHECK (resolution IN ('higher', 'lower', 'mean')),
    candidates_read text        NOT NULL CHECK (candidates_read IN (
                                    'nothing', 'score', 'score_and_responses',
                                    'score_responses_and_solutions')),
    admission       text        NOT NULL DEFAULT 'invigilator'
                                CHECK (admission IN ('invigilator', 'automatic')),
    device_check    text        NOT NULL DEFAULT 'none'
                                CHECK (device_check IN ('none', 'sound', 'sound_and_microphone')),
    end_waits_for_answers boolean NOT NULL DEFAULT false,
    answers_final_when_chosen boolean NOT NULL DEFAULT false,
    break_minutes   integer     CHECK (break_minutes BETWEEN 0 AND 1440),
    start_code_minutes integer CHECK (start_code_minutes BETWEEN 5 AND 120),
    part_schedule   jsonb       NOT NULL DEFAULT '[]' CHECK (jsonb_typeof(part_schedule) = 'array'),
    room_hours      jsonb       NOT NULL DEFAULT '[]' CHECK (jsonb_typeof(room_hours) = 'array'),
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
    suspended       boolean     NOT NULL DEFAULT false,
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
    closed_at       timestamptz,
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
              candidates_may_cancel, state, delivery_id, end_changes,
              rescorings_ended,
              scored_test_version, suspended, context_values, cohort_scores, rank,
              score_board, score_reports, marker_comments_shown, answers_final_when_chosen,
              break_minutes, part_schedule, room_hours, device_check, safe_exam_browser,
              browser_exam_keys, safe_exam_browser_configuration, safe_exam_browser_config_key,
              start_code_minutes, closed_at)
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

-- An entry: one candidate record placed in one examination, at most once.
-- Its access code is sealed under the key of PROVATIA_PLATFORM_SECRET_KEY,
-- so that it can be printed again, and kept as a digest keyed by that key
-- too, by which the entry page finds the entry: an access code has 60
-- bits, few enough that an unkeyed digest of each would be reversed by
-- trying every code. No two entries of the installation have one code.
-- attempt_id is the attempt in the kernel its candidate last started. Its
-- results were released at released_at by released_by, after which its
-- candidate reads what the examination lets candidates read; a release is
-- never withdrawn. The assessment platform, which no identifier names,
-- releases an entry of an examination whose results are released as each
-- attempt is completed. A published examination gives each entry its
-- number, drawn at random from 1 to 999,999 with its access code and never
-- changed, by which a page that names no candidate shows the entry. Its
-- attempts start with context_values, as the examination's are written, in
-- the place of the examination's value of each variable it names, and with
-- the whole seconds additional_seconds adds to each timed unit it names, by
-- the unit's identifier. A start that has read them and waits for the kernel
-- holds them until starting_until, so that no change of them is lost; one
-- that fails lets them go at once, and one given up when that time passes.
-- It holds in outcomes the scores that come from elsewhere, as that of an
-- earlier stage, by the test outcome's identifier, each with who gave it and
-- why; from outcomes_due_at on, the queue sends them to the kernel for its
-- completed attempts. Its candidate sits in room, as staff name it, or in none; an examination
-- one of whose entries has a room binds an invigilator or a coordinator who
-- is not an administrator to the entries their assignments cover.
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
    context_values      text        NOT NULL DEFAULT '{}',
    additional_seconds  jsonb       NOT NULL DEFAULT '{}'
                                    CHECK (jsonb_typeof(additional_seconds) = 'object'),
    outcomes            jsonb       NOT NULL DEFAULT '{}' CHECK (jsonb_typeof(outcomes) = 'object'),
    outcomes_due_at     timestamptz,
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
    CHECK ((released_by = 'assessment_platform') = (released_by_id IS NULL))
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

-- The queue looks for the entries whose scores from elsewhere the kernel is
-- to be sent.
CREATE INDEX entries_outcomes_due ON entries (organization_id, outcomes_due_at)
    WHERE outcomes_due_at IS NOT NULL;

CALL provatia_isolate('entries');

GRANT SELECT, INSERT, DELETE,
      UPDATE (state, access_code, access_code_digest, attempt_id, released_at, released_by,
              released_by_id, context_values, additional_seconds, outcomes, outcomes_due_at,
              starting_until, number, room)
    ON entries TO provatia_platform_organization;

-- An assignment of a staff member to an examination, or to one room of it,
-- which an administrator gives: in an examination one of whose entries has
-- a room, an invigilator or a coordinator who is not an administrator acts
-- on and reads the entries their assignments cover alone. An empty room
-- stands for the whole examination.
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

-- Gives each candidate record of records whether it is bound: it has
-- entries, and each is in an examination one of whose entries has a room.
CREATE FUNCTION provatia_bind_records(records uuid[]) RETURNS void
    LANGUAGE sql
    AS $$
    UPDATE candidate_records AS record SET bound = given.bound
    FROM (SELECT held.candidate_record_id,
                 EXISTS (SELECT FROM entries AS entry
                         WHERE entry.candidate_record_id = held.candidate_record_id)
                 AND NOT EXISTS (
                     SELECT FROM entries AS entry
                     WHERE entry.candidate_record_id = held.candidate_record_id
                       AND NOT EXISTS (SELECT FROM entries AS other
                                       WHERE other.examination_id = entry.examination_id
                                         AND other.room IS NOT NULL)) AS bound
          FROM candidate_records AS held
          WHERE held.candidate_record_id = ANY(records)) AS given
    WHERE record.candidate_record_id = given.candidate_record_id
      AND record.bound <> given.bound
    $$;

-- Binds again the records of changed, those an entry was added to, removed
-- from, or moved in, and every record of an examination of examined whose
-- rooms began or ended with the change: it has an entry with a room now,
-- and had none before unless it is among had_rooms, or the other way round.
CREATE FUNCTION provatia_bind_changed(changed uuid[], examined uuid[], had_rooms uuid[])
    RETURNS void
    LANGUAGE sql
    AS $$
    SELECT provatia_bind_records(ARRAY(
        SELECT unnest(changed)
        UNION
        SELECT entry.candidate_record_id
        FROM unnest(examined) AS examination (examination_id)
        JOIN entries AS entry USING (examination_id)
        WHERE (examination.examination_id = ANY(had_rooms))
              <> EXISTS (SELECT FROM entries AS other
                         WHERE other.examination_id = examination.examination_id
                           AND other.room IS NOT NULL)))
    $$;

-- The triggers that keep the records of the entries a statement adds,
-- removes, or moves to another examination or room bound. An entry the
-- directory role deletes goes with its organisation, records and all.
CREATE FUNCTION provatia_entries_added() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
    BEGIN
        IF current_user = 'provatia_platform_directory' THEN
            RETURN NULL;
        END IF;
        PERFORM provatia_bind_changed(
            ARRAY(SELECT candidate_record_id FROM added),
            ARRAY(SELECT DISTINCT examination_id FROM added),
            ARRAY(SELECT DISTINCT fresh.examination_id FROM added AS fresh
                  WHERE EXISTS (SELECT FROM entries AS other
                                WHERE other.examination_id = fresh.examination_id
                                  AND other.room IS NOT NULL
                                  AND other.entry_id NOT IN (SELECT entry_id FROM added))));
        RETURN NULL;
    END
    $$;

CREATE FUNCTION provatia_entries_removed() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
    BEGIN
        IF current_user = 'provatia_platform_directory' THEN
            RETURN NULL;
        END IF;
        PERFORM provatia_bind_changed(
            ARRAY(SELECT candidate_record_id FROM removed),
            ARRAY(SELECT DISTINCT examination_id FROM removed),
            ARRAY(SELECT DISTINCT stale.examination_id FROM removed AS stale
                  WHERE stale.room IS NOT NULL
                     OR EXISTS (SELECT FROM entries AS other
                                WHERE other.examination_id = stale.examination_id
                                  AND other.room IS NOT NULL)));
        RETURN NULL;
    END
    $$;

CREATE FUNCTION provatia_entries_moved() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
    DECLARE
        moved uuid[];
        records uuid[];
        examined uuid[];
    BEGIN
        IF current_user = 'provatia_platform_directory' THEN
            RETURN NULL;
        END IF;
        -- The entries whose room or examination changed.
        SELECT array_agg(fresh.entry_id), array_agg(fresh.candidate_record_id),
               array_agg(fresh.examination_id) || array_agg(stale.examination_id)
        INTO moved, records, examined
        FROM after AS fresh JOIN before AS stale USING (entry_id)
        WHERE (fresh.examination_id, fresh.room) IS DISTINCT FROM (stale.examination_id, stale.room);
        IF moved IS NULL THEN
            RETURN NULL;
        END IF;
        PERFORM provatia_bind_changed(
            records,
            examined,
            ARRAY(SELECT DISTINCT examination.examination_id
                  FROM unnest(examined) AS examination (examination_id)
                  WHERE EXISTS (SELECT FROM before AS stale
                                WHERE stale.entry_id = ANY(moved)
                                  AND stale.examination_id = examination.examination_id
                                  AND stale.room IS NOT NULL)
                     OR EXISTS (SELECT FROM entries AS other
                                WHERE other.examination_id = examination.examination_id
                                  AND other.room IS NOT NULL
                                  AND other.entry_id <> ALL(moved))));
        RETURN NULL;
    END
    $$;

CREATE TRIGGER bind_added AFTER INSERT ON entries
    REFERENCING NEW TABLE AS added
    FOR EACH STATEMENT EXECUTE FUNCTION provatia_entries_added();
CREATE TRIGGER bind_removed AFTER DELETE ON entries
    REFERENCING OLD TABLE AS removed
    FOR EACH STATEMENT EXECUTE FUNCTION provatia_entries_removed();
CREATE TRIGGER bind_moved AFTER UPDATE ON entries
    REFERENCING OLD TABLE AS before NEW TABLE AS after
    FOR EACH STATEMENT EXECUTE FUNCTION provatia_entries_moved();

-- An access code names no organisation, so the directory role finds the
-- entry of a code's digest, and reads nothing else of it.
CREATE POLICY access_code_lookup ON entries FOR SELECT TO provatia_platform_directory
    USING (true);
GRANT SELECT (organization_id, entry_id, access_code_digest) ON entries
    TO provatia_platform_directory;

-- The count of the entries waiting over every organisation, read in one
-- statement whatever the number of organisations and of entries that wait no
-- longer. Its function runs as the role provatia_platform_metrics, which a
-- policy lets read the entries, and returns a number alone, with no row of an
-- organisation. The examinations of an organisation with an entry waiting
-- are listed a page at a time through the same index.

CREATE INDEX entries_waiting ON entries (organization_id, examination_id) WHERE state = 'waiting';

CREATE POLICY metrics ON entries FOR SELECT TO provatia_platform_metrics USING (true);
GRANT SELECT (state) ON entries TO provatia_platform_metrics;

CREATE FUNCTION provatia_platform_entries_waiting() RETURNS bigint
    LANGUAGE sql STABLE SECURITY DEFINER SET search_path = public, pg_temp
    AS $$ SELECT count(*) FROM public.entries WHERE state = 'waiting' $$;

GRANT CREATE ON SCHEMA public TO provatia_platform_metrics;
ALTER FUNCTION provatia_platform_entries_waiting() OWNER TO provatia_platform_metrics;
REVOKE CREATE ON SCHEMA public FROM provatia_platform_metrics;
REVOKE ALL ON FUNCTION provatia_platform_entries_waiting() FROM PUBLIC;
GRANT EXECUTE ON FUNCTION provatia_platform_entries_waiting() TO provatia_platform_directory;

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

-- An attempt an entry's candidate started. An event of the kernel names the
-- attempt, by which its entry is found, whichever attempt the entry's
-- candidate started since. started_at is when the kernel started it, by whose
-- order the entry's attempts are numbered, and grants_breaks whether the PNP
-- document it was started with grants its candidate breaks, which are read
-- from the kernel as it is completed. It is open until completed_at,
-- when the kernel's event that it is completed was applied, and its result
-- awaits a score until finalized_at, when the event that it is final was,
-- and is NULL again while a rescoring leaves it awaiting one.
-- completed_by is what completed it: its candidate, a request to the kernel,
-- as of a termination, a move, or a close, the end of its time, or the end of
-- its examination; NULL until then, and where the kernel deleted the event
-- before it was read.
-- Its candidate chose at chosen_at to keep its result or to cancel it,
-- which a cancelled result is never released for, where the examination
-- offers the choice. numeric_outcomes holds the value of each test outcome
-- of its result that is a number, or a boolean as 1 or 0, by identifier, as of the result's
-- revision result_revision, so that a rank is computed without the kernel,
-- awaiting_outcomes each test outcome the result awaits a score of, as of
-- that revision, which a release waits for, processing_stopped whether the
-- kernel stopped the processing of an item, or of the test, at the bound on
-- its work, which a release waits for a rescoring for, and not_rescored
-- whether a rescoring could not score one of its items again, which kept its
-- score.
CREATE TABLE entry_attempts (
    organization_id uuid        NOT NULL,
    attempt_id      text        NOT NULL,
    entry_id        uuid        NOT NULL,
    started_at      timestamptz NOT NULL,
    grants_breaks   boolean     NOT NULL DEFAULT false,
    admitted_at     timestamptz NOT NULL DEFAULT now(),
    completed_at    timestamptz,
    completed_by    text        CHECK (completed_by IN ('candidate', 'request', 'time_limit',
                                                        'examination_end')),
    finalized_at    timestamptz,
    chosen          text        CHECK (chosen IN ('kept', 'cancelled')),
    chosen_at       timestamptz,
    result_revision integer     CHECK (result_revision >= 1),
    numeric_outcomes jsonb      CHECK (jsonb_typeof(numeric_outcomes) = 'object'),
    awaiting_outcomes text[]    NOT NULL DEFAULT '{}',
    processing_stopped boolean  NOT NULL DEFAULT false,
    not_rescored    boolean     NOT NULL DEFAULT false,
    PRIMARY KEY (organization_id, attempt_id),
    FOREIGN KEY (organization_id, entry_id) REFERENCES entries ON DELETE CASCADE,
    CHECK ((chosen IS NULL) = (chosen_at IS NULL) AND (chosen IS NULL OR completed_at IS NOT NULL)),
    CHECK ((result_revision IS NULL) = (numeric_outcomes IS NULL)),
    CHECK (completed_by IS NULL OR completed_at IS NOT NULL)
);

CREATE INDEX entry_attempts_entry ON entry_attempts (organization_id, entry_id);

CALL provatia_isolate('entry_attempts');

GRANT SELECT, INSERT,
      UPDATE (completed_at, completed_by, finalized_at, chosen, chosen_at, result_revision,
              numeric_outcomes, awaiting_outcomes, processing_stopped, not_rescored)
    ON entry_attempts TO provatia_platform_organization;

-- The ranks of an examination that states a rank (`specs/platform/ranks`
-- "Rank"): how many of its entries are ranked, and the rank of each, by the
-- attempt it is ranked by; where the rank states a cut ("Cut by rank"),
-- whether each is within it and how many are, NULL otherwise. They were
-- computed at computed_at, NULL before the first time; a change of what they
-- depend on sets due_at, when the queue computes them again, which the
-- computation clears (`results/ranks.rs`). No key leads from entry_ranks to an
-- entry, whose deletion would lock rows a computation writes; the next one
-- leaves the entry out.
CREATE TABLE rankings (
    organization_id uuid        NOT NULL,
    examination_id  uuid        NOT NULL,
    ranked          integer     NOT NULL CHECK (ranked >= 0),
    within_cut      integer     CHECK (within_cut BETWEEN 0 AND ranked),
    due_at          timestamptz,
    computed_at     timestamptz,
    PRIMARY KEY (organization_id, examination_id),
    FOREIGN KEY (organization_id, examination_id) REFERENCES examinations ON DELETE CASCADE
);

-- The queue looks for the ranks due.
CREATE INDEX rankings_due ON rankings (organization_id, due_at) WHERE due_at IS NOT NULL;

CALL provatia_isolate('rankings');

GRANT SELECT, INSERT, DELETE, UPDATE (ranked, within_cut, due_at, computed_at) ON rankings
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

-- The event that an access code made an entry wait, that it was admitted, or
-- that it was refused, kept with the entry, whose record lists it after the
-- event log has let it go.
CREATE TABLE admission_records (
    organization_id uuid        NOT NULL,
    entry_id        uuid        NOT NULL,
    sequence        bigint      GENERATED ALWAYS AS IDENTITY,
    type            text        NOT NULL CHECK (type IN (
                                    'entry.waiting', 'entry.admitted', 'entry.refused')),
    occurred_at     timestamptz NOT NULL DEFAULT now(),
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
-- for: of an entry, at most one waits, and at most one is admitted.
CREATE TABLE entry_tokens (
    organization_id uuid        NOT NULL,
    secret_digest   bytea       NOT NULL,
    entry_id        uuid        NOT NULL,
    standing        text        NOT NULL CHECK (standing IN (
                                    'waiting', 'admitted', 'reading',
                                    'refused', 'completed', 'replaced')),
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

GRANT SELECT, INSERT, UPDATE (standing), DELETE ON entry_tokens TO provatia_platform_organization;

-- Each request the assessment platform makes of the kernel to change the
-- end, the schedule, or the Browser Exam Keys of a published examination's
-- delivery, to close it, or to delete that of a closed examination, from
-- before it is made until what came of it is recorded, with who asked for the
-- change, so that one whose answer was lost is recorded too. The assessment
-- platform itself, which no identifier names, asks for the close of an
-- examination with no attempt open after its closes_at. An expiry is the
-- deletion of the delivery of an examination whose retention has passed,
-- which the queue asks for in the name of who set the retention.
CREATE TABLE kernel_requests (
    organization_id   uuid        NOT NULL,
    kernel_request_id uuid        NOT NULL,
    examination_id    uuid        NOT NULL,
    asked             text        NOT NULL CHECK (asked IN ('end', 'close', 'deletion', 'expiry')),
    actor             text        NOT NULL CHECK (actor IN (
                                      'staff_member', 'platform_credential', 'assessment_platform')),
    actor_id          uuid,
    asked_at          timestamptz NOT NULL,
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
-- and the examination and deleted. A publication outlives its examination, so
-- it refers to none.
CREATE TABLE publications (
    organization_id uuid        NOT NULL REFERENCES organizations (organization_id) ON DELETE CASCADE,
    publication_id  uuid        NOT NULL,
    examination_id  uuid        NOT NULL,
    test_id         text        NOT NULL,
    asked_at        timestamptz NOT NULL,
    PRIMARY KEY (organization_id, publication_id)
);

CALL provatia_isolate('publications');

GRANT SELECT, INSERT, DELETE ON publications TO provatia_platform_organization;
