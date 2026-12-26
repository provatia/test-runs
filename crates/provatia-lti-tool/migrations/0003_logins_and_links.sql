-- Logins and links: the logins waiting for their launch, the resource links
-- bound to deliveries, and the deliveries deep linking chose.

-- Logins begun and unanswered. A login is deleted when its launch
-- arrives, so each nonce is accepted once.
--
-- storage_target: the frame of the learning platform's page whose
-- postMessage storage keeps the state in the browser, as the login
-- initiation named it; null when a cookie keeps it.
CREATE TABLE pending_logins (
    state           text        PRIMARY KEY,
    nonce           text        NOT NULL,
    registration_id bigint      NOT NULL REFERENCES registrations (registration_id) ON DELETE CASCADE,
    storage_target  text,
    created_at      timestamptz NOT NULL DEFAULT now()
);

-- A login initiation counts the logins of its registration made within
-- their lifetime.
CREATE INDEX pending_logins_registration_created ON pending_logins (registration_id, created_at);
-- The expired logins are deleted by their age.
CREATE INDEX pending_logins_created ON pending_logins (created_at);

CALL provatia_lti_isolate('pending_logins');

-- A launch takes its login out by the state, a secret it carries, before
-- it knows the registration; the directory also deletes the logins that
-- expired, of every registration.
CREATE POLICY directory_lookup ON pending_logins FOR SELECT TO provatia_lti_directory USING (true);
CREATE POLICY directory_deletion ON pending_logins FOR DELETE TO provatia_lti_directory USING (true);

GRANT SELECT, DELETE ON pending_logins TO provatia_lti_directory;
GRANT SELECT, INSERT ON pending_logins TO provatia_lti_registration;

-- The deliveries chosen by deep linking, each with the attempt limit its
-- links get. The response names a row in a custom parameter of the
-- resource link, which every launch of the link, or of a copy of it,
-- carries. The identifier is a UUIDv7 and not a number counted here: a
-- tool restored from a backup would count the numbers since out again, and
-- a link created after the backup would open another's delivery. It holds
-- the milliseconds of created_at, by which a choice that the backup lacks is
-- ordered, then the version, and what follows that in a random UUID.
CREATE TABLE deep_links (
    deep_link_id    uuid        PRIMARY KEY DEFAULT (
        lpad(to_hex(floor(extract(epoch FROM now()) * 1000)::bigint), 12, '0')
        || '7' || substr(replace(gen_random_uuid()::text, '-', ''), 14)
    )::uuid,
    registration_id bigint      NOT NULL REFERENCES registrations (registration_id) ON DELETE CASCADE,
    delivery_id     text        NOT NULL,
    attempt_limit   integer     CHECK (attempt_limit >= 1),
    created_at      timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX deep_links_registration ON deep_links (registration_id);

CALL provatia_lti_isolate('deep_links');

GRANT SELECT, INSERT ON deep_links TO provatia_lti_registration;

-- Resource links bound to deliveries of the learning platform's tenant. A
-- resource link's identifier is unique within its deployment (LTI 1.3
-- Core, section 5.3.5).
--
-- attempt_limit: the attempts a learner may complete, or null for no limit.
--
-- bound_at: when the command made the binding, or when the deep link it
-- comes from was created; a later binding replaces an earlier one.
CREATE TABLE links (
    registration_id  bigint      NOT NULL,
    deployment_id    text        NOT NULL,
    resource_link_id text        NOT NULL,
    delivery_id      text        NOT NULL,
    attempt_limit    integer     CHECK (attempt_limit >= 1),
    bound_at         timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (registration_id, deployment_id, resource_link_id),
    FOREIGN KEY (registration_id, deployment_id) REFERENCES deployments (registration_id, deployment_id) ON DELETE CASCADE
);

CALL provatia_lti_isolate('links');

GRANT SELECT, INSERT, UPDATE (delivery_id, attempt_limit, bound_at) ON links
    TO provatia_lti_registration;
