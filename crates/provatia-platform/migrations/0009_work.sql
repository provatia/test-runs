-- Work: the queue of what no request triggers, how far the kernel's events
-- are applied, and the idempotency keys of requests.

-- The queue of work no request triggers (design decision "Work that no
-- request triggers is a queue of the organisation"), a row for each
-- organisation and kind of work of which some is left. The transaction
-- that creates work queues it, due when the work is; a worker of any
-- instance claims a due row until claimed_until, so that one instance
-- processes it at a time, and then queues it again at the next time some of
-- the work is due, or deletes it when none is left. failures counts the
-- failures in a row, which make the row due later.
CREATE TABLE queued_work (
    organization_id uuid        NOT NULL REFERENCES organizations (organization_id) ON DELETE CASCADE,
    kind            text        NOT NULL CHECK (kind IN (
                                    'expired_records', 'previews', 'erasures', 'content_deletions',
                                    'closes', 'deletions', 'ends', 'interventions', 'rescorings',
                                    'marks', 'publications',
                                    'unconfirmed_records', 'given_scores', 'cohort_scores',
                                    'releases', 'reports', 'ranks', 'right_answers', 'photos')),
    due_at          timestamptz NOT NULL,
    claimed_until   timestamptz,
    failures        integer     NOT NULL DEFAULT 0 CHECK (failures >= 0),
    PRIMARY KEY (organization_id, kind)
);

-- A worker claims the row that is due first, and looks up by the primary key
-- which others of its organisation are claimed.
CREATE INDEX queued_work_due ON queued_work (due_at);

CALL provatia_isolate('queued_work');
CREATE POLICY claim ON queued_work TO provatia_platform_directory USING (true) WITH CHECK (true);

GRANT SELECT, INSERT, UPDATE (due_at, claimed_until, failures), DELETE ON queued_work
    TO provatia_platform_organization;
GRANT SELECT, UPDATE (claimed_until) ON queued_work TO provatia_platform_directory;

-- The position of the last event of the organisation's tenant applied, which
-- each application advances in its own transaction, so that an event read
-- twice, or by two instances, has one effect.
CREATE TABLE kernel_positions (
    organization_id uuid        PRIMARY KEY REFERENCES organizations (organization_id) ON DELETE CASCADE,
    position        text        NOT NULL,
    advanced_at     timestamptz NOT NULL DEFAULT now()
);

CALL provatia_isolate('kernel_positions');

GRANT SELECT, INSERT, UPDATE (position, advanced_at) ON kernel_positions
    TO provatia_platform_organization;

-- The idempotency key a request to a staff endpoint that creates a
-- resource or acts on one carried, kept apart for each organisation for 24
-- hours, with the digest of the request and the identifier, as the API
-- writes it, of the resource it created or acted on. A key is claimed
-- first in the transaction of its change, its resource set before the
-- transaction commits, so a repeat that arrives meanwhile waits for it and
-- then finds the resource.
CREATE TABLE idempotency_keys (
    organization_id uuid        NOT NULL REFERENCES organizations (organization_id) ON DELETE CASCADE,
    key             text        NOT NULL CHECK (octet_length(key) BETWEEN 1 AND 255),
    request_hash    bytea       NOT NULL,
    resource        text,
    created_at      timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (organization_id, key)
);

-- The queue deletes the expired, and looks for the first to expire.
CREATE INDEX idempotency_keys_age ON idempotency_keys (organization_id, created_at);

CALL provatia_isolate('idempotency_keys');

GRANT SELECT, INSERT, UPDATE (request_hash, resource, created_at), DELETE ON idempotency_keys
    TO provatia_platform_organization;
