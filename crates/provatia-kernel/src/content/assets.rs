//! Assets: files that content refers to, such as images and stylesheets,
//! uploaded at a root and path or imported in a package.

use std::collections::BTreeMap;
use std::time::Duration;

use axum::Json;
use axum::body::{Body, Bytes};
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use provatia_qti::xml::Element;
use provatia_qti::{
    CappedList, Diagnostic, DocumentError, MAX_DIAGNOSTICS_REPORTED, Position, excerpt,
    visit_asset_references,
};
use provatia_qti_package::resolve_href;
use provatia_qti_runtime::{IMAGE_HEADER_BYTES, ImageFile};
use provatia_service::log;
use serde::Serialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use super::creation::DocumentTurns;
use super::roots::{self, PathHolder};
use super::{Location, LocationQuery, documents, packages};
use provatia_api::{
    MAX_BODY_READ_TIME, MAX_DOCUMENT_BYTES, RequestError, fingerprint, held_length, read_limited,
};

use crate::api::blocking;
use crate::api::idempotency::{Claim, IdempotencyKey};
use crate::api::problem::{ApiCredentialProblems, ApiError, Code, Invalid};
use crate::database::{Transaction, tenant_transaction};
use crate::id::{AssetId, RootId, TenantId};
use crate::storage::{
    AssetObject, Naming, Staged, Storage, StoredAsset, UPLOAD_PART_BYTES, Upload,
};
use crate::tenancy::authentication::Credential;
use crate::tenancy::scope::Scope;
use crate::turns::Turns;

/// The maximum size of an asset uploaded through the API, in bytes: 100 MB, the
/// limit `specs/qti/content-packages` "Archive limits" sets for one file of a
/// package, so that an asset may be as large as one a package brings.
pub(crate) const MAX_ASSET_BYTES: usize = 100_000_000;
/// The most bytes an instance holds of the files and assets that arrive at
/// once: 256 MiB, a part of each of 51, or the whole of more that are smaller.
/// Whoever sends slowly keeps its room for as long as it sends.
const MAX_HELD_UPLOAD_BYTES: usize = 256 * 1024 * 1024;
/// The references of a document whose assets one statement looks for, each
/// a path of at most 1,024 bytes.
const NAMED_AT_ONCE: usize = 1000;
/// The optional whitespace of RFC 9110, section 5.6.3: spaces and tabs.
const WHITESPACE: [char; 2] = [' ', '\t'];

/// The room of the files and assets that arrive, [`MAX_HELD_UPLOAD_BYTES`],
/// of which each takes the bytes [`write()`] holds of it.
#[derive(Debug, Clone)]
pub(crate) struct UploadRoom(pub(crate) Turns);

impl Default for UploadRoom {
    fn default() -> Self {
        Self(Turns::new(MAX_HELD_UPLOAD_BYTES))
    }
}

/// An asset, at a path in a root.
#[derive(Debug, Serialize, ToSchema, sqlx::FromRow)]
pub(crate) struct Asset {
    /// The asset's identifier.
    #[sqlx(try_from = "Uuid")]
    id: AssetId,
    /// The root it is in.
    #[sqlx(try_from = "Uuid")]
    root: RootId,
    /// Its path within the root.
    path: String,
    /// Its media type.
    media_type: String,
    /// Its size in bytes.
    #[schema(minimum = 0)]
    size: i64,
    /// When it was created.
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
}

#[utoipa::path(
    post,
    path = "/assets",
    operation_id = "create_asset",
    tag = "content",
    summary = "Create an asset",
    description = "Stores the body as an asset at a path of a root, served in the media type that the extension of \
                   its path gives, or else in the one the request declares. A file that no content package may hold \
                   is refused, such as a stylesheet that loads something from another host.",
    params(
        LocationQuery,
        ("Idempotency-Key" = Option<String>, Header, nullable = false, description = "Makes a repeated request create nothing; see the API conventions"),
    ),
    request_body(content = Vec<u8>, content_type = "*/*", description = "The asset's bytes, declared in its media type: at most 100 MB, and of a stylesheet at most 2 MiB"),
    responses(
        (status = 201, description = "The asset created, or created by the first request with the idempotency key", body = Asset),
        (status = 409, description = "The path holds a content object or another asset: `path_in_use`"),
        (status = 413, description = "The body is longer than 100 MB, or than 2 MiB when it is a stylesheet: `body_too_large`; or has not arrived within 10 minutes: `body_too_slow`"),
        (status = 415, description = "The body is not declared in a media type: `unsupported_media_type`"),
        (status = 422, description = "The root or the path is invalid: `invalid_request`; or no content package may hold the file: `invalid_content`"),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["content:write"])),
)]
pub(crate) async fn create(
    credential: Credential,
    State(storage): State<Storage>,
    (State(UploadRoom(room)), State(DocumentTurns(documents))): (
        State<UploadRoom>,
        State<DocumentTurns>,
    ),
    idempotency_key: IdempotencyKey,
    location: Result<Query<LocationQuery>, QueryRejection>,
    headers: HeaderMap,
    mut body: Body,
) -> Result<(StatusCode, Json<Asset>), ApiError> {
    credential.require(Scope::ContentWrite)?;
    let location = location?.0.validate()?;
    let declared = headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .and_then(declared_media_type)
        .ok_or_else(|| {
            ApiError::new(
                Code::UnsupportedMediaType,
                "an asset is sent with its media type as Content-Type",
            )
        })?;
    let media_type = uploaded_media_type(&location.path, declared)?;
    // A root the tenant lacks, or a path that holds something, is refused
    // before the body is stored. A repeat of an earlier request finds the
    // path holding the asset that request created, and is answered once its
    // body is read. A concurrent request may take the path meanwhile, which
    // storing the asset checks again.
    let mut transaction = tenant_transaction(&credential.database, credential.tenant).await?;
    roots::require_root(&mut transaction, location.root).await?;
    let repeated = idempotency_key.used_for(&mut transaction).await?;
    roots::require_free(&mut transaction, &location, repeated).await?;
    transaction.commit().await?;
    let arriving = room.room_for(held_length(&body, UPLOAD_PART_BYTES)).await?;
    // A stylesheet is held whole, since a rule of it may be broken anywhere.
    if is_stylesheet(&media_type) {
        let stylesheet = read_limited(body, MAX_DOCUMENT_BYTES, MAX_BODY_READ_TIME).await?;
        let turn = documents.take().await?;
        let (path, bytes) = (location.path.clone(), stylesheet.clone());
        blocking::run(move || {
            let _turn = turn;
            packages::refuse_unpackable(&path, bytes)
        })
        .await?;
        body = Body::from(stylesheet);
    }
    let staged = stage(&storage, credential.tenant, &mut body).await?;
    drop(arriving);
    let uploaded = Uploaded {
        location,
        media_type,
        staged,
    };
    let asset = uploaded
        .record(&credential, &storage, &idempotency_key)
        .await?;
    Ok((StatusCode::CREATED, Json(asset)))
}

/// Whether a browser applies a file of `media_type` as a stylesheet.
fn is_stylesheet(media_type: &str) -> bool {
    media_type.split([';', ' ', '\t']).next() == Some("text/css")
}

/// The references to assets that `tree`, a QTI document as a tree, holds,
/// each once, where it is first written.
pub(super) fn references(tree: &Element) -> Vec<(Position, String)> {
    let mut first = BTreeMap::new();
    visit_asset_references(tree, &mut |position, reference| {
        first.entry(reference).or_insert(position);
    });
    let mut references: Vec<_> = first
        .into_iter()
        .map(|(reference, position)| (position, reference.to_owned()))
        .collect();
    references.sort_unstable();
    references
}

/// Checks that each of `named`, the [`references`] of a document submitted
/// at `location`, resolves to an asset of its root.
///
/// # Errors
///
/// Refuses a root the tenant does not have, and a document of which one
/// resolves to none, as an absolute URL does, or whose file is yet to be
/// uploaded (`invalid_content`).
pub(super) async fn require_assets(
    credential: &Credential,
    location: &Location,
    named: &[(Position, String)],
) -> Result<(), ApiError> {
    if named.is_empty() {
        return Ok(());
    }
    let mut transaction = tenant_transaction(&credential.database, credential.tenant).await?;
    roots::require_root(&mut transaction, location.root).await?;
    let mut absent = CappedList::new(MAX_DIAGNOSTICS_REPORTED);
    for named in named.chunks(NAMED_AT_ONCE) {
        let paths: Vec<Option<String>> = named
            .iter()
            .map(|(_, reference)| Some(resolve_href(&location.path, reference)?.to_string()))
            .collect();
        let held: Vec<bool> = sqlx::query_scalar(
            "SELECT EXISTS (SELECT FROM assets a WHERE a.root_id = $1 AND a.path = named.path)
             FROM unnest($2::text[]) WITH ORDINALITY AS named (path, place) ORDER BY named.place",
        )
        .bind(location.root.uuid())
        .bind(&paths)
        .fetch_all(&mut *transaction)
        .await?;
        for ((position, reference), _) in named.iter().zip(held).filter(|(_, held)| !held) {
            let detail = format!(
                "{} names no asset of the root: upload the file first, and name it by its path from the document",
                excerpt(reference)
            );
            absent.push(Diagnostic::new(*position, detail));
        }
    }
    transaction.commit().await?;
    if absent.is_empty() {
        return Ok(());
    }
    Err(documents::refused(
        "the document names files that its root does not hold; errors lists each",
        DocumentError::new(absent),
    ))
}

/// An asset to store, whose bytes are already in the object store.
#[derive(Debug)]
pub(super) struct NewAsset<'a> {
    /// The identifier of the new asset.
    pub(super) id: AssetId,
    /// Its path within the root.
    pub(super) path: &'a str,
    /// Where the object store holds its bytes.
    pub(super) object: &'a AssetObject,
    /// The media type it is served with.
    pub(super) media_type: &'a str,
    /// Its size in bytes.
    pub(super) size: i64,
    /// The image its bytes hold, if any.
    pub(super) image: Option<&'a ImageFile>,
}

/// An upload staged in the object store, to record as an asset at
/// `location`, served in `media_type`.
struct Uploaded {
    location: Location,
    media_type: String,
    staged: StagedUpload,
}

impl Uploaded {
    /// Records the upload as a new asset, unless the request repeats one
    /// with its idempotency key, and returns the asset. The staged bytes
    /// become an object of their own for a new asset whose bytes no asset
    /// of the tenant holds, and are removed otherwise.
    ///
    /// # Errors
    ///
    /// Refuses a file that no package may hold, a path that holds something
    /// else, and a reused idempotency key.
    async fn record(
        &self,
        credential: &Credential,
        storage: &Storage,
        idempotency_key: &IdempotencyKey,
    ) -> Result<Asset, ApiError> {
        let kept = self.keep(credential, storage, idempotency_key).await;
        if !matches!(
            kept,
            Ok(Kept::New {
                written: Some(_),
                ..
            })
        ) {
            self.discard(storage).await;
        }
        let (fingerprint, written, naming) = match kept? {
            Kept::New {
                fingerprint,
                written,
                naming,
            } => (fingerprint, written, naming),
            Kept::Repeat(earlier) => {
                let mut transaction =
                    tenant_transaction(&credential.database, credential.tenant).await?;
                let asset = load(&mut transaction, earlier).await?;
                transaction.commit().await?;
                return Ok(asset);
            }
        };
        naming
            .within(self.name(credential, idempotency_key, &fingerprint, written))
            .await
    }

    /// Keeps the staged bytes as an object of their own, once the refusals
    /// a new asset can meet are made, which no transaction may span, unless
    /// the request repeats one with its idempotency key or an asset of the
    /// tenant holds the same bytes.
    async fn keep(
        &self,
        credential: &Credential,
        storage: &Storage,
        idempotency_key: &IdempotencyKey,
    ) -> Result<Kept, ApiError> {
        let location = &self.location;
        // A stylesheet was checked whole.
        if !is_stylesheet(&self.media_type) {
            packages::refuse_unpackable(&location.path, self.staged.head.clone())?;
        }
        let fingerprint = fingerprint(
            "create asset",
            &[
                location.root.to_string().as_bytes(),
                location.path.as_bytes(),
                self.media_type.as_bytes(),
                &self.staged.digest,
            ],
        );
        let mut transaction = tenant_transaction(&credential.database, credential.tenant).await?;
        let earlier = idempotency_key
            .earlier(&mut transaction, &fingerprint)
            .await?;
        if let Some(earlier) = earlier {
            transaction.commit().await?;
            return Ok(Kept::Repeat(AssetId::from(earlier)));
        }
        roots::require_free(&mut transaction, location, None).await?;
        let held = load_objects_by_digest(&mut transaction, &[&self.staged.digest]).await?;
        transaction.commit().await?;
        let naming = Naming::begin(MAX_BODY_READ_TIME);
        if !held.is_empty() {
            return Ok(Kept::New {
                fingerprint,
                written: None,
                naming,
            });
        }
        let object = AssetObject::new(self.staged.digest.clone());
        storage
            .keep(credential.tenant, &self.staged.staged, &object)
            .await?;
        Ok(Kept::New {
            fingerprint,
            written: Some(object),
            naming,
        })
    }

    /// Records the new asset of the request of `fingerprint`, whose bytes a
    /// committed asset holds, or else `written`, and returns it; a repeat of
    /// the request with its idempotency key returns the asset the first one
    /// created.
    async fn name(
        &self,
        credential: &Credential,
        idempotency_key: &IdempotencyKey,
        fingerprint: &[u8],
        written: Option<AssetObject>,
    ) -> Result<Asset, ApiError> {
        let id = AssetId::generate();
        let mut transaction = tenant_transaction(&credential.database, credential.tenant).await?;
        let id = match idempotency_key
            .claim(&mut transaction, credential.tenant, fingerprint, id.uuid())
            .await?
        {
            Claim::New => {
                roots::hold_roots(&mut transaction, credential.tenant).await?;
                roots::require_root(&mut transaction, self.location.root).await?;
                // The object of an asset committed since is named, and
                // `written` is left to the collection.
                let object = load_objects_by_digest(&mut transaction, &[&self.staged.digest])
                    .await?
                    .into_iter()
                    .next()
                    .or(written)
                    .ok_or_else(bytes_deleted)?;
                let new = NewAsset {
                    id,
                    path: &self.location.path,
                    object: &object,
                    media_type: &self.media_type,
                    size: self.staged.size,
                    image: self.staged.image.as_ref(),
                };
                let tenant = credential.tenant;
                insert(&mut transaction, tenant, self.location.root, &[new]).await?;
                let holder = PathHolder::Asset(id);
                roots::insert_path(&mut transaction, tenant, &self.location, holder).await?;
                id
            }
            Claim::Repeat(earlier) => AssetId::from(earlier),
        };
        let asset = load(&mut transaction, id).await?;
        transaction.commit().await?;
        Ok(asset)
    }

    /// Removes the staged bytes.
    async fn discard(&self, storage: &Storage) {
        if let Err(error) = storage.discard(&self.staged.staged).await {
            // The staged object stays, which the collection removes.
            log::error(
                "an upload's staged object was not removed",
                [("error", json!(log::chain(&error)))],
            );
        }
    }
}

/// What keeping an upload found.
enum Kept {
    /// The request creates a new asset: its fingerprint, the object it wrote
    /// from the staged bytes unless an asset of the tenant holds them, and
    /// the deadline for naming it.
    New {
        fingerprint: Vec<u8>,
        written: Option<AssetObject>,
        naming: Naming,
    },
    /// The request repeats the one that created this asset.
    Repeat(AssetId),
}

/// An upload staged whole, with the SHA-256 digest of its bytes, the first of
/// them, their number, and the image they hold, if any.
struct StagedUpload {
    staged: Staged,
    digest: Vec<u8>,
    head: Bytes,
    size: i64,
    image: Option<ImageFile>,
}

/// What is learnt of an asset's bytes as they pass: their SHA-256 digest, and
/// the image their first [`IMAGE_HEADER_BYTES`] show.
#[derive(Default)]
pub(super) struct Passing {
    hasher: Sha256,
    header: Vec<u8>,
}

impl Passing {
    /// Learns from `chunk`, the bytes after those before it.
    pub(super) fn pass(&mut self, chunk: &[u8]) {
        self.hasher.update(chunk);
        let wanted = IMAGE_HEADER_BYTES
            .saturating_sub(self.header.len())
            .min(chunk.len());
        self.header
            .extend_from_slice(chunk.get(..wanted).unwrap_or_default());
    }

    /// The digest of the bytes passed, and the image they hold, if any.
    pub(super) fn finish(self) -> (Vec<u8>, Option<ImageFile>) {
        (
            self.hasher.finalize().to_vec(),
            ImageFile::identify(&self.header),
        )
    }
}

/// Stages `body` in `storage` as an upload of `tenant`, learning its digest
/// and the image it holds as it arrives.
///
/// # Errors
///
/// Refuses a body longer than [`MAX_ASSET_BYTES`], or that cannot be read,
/// abandoning the upload.
async fn stage(
    storage: &Storage,
    tenant: TenantId,
    body: &mut Body,
) -> Result<StagedUpload, ApiError> {
    provatia_api::require_length(body, MAX_ASSET_BYTES)?;
    let (upload, staged) = storage.begin_upload(tenant).await?;
    let mut passing = Passing::default();
    let bounds = (MAX_ASSET_BYTES, MAX_BODY_READ_TIME);
    let size = write(upload, body, bounds, |chunk| passing.pass(chunk)).await?;
    let head = Bytes::copy_from_slice(&passing.header);
    let (digest, image) = passing.finish();
    Ok(StagedUpload {
        staged,
        digest,
        head,
        size,
        image,
    })
}

/// Writes `body` to `upload` as it arrives, passing each chunk, of the size
/// the connection reads, to `each` first, so that no more of it is held in
/// memory than one part of it, and returns its length in bytes.
///
/// # Errors
///
/// Refuses a body longer than `max_bytes`, that cannot be read, or that is not
/// received within `deadline`, abandoning the upload and the parts it sent.
pub(crate) async fn write(
    mut upload: Upload,
    body: &mut Body,
    (max_bytes, deadline): (usize, Duration),
    mut each: impl FnMut(&[u8]),
) -> Result<i64, ApiError> {
    let read = provatia_api::received(deadline, async {
        let mut size: usize = 0;
        while let Some(chunk) = provatia_api::next_chunk(body).await {
            let chunk = chunk?;
            size += chunk.len();
            if size > max_bytes {
                return Err(RequestError::TooLarge.into());
            }
            each(&chunk);
            upload.write(&chunk).await?;
        }
        Ok(size)
    })
    .await;
    let size = match read {
        Ok(size) => size,
        Err(error) => {
            if let Err(abandoned) = upload.abort().await {
                // The parts sent stay, which no row names: the collection
                // removes them from a directory, and the bucket's lifecycle
                // rule from a bucket.
                log::error(
                    "an upload refused was not abandoned",
                    [("error", json!(log::chain(&abandoned)))],
                );
            }
            return Err(error);
        }
    };
    upload.finish().await?;
    // The size is at most `max_bytes`, which an `i64` holds.
    Ok(i64::try_from(size).unwrap_or(i64::MAX))
}

/// The answer with `asset` in its `media_type`. An asset is served from the
/// kernel's origin, so the browser is told to sandbox one opened as a page,
/// such as HTML or SVG; every answer of the kernel forbids sniffing another
/// type.
#[must_use]
pub(crate) fn response(media_type: String, asset: StoredAsset) -> Response {
    (
        [
            (header::CONTENT_TYPE, media_type),
            (header::CONTENT_LENGTH, asset.size.to_string()),
            (header::CONTENT_SECURITY_POLICY, "sandbox".to_owned()),
        ],
        asset.body,
    )
        .into_response()
}

/// The media type of a file at `path`, by its extension:
/// `application/octet-stream` for one that says nothing.
#[must_use]
pub(crate) fn media_type(path: &str) -> &'static str {
    type_of_extension(path).unwrap_or("application/octet-stream")
}

/// The media type of an asset uploaded to `path`: that of its extension, as an
/// import gives it, or else the one its request `declared`.
///
/// # Errors
///
/// Refuses a stylesheet that its name does not call one, since a package knows
/// it by its name.
fn uploaded_media_type(path: &str, declared: String) -> Result<String, ApiError> {
    match type_of_extension(path) {
        Some(known) => Ok(known.to_owned()),
        None if is_stylesheet(&declared) => {
            let detail = "must end in .css, since the asset is declared as a stylesheet";
            Err(ApiError::invalid_request(vec![Invalid::field(
                "path", detail,
            )]))
        }
        None => Ok(declared),
    }
}

/// The media type that the extension of `path` stands for, if it is listed.
fn type_of_extension(path: &str) -> Option<&'static str> {
    let (_, extension) = path.rsplit_once('.')?;
    Some(match extension.to_ascii_lowercase().as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "svg" => "image/svg+xml",
        "webp" => "image/webp",
        "avif" => "image/avif",
        // Without it a stylesheet takes the encoding of the page around it.
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "text/javascript",
        "json" => "application/json",
        "xml" => "application/xml",
        "html" | "htm" => "text/html",
        "txt" => "text/plain",
        "vtt" => "text/vtt",
        "pdf" => "application/pdf",
        "mp3" => "audio/mpeg",
        "m4a" => "audio/mp4",
        "wav" => "audio/wav",
        "oga" | "ogg" => "audio/ogg",
        "mp4" | "m4v" => "video/mp4",
        "webm" => "video/webm",
        "ogv" => "video/ogg",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        _ => return None,
    })
}

/// Records each of `assets` in `root`, whose paths [`roots`] places.
pub(super) async fn insert(
    transaction: &mut Transaction,
    tenant: TenantId,
    root: RootId,
    assets: &[NewAsset<'_>],
) -> Result<(), sqlx::Error> {
    let mut ids = Vec::with_capacity(assets.len());
    let mut paths = Vec::with_capacity(assets.len());
    let mut digests = Vec::with_capacity(assets.len());
    let mut objects = Vec::with_capacity(assets.len());
    let mut media_types = Vec::with_capacity(assets.len());
    let mut sizes = Vec::with_capacity(assets.len());
    let mut image_types = Vec::with_capacity(assets.len());
    let mut image_widths = Vec::with_capacity(assets.len());
    let mut image_heights = Vec::with_capacity(assets.len());
    for new in assets {
        let image_size = new.image.and_then(|image| image.size);
        ids.push(new.id.uuid());
        paths.push(new.path);
        digests.push(new.object.digest.as_slice());
        objects.push(new.object.object);
        media_types.push(new.media_type);
        sizes.push(new.size);
        image_types.push(new.image.map(|image| image.media_type));
        image_widths.push(image_size.map(|size| i64::from(size.width)));
        image_heights.push(image_size.map(|size| i64::from(size.height)));
    }
    sqlx::query(
        "INSERT INTO assets (tenant_id, root_id, asset_id, path, digest, object_id, media_type, size,
                             image_type, image_width, image_height)
         SELECT $1, $2, asset.*
         FROM unnest($3::uuid[], $4::text[], $5::bytea[], $6::uuid[], $7::text[], $8::bigint[],
                     $9::text[], $10::bigint[], $11::bigint[]) AS asset",
    )
    .bind(tenant.uuid())
    .bind(root.uuid())
    .bind(&ids)
    .bind(&paths)
    .bind(&digests)
    .bind(&objects)
    .bind(&media_types)
    .bind(&sizes)
    .bind(&image_types)
    .bind(&image_widths)
    .bind(&image_heights)
    .execute(&mut **transaction)
    .await?;
    Ok(())
}

/// An asset of a root, as an export reads it.
#[derive(Debug, sqlx::FromRow)]
pub(super) struct RootAsset {
    /// The root.
    #[sqlx(try_from = "Uuid")]
    pub(super) root: RootId,
    /// Its path within the root.
    pub(super) path: String,
    /// Where the object store holds its bytes.
    #[sqlx(flatten)]
    pub(super) object: AssetObject,
}

/// For each of `digests` that an asset of the transaction's tenant holds
/// the bytes of, the object of one such asset, which stays named until the
/// asset's root is deleted ([`roots::hold_roots`]).
pub(super) async fn load_objects_by_digest(
    transaction: &mut Transaction,
    digests: &[&[u8]],
) -> Result<Vec<AssetObject>, sqlx::Error> {
    sqlx::query_as(
        "SELECT DISTINCT ON (digest) digest, object_id FROM assets
         WHERE digest = ANY($1) ORDER BY digest, object_id",
    )
    .bind(digests)
    .fetch_all(&mut **transaction)
    .await
}

/// The refusal of a request that wrote no object for bytes an asset held,
/// whose root was deleted since.
pub(super) fn bytes_deleted() -> ApiError {
    ApiError::new(
        Code::TemporarilyUnavailable,
        "an asset with the same bytes was deleted while the request was served; repeat the request",
    )
    .with_retry_after(Duration::from_secs(1))
}

/// The assets of `roots`, by root and path.
pub(super) async fn list_by_roots(
    transaction: &mut Transaction,
    roots: &[RootId],
) -> Result<Vec<RootAsset>, sqlx::Error> {
    let roots: Vec<Uuid> = roots.iter().map(|root| root.uuid()).collect();
    sqlx::query_as(
        "SELECT root_id AS root, path, digest, object_id FROM assets WHERE root_id = ANY($1)
         ORDER BY root_id, path",
    )
    .bind(&roots)
    .fetch_all(&mut **transaction)
    .await
}

/// The size of the assets of `roots`, in bytes.
pub(super) async fn total_bytes(
    transaction: &mut Transaction,
    roots: &[RootId],
) -> Result<i64, sqlx::Error> {
    let roots: Vec<Uuid> = roots.iter().map(|root| root.uuid()).collect();
    sqlx::query_scalar(
        "SELECT coalesce(sum(size), 0)::bigint
         FROM assets WHERE root_id = ANY($1)",
    )
    .bind(&roots)
    .fetch_one(&mut **transaction)
    .await
}

/// The assets in `root`, by path.
pub(super) async fn list_by_root(
    transaction: &mut Transaction,
    root: RootId,
) -> Result<Vec<Asset>, sqlx::Error> {
    sqlx::query_as(
        "SELECT asset_id AS id, root_id AS root, path, media_type, size, created_at FROM assets
         WHERE root_id = $1 ORDER BY path",
    )
    .bind(root.uuid())
    .fetch_all(&mut **transaction)
    .await
}

/// The asset `id`, which the tenant has.
async fn load(transaction: &mut Transaction, id: AssetId) -> Result<Asset, sqlx::Error> {
    sqlx::query_as(
        "SELECT asset_id AS id, root_id AS root, path, media_type, size, created_at FROM assets
         WHERE asset_id = $1",
    )
    .bind(id.uuid())
    .fetch_one(&mut **transaction)
    .await
}

/// The media type `declared` names, as section 8.3.1 of RFC 9110 defines
/// it: its type and subtype in lower case, which RFC 9110 compares without
/// regard to case, and its parameters as written; `None` when it is not a
/// media type. The crate `mime` refuses what the RFC allows: white space
/// before a `;`, a quoted pair, and an empty quoted string.
pub(crate) fn declared_media_type(declared: &str) -> Option<String> {
    let (essence, parameters) = declared
        .find([';', ' ', '\t'])
        .map_or((declared, ""), |end| declared.split_at(end));
    let (kind, subtype) = essence.split_once('/')?;
    let valid = token_length(kind) == kind.len()
        && token_length(subtype) == subtype.len()
        && !kind.is_empty()
        && !subtype.is_empty()
        && are_parameters(parameters);
    valid.then(|| format!("{}{parameters}", essence.to_ascii_lowercase()))
}

/// Whether `text` is the `parameters` of RFC 9110, section 5.6.6:
/// `*( OWS ";" OWS [ parameter ] )`, each parameter a token, `=`, and a
/// token or a quoted string.
fn are_parameters(text: &str) -> bool {
    let mut rest = text;
    loop {
        rest = rest.trim_start_matches(WHITESPACE);
        let Some(after) = rest.strip_prefix(';') else {
            return rest.is_empty();
        };
        rest = after.trim_start_matches(WHITESPACE);
        let name = token_length(rest);
        if name == 0 {
            continue;
        }
        let Some(value) = rest.get(name..).and_then(|rest| rest.strip_prefix('=')) else {
            return false;
        };
        let length = if value.starts_with('"') {
            quoted_string_length(value)
        } else {
            Some(token_length(value)).filter(|length| *length > 0)
        };
        let Some(after) = length.and_then(|length| value.get(length..)) else {
            return false;
        };
        rest = after;
    }
}

/// The length of the `token` of RFC 9110, section 5.6.2, that `text`
/// begins with: its leading `tchar`s.
fn token_length(text: &str) -> usize {
    text.bytes()
        .take_while(|byte| byte.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(byte))
        .count()
}

/// The length of the `quoted-string` of RFC 9110, section 5.6.4, that
/// `text` begins with, or `None` when it begins with none.
fn quoted_string_length(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    if bytes.first() != Some(&b'"') {
        return None;
    }
    let mut at = 1;
    loop {
        match *bytes.get(at)? {
            b'"' => return Some(at + 1),
            b'\\' => {
                let escaped = *bytes.get(at + 1)?;
                if escaped != b'\t' && !(b' '..=b'~').contains(&escaped) {
                    return None;
                }
                at += 2;
            }
            byte if byte == b'\t' || (b' '..=b'~').contains(&byte) => at += 1,
            _ => return None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use provatia_qti_package::Limits;

    #[test]
    fn an_asset_may_be_as_large_as_one_file_of_a_package() {
        assert_eq!(
            u64::try_from(MAX_ASSET_BYTES).expect("the limit fits in 64 bits"),
            Limits::default().file_bytes
        );
    }

    #[test]
    fn a_declared_media_type_is_read_as_rfc_9110_defines_it() {
        for (declared, read) in [
            ("image/png", "image/png"),
            ("Image/SVG+XML", "image/svg+xml"),
            ("text/css; charset=utf-8", "text/css; charset=utf-8"),
            (
                "text/plain;charset=\"utf-8\";format=flowed",
                "text/plain;charset=\"utf-8\";format=flowed",
            ),
            (
                "text/plain ; ;charset=\"a\\\"b\"",
                "text/plain ; ;charset=\"a\\\"b\"",
            ),
        ] {
            assert_eq!(
                declared_media_type(declared).as_deref(),
                Some(read),
                "{declared}"
            );
        }
        for declared in [
            "",
            "image",
            "image/",
            "/png",
            "image/png/x",
            "image png",
            "text/css; charset",
            "text/css; charset=",
            "text/css; charset=\"utf-8",
            "text/css; charset=a b",
            "text/css x",
        ] {
            assert_eq!(declared_media_type(declared), None, "{declared}");
        }
    }

    #[test]
    fn a_media_type_follows_the_extension_whatever_its_case() {
        assert_eq!(media_type("images/mars.png"), "image/png");
        assert_eq!(media_type("styles/SLICE.CSS"), "text/css; charset=utf-8");
        assert_eq!(media_type("data/table.bin"), "application/octet-stream");
        assert_eq!(media_type("images.v2/README"), "application/octet-stream");
        assert_eq!(media_type("README"), "application/octet-stream");
    }
}
