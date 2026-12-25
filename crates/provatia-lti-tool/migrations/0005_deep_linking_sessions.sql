-- Deep linking sessions: the deep linking requests waiting for their user
-- to choose what to link.

-- A deep linking request the tool accepted, under the random identifier of
-- its picker's URL, with where its response goes, the data it returns, and
-- the language of its user's pages; and, once its user has chosen, the deep
-- link the response returned, which a repeated choice returns again. The tool
-- deletes the expired rows as it looks for new registrations.
CREATE TABLE deep_linking_sessions (
    session_id      text        PRIMARY KEY,
    registration_id bigint      NOT NULL,
    deployment_id   text        NOT NULL,
    return_url      text        NOT NULL,
    data            text,
    locale          text        NOT NULL CHECK (locale IN ('en', 'id')),
    deep_link_id    uuid        REFERENCES deep_links (deep_link_id) ON DELETE CASCADE,
    created_at      timestamptz NOT NULL DEFAULT now(),
    FOREIGN KEY (registration_id, deployment_id) REFERENCES deployments (registration_id, deployment_id) ON DELETE CASCADE
);

-- The expired sessions are deleted by their age.
CREATE INDEX deep_linking_sessions_created ON deep_linking_sessions (created_at);
CREATE INDEX deep_linking_sessions_deep_link ON deep_linking_sessions (deep_link_id);
CREATE INDEX deep_linking_sessions_deployment ON deep_linking_sessions (registration_id, deployment_id);

CALL provatia_lti_isolate('deep_linking_sessions');

-- The picker finds its session by the identifier in its URL, a secret,
-- before it knows the registration; the directory also deletes the sessions
-- that expired, of every registration.
CREATE POLICY directory_lookup ON deep_linking_sessions FOR SELECT TO provatia_lti_directory
    USING (true);
CREATE POLICY directory_deletion ON deep_linking_sessions FOR DELETE TO provatia_lti_directory
    USING (true);

GRANT SELECT, DELETE ON deep_linking_sessions TO provatia_lti_directory;
GRANT SELECT, INSERT, UPDATE (deep_link_id) ON deep_linking_sessions TO provatia_lti_registration;
