//! Content versions: reading the document of one, storing a QTI document as
//! the first version of a new content object or as the next version of one,
//! and reading versions back.

use std::borrow::Borrow;
use std::collections::{BTreeMap, BTreeSet};

use axum::extract::Path;
use axum::extract::rejection::PathRejection;
use axum::http::header;
use axum::response::{IntoResponse, Response};
use provatia_qti::{ExternalScored, Identifier, OutcomeDeclaration};
use serde::Deserialize;
use sqlx::types::Json as Jsonb;
use uuid::Uuid;

use super::documents::Measure;
use super::item_summary::ItemSummary;
#[cfg(doc)]
use super::objects::Hold;
use super::presented::{Presented, corrects};
use super::roots::{self, PathHolder};
use super::{Location, modules, referrers, topics};
use crate::api::problem::{ApiCredentialProblems, ApiError, Code, Invalid};
use crate::database::{Transaction, tenant_transaction};
use crate::id::{ContentId, ContentKind, RootId, TenantId};
use crate::tenancy::authentication::Credential;
use crate::tenancy::scope::Scope;

/// The path of a version: the content object's identifier and the version's
/// number.
#[derive(Debug, Deserialize)]
pub(crate) struct VersionPath {
    pub(super) content: String,
    version: String,
}

#[utoipa::path(
    get,
    path = "/content/{content}/versions/{version}",
    operation_id = "get_content_version",
    tag = "content",
    summary = "Retrieve a version of a content object",
    description = "The version's QTI document, byte for byte as it was submitted, through the API or in a package, \
                   but for the rules of a response processing template of the package, which stand in the \
                   place of the reference to it, and for the prefix an import puts before the identifier.",
    params(
        ("content" = ContentId, Path, description = "The content object"),
        ("version" = u32, Path, minimum = 1, description = "The version's number, counted from 1")
    ),
    responses(
        (status = 200, description = "The version's QTI document", body = String, content_type = "application/xml"),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["content:read"])),
)]
pub(crate) async fn get(
    credential: Credential,
    path: Result<Path<VersionPath>, PathRejection>,
) -> Result<Response, ApiError> {
    credential.require(Scope::ContentRead)?;
    let mut transaction = tenant_transaction(&credential.database, credential.tenant).await?;
    let (_, stored) = load(&mut transaction, path?.0).await?;
    transaction.commit().await?;
    Ok(xml_response(stored.document))
}

/// `value`, the parameter `name` of a query, as the number of a version.
///
/// # Errors
///
/// Refuses what is no whole number from 1.
pub(super) fn version_number(name: &str, value: Option<String>) -> Result<Option<i32>, ApiError> {
    value
        .map(|value| value.parse().ok().filter(|version| *version >= 1))
        .map(|version| {
            version.ok_or_else(|| {
                let invalid = Invalid::field(name, "must be a whole number from 1");
                ApiError::invalid_request(vec![invalid])
            })
        })
        .transpose()
}

/// A content version as stored, without its document.
#[derive(Debug, Clone, sqlx::FromRow)]
pub(super) struct StoredVersion {
    /// The content object.
    pub(super) id: Uuid,
    /// Its number.
    pub(super) version: i32,
    /// Where it is.
    #[sqlx(flatten)]
    pub(super) location: Location,
    /// What its document takes.
    #[sqlx(flatten)]
    pub(super) measure: Measure,
}

impl StoredVersion {
    /// The content object, and the number of the version.
    pub(super) fn key(&self) -> (Uuid, i32) {
        (self.id, self.version)
    }
}

/// What a path of a root holds: the latest version of a content object
/// stored at it, or the version placed at it, or the one that the import that
/// created the root found the document there to be already.
#[derive(Debug, sqlx::FromRow)]
pub(super) struct HeldVersion {
    /// The root.
    #[sqlx(try_from = "Uuid")]
    pub(super) held_root: RootId,
    /// The path within the root.
    pub(super) held_path: String,
    /// The kind of the content object.
    pub(super) kind: ContentKind,
    /// The version, with the root and the path it was stored at.
    #[sqlx(flatten)]
    pub(super) stored: StoredVersion,
}

/// A content version as stored, with where it is.
#[derive(Debug, sqlx::FromRow)]
pub(super) struct LocatedVersion {
    /// Its number.
    pub(super) version: i32,
    /// Where it is.
    #[sqlx(flatten)]
    pub(super) location: Location,
    /// The memory that the document takes once read, in bytes.
    #[sqlx(try_from = "i64")]
    pub(super) memory: u64,
    /// The document as stored.
    pub(super) document: String,
}

/// A content version as an export reads it: its object's kind and QTI
/// identifier, and whether the import that created its root stored it.
#[derive(Debug, sqlx::FromRow)]
pub(super) struct ExportedVersion {
    /// The kind of the content object.
    pub(super) kind: ContentKind,
    /// The QTI identifier of the content object.
    pub(super) qti_identifier: String,
    /// The topic of the content object, if it is an item that has one.
    pub(super) topic: Option<String>,
    /// Whether the import that created its root stored the version, so
    /// that the export declares it with the resource of that import.
    pub(super) imported: bool,
    /// The version.
    #[sqlx(flatten)]
    pub(super) version: LocatedVersion,
}

/// The size of a content version's document, with the kind of its object
/// and where it was stored.
#[derive(Debug, sqlx::FromRow)]
pub(super) struct VersionSize {
    /// The version, with where it was stored.
    #[sqlx(flatten)]
    pub(super) stored: StoredVersion,
    /// The kind of the content object.
    pub(super) kind: ContentKind,
    /// The QTI identifier of the content object.
    pub(super) qti_identifier: String,
    /// The size of the document, in bytes.
    pub(super) bytes: i64,
}

impl VersionSize {
    /// The root that the version is taken from.
    pub(super) fn root(&self) -> RootId {
        self.stored.location.root
    }
}

/// A QTI document to store as the first version of a new content object.
#[derive(Debug)]
pub(super) struct NewDocument<'d> {
    /// The new content object.
    pub(super) id: ContentId,
    /// The QTI identifier the document declares.
    pub(super) qti_identifier: &'d Identifier,
    /// The first version.
    pub(super) version: NewVersion<'d>,
}

/// A content object to store before its first version.
#[derive(Debug)]
pub(super) struct NewObject<'d> {
    /// Its identifier.
    pub(super) id: ContentId,
    /// The QTI identifier its document declares.
    pub(super) qti_identifier: &'d Identifier,
    /// The title its document declares.
    pub(super) title: &'d str,
    /// What the kernel says of its document, when it is an item.
    pub(super) item: Option<&'d ItemSummary>,
}

/// A QTI document to store as a version of a content object.
#[derive(Debug)]
pub(super) struct NewVersion<'d> {
    /// The title the document declares.
    pub(super) title: &'d str,
    /// What the kernel says of the document, when it is an item.
    pub(super) item: Option<ItemSummary>,
    /// Who, other than processing, scores an outcome the document declares.
    pub(super) scorers: Vec<&'static str>,
    /// The document as submitted, but for the rules of a template of its
    /// package, which stand in the place of the reference to it.
    pub(super) document: &'d str,
    /// What the document presents ([`super::presented`]).
    pub(super) presented: Presented,
    /// What the document takes.
    pub(super) measure: Measure,
    /// The paths within its root that it refers to other content by, unless
    /// it is a test, whose versions pin what they refer to.
    pub(super) references: BTreeSet<String>,
    /// Whether the import of a package stores it, in the root the import
    /// creates.
    pub(super) imported: bool,
}

/// A version to store of a content object the tenant has, at a path of a
/// root.
#[derive(Debug)]
pub(super) struct NumberedVersion<'d> {
    /// The content object.
    pub(super) id: Uuid,
    /// The number of the version.
    pub(super) version: i32,
    /// The path within the root.
    pub(super) path: &'d str,
    /// The version.
    pub(super) new: NewVersion<'d>,
}

/// Who, other than processing, scores one of `outcomes`, as `external-scored`
/// names them.
pub(super) fn scorers(outcomes: &[OutcomeDeclaration]) -> Vec<&'static str> {
    ExternalScored::ALL
        .iter()
        .copied()
        .filter(|scorer| {
            outcomes
                .iter()
                .any(|outcome| outcome.external_scored == Some(*scorer))
        })
        .map(ExternalScored::token)
        .collect()
}

/// Stores `new` as the next version of its content object at `location`,
/// the first of an object the tenant lacks, returning the version's number.
///
/// # Errors
///
/// Refuses a QTI identifier that another content object of the kind has.
pub(super) async fn insert(
    transaction: &mut Transaction,
    tenant: TenantId,
    location: &Location,
    new: NewDocument<'_>,
) -> Result<i32, ApiError> {
    let id = new.id.uuid;
    let object = NewObject {
        id: new.id,
        qti_identifier: new.qti_identifier,
        title: new.version.title,
        item: new.version.item.as_ref(),
    };
    let stored = store_objects(transaction, tenant, &[object]).await?;
    let version = stored
        .into_iter()
        .find_map(|(held, version)| (held == id).then_some(version))
        .ok_or_else(|| identifier_in_use(new.id.kind, new.qti_identifier.as_str()))?;
    roots::insert_path(transaction, tenant, location, PathHolder::Content(id)).await?;
    let numbered = NumberedVersion {
        id,
        version,
        path: &location.path,
        new: new.version,
    };
    insert_versions(transaction, tenant, location.root, &[numbered]).await?;
    Ok(version)
}

/// Stores each of `objects` that the tenant lacks, by kind and QTI
/// identifier, and gives one that it has what the new version says of it,
/// returning the identifier of each and the number of its next version, in
/// their order. The transaction holds each as [`Hold::Changed`] states, taken
/// in that order, so that two that give theirs in one order cannot each wait
/// for the other.
pub(super) async fn store_objects(
    transaction: &mut Transaction,
    tenant: TenantId,
    objects: &[NewObject<'_>],
) -> Result<Vec<(Uuid, i32)>, sqlx::Error> {
    let mut ids = Vec::with_capacity(objects.len());
    let mut kinds = Vec::with_capacity(objects.len());
    let mut identifiers = Vec::with_capacity(objects.len());
    let mut titles = Vec::with_capacity(objects.len());
    let mut interactions = Vec::with_capacity(objects.len());
    let mut maxima = Vec::with_capacity(objects.len());
    let mut answer_scores = Vec::with_capacity(objects.len());
    for object in objects {
        ids.push(object.id.uuid);
        kinds.push(object.id.kind);
        identifiers.push(object.qti_identifier.as_str());
        titles.push(object.title);
        interactions.push(object.item.map(|item| joined(&item.interactions)));
        maxima.push(object.item.and_then(|item| item.maximum_score));
        answer_scores.push(object.item.map(|item| Jsonb(&item.answer_scores)));
    }
    // Who scores a test is known once its pins are stored.
    sqlx::query(
        "INSERT INTO content_objects AS held
             (tenant_id, content_id, kind, qti_identifier, title, interactions, maximum_score,
              answer_scores, external_scored)
         SELECT $1, object.content_id, object.kind, object.qti_identifier, object.title,
                string_to_array(object.interactions, E'\\x1f'), object.maximum_score,
                object.answer_scores,
                CASE object.kind WHEN 'test' THEN '{}'::text[] END
         FROM unnest($2::uuid[], $3::text[], $4::text[], $5::text[], $6::text[], $7::float8[], $8::jsonb[])
              WITH ORDINALITY AS object
              (content_id, kind, qti_identifier, title, interactions, maximum_score, answer_scores, place)
         ORDER BY object.place
         ON CONFLICT (tenant_id, qti_identifier, kind) DO UPDATE
             SET title = excluded.title, interactions = excluded.interactions,
                 maximum_score = excluded.maximum_score, answer_scores = excluded.answer_scores
             WHERE (held.title, held.interactions, held.maximum_score, held.answer_scores)
                   IS DISTINCT FROM (excluded.title, excluded.interactions, excluded.maximum_score,
                                     excluded.answer_scores)",
    )
    .bind(tenant.uuid())
    .bind(&ids)
    .bind(&kinds)
    .bind(&identifiers)
    .bind(&titles)
    .bind(&interactions)
    .bind(&maxima)
    .bind(&answer_scores)
    .execute(&mut **transaction)
    .await?;
    // By a statement of its own, which sees what a request that held an object
    // before this one stored.
    sqlx::query_as(
        "SELECT o.content_id, (SELECT coalesce(max(v.version), 0) + 1 FROM content_versions v
                               WHERE v.content_id = o.content_id)
         FROM unnest($1::text[], $2::text[]) WITH ORDINALITY AS stored (kind, qti_identifier, place)
         JOIN content_objects o USING (kind, qti_identifier) ORDER BY stored.place",
    )
    .bind(&kinds)
    .bind(&identifiers)
    .fetch_all(&mut **transaction)
    .await
}

/// `names` with a unit separator between them, which neither a text of XML nor
/// a path holds, since `unnest` takes no array of lists of different lengths.
pub(super) fn joined(names: &[impl Borrow<str>]) -> String {
    names.join("\u{1f}")
}

/// Stores each of `versions`, the latest of its content object, in `root`,
/// whose paths [`roots`] places, and gives each object its references.
pub(super) async fn insert_versions(
    transaction: &mut Transaction,
    tenant: TenantId,
    root: RootId,
    versions: &[NumberedVersion<'_>],
) -> Result<(), sqlx::Error> {
    let mut ids = Vec::with_capacity(versions.len());
    let mut numbers = Vec::with_capacity(versions.len());
    let mut paths = Vec::with_capacity(versions.len());
    let mut titles = Vec::with_capacity(versions.len());
    let mut documents = Vec::with_capacity(versions.len());
    let mut presented = Vec::with_capacity(versions.len());
    let mut memory = Vec::with_capacity(versions.len());
    let mut text_bytes = Vec::with_capacity(versions.len());
    let mut scorers = Vec::with_capacity(versions.len());
    let mut key_faults = Vec::with_capacity(versions.len());
    let mut materials = Vec::with_capacity(versions.len());
    let mut imported = Vec::with_capacity(versions.len());
    for version in versions {
        ids.push(version.id);
        numbers.push(version.version);
        paths.push(version.path);
        titles.push(version.new.title);
        let item = version.new.item.as_ref();
        documents.push(version.new.document);
        presented.push(Jsonb(&version.new.presented));
        let measure = version.new.measure;
        memory.push(i64::try_from(measure.memory).unwrap_or(i64::MAX));
        text_bytes.push(i64::try_from(measure.text_bytes).unwrap_or(i64::MAX));
        scorers.push(joined(&version.new.scorers));
        key_faults.push(item.and_then(|item| item.key_fault));
        materials.push(item.map_or_default(|item| joined(&item.companion_materials)));
        imported.push(version.new.imported);
    }
    sqlx::query(
        "INSERT INTO content_versions
             (tenant_id, root_id, content_id, version, path, title, document, memory, external_scored,
              key_fault, companion_materials, imported, text_bytes, presented)
         SELECT $1, $2, version.content_id, version.version, version.path, version.title, version.document,
                version.memory, string_to_array(version.scorers, E'\\x1f'), version.key_fault,
                string_to_array(version.materials, E'\\x1f'), version.imported, version.text_bytes,
                version.presented
         FROM unnest($3::uuid[], $4::integer[], $5::text[], $6::text[], $7::text[], $8::bigint[], $9::text[],
                     $10::text[], $11::text[], $12::boolean[], $13::bigint[], $14::jsonb[])
              AS version (content_id, version, path, title, document, memory, scorers, key_fault, materials,
                          imported, text_bytes, presented)",
    )
    .bind(tenant.uuid())
    .bind(root.uuid())
    .bind(&ids)
    .bind(&numbers)
    .bind(&paths)
    .bind(&titles)
    .bind(&documents)
    .bind(&memory)
    .bind(&scorers)
    .bind(&key_faults)
    .bind(&materials)
    .bind(&imported)
    .bind(&text_bytes)
    .bind(&presented)
    .execute(&mut **transaction)
    .await?;
    referrers::replace(transaction, tenant, root, versions).await
}

/// The QTI identifier of the content object `id`, or `None` when the tenant
/// has no such object.
pub(super) async fn load_qti_identifier(
    transaction: &mut Transaction,
    id: ContentId,
) -> Result<Option<String>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT qti_identifier FROM content_objects WHERE content_id = $1 AND kind = $2",
    )
    .bind(id.uuid)
    .bind(id.kind)
    .fetch_optional(&mut **transaction)
    .await
}

/// The size of each of `versions`, a content object and the number of its
/// version, that the tenant has.
pub(super) async fn list_sizes(
    transaction: &mut Transaction,
    versions: &[(Uuid, i32)],
) -> Result<Vec<VersionSize>, sqlx::Error> {
    let (ids, numbers): (Vec<Uuid>, Vec<i32>) = versions.iter().copied().unzip();
    sqlx::query_as(
        "SELECT v.content_id AS id, v.version, o.kind, o.qti_identifier, v.root_id, v.path, v.memory,
                v.text_bytes, octet_length(v.document)::bigint AS bytes
         FROM content_versions v
         JOIN unnest($1::uuid[], $2::integer[]) AS listed (content_id, version) USING (content_id, version)
         JOIN content_objects o ON o.tenant_id = v.tenant_id AND o.content_id = v.content_id",
    )
    .bind(&ids)
    .bind(&numbers)
    .fetch_all(&mut **transaction)
    .await
}

/// Each of `versions`, a content object and the number of its version, as
/// an export reads it, those the tenant has.
pub(super) async fn list_exported(
    transaction: &mut Transaction,
    versions: &[(Uuid, i32)],
) -> Result<Vec<(Uuid, ExportedVersion)>, sqlx::Error> {
    let (ids, numbers): (Vec<Uuid>, Vec<i32>) = versions.iter().copied().unzip();
    let rows: Vec<ExportedRow> = sqlx::query_as(concat!(
        "SELECT v.content_id AS id, o.kind, o.qti_identifier, ",
        topic_of_object!(),
        ", v.imported, v.version, v.root_id, v.path, v.memory, v.document
         FROM content_versions v
         JOIN unnest($1::uuid[], $2::integer[]) AS listed (content_id, version) USING (content_id, version)
         JOIN content_objects o ON o.tenant_id = v.tenant_id AND o.content_id = v.content_id",
    ))
    .bind(&ids)
    .bind(&numbers)
    .fetch_all(&mut **transaction)
    .await?;
    Ok(rows.into_iter().map(|row| (row.id, row.version)).collect())
}

/// Version `version` of the content object `id`, with where it is, or
/// `None` when the tenant has no such version.
pub(super) async fn load_located(
    transaction: &mut Transaction,
    id: Uuid,
    version: i32,
) -> Result<Option<LocatedVersion>, sqlx::Error> {
    sqlx::query_as(
        "SELECT version, root_id, path, memory, document FROM content_versions
         WHERE content_id = $1 AND version = $2",
    )
    .bind(id)
    .bind(version)
    .fetch_optional(&mut **transaction)
    .await
}

/// A content object and the number of its version, with the SHA-256 digest of
/// the bytes that its document may have, and what it may present.
pub(super) type SupposedVersion<'p> = ((Uuid, i32), Vec<u8>, &'p Presented);

/// Where each of `versions` that is as supposed was stored, with its number, and
/// `None` for any other, in their order.
pub(super) async fn list_of_text(
    transaction: &mut Transaction,
    versions: &[SupposedVersion<'_>],
) -> Result<Vec<Option<(i32, Location)>>, sqlx::Error> {
    let ids: Vec<Uuid> = versions.iter().map(|((id, _), _, _)| *id).collect();
    let numbers: Vec<i32> = versions
        .iter()
        .map(|((_, version), _, _)| *version)
        .collect();
    let digests: Vec<&[u8]> = versions.iter().map(|(_, digest, _)| &**digest).collect();
    let presented: Vec<Jsonb<&Presented>> = versions
        .iter()
        .map(|(_, _, presented)| Jsonb(*presented))
        .collect();
    let rows: Vec<(Option<i32>, Option<Uuid>, Option<String>)> = sqlx::query_as(
        "SELECT v.version, v.root_id, v.path
         FROM unnest($1::uuid[], $2::integer[], $3::bytea[], $4::jsonb[])
              WITH ORDINALITY AS wanted (id, version, digest, presented, position)
         LEFT JOIN content_versions v ON v.content_id = wanted.id AND v.version = wanted.version
              AND v.presented = wanted.presented
              AND sha256(convert_to(v.document, 'UTF8')) = wanted.digest
         ORDER BY wanted.position",
    )
    .bind(&ids)
    .bind(&numbers)
    .bind(&digests)
    .bind(&presented)
    .fetch_all(&mut **transaction)
    .await?;
    Ok(rows.into_iter().map(located).collect())
}

/// Each content object of which the import that created `root` stored a
/// version that brings an earlier one back ([`restored`]), by path, with the
/// number of that one.
pub(super) async fn list_restored(
    transaction: &mut Transaction,
    root: RootId,
) -> Result<Vec<(ContentId, i32)>, sqlx::Error> {
    let stored: Vec<(ContentKind, Uuid, i32)> = sqlx::query_as(
        "SELECT o.kind, v.content_id, v.version
         FROM content_versions v JOIN content_objects o USING (tenant_id, content_id)
         WHERE v.root_id = $1 AND v.imported ORDER BY v.path",
    )
    .bind(root.uuid())
    .fetch_all(&mut **transaction)
    .await?;
    let versions: Vec<(Uuid, i32)> = stored.iter().map(|it| (it.1, it.2)).collect();
    let alike = list_alike(transaction, &versions).await?;
    let restored = stored.into_iter().filter_map(|(kind, uuid, version)| {
        let restored = restored(alike.get(&(uuid, version))?, version - 1)?;
        Some((ContentId { kind, uuid }, restored))
    });
    Ok(restored.collect())
}

/// By each of `versions`, content objects each with a number, every version
/// of the object that it does not correct: itself, and those that have its
/// document and present the same.
pub(crate) async fn list_alike(
    transaction: &mut Transaction,
    versions: &[(Uuid, i32)],
) -> Result<BTreeMap<(Uuid, i32), BTreeSet<i32>>, sqlx::Error> {
    let (ids, numbers): (Vec<Uuid>, Vec<i32>) = versions.iter().copied().unzip();
    let found: Vec<(Uuid, i32, i32)> = sqlx::query_as(concat!(
        "SELECT later.content_id, later.version, alike.version
         FROM unnest($1::uuid[], $2::integer[]) AS wanted (content_id, version)
         JOIN content_versions later USING (content_id, version)
         JOIN content_versions alike ON alike.content_id = later.content_id AND NOT ",
        corrects!("later", "alike")
    ))
    .bind(&ids)
    .bind(&numbers)
    .fetch_all(&mut **transaction)
    .await?;
    let mut alike: BTreeMap<_, BTreeSet<i32>> = BTreeMap::new();
    for (id, version, of) in found {
        alike.entry((id, version)).or_default().insert(of);
    }
    Ok(alike)
}

/// The latest version before `in_force` that a later one brings back, given in
/// `alike` those that [`list_alike`] finds for it; none where `in_force` itself
/// is among these.
pub(crate) fn restored(alike: &BTreeSet<i32>, in_force: i32) -> Option<i32> {
    let earlier = alike.range(..in_force).next_back().copied();
    earlier.filter(|_| !alike.contains(&in_force))
}

/// The numbers of the versions of the content object `id`, in order.
pub(super) async fn list_numbers(
    transaction: &mut Transaction,
    id: Uuid,
) -> Result<Vec<i32>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT version FROM content_versions WHERE content_id = $1 ORDER BY version",
    )
    .bind(id)
    .fetch_all(&mut **transaction)
    .await
}

/// Deletes the content object `id`, every version of it with its module
/// locations, its references, the paths that hold it, and its topic when no
/// other item has it.
pub(super) async fn delete(
    transaction: &mut Transaction,
    tenant: TenantId,
    id: Uuid,
) -> Result<(), sqlx::Error> {
    roots::delete_paths_of(transaction, id).await?;
    modules::delete_of(transaction, id).await?;
    referrers::delete_by_object(transaction, id).await?;
    sqlx::query("DELETE FROM content_versions WHERE content_id = $1")
        .bind(id)
        .execute(&mut **transaction)
        .await?;
    let topic: Option<Uuid> =
        sqlx::query_scalar("DELETE FROM content_objects WHERE content_id = $1 RETURNING topic_id")
            .bind(id)
            .fetch_one(&mut **transaction)
            .await?;
    match topic {
        Some(topic) => topics::delete_with_item(transaction, tenant, topic).await,
        None => Ok(()),
    }
}

/// The content version each of `paths`, each a root and a path within it,
/// holds, for those that hold one.
pub(super) async fn list_by_paths(
    transaction: &mut Transaction,
    paths: &[(RootId, &str)],
) -> Result<Vec<HeldVersion>, sqlx::Error> {
    let (roots, paths): (Vec<Uuid>, Vec<&str>) = paths
        .iter()
        .map(|(root, path)| (root.uuid(), *path))
        .unzip();
    sqlx::query_as(concat!(
        "SELECT p.root_id AS held_root, p.path AS held_path, o.kind,
                v.content_id AS id, v.version, v.root_id, v.path, v.memory, v.text_bytes
         FROM unnest($1::uuid[], $2::text[]) AS named (root_id, path)
         JOIN root_paths p USING (root_id, path)
         JOIN content_objects o ON o.tenant_id = p.tenant_id AND o.content_id = p.content_id
         -- Found once for each path: the row-level security has a comparison
         -- with the expression itself find it for each version of the object.
         CROSS JOIN LATERAL (SELECT ",
        held_version!(),
        " AS version OFFSET 0) held
         JOIN content_versions v ON v.tenant_id = p.tenant_id AND v.content_id = p.content_id
              AND v.version = held.version"
    ))
    .bind(&roots)
    .bind(&paths)
    .fetch_all(&mut **transaction)
    .await
}

/// Those of `versions`, versions of content objects each named by the object
/// and the number of its version, that the tenant has, each with its title, in
/// order of it.
pub(crate) async fn list_titles(
    transaction: &mut Transaction,
    versions: &[(Uuid, i32)],
) -> Result<Vec<(Uuid, i32, String)>, sqlx::Error> {
    let (ids, numbers): (Vec<Uuid>, Vec<i32>) = versions.iter().copied().unzip();
    sqlx::query_as(
        "SELECT v.content_id, v.version, v.title FROM content_versions v
         JOIN unnest($1::uuid[], $2::integer[]) AS wanted (content_id, version) USING (content_id, version)
         ORDER BY v.title, v.content_id",
    )
    .bind(&ids)
    .bind(&numbers)
    .fetch_all(&mut **transaction)
    .await
}

/// What each of `versions`, versions of content objects each named by the
/// object and the number of its version, presents, those the tenant has.
pub(crate) async fn list_presented(
    transaction: &mut Transaction,
    versions: &[(Uuid, i32)],
) -> Result<BTreeMap<(Uuid, i32), Presented>, sqlx::Error> {
    let (ids, numbers): (Vec<Uuid>, Vec<i32>) = versions.iter().copied().unzip();
    let presented: Vec<(Uuid, i32, Jsonb<Presented>)> = sqlx::query_as(
        "SELECT v.content_id, v.version, v.presented FROM content_versions v
         JOIN unnest($1::uuid[], $2::integer[]) AS wanted (content_id, version) USING (content_id, version)",
    )
    .bind(&ids)
    .bind(&numbers)
    .fetch_all(&mut **transaction)
    .await?;
    let presented = presented.into_iter();
    Ok(presented
        .map(|(id, version, Jsonb(presented))| ((id, version), presented))
        .collect())
}

/// The document of each of `versions`, versions of content objects each
/// named by the object and the number of its version, those the tenant has.
pub(super) async fn list_documents(
    transaction: &mut Transaction,
    versions: &[(Uuid, i32)],
) -> Result<BTreeMap<(Uuid, i32), String>, sqlx::Error> {
    let (ids, numbers): (Vec<Uuid>, Vec<i32>) = versions.iter().copied().unzip();
    let rows: Vec<(Uuid, i32, String)> = sqlx::query_as(
        "SELECT v.content_id, v.version, v.document FROM content_versions v
         JOIN unnest($1::uuid[], $2::integer[]) AS wanted (content_id, version)
           ON v.content_id = wanted.content_id AND v.version = wanted.version",
    )
    .bind(&ids)
    .bind(&numbers)
    .fetch_all(&mut **transaction)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, version, document)| ((id, version), document))
        .collect())
}

/// The number and the location of each of `wanted`, versions of content objects
/// of `kind`, each named by the object and the number of its version, or no
/// number for its latest one, in their order; `None` for a version the tenant
/// does not have.
pub(super) async fn list_locations(
    transaction: &mut Transaction,
    kind: ContentKind,
    wanted: &[(Uuid, Option<i32>)],
) -> Result<Vec<Option<(i32, Location)>>, sqlx::Error> {
    let (ids, versions): (Vec<Uuid>, Vec<Option<i32>>) = wanted.iter().copied().unzip();
    let rows: Vec<(Option<i32>, Option<Uuid>, Option<String>)> = sqlx::query_as(
        "SELECT v.version, v.root_id, v.path
         FROM unnest($1::uuid[], $2::integer[]) WITH ORDINALITY AS wanted (id, version, position)
         LEFT JOIN content_objects o ON o.content_id = wanted.id AND o.kind = $3
         LEFT JOIN LATERAL (
             SELECT version, root_id, path FROM content_versions
             WHERE tenant_id = o.tenant_id AND content_id = o.content_id
               AND version = coalesce(wanted.version, version)
             ORDER BY version DESC LIMIT 1
         ) v ON true
         ORDER BY wanted.position",
    )
    .bind(&ids)
    .bind(&versions)
    .bind(kind)
    .fetch_all(&mut **transaction)
    .await?;
    Ok(rows.into_iter().map(located).collect())
}

/// The number and the location of a version of a row that may have none.
fn located(
    (version, root, path): (Option<i32>, Option<Uuid>, Option<String>),
) -> Option<(i32, Location)> {
    let root = RootId::from(root?);
    Some((version?, Location { root, path: path? }))
}

/// The content object and the version that `path` names, with where the
/// version is.
///
/// # Errors
///
/// Answers 404 for a version that does not exist.
pub(super) async fn load(
    transaction: &mut Transaction,
    path: VersionPath,
) -> Result<(ContentId, LocatedVersion), ApiError> {
    let id: ContentId = provatia_api::from_path(&path.content)?;
    let missing = || {
        ApiError::not_found(format!(
            "the {} {id} has no version {}",
            id.kind.name(),
            path.version
        ))
    };
    let number: i32 = path
        .version
        .parse()
        .ok()
        .filter(|number| *number > 0)
        .ok_or_else(missing)?;
    let stored: Option<LocatedVersion> = sqlx::query_as(
        "SELECT v.version, v.root_id, v.path, v.memory, v.document
         FROM content_objects o JOIN content_versions v USING (tenant_id, content_id)
         WHERE o.content_id = $1 AND o.kind = $2 AND v.version = $3",
    )
    .bind(id.uuid)
    .bind(id.kind)
    .bind(number)
    .fetch_optional(&mut **transaction)
    .await?;
    Ok((id, stored.ok_or_else(missing)?))
}

/// The response with a stored document.
pub(super) fn xml_response(document: String) -> Response {
    ([(header::CONTENT_TYPE, "application/xml")], document).into_response()
}

/// A row [`list_exported`] reads.
#[derive(sqlx::FromRow)]
struct ExportedRow {
    id: Uuid,
    #[sqlx(flatten)]
    version: ExportedVersion,
}

/// The refusal of the QTI identifier `identifier`, which another content
/// object of `kind` holds.
fn identifier_in_use(kind: ContentKind, identifier: &str) -> ApiError {
    ApiError::new(
        Code::QtiIdentifierInUse,
        format!(
            "the QTI identifier {identifier} is in use by another {}",
            kind.name()
        ),
    )
}
