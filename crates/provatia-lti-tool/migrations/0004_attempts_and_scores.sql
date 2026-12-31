-- Attempts and scores: the attempts learners launched, the launches under
-- way, the choices of a further attempt, the line items the scores go to,
-- and the scores waiting to be published.

-- An attempt launched, with nothing about the user but the subject claim,
-- which its scores name. An attempt is the kernel's, of the tenant tenant_id:
-- a launch through another registration of the tenant takes it over, and the
-- follower of either deletes it when its candidate is erased, or the delivery
-- delivery_id deleted, which the kernel names without its attempts.
--
-- created_at: when the kernel started it, by which the latest of a learner's
-- attempts is told.
CREATE TABLE attempts (
    attempt_id      text        PRIMARY KEY,
    registration_id bigint      NOT NULL REFERENCES registrations (registration_id) ON DELETE CASCADE,
    tenant_id       text        NOT NULL,
    delivery_id     text        NOT NULL,
    subject         text        NOT NULL,
    created_at      timestamptz NOT NULL
);

-- Gives a new attempt, or a new line item of one, the tenant of the
-- registration it is launched through.
CREATE FUNCTION provatia_lti_attempt_tenant() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    NEW.tenant_id := (SELECT tenant_id FROM registrations
                      WHERE registration_id = NEW.registration_id);
    RETURN NEW;
END
$$;

CREATE TRIGGER attempt_tenant BEFORE INSERT ON attempts
    FOR EACH ROW EXECUTE FUNCTION provatia_lti_attempt_tenant();

CALL provatia_lti_isolate_tenant('attempts');

-- The update of a launch, and the lock of a read of the event log, which
-- needs the privilege to update.
GRANT SELECT, INSERT, DELETE, UPDATE (registration_id) ON attempts TO provatia_lti_registration;

-- A score's timestamp follows those of its user's other attempts, and none
-- follows the score of a later attempt.
CREATE INDEX attempts_subject ON attempts (tenant_id, subject);
-- The removal of a registration deletes its attempts, and a read of its
-- attempts lists them.
CREATE INDEX attempts_registration ON attempts (registration_id);
-- The deletion of a delivery deletes its attempts.
CREATE INDEX attempts_delivery ON attempts (delivery_id);

-- The line items that an attempt was launched with, each with the
-- registration and the deployment of the latest launch that declared it,
-- through which its scores go. Deleting the attempt leaves none of them.
--
-- scored_revision, scored_at: the latest revision of the attempt's result
-- whose score for the line item was added to pending_scores, or passed over
-- for that of a later attempt, and when the kernel made it. Of the followers
-- of two registrations and a launch, one adds it. A kernel restored from a
-- backup counts a revision again, at a later time.
--
-- sent_at: the latest timestamp a score was sent with, which the next one
-- sent for the line item and user exceeds.
CREATE TABLE attempt_line_items (
    attempt_id      text   NOT NULL REFERENCES attempts (attempt_id) ON DELETE CASCADE,
    line_item       text   NOT NULL,
    registration_id bigint NOT NULL REFERENCES registrations (registration_id) ON DELETE CASCADE,
    tenant_id       text   NOT NULL,
    deployment_id   text   NOT NULL,
    scored_revision integer,
    scored_at       timestamptz,
    sent_at         timestamptz,
    PRIMARY KEY (attempt_id, line_item)
);

CREATE TRIGGER attempt_line_item_tenant BEFORE INSERT ON attempt_line_items
    FOR EACH ROW EXECUTE FUNCTION provatia_lti_attempt_tenant();

CALL provatia_lti_isolate_tenant('attempt_line_items');

GRANT SELECT, INSERT, UPDATE (registration_id, deployment_id, scored_revision, scored_at, sent_at)
    ON attempt_line_items TO provatia_lti_registration;

-- As those of the attempts.
CREATE INDEX attempt_line_items_registration ON attempt_line_items (registration_id);

-- The launches under way of learners through a learning platform, with what
-- their attempt's row will hold: a row is stored before its launch asks the
-- kernel for anything, and deleted in the transaction that records the
-- attempt of its last launch or in a later one, so that the follower that
-- reads an event of an attempt finds one or the other. The follower settles
-- one that a launch cut off left, an hour after started_at.
--
-- launches: how many launches of the learner in the delivery are under way,
-- or were cut off. The row keeps the deployment and the line item of the
-- latest.
--
-- started_at: when the latest began.
--
-- deletions: how many reads of the event log have found attempts that the
-- kernel holds no more since the row was stored, any of which may be the one
-- a launch is about to record.
CREATE TABLE launch_starts (
    launch_start_id bigint  GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    registration_id bigint  NOT NULL REFERENCES registrations (registration_id) ON DELETE CASCADE,
    candidate       text    NOT NULL,
    delivery_id     text    NOT NULL,
    deployment_id   text    NOT NULL,
    subject         text    NOT NULL,
    line_item       text,
    launches        integer NOT NULL,
    started_at      timestamptz NOT NULL DEFAULT now(),
    deletions       integer NOT NULL DEFAULT 0,
    CONSTRAINT launch_starts_learner UNIQUE (registration_id, candidate, delivery_id)
);

CALL provatia_lti_isolate('launch_starts');

GRANT SELECT, INSERT, DELETE,
    UPDATE (deployment_id, line_item, launches, started_at, deletions)
    ON launch_starts TO provatia_lti_registration;

-- What a launch asks a learner who has completed an attempt, under the random
-- identifier its page posts to: whether to take the assessment again, or to
-- see the answers of attempt_id, the latest they completed, whose row holds
-- the delivery and their subject claim; with what else the start of another
-- attempt needs, as launch_starts holds it, and the language of the page. The
-- tool deletes the expired rows once a minute.
CREATE TABLE launch_choices (
    choice_id       text        PRIMARY KEY,
    registration_id bigint      NOT NULL REFERENCES registrations (registration_id) ON DELETE CASCADE,
    attempt_id      text        NOT NULL REFERENCES attempts (attempt_id) ON DELETE CASCADE,
    attempt_limit   integer     CHECK (attempt_limit >= 1),
    deployment_id   text        NOT NULL,
    line_item       text,
    locale          text        NOT NULL CHECK (locale IN ('en', 'id')),
    created_at      timestamptz NOT NULL DEFAULT now()
);

-- The expired choices are deleted by their age.
CREATE INDEX launch_choices_created ON launch_choices (created_at);
CREATE INDEX launch_choices_registration ON launch_choices (registration_id);
CREATE INDEX launch_choices_attempt ON launch_choices (attempt_id);

CALL provatia_lti_isolate('launch_choices');

-- A choice is found by its identifier, a secret, before its registration is
-- known; the directory also deletes the expired ones, of every registration.
CREATE POLICY directory_lookup ON launch_choices FOR SELECT TO provatia_lti_directory
    USING (true);
CREATE POLICY directory_deletion ON launch_choices FOR DELETE TO provatia_lti_directory
    USING (true);

GRANT SELECT (choice_id, registration_id, created_at), DELETE ON launch_choices TO provatia_lti_directory;
GRANT SELECT, INSERT ON launch_choices TO provatia_lti_registration;

-- For each learning platform, the position in its tenant's event log after
-- which the tool reads next.
CREATE TABLE event_positions (
    registration_id bigint PRIMARY KEY REFERENCES registrations (registration_id) ON DELETE CASCADE,
    position        text   NOT NULL
);

CALL provatia_lti_isolate('event_positions');

GRANT SELECT, INSERT, UPDATE (position) ON event_positions TO provatia_lti_registration;

-- The scores to publish: for each line item and user, the latest change of
-- a result whose score is unpublished. A row is added, or given a later
-- change, in the transaction that moves the position past its event, or in
-- the one that ends a launch which gave the line item to an attempt with a
-- result, and deleted once its score is published, refused, or not to be
-- sent, its retry period has passed, or its attempt is deleted.
--
-- queued_at: since when the score waits, which may be long after its result
-- changed, as where a learning platform gives the line item later.
--
-- claimed_until: an instance sets it before publishing the score, and no
-- other instance publishes a score of the row before then. An instance that
-- stops before deleting the row leaves the score to be published again.
--
-- retry_at: a failure holds the score back until then, and a later change
-- ends the hold.
--
-- failures: the failed publications since first_failed_at.
CREATE TABLE pending_scores (
    pending_score_id bigint      GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    registration_id  bigint      NOT NULL REFERENCES registrations (registration_id) ON DELETE CASCADE,
    deployment_id    text        NOT NULL,
    line_item        text        NOT NULL,
    subject          text        NOT NULL,
    attempt_id       text        NOT NULL REFERENCES attempts (attempt_id) ON DELETE CASCADE,
    occurred_at      timestamptz NOT NULL,
    queued_at        timestamptz NOT NULL DEFAULT now(),
    claimed_until    timestamptz NOT NULL DEFAULT '-infinity',
    retry_at         timestamptz NOT NULL DEFAULT '-infinity',
    failures         integer     NOT NULL DEFAULT 0,
    first_failed_at  timestamptz,
    CONSTRAINT pending_scores_score UNIQUE (registration_id, line_item, subject)
);

-- A claim finds the score of a registration held back the least long, those
-- that never failed first.
CREATE INDEX pending_scores_due ON pending_scores (registration_id, retry_at, pending_score_id);
-- An attempt deleted takes its score along.
CREATE INDEX pending_scores_attempt ON pending_scores (attempt_id);

CALL provatia_lti_isolate('pending_scores');

-- Each instance reads how long the oldest score of all registrations has
-- waited, for its gauge.
CREATE POLICY directory_count ON pending_scores FOR SELECT TO provatia_lti_directory USING (true);

GRANT SELECT (queued_at) ON pending_scores TO provatia_lti_directory;
GRANT SELECT, INSERT, DELETE,
    UPDATE (deployment_id, attempt_id, occurred_at, queued_at, claimed_until, retry_at,
            failures, first_failed_at)
    ON pending_scores TO provatia_lti_registration;

-- The scores of a learning platform that none is published of until
-- held_until, since a publication failed for a cause they share: one score is
-- tried then, and the row is deleted once the learning platform answers one.
--
-- failures: the waits in a row, after which the next is longer.
-- deployment_id: the deployment whose access token was refused, or null for
-- every score of the learning platform, as when it does not answer.
CREATE TABLE publication_holds (
    registration_id bigint      NOT NULL REFERENCES registrations (registration_id) ON DELETE CASCADE,
    held_until      timestamptz NOT NULL,
    failures        integer     NOT NULL CHECK (failures > 0),
    deployment_id   text,
    CONSTRAINT publication_holds_scores UNIQUE NULLS NOT DISTINCT (registration_id, deployment_id)
);

CALL provatia_lti_isolate('publication_holds');

GRANT SELECT, INSERT, DELETE, UPDATE (held_until, failures) ON publication_holds
    TO provatia_lti_registration;
