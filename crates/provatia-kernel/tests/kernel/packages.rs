//! Importing a content package.

use std::fmt::Write;
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::Router;
use provatia_qti::{AssessmentItem, AssessmentTest};
use provatia_qti_package::resolve_href;
use provatia_service_testing::{LocalServer, wait_for_locks};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use tokio::sync::Notify;

use crate::support::adaptive::{adaptive_package, adaptive_section};
use crate::support::documents::{
    IMAGE, ITEM_TYPE, STIMULUS_TYPE, TEST_TYPE, item, item_of, item_ref, keyed_item, package,
    processed_item_package, section, section_ref, stimulus, test,
};
use crate::support::{
    BACKENDS, Backend, Checked, Installation, Tenant, TenantClient, lock_table, poll,
};

/// The text of the planets package's file at `path`.
fn planets_document(path: &str) -> String {
    String::from_utf8(provatia_service_testing::content::file(path)).expect("the document is UTF-8")
}

/// A tenant that may read and write content.
async fn content_tenant() -> Tenant {
    Tenant::new(&["content:read", "content:write"]).await
}

/// The item `items/item-1.xml` of the planets package's `import`.
fn red_planet(import: &Value) -> &Value {
    import["items"]
        .as_array()
        .expect("the import lists its items")
        .iter()
        .find(|item| item["path"] == "items/item-1.xml")
        .expect("the import holds items/item-1.xml")
}

/// The file of the image `../images/mars.png` the red planet item of `import`
/// refers to, read by `client` from the item's root.
async fn red_planet_image(client: &TenantClient, import: &Value) -> Checked {
    let root = red_planet(import)["root"]
        .as_str()
        .expect("an item has a root");
    let reference = resolve_href("items/item-1.xml", "../images/mars.png")
        .expect("the reference stays in the package");
    client.root_file(root, reference.as_str()).await
}

/// Checks that the planets package's item refers to the image of its package,
/// in the root its import creates, imported by `client`.
async fn assets_of_the_planets_package_resolve_in_its_root(client: &TenantClient) {
    let files = provatia_service_testing::content::files();
    let import = client.import(&files).await.json();
    let root = import["root"].as_str().expect("the import names its root");
    assert_eq!(red_planet(&import)["root"], root);
    let assets = import["assets"]
        .as_array()
        .expect("the import lists its assets");
    let asset_paths: Vec<&Value> = assets.iter().map(|asset| &asset["path"]).collect();
    assert_eq!(
        asset_paths,
        [
            "images/mars.png",
            "images/starfield.png",
            "styles/planets.css"
        ]
    );
    for asset in assets {
        assert_eq!(asset["root"], root, "{asset}");
    }

    let image = red_planet_image(client, &import).await;
    assert_eq!(image.status, StatusCode::OK);
    assert_eq!(image.content_type(), "image/png");
    assert_eq!(
        image.body(),
        provatia_service_testing::content::file("images/mars.png")
    );
    let stylesheet = client.root_file(root, "styles/planets.css").await;
    assert_eq!(
        (stylesheet.header("content-type"), stylesheet.body()),
        (
            "text/css; charset=utf-8",
            &*provatia_service_testing::content::file("styles/planets.css")
        )
    );
    let document = client.root_file(root, "items/item-1.xml").await;
    assert_eq!(document.content_type(), "application/xml");
    assert_eq!(
        AssessmentItem::read(document.text()).expect("the stored item reads"),
        AssessmentItem::read(&planets_document("items/item-1.xml")).expect("the item reads")
    );
    let missing = client.root_file(root, "images/missing.png").await;
    assert_eq!(
        (missing.status, missing.code()),
        (StatusCode::NOT_FOUND, json!("not_found"))
    );
}

/// An import stores each item and test of the package in one root, and the
/// test's version pins the version of each item it refers to.
#[tokio::test]
async fn importing_the_planets_package_creates_a_test_version_that_pins_its_item_versions() {
    let tenant = content_tenant().await;
    let client = &tenant.client;
    let response = client
        .import(&provatia_service_testing::content::files())
        .await;
    assert_eq!(response.status, StatusCode::CREATED);
    let import = response.json();
    let root = import["root"].as_str().expect("the import names its root");

    let items = import["items"]
        .as_array()
        .expect("the import lists its items");
    let paths: Vec<&str> = items
        .iter()
        .map(|item| item["path"].as_str().expect("an item has a path"))
        .collect();
    assert_eq!(
        paths,
        ["items/item-1.xml", "items/item-2.xml", "items/item-3.xml"]
    );
    let tests = import["tests"]
        .as_array()
        .expect("the import lists its tests");
    assert_eq!(tests.len(), 1);
    let test = &tests[0];
    assert_eq!(
        (&test["qti_identifier"], &test["version"], &test["path"]),
        (&json!("planets"), &json!(1), &json!("test.xml"))
    );

    let expected: Vec<Value> = ["I1", "I2", "I3"]
        .iter()
        .zip(items)
        .map(
            |(reference, item)| json!({ "reference": reference, "item": item["id"], "version": 1 }),
        )
        .collect();
    assert_eq!(
        test["items"],
        Value::Array(expected),
        "the test version pins version 1 of each item"
    );
    for item in items.iter().chain(tests) {
        assert_eq!(item["root"], root, "everything is in the import's root");
    }

    let test_id = test["id"].as_str().expect("the test has an identifier");
    let retrieved = client.get(&format!("/v1/content/{test_id}")).await;
    assert_eq!(retrieved.status, StatusCode::OK);
    assert_eq!(&retrieved.json(), test);
    let document = client
        .get(&format!("/v1/content/{test_id}/versions/1"))
        .await;
    assert_eq!(
        AssessmentTest::read(document.text()).expect("the stored test reads"),
        AssessmentTest::read(&planets_document("test.xml")).expect("the planets test reads"),
        "the test is stored as the package reads it"
    );
}

/// kernel/content-repository#Assets of an imported package
#[tokio::test]
async fn an_items_reference_resolves_to_the_asset_of_its_package_in_one_root() {
    for backend in BACKENDS {
        let tenant = Tenant::on_backend(backend, &["content:read", "content:write"]).await;
        assets_of_the_planets_package_resolve_in_its_root(&tenant.client).await;
    }
}

/// kernel/content-repository#Two packages with the same path
#[tokio::test]
async fn an_item_resolves_a_path_to_the_asset_of_its_own_package() {
    for backend in BACKENDS {
        let tenant = Tenant::on_backend(backend, &["content:read", "content:write"]).await;
        let client = &tenant.client;
        let first = client
            .import(&provatia_service_testing::content::files())
            .await
            .json();
        let image: Vec<u8> = provatia_service_testing::content::file("images/starfield.png");
        let second_files: Vec<(String, Vec<u8>)> = provatia_service_testing::content::files()
            .into_iter()
            .map(|(name, bytes)| {
                let bytes = if name == "images/mars.png" {
                    image.clone()
                } else {
                    // Each document names itself at the start of a line, and
                    // only the images are not text.
                    String::from_utf8(bytes).map_or_else(
                        std::string::FromUtf8Error::into_bytes,
                        |text| {
                            text.replace("\n    identifier=\"", "\n    identifier=\"second-")
                                .into_bytes()
                        },
                    )
                };
                (name, bytes)
            })
            .collect();
        let second = client.import(&second_files).await;
        assert_eq!(
            second.status,
            StatusCode::CREATED,
            "{backend:?}: {}",
            second.text()
        );
        let second = second.json();
        for (import, expected) in [
            (
                &first,
                provatia_service_testing::content::file("images/mars.png"),
            ),
            (&second, image.clone()),
        ] {
            let resolved = red_planet_image(client, import).await;
            assert_eq!(resolved.body(), expected.as_slice(), "{backend:?}");
        }
    }
}

/// A package is not bound by the 2 MiB of other request bodies.
#[tokio::test]
async fn a_package_longer_than_2_mib_is_imported() {
    let tenant = content_tenant().await;
    let client = &tenant.client;
    // Bytes that do not compress, so that the archive is as long as they.
    let mut state: u64 = 0x9e37_79b9_7f4a_7c15;
    let image: Vec<u8> = (0..3 * 1024 * 1024)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state.to_le_bytes()[0]
        })
        .collect();
    let files: Vec<(String, Vec<u8>)> = provatia_service_testing::content::files()
        .into_iter()
        .map(|(name, bytes)| {
            if name == "images/starfield.png" {
                (name, image.clone())
            } else {
                (name, bytes)
            }
        })
        .collect();
    let response = client.import(&files).await;
    assert_eq!(response.status, StatusCode::CREATED);
    let root = response.json()["root"]
        .as_str()
        .expect("the import names its root")
        .to_owned();
    let stored = client.root_file(&root, "images/starfield.png").await;
    assert_eq!(stored.body(), image.as_slice());
}

/// An asset of more bytes than one part of an upload is stored part by part
/// as it is expanded, on each object store backend.
#[tokio::test]
async fn a_large_asset_of_a_package_is_stored_whole_on_each_backend() {
    let mut video = vec![0; 12_000_000];
    getrandom::fill(&mut video[..6_000_000]).expect("the operating system supplies random bytes");
    let mut files = provatia_service_testing::content::edited(
        "imsmanifest.xml",
        "</resources>",
        r#"<resource identifier="video" type="webcontent"><file href="orbit.mp4"/></resource></resources>"#,
    );
    files.push(("orbit.mp4".to_owned(), video.clone()));
    for backend in BACKENDS {
        let tenant = Tenant::on_backend(backend, &["content:read", "content:write"]).await;
        let import = tenant.client.import(&files).await;
        assert_eq!(import.status, StatusCode::CREATED, "{}", import.text());
        let import = import.json();
        let root = import["root"].as_str().expect("the import names its root");
        let stored = tenant.client.root_file(root, "orbit.mp4").await;
        assert!(
            stored.body() == video,
            "{backend:?} holds the asset's bytes"
        );
    }
}

/// kernel/content-repository#Oversized package
#[tokio::test]
async fn a_package_longer_than_128_mib_is_refused_as_too_large() {
    let tenant = content_tenant().await;
    let response = tenant
        .client
        .import_archive(vec![0; 129 * 1024 * 1024])
        .await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::PAYLOAD_TOO_LARGE, json!("body_too_large"))
    );
    assert_eq!(tenant.client.content().await, json!({ "data": [] }));
}

/// kernel/content-repository#Package whose documents take too much memory
#[tokio::test]
async fn a_package_whose_documents_take_too_much_memory_is_refused() {
    let tenant = content_tenant().await;
    let paragraphs = format!("<qti-item-body>{}", "<p/>".repeat(900_000));
    let resources: Vec<(&str, String, String)> = (0..10)
        .map(|number| {
            let identifier = format!("q{number}");
            let document = item(&identifier, "Red planet", None);
            let document = document.replace("<qti-item-body>", &paragraphs);
            (ITEM_TYPE, format!("items/{identifier}.xml"), document)
        })
        .collect();
    let archive = provatia_service_testing::content::archive(&package(&resources));
    assert!(archive.len() < 200_000, "{} bytes", archive.len());
    let response = tenant.client.import_archive(archive).await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_content"))
    );
    let problem = response.json();
    let error = &problem["errors"][0];
    assert_eq!(error["file"], "items/q0.xml", "{problem}");
    let detail = error["detail"].as_str().expect("an error has a detail");
    assert!(
        detail.ends_with("bytes of memory for a package; split the package into smaller ones"),
        "{detail}"
    );
    assert_eq!(tenant.client.content().await, json!({ "data": [] }));
}

/// kernel/content-repository#Package with a document longer than one sent alone
#[tokio::test]
async fn a_package_with_a_document_past_2_mib_is_refused_and_names_it() {
    let tenant = content_tenant().await;
    let long = |length: usize| {
        let document = item("long", "Red planet", None);
        let left = length - document.len() - "<!---->".len();
        format!("{document}<!--{}-->", "a".repeat(left))
    };
    let import = async |length| {
        let resources = [(ITEM_TYPE, "items/long.xml".to_owned(), long(length))];
        let archive = provatia_service_testing::content::archive(&package(&resources));
        tenant.client.import_archive(archive).await
    };
    let limit = 2 * 1024 * 1024;

    let refused = import(limit + 1).await;

    assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY);
    let problem = refused.json();
    assert_eq!(problem["code"], "invalid_content", "{problem}");
    assert_eq!(problem["errors"][0]["file"], "items/long.xml", "{problem}");
    assert_eq!(tenant.client.content().await, json!({ "data": [] }));
    let taken = import(limit).await;
    assert_eq!(taken.status, StatusCode::CREATED, "{}", taken.text());
}

/// kernel/content-repository#Package with one invalid item
#[tokio::test]
async fn a_package_with_one_invalid_item_of_ten_stores_nothing_and_names_the_item() {
    let tenant = content_tenant().await;
    let mut resources: Vec<(&str, String, String)> = (0..9)
        .map(|number| {
            let identifier = format!("q{number}");
            let document = item(&identifier, "Red planet", None);
            (ITEM_TYPE, format!("items/{identifier}.xml"), document)
        })
        .collect();
    let invalid = item("q9", "Red planet", None).replace(r#" title="Red planet""#, "");
    resources.push((ITEM_TYPE, "items/q9.xml".to_owned(), invalid));
    let response = tenant.client.import(&package(&resources)).await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_content"))
    );
    let problem = response.json();
    let files: Vec<&Value> = problem["errors"]
        .as_array()
        .expect("the problem lists the problems")
        .iter()
        .map(|error| &error["file"])
        .collect();
    assert_eq!(files, [&json!("items/q9.xml")], "{problem}");
    assert_eq!(
        tenant.client.content().await,
        json!({ "data": [] }),
        "nothing is stored"
    );
}

/// kernel/content-repository#LTI resource link in an import
#[tokio::test]
async fn a_package_with_an_lti_resource_link_is_refused_naming_the_resource() {
    let tenant = content_tenant().await;
    let link = r#"<cartridge_basiclti_link xmlns="http://www.imsglobal.org/xsd/imslticc_v1p0"/>"#;
    let files = package(&[
        (ITEM_TYPE, "q1.xml".to_owned(), item("q1", "Mars", None)),
        (
            "imsbasiclti_xmlv1p3",
            "europa.lti".to_owned(),
            link.to_owned(),
        ),
    ]);
    let refused = tenant.client.import(&files).await;
    assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(refused.code(), "invalid_content");
    let errors = &refused.json()["errors"];
    assert_eq!(errors[0]["file"], "imsmanifest.xml");
    assert_eq!(
        errors[0]["detail"],
        "resource resource-1 is an LTI resource link: take it out of the package, with each reference to it"
    );
    assert_eq!(errors.as_array().map(Vec::len), Some(1), "{errors}");
    assert_eq!(tenant.client.content().await, json!({ "data": [] }));
}

/// qti/content-packages#More than a hundred problems
#[tokio::test]
async fn a_package_refused_for_more_problems_than_listed_states_how_many_more() {
    let tenant = content_tenant().await;
    let items: Vec<String> = (0..150)
        .map(|index| format!("items/{index:03}.xml"))
        .collect();
    let mut resources = String::new();
    for (index, path) in items.iter().enumerate() {
        write!(
            resources,
            r#"<resource identifier="item-{index}" type="imsqti_item_xmlv3p0" href="{path}"><file href="{path}"/></resource>"#
        )
        .expect("writing to a string succeeds");
    }
    let mut files = vec![(
        "imsmanifest.xml".to_owned(),
        format!(
            r#"<manifest xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imscp_v1p1" identifier="invalid"><metadata><schema>QTI Package</schema><schemaversion>3.0.0</schemaversion></metadata><organizations/><resources>{resources}</resources></manifest>"#
        )
        .into_bytes(),
    )];
    files.extend(
        items
            .into_iter()
            .map(|path| (path, b"<qti-assessment-item/>".to_vec())),
    );
    let response = tenant.client.import(&files).await;
    assert_eq!(response.status, StatusCode::UNPROCESSABLE_ENTITY);
    let problem = response.json();
    let files: Vec<&Value> = problem["errors"]
        .as_array()
        .expect("the problem lists errors")
        .iter()
        .map(|error| &error["file"])
        .collect();
    let expected: Vec<Value> = (0..100)
        .map(|index| Value::from(format!("items/{index:03}.xml")))
        .collect();
    assert_eq!(files, expected.iter().collect::<Vec<_>>(), "{problem}");
    assert!(
        problem["detail"]
            .as_str()
            .is_some_and(|detail| detail.ends_with("50 more found and not listed")),
        "{problem}"
    );
    assert_eq!(tenant.client.content().await, json!({ "data": [] }));
}

/// kernel/content-repository#Two packages sharing an item identifier
#[tokio::test]
async fn a_second_package_with_an_item_identifier_in_use_adds_a_version_in_its_own_root() {
    let tenant = content_tenant().await;
    let client = &tenant.client;
    let first = client
        .import(&provatia_service_testing::content::files())
        .await
        .json();
    let test = first["tests"][0]["id"]
        .as_str()
        .expect("the import holds a test")
        .to_owned();
    let pins_before = first["tests"][0]["items"].clone();
    let resources = [(
        ITEM_TYPE,
        "items/red.xml".to_owned(),
        item("red-planet", "The red planet, revised", None),
    )];
    let response = client.import(&package(&resources)).await;
    assert_eq!(response.status, StatusCode::CREATED, "{}", response.text());
    let second = response.json();
    let revised = &second["items"][0];
    let original = first["items"]
        .as_array()
        .expect("the import lists its items")
        .iter()
        .find(|item| item["qti_identifier"] == "red-planet")
        .expect("the planets package holds red-planet");
    assert_eq!(
        (
            &revised["id"],
            &revised["version"],
            &revised["root"],
            &revised["path"]
        ),
        (
            &original["id"],
            &json!(2),
            &second["root"],
            &json!("items/red.xml")
        )
    );
    let retrieved = client.get(&format!("/v1/content/{test}")).await.json();
    assert_eq!(
        retrieved["items"], pins_before,
        "the first package's test pins the first version"
    );
}

/// A test version imported in a package pins the version of each section
/// document it includes and of each stimulus its items present.
#[tokio::test]
async fn a_packages_test_pins_its_section_documents_and_the_stimuli_of_its_items() {
    let tenant = content_tenant().await;
    let members = [
        item_ref("I1", "items/q1.xml"),
        section_ref("M", "sections/moons.xml"),
    ]
    .concat();
    let resources = [
        (TEST_TYPE, "test.xml".to_owned(), test("planets", &members)),
        (
            "imsqti_section_xmlv3p0",
            "sections/moons.xml".to_owned(),
            section("moons", "Moons", &item_ref("I2", "../items/q2.xml")),
        ),
        (
            ITEM_TYPE,
            "items/q1.xml".to_owned(),
            item("q1", "Red planet", Some("../stimuli/passage.xml")),
        ),
        (
            ITEM_TYPE,
            "items/q2.xml".to_owned(),
            item("q2", "Moons", None),
        ),
        (
            STIMULUS_TYPE,
            "stimuli/passage.xml".to_owned(),
            stimulus("passage", "The red planet").replace(
                r#"<p><img src="../images/mars.png" alt="A rust-coloured planet"/></p>"#,
                "",
            ),
        ),
    ];
    let response = tenant.client.import(&package(&resources)).await;
    assert_eq!(response.status, StatusCode::CREATED, "{}", response.text());
    let import = response.json();
    let test = &import["tests"][0];
    assert_eq!(
        test["sections"],
        json!([{ "section": import["sections"][0]["id"], "version": 1, "path": import["sections"][0]["path"] }])
    );
    assert_eq!(
        test["stimuli"],
        json!([{ "stimulus": import["stimuli"][0]["id"], "version": 1 }])
    );
    let pinned: Vec<&Value> = test["items"]
        .as_array()
        .expect("the test lists what it pins")
        .iter()
        .map(|pinned| &pinned["reference"])
        .collect();
    assert_eq!(pinned, [&json!("I1"), &json!("I2")]);
}

/// kernel/content-repository#Import repeated after a later version
#[tokio::test]
async fn a_repeated_import_lists_the_versions_it_stored() {
    let tenant = content_tenant().await;
    let client = &tenant.client;
    let import = || {
        let request = client
            .request(Method::POST, "/v1/packages")
            .header("content-type", "application/zip")
            .header("idempotency-key", "import-planets")
            .body(provatia_service_testing::content::archive(
                &provatia_service_testing::content::files(),
            ));
        client.send(request)
    };
    let first = import().await;
    assert_eq!(first.status, StatusCode::CREATED);
    let resources = [(
        ITEM_TYPE,
        "items/red.xml".to_owned(),
        item("red-planet", "The red planet, revised", None),
    )];
    let second = client.import(&package(&resources)).await;
    assert_eq!(second.status, StatusCode::CREATED, "{}", second.text());
    let first = first.json();
    let original = first["items"]
        .as_array()
        .expect("the import lists its items")
        .iter()
        .find(|item| item["qti_identifier"] == "red-planet")
        .expect("the planets package holds red-planet");
    let revised = &second.json()["items"][0];
    assert_eq!(
        (&revised["id"], &revised["version"]),
        (&original["id"], &json!(2)),
        "the second import added version 2 of the item"
    );
    let repeated = import().await;
    assert_eq!(repeated.status, StatusCode::CREATED);
    assert_eq!(repeated.json(), first);
}

/// kernel/content-repository#Import repeated after the question was mended
/// kernel/content-repository#Item mended by a second version
#[tokio::test]
async fn an_import_and_a_read_say_what_will_not_work_in_the_version_they_return() {
    let tenant = content_tenant().await;
    let client = &tenant.client;
    let calculator = "<qti-calculator><qti-calculator-type>basic</qti-calculator-type><qti-description>A calculator</qti-description></qti-calculator>";
    let globe = "<qti-physical-material>A globe of Mars</qti-physical-material>";
    let materials = format!("{calculator}{calculator}{globe}");
    let files = package(&[(
        ITEM_TYPE,
        "items/phobos.xml".to_owned(),
        keyed_item("phobos", "C", &materials),
    )]);
    let archive = provatia_service_testing::content::archive(&files);
    let import = || {
        let request = client
            .request(Method::POST, "/v1/packages")
            .header("content-type", "application/zip")
            .header("idempotency-key", "import-phobos")
            .body(archive.clone());
        client.send(request)
    };
    let first = import().await;
    assert_eq!(first.status, StatusCode::CREATED, "{}", first.text());
    let first = first.json();
    let imported = &first["items"][0];
    let kinds = json!(["calculator", "physical_material"]);
    assert_eq!(
        (&imported["key_fault"], &imported["companion_materials"]),
        (&json!("scores_nobody"), &kinds)
    );
    let text = |member: &str| imported[member].as_str().expect("a text").to_owned();
    let (id, root) = (text("id"), text("root"));
    let mended = client
        .create_version(
            &id,
            &root,
            "items/phobos.xml",
            &keyed_item("phobos", "B", ""),
            None,
        )
        .await;
    assert_eq!(mended.status, StatusCode::CREATED, "{}", mended.text());

    assert_eq!(import().await.json(), first);
    let now = client.get(&format!("/v1/content/{id}")).await.json();
    assert_eq!(
        (now.get("key_fault"), &now["companion_materials"]),
        (None, &json!([]))
    );
    let before = client
        .get(&format!("/v1/content/{id}?version=1"))
        .await
        .json();
    assert_eq!(
        (&before["key_fault"], &before["companion_materials"]),
        (&json!("scores_nobody"), &kinds)
    );
}

/// An import refused because its idempotency key came with another package
/// stores none of its package's objects.
#[tokio::test]
async fn an_import_refused_for_its_reused_idempotency_key_stores_no_object() {
    let tenant = content_tenant().await;
    let client = &tenant.client;
    let import = |files: &[(String, Vec<u8>)]| {
        let request = client
            .request(Method::POST, "/v1/packages")
            .header("content-type", "application/zip")
            .header("idempotency-key", "import-planets")
            .body(provatia_service_testing::content::archive(files));
        client.send(request)
    };
    let first = import(&provatia_service_testing::content::files()).await;
    assert_eq!(first.status, StatusCode::CREATED);
    let stored = tenant.stored_objects().await;
    let mut other = provatia_service_testing::content::files();
    for (path, bytes) in &mut other {
        if path == "images/mars.png" {
            bytes.push(0);
        }
    }
    let refused = import(&other).await;
    assert_eq!(
        (refused.status, refused.code()),
        (
            StatusCode::UNPROCESSABLE_ENTITY,
            json!("idempotency_key_reused")
        )
    );
    assert_eq!(tenant.stored_objects().await, stored, "no asset is stored");
}

/// The object store answers the instance as it starts, and never what the
/// first import stores.
///
/// kernel/content-repository#Turn that does not come
#[tokio::test]
async fn an_import_that_waits_ten_seconds_for_its_turn_is_refused_until_later() {
    let storing = Arc::new(Notify::new());
    let received = Arc::clone(&storing);
    let store = LocalServer::start(async {
        Router::new().fallback(|method: Method| async move {
            if method == Method::PUT {
                received.notify_one();
                std::future::pending::<()>().await;
            }
            "<ListBucketResult/>"
        })
    })
    .await;
    let installation = Installation::on_backend(Backend::S3).await;
    // Stores the object named after the installation, which that store would
    // not answer.
    drop(installation.serve().await);
    let server = installation
        .serve_with(&[("PROVATIA_S3_ENDPOINT", store.url().as_str())])
        .await;
    let credential = installation.credential(&["content:read", "content:write"]);
    let client = &TenantClient::new(server.url(), credential).await;
    let files = provatia_service_testing::content::files();
    let first = client.import(&files);
    tokio::pin!(first);
    tokio::select! {
        _ = &mut first => panic!("the object store has not answered"),
        () = storing.notified() => {}
    }
    let root = client.create_root().await;
    let pluto = item("pluto", "Pluto", None);
    let started = Instant::now();
    let (second, created) = tokio::select! {
        _ = &mut first => panic!("the object store has not answered"),
        answers = async {
            tokio::join!(
                client.import(&files),
                client.create_content(&root, "pluto.xml", &pluto, None),
            )
        } => answers,
    };
    let waited = started.elapsed();
    assert_eq!(
        (second.status, second.code(), second.header("retry-after")),
        (
            StatusCode::SERVICE_UNAVAILABLE,
            json!("temporarily_unavailable"),
            "10"
        )
    );
    assert!(
        (Duration::from_secs(10)..Duration::from_secs(20)).contains(&waited),
        "the import was refused after {waited:?}"
    );
    assert_eq!(created.status, StatusCode::CREATED, "its turn is another");
}

/// kernel/content-repository#Two imports of the same items at once
#[tokio::test]
async fn two_imports_of_the_same_items_in_contrary_order_are_both_stored() {
    let tenant = content_tenant().await;
    let (client, database) = (&tenant.client, tenant.database());
    let second = tenant.serve_again().await;
    let through = TenantClient::new(second.url(), client.credential().to_owned()).await;
    let there = ["earth", "mars", "venus"];
    let back = ["venus", "mars", "earth"];
    let packages = [("First", there), ("Second", there), ("Third", back)];
    let [first, there, back] = packages.map(|(title, names)| {
        let items = names.map(|name| item(name, title, None));
        let paths = (1..).map(|number| format!("{number}.xml"));
        let items: Vec<_> = paths
            .zip(items)
            .map(|(path, item)| (ITEM_TYPE, path, item))
            .collect();
        package(&items)
    });
    let stored = client.import(&first).await;
    assert_eq!(stored.status, StatusCode::CREATED, "{}", stored.text());

    // Each import comes to the item in the middle, whichever it took first.
    let mut held = database.begin().await.expect("the transaction opens");
    sqlx::query("SELECT FROM content_objects WHERE qti_identifier = 'mars' FOR UPDATE")
        .execute(&mut *held)
        .await
        .expect("the item is held");
    let (one, other, ()) = tokio::join!(client.import(&there), through.import(&back), async {
        wait_for_locks(&database, 2).await;
        held.commit().await.expect("the item is given up");
    });
    let mut versions = Vec::new();
    for import in [one, other] {
        assert_eq!(import.status, StatusCode::CREATED, "{}", import.text());
        let items = import.json()["items"].clone();
        let items = items.as_array().expect("the import lists its items");
        versions.push(
            items
                .iter()
                .map(|item| item["version"].clone())
                .collect::<Vec<_>>(),
        );
    }
    versions.sort_by_key(|versions| versions[0].as_i64());
    assert_eq!(versions, [[2, 2, 2], [3, 3, 3]]);
}

/// kernel/content-repository#Client that leaves
#[tokio::test]
async fn an_import_and_a_document_are_stored_though_their_clients_leave() {
    let tenant = content_tenant().await;
    let (client, database) = (&tenant.client, tenant.database());
    let root = &client.create_root().await;
    let import = || {
        let request = client
            .request(Method::POST, "/v1/packages")
            .header("content-type", "application/zip")
            .header("idempotency-key", "import-planets")
            .body(provatia_service_testing::content::archive(
                &provatia_service_testing::content::files(),
            ));
        client.send(request)
    };
    let document = item("pluto", "Pluto", None);
    let create = || client.create_content(root, "pluto.xml", &document, Some("create-pluto"));
    let held = lock_table(&database, "content_objects").await;
    tokio::select! {
        _ = async { tokio::join!(import(), create()) } => panic!("neither is stored yet"),
        () = wait_for_locks(&database, 2) => {}
    }
    held.commit().await.expect("the lock is given up");
    let stored = poll(
        async || client.content().await,
        |content| content["data"].as_array().map(Vec::len) == Some(5),
    )
    .await;
    let (imported, created) = tokio::join!(import(), create());
    for repeated in [&imported, &created] {
        assert_eq!(repeated.status, StatusCode::CREATED, "{}", repeated.text());
    }
    assert_eq!(client.content().await, stored, "the repeats store nothing");
}

/// The problem of an import of `files` that `client` refuses as invalid
/// content, having stored nothing.
async fn refused_import(tenant: &Tenant, files: &[(String, Vec<u8>)]) -> Value {
    let response = tenant.client.import(files).await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_content")),
        "{}",
        response.text()
    );
    assert_eq!(
        tenant.client.content().await,
        json!({ "data": [] }),
        "nothing is stored"
    );
    response.json()
}

/// kernel/content-repository#Test that reads what its item does not declare
#[tokio::test]
async fn a_package_whose_test_reads_what_its_item_does_not_declare_is_refused() {
    let tenant = content_tenant().await;
    let files = provatia_service_testing::content::edited(
        "test.xml",
        r#"<qti-test-variables variable-identifier="SCORE"/>"#,
        r#"<qti-variable identifier="I1.NOPE"/>"#,
    );
    let problem = refused_import(&tenant, &files).await;
    assert_eq!(
        problem["errors"],
        json!([{
            "file": "test.xml",
            "line": 16,
            "column": 9,
            "detail": "qti-variable names I1.NOPE, which item I1 does not declare",
        }])
    );
}

/// A package whose test holds an adaptive section inside another section,
/// which the CAT 1.0 implementation guide does not allow, is refused at
/// the section's place.
#[tokio::test]
async fn a_package_whose_adaptive_section_is_nested_is_refused() {
    let tenant = content_tenant().await;
    let files = provatia_service_testing::content::edited(
        "test.xml",
        r#"<qti-assessment-item-ref identifier="I1" href="items/item-1.xml"/>"#,
        r#"<qti-assessment-section identifier="S2" title="Adaptive" visible="true">
             <qti-adaptive-selection>
               <qti-adaptive-engine-ref identifier="engine" href="https://cat.example.org/engines/planets"/>
             </qti-adaptive-selection>
             <qti-assessment-item-ref identifier="I1" href="items/item-1.xml"/>
           </qti-assessment-section>"#,
    );
    let problem = refused_import(&tenant, &files).await;
    assert_eq!(
        problem["errors"],
        json!([{
            "file": "test.xml",
            "line": 8,
            "column": 7,
            "detail": "qti-assessment-section S2 is adaptive and nested in another section; an \
                       adaptive section is one of the top-level sections of its test part (CAT \
                       1.0 implementation guide, section 2.3)",
        }])
    );
}

/// kernel/content-repository#Adaptive section file a CAT engine is not sent
#[tokio::test]
async fn a_package_whose_adaptive_section_names_unsendable_settings_is_refused() {
    let tenant = content_tenant().await;
    let reference = "https://cat.example.org/engines/planets";
    let files = adaptive_package(&[adaptive_section("S1", reference, &["Q1", "Q2"])]);
    let absent: Vec<(String, Vec<u8>)> = files
        .iter()
        .map(|(path, bytes)| {
            let bytes = if path == "test.xml" {
                String::from_utf8_lossy(bytes)
                    .replace(r#"href="cat/S1.json""#, r#"href="cat/absent.json""#)
                    .into_bytes()
            } else {
                bytes.clone()
            };
            (path.clone(), bytes)
        })
        .collect();
    let problem = refused_import(&tenant, &absent).await;
    assert_eq!(
        problem["errors"],
        json!([{
            "file": "test.xml",
            "detail": "cat/absent.json does not resolve to a file of the package",
        }])
    );
    let oversized: Vec<(String, Vec<u8>)> = files
        .into_iter()
        .map(|(path, bytes)| {
            let bytes = if path == "cat/S1.json" {
                vec![b' '; 16 * 1024 * 1024 + 1]
            } else {
                bytes
            };
            (path, bytes)
        })
        .collect();
    let problem = refused_import(&tenant, &oversized).await;
    assert_eq!(
        problem["errors"],
        json!([{
            "file": "test.xml",
            "detail": "cat/S1.json is larger than the 16777216 bytes the kernel sends a CAT engine",
        }])
    );
}

/// kernel/content-repository#Document shown as an image
#[tokio::test]
async fn a_package_whose_item_shows_a_document_as_an_asset_is_refused() {
    let tenant = content_tenant().await;
    let shown = r#"<p><object data="q2.xml" type="application/xml"/></p>
<p><img src="q2.xml" alt="Mars"/><img src="../imsmanifest.xml" alt="Mars"/></p>"#;
    let files = package(&[
        (
            ITEM_TYPE,
            "items/q1.xml".to_owned(),
            item_of("q1", "", shown),
        ),
        (
            ITEM_TYPE,
            "items/q2.xml".to_owned(),
            item("q2", "Mars", None),
        ),
    ]);
    let problem = refused_import(&tenant, &files).await;
    let named = ["../imsmanifest.xml", "q2.xml"].map(|name| {
        json!({
            "file": "items/q1.xml",
            "detail": format!(
                "{name} names a document or the manifest of the package, which is no asset"
            ),
        })
    });
    assert_eq!(problem["errors"], json!(named));
}

/// The item `items/item.xml` whose recording interaction has the attribute
/// `response_seconds`, or none.
fn recorded_item(response_seconds: &str) -> String {
    item_of(
        "item",
        r#"<qti-response-declaration identifier="SPOKEN" cardinality="single" base-type="file"/>"#,
        &format!(
            r#"<qti-portable-custom-interaction response-identifier="SPOKEN" module="recording"
                 custom-interaction-type-identifier="urn:provatia:interaction:recording"
                 data-preparation-seconds="15" {response_seconds}>
                 <qti-interaction-modules>
                   <qti-interaction-module id="recording" primary-path="modules/recording"/>
                 </qti-interaction-modules>
                 <qti-interaction-markup/>
               </qti-portable-custom-interaction>"#
        ),
    )
}

/// kernel/content-repository#Recording without a length
#[tokio::test]
async fn a_recording_that_states_no_length_is_refused_by_the_name_of_its_attribute() {
    const MODULE: &str = "define([], function () { return {}; });";
    let assert_refused = |refused: &Value, stated: &str| {
        let errors = refused["errors"]
            .as_array()
            .expect("the problem lists errors");
        assert_eq!(errors.len(), 1, "{stated}: {refused}");
        assert_eq!(errors[0]["file"], "items/item.xml", "{stated}");
        assert!(errors[0]["line"].is_u64(), "{stated}: {refused}");
        assert_eq!(
            errors[0]["detail"],
            "the recording interaction bound to SPOKEN records nothing, as its \
             data-response-seconds is no number above 0",
            "{stated}"
        );
    };
    let tenant = content_tenant().await;
    for stated in [
        "",
        r#"data-response-second="45""#,
        r#"data-response-seconds="0""#,
        r#"data-response-seconds="-5""#,
        r#"data-response-seconds="thirty""#,
    ] {
        let files = package(&[
            (
                TEST_TYPE,
                "test.xml".to_owned(),
                test("planets", &item_ref("I1", "items/item.xml")),
            ),
            (
                ITEM_TYPE,
                "items/item.xml".to_owned(),
                recorded_item(stated),
            ),
            (
                "webcontent",
                "modules/recording.js".to_owned(),
                MODULE.to_owned(),
            ),
        ]);
        assert_refused(&refused_import(&tenant, &files).await, stated);
    }

    // A document sent alone is refused as one of a package is.
    let client = &tenant.client;
    let root = client.create_root().await;
    let uploaded = client
        .upload(
            &root,
            "modules/recording.js",
            "text/javascript",
            MODULE.as_bytes(),
            None,
        )
        .await;
    assert_eq!(uploaded.status, StatusCode::CREATED, "{}", uploaded.text());
    let sent = async |stated: &str| {
        let document = recorded_item(stated);
        client
            .create_content(&root, "items/item.xml", &document, None)
            .await
    };
    let refused = sent("").await;
    assert_eq!(refused.code(), "invalid_content", "{}", refused.text());
    assert_refused(&refused.json(), "sent alone");
    let created = sent(r#"data-response-seconds="45""#).await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.text());
}

/// kernel/content-repository#Image whose size no file gives
/// The test of interpretation INT-035 of the conformance suite.
/// The test of interpretation INT-091 of the conformance suite.
///
/// The item's mask is longer than the runtime compiles: the import finds
/// what is wrong with the images and compiles no pattern to do so.
#[tokio::test]
async fn a_package_whose_items_need_what_their_image_files_do_not_give_is_refused() {
    let tenant = content_tenant().await;
    let mut files = processed_item_package(
        r#"<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="point">
             <qti-area-mapping default-value="0">
               <qti-area-map-entry shape="circle" coords="50%,50%,10" mapped-value="1"/>
             </qti-area-mapping>
           </qti-response-declaration>
           <qti-response-declaration identifier="DRAWING" cardinality="single" base-type="file"/>
           <qti-response-declaration identifier="NAME" cardinality="single" base-type="string"/>
           <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>"#,
        &format!(
            r#"<qti-select-point-interaction response-identifier="RESPONSE" max-choices="1">
                 <img src="../images/mars.png" alt="A rust-coloured planet"/>
               </qti-select-point-interaction>
               <qti-drawing-interaction response-identifier="DRAWING">
                 <img src="../media/briefing.mp3" alt="A grid" width="200" height="100"/>
               </qti-drawing-interaction>
               <p><qti-text-entry-interaction response-identifier="NAME" pattern-mask="{}"/></p>"#,
            "a".repeat(1_025)
        ),
        r#"<qti-set-outcome-value identifier="SCORE">
             <qti-map-response-point identifier="RESPONSE"/>
           </qti-set-outcome-value>"#,
    );
    let drawing = refused_import(&tenant, &files).await;
    assert_eq!(
        drawing["errors"],
        json!([{
            "file": "items/item.xml",
            "detail": "the drawing interaction bound to DRAWING has a canvas whose format no type \
                       states and whose file is no image a browser shows, or no file of the root \
                       (interpretation INT-035)",
        }]),
        "an audio file is no canvas"
    );
    for (path, bytes) in &mut files {
        if path == IMAGE {
            // An AVIF image, whose size a browser takes from its
            // transformations.
            *bytes = b"\0\0\0\x18ftypmif1\0\0\0\0mif1avif".to_vec();
        } else if path == "items/item.xml" {
            let item = String::from_utf8(bytes.clone()).expect("the item is UTF-8");
            *bytes = item
                .replace("../media/briefing.mp3", "../images/mars.png")
                .into_bytes();
        }
    }
    let area = refused_import(&tenant, &files).await;
    assert_eq!(
        area["errors"],
        json!([{
            "file": "items/item.xml",
            "detail": "the area 50%,50%,10 is in percentages of an image whose width and height \
                       the item does not declare and whose file gives none, as an AVIF image, an \
                       icon, an SVG image without a size in pixels, or no file of the root does \
                       (interpretation INT-091)",
        }])
    );
}
