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
use uuid::Uuid;

use super::item_summary::ItemSummary;
use super::roots::{self, PathHolder};
use super::{Location, modules, referrers, topics};
use crate::api::problem::{ApiCredentialProblems, ApiError, Code, Invalid, Problem};
use crate::database::locks::{self, LockKey, LockMode};
use crate::database::{Transaction, tenant_transaction, violated_unique_constraint};
use crate::id::{ContentId, ContentKind, RootId, TenantId};
use crate::tenancy::authentication::Credential;
use crate::tenancy::scope::Scope;

/// The path of a version: the content object's identifier and the version's
/// number.
#[derive(Debug, Deserialize)]
pub(crate) struct VersionPath {
    content: String,
    version: String,
}

#[utoipa::path(
    get,
    path = "/content/{content}/versions/{version}",
    operation_id = "get_content_version",
    tag = "content",
    summary = "Retrieve a version of a content object",
    description = "The version's QTI document, byte for byte as it was submitted, through the API or in a package, \
                   its inclusions and template location as written.",
    params(
        ("content" = ContentId, Path, description = "The content object"),
        ("version" = u32, Path, minimum = 1, description = "The version's number, counted from 1")
    ),
    responses(
        (status = 200, description = "The version's QTI document", body = String, content_type = "application/xml"),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such content object or version, or an identifier of another type: `not_found`", body = Problem, content_type = "application/problem+json"),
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
#[derive(Debug, sqlx::FromRow)]
pub(super) struct StoredVersion {
    /// The content object.
    pub(super) id: Uuid,
    /// Its number.
    pub(super) version: i32,
    /// Where it is.
    #[sqlx(flatten)]
    pub(super) location: Location,
    /// The size of its document, in bytes.
    pub(super) bytes: i64,
}

/// What a path of a root holds: the latest version of a content object
/// stored at it, or the version placed at it.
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
    /// The document as submitted.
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
    /// The content object.
    pub(super) id: Uuid,
    /// The number of the version, counted from 1.
    pub(super) version: i32,
    /// The kind of the content object.
    pub(super) kind: ContentKind,
    /// The QTI identifier of the content object.
    pub(super) qti_identifier: String,
    /// Where it was stored.
    #[sqlx(flatten)]
    pub(super) location: Location,
    /// The size of the document, in bytes.
    pub(super) bytes: i64,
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
    /// The document as submitted.
    pub(super) document: &'d str,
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

/// Stores `new` as version 1 of a new content object at `location`.
pub(super) async fn insert(
    transaction: &mut Transaction,
    tenant: TenantId,
    location: &Location,
    new: NewDocument<'_>,
) -> Result<(), ApiError> {
    locks::lock(
        transaction,
        &[LockKey::QtiIdentifier(
            tenant,
            new.id.kind.noun(),
            new.qti_identifier,
        )],
        LockMode::Exclusive,
    )
    .await?;
    let object = NewObject {
        id: new.id,
        qti_identifier: new.qti_identifier,
        title: new.version.title,
        item: new.version.item.as_ref(),
    };
    insert_objects(transaction, tenant, &[object])
        .await
        .map_err(|error| match violated_unique_constraint(&error) {
            Some("content_objects_qti_identifier") => {
                identifier_in_use(new.id.kind, new.qti_identifier.as_str())
            }
            _ => error.into(),
        })?;
    let first = (new.id.uuid, 1);
    insert_version(transaction, tenant, first, location, new.version).await
}

/// Stores each of `objects`, new content objects without a version, whose
/// QTI identifiers the transaction holds locked.
pub(super) async fn insert_objects(
    transaction: &mut Transaction,
    tenant: TenantId,
    objects: &[NewObject<'_>],
) -> Result<(), sqlx::Error> {
    let mut ids = Vec::with_capacity(objects.len());
    let mut kinds = Vec::with_capacity(objects.len());
    let mut identifiers = Vec::with_capacity(objects.len());
    let mut titles = Vec::with_capacity(objects.len());
    let mut interactions = Vec::with_capacity(objects.len());
    let mut maxima = Vec::with_capacity(objects.len());
    for object in objects {
        ids.push(object.id.uuid);
        kinds.push(object.id.kind);
        identifiers.push(object.qti_identifier.as_str());
        titles.push(object.title);
        interactions.push(object.item.map(|item| joined(&item.interactions)));
        maxima.push(object.item.and_then(|item| item.maximum_score));
    }
    // Who scores a test is known once its pins are stored.
    sqlx::query(
        "INSERT INTO content_objects
             (tenant_id, content_id, kind, qti_identifier, title, interactions, maximum_score, external_scored)
         SELECT $1, object.content_id, object.kind, object.qti_identifier, object.title,
                string_to_array(object.interactions, E'\\x1f'), object.maximum_score,
                CASE object.kind WHEN 'test' THEN '{}'::text[] END
         FROM unnest($2::uuid[], $3::text[], $4::text[], $5::text[], $6::text[], $7::float8[])
              AS object (content_id, kind, qti_identifier, title, interactions, maximum_score)",
    )
    .bind(tenant.uuid())
    .bind(&ids)
    .bind(&kinds)
    .bind(&identifiers)
    .bind(&titles)
    .bind(&interactions)
    .bind(&maxima)
    .execute(&mut **transaction)
    .await?;
    Ok(())
}

/// `names` with a unit separator between them, which no text of XML holds,
/// since `unnest` takes no array of lists of different lengths.
fn joined(names: &[impl Borrow<str>]) -> String {
    names.join("\u{1f}")
}

/// Stores `new` as the next version of the content object `id` at
/// `location`, returning the version's number. Versions of one object are
/// numbered one at a time, so two requests cannot take the same number.
pub(super) async fn insert_next(
    transaction: &mut Transaction,
    tenant: TenantId,
    id: Uuid,
    location: &Location,
    new: NewVersion<'_>,
) -> Result<i32, ApiError> {
    let version = take_numbers(transaction, &[id])
        .await?
        .remove(&id)
        .ok_or_else(|| ApiError::unusable_stored("content", "a content object has no version"))?;
    insert_version(transaction, tenant, (id, version), location, new).await?;
    Ok(version)
}

/// The number of the next version of each of `ids`, content objects the
/// tenant has, which no other request takes before the transaction ends.
pub(super) async fn take_numbers(
    transaction: &mut Transaction,
    ids: &[Uuid],
) -> Result<BTreeMap<Uuid, i32>, sqlx::Error> {
    let keys: Vec<LockKey<'_>> = ids.iter().copied().map(LockKey::VersionNumbers).collect();
    locks::lock(transaction, &keys, LockMode::Exclusive).await?;
    let next: Vec<(Uuid, i32)> = sqlx::query_as(
        "SELECT content_id, max(version) + 1 FROM content_versions
         WHERE content_id = ANY($1) GROUP BY content_id",
    )
    .bind(ids)
    .fetch_all(&mut **transaction)
    .await?;
    Ok(next.into_iter().collect())
}

/// The content object of each of `declared`, a kind and a QTI identifier,
/// that the tenant has, by the kind's noun and the QTI identifier.
pub(super) async fn list_by_qti_identifiers(
    transaction: &mut Transaction,
    declared: &[(ContentKind, &Identifier)],
) -> Result<BTreeMap<(&'static str, String), Uuid>, sqlx::Error> {
    let (kinds, identifiers): (Vec<ContentKind>, Vec<&str>) = declared
        .iter()
        .map(|(kind, identifier)| (*kind, identifier.as_str()))
        .unzip();
    let held: Vec<(ContentKind, String, Uuid)> = sqlx::query_as(
        "SELECT o.kind, o.qti_identifier, o.content_id FROM content_objects o
         JOIN unnest($1::text[], $2::text[]) AS declared (kind, qti_identifier) USING (kind, qti_identifier)",
    )
    .bind(&kinds)
    .bind(&identifiers)
    .fetch_all(&mut **transaction)
    .await?;
    Ok(held
        .into_iter()
        .map(|(kind, identifier, id)| ((kind.noun(), identifier), id))
        .collect())
}

/// Stores each of `versions`, the latest of its content object, in `root`,
/// whose paths [`roots`] places, and gives each object its version's title,
/// references, and what a list says of an item.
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
    let mut interactions = Vec::with_capacity(versions.len());
    let mut maxima = Vec::with_capacity(versions.len());
    let mut documents = Vec::with_capacity(versions.len());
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
        interactions.push(item.map(|item| joined(&item.interactions)));
        maxima.push(item.and_then(|item| item.maximum_score));
        documents.push(version.new.document);
        scorers.push(joined(&version.new.scorers));
        key_faults.push(item.and_then(|item| item.key_fault));
        materials.push(item.map_or_default(|item| joined(&item.companion_materials)));
        imported.push(version.new.imported);
    }
    sqlx::query(
        "INSERT INTO content_versions
             (tenant_id, root_id, content_id, version, path, title, document, external_scored, key_fault,
              companion_materials, imported)
         SELECT $1, $2, version.content_id, version.version, version.path, version.title, version.document,
                string_to_array(version.scorers, E'\\x1f'), version.key_fault,
                string_to_array(version.materials, E'\\x1f'), version.imported
         FROM unnest($3::uuid[], $4::integer[], $5::text[], $6::text[], $7::text[], $8::text[], $9::text[],
                     $10::text[], $11::boolean[])
              AS version (content_id, version, path, title, document, scorers, key_fault, materials, imported)",
    )
    .bind(tenant.uuid())
    .bind(root.uuid())
    .bind(&ids)
    .bind(&numbers)
    .bind(&paths)
    .bind(&titles)
    .bind(&documents)
    .bind(&scorers)
    .bind(&key_faults)
    .bind(&materials)
    .bind(&imported)
    .execute(&mut **transaction)
    .await?;
    sqlx::query(
        "UPDATE content_objects AS held SET title = version.title,
                interactions = string_to_array(version.interactions, E'\\x1f'),
                maximum_score = version.maximum_score
         FROM unnest($1::uuid[], $2::text[], $3::text[], $4::float8[])
              AS version (content_id, title, interactions, maximum_score)
         WHERE held.content_id = version.content_id
           AND (held.title, held.interactions, held.maximum_score)
               IS DISTINCT FROM
               (version.title, string_to_array(version.interactions, E'\\x1f'), version.maximum_score)",
    )
    .bind(&ids)
    .bind(&titles)
    .bind(&interactions)
    .bind(&maxima)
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

/// Those of `ids`, content objects, that the tenant has.
pub(super) async fn list_held(
    transaction: &mut Transaction,
    ids: &[Uuid],
) -> Result<BTreeSet<Uuid>, sqlx::Error> {
    let held: Vec<Uuid> =
        sqlx::query_scalar("SELECT content_id FROM content_objects WHERE content_id = ANY($1)")
            .bind(ids)
            .fetch_all(&mut **transaction)
            .await?;
    Ok(held.into_iter().collect())
}

/// The size of each of `versions`, a content object and the number of its
/// version, that the tenant has.
pub(super) async fn list_sizes(
    transaction: &mut Transaction,
    versions: &[(Uuid, i32)],
) -> Result<Vec<VersionSize>, sqlx::Error> {
    let (ids, numbers): (Vec<Uuid>, Vec<i32>) = versions.iter().copied().unzip();
    sqlx::query_as(
        "SELECT v.content_id AS id, v.version, o.kind, o.qti_identifier, v.root_id, v.path,
                octet_length(v.document)::bigint AS bytes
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
        ", v.imported, v.version, v.root_id, v.path, v.document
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
        "SELECT version, root_id, path, document FROM content_versions
         WHERE content_id = $1 AND version = $2",
    )
    .bind(id)
    .bind(version)
    .fetch_optional(&mut **transaction)
    .await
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
    sqlx::query_as(
        "SELECT p.root_id AS held_root, p.path AS held_path, o.kind,
                v.content_id AS id, v.version, v.root_id, v.path,
                octet_length(v.document)::bigint AS bytes
         FROM unnest($1::uuid[], $2::text[]) AS named (root_id, path)
         JOIN root_paths p USING (root_id, path)
         JOIN content_objects o ON o.tenant_id = p.tenant_id AND o.content_id = p.content_id
         JOIN LATERAL (
             SELECT * FROM content_versions
             WHERE tenant_id = p.tenant_id AND content_id = p.content_id
               AND CASE WHEN p.placed_version IS NULL THEN root_id = p.root_id AND path = p.path
                        ELSE version = p.placed_version END
             ORDER BY version DESC LIMIT 1
         ) v ON true",
    )
    .bind(&roots)
    .bind(&paths)
    .fetch_all(&mut **transaction)
    .await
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

/// The number and the location of each of `wanted`, versions of content
/// objects of `kind`, each named by the object and the number of its version,
/// or no number for its latest one, in their order; `None` for a version the tenant does not
/// have.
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
    Ok(rows
        .into_iter()
        .map(|(version, root, path)| {
            let root = RootId::from(root?);
            Some((version?, Location { root, path: path? }))
        })
        .collect())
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
            id.kind.noun(),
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
        "SELECT v.version, v.root_id, v.path, v.document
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

/// Stores `new` as version `version` of the content object `id` at
/// `location`, which the object may hold already.
async fn insert_version(
    transaction: &mut Transaction,
    tenant: TenantId,
    (id, version): (Uuid, i32),
    location: &Location,
    new: NewVersion<'_>,
) -> Result<(), ApiError> {
    roots::insert_path(transaction, tenant, location, PathHolder::Content(id)).await?;
    let path = &location.path;
    let numbered = NumberedVersion {
        id,
        version,
        path,
        new,
    };
    insert_versions(transaction, tenant, location.root, &[numbered]).await?;
    Ok(())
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
            kind.noun()
        ),
    )
}
