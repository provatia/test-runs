//! What a test version pins, resolved when the version is created and never
//! changed: the item version of each of its item references, and the
//! version of each section document and stimulus it references.

use std::collections::{BTreeMap, BTreeSet};

use provatia_qti::Identifier;
use serde::Serialize;
use utoipa::ToSchema;
use uuid::Uuid;

use super::Location;
use super::versions::HeldVersion;
use crate::api::problem::{ApiError, Code};
use crate::database::Transaction;
use crate::id::{ItemId, RootId, SectionId, StimulusId, TenantId, TestId};

/// The item version a test version pins for one of its item references.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub(crate) struct PinnedItem {
    /// The identifier of the item reference in the test.
    #[schema(value_type = String)]
    pub(crate) reference: Identifier,
    /// The item.
    pub(crate) item: ItemId,
    /// The number of the pinned version.
    #[schema(minimum = 1)]
    pub(crate) version: i32,
}

/// A section version a test version pins.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct PinnedSection {
    /// The section.
    section: SectionId,
    /// The number of the pinned version.
    #[schema(minimum = 1)]
    version: i32,
    /// The path the test's root holds it at, where a reference of the test,
    /// or of another of its sections, leads.
    path: String,
}

/// A stimulus version a test version pins.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct PinnedStimulus {
    /// The stimulus.
    pub(crate) stimulus: StimulusId,
    /// The number of the pinned version.
    #[schema(minimum = 1)]
    pub(crate) version: i32,
}

/// A section or stimulus version that a test version pins, by the path at
/// which the test's root holds it: its content object and its number.
type PinnedDocument = (String, (Uuid, i32));

/// What a test version pins, each with the path at which the test's root
/// holds it.
#[derive(Debug, Default)]
pub(super) struct Pins {
    /// The item version of each item reference.
    pub(super) items: Vec<(String, PinnedItem)>,
    /// The section and stimulus versions, each a content object and the
    /// number of its version, by path.
    pub(super) documents: BTreeMap<String, (Uuid, i32)>,
}

/// The identifier of an item reference, or none for a section or a stimulus,
/// with the content object and the number of the version it leads to.
pub(super) type PinnedReferences = BTreeSet<(Option<String>, Uuid, i32)>;

impl Pins {
    /// What is pinned, as [`list_references`] gives it.
    pub(super) fn references(&self) -> PinnedReferences {
        let items = self.items.iter().map(|(_, pinned)| {
            let reference = pinned.reference.as_str().to_owned();
            (Some(reference), pinned.item.uuid(), pinned.version)
        });
        let documents = self.documents.values();
        items
            .chain(documents.map(|(id, version)| (None, *id, *version)))
            .collect()
    }
}

/// The versions that the tests and section documents of one creation lead to
/// at most, each counted for every reference and path of every one that leads
/// to it. Those that share a section document multiply what it refers to, so
/// that a small package could pin millions; the largest test of the simulated
/// programmes pins 738.
const MAX_PINNED: usize = 100_000;

/// Refuses a creation whose tests and section documents lead to `pinned`
/// versions, when they are more than [`MAX_PINNED`].
pub(super) fn refuse_many(pinned: usize) -> Result<(), ApiError> {
    if pinned <= MAX_PINNED {
        return Ok(());
    }
    Err(ApiError::new(
        Code::InvalidContent,
        "the tests and section documents sent lead to more than 100,000 items, section documents, \
         and stimuli, each counted for every one that leads to it: send fewer at once, or divide them",
    ))
}

/// A test version: the test, and the number of the version.
pub(super) type TestVersion = (TestId, i32);

/// Stores each of `pinned`, an item version with the test version that pins
/// it and the path the test's root holds it at.
pub(super) async fn insert_items(
    transaction: &mut Transaction,
    tenant: TenantId,
    pinned: &[(TestVersion, (String, PinnedItem))],
) -> Result<(), sqlx::Error> {
    let mut tests = Vec::with_capacity(pinned.len());
    let mut test_versions = Vec::with_capacity(pinned.len());
    let mut references = Vec::with_capacity(pinned.len());
    let mut items = Vec::with_capacity(pinned.len());
    let mut item_versions = Vec::with_capacity(pinned.len());
    let mut paths = Vec::with_capacity(pinned.len());
    for ((test, test_version), (path, item)) in pinned {
        tests.push(test.uuid());
        test_versions.push(*test_version);
        references.push(item.reference.as_str());
        items.push(item.item.uuid());
        item_versions.push(item.version);
        paths.push(path.as_str());
    }
    sqlx::query(
        "INSERT INTO test_version_items (tenant_id, test_id, test_version, reference, item_id, item_version, path)
         SELECT $1, pinned.*
         FROM unnest($2::uuid[], $3::integer[], $4::text[], $5::uuid[], $6::integer[], $7::text[]) AS pinned",
    )
    .bind(tenant.uuid())
    .bind(&tests)
    .bind(&test_versions)
    .bind(&references)
    .bind(&items)
    .bind(&item_versions)
    .bind(&paths)
    .execute(&mut **transaction)
    .await?;
    Ok(())
}

/// Stores each of `pinned`, a section or stimulus version, named by its
/// content object and number, with the test version that pins it and the
/// path the test's root holds it at.
pub(super) async fn insert_documents(
    transaction: &mut Transaction,
    tenant: TenantId,
    pinned: &[(TestVersion, PinnedDocument)],
) -> Result<(), sqlx::Error> {
    let mut tests = Vec::with_capacity(pinned.len());
    let mut test_versions = Vec::with_capacity(pinned.len());
    let mut documents = Vec::with_capacity(pinned.len());
    let mut document_versions = Vec::with_capacity(pinned.len());
    let mut paths = Vec::with_capacity(pinned.len());
    for ((test, test_version), (path, (document, version))) in pinned {
        tests.push(test.uuid());
        test_versions.push(*test_version);
        documents.push(*document);
        document_versions.push(*version);
        paths.push(path.as_str());
    }
    sqlx::query(
        "INSERT INTO test_version_documents (tenant_id, test_id, test_version, content_id, content_version, path)
         SELECT $1, pinned.* FROM unnest($2::uuid[], $3::integer[], $4::uuid[], $5::integer[], $6::text[]) AS pinned",
    )
    .bind(tenant.uuid())
    .bind(&tests)
    .bind(&test_versions)
    .bind(&documents)
    .bind(&document_versions)
    .bind(&paths)
    .execute(&mut **transaction)
    .await?;
    Ok(())
}

/// Gives each test of `versions`, its latest version, who, other than
/// processing, scores an outcome of that version or of one of `pinned`, the
/// item versions it pins.
pub(super) async fn update_scorers(
    transaction: &mut Transaction,
    versions: &[TestVersion],
    pinned: &[(TestVersion, (String, PinnedItem))],
) -> Result<(), sqlx::Error> {
    let own = versions
        .iter()
        .map(|(test, version)| (test.uuid(), test.uuid(), *version));
    let items = pinned
        .iter()
        .map(|((test, _), (_, item))| (test.uuid(), item.item.uuid(), item.version));
    let (tests, contents, numbers): (Vec<Uuid>, Vec<Uuid>, Vec<i32>) = own.chain(items).collect();
    sqlx::query(
        "UPDATE content_objects AS held SET external_scored = scored.external_scored
         FROM (SELECT test_id, array_remove(array_agg(DISTINCT scorer ORDER BY scorer), NULL) AS external_scored
               FROM unnest($1::uuid[], $2::uuid[], $3::integer[]) AS scoring (test_id, content_id, version)
               JOIN content_versions v USING (content_id, version)
               LEFT JOIN LATERAL unnest(v.external_scored) AS scorer ON true
               GROUP BY test_id) AS scored
         WHERE held.content_id = scored.test_id AND held.external_scored <> scored.external_scored",
    )
    .bind(&tests)
    .bind(&contents)
    .bind(&numbers)
    .execute(&mut **transaction)
    .await?;
    Ok(())
}

/// The items each of the test versions `versions` pins, with its test, in
/// order of reference identifier.
pub(super) async fn list(
    transaction: &mut Transaction,
    versions: &[(TestId, i32)],
) -> Result<Vec<(TestId, PinnedItem)>, sqlx::Error> {
    let (tests, numbers) = unzipped(versions);
    let pins: Vec<Pin> = sqlx::query_as(
        "SELECT p.test_id AS test, p.reference, p.item_id AS item, p.item_version AS version
         FROM test_version_items p
         JOIN unnest($1::uuid[], $2::integer[]) AS listed (test_id, test_version) USING (test_id, test_version)
         WHERE p.test_id = ANY($1)
         ORDER BY p.reference",
    )
    .bind(&tests)
    .bind(&numbers)
    .fetch_all(&mut **transaction)
    .await?;
    Ok(pins
        .into_iter()
        .map(|pin| {
            (
                pin.test,
                PinnedItem {
                    reference: pin.reference,
                    item: pin.item,
                    version: pin.version,
                },
            )
        })
        .collect())
}

/// The section versions each of the test versions `versions` pins, with
/// its test, each at every path the test's root holds it at, in order of
/// that path.
pub(super) async fn list_sections(
    transaction: &mut Transaction,
    versions: &[(TestId, i32)],
) -> Result<Vec<(TestId, PinnedSection)>, sqlx::Error> {
    let (tests, numbers) = unzipped(versions);
    let pins: Vec<(Uuid, Uuid, i32, String)> = sqlx::query_as(
        "SELECT p.test_id, p.content_id, p.content_version, p.path
         FROM test_version_documents p
         JOIN unnest($1::uuid[], $2::integer[]) AS listed (test_id, test_version) USING (test_id, test_version)
         JOIN content_objects o ON o.tenant_id = p.tenant_id AND o.content_id = p.content_id
         WHERE p.test_id = ANY($1) AND o.kind = 'section'
         ORDER BY p.path",
    )
    .bind(&tests)
    .bind(&numbers)
    .fetch_all(&mut **transaction)
    .await?;
    Ok(pins
        .into_iter()
        .map(|(test, section, version, path)| {
            let pinned = PinnedSection {
                section: SectionId::from(section),
                version,
                path,
            };
            (TestId::from(test), pinned)
        })
        .collect())
}

/// The stimulus versions each of the test versions `versions` pins, with
/// its test, in order of the path of the pinned version.
pub(super) async fn list_stimuli(
    transaction: &mut Transaction,
    versions: &[(TestId, i32)],
) -> Result<Vec<(TestId, PinnedStimulus)>, sqlx::Error> {
    let (tests, numbers) = unzipped(versions);
    let pins: Vec<(Uuid, Uuid, i32, String)> = sqlx::query_as(
        "SELECT DISTINCT p.test_id, p.content_id, p.content_version, v.path
         FROM test_version_documents p
         JOIN unnest($1::uuid[], $2::integer[]) AS listed (test_id, test_version) USING (test_id, test_version)
         JOIN content_objects o ON o.tenant_id = p.tenant_id AND o.content_id = p.content_id
         JOIN content_versions v
           ON v.tenant_id = p.tenant_id AND v.content_id = p.content_id AND v.version = p.content_version
         WHERE p.test_id = ANY($1) AND o.kind = 'stimulus'
         ORDER BY v.path",
    )
    .bind(&tests)
    .bind(&numbers)
    .fetch_all(&mut **transaction)
    .await?;
    Ok(pins
        .into_iter()
        .map(|(test, stimulus, version, _)| {
            let stimulus = StimulusId::from(stimulus);
            (TestId::from(test), PinnedStimulus { stimulus, version })
        })
        .collect())
}

/// The stimuli that `versions` of `test`, in the order of precedence, pin, each
/// with the latest version that the last of those that pin it pins.
pub(crate) async fn list_last_stimuli(
    transaction: &mut Transaction,
    test: TestId,
    versions: &[i32],
) -> Result<BTreeMap<StimulusId, i32>, sqlx::Error> {
    let pins: Vec<(Uuid, i32)> = sqlx::query_as(
        "SELECT DISTINCT ON (p.content_id) p.content_id, p.content_version
         FROM unnest($2::integer[]) WITH ORDINALITY AS named (test_version, place)
         JOIN test_version_documents p USING (test_version)
         JOIN content_objects o USING (tenant_id, content_id)
         WHERE p.test_id = $1 AND o.kind = 'stimulus'
         ORDER BY p.content_id, named.place DESC, p.content_version DESC",
    )
    .bind(test.uuid())
    .bind(versions)
    .fetch_all(&mut **transaction)
    .await?;
    Ok(pins
        .into_iter()
        .map(|(stimulus, version)| (StimulusId::from(stimulus), version))
        .collect())
}

/// The stimulus version that `versions` of `test`, in the order of precedence,
/// pin for each of `locations`, a root and a path within it, at which one of
/// them pins one: one stored there, or else one stored where the version lies
/// that an import found the document there to be already. It is that of the last
/// of them that pins the stimulus, wherever it was stored. Each has the
/// location.
pub(super) async fn list_stimuli_at(
    transaction: &mut Transaction,
    test: TestId,
    versions: &[i32],
    locations: &[(RootId, &str)],
) -> Result<Vec<(RootId, String, StimulusId, i32)>, sqlx::Error> {
    let (roots, paths): (Vec<Uuid>, Vec<&str>) = locations
        .iter()
        .map(|(root, path)| (root.uuid(), *path))
        .unzip();
    let pins: Vec<(Uuid, String, Uuid, i32)> = sqlx::query_as(
        "SELECT DISTINCT ON (root_id, path) root_id, path, content_id, content_version
         FROM (
             SELECT held.root_id, held.path, p.content_id, p.content_version, named.place, at.nearness,
                    max(at.nearness) OVER (PARTITION BY held.root_id, held.path) AS nearest
             FROM unnest($2::integer[]) WITH ORDINALITY AS named (test_version, place)
             JOIN test_version_documents p USING (test_version)
             JOIN content_versions v
               ON v.tenant_id = p.tenant_id AND v.content_id = p.content_id AND v.version = p.content_version
             JOIN root_paths held ON held.tenant_id = p.tenant_id AND held.content_id = p.content_id
             LEFT JOIN content_versions found
               ON found.tenant_id = held.tenant_id AND found.content_id = held.content_id
                  AND found.version = held.unchanged_version
             CROSS JOIN LATERAL (
                 SELECT CASE (v.root_id, v.path)
                        WHEN (held.root_id, held.path) THEN 2
                        WHEN (found.root_id, found.path) THEN 1
                        ELSE 0 END AS nearness) at
             WHERE p.test_id = $1
               AND (held.root_id, held.path) IN (SELECT * FROM unnest($3::uuid[], $4::text[]))
         ) pins
         WHERE nearest > 0
         ORDER BY root_id, path, place DESC, nearness DESC, content_version DESC",
    )
    .bind(test.uuid())
    .bind(versions)
    .bind(&roots)
    .bind(&paths)
    .fetch_all(&mut **transaction)
    .await?;
    Ok(pins
        .into_iter()
        .map(|(root, path, stimulus, version)| {
            (
                RootId::from(root),
                path,
                StimulusId::from(stimulus),
                version,
            )
        })
        .collect())
}

/// The item, section, and stimulus versions version `version` of `test`
/// pins, each a content object, the number of its version, and a path the
/// test's root holds it at.
pub(super) async fn list_paths(
    transaction: &mut Transaction,
    test: TestId,
    version: i32,
) -> Result<Vec<(Uuid, i32, String)>, sqlx::Error> {
    sqlx::query_as(
        "SELECT item_id, item_version, path FROM test_version_items
         WHERE test_id = $1 AND test_version = $2
         UNION
         SELECT content_id, content_version, path FROM test_version_documents
         WHERE test_id = $1 AND test_version = $2",
    )
    .bind(test.uuid())
    .bind(version)
    .fetch_all(&mut **transaction)
    .await
}

/// What each of the test versions `versions` pins: the content object and the
/// number of the version of each item reference, by its identifier, and of
/// each section and stimulus.
pub(super) async fn list_references(
    transaction: &mut Transaction,
    versions: &[(TestId, i32)],
) -> Result<BTreeMap<TestId, PinnedReferences>, sqlx::Error> {
    let (tests, numbers) = unzipped(versions);
    let pinned: Vec<(Uuid, Option<String>, Uuid, i32)> = sqlx::query_as(
        "WITH listed AS (SELECT * FROM unnest($1::uuid[], $2::integer[]) AS listed (test_id, test_version))
         SELECT test_id, reference, item_id, item_version
         FROM test_version_items JOIN listed USING (test_id, test_version)
         WHERE test_id = ANY($1)
         UNION ALL
         SELECT test_id, NULL, content_id, content_version
         FROM test_version_documents JOIN listed USING (test_id, test_version)
         WHERE test_id = ANY($1)",
    )
    .bind(&tests)
    .bind(&numbers)
    .fetch_all(&mut **transaction)
    .await?;
    let mut references: BTreeMap<TestId, PinnedReferences> = BTreeMap::new();
    for (test, reference, content, version) in pinned {
        let of_test = references.entry(TestId::from(test)).or_default();
        of_test.insert((reference, content, version));
    }
    Ok(references)
}

/// The memory that versions `versions` of `test`, all that they pin, and the
/// item versions `items` take once read, in bytes, each counted once.
pub(super) async fn load_memory(
    transaction: &mut Transaction,
    (test, versions): (TestId, &[i32]),
    items: impl IntoIterator<Item = (ItemId, i32)>,
) -> Result<u64, sqlx::Error> {
    let (items, numbers): (Vec<Uuid>, Vec<i32>) = items
        .into_iter()
        .map(|(item, version)| (item.uuid(), version))
        .unzip();
    let memory: i64 = sqlx::query_scalar(
        "SELECT coalesce(sum(memory), 0)::bigint FROM content_versions
         WHERE (content_id, version) IN (
             SELECT $1, unnest($2::integer[])
             UNION ALL
             SELECT item_id, item_version FROM test_version_items
             WHERE test_id = $1 AND test_version = ANY($2)
             UNION ALL
             SELECT content_id, content_version FROM test_version_documents
             WHERE test_id = $1 AND test_version = ANY($2)
             UNION ALL
             SELECT * FROM unnest($3::uuid[], $4::integer[]))",
    )
    .bind(test.uuid())
    .bind(versions)
    .bind(&items)
    .bind(&numbers)
    .fetch_one(&mut **transaction)
    .await?;
    Ok(u64::try_from(memory).unwrap_or(u64::MAX))
}

/// The section versions version `version` of `test` pins, each with a path
/// the test's root holds it at, where it is stored, and its document.
pub(super) async fn list_section_documents(
    transaction: &mut Transaction,
    test: TestId,
    version: i32,
) -> Result<Vec<(String, Location, String)>, sqlx::Error> {
    let rows: Vec<(String, Uuid, String, String)> = sqlx::query_as(
        "SELECT p.path, v.root_id, v.path, v.document
         FROM test_version_documents p
         JOIN content_versions v
           ON v.tenant_id = p.tenant_id AND v.content_id = p.content_id AND v.version = p.content_version
         JOIN content_objects o ON o.tenant_id = p.tenant_id AND o.content_id = p.content_id
         WHERE p.test_id = $1 AND p.test_version = $2 AND o.kind = 'section'",
    )
    .bind(test.uuid())
    .bind(version)
    .fetch_all(&mut **transaction)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(held, root, path, document)| {
            let root = RootId::from(root);
            (held, Location { root, path }, document)
        })
        .collect())
}

/// The versions of items, section documents, and shared stimuli version
/// `version` of `test` pins, each at every path the test's root holds it at.
pub(super) async fn list_held(
    transaction: &mut Transaction,
    test: TestId,
    version: i32,
) -> Result<Vec<HeldVersion>, sqlx::Error> {
    sqlx::query_as(
        "SELECT t.root_id AS held_root, pinned.path AS held_path, o.kind,
                v.content_id AS id, v.version, v.root_id, v.path, v.memory, v.text_bytes
         FROM (SELECT item_id AS content_id, item_version AS version, path FROM test_version_items
               WHERE test_id = $1 AND test_version = $2
               UNION
               SELECT content_id, content_version, path FROM test_version_documents
               WHERE test_id = $1 AND test_version = $2) pinned
         JOIN content_versions v USING (content_id, version)
         JOIN content_objects o USING (tenant_id, content_id)
         JOIN content_versions t ON t.tenant_id = v.tenant_id AND t.content_id = $1 AND t.version = $2",
    )
    .bind(test.uuid())
    .bind(version)
    .fetch_all(&mut **transaction)
    .await
}

/// The test versions that pin a version of the content object `id`, each a
/// test and the number of its version, in order of test and version.
pub(super) async fn list_pinning(
    transaction: &mut Transaction,
    id: Uuid,
) -> Result<Vec<(TestId, i32)>, sqlx::Error> {
    let pinning: Vec<(Uuid, i32)> = sqlx::query_as(
        "SELECT test_id, test_version FROM test_version_items WHERE item_id = $1
         UNION
         SELECT test_id, test_version FROM test_version_documents WHERE content_id = $1
         ORDER BY test_id, test_version",
    )
    .bind(id)
    .fetch_all(&mut **transaction)
    .await?;
    Ok(pinning
        .into_iter()
        .map(|(test, version)| (TestId::from(test), version))
        .collect())
}

/// Deletes what every version of `test` pins.
pub(super) async fn delete_by_test(
    transaction: &mut Transaction,
    test: TestId,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM test_version_items WHERE test_id = $1")
        .bind(test.uuid())
        .execute(&mut **transaction)
        .await?;
    sqlx::query("DELETE FROM test_version_documents WHERE test_id = $1")
        .bind(test.uuid())
        .execute(&mut **transaction)
        .await?;
    Ok(())
}

/// A row of the pins [`list`] reads.
#[derive(sqlx::FromRow)]
struct Pin {
    #[sqlx(try_from = "Uuid")]
    test: TestId,
    #[sqlx(try_from = "String")]
    reference: Identifier,
    #[sqlx(try_from = "Uuid")]
    item: ItemId,
    version: i32,
}

/// The tests of `versions` and the numbers of their versions, as the arrays
/// a query joins as a table. Such a query also asks for the tests by `= ANY`:
/// PostgreSQL plans for the values that names, knows none that `unnest`
/// returns, and would read every pin of the table where its statistics hold
/// those of a few tests.
fn unzipped(versions: &[(TestId, i32)]) -> (Vec<Uuid>, Vec<i32>) {
    versions
        .iter()
        .map(|(test, version)| (test.uuid(), *version))
        .unzip()
}
