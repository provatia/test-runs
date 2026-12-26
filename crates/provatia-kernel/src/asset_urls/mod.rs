//! Asset URLs, and the route that serves them: a candidate's browser loads
//! an asset of a delivery from `/v1/assets/<grant>/<asset>`, without
//! credentials and from a page on any origin. A response may be cached until
//! its [`grant`] expires.
//!
//! The URL of an asset opens that asset alone. A stylesheet, a module, and a
//! web page name other files by relative references, so the identifier is
//! followed by the asset's path in its root, which its grant does not cover:
//! such a reference resolves to a URL of the same grant with another path,
//! which opens the file when [`assets::loaded_by`] finds that the asset may
//! load it. A stylesheet that another imports is answered with its own URL,
//! against which a browser resolves the references in it.

pub(crate) mod grant;
mod range;

use std::fmt::Write as _;
use std::sync::Arc;

use axum::Extension;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, Method, StatusCode, header};
use axum::response::{IntoResponse, Redirect, Response};
use provatia_qti::AssetKind;
use provatia_qti_package::module_file;
use provatia_service::telemetry::RequestContext;
use quick_cache::sync::Cache;
use serde::Deserialize;
use time::OffsetDateTime;

use self::grant::Grant;
use self::range::Requested;
use crate::api::problem::{ApiError, Code, InternalErrorProblem, Problem};
use crate::content::{assets, nfc};
use crate::database::{Database, Transaction, tenant_transaction};
use crate::id::{AssetId, DeliveryId, RootId, TenantId};
use crate::storage::AssetObject;
use crate::storage::Storage;
use crate::tenancy;
use crate::tenancy::Directory;
use crate::tenancy::tenants::TenantState;

/// The tenants whose asset keys an instance keeps.
const MAX_ASSET_KEYS: usize = 4096;

/// What an instance signs asset URLs with, and checks them by: its cache of
/// the tenants' asset keys, which copies share. A tenant's key never
/// changes, so an entry is never stale, and the asset route checks a grant's
/// signature before any other database work; `docs/kernel.md#caches` gives
/// the cache's size.
#[derive(Debug, Clone)]
pub(crate) struct AssetUrls(Arc<Cache<TenantId, Arc<[u8]>>>);

impl AssetUrls {
    /// The asset key of `tenant`, read by `read` when the instance does not
    /// hold it.
    ///
    /// # Errors
    ///
    /// Returns the failure of `read`, which is not kept.
    pub(crate) async fn key<E>(
        &self,
        tenant: TenantId,
        read: impl Future<Output = Result<Vec<u8>, E>>,
    ) -> Result<Arc<[u8]>, E> {
        self.0
            .get_or_insert_async(&tenant, async { read.await.map(Arc::from) })
            .await
    }
}

impl Default for AssetUrls {
    fn default() -> Self {
        Self(Arc::new(Cache::new(MAX_ASSET_KEYS)))
    }
}

/// The path of an asset request.
#[derive(Debug, Deserialize)]
pub(crate) struct AssetPath {
    grant: String,
    path: String,
}

#[utoipa::path(
    get,
    path = "/assets/{grant}/{*path}",
    operation_id = "get_asset",
    tag = "assets",
    summary = "Load an asset of a delivery",
    description = "Serves an asset of a delivery's content to a candidate's browser, without credentials. \
                   The URL comes from the candidate view of an item, and opens the asset that the view names, and what \
                   a stylesheet, a module, or a web page of the view loads by a relative reference; it is valid for the \
                   hour it was issued in and the next, and the response may be cached until then. Every response permits any \
                   origin to read it. A `Range` of one byte range is served as RFC 9110 section 14 states, so that \
                   media can be seeked; a `Range` of several ranges, of another unit, or sent with `If-Range` is \
                   answered with the whole asset.",
    params(
        ("grant" = String, Path, description = "The grant of access to the asset"),
        ("path" = String, Path, description = "The asset's identifier; of a stylesheet, a module, and a web page followed by `/` and a path within its root, and of a file to save by `/` and its name"),
    ),
    responses(
        (
            status = 200,
            description = "The asset, in its media type",
            content(("*/*")),
            headers(
                ("Cache-Control" = String, description = "Public and immutable until the grant expires"),
                ("Access-Control-Allow-Origin" = String, description = "`*`"),
                ("X-Content-Type-Options" = String, description = "`nosniff`"),
                ("Content-Security-Policy" = String, description = "`sandbox`, so that an asset opened as a page runs in an opaque origin"),
                ("Accept-Ranges" = String, description = "`bytes`"),
            )
        ),
        (
            status = 206,
            description = "The range of the asset a `Range` of one byte range asks for, in the asset's media type",
            content(("*/*")),
            headers(
                ("Cache-Control" = String, description = "Public and immutable until the grant expires"),
                ("Access-Control-Allow-Origin" = String, description = "`*`"),
                ("X-Content-Type-Options" = String, description = "`nosniff`"),
                ("Content-Security-Policy" = String, description = "`sandbox`, so that an asset opened as a page runs in an opaque origin"),
                ("Accept-Ranges" = String, description = "`bytes`"),
                ("Content-Range" = String, description = "The range sent and the asset's size, as `bytes <first>-<last>/<size>`"),
            )
        ),
        (
            status = 307,
            description = "The asset is a stylesheet that another imports, and has a URL of its own, against which the \
                           references in it resolve",
            headers(
                ("Location" = String, description = "That URL, valid for as long"),
                ("Cache-Control" = String, description = "Public and immutable until the grant expires"),
                ("Access-Control-Allow-Origin" = String, description = "`*`"),
            )
        ),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "The grant has expired, and a newly retrieved item carries a valid URL: `grant_expired`; or its tenant is suspended: `tenant_suspended`", body = Problem, content_type = "application/problem+json"),
        (
            status = 503,
            description = "The database or the object store did not answer in time; the request may be repeated: `temporarily_unavailable`",
            body = Problem,
            content_type = "application/problem+json",
            headers(("Retry-After" = u64, description = "The seconds after which to repeat the request")),
        ),
        (status = 404, description = "No such asset, an identifier of another type, or one that the grant does not open: `not_found`", body = Problem, content_type = "application/problem+json"),
        (
            status = 416,
            description = "The range asked for starts at or beyond the end of the asset; the body is empty",
            headers(
                ("Content-Range" = String, description = "The asset's size, as `bytes */<size>`"),
                ("Access-Control-Allow-Origin" = String, description = "`*`"),
            )
        ),
        InternalErrorProblem,
    ),
)]
pub(crate) async fn serve(
    State(directory): State<Arc<Directory>>,
    State(asset_urls): State<AssetUrls>,
    State(storage): State<Storage>,
    Extension(context): Extension<Arc<RequestContext>>,
    (method, headers): (Method, HeaderMap),
    path: Result<Path<AssetPath>, PathRejection>,
) -> Result<Response, ApiError> {
    let Path(AssetPath { grant, path: asset }) = path?;
    let missing = || ApiError::not_found("the URL opens no asset");
    // No stored text holds U+0000, which PostgreSQL refuses.
    if asset.contains('\0') {
        return Err(missing());
    }
    let grant = Grant::parse(&grant).ok_or_else(missing)?;
    let (id, path) = match asset.split_once('/') {
        Some((id, path)) => (id, Some(path)),
        None => (asset.as_str(), None),
    };
    let id: AssetId = provatia_api::from_path(id)?;
    let tenant = grant.grant.tenant;
    let database = directory.database(tenant).await?.ok_or_else(missing)?;
    let key = match asset_key(&asset_urls, &database, tenant).await {
        // The tenant was deleted since the instance placed it.
        Err(sqlx::Error::RowNotFound) => return Err(missing()),
        key => key?,
    };
    // A grant of the whole opens the asset alone, whatever follows its
    // identifier.
    let (grant, path) = match grant.verify(&key, &asset) {
        Some(grant) => (grant, None),
        None => (grant.verify(&key, &any_path(id)).ok_or_else(missing)?, path),
    };
    #[expect(
        clippy::disallowed_methods,
        reason = "`docs/installing.md#clocks` says how far it may be off"
    )]
    let now = OffsetDateTime::now_utc();
    if !grant.is_valid_at(now) {
        return Err(ApiError::new(
            Code::GrantExpired,
            "the asset URL has expired; retrieve the item again for a valid one",
        ));
    }
    context.set_tenant(tenant);
    let mut transaction = tenant_transaction(&database, tenant).await?;
    let path = path.map(nfc);
    let (id, is_import) = match &path {
        Some(path) => assets::loaded_by(&mut transaction, id, path)
            .await?
            .ok_or_else(missing)?,
        None => (id, false),
    };
    let delivered = load_delivered(&mut transaction, grant.delivery, id).await?;
    transaction.commit().await?;
    let (object, media_type, size) = delivered.ok_or_else(missing)?;
    let cache_control = (
        header::CACHE_CONTROL,
        format!("public, max-age={}, immutable", grant.seconds_valid_at(now)),
    );
    if is_import {
        let own = written((grant, &*key), &any_path(id), &path.unwrap_or_default());
        return Ok(([cache_control], Redirect::temporary(&own)).into_response());
    }
    let accept_ranges = (header::ACCEPT_RANGES, "bytes".to_owned());
    match range::requested(&method, &headers, size) {
        Requested::Whole => {
            let asset = storage.load(tenant, &object).await?;
            Ok((
                [cache_control, accept_ranges],
                assets::response(media_type, asset),
            )
                .into_response())
        }
        Requested::Part(range) => {
            let content_range = format!("bytes {}-{}/{size}", range.start, range.end - 1);
            let asset = storage.load_range(tenant, &object, range).await?;
            Ok((
                StatusCode::PARTIAL_CONTENT,
                [
                    cache_control,
                    accept_ranges,
                    (header::CONTENT_RANGE, content_range),
                ],
                assets::response(media_type, asset),
            )
                .into_response())
        }
        Requested::Unsatisfiable => Ok((
            StatusCode::RANGE_NOT_SATISFIABLE,
            [(header::CONTENT_RANGE, format!("bytes */{size}"))],
        )
            .into_response()),
    }
}

/// The URL, path-absolute, of the asset at `path` of `root`, which a document
/// names as `kind`, with `grant` signed under `key`.
///
/// A name may tell an answer, so that a URL holds that of a file only where a
/// browser saves the file under it, or resolves references against its path.
#[must_use]
pub(crate) fn url(
    (grant, key): (&Grant, &[u8]),
    (root, path): (RootId, &str),
    kind: AssetKind,
) -> String {
    let id = if kind == AssetKind::Module {
        assets::id_at(root, &module_file(path))
    } else {
        assets::id_at(root, path)
    };
    let holds_references = match kind {
        AssetKind::Stylesheet | AssetKind::Module => true,
        AssetKind::File => assets::media_type(path) == "text/html",
        AssetKind::ModuleConfiguration | AssetKind::Download => false,
    };
    let (opened, path) = if holds_references {
        (any_path(id), path)
    } else if kind == AssetKind::Download {
        let name = path.rsplit('/').next().unwrap_or_default();
        (format!("{id}/{name}"), "")
    } else {
        (id.to_string(), "")
    };
    written((grant, key), &opened, path)
}

/// The URL, path-absolute, that holds `grant` signed under `key` for `opened`,
/// and then `path`. Each octet but those of `/` and of the unreserved
/// characters is percent-encoded (RFC 3986, section 2.3): a file's name may
/// hold a `#`, a `?`, or a `%`, which a URL reads otherwise.
fn written((grant, key): (&Grant, &[u8]), opened: &str, path: &str) -> String {
    let mut url = format!("/v1/assets/{}/", grant.sign(key, opened));
    for octet in opened.bytes().chain(path.bytes()) {
        if octet.is_ascii_alphanumeric() || b"/-._~".contains(&octet) {
            url.push(char::from(octet));
        } else {
            // Writing to a string never fails.
            let _ = write!(url, "%{octet:02X}");
        }
    }
    url
}

/// What the grant of an asset that names others by relative references opens:
/// the asset `id`, followed by any path.
fn any_path(id: AssetId) -> String {
    format!("{id}/")
}

/// The asset key of `tenant`, whose data `database` holds, as the
/// instance keeps it.
async fn asset_key(
    asset_urls: &AssetUrls,
    database: &Database,
    tenant: TenantId,
) -> Result<Arc<[u8]>, sqlx::Error> {
    asset_urls
        .key(tenant, async {
            let mut transaction = tenant_transaction(database, tenant).await?;
            let key = tenancy::load_asset_key(&mut transaction).await?;
            transaction.commit().await?;
            Ok(key)
        })
        .await
}

/// The object of `asset`, its media type, and its size in bytes, while the
/// tenant keeps `delivery`, for which it was granted.
async fn load_delivered(
    transaction: &mut Transaction,
    delivery: DeliveryId,
    asset: AssetId,
) -> Result<Option<(AssetObject, String, u64)>, ApiError> {
    let found: Option<DeliveredAsset> = sqlx::query_as(
        "SELECT (SELECT state FROM tenants) AS tenant_state,
                a.digest, a.object_id, a.media_type, a.size
         FROM assets a CROSS JOIN deliveries d
         WHERE a.asset_id = $2 AND d.delivery_id = $1 AND d.removal_job IS NULL",
    )
    .bind(delivery.uuid())
    .bind(asset.uuid())
    .fetch_optional(&mut **transaction)
    .await?;
    let Some(asset) = found else {
        return Ok(None);
    };
    asset.tenant_state.require_active(None)?;
    // The size of an asset is stored as at least 0.
    let size = u64::try_from(asset.size).unwrap_or_default();
    Ok(Some((asset.object, asset.media_type, size)))
}

/// An asset, with the state of its tenant.
#[derive(sqlx::FromRow)]
struct DeliveredAsset {
    tenant_state: TenantState,
    #[sqlx(flatten)]
    object: AssetObject,
    media_type: String,
    size: i64,
}
