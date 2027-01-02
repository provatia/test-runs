//! Roots, which hold documents and assets at paths, and the items and sections
//! of other roots placed in them, each in one version.

use std::collections::{BTreeMap, BTreeSet};

use axum::Json;
use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::Response;
use provatia_api::{fingerprint, member};
use provatia_qti_package::package_path;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::AssertSqlSafe;
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use super::objects::{self, Hold};
use super::{Location, assets, nfc, versions};
use crate::api::body::Members;
use crate::api::idempotency::{Claim, IdempotencyKey};
use crate::api::problem::{ApiCredentialProblems, ApiError, Code, Invalid};
use crate::database::locks::{self, LockKey, LockMode};
use crate::database::{Transaction, tenant_transaction};
use crate::id::{AssetId, ContentId, ContentKind, ItemId, RootId, SectionId, TenantId};
use crate::storage::AssetObject;
use crate::storage::Storage;
use crate::tenancy::authentication::Credential;
use crate::tenancy::scope::Scope;

/// The maximum number of items a root is created holding, and that of
/// sections, as many as a test assembled of them presents, so that the
/// request's work is bounded.
const MAX_PLACED: usize = 1000;

/// A root.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct Root {
    /// The root's identifier.
    id: RootId,
    /// When it was created.
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
    /// The items placed in it, in the order of the request that created it;
    /// empty for a root created empty.
    items: Vec<PlacedItem>,
    /// The sections placed in it, likewise.
    sections: Vec<PlacedSection>,
}

/// An item version placed in a root.
#[derive(Debug, Serialize, ToSchema)]
struct PlacedItem {
    /// The item.
    item: ItemId,
    /// The number of its version.
    #[schema(minimum = 1)]
    version: i32,
    /// The path within the root by which the root's documents refer to it.
    path: String,
}

/// A section version placed in a root.
#[derive(Debug, Serialize, ToSchema)]
struct PlacedSection {
    /// The section.
    section: SectionId,
    /// The number of its version.
    #[schema(minimum = 1)]
    version: i32,
    /// The path within the root by which the root's documents refer to it.
    path: String,
}

/// A request to create a root; a request without a body creates an empty
/// one.
#[derive(Debug, Default, Serialize, ToSchema)]
struct CreateRoot {
    /// The items to place in the root; none when omitted.
    #[schema(required = false, max_items = 1000)]
    items: Vec<ItemToPlace>,
    /// The sections to place in the root; none when omitted.
    #[schema(required = false, max_items = 1000)]
    sections: Vec<SectionToPlace>,
}

impl CreateRoot {
    fn read(body: Result<Option<Members>, ApiError>) -> Result<Self, ApiError> {
        let Some(mut members) = body? else {
            return Ok(Self::default());
        };
        let items = members.optional_each("items", 0..=MAX_PLACED, |entry| {
            let item = entry.required("item", member::identifier::<ItemId>);
            let version = entry.optional("version", member::positive_integer);
            item.map(|item| ItemToPlace { item, version })
        });
        let sections = members.optional_each("sections", 0..=MAX_PLACED, |entry| {
            let section = entry.required("section", member::identifier::<SectionId>);
            let version = entry.optional("version", member::positive_integer);
            section.map(|section| SectionToPlace { section, version })
        });
        members.finish(Some(Self {
            items: items.unwrap_or_default(),
            sections: sections.unwrap_or_default(),
        }))
    }
}

/// An item to place in a root.
#[derive(Debug, Serialize, ToSchema)]
struct ItemToPlace {
    /// The item.
    item: ItemId,
    /// The number of the version to place; the item's latest when omitted.
    #[schema(required = false, nullable = false, minimum = 1)]
    version: Option<i32>,
}

/// A section to place in a root.
#[derive(Debug, Serialize, ToSchema)]
struct SectionToPlace {
    /// The section.
    section: SectionId,
    /// The number of the version to place; the section's latest when
    /// omitted.
    #[schema(required = false, nullable = false, minimum = 1)]
    version: Option<i32>,
}

/// A content object to place in a root, and the number of the version, or
/// none for its latest.
type ToPlace = (Uuid, Option<i32>);

#[utoipa::path(
    post,
    path = "/roots",
    operation_id = "create_root",
    tag = "content",
    summary = "Create a root",
    description = "Creates a root, in which documents and assets are then created at paths: an empty one, or one that \
                   holds versions of items and sections stored in other roots, each at the path the response gives, \
                   in a directory that takes nothing else. A reference to that path resolves to that version, whatever \
                   versions the item or the section gains, and its own references resolve in the root that stored it. A \
                   request may send no body. A root in which no document is stored is deleted 30 days after it and its \
                   last asset were created.",
    params(
        ("Idempotency-Key" = Option<String>, Header, nullable = false, description = "Makes a repeated request create nothing; see the API conventions"),
    ),
    request_body(content = Option<CreateRoot>, content_type = "application/json"),
    responses(
        (status = 201, description = "The root created, or created by the first request with the idempotency key, without the items and sections deleted since", body = Root),
        (status = 422, description = "The body is invalid, or names an item or a section version the tenant lacks: `invalid_request`"),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["content:write"])),
)]
pub(crate) async fn create(
    credential: Credential,
    idempotency_key: IdempotencyKey,
    body: Result<Option<Members>, ApiError>,
) -> Result<(StatusCode, Json<Root>), ApiError> {
    credential.require(Scope::ContentWrite)?;
    let request = CreateRoot::read(body)?;
    let CreateRoot { items, sections } = &request;
    let items: Vec<ToPlace> = items
        .iter()
        .map(|item| (item.item.uuid(), item.version))
        .collect();
    let sections: Vec<ToPlace> = sections
        .iter()
        .map(|section| (section.section.uuid(), section.version))
        .collect();
    let id = RootId::generate();
    let mut transaction = tenant_transaction(&credential.database, credential.tenant).await?;
    let claim = idempotency_key
        .claim(
            &mut transaction,
            credential.tenant,
            &fingerprint("create root", &[json!(request).to_string().as_bytes()]),
            id.uuid(),
        )
        .await?;
    let id = match claim {
        Claim::New => {
            insert(&mut transaction, credential.tenant, id).await?;
            place(&mut transaction, credential.tenant, id, &items, &sections).await?;
            id
        }
        Claim::Repeat(earlier) => RootId::from(earlier),
    };
    let created_at = load_created_at(&mut transaction, id).await?;
    let placements = list_placements(&mut transaction, id).await?;
    transaction.commit().await?;
    let root = Root {
        id,
        created_at,
        items: answered(&items, &placements)
            .map(|(id, version, path)| PlacedItem {
                item: ItemId::from(id),
                version,
                path,
            })
            .collect(),
        sections: answered(&sections, &placements)
            .map(|(id, version, path)| PlacedSection {
                section: SectionId::from(id),
                version,
                path,
            })
            .collect(),
    };
    Ok((StatusCode::CREATED, Json(root)))
}

/// Places each of `items` and `sections` in the new root `root`: an item at
/// the path it was stored at, under the directory of the root that stored
/// it, and a section at that path under a directory of its own, in which
/// the root then holds what the section refers to, whatever version of it
/// another directory holds.
///
/// # Errors
///
/// Refuses a version the tenant does not have, and one whose path in the
/// root would be longer than a package path may be, naming each by its
/// place in the request.
async fn place(
    transaction: &mut Transaction,
    tenant: TenantId,
    root: RootId,
    items: &[ToPlace],
    sections: &[ToPlace],
) -> Result<(), ApiError> {
    let ids: Vec<Uuid> = items.iter().chain(sections).map(|(id, _)| *id).collect();
    if ids.is_empty() {
        return Ok(());
    }
    objects::hold(transaction, &ids, Hold::Referred).await?;
    let mut placing = Placing::default();
    let located = versions::list_locations(transaction, ContentKind::Item, items).await?;
    // The versions placed so far of those stored at each location, each
    // under a directory of its own.
    let mut directories: BTreeMap<(RootId, String), usize> = BTreeMap::new();
    placing.add("items", ContentKind::Item, items, located, |_, location| {
        let held = directories
            .entry((location.root, location.path.clone()))
            .or_default();
        *held += 1;
        directory(location.root, *held)
    });
    let located = versions::list_locations(transaction, ContentKind::Section, sections).await?;
    placing.add(
        "sections",
        ContentKind::Section,
        sections,
        located,
        |(id, version), _| format!("{}-{version}", SectionId::from(id)),
    );
    if !placing.refused.is_empty() {
        return Err(ApiError::invalid_request(placing.refused));
    }
    insert_placements(transaction, tenant, root, &placing.versions, &placing.paths).await?;
    Ok(())
}

/// What a new root is to hold.
#[derive(Default)]
struct Placing {
    /// The versions, each named by its content object and its number.
    versions: Vec<(Uuid, i32)>,
    /// The path of each.
    paths: Vec<String>,
    /// What of the request is refused.
    refused: Vec<Invalid>,
}

impl Placing {
    /// Adds each of `wanted`, the member `member` of the request, versions
    /// of content objects of `kind`, once, at the path it was stored at,
    /// which `located` gives, under what `directory` gives for it.
    fn add(
        &mut self,
        member: &str,
        kind: ContentKind,
        wanted: &[ToPlace],
        located: Vec<Option<(i32, Location)>>,
        mut directory: impl FnMut((Uuid, i32), &Location) -> String,
    ) {
        let mut placed = BTreeSet::new();
        for (index, ((id, wanted), located)) in wanted.iter().zip(located).enumerate() {
            let mut refuse = |reason: String| {
                let pointer = provatia_api::json_pointer(&[member, &index.to_string()]);
                self.refused.push(Invalid::field(pointer, reason));
            };
            let Some((version, location)) = located else {
                let noun = kind.name();
                let id = ContentId { kind, uuid: *id };
                refuse(match wanted {
                    Some(version) => format!("the {noun} {id} has no version {version}"),
                    None => format!("no {noun} has the identifier {id}"),
                });
                continue;
            };
            if !placed.insert((*id, version)) {
                continue;
            }
            let path = format!("{}/{}", directory((*id, version), &location), location.path);
            if package_path(&path).is_none() {
                refuse(
                    "would be placed at a path longer than the 1,024 bytes a path may hold"
                        .to_owned(),
                );
                continue;
            }
            self.paths.push(path);
            self.versions.push((*id, version));
        }
    }
}

/// The directory under which a root holds the items that `source` stored:
/// the source's identifier, with a number from the second directory on,
/// which holds the items whose path the directories before it hold already.
fn directory(source: RootId, number: usize) -> String {
    if number == 1 {
        source.to_string()
    } else {
        format!("{source}-{number}")
    }
}

/// What a root holds of `wanted` as the request for them is answered: for
/// each, its content object, the version of it that `placements` holds, its
/// latest placed one where the request named none, since the latest version
/// at that moment follows every other, and its path. One deleted since is
/// left out.
fn answered<'a>(
    wanted: &'a [ToPlace],
    placements: &'a BTreeMap<(Uuid, i32), String>,
) -> impl Iterator<Item = (Uuid, i32, String)> + 'a {
    wanted.iter().filter_map(|(id, version)| {
        let versions = match version {
            Some(version) => *version..=*version,
            None => 1..=i32::MAX,
        };
        let versions = (*id, *versions.start())..=(*id, *versions.end());
        let ((id, version), path) = placements.range(versions).next_back()?;
        Some((*id, *version, path.clone()))
    })
}

/// The path of the file to read, as the query gives it.
#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct FileQuery {
    /// The file's path within the root.
    #[param(required = true, value_type = String)]
    path: Option<String>,
}

#[utoipa::path(
    get,
    path = "/roots/{root}/file",
    operation_id = "get_root_file",
    tag = "content",
    summary = "Retrieve the file at a path of a root",
    description = "Returns the document or the asset at the path: a document's latest version in the root, or the \
                   version of an item or a section placed at the path, as stored, or an asset's bytes, in its media \
                   type.",
    params(("root" = RootId, Path, description = "The root"), FileQuery),
    responses(
        (
            status = 200,
            description = "The file",
            content((String = "application/xml"), ("*/*")),
            headers(
                ("X-Content-Type-Options" = String, description = "With an asset: `nosniff`"),
                ("Content-Security-Policy" = String, description = "With an asset: `sandbox`, so that one opened as a page runs in an opaque origin"),
            )
        ),
        (status = 404, description = "No such root, an identifier of another type, or nothing at the path: `not_found`"),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["content:read"])),
)]
pub(crate) async fn file(
    credential: Credential,
    State(storage): State<Storage>,
    root: Result<Path<String>, PathRejection>,
    query: Result<Query<FileQuery>, QueryRejection>,
) -> Result<Response, ApiError> {
    credential.require(Scope::ContentRead)?;
    let root: RootId = provatia_api::from_path(&root?.0)?;
    let path = query?
        .0
        .path
        .ok_or_else(|| ApiError::invalid_request(vec![Invalid::field("path", "is required")]))?;
    let path = nfc(&path);
    let nothing = || ApiError::not_found(format!("the root {root} holds nothing at {path}"));
    let mut transaction = tenant_transaction(&credential.database, credential.tenant).await?;
    let held = versions::list_by_paths(&mut transaction, &[(root, &path)])
        .await?
        .pop();
    let document = match held {
        Some(held) => {
            let (id, version) = (held.stored.id, held.stored.version);
            versions::load_located(&mut transaction, id, version).await?
        }
        None => None,
    };
    let asset: Option<(Vec<u8>, Uuid, String)> = sqlx::query_as(
        "SELECT digest, object_id, media_type FROM assets WHERE root_id = $1 AND path = $2",
    )
    .bind(root.uuid())
    .bind(&path)
    .fetch_optional(&mut *transaction)
    .await?;
    transaction.commit().await?;
    if let Some(held) = document {
        return Ok(versions::xml_response(held.document));
    }
    let (digest, object, media_type) = asset.ok_or_else(nothing)?;
    let asset = storage
        .load(credential.tenant, &AssetObject { digest, object })
        .await?;
    Ok(assets::response(media_type, asset))
}

/// Stores the empty root `id` of `tenant`.
pub(super) async fn insert(
    transaction: &mut Transaction,
    tenant: TenantId,
    id: RootId,
) -> Result<(), sqlx::Error> {
    sqlx::query("INSERT INTO content_roots (tenant_id, root_id) VALUES ($1, $2)")
        .bind(tenant.uuid())
        .bind(id.uuid())
        .execute(&mut **transaction)
        .await?;
    Ok(())
}

/// Whether the root `root` of a query stores no version of a content object,
/// whatever is placed in it, and was created, as every asset in it, before
/// `$1`.
const EMPTY: &str = "root.created_at < $1
    AND NOT EXISTS (SELECT FROM content_versions held
                    WHERE held.tenant_id = root.tenant_id AND held.root_id = root.root_id)
    AND NOT EXISTS (SELECT FROM assets held
                    WHERE held.tenant_id = root.tenant_id AND held.root_id = root.root_id
                      AND held.created_at >= $1)";

/// The first roots after `after` in order of identifier, at most `most`,
/// that are [`EMPTY`] as of `added_before`.
pub(crate) async fn list_empty(
    transaction: &mut Transaction,
    added_before: OffsetDateTime,
    after: Uuid,
    most: usize,
) -> Result<Vec<Uuid>, sqlx::Error> {
    sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT root_id FROM content_roots root WHERE {EMPTY} AND root_id > $2
         ORDER BY root_id LIMIT $3"
    )))
    .bind(added_before)
    .bind(after)
    .bind(i64::try_from(most).unwrap_or(i64::MAX))
    .fetch_all(&mut **transaction)
    .await
}

/// Deletes `root` with its paths and assets, unless a request added to it since
/// [`list_empty`] listed it; whether it did.
pub(crate) async fn delete_empty(
    transaction: &mut Transaction,
    (tenant, root): (TenantId, Uuid),
    added_before: OffsetDateTime,
) -> Result<bool, sqlx::Error> {
    locks::lock(transaction, LockKey::Roots(tenant), LockMode::Exclusive).await?;
    let empty: bool = sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT EXISTS (SELECT FROM content_roots root WHERE {EMPTY} AND root_id = $2)"
    )))
    .bind(added_before)
    .bind(root)
    .fetch_one(&mut **transaction)
    .await?;
    if !empty {
        return Ok(false);
    }
    for statement in [
        "DELETE FROM package_imports WHERE root_id = $1",
        "DELETE FROM root_paths WHERE root_id = $1",
        "DELETE FROM assets WHERE root_id = $1",
        "DELETE FROM content_roots WHERE root_id = $1",
    ] {
        sqlx::query(statement)
            .bind(root)
            .execute(&mut **transaction)
            .await?;
    }
    Ok(true)
}

/// The path of each version placed in `root`, by its content object and its
/// number.
async fn list_placements(
    transaction: &mut Transaction,
    root: RootId,
) -> Result<BTreeMap<(Uuid, i32), String>, sqlx::Error> {
    let placements: Vec<(Uuid, i32, String)> = sqlx::query_as(
        "SELECT content_id, placed_version, path FROM root_paths
         WHERE root_id = $1 AND placed_version IS NOT NULL",
    )
    .bind(root.uuid())
    .fetch_all(&mut **transaction)
    .await?;
    Ok(placements
        .into_iter()
        .map(|(id, version, path)| ((id, version), path))
        .collect())
}

/// Keeps every root of `tenant`, whose transaction adds to one or names an
/// object an asset holds, from being deleted until the transaction ends.
pub(super) async fn hold_roots(
    transaction: &mut Transaction,
    tenant: TenantId,
) -> Result<(), sqlx::Error> {
    locks::lock(transaction, LockKey::Roots(tenant), LockMode::Shared).await
}

/// Refuses a root that the tenant does not have.
pub(super) async fn require_root(
    transaction: &mut Transaction,
    root: RootId,
) -> Result<(), ApiError> {
    let exists: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT FROM content_roots WHERE root_id = $1)")
            .bind(root.uuid())
            .fetch_one(&mut **transaction)
            .await?;
    if exists {
        Ok(())
    } else {
        Err(ApiError::invalid_request(vec![Invalid::field(
            "root",
            format!("no root has the identifier {root}"),
        )]))
    }
}

/// What keeps the path `$2` of the root `$1` from taking anything else: what
/// it holds, or a placement in the directory it begins with, where a test
/// finds what the placed version refers to, though the root holds none of it.
const TAKEN: &str = "FROM root_paths WHERE root_id = $1
    AND (path = $2 OR placed_directory = split_part($2, '/', 1))";

/// Refuses `location` when its path is [`TAKEN`] by something other than the
/// asset `repeated`, which an earlier request with the same idempotency key
/// created, so that a request is refused before it stores anything outside
/// the database.
pub(super) async fn require_free(
    transaction: &mut Transaction,
    location: &Location,
    repeated: Option<Uuid>,
) -> Result<(), ApiError> {
    let held: Option<Option<Uuid>> =
        sqlx::query_scalar(AssertSqlSafe(format!("SELECT asset_id {TAKEN} LIMIT 1")))
            .bind(location.root.uuid())
            .bind(&location.path)
            .fetch_optional(&mut **transaction)
            .await?;
    match held {
        None => Ok(()),
        Some(Some(asset)) if Some(asset) == repeated => Ok(()),
        Some(_) => Err(path_in_use(location)),
    }
}

/// Deletes the paths that hold the content object `id`.
pub(super) async fn delete_paths_of(
    transaction: &mut Transaction,
    id: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM root_paths WHERE content_id = $1")
        .bind(id)
        .execute(&mut **transaction)
        .await?;
    Ok(())
}

/// What a path of a root holds.
pub(super) enum PathHolder {
    /// An item, test, section, or stimulus, by the UUID of its content
    /// object, whose versions the path may hold already, unless one is
    /// placed there.
    Content(Uuid),
    /// The same, of which another root stores the version of this number, that
    /// the document at the path was when an import created the root.
    Unchanged(Uuid, i32),
    /// An asset, which no other path holds.
    Asset(AssetId),
}

impl PathHolder {
    /// The holder as a row of `root_paths` names it: the content object, the
    /// version it was unchanged from, and the asset.
    fn columns(&self) -> (Option<Uuid>, Option<i32>, Option<Uuid>) {
        match self {
            PathHolder::Content(id) => (Some(*id), None, None),
            PathHolder::Unchanged(id, version) => (Some(*id), Some(*version), None),
            PathHolder::Asset(id) => (None, None, Some(id.uuid())),
        }
    }
}

/// Places each of `holders` in the new root `root` at its path, which no
/// other of them has and the root holds nothing at.
pub(super) async fn insert_paths(
    transaction: &mut Transaction,
    tenant: TenantId,
    root: RootId,
    holders: &[(&str, PathHolder)],
) -> Result<(), sqlx::Error> {
    let mut paths = Vec::with_capacity(holders.len());
    let mut contents = Vec::with_capacity(holders.len());
    let mut unchanged = Vec::with_capacity(holders.len());
    let mut assets = Vec::with_capacity(holders.len());
    for (path, holder) in holders {
        let (content, version, asset) = holder.columns();
        paths.push(*path);
        contents.push(content);
        unchanged.push(version);
        assets.push(asset);
    }
    sqlx::query(
        "INSERT INTO root_paths (tenant_id, root_id, path, content_id, unchanged_version, asset_id)
         SELECT $1, $2, held.*
         FROM unnest($3::text[], $4::uuid[], $5::integer[], $6::uuid[]) AS held",
    )
    .bind(tenant.uuid())
    .bind(root.uuid())
    .bind(&paths)
    .bind(&contents)
    .bind(&unchanged)
    .bind(&assets)
    .execute(&mut **transaction)
    .await?;
    Ok(())
}

/// Places `holder` at `location`, refusing a path [`TAKEN`] by anything but
/// the content object `holder` names.
pub(super) async fn insert_path(
    transaction: &mut Transaction,
    tenant: TenantId,
    location: &Location,
    holder: PathHolder,
) -> Result<(), ApiError> {
    let (content, unchanged, asset) = holder.columns();
    // A path found in use may be freed before what holds it is read, by the
    // deletion of a content object, and is then taken.
    loop {
        let inserted = sqlx::query(AssertSqlSafe(format!(
            "INSERT INTO root_paths (root_id, path, tenant_id, content_id, unchanged_version, asset_id)
             SELECT $1, $2, $3, $4, $5, $6 WHERE NOT EXISTS (SELECT {TAKEN})
             ON CONFLICT ON CONSTRAINT root_paths_path DO NOTHING",
        )))
        .bind(location.root.uuid())
        .bind(&location.path)
        .bind(tenant.uuid())
        .bind(content)
        .bind(unchanged)
        .bind(asset)
        .execute(&mut **transaction)
        .await?
        .rows_affected();
        if inserted == 1 {
            return Ok(());
        }
        let held: Option<Option<Uuid>> = sqlx::query_scalar(AssertSqlSafe(format!(
            "SELECT CASE WHEN placed_version IS NULL THEN content_id END {TAKEN} LIMIT 1"
        )))
        .bind(location.root.uuid())
        .bind(&location.path)
        .fetch_optional(&mut **transaction)
        .await?;
        match (content, held) {
            (_, None) => {}
            (Some(content), Some(Some(held))) if content == held => return Ok(()),
            _ => return Err(path_in_use(location)),
        }
    }
}

/// Places `versions`, each named by its content object and its number, in the
/// new root `root`, each at the path `paths` gives it.
async fn insert_placements(
    transaction: &mut Transaction,
    tenant: TenantId,
    root: RootId,
    versions: &[(Uuid, i32)],
    paths: &[String],
) -> Result<(), sqlx::Error> {
    let (ids, versions): (Vec<Uuid>, Vec<i32>) = versions.iter().copied().unzip();
    sqlx::query(
        "INSERT INTO root_paths (tenant_id, root_id, path, content_id, placed_version)
         SELECT $1, $2, placed.*
         FROM unnest($3::text[], $4::uuid[], $5::integer[]) AS placed",
    )
    .bind(tenant.uuid())
    .bind(root.uuid())
    .bind(paths)
    .bind(&ids)
    .bind(&versions)
    .execute(&mut **transaction)
    .await?;
    Ok(())
}

/// The content objects at the paths of `root` that an import found unchanged,
/// in order of path.
pub(super) async fn list_unchanged(
    transaction: &mut Transaction,
    root: RootId,
) -> Result<Vec<ContentId>, sqlx::Error> {
    let unchanged: Vec<(ContentKind, Uuid)> = sqlx::query_as(
        "SELECT o.kind, p.content_id
         FROM root_paths p JOIN content_objects o USING (tenant_id, content_id)
         WHERE p.root_id = $1 AND p.unchanged_version IS NOT NULL ORDER BY p.path",
    )
    .bind(root.uuid())
    .fetch_all(&mut **transaction)
    .await?;
    let unchanged = unchanged.into_iter();
    Ok(unchanged
        .map(|(kind, uuid)| ContentId { kind, uuid })
        .collect())
}

/// Where other roots than the one that stored a version hold it, by the
/// content object and the number of the version.
pub(super) type HeldAt = BTreeMap<(Uuid, i32), Vec<Location>>;

/// Where each of `versions`, a content object and the number of its version,
/// is held by a root of `roots`, that an import created: first where the import
/// found that version unchanged, then where it found another that is stored at
/// the same path.
pub(super) async fn list_unchanged_at(
    transaction: &mut Transaction,
    roots: &[RootId],
    versions: &[(Uuid, i32)],
) -> Result<(HeldAt, HeldAt), sqlx::Error> {
    let roots: Vec<Uuid> = roots.iter().map(|root| root.uuid()).collect();
    let (ids, numbers): (Vec<Uuid>, Vec<i32>) = versions.iter().copied().unzip();
    let held: Vec<(Uuid, i32, bool, Uuid, String)> = sqlx::query_as(
        "SELECT v.content_id, v.version, p.unchanged_version = v.version, p.root_id, p.path
         FROM unnest($1::uuid[], $2::integer[]) AS listed (content_id, version)
         JOIN content_versions v USING (content_id, version)
         JOIN root_paths p ON p.tenant_id = v.tenant_id AND p.content_id = v.content_id
         WHERE p.root_id = ANY($3) AND (v.root_id, v.path) = (
             SELECT found.root_id, found.path FROM content_versions found
             WHERE found.tenant_id = p.tenant_id AND found.content_id = p.content_id
               AND found.version = p.unchanged_version)
         ORDER BY p.root_id, p.path",
    )
    .bind(&ids)
    .bind(&numbers)
    .bind(&roots)
    .fetch_all(&mut **transaction)
    .await?;
    let (mut unchanged, mut followed) = (HeldAt::new(), HeldAt::new());
    for (id, version, is_unchanged, root, path) in held {
        let root = RootId::from(root);
        let at = if is_unchanged {
            &mut unchanged
        } else {
            &mut followed
        };
        let held = at.entry((id, version)).or_default();
        held.push(Location { root, path });
    }
    Ok((unchanged, followed))
}

/// When the root `id`, which the tenant has, was created.
async fn load_created_at(
    transaction: &mut Transaction,
    id: RootId,
) -> Result<OffsetDateTime, sqlx::Error> {
    sqlx::query_scalar("SELECT created_at FROM content_roots WHERE root_id = $1")
        .bind(id.uuid())
        .fetch_one(&mut **transaction)
        .await
}

/// The refusal of `location`, whose path holds something else.
fn path_in_use(location: &Location) -> ApiError {
    ApiError::new(
        Code::PathInUse,
        format!(
            "the path {} of the root {} holds something else, or lies in the directory of an item or a section \
             placed there",
            location.path, location.root
        ),
    )
}
