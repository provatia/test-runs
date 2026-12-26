//! Asset URLs, and the route that serves them: a candidate's browser loads
//! the assets of a delivery from `/v1/assets/<grant>/<root>/<path>`,
//! without credentials and from a page on any origin.
//!
//! The path keeps an asset's place in its root, so a relative reference
//! from one asset to another, such as a stylesheet's reference to an image,
//! resolves to the other asset's URL. A response may be cached until its
//! [`grant`] expires.

pub mod grant;
mod range;

use std::fmt::Write as _;
use std::sync::Arc;

use axum::Extension;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, Method, StatusCode, header};
use axum::response::{IntoResponse, Response};
use provatia_service::telemetry::RequestContext;
use quick_cache::sync::Cache;
use serde::Deserialize;
use time::OffsetDateTime;
use uuid::Uuid;

use self::grant::Grant;
use self::range::Requested;
use crate::api::problem::{ApiError, Code, InternalErrorProblem, Problem};
use crate::content::cache::ContentCache;
use crate::content::{assets, nfc, test_content};
use crate::database::{Database, Transaction, tenant_transaction};
use crate::id::{DeliveryId, RootId, TenantId, TestId};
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
    root: String,
    path: String,
}

#[utoipa::path(
    get,
    path = "/assets/{grant}/{root}/{*path}",
    operation_id = "get_asset",
    tag = "assets",
    summary = "Load an asset of a delivery",
    description = "Serves an asset of a delivery's content to a candidate's browser, without credentials. \
                   The URL comes from the candidate view of an item; it is valid for the hour it was issued in \
                   and the next, and the response may be cached until then. Every response permits any \
                   origin to read it. A `Range` of one byte range is served as RFC 9110 section 14 states, so that \
                   media can be seeked; a `Range` of several ranges, of another unit, or sent with `If-Range` is \
                   answered with the whole asset.",
    params(
        ("grant" = String, Path, description = "The grant of access to the delivery's assets"),
        ("root" = RootId, Path, description = "The root holding the asset"),
        ("path" = String, Path, description = "The asset's path within the root, which may contain `/`"),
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
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "The grant has expired, and a newly retrieved item carries a valid URL: `grant_expired`; or its tenant is suspended: `tenant_suspended`", body = Problem, content_type = "application/problem+json"),
        (
            status = 503,
            description = "The database or the object store did not answer in time; the request may be repeated: `temporarily_unavailable`",
            body = Problem,
            content_type = "application/problem+json",
            headers(("Retry-After" = u64, description = "The seconds after which to repeat the request")),
        ),
        (status = 404, description = "No such asset of the delivery, an identifier of another type, or a grant that is not valid: `not_found`", body = Problem, content_type = "application/problem+json"),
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
    State(cache): State<Arc<ContentCache>>,
    State(storage): State<Storage>,
    Extension(context): Extension<Arc<RequestContext>>,
    (method, headers): (Method, HeaderMap),
    path: Result<Path<AssetPath>, PathRejection>,
) -> Result<Response, ApiError> {
    let Path(AssetPath { grant, root, path }) = path?;
    let missing = || ApiError::not_found(format!("the delivery has no asset at {path} of {root}"));
    // No stored text holds U+0000, which PostgreSQL refuses.
    if path.contains('\0') {
        return Err(missing());
    }
    let grant = Grant::parse(&grant).ok_or_else(missing)?;
    let root: RootId = provatia_api::from_path(&root)?;
    let tenant = grant.grant.tenant;
    let database = directory.database(tenant).await?.ok_or_else(missing)?;
    let key = match asset_key(&asset_urls, &database, tenant).await {
        // The tenant was deleted since the instance placed it.
        Err(sqlx::Error::RowNotFound) => return Err(missing()),
        key => key?,
    };
    let grant = grant.verify(&key).ok_or_else(missing)?;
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
    let delivered = load_delivered(
        &mut transaction,
        &cache,
        (tenant, grant.delivery),
        (root, &nfc(&path)),
    )
    .await?;
    transaction.commit().await?;
    let (object, media_type, size) = delivered.ok_or_else(missing)?;
    let cache_control = (
        header::CACHE_CONTROL,
        format!("public, max-age={}, immutable", grant.seconds_valid_at(now)),
    );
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

/// The URL, path-absolute and ending in `/`, under which `signed_grant`
/// serves the assets of `root` at their paths.
#[must_use]
pub(crate) fn root_url(signed_grant: &str, root: RootId) -> String {
    format!("/v1/assets/{signed_grant}/{root}/")
}

/// The URL of the asset at `path` below `root_url`, the URL of its root. Each
/// octet of the path but those of `/` and of the unreserved characters is
/// percent-encoded (RFC 3986, section 2.3): a file's name may hold a `#`, a
/// `?`, or a `%`, which a URL reads otherwise, and a space or a comma, which
/// may end a URL in a `srcset`.
#[must_use]
pub(crate) fn url(root_url: &str, path: &str) -> String {
    let mut url = root_url.to_owned();
    for octet in path.bytes() {
        if octet.is_ascii_alphanumeric() || b"/-._~".contains(&octet) {
            url.push(char::from(octet));
        } else {
            // Writing to a string never fails.
            let _ = write!(url, "%{octet:02X}");
        }
    }
    url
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

/// The object of the asset at `path` of `root`, its media type, and its
/// size in bytes, when `delivery` of `tenant` delivers content of the root:
/// its test version, an item version that one pins, or an item version a
/// rescoring of the delivery put in the place of one, so that a grant
/// reaches only its delivery's assets.
async fn load_delivered(
    transaction: &mut Transaction,
    cache: &ContentCache,
    (tenant, delivery): (TenantId, DeliveryId),
    (root, path): (RootId, &str),
) -> Result<Option<(AssetObject, String, u64)>, ApiError> {
    let found: Option<DeliveredAsset> = sqlx::query_as(
        "SELECT (SELECT state FROM tenants) AS tenant_state,
                a.digest, a.object_id, a.media_type, a.size, d.test_id, d.test_version
         FROM assets a CROSS JOIN deliveries d
         WHERE a.root_id = $2 AND a.path = $3 AND d.delivery_id = $1 AND d.removal_job IS NULL",
    )
    .bind(delivery.uuid())
    .bind(root.uuid())
    .bind(path)
    .fetch_optional(&mut **transaction)
    .await?;
    let Some(asset) = found else {
        return Ok(None);
    };
    asset.tenant_state.require_active(None)?;
    let test = (asset.test_id, asset.test_version);
    let delivered = test_content::roots(transaction, cache, tenant, test)
        .await?
        .contains(root)
        || replaces_from(transaction, delivery, root).await?;
    Ok(delivered.then(|| {
        let object = AssetObject {
            digest: asset.digest,
            object: asset.object_id,
        };
        // The size of an asset is stored as at least 0.
        let size = u64::try_from(asset.size).unwrap_or_default();
        (object, asset.media_type, size)
    }))
}

/// Whether a rescoring of `delivery` recorded an item version that `root`
/// holds. The root of a version of the test, which only scores, is not
/// asked for, since no candidate is shown anything of it.
async fn replaces_from(
    transaction: &mut Transaction,
    delivery: DeliveryId,
    root: RootId,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (
             SELECT FROM delivery_replacements r
             JOIN deliveries d USING (tenant_id, delivery_id)
             JOIN content_versions v
               ON v.tenant_id = r.tenant_id AND v.content_id = r.content_id AND v.version = r.version
             WHERE r.delivery_id = $1 AND r.content_id <> d.test_id AND v.root_id = $2)",
    )
    .bind(delivery.uuid())
    .bind(root.uuid())
    .fetch_one(&mut **transaction)
    .await
}

/// An asset, with the state of its tenant and the test version of the
/// delivery it is asked of.
#[derive(sqlx::FromRow)]
struct DeliveredAsset {
    tenant_state: TenantState,
    digest: Vec<u8>,
    object_id: Uuid,
    media_type: String,
    size: i64,
    #[sqlx(try_from = "Uuid")]
    test_id: TestId,
    test_version: i32,
}
