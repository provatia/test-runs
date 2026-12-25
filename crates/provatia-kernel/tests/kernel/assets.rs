//! Assets uploaded at a root and path, on each object store backend, and
//! the asset route: a delivery's assets, loaded without credentials from any
//! origin under a grant that expires.

use std::time::Duration;

use provatia_kernel::asset_urls::grant::Grant;
use provatia_kernel::id::{DeliveryId, TenantId};
use reqwest::{Method, StatusCode, Url};
use serde_json::json;
use time::OffsetDateTime;

use crate::support::{BACKENDS, CandidateAttempt, Tenant, image_source, poll};

/// The window of the asset URL grants of a [`Delivery`]'s kernel, which the
/// tests sign their own grants with.
const GRANT_WINDOW: Duration = Duration::from_secs(3600);

/// A delivery of the planets test, with the root of its package and the
/// tenant's asset key.
struct Delivery {
    tenant: Tenant,
    id: DeliveryId,
    root: String,
    key: Vec<u8>,
}

impl Delivery {
    /// A new delivery of the planets test, by a tenant of its own.
    async fn new() -> Self {
        let tenant = Tenant::with_asset_url_window(
            &["content:read", "content:write", "deliveries:write"],
            GRANT_WINDOW,
        )
        .await;
        let (import, delivery) = tenant.client.deliver_planets().await;
        let key = sqlx::query_scalar("SELECT asset_key FROM tenants")
            .fetch_one(&tenant.database())
            .await
            .expect("the tenant has an asset key");
        Self {
            id: delivery.parse().expect("the delivery has an identifier"),
            root: import["root"]
                .as_str()
                .expect("the import names its root")
                .to_owned(),
            tenant,
            key,
        }
    }

    /// The identifier of the delivery's tenant.
    fn tenant_id(&self) -> TenantId {
        self.tenant
            .client
            .tenant()
            .parse()
            .expect("the tenant is an identifier")
    }

    /// The URL of the asset at `path` of `root` under a grant for the
    /// window holding `at`.
    fn url(&self, root: &str, path: &str, at: OffsetDateTime) -> String {
        let grant = Grant::current(self.tenant_id(), self.id, GRANT_WINDOW, at).sign(&self.key);
        format!("/v1/assets/{grant}/{root}/{path}")
    }
}

/// An image of a planet, as an SVG document.
const IMAGE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><circle cx="8" cy="8" r="8" fill="#c1440e"/></svg>"##;

/// The sign language video of a rendering fixture of the conformance suite.
const VIDEO: &[u8] = include_bytes!(
    "../../../../conformance/fixtures/rendering/catalog/sign-language/sign-language.webm"
);

/// kernel/operations#Filesystem storage
///
/// The suite runs on each backend too, as `PROVATIA_TEST_OBJECT_STORE`
/// chooses, packages and candidate files included.
#[tokio::test]
async fn an_uploaded_asset_is_served_at_its_path_in_its_media_type_on_each_backend() {
    for backend in BACKENDS {
        let tenant = Tenant::on_backend(backend, &["content:read", "content:write"]).await;
        let client = &tenant.client;
        let root = client.create_root().await;
        let response = client
            .upload(
                &root,
                "images/mars.svg",
                "Image/SVG+XML",
                IMAGE.as_bytes(),
                Some("mars"),
            )
            .await;
        assert_eq!(response.status, StatusCode::CREATED, "{backend:?}");
        let asset = response.json();
        assert_eq!(
            (
                &asset["root"],
                &asset["path"],
                &asset["media_type"],
                &asset["size"]
            ),
            (
                &json!(root),
                &json!("images/mars.svg"),
                &json!("image/svg+xml"),
                &json!(IMAGE.len())
            ),
            "{backend:?}"
        );
        let repeat = client
            .upload(
                &root,
                "images/mars.svg",
                "image/svg+xml",
                IMAGE.as_bytes(),
                Some("mars"),
            )
            .await;
        assert_eq!(
            repeat.json(),
            asset,
            "{backend:?}: a repeat with the key creates nothing"
        );
        let stylesheet = b"svg { width: 4rem; }";
        let response = client
            .upload(
                &root,
                "styles/planets.css",
                "text/css; charset=utf-8",
                stylesheet,
                None,
            )
            .await;
        assert_eq!(response.status, StatusCode::CREATED, "{backend:?}");

        let served = client.root_file(&root, "images/mars.svg").await;
        assert_eq!(
            (served.content_type(), served.body()),
            ("image/svg+xml", IMAGE.as_bytes()),
            "{backend:?}"
        );
        let served = client.root_file(&root, "styles/planets.css").await;
        assert_eq!(
            (served.header("content-type"), served.body()),
            ("text/css; charset=utf-8", &stylesheet[..]),
            "{backend:?}"
        );
    }
}

/// kernel/content-repository#Asset at a path in use
#[tokio::test]
async fn an_asset_at_a_path_in_use_or_without_a_media_type_is_refused() {
    let tenant = Tenant::new(&["content:read", "content:write"]).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    let created = client
        .upload(
            &root,
            "images/mars.svg",
            "image/svg+xml",
            IMAGE.as_bytes(),
            None,
        )
        .await;
    assert_eq!(created.status, StatusCode::CREATED);
    let other = client
        .upload(&root, "images/mars.svg", "image/svg+xml", b"<svg/>", None)
        .await;
    assert_eq!(
        (other.status, other.code()),
        (StatusCode::CONFLICT, json!("path_in_use"))
    );
    // The kernel answers before the body arrives, which it never does.
    let unsent = client
        .post_partly(
            &format!("/v1/assets?root={root}&path=images/mars.svg"),
            "image/svg+xml",
            50_000_000,
            1,
            None,
        )
        .await;
    assert_eq!(
        (unsent.status, unsent.code()),
        (StatusCode::CONFLICT, json!("path_in_use"))
    );
    // A key an upload to another path used repeats no upload to this one.
    let elsewhere = client
        .upload(
            &root,
            "images/phobos.svg",
            "image/svg+xml",
            b"<svg/>",
            Some("phobos"),
        )
        .await;
    assert_eq!(elsewhere.status, StatusCode::CREATED);
    let reused = client
        .post_partly(
            &format!("/v1/assets?root={root}&path=images/mars.svg"),
            "image/svg+xml",
            50_000_000,
            1,
            Some("phobos"),
        )
        .await;
    assert_eq!(
        (reused.status, reused.code()),
        (StatusCode::CONFLICT, json!("path_in_use"))
    );
    for media_type in ["image", "image/svg+xml; charset"] {
        let response = client
            .upload(
                &root,
                "images/venus.svg",
                media_type,
                IMAGE.as_bytes(),
                None,
            )
            .await;
        assert_eq!(
            (response.status, response.code()),
            (
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                json!("unsupported_media_type")
            ),
            "{media_type}"
        );
    }
    let missing = client.root_file(&root, "images/venus.svg").await;
    assert_eq!(missing.status, StatusCode::NOT_FOUND);
    let kept = client.root_file(&root, "images/mars.svg").await;
    assert_eq!(kept.body(), IMAGE.as_bytes());
}

#[tokio::test]
async fn an_upload_repeated_or_refused_stores_nothing_beside_the_assets() {
    let tenant = Tenant::new(&["content:read", "content:write"]).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    let mars = |key| {
        client.upload(
            &root,
            "images/mars.svg",
            "image/svg+xml",
            IMAGE.as_bytes(),
            key,
        )
    };
    let created = mars(Some("upload-mars")).await;
    assert_eq!(created.status, StatusCode::CREATED);
    let stored = tenant.stored_objects().await;
    let [asset] = stored.as_slice() else {
        panic!("one object is stored: {stored:?}")
    };
    assert!(asset.contains("/objects/"), "{asset}");
    let repeated = mars(Some("upload-mars")).await;
    assert_eq!(
        (repeated.status, repeated.json()["id"].clone()),
        (StatusCode::CREATED, created.json()["id"].clone())
    );
    let refused = client
        .upload(&root, "images/mars.svg", "image/svg+xml", b"<svg/>", None)
        .await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::CONFLICT, json!("path_in_use"))
    );
    assert_eq!(
        tenant.stored_objects().await,
        stored,
        "no staged upload stays"
    );
}

/// An asset whose bytes another asset of the tenant holds names that
/// asset's object, and stores none of its own.
#[tokio::test]
async fn bytes_an_asset_holds_are_stored_once() {
    let tenant = Tenant::new(&["content:read", "content:write"]).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    for path in ["images/mars.svg", "images/red-planet.svg"] {
        let created = client
            .upload(&root, path, "image/svg+xml", IMAGE.as_bytes(), None)
            .await;
        assert_eq!(created.status, StatusCode::CREATED, "{}", created.text());
    }
    let stored = tenant.stored_objects().await;
    assert_eq!(stored.len(), 1, "{stored:?}");
    let copy = client
        .get(&format!("/v1/roots/{root}/file?path=images/red-planet.svg"))
        .await;
    assert_eq!(copy.body(), IMAGE.as_bytes());
}

#[tokio::test]
async fn an_asset_without_content_write_or_in_another_tenants_root_is_refused() {
    let tenant = Tenant::new(&["content:read", "content:write"]).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    let reader = tenant.client_with(&["content:read"]).await;
    let response = reader
        .upload(
            &root,
            "images/mars.svg",
            "image/svg+xml",
            IMAGE.as_bytes(),
            None,
        )
        .await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::FORBIDDEN, json!("missing_scope"))
    );
    let other = tenant
        .other_tenant(&["content:read", "content:write"])
        .await;
    let response = other
        .upload(
            &root,
            "images/mars.svg",
            "image/svg+xml",
            IMAGE.as_bytes(),
            None,
        )
        .await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_request"))
    );
    assert_eq!(response.json()["errors"][0]["field"], json!("root"));
    let created = client
        .upload(
            &root,
            "images/mars.svg",
            "image/svg+xml",
            IMAGE.as_bytes(),
            None,
        )
        .await;
    assert_eq!(created.status, StatusCode::CREATED);
    let unseen = other.root_file(&root, "images/mars.svg").await;
    assert_eq!(
        (unseen.status, unseen.code()),
        (StatusCode::NOT_FOUND, json!("not_found"))
    );
}

/// kernel/content-repository#Oversized asset
#[tokio::test]
async fn an_asset_of_100_mb_is_stored_and_one_of_101_mb_refused_on_each_backend() {
    for backend in BACKENDS {
        let tenant = Tenant::on_backend(backend, &["content:read", "content:write"]).await;
        let client = &tenant.client;
        let root = client.create_root().await;
        let upload = async |path: &str, bytes: usize| {
            client
                .upload(&root, path, "video/mp4", &vec![0; bytes], None)
                .await
        };
        let stored = upload("video/landing.mp4", 100_000_000).await;
        assert_eq!(stored.status, StatusCode::CREATED, "{backend:?}");
        let response = upload("video/orbit.mp4", 101_000_000).await;
        assert_eq!(
            (response.status, response.code()),
            (StatusCode::PAYLOAD_TOO_LARGE, json!("body_too_large")),
            "{backend:?}"
        );
        let stored = client.root_file(&root, "video/orbit.mp4").await;
        assert_eq!(stored.status, StatusCode::NOT_FOUND, "{backend:?}");
    }
}

/// kernel/candidate-session#Image in an item
/// kernel/candidate-session#Asset read by script from another origin
#[tokio::test]
async fn an_asset_loads_without_credentials_for_any_origin() {
    let delivery = Delivery::new().await;
    let image = delivery
        .tenant
        .client
        .api
        .load(&delivery.url(&delivery.root, "images/mars.png", OffsetDateTime::now_utc()))
        .await;
    assert_eq!(image.status, StatusCode::OK);
    assert_eq!(image.content_type(), "image/png");
    assert_eq!(image.header("access-control-allow-origin"), "*");
    assert_eq!(
        image.body(),
        provatia_service_testing::content::file("images/mars.png")
    );
}

/// kernel/candidate-session#Repeated image request through a content delivery network
///
/// The network answers the second request itself when its URL is that of the
/// first, whose response it may store and which no header selects (RFC 9111,
/// sections 3 and 4).
#[tokio::test]
async fn a_shared_cache_may_give_an_image_to_every_candidate_of_the_delivery() {
    let first = CandidateAttempt::start_with_asset_url_window(Duration::from_hours(24)).await;
    let second = first.start_for("candidate-of-the-same-delivery").await;
    let (first_view, second_view) = (first.view().await, second.view().await);
    let [url, again] = [&first_view, &second_view]
        .map(|view| image_source(view["markup"].as_str().expect("the markup is text")));
    assert_eq!(url, again);
    let image = first.tenant.client.api.load(url).await;
    assert_eq!(image.status, StatusCode::OK);
    let fresh_for = image
        .header("cache-control")
        .strip_prefix("public, max-age=")
        .and_then(|rest| rest.strip_suffix(", immutable"))
        .and_then(|seconds| seconds.parse::<u64>().ok());
    assert!(fresh_for > Some(0), "{fresh_for:?}");
    assert_eq!((image.header("vary"), image.header("set-cookie")), ("", ""));
}

/// kernel/candidate-session#Seeking in a video
/// kernel/candidate-session#Range beyond the asset
#[tokio::test]
async fn a_byte_range_of_an_asset_is_served_alone() {
    let delivery = Delivery::new().await;
    let uploaded = delivery
        .tenant
        .client
        .upload(
            &delivery.root,
            "videos/sign.webm",
            "video/webm",
            VIDEO,
            None,
        )
        .await;
    assert_eq!(uploaded.status, StatusCode::CREATED, "{}", uploaded.text());
    let url = delivery.url(
        &delivery.root,
        "videos/sign.webm",
        OffsetDateTime::now_utc(),
    );
    let size = VIDEO.len();
    let api = &delivery.tenant.client.api;
    let ranged = |range: String| api.send(api.request(Method::GET, &url).header("range", range));
    let part = ranged("bytes=100-199".to_owned()).await;
    assert_eq!(part.status, StatusCode::PARTIAL_CONTENT);
    assert_eq!(
        part.header("content-range"),
        format!("bytes 100-199/{size}")
    );
    assert_eq!(part.header("accept-ranges"), "bytes");
    assert_eq!(part.content_type(), "video/webm");
    assert_eq!(part.body(), &VIDEO[100..200]);
    let beyond = ranged(format!("bytes={size}-")).await;
    assert_eq!(beyond.status, StatusCode::RANGE_NOT_SATISFIABLE);
    assert_eq!(beyond.header("content-range"), format!("bytes */{size}"));
    let several = ranged("bytes=0-0,-1".to_owned()).await;
    assert_eq!(several.status, StatusCode::OK);
    assert_eq!(several.body(), VIDEO);
}

/// kernel/content-repository#Asset read by its path
/// kernel/api-conventions#Asset that loads from another site
///
/// An asset is served from the kernel's origin; one opened as a page must
/// not act as a page of that origin.
#[tokio::test]
async fn an_asset_is_neither_sniffed_nor_run_as_a_page_of_the_kernel() {
    let delivery = Delivery::new().await;
    let now = OffsetDateTime::now_utc();
    for path in ["images/mars.png", "styles/planets.css"] {
        let asset = delivery
            .tenant
            .client
            .api
            .load(&delivery.url(&delivery.root, path, now))
            .await;
        assert_eq!(asset.status, StatusCode::OK, "{path}");
        assert_eq!(asset.header("x-content-type-options"), "nosniff", "{path}");
        assert_eq!(asset.header("content-security-policy"), "sandbox", "{path}");
        assert_eq!(asset.header("referrer-policy"), "same-origin", "{path}");
    }
    let file = delivery
        .tenant
        .client
        .root_file(&delivery.root, "images/mars.png")
        .await;
    assert_eq!(file.status, StatusCode::OK);
    assert_eq!(file.header("x-content-type-options"), "nosniff");
    assert_eq!(file.header("content-security-policy"), "sandbox");
}

#[tokio::test]
async fn an_asset_url_that_holds_a_null_character_names_nothing() {
    let attempt = CandidateAttempt::start().await;
    let markup = attempt.view().await["markup"].clone();
    let image = image_source(markup.as_str().expect("the markup is text"));
    let refused = attempt.tenant.client.api.load(&format!("{image}%00")).await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::NOT_FOUND, json!("not_found"))
    );
}

/// kernel/candidate-session#Stylesheet referring to an image
#[tokio::test]
async fn a_stylesheets_relative_image_reference_resolves() {
    let delivery = Delivery::new().await;
    let base = Url::parse("https://kernel.example").expect("the base is a URL");
    let stylesheet_url = base
        .join(&delivery.url(
            &delivery.root,
            "styles/planets.css",
            OffsetDateTime::now_utc(),
        ))
        .expect("the stylesheet's URL is relative to the base");
    let stylesheet = delivery.tenant.client.api.load(stylesheet_url.path()).await;
    assert_eq!(
        (stylesheet.status, stylesheet.content_type()),
        (StatusCode::OK, "text/css")
    );
    assert!(
        stylesheet
            .text()
            .contains(r#"url("../images/starfield.png")"#)
    );
    let image_url = stylesheet_url
        .join("../images/starfield.png")
        .expect("the image's URL is relative to the stylesheet's");
    let image = delivery.tenant.client.api.load(image_url.path()).await;
    assert_eq!(
        (image.status, image.content_type()),
        (StatusCode::OK, "image/png")
    );
}

/// kernel/candidate-session#Reference that spells an accent as a character of its own
#[tokio::test]
async fn an_asset_is_found_by_either_encoding_of_its_accents() {
    let delivery = Delivery::new().await;
    let client = &delivery.tenant.client;
    let (stored, spelled) = (
        "images/\u{111}\u{1ed9}.svg",
        "images/\u{111}o\u{323}\u{302}.svg",
    );
    let uploaded = client
        .upload(
            &delivery.root,
            stored,
            "image/svg+xml",
            IMAGE.as_bytes(),
            None,
        )
        .await;
    assert_eq!(uploaded.status, StatusCode::CREATED, "{}", uploaded.text());
    for path in [stored, spelled] {
        let url = delivery.url(&delivery.root, path, OffsetDateTime::now_utc());
        let url = Url::parse("https://kernel.example")
            .and_then(|base| base.join(&url))
            .expect("the asset's URL is relative to the base");
        let loaded = client.api.load(url.path()).await;
        assert_eq!(
            (loaded.status, loaded.text()),
            (StatusCode::OK, IMAGE),
            "{path:?}"
        );
        let file = client.root_file(&delivery.root, path).await;
        assert_eq!(
            (file.status, file.text()),
            (StatusCode::OK, IMAGE),
            "{path:?}"
        );
    }
}

/// kernel/candidate-session#Expired asset URL
#[tokio::test]
async fn an_item_retrieved_after_its_asset_urls_expired_has_new_ones() {
    let attempt = CandidateAttempt::start_with_asset_url_window(Duration::from_secs(1)).await;
    let first = attempt.item().await.json();
    let first_image = image_source(first["markup"].as_str().expect("markup"));
    let expired = poll(
        async || attempt.tenant.client.api.load(first_image).await,
        |response| response.status == StatusCode::FORBIDDEN,
    )
    .await;
    assert_eq!(expired.code(), "grant_expired");

    let again = attempt.item().await.json();
    let image = attempt
        .tenant
        .client
        .api
        .load(image_source(again["markup"].as_str().expect("markup")))
        .await;
    assert_eq!(image.status, StatusCode::OK);
}

/// kernel/candidate-session#URL used in the next window
/// kernel/candidate-session#URL after the next window
#[tokio::test]
async fn a_grant_serves_its_window_and_the_next_and_is_refused_after() {
    let delivery = Delivery::new().await;
    let three_hours_ago = OffsetDateTime::now_utc() - time::Duration::hours(3);
    let refused = delivery
        .tenant
        .client
        .api
        .load(&delivery.url(&delivery.root, "images/mars.png", three_hours_ago))
        .await;
    assert_eq!(refused.status, StatusCode::FORBIDDEN);
    assert_eq!(refused.code(), "grant_expired");
    assert_eq!(
        refused.header("access-control-allow-origin"),
        "*",
        "a script may read the refusal"
    );

    // Issued 10 minutes before the end of the window before the current one.
    let now = OffsetDateTime::now_utc();
    let window = i64::try_from(GRANT_WINDOW.as_secs()).expect("the window fits in 64 bits");
    let window_start = now.unix_timestamp() - now.unix_timestamp() % window;
    let issued =
        OffsetDateTime::from_unix_timestamp(window_start - 10 * 60).expect("a representable time");
    let previous_window = delivery
        .tenant
        .client
        .api
        .load(&delivery.url(&delivery.root, "images/mars.png", issued))
        .await;
    assert_eq!(
        previous_window.status,
        StatusCode::OK,
        "a grant is valid for its window and the next"
    );
}

/// kernel/candidate-session#Asset of another delivery
#[tokio::test]
async fn a_grant_reaches_only_its_deliverys_assets_under_its_own_signature() {
    let delivery = Delivery::new().await;
    let now = OffsetDateTime::now_utc();
    let url = delivery.url(&delivery.root, "images/mars.png", now);
    let (prefix, signature) =
        url.split_at(url.rfind('.').expect("a grant ends with its signature") + 1);
    let forged = format!(
        "{prefix}{}{}",
        if signature.starts_with('0') { '1' } else { '0' },
        &signature[1..]
    );
    let refused = delivery.tenant.client.api.load(&forged).await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::NOT_FOUND, json!("not_found"))
    );

    // The root of another package, which only a second delivery uses.
    let other: Vec<(String, Vec<u8>)> = provatia_service_testing::content::files()
        .into_iter()
        .map(|(name, bytes)| {
            let renamed = match String::from_utf8(bytes) {
                // Each document names itself at the start of a line.
                Ok(text) => text
                    .replace("\n    identifier=\"", "\n    identifier=\"other-")
                    .into_bytes(),
                Err(binary) => binary.into_bytes(),
            };
            (name, renamed)
        })
        .collect();
    let import = delivery.tenant.client.import(&other).await;
    assert_eq!(import.status, StatusCode::CREATED);
    let import = import.json();
    let other_root = import["root"]
        .as_str()
        .expect("the import names its root")
        .to_owned();
    let body = json!({ "test": import["tests"][0]["id"], "test_version": 1 });
    let other_delivery = delivery
        .tenant
        .client
        .post_json("/v1/deliveries", &body, None)
        .await;
    assert_eq!(other_delivery.status, StatusCode::CREATED);
    let outside = delivery
        .tenant
        .client
        .api
        .load(&delivery.url(&other_root, "images/mars.png", now))
        .await;
    assert_eq!(
        (outside.status, outside.code()),
        (StatusCode::NOT_FOUND, json!("not_found"))
    );
    let missing = delivery
        .tenant
        .client
        .api
        .load(&delivery.url(&delivery.root, "images/pluto.png", now))
        .await;
    assert_eq!(
        (missing.status, missing.code()),
        (StatusCode::NOT_FOUND, json!("not_found"))
    );
}

/// kernel/candidate-session#Asset of a replacement item in another root
#[tokio::test]
async fn a_grant_reaches_the_assets_of_a_replacement_item_in_another_root() {
    let delivery = Delivery::new().await;
    let client = &delivery.tenant.client;
    let item = client
        .get("/v1/content?kind=item&qti_identifier=red-planet")
        .await
        .json()["data"][0]["id"]
        .as_str()
        .expect("the tenant holds the first item of the planets test")
        .to_owned();
    let other_root = client.create_root().await;
    let image = provatia_service_testing::content::file("images/mars.png");
    let uploaded = client
        .upload(&other_root, "images/mars.png", "image/png", &image, None)
        .await;
    assert_eq!(uploaded.status, StatusCode::CREATED, "{}", uploaded.text());
    let document = String::from_utf8(provatia_service_testing::content::file("items/item-1.xml"))
        .expect("the item is UTF-8");
    let version = client
        .post_document(
            &format!("/v1/items/{item}/versions"),
            &other_root,
            "items/item-1.xml",
            &document,
            None,
        )
        .await;
    assert_eq!(version.status, StatusCode::CREATED, "{}", version.text());
    let now = OffsetDateTime::now_utc();
    let before = client
        .api
        .load(&delivery.url(&other_root, "images/mars.png", now))
        .await;
    assert_eq!(before.status, StatusCode::NOT_FOUND);

    let rescoring = client
        .post_json(
            &format!("/v1/deliveries/{}/rescoring", delivery.id),
            &json!({ "item": item, "version": version.json()["version"] }),
            None,
        )
        .await;
    assert_eq!(
        rescoring.status,
        StatusCode::ACCEPTED,
        "{}",
        rescoring.text()
    );
    let served = client
        .api
        .load(&delivery.url(&other_root, "images/mars.png", now))
        .await;
    assert_eq!(served.status, StatusCode::OK);
    assert_eq!(served.body(), image);
}
