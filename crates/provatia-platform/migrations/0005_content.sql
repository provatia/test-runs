-- Content: what the assessment platform keeps of the content the kernel
-- holds for it: the assemblies and the templates of the tests and the
-- question sets it wrote, the outlines of the tests it listed, the previews
-- it started, and the deletions it asked for.

-- What each version of a test the assessment platform wrote was
-- assembled from, in the form the API returns it, by the test's identifier
-- in the kernel, with what its papers are worth, none where every candidate's
-- is worth the same or an item declares no maximum, and with the identifiers
-- of the scores by topic of this version and those before it. The kernel holds
-- the test; the assembly goes with it.
CREATE TABLE assemblies (
    organization_id   uuid    NOT NULL REFERENCES organizations (organization_id) ON DELETE CASCADE,
    test_id           text    NOT NULL,
    version           integer NOT NULL CHECK (version >= 1),
    qti_identifier    text    NOT NULL,
    assembly          jsonb   NOT NULL,
    paper_points      jsonb,
    topic_identifiers jsonb   NOT NULL,
    PRIMARY KEY (organization_id, test_id, version)
);

CALL provatia_isolate('assemblies');

GRANT SELECT, INSERT, DELETE ON assemblies TO provatia_platform_organization;

-- The template of each test that was made from one, by the test's identifier
-- in the kernel; a later release may no longer have the template. It goes
-- with the test.
CREATE TABLE template_tests (
    organization_id uuid NOT NULL REFERENCES organizations (organization_id) ON DELETE CASCADE,
    test_id         text NOT NULL,
    template        text NOT NULL,
    PRIMARY KEY (organization_id, test_id)
);

CALL provatia_isolate('template_tests');

GRANT SELECT, INSERT, DELETE ON template_tests TO provatia_platform_organization;

-- What each version of a question set was made of, in the form the API
-- returns it, by the section's identifier in the kernel, with the version of
-- each of its items that it holds, in order, the most points to reach in it,
-- none where they are not the same for every candidate or an item declares no
-- maximum, and what one answer in it gives, empty where that is not known of
-- every item. It goes with the section.
CREATE TABLE question_sets (
    organization_id uuid             NOT NULL REFERENCES organizations (organization_id) ON DELETE CASCADE,
    section_id      text             NOT NULL,
    version         integer          NOT NULL CHECK (version >= 1),
    qti_identifier  text             NOT NULL,
    question_set    jsonb            NOT NULL,
    item_versions   integer[]        NOT NULL,
    points          double precision,
    answer_points   jsonb            NOT NULL,
    PRIMARY KEY (organization_id, section_id, version)
);

CALL provatia_isolate('question_sets');

GRANT SELECT, INSERT, DELETE ON question_sets TO provatia_platform_organization;

-- The outline of each test version a list of tests has shown, by the test's
-- identifier in the kernel and the number of its version: its test-level
-- outcome declarations and its test parts and sections, in the form the API
-- returns it. A version never changes, so its outline is taken from the
-- kernel once; the outlines of a test go with it.
CREATE TABLE test_outlines (
    organization_id uuid    NOT NULL REFERENCES organizations (organization_id) ON DELETE CASCADE,
    test_id         text    NOT NULL,
    version         integer NOT NULL CHECK (version >= 1),
    outline         jsonb   NOT NULL,
    PRIMARY KEY (organization_id, test_id, version)
);

CALL provatia_isolate('test_outlines');

GRANT SELECT, INSERT, DELETE ON test_outlines TO provatia_platform_organization;

-- Each preview attempt of a test version or an item version a
-- request started, until the queue has removed what the kernel holds for
-- it, which bears the preview's identifier. test_id is the test previewed;
-- a preview of an item has a test of its own, of that one item, and none
-- here.
CREATE TABLE previews (
    organization_id uuid        NOT NULL REFERENCES organizations (organization_id) ON DELETE CASCADE,
    preview_id      uuid        NOT NULL,
    test_id         text,
    started_at      timestamptz NOT NULL,
    ended_at        timestamptz,
    PRIMARY KEY (organization_id, preview_id)
);

CALL provatia_isolate('previews');

GRANT SELECT, INSERT, UPDATE (ended_at), DELETE ON previews
    TO provatia_platform_organization;

-- Each content object the kernel is asked to delete, from before it is asked
-- until the deletion is recorded or known not to be carried out, with who
-- asked for it, so that a deletion whose answer was lost is recorded too.
CREATE TABLE content_deletions (
    organization_id uuid        NOT NULL REFERENCES organizations (organization_id) ON DELETE CASCADE,
    content_id      text        NOT NULL,
    -- What its record names, once the kernel holds it no more.
    qti_identifier  text        NOT NULL,
    actor           text        NOT NULL CHECK (actor IN ('staff_member', 'platform_credential')),
    actor_id        uuid        NOT NULL,
    asked_at        timestamptz NOT NULL,
    PRIMARY KEY (organization_id, content_id)
);

CALL provatia_isolate('content_deletions');

GRANT SELECT, INSERT, UPDATE (qti_identifier, actor, actor_id, asked_at), DELETE ON content_deletions TO provatia_platform_organization;
