-- Content: roots, content objects and their immutable versions, the topics of
-- items, assets, the parts of documents, the paths that place documents, assets, and parts in a
-- root, the module locations of each item version, the item, section, and
-- stimulus versions each test version pins, the paths each item and section
-- refers to, and the manifest of the package each import created its root
-- from.

-- A root holds documents and assets at paths, as a package does.
CREATE TABLE content_roots (
    tenant_id  uuid        NOT NULL REFERENCES tenants (tenant_id),
    root_id    uuid        NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (tenant_id, root_id)
);

-- A topic that at least one item of the tenant has. An item has at most one,
-- which none of its versions holds.
CREATE TABLE topics (
    tenant_id uuid NOT NULL REFERENCES tenants (tenant_id),
    topic_id  uuid NOT NULL,
    -- The text as the first item that had it was given it.
    topic     text NOT NULL,
    -- The text in lower case and Unicode Normalization Form C: topics that
    -- differ in these alone are one.
    key       text NOT NULL,
    PRIMARY KEY (tenant_id, topic_id),
    UNIQUE (tenant_id, key)
);

-- An item, a test, a section, or a stimulus. Its QTI identifier is unique
-- among the tenant's content of its kind: a document declaring one in use is
-- refused.
CREATE TABLE content_objects (
    tenant_id      uuid        NOT NULL REFERENCES tenants (tenant_id),
    content_id     uuid        NOT NULL,
    kind           text        NOT NULL CHECK (kind IN ('item', 'test', 'section', 'stimulus')),
    qti_identifier text        NOT NULL,
    -- The title of its latest version, which the content list looks for a
    -- text in without reading a version of each object.
    title          text        NOT NULL,
    -- The kinds of interaction its latest version holds, as the content list
    -- names and looks for them, when it is an item.
    interactions   text[],
    -- The maximum its latest version declares for its SCORE, which the
    -- content list names, when it is an item that declares one.
    maximum_score  double precision,
    -- What one answer to its latest version gives its SCORE, the minimum and
    -- the maximum of each range, which the content list names, when it is an
    -- item: none where its document does not show it.
    answer_scores  jsonb,
    -- Who, other than processing, scores an outcome of its latest version or
    -- of an item that version pins, as external-scored names them, when it is
    -- a test.
    external_scored text[],
    topic_id       uuid,
    created_at     timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (tenant_id, content_id),
    CHECK ((interactions IS NOT NULL) = (kind = 'item')),
    CHECK (maximum_score IS NULL OR kind = 'item'),
    CHECK ((answer_scores IS NOT NULL) = (kind = 'item')),
    CHECK ((external_scored IS NOT NULL) = (kind = 'test')),
    CHECK (topic_id IS NULL OR kind = 'item'),
    FOREIGN KEY (tenant_id, topic_id) REFERENCES topics (tenant_id, topic_id),
    -- In this order, the content list finds the objects of a QTI identifier
    -- of every kind too.
    CONSTRAINT content_objects_qti_identifier UNIQUE (tenant_id, qti_identifier, kind)
);

-- The content list finds the objects of a kind, in order of identifier.
CREATE INDEX content_objects_kind ON content_objects (tenant_id, kind, content_id);

-- The content list finds the items of a topic, in order of identifier.
CREATE INDEX content_objects_topic ON content_objects (tenant_id, topic_id, content_id)
    WHERE topic_id IS NOT NULL;

-- A version of a content object: the document as submitted, byte for byte,
-- which never changes, at a path in a root.
CREATE TABLE content_versions (
    tenant_id  uuid    NOT NULL,
    content_id uuid    NOT NULL,
    version    integer NOT NULL CHECK (version > 0),
    root_id    uuid    NOT NULL,
    path       text    NOT NULL,
    title      text    NOT NULL,
    document   text    NOT NULL,
    -- The memory that the document takes once read with its parts, in bytes:
    -- a test takes that of each version it pins with its own.
    memory     bigint  NOT NULL CHECK (memory > 0),
    -- The bytes of the document with its parts in place, which a candidate is
    -- sent at each reference to it.
    text_bytes bigint  NOT NULL CHECK (text_bytes > 0),
    -- Who, other than processing, scores an outcome that the document itself
    -- declares, as external-scored names them.
    external_scored text[] NOT NULL,
    -- What is wrong with the key of an item, if anything is: no response
    -- scores, or else no candidate can give one of its values.
    key_fault  text    CHECK (key_fault IN ('scores_nobody', 'unmatched_key')),
    -- The kinds of companion material an item declares.
    companion_materials text[] NOT NULL,
    -- Whether the import of a package that created the root stored it, so
    -- that an export declares it with the resource it was imported with.
    imported   boolean NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (tenant_id, content_id, version),
    FOREIGN KEY (tenant_id, content_id) REFERENCES content_objects (tenant_id, content_id),
    FOREIGN KEY (tenant_id, root_id) REFERENCES content_roots (tenant_id, root_id)
);

-- A root's file at a path is looked up by root and path.
CREATE INDEX content_versions_path ON content_versions (tenant_id, root_id, path);

-- An asset: a file that content refers to, at a path in a root, of which its
-- identifier is made. Its bytes are in the object store at a key made of their
-- SHA-256 digest and the object of the write that stored them, which assets of
-- a tenant with the same bytes share.
CREATE TABLE assets (
    tenant_id    uuid        NOT NULL,
    asset_id     uuid        NOT NULL,
    root_id      uuid        NOT NULL,
    path         text        NOT NULL,
    digest       bytea       NOT NULL CHECK (length(digest) = 32),
    object_id    uuid        NOT NULL,
    media_type   text        NOT NULL,
    size         bigint      NOT NULL CHECK (size >= 0),
    -- The format of the image the bytes hold, as their content identifies
    -- it, and the image's size in pixels where its format gives one; all
    -- null for bytes that hold no image a browser shows.
    image_type   text,
    image_width  bigint      CHECK (image_width BETWEEN 0 AND 4294967295),
    image_height bigint      CHECK (image_height BETWEEN 0 AND 4294967295),
    -- The paths of the files that a stylesheet names, which it loads; null for
    -- any other file.
    loads        text[],
    -- Whether no module loads it by a reference of its own: a document of the
    -- root has named it, other than as a module of a portable custom interaction
    -- or a module resolution file, since another question may show it, or its
    -- package declares it as a file for no candidate, such as usage data.
    withheld     boolean     NOT NULL,
    created_at   timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (tenant_id, asset_id),
    FOREIGN KEY (tenant_id, root_id) REFERENCES content_roots (tenant_id, root_id),
    CHECK ((image_width IS NULL) = (image_height IS NULL)),
    CHECK (image_type IS NOT NULL OR image_width IS NULL)
);

-- A root's asset at a path is looked up by root and path.
CREATE INDEX assets_path ON assets (tenant_id, root_id, path);

-- A write finds an asset with the same bytes by digest, and the object
-- store collection the asset that names an object.
CREATE INDEX assets_object ON assets (tenant_id, digest, object_id);

-- What each path of a root holds: one content object, one asset, or one
-- part, so a reference by relative path within the root resolves to one
-- thing. A path holds the versions of a content object stored at it, or the
-- one version of an item or a section placed at it, which another root
-- stores, or the version that an import found its document to be already,
-- which another root stores too, until one is stored at the path.
CREATE TABLE root_paths (
    tenant_id      uuid    NOT NULL,
    root_id        uuid    NOT NULL,
    path           text    NOT NULL,
    content_id     uuid,
    -- The number of the version placed at the path.
    placed_version integer,
    -- The number of the version that the document of a package at the path was
    -- when the package was imported, of which the import stored none.
    unchanged_version integer,
    asset_id       uuid,
    -- Whether the path holds a part, which parts keeps under the path.
    part           boolean NOT NULL,
    CONSTRAINT root_paths_path PRIMARY KEY (tenant_id, root_id, path),
    CHECK (num_nonnulls(content_id, asset_id) + part::integer = 1),
    CHECK (num_nonnulls(placed_version, unchanged_version) <= num_nonnulls(content_id)),
    FOREIGN KEY (tenant_id, root_id) REFERENCES content_roots (tenant_id, root_id),
    FOREIGN KEY (tenant_id, content_id) REFERENCES content_objects (tenant_id, content_id),
    FOREIGN KEY (tenant_id, content_id, placed_version) REFERENCES content_versions (tenant_id, content_id, version),
    FOREIGN KEY (tenant_id, content_id, unchanged_version) REFERENCES content_versions (tenant_id, content_id, version),
    FOREIGN KEY (tenant_id, asset_id) REFERENCES assets (tenant_id, asset_id)
);

-- Deleting a content object finds the paths that hold it.
CREATE INDEX root_paths_content ON root_paths (tenant_id, content_id);

-- Deleting an asset checks that no path holds it.
CREATE INDEX root_paths_asset ON root_paths (tenant_id, asset_id) WHERE asset_id IS NOT NULL;

-- A root places a version at one path, and what is placed in it is listed by
-- root.
CREATE UNIQUE INDEX root_paths_placed ON root_paths (tenant_id, root_id, content_id, placed_version)
    WHERE placed_version IS NOT NULL;

-- A part of the documents of a root: a response processing template, a
-- fragment, an outcome declaration, or another file a document includes, as
-- the package the root was imported from holds it. A part never changes and
-- is no content object; a document's inclusions and template location
-- resolve to the parts of its root.
CREATE TABLE parts (
    tenant_id uuid  NOT NULL,
    root_id   uuid  NOT NULL,
    path      text  NOT NULL,
    bytes     bytea NOT NULL,
    PRIMARY KEY (tenant_id, root_id, path),
    FOREIGN KEY (tenant_id, root_id, path) REFERENCES root_paths (tenant_id, root_id, path)
);

-- A module that the portable custom interactions of an item version name,
-- with the paths of the assets of the version's root it is loaded from first
-- and when that fails, each with the seconds a delivery engine waits for it,
-- resolved when the version is stored.
CREATE TABLE item_modules (
    tenant_id             uuid    NOT NULL,
    item_id               uuid    NOT NULL,
    item_version          integer NOT NULL,
    module                text    NOT NULL,
    primary_path          text,
    primary_wait_seconds  bigint  CHECK (primary_wait_seconds >= 0),
    fallback_path         text,
    fallback_wait_seconds bigint  CHECK (fallback_wait_seconds >= 0),
    PRIMARY KEY (tenant_id, item_id, item_version, module),
    CHECK (num_nonnulls(primary_path, fallback_path) > 0),
    CHECK ((primary_path IS NULL) = (primary_wait_seconds IS NULL)),
    CHECK ((fallback_path IS NULL) = (fallback_wait_seconds IS NULL)),
    FOREIGN KEY (tenant_id, item_id, item_version) REFERENCES content_versions (tenant_id, content_id, version)
);

-- The item version a test version pins for each of its item references,
-- resolved when the test version is created, with the path at which the
-- root of the test holds it: that of a reference of a section placed there
-- lies in the directory of that section.
CREATE TABLE test_version_items (
    tenant_id    uuid    NOT NULL,
    test_id      uuid    NOT NULL,
    test_version integer NOT NULL,
    reference    text    NOT NULL,
    item_id      uuid    NOT NULL,
    item_version integer NOT NULL,
    path         text    NOT NULL,
    PRIMARY KEY (tenant_id, test_id, test_version, reference),
    FOREIGN KEY (tenant_id, test_id, test_version) REFERENCES content_versions (tenant_id, content_id, version),
    FOREIGN KEY (tenant_id, item_id, item_version) REFERENCES content_versions (tenant_id, content_id, version)
);

-- Deleting an item finds the test versions that pin its versions.
CREATE INDEX test_version_items_item ON test_version_items (tenant_id, item_id, item_version);

-- A section or stimulus version a test version pins, resolved when the test
-- version is created: the section documents its section references name,
-- and the stimuli the items it pins refer to. Each is the latest version at
-- the path a reference names, so two paths holding versions of one object
-- pin two of its versions, and it is pinned at each path at which the root
-- of the test holds it.
CREATE TABLE test_version_documents (
    tenant_id       uuid    NOT NULL,
    test_id         uuid    NOT NULL,
    test_version    integer NOT NULL,
    content_id      uuid    NOT NULL,
    content_version integer NOT NULL,
    path            text    NOT NULL,
    PRIMARY KEY (tenant_id, test_id, test_version, path),
    FOREIGN KEY (tenant_id, test_id, test_version) REFERENCES content_versions (tenant_id, content_id, version),
    FOREIGN KEY (tenant_id, content_id, content_version) REFERENCES content_versions (tenant_id, content_id, version)
);

-- Deleting a section or a stimulus finds the test versions that pin its
-- versions.
CREATE INDEX test_version_documents_content
    ON test_version_documents (tenant_id, content_id, content_version);

-- A path of its own root that the latest version of an item or a section
-- document refers to: the stimulus of an item, or an item or a section of a
-- section document. What a test refers to, its versions pin.
CREATE TABLE content_references (
    tenant_id  uuid NOT NULL,
    content_id uuid NOT NULL,
    root_id    uuid NOT NULL,
    path       text NOT NULL,
    PRIMARY KEY (tenant_id, content_id, path),
    FOREIGN KEY (tenant_id, content_id) REFERENCES content_objects (tenant_id, content_id)
);

-- What refers to a content object is found by the paths that hold it.
CREATE INDEX content_references_path ON content_references (tenant_id, root_id, path);

-- The manifest of the content package an import created its root from, as
-- the package holds it, so that an export declares the root's documents,
-- parts, and assets with the resources and the metadata they were imported
-- with.
CREATE TABLE package_imports (
    tenant_id uuid NOT NULL,
    root_id   uuid NOT NULL,
    manifest  text NOT NULL,
    PRIMARY KEY (tenant_id, root_id),
    FOREIGN KEY (tenant_id, root_id) REFERENCES content_roots (tenant_id, root_id)
);

ALTER TABLE content_roots ENABLE ROW LEVEL SECURITY;
ALTER TABLE content_roots FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON content_roots
    USING (tenant_id = (SELECT provatia_current_tenant()))
    WITH CHECK (tenant_id = (SELECT provatia_current_tenant()));

ALTER TABLE content_objects ENABLE ROW LEVEL SECURITY;
ALTER TABLE content_objects FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON content_objects
    USING (tenant_id = (SELECT provatia_current_tenant()))
    WITH CHECK (tenant_id = (SELECT provatia_current_tenant()));

ALTER TABLE content_versions ENABLE ROW LEVEL SECURITY;
ALTER TABLE content_versions FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON content_versions
    USING (tenant_id = (SELECT provatia_current_tenant()))
    WITH CHECK (tenant_id = (SELECT provatia_current_tenant()));

ALTER TABLE assets ENABLE ROW LEVEL SECURITY;
ALTER TABLE assets FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON assets
    USING (tenant_id = (SELECT provatia_current_tenant()))
    WITH CHECK (tenant_id = (SELECT provatia_current_tenant()));

ALTER TABLE root_paths ENABLE ROW LEVEL SECURITY;
ALTER TABLE root_paths FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON root_paths
    USING (tenant_id = (SELECT provatia_current_tenant()))
    WITH CHECK (tenant_id = (SELECT provatia_current_tenant()));

ALTER TABLE parts ENABLE ROW LEVEL SECURITY;
ALTER TABLE parts FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON parts
    USING (tenant_id = (SELECT provatia_current_tenant()))
    WITH CHECK (tenant_id = (SELECT provatia_current_tenant()));

ALTER TABLE item_modules ENABLE ROW LEVEL SECURITY;
ALTER TABLE item_modules FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON item_modules
    USING (tenant_id = (SELECT provatia_current_tenant()))
    WITH CHECK (tenant_id = (SELECT provatia_current_tenant()));

ALTER TABLE test_version_items ENABLE ROW LEVEL SECURITY;
ALTER TABLE test_version_items FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON test_version_items
    USING (tenant_id = (SELECT provatia_current_tenant()))
    WITH CHECK (tenant_id = (SELECT provatia_current_tenant()));

ALTER TABLE test_version_documents ENABLE ROW LEVEL SECURITY;
ALTER TABLE test_version_documents FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON test_version_documents
    USING (tenant_id = (SELECT provatia_current_tenant()))
    WITH CHECK (tenant_id = (SELECT provatia_current_tenant()));

ALTER TABLE topics ENABLE ROW LEVEL SECURITY;
ALTER TABLE topics FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON topics
    USING (tenant_id = (SELECT provatia_current_tenant()))
    WITH CHECK (tenant_id = (SELECT provatia_current_tenant()));

ALTER TABLE content_references ENABLE ROW LEVEL SECURITY;
ALTER TABLE content_references FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON content_references
    USING (tenant_id = (SELECT provatia_current_tenant()))
    WITH CHECK (tenant_id = (SELECT provatia_current_tenant()));

ALTER TABLE package_imports ENABLE ROW LEVEL SECURITY;
ALTER TABLE package_imports FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON package_imports
    USING (tenant_id = (SELECT provatia_current_tenant()))
    WITH CHECK (tenant_id = (SELECT provatia_current_tenant()));

-- Content is never updated but for what an object takes from a new version,
-- its title, its kinds of interaction, its maximum score, who scores it, and
-- its references, for the topic of an item, and for whether an asset is
-- withheld from modules: a change is a new version, and a part, an asset, or an
-- import's manifest is replaced by none. A content object is deleted, with its
-- versions, their module locations, its references, the paths that hold it, and
-- what its test versions pin, once no delivery or test version references it.
GRANT SELECT, INSERT ON content_roots, content_objects, content_versions, assets, root_paths, parts,
    item_modules, test_version_items, test_version_documents, content_references, topics, package_imports
    TO provatia_tenant;
GRANT UPDATE (title, interactions, maximum_score, answer_scores, external_scored, topic_id)
    ON content_objects TO provatia_tenant;
GRANT UPDATE (withheld) ON assets TO provatia_tenant;
GRANT DELETE ON content_roots, content_objects, content_versions, assets, root_paths, parts,
    item_modules, test_version_items, test_version_documents, content_references, topics, package_imports
    TO provatia_tenant;
