//! Assets uploaded at a root and path, on each object store backend, and
//! the asset route: a delivery's assets, loaded without credentials from any
//! origin under a grant that expires.

use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use provatia_test_cat_engine::TestCatEngine;
use reqwest::{Method, StatusCode, Url};
use serde_json::{Value, json};
use time::OffsetDateTime;

use crate::support::adaptive::{
    CAT_ENGINE_VARIABLES, adaptive_package, adaptive_section, engine_credentials, presented,
};
use crate::support::documents::{
    ITEM_TYPE, TEMPLATE_TYPE, TEST_TYPE, half_credit, item_of, item_package, item_ref, package,
    processed_item_of, test,
};
use crate::support::{
    BACKENDS, CANDIDATE, CandidateAttempt, Checked, SCOPES, Tenant, TenantClient,
    hold_after_insertion, image_source, rows_passed_over, server_process, waiting_for,
};

/// The markup of `view`, that of an item.
fn markup(view: &Value) -> &str {
    view["markup"].as_str().expect("the view has markup")
}

/// The URL of the stylesheet that `markup` declares.
fn stylesheet_source(markup: &str) -> &str {
    markup
        .split("<qti-stylesheet href=\"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .expect("the item has a stylesheet")
}

/// What a browser is sent that resolves `reference` against `url`, an asset
/// URL of a view of `attempt`, whose asset holds it.
async fn load_from(attempt: &CandidateAttempt, url: &str, reference: &str) -> Checked {
    const KERNEL: &str = "https://kernel.example";
    let resolved = Url::parse(KERNEL)
        .and_then(|base| base.join(url))
        .and_then(|asset| asset.join(reference))
        .expect("the reference resolves");
    let path = resolved
        .as_str()
        .strip_prefix(KERNEL)
        .expect("the reference names a file of the kernel");
    attempt.tenant.client.api.load(path).await
}

/// The package of a test of one item, which has the XML `declarations` and
/// `body`, with `files`, each a path and its bytes.
fn item_with_files(
    declarations: &str,
    body: &str,
    files: &[(&str, &[u8])],
) -> Vec<(String, Vec<u8>)> {
    let documents = [
        (
            TEST_TYPE,
            "test.xml".to_owned(),
            test("planets", &item_ref("I1", "items/item.xml")),
        ),
        (
            ITEM_TYPE,
            "items/item.xml".to_owned(),
            item_of("item", declarations, body),
        ),
    ];
    let declared = files
        .iter()
        .map(|(path, _)| ("webcontent", (*path).to_owned(), String::new()));
    let mut packaged = package(&documents.into_iter().chain(declared).collect::<Vec<_>>());
    for (path, bytes) in &mut packaged {
        if let Some((_, file)) = files.iter().find(|(name, _)| name == path) {
            *bytes = file.to_vec();
        }
    }
    packaged
}

/// An image of a planet, as an SVG document.
const IMAGE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><circle cx="8" cy="8" r="8" fill="#c1440e"/></svg>"##;

/// The sign language video of a rendering fixture of the conformance suite.
const VIDEO: &[u8] = include_bytes!(
    "../../../../conformance/fixtures/rendering/catalog/sign-language/sign-language.webm"
);

/// kernel/operations#Filesystem storage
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

/// kernel/content-repository#Two assets sent to one path at once
#[tokio::test]
async fn one_of_two_uploads_to_a_path_at_once_is_refused() {
    let tenant = Tenant::new(&["content:read", "content:write"]).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    let mut held = hold_after_insertion(&tenant.database(), "assets").await;
    let holder = server_process(&mut held).await;
    let upload = |bytes: &'static [u8]| {
        client.upload(&root, "images/mars.svg", "image/svg+xml", bytes, None)
    };
    let ended = AtomicBool::new(false);
    let release = async {
        let first = waiting_for(&tenant.database(), holder, &ended).await;
        let first = first.expect("the first upload waits once its asset is inserted");
        waiting_for(&tenant.database(), first, &ended)
            .await
            .expect("the second upload waits for the first");
        held.rollback().await.expect("the first upload goes on");
    };
    let (red, white, ()) = tokio::join!(upload(b"<svg/>"), upload(b"<svg></svg>"), release);
    let (stored, refused) = if red.status == StatusCode::CREATED {
        (&b"<svg/>"[..], white)
    } else {
        assert_eq!(white.status, StatusCode::CREATED, "{}", white.text());
        (&b"<svg></svg>"[..], red)
    };
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::CONFLICT, json!("path_in_use"))
    );
    let kept = client.root_file(&root, "images/mars.svg").await;
    assert_eq!(kept.body(), stored);
}

/// kernel/content-repository#Oversized asset
/// kernel/content-repository#Stylesheet naming more than 1,000 files
#[tokio::test]
async fn a_stylesheet_over_2_mib_or_naming_over_1_000_files_is_refused() {
    let tenant = Tenant::new(&["content:read", "content:write"]).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    let naming = |count: usize| {
        let rules = (0..count).map(|file| format!("p {{ background: url({file}.png) }}"));
        rules.collect::<Vec<_>>().join("\n")
    };
    let mib = 1024 * 1024;
    for (path, stylesheet, refusal) in [
        ("largest.css", " ".repeat(2 * mib), None),
        ("thousand.css", naming(1_000), None),
        (
            "larger.css",
            " ".repeat(2 * mib + 1),
            Some((StatusCode::PAYLOAD_TOO_LARGE, json!("body_too_large"))),
        ),
        (
            "more.css",
            naming(1_001),
            Some((StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_content"))),
        ),
    ] {
        let answer = client
            .upload(&root, path, "text/css", stylesheet.as_bytes(), None)
            .await;
        let stored = client.root_file(&root, path).await;
        match refusal {
            None => {
                assert_eq!(answer.status, StatusCode::CREATED, "{}", answer.text());
                assert_eq!(stored.text(), stylesheet, "{path}");
            }
            Some(refusal) => {
                assert_eq!((answer.status, answer.code()), refusal, "{path}");
                assert_eq!(stored.status, StatusCode::NOT_FOUND, "{path}");
            }
        }
    }
}

#[tokio::test]
async fn an_upload_repeated_or_refused_stores_nothing_beside_the_assets() {
    for backend in BACKENDS {
        let tenant = Tenant::on_backend(backend, &["content:read", "content:write"]).await;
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
}

/// kernel/content-repository#Asset that no package may hold
#[tokio::test]
async fn an_asset_that_no_package_may_hold_is_refused_and_leaves_its_path_free() {
    let tenant = Tenant::new(&["content:read", "content:write"]).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    for (path, media_type, text, named) in [
        (
            "a.css",
            "text/css",
            "@import 'https://other.example/x.css';",
            "https://other.example/x.css",
        ),
        (
            "b.CSS",
            "text/plain",
            "p { filter: url(a.svg#b) }",
            "a.svg#b",
        ),
        ("c.css", "text/css", "@charset \"big5\";", "big5"),
        ("film.mp4", "video/mp4", "#EXTM3U\n", "playlist"),
        ("film.m3u8", "video/mp4", "", "playlist"),
    ] {
        let response = client
            .upload(&root, path, media_type, text.as_bytes(), None)
            .await;
        assert_eq!(
            (response.status, response.code()),
            (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_content")),
            "{path}"
        );
        let error = &response.json()["errors"][0];
        assert_eq!(error["file"], path);
        let detail = error["detail"].as_str().unwrap_or_default();
        assert!(detail.contains(named), "{path}: {detail}");
    }
    let long = vec![b' '; 2 * 1024 * 1024 + 1];
    let long = client.upload(&root, "a.css", "text/css", &long, None).await;
    assert_eq!(
        (long.status, long.code()),
        (StatusCode::PAYLOAD_TOO_LARGE, json!("body_too_large"))
    );
    assert_eq!(tenant.stored_objects().await, Vec::<String>::new());
    let mended = client
        .upload(&root, "a.css", "text/css", b"p { color: red }", None)
        .await;
    assert_eq!(mended.status, StatusCode::CREATED, "{}", mended.text());
}

/// kernel/content-repository#Media type of an uploaded asset
#[tokio::test]
async fn an_uploaded_asset_has_the_media_type_that_its_extension_gives() {
    let tenant = Tenant::new(&["content:read", "content:write"]).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    for (path, declared, given) in [
        ("graph.js", "application/x-javascript", "text/javascript"),
        ("notes.txt", "text/css", "text/plain"),
        (
            "moons.csv",
            "Text/CSV; header=present",
            "text/csv; header=present",
        ),
    ] {
        let response = client.upload(&root, path, declared, b"Mars", None).await;
        assert_eq!(response.status, StatusCode::CREATED, "{}", response.text());
        assert_eq!(response.json()["media_type"], given, "{path}");
        let served = client.root_file(&root, path).await;
        assert_eq!(served.header("content-type"), given, "{path}");
    }
    let unnamed = client.upload(&root, "planets", "text/css", b"", None).await;
    assert_eq!(
        (unnamed.status, unnamed.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_request"))
    );
    assert_eq!(unnamed.json()["errors"][0]["field"], "path");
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
    let attempt = CandidateAttempt::start().await;
    let view = attempt.view().await;
    let url = image_source(markup(&view));
    let image = attempt.tenant.client.api.load(url).await;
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
    // The clock by which the URLs are issued stands at half past, so that no
    // hour ends between the two.
    let past_the_hour = OffsetDateTime::now_utc().unix_timestamp() % 3600;
    let to_half_past = format!("{} s", 1800 - past_the_hour);
    let first =
        CandidateAttempt::start_with(Tenant::with_clock_off(&SCOPES, &to_half_past).await).await;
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
    for backend in BACKENDS {
        let files = item_with_files(
            "",
            r#"<video src="../videos/sign.webm" controls="controls"/>"#,
            &[("videos/sign.webm", VIDEO)],
        );
        let tenant = Tenant::on_backend(backend, &SCOPES).await;
        let attempt = CandidateAttempt::start_of(tenant, &files).await;
        let view = attempt.view().await;
        let url = image_source(markup(&view));
        let size = VIDEO.len();
        let api = &attempt.tenant.client.api;
        let ranged = |range: String| api.send(api.request(Method::GET, url).header("range", range));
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
}

/// kernel/content-repository#Asset read by its path
/// services/operations#Asset that loads from another site
///
/// An asset is served from the kernel's origin; one opened as a page must
/// not act as a page of that origin.
#[tokio::test]
async fn an_asset_is_neither_sniffed_nor_run_as_a_page_of_the_kernel() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let (import, delivery) = client.deliver_planets().await;
    let attempt = CandidateAttempt::start_through(client, &delivery, CANDIDATE).await;
    let view = attempt.view().await;
    let markup = markup(&view);
    for url in [image_source(markup), stylesheet_source(markup)] {
        let asset = client.api.load(url).await;
        assert_eq!(asset.status, StatusCode::OK, "{url}");
        assert_eq!(asset.header("x-content-type-options"), "nosniff", "{url}");
        assert_eq!(asset.header("content-security-policy"), "sandbox", "{url}");
        assert_eq!(asset.header("referrer-policy"), "same-origin", "{url}");
    }
    let root = import["root"].as_str().expect("the import names its root");
    let file = client.root_file(root, "images/mars.png").await;
    assert_eq!(file.status, StatusCode::OK);
    assert_eq!(file.header("x-content-type-options"), "nosniff");
    assert_eq!(file.header("content-security-policy"), "sandbox");
}

#[tokio::test]
async fn an_asset_url_that_holds_a_null_character_names_nothing() {
    let attempt = CandidateAttempt::start().await;
    let view = attempt.view().await;
    let markup = markup(&view);
    for url in [image_source(markup), stylesheet_source(markup)] {
        let refused = attempt.tenant.client.api.load(&format!("{url}%00")).await;
        assert_eq!(
            (refused.status, refused.code()),
            (StatusCode::NOT_FOUND, json!("not_found")),
            "{url}"
        );
    }
}

/// kernel/candidate-session#Stylesheet referring to an image
/// services/api-conventions#File of content with a query
#[tokio::test]
async fn a_stylesheets_relative_image_reference_resolves() {
    let attempt = CandidateAttempt::start().await;
    let view = attempt.view().await;
    let url = stylesheet_source(markup(&view));
    let stylesheet = attempt.tenant.client.api.load(url).await;
    assert_eq!(
        (stylesheet.status, stylesheet.content_type()),
        (StatusCode::OK, "text/css")
    );
    assert!(
        stylesheet
            .text()
            .contains(r#"url("../images/starfield.png")"#)
    );
    for query in ["", "?v=4.7"] {
        let reference = format!("../images/starfield.png{query}");
        let image = load_from(&attempt, url, &reference).await;
        assert_eq!(
            (image.status, image.content_type()),
            (StatusCode::OK, "image/png"),
            "{reference}"
        );
    }
}

/// kernel/candidate-session#File name that a URL would read otherwise
#[tokio::test]
async fn a_file_whose_name_a_url_would_read_otherwise_loads_by_each_url_of_the_view() {
    let named = [
        (
            "images/mars.png",
            "images/mars #1, 100%?.png",
            "images/mars%20%231%2C%20100%25%3F.png",
        ),
        (
            "styles/planets.css",
            "styles/50% [a].css",
            "styles/50%25%20%5Ba%5D.css",
        ),
    ];
    let files: Vec<(String, Vec<u8>)> = provatia_service_testing::content::files()
        .into_iter()
        .map(|(path, bytes)| {
            if let Some((_, name, _)) = named.iter().find(|(before, ..)| *before == path) {
                return ((*name).to_owned(), bytes);
            }
            let Ok(text) = String::from_utf8(bytes.clone()) else {
                return (path, bytes);
            };
            let shown_twice = r#"<p><picture><source srcset="../images/mars.png 1x, ../images/mars.png 2x"/><img src="../images/mars.png" alt="Mars"/></picture><img src="#;
            let text = named.iter().fold(
                text.replace("<p><img src=", shown_twice),
                |text, (before, _, reference)| text.replace(before, reference),
            );
            (path, text.into_bytes())
        })
        .collect();
    let attempt = CandidateAttempt::start_of_package(&files).await;
    let view = attempt.view().await;
    let markup = view["markup"].as_str().expect("the view has markup");
    let urls: Vec<&str> = markup
        .split(['"', ' '])
        .filter(|part| part.starts_with("/v1/assets/"))
        .collect();
    assert_eq!(urls.len(), 5, "{markup}");
    for url in urls {
        let loaded = attempt.tenant.client.api.load(url).await;
        assert_eq!(loaded.status, StatusCode::OK, "{url}");
    }
}

/// kernel/candidate-session#Part of a recording
#[tokio::test]
async fn the_url_of_an_asset_keeps_the_fragment_of_its_reference() {
    let playing = r#"<audio src="../media/briefing.mp3#t=10,20" controls="controls"/>"#;
    let attempt = CandidateAttempt::start_of_package(&item_package("", playing)).await;
    let view = attempt.view().await;
    let url = image_source(markup(&view));
    let recording = url
        .strip_suffix("#t=10,20")
        .unwrap_or_else(|| panic!("{url}"));
    let loaded = attempt.tenant.client.api.load(recording).await;
    assert_eq!(
        (loaded.status, loaded.content_type()),
        (StatusCode::OK, "audio/mpeg")
    );
}

/// kernel/candidate-session#Reference that spells an accent as a character of its own
#[tokio::test]
async fn an_asset_is_found_by_either_encoding_of_its_accents() {
    let (stored, spelled) = (
        "images/\u{111}\u{1ed9}.svg",
        "images/\u{111}o\u{323}\u{302}.svg",
    );
    let files = item_with_files(
        r#"<qti-stylesheet href="../styles/planets.css" type="text/css"/>"#,
        "<p>Mars</p>",
        &[
            (stored, IMAGE.as_bytes()),
            (
                "styles/planets.css",
                format!("p {{ background: url(../{spelled}) }}").as_bytes(),
            ),
        ],
    );
    let tenant = Tenant::new(&SCOPES).await;
    let (import, delivery) = tenant.client.deliver(&files).await;
    let root = import["root"].as_str().expect("the import names its root");
    for path in [stored, spelled] {
        let file = tenant.client.root_file(root, path).await;
        assert_eq!(
            (file.status, file.text()),
            (StatusCode::OK, IMAGE),
            "{path:?}"
        );
    }
    let attempt = CandidateAttempt::start_through(Arc::new(tenant), &delivery, CANDIDATE).await;
    let view = attempt.view().await;
    let stylesheet = stylesheet_source(markup(&view));
    for path in [stored, spelled] {
        let loaded = load_from(&attempt, stylesheet, &format!("../{path}")).await;
        assert_eq!(
            (loaded.status, loaded.text()),
            (StatusCode::OK, IMAGE),
            "{path:?}"
        );
    }
}

/// kernel/candidate-session#URL after the next hour
/// kernel/candidate-session#Expired asset URL
#[tokio::test]
async fn an_expired_asset_url_is_refused_and_the_item_retrieved_again_has_another() {
    let tenant = Tenant::with_clock_off(&SCOPES, "-3 h").await;
    let attempt = CandidateAttempt::start_with(tenant).await;
    let api = &attempt.tenant.client.api;
    let view = attempt.view().await;
    let refused = api.load(image_source(markup(&view))).await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::FORBIDDEN, json!("grant_expired"))
    );
    assert_eq!(
        refused.header("access-control-allow-origin"),
        "*",
        "a script may read the refusal"
    );

    attempt.pass(Duration::from_hours(3)).await;
    let view = attempt.view().await;
    let image = api.load(image_source(markup(&view))).await;
    assert_eq!(image.status, StatusCode::OK);
}

/// kernel/candidate-session#Asset of another delivery
#[tokio::test]
async fn a_grant_opens_no_asset_of_another_delivery_and_none_under_another_signature() {
    let attempt = CandidateAttempt::start().await;
    let client = &attempt.tenant.client;
    let view = attempt.view().await;
    let (granted, asset) = image_source(markup(&view))
        .rsplit_once('/')
        .expect("the asset follows its grant");

    let showing = r#"<p><img src="../images/mars.png" alt="Mars"/></p>"#;
    let (_, other) = client.deliver(&item_package("", showing)).await;
    let other = CandidateAttempt::start_through(client, &other, CANDIDATE).await;
    let other_view = other.view().await;
    let (other_granted, other_asset) = image_source(markup(&other_view))
        .rsplit_once('/')
        .expect("the asset follows its grant");

    let (unsigned, signature) = granted.split_at(granted.rfind('.').expect("a signature") + 1);
    let changed = if signature.starts_with('0') { '1' } else { '0' };
    let forged = format!("{unsigned}{changed}{}", &signature[1..]);
    for (grant, asset, opens) in [
        (granted, asset, true),
        (other_granted, other_asset, true),
        (granted, other_asset, false),
        (other_granted, asset, false),
        (&forged, asset, false),
    ] {
        let answer = client.api.load(&format!("{grant}/{asset}")).await;
        if opens {
            assert_eq!(answer.status, StatusCode::OK);
        } else {
            assert_eq!(
                (answer.status, answer.code()),
                (StatusCode::NOT_FOUND, json!("not_found")),
                "{grant}/{asset}"
            );
        }
    }
}

/// kernel/candidate-session#Asset of a replacement item in another root
#[tokio::test]
async fn the_assets_of_a_replacement_item_in_another_root_load() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let (import, delivery) = client.deliver_planets().await;
    let item = &import["items"][0]["id"];
    let item = item.as_str().expect("the import names its first item");
    let root = client.create_root().await;
    let styles = provatia_service_testing::content::file("styles/planets.css");
    for (path, media_type, bytes) in [
        ("images/mars.png", "image/png", &b"mars"[..]),
        ("images/starfield.png", "image/png", b"starfield"),
        ("styles/planets.css", "text/css", &styles),
    ] {
        let uploaded = client.upload(&root, path, media_type, bytes, None).await;
        assert_eq!(uploaded.status, StatusCode::CREATED, "{}", uploaded.text());
    }
    let document = String::from_utf8(provatia_service_testing::content::file("items/item-1.xml"))
        .expect("the item is UTF-8");
    let version = client
        .create_version(item, &root, "items/item-1.xml", &document, None)
        .await;
    assert_eq!(version.status, StatusCode::CREATED, "{}", version.text());
    let rescoring = client
        .post_json(
            &format!("/v1/deliveries/{delivery}/rescoring"),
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

    let attempt = CandidateAttempt::start_through(Arc::new(tenant), &delivery, CANDIDATE).await;
    let view = attempt.view().await;
    let markup = markup(&view);
    let image = attempt.tenant.client.api.load(image_source(markup)).await;
    assert_eq!((image.status, image.text()), (StatusCode::OK, "mars"));
    let backdrop = load_from(
        &attempt,
        stylesheet_source(markup),
        "../images/starfield.png",
    )
    .await;
    assert_eq!(
        (backdrop.status, backdrop.text()),
        (StatusCode::OK, "starfield")
    );
}

/// The declaration of the response of a portable custom interaction.
const INTEGER_RESPONSE: &str =
    r#"<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="integer"/>"#;

/// A portable custom interaction whose module is `modules/<module>.js`.
fn interaction(module: &str) -> String {
    format!(
        r#"<qti-portable-custom-interaction response-identifier="RESPONSE" custom-interaction-type-identifier="urn:fdc:example.org:pci:{module}" module="{module}"><qti-interaction-modules><qti-interaction-module id="{module}" primary-path="modules/{module}.js"/></qti-interaction-modules><qti-interaction-markup><div/></qti-interaction-markup></qti-portable-custom-interaction>"#
    )
}

/// The files of [`exam`] that hold no text of their own, but their path.
const EXAM_FILES: [&str; 14] = [
    "files/map.pdf",
    "files/periods.pdf",
    "fonts/planets.woff2",
    "images/answer-is-mars.png",
    "images/feedback.png",
    "images/ground-1.png",
    "images/ground-3.png",
    "images/model-answer.png",
    "images/question-2.png",
    "images/question-3.png",
    "modules/graph.js",
    "modules/graph/marker.png",
    "modules/orbit.js",
    "notes.txt",
];

/// The package of a test of three questions. The first shows an image, which
/// its stylesheet names too, and has a companion file, a rubric block for
/// scorers with an image, and feedback with an image, shown once it is
/// submitted. The second shows an image and a portable custom interaction,
/// whose module has a file of its own. The third shows an image and another
/// such interaction, and has a stylesheet and a companion file. No document
/// names `notes.txt`.
fn exam() -> Vec<(String, Vec<u8>)> {
    let response = INTEGER_RESPONSE;
    let presenting = |image: &str, material: &str, stylesheet: &str| {
        (
            format!(
                r#"<qti-companion-materials-info><qti-digital-material><qti-file-href>../files/{material}</qti-file-href></qti-digital-material></qti-companion-materials-info><qti-stylesheet href="../styles/{stylesheet}" type="text/css"/>"#
            ),
            format!(r#"<p><img src="../images/{image}" alt="A planet"/></p>"#),
        )
    };
    let (shown, body) = presenting("answer-is-mars.png", "map.pdf", "one.css");
    let first = processed_item_of(
        "one",
        &format!(
            r#"{response}<qti-outcome-declaration identifier="FEEDBACK" cardinality="single" base-type="identifier"/>{shown}"#
        ),
        &format!(
            r#"{body}<qti-rubric-block use="scoring" view="scorer"><qti-content-body><p><img src="../images/model-answer.png" alt="Mars"/></p></qti-content-body></qti-rubric-block><qti-feedback-block outcome-identifier="FEEDBACK" identifier="given" show-hide="show"><qti-content-body><p><img src="../images/feedback.png" alt="Mars"/></p></qti-content-body></qti-feedback-block>"#
        ),
        r#"<qti-set-outcome-value identifier="FEEDBACK"><qti-base-value base-type="identifier">given</qti-base-value></qti-set-outcome-value>"#,
    );
    let second = item_of(
        "two",
        response,
        &format!(
            r#"<p><img src="../images/question-2.png" alt="A planet"/></p>{}"#,
            interaction("graph")
        ),
    );
    let (shown, body) = presenting("question-3.png", "periods.pdf", "three.css");
    let third = item_of(
        "three",
        &format!("{response}{shown}"),
        &format!("{body}{}", interaction("orbit")),
    );
    let references = [
        r#"<qti-assessment-item-ref identifier="I1" href="items/one.xml"><qti-item-session-control show-feedback="true"/></qti-assessment-item-ref>"#.to_owned(),
        item_ref("I2", "items/two.xml"),
        item_ref("I3", "items/three.xml"),
    ];
    let mut resources = vec![
        (ITEM_TYPE, "items/one.xml".to_owned(), first),
        (ITEM_TYPE, "items/two.xml".to_owned(), second),
        (ITEM_TYPE, "items/three.xml".to_owned(), third),
        (
            TEST_TYPE,
            "test.xml".to_owned(),
            test("exam", &references.concat()),
        ),
    ];
    let stylesheets = [
        (
            "styles/one.css",
            r#"@import "shared.css"; p { background: url("../images/ground-1.png"), url(../images/answer-is-mars.png) }"#,
        ),
        // Browsers follow stylesheets that import each other.
        (
            "styles/shared.css",
            r#"@import "one.css"; @font-face { font-family: Planets; src: url(../fonts/planets.woff2) }"#,
        ),
        (
            "styles/three.css",
            "p { background: url(../images/ground-3.png) }",
        ),
    ];
    let files = EXAM_FILES.map(|path| (path, path));
    resources.extend(
        (stylesheets.into_iter().chain(files))
            .map(|(path, text)| ("webcontent", path.to_owned(), text.to_owned())),
    );
    package(&resources)
}

/// Stores each file of `files`, those of [`exam`], by a request of its own,
/// and returns the identifier of the test.
async fn send_one_by_one(client: &TenantClient, files: &[(String, Vec<u8>)]) -> String {
    let root = client.create_root().await;
    let (mut documents, assets): (Vec<_>, Vec<_>) = files
        .iter()
        .filter(|(path, _)| path != "imsmanifest.xml")
        .partition(|(path, _)| matches!(path.rsplit_once('.'), Some((_, "xml"))));
    for (path, bytes) in assets {
        let media_type = match path.rsplit_once('.') {
            Some((_, "css")) => "Text/CSS",
            Some((_, "js")) => "text/javascript",
            _ => "image/png",
        };
        let uploaded = client.upload(&root, path, media_type, bytes, None).await;
        assert_eq!(uploaded.status, StatusCode::CREATED, "{}", uploaded.text());
    }
    // A test is stored after the items it refers to.
    documents.sort_by_key(|(path, _)| path == "test.xml");
    let documents = documents
        .into_iter()
        .map(|(path, bytes)| (path.as_str(), String::from_utf8_lossy(bytes).into_owned()));
    let created = client.create_each(&root, documents).await;
    created.last().expect("the test is stored last").clone()
}

/// An attempt of [`exam`] imported as a package, and one of it sent file by
/// file.
async fn exam_attempts() -> [CandidateAttempt; 2] {
    let files = exam();
    let sent =
        CandidateAttempt::start_of_test(Tenant::new(&SCOPES).await, async |tenant: &Tenant| {
            send_one_by_one(&tenant.client, &files).await
        });
    [CandidateAttempt::start_of_package(&files).await, sent.await]
}

/// The asset URLs that `view` holds, each as its grant and what follows it,
/// without a fragment.
fn asset_urls(view: &Value) -> BTreeSet<(String, String)> {
    view.to_string()
        .split(['"', '\\', ' ', '<', '>', '#'])
        .filter_map(|part| part.strip_prefix("/v1/assets/")?.split_once('/'))
        .map(|(grant, asset)| (grant.to_owned(), asset.to_owned()))
        .collect()
}

/// The files of [`exam`] that the asset URLs of `view` open: as they are, and
/// with what follows the grant, or its first segment, changed to name another
/// file, as the URLs of the views `elsewhere` do or by its path; and the same
/// of each URL that one of them leads to.
async fn opened(
    attempt: &CandidateAttempt,
    view: &Value,
    elsewhere: &[&Value],
) -> BTreeSet<String> {
    let files = exam();
    let others: BTreeSet<_> = elsewhere.iter().flat_map(|view| asset_urls(view)).collect();
    let (mut opened, mut tried) = (BTreeSet::new(), BTreeSet::new());
    let mut held = Vec::from_iter(asset_urls(view));
    while let Some(url) = held.pop() {
        if !tried.insert(url.clone()) {
            continue;
        }
        let (grant, asset) = url;
        let id = asset.split('/').next().unwrap_or_default();
        let by_path = files.iter().map(|(path, _)| format!("{id}/{path}"));
        let by_url = others.iter().map(|(_, other)| other.clone());
        for named in by_path.chain(by_url).chain([asset.clone()]) {
            let url = format!("/v1/assets/{grant}/{named}");
            let answer = attempt.tenant.client.api.load(&url).await;
            if answer.status == StatusCode::OK {
                let file = files.iter().find(|(_, bytes)| answer.body() == bytes);
                opened.insert(file.expect("a file of the exam is sent").0.clone());
            } else if answer.status == StatusCode::TEMPORARY_REDIRECT {
                held.extend(asset_urls(&json!(answer.header("location"))));
            } else {
                assert_eq!(
                    (answer.status, answer.code()),
                    (StatusCode::NOT_FOUND, json!("not_found")),
                    "{url}"
                );
            }
        }
    }
    opened
}

/// The view of each question of [`exam`], in order, as another candidate than
/// that of `attempt` is given it.
async fn views_of_another(attempt: &CandidateAttempt) -> [Value; 3] {
    let another = attempt.start_for("candidate-ahead").await;
    let first = another.view().await;
    assert_eq!(another.move_from("I1", "next").await.status, StatusCode::OK);
    let second = another.view().await;
    assert_eq!(another.move_from("I2", "next").await.status, StatusCode::OK);
    [first, second, another.view().await]
}

/// `paths` as a set.
fn files(paths: &[&str]) -> BTreeSet<String> {
    paths.iter().map(|path| (*path).to_owned()).collect()
}

/// kernel/candidate-session#Asset URL changed to name another file
#[tokio::test]
async fn the_urls_of_a_question_open_what_it_shows_and_what_its_stylesheets_name() {
    let shown = [
        "files/map.pdf",
        "fonts/planets.woff2",
        "images/answer-is-mars.png",
        "images/ground-1.png",
        "styles/one.css",
        "styles/shared.css",
    ];
    for attempt in exam_attempts().await {
        let [_, second, third] = views_of_another(&attempt).await;
        let view = attempt.view().await;
        assert_eq!(
            opened(&attempt, &view, &[&second, &third]).await,
            files(&shown)
        );

        let submitted = attempt.submit("I1", 0).await;
        assert_eq!(submitted.status, StatusCode::OK, "{}", submitted.text());
        let view = attempt.view().await;
        assert_eq!(
            opened(&attempt, &view, &[&second, &third]).await,
            &files(&shown) | &files(&["images/feedback.png"]),
            "its feedback is shown once it is submitted"
        );
    }
}

/// The second imports the first, whose URL in the view is the one it has there
/// too.
///
/// kernel/candidate-session#Stylesheet that imports another
#[tokio::test]
async fn a_stylesheet_that_another_imports_loads_files_from_its_own_url() {
    let attempt = CandidateAttempt::start_of_package(&exam()).await;
    let view = attempt.view().await;
    let first = stylesheet_source(markup(&view));
    let imported = load_from(&attempt, first, "shared.css").await;
    assert_eq!(imported.status, StatusCode::TEMPORARY_REDIRECT);
    assert!(
        imported.header("cache-control").starts_with("public, "),
        "{}",
        imported.header("cache-control")
    );
    let second = imported.header("location");
    for (reference, media_type) in [
        ("shared.css", "text/css"),
        ("../fonts/planets.woff2", "font/woff2"),
    ] {
        let loaded = load_from(&attempt, second, reference).await;
        assert_eq!(
            (loaded.status, loaded.content_type()),
            (StatusCode::OK, media_type),
            "{reference}"
        );
    }
    let back = load_from(&attempt, second, "one.css").await;
    assert_eq!(back.header("location"), first);
}

/// kernel/candidate-session#Files of a module
#[tokio::test]
async fn the_urls_of_a_question_with_a_module_open_no_file_that_another_document_names() {
    for attempt in exam_attempts().await {
        let [first, second, third] = views_of_another(&attempt).await;
        assert_eq!(
            opened(&attempt, &second, &[&first, &third]).await,
            files(&[
                "fonts/planets.woff2",
                "images/ground-1.png",
                "images/ground-3.png",
                "images/question-2.png",
                "modules/graph.js",
                "modules/graph/marker.png",
                "modules/orbit.js",
                "notes.txt",
                "styles/shared.css",
            ])
        );
    }
}

/// A request for an asset, a refused one too, reads the rows of that asset and
/// of the file it loads, though the root holds 3,000 others and stylesheets
/// that import each other.
#[tokio::test]
async fn a_request_for_an_asset_passes_over_no_other_file_of_its_root() {
    let tenant = Tenant::logging_plans(&SCOPES).await;
    let (_, delivery) = tenant.client.deliver(&exam()).await;
    for statement in [
        "INSERT INTO assets SELECT copy.* FROM assets AS copied
         CROSS JOIN generate_series(1, 3000) AS number CROSS JOIN LATERAL jsonb_populate_record(copied,
             jsonb_build_object('asset_id', gen_random_uuid(), 'path', 'copies/' || number)) AS copy
         WHERE copied.path = 'notes.txt'",
        "ANALYZE assets",
    ] {
        sqlx::query(statement)
            .execute(&tenant.database())
            .await
            .unwrap_or_else(|error| panic!("{statement}: {error}"));
    }
    let attempt = CandidateAttempt::start_through(Arc::new(tenant), &delivery, CANDIDATE).await;
    let [first, second, _] = views_of_another(&attempt).await;
    let image = image_source(markup(&first));
    let stylesheet = stylesheet_source(markup(&first));
    let module = second["portable_custom_interactions"][0]["modules"]["graph"]["primary"]["url"]
        .as_str()
        .expect("the module has a primary URL");
    for (url, reference, status) in [
        (image, "", StatusCode::OK),
        (stylesheet, "../images/ground-1.png", StatusCode::OK),
        (stylesheet, "shared.css", StatusCode::TEMPORARY_REDIRECT),
        (stylesheet, "../notes.txt", StatusCode::NOT_FOUND),
        (module, "graph/marker.png", StatusCode::OK),
    ] {
        let loading = load_from(&attempt, url, reference);
        let (answer, statements) = attempt.tenant.statements_of(loading).await;
        assert_eq!(answer.status, status, "{reference}");
        let passed = rows_passed_over(&statements, 1);
        assert!(passed.is_empty(), "{reference}: {}", passed.join("\n\n"));
    }
}

/// kernel/candidate-session#Name of an image
#[tokio::test]
async fn the_name_an_author_gave_an_image_is_not_in_the_view() {
    let attempt = CandidateAttempt::start_of_package(&exam()).await;
    let view = attempt.view().await.to_string();
    for name in ["answer-is-mars", "map.pdf"] {
        assert!(!view.contains(name), "{view}");
    }
}

/// kernel/candidate-session#Image for scorers
#[tokio::test]
async fn a_scorers_view_opens_the_image_of_a_rubric_block_for_scorers() {
    for attempt in exam_attempts().await {
        assert_eq!(attempt.item().await.status, StatusCode::OK);
        assert_eq!(attempt.end().await.status, StatusCode::OK);
        let path = format!("/v1/attempts/{}/result/items/I1?view=scorer", attempt.id);
        let viewed = attempt.tenant.client.get(&path).await;
        assert_eq!(viewed.status, StatusCode::OK, "{}", viewed.text());
        let opened = opened(&attempt, &viewed.json(), &[]).await;
        assert!(opened.contains("images/model-answer.png"), "{opened:?}");
    }
}

/// kernel/candidate-session#Web page among the companion materials
#[tokio::test]
async fn a_web_page_loads_its_own_files_and_none_that_a_document_names() {
    let files = item_with_files(
        "<qti-companion-materials-info><qti-digital-material><qti-file-href>../atlas/index.html</qti-file-href></qti-digital-material></qti-companion-materials-info>",
        r#"<p><img src="../images/mars.png" alt="Mars"/></p>"#,
        &[
            ("atlas/index.html", br#"<img src="map.png" alt="A map">"#),
            ("atlas/map.png", b"a map"),
            ("images/mars.png", b"mars"),
        ],
    );
    let attempt = CandidateAttempt::start_of_package(&files).await;
    let view = attempt.view().await;
    let page = markup(&view)
        .split(['>', '<'])
        .find(|text| text.starts_with("/v1/assets/"))
        .expect("the item has a companion material");
    let map = load_from(&attempt, page, "map.png").await;
    assert_eq!((map.status, map.text()), (StatusCode::OK, "a map"));
    let shown = load_from(&attempt, page, "../images/mars.png").await;
    assert_eq!(
        (shown.status, shown.code()),
        (StatusCode::NOT_FOUND, json!("not_found"))
    );
}

/// No browser applies the file.
#[tokio::test]
async fn a_text_file_that_an_item_names_as_a_stylesheet_opens_no_other_file() {
    let files = item_with_files(
        r#"<qti-stylesheet href="../styles/planets.txt" type="text/css"/>"#,
        "<p>Which planet is red?</p>",
        &[
            ("styles/planets.txt", b"p { background: url(ground.png) }"),
            ("styles/ground.png", b"ground"),
        ],
    );
    let attempt = CandidateAttempt::start_of_package(&files).await;
    let view = attempt.view().await;
    let stylesheet = stylesheet_source(markup(&view));
    for (reference, status) in [("", StatusCode::OK), ("ground.png", StatusCode::NOT_FOUND)] {
        let answer = load_from(&attempt, stylesheet, reference).await;
        assert_eq!(answer.status, status, "{reference}");
    }
}

/// kernel/candidate-session#Usage data of a question
#[tokio::test]
async fn a_module_loads_no_file_that_its_package_declares_for_no_candidate() {
    let lom = r#"<lom xmlns="http://ltsc.ieee.org/xsd/LOM"/>"#;
    let template = half_credit();
    let withheld = [
        ("controlfile", "settings.txt", "settings"),
        ("extension", "vendor.json", "{}"),
        (TEMPLATE_TYPE, "half-credit.xml", template.as_str()),
        ("qtiusagedata/xml", "usage.xml", "<usageData/>"),
        ("resourceextmetadata/xml", "review.xml", lom),
        ("resourcemetadata/xml", "lom.xml", lom),
    ];
    let mut resources = vec![
        (
            ITEM_TYPE,
            "items/one.xml".to_owned(),
            item_of("one", INTEGER_RESPONSE, &interaction("graph")),
        ),
        (
            TEST_TYPE,
            "test.xml".to_owned(),
            test("moons", &item_ref("I1", "items/one.xml")),
        ),
    ];
    let files = [
        ("webcontent", "modules/graph.js", "define([]);"),
        ("webcontent", "data.json", "[1]"),
    ];
    resources.extend(
        (files.into_iter().chain(withheld))
            .map(|(resource_type, path, text)| (resource_type, path.to_owned(), text.to_owned())),
    );
    let attempt = CandidateAttempt::start_of_package(&package(&resources)).await;
    let view = attempt.view().await;
    let module = view["portable_custom_interactions"][0]["modules"]["graph"]["primary"]["url"]
        .as_str()
        .expect("the module has a primary URL");
    let data = load_from(&attempt, module, "../data.json").await;
    assert_eq!((data.status, data.text()), (StatusCode::OK, "[1]"));
    for (resource_type, path, _) in withheld {
        let refused = load_from(&attempt, module, &format!("../{path}")).await;
        assert_eq!(
            (refused.status, refused.code()),
            (StatusCode::NOT_FOUND, json!("not_found")),
            "{resource_type}"
        );
    }
}

/// kernel/candidate-session#Settings of an adaptive section
#[tokio::test]
async fn a_module_loads_no_file_that_an_adaptive_section_names() {
    let engine = TestCatEngine::start().await;
    let section = adaptive_section("S1", engine.url().as_str(), &["Q1", "Q2"]);
    let module = "modules/graph.js";
    let mut files = adaptive_package(&[section]);
    for (path, bytes) in &mut files {
        if path == "items/Q1.xml" {
            *bytes = item_of("Q1", INTEGER_RESPONSE, &interaction("graph")).into_bytes();
        } else if path == "imsmanifest.xml" {
            let declared = format!(
                r#"<resource identifier="graph" type="webcontent" href="{module}"><file href="{module}"/></resource></resources>"#
            );
            *bytes = String::from_utf8_lossy(bytes)
                .replace("</resources>", &declared)
                .into_bytes();
        }
    }
    files.push((module.to_owned(), b"define([]);".to_vec()));
    let credentials = json!({
        "cat_engine_credentials": [engine_credentials(engine.url().as_str(), &engine)]
    });
    let tenant = Tenant::with_variables(&SCOPES, &CAT_ENGINE_VARIABLES).await;
    let client = &tenant.client;
    let sent = send_one_by_one(client, &files).await;
    for delivery in [
        client.deliver_test_with(&sent, &credentials).await,
        client.deliver_with(&files, &credentials).await.1,
    ] {
        let attempt = CandidateAttempt::start_through(client, &delivery, CANDIDATE).await;
        presented(&attempt, None).await;
        let view = attempt.view().await;
        let module = view["portable_custom_interactions"][0]["modules"]["graph"]["primary"]["url"]
            .as_str()
            .expect("the module has a primary URL");
        assert_eq!(client.api.load(module).await.status, StatusCode::OK);
        let settings = module.replace("modules/graph.js", "cat/S1.json");
        assert_ne!(settings, module);
        let refused = client.api.load(&settings).await;
        assert_eq!(
            (refused.status, refused.code()),
            (StatusCode::NOT_FOUND, json!("not_found"))
        );
    }
}
