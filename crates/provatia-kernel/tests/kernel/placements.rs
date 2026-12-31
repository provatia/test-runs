//! Roots created holding versions of items and sections that other roots
//! stored: the references of their tests to those, what a candidate is presented
//! of them, their deletion, and the export of their tests.

use std::fmt::Write;

use axum::body::Bytes;
use provatia_qti_package::{Limits, Package, PackagedFile};
use reqwest::StatusCode;
use serde_json::{Value, json};

use crate::pins::refused_for_its_pins;
use crate::support::documents::{
    ITEM_TYPE, STIMULUS_TYPE, TEMPLATE_TYPE, half_credit, item, item_of, item_ref, package,
    scored_by_template, section, section_ref, stimulus, test,
};
use crate::support::{
    CANDIDATE, CandidateAttempt, Checked, SCOPES, Tenant, TenantClient, assert_constant,
    image_source,
};

/// The path of the item of every package of this module.
const ITEM: &str = "items/question.xml";

/// The path of the image the item of [`planet_package`] shows.
const IMAGE: &str = "images/planet.svg";

/// The text of a module of the AMD format.
const MODULE: &str = "define([], function () { return {}; });";

/// An SVG image filled with `fill`.
fn image(fill: &str) -> String {
    format!(r#"<svg xmlns="http://www.w3.org/2000/svg" fill="{fill}"/>"#)
}

/// A package of the item `identifier` at [`ITEM`], which shows an image
/// filled with `fill` at [`IMAGE`], refers to a stimulus, and is scored by a
/// template, each at a path every such package gives it.
fn planet_package(identifier: &str, fill: &str) -> Vec<(String, Vec<u8>)> {
    let question = scored_by_template(
        &item(identifier, identifier, Some("../stimuli/passage.xml")),
        "../rptemplates/half-credit.xml",
    )
    .replace(
        "<qti-item-body>",
        r#"<qti-item-body><p><img src="../images/planet.svg" alt="A planet"/></p>"#,
    );
    let passage = stimulus(&format!("{identifier}-passage"), "The red planet");
    package(&[
        (ITEM_TYPE, ITEM.to_owned(), question),
        (STIMULUS_TYPE, "stimuli/passage.xml".to_owned(), passage),
        (
            TEMPLATE_TYPE,
            "rptemplates/half-credit.xml".to_owned(),
            half_credit(),
        ),
        ("webcontent", IMAGE.to_owned(), image(fill)),
    ])
}

/// A package of the item `identifier` at [`ITEM`], whose portable custom
/// interaction names the module `graph`, which the package's resolution
/// file locates at `module`.
fn graph_package(identifier: &str, module: &str) -> Vec<(String, Vec<u8>)> {
    let graph = item_of(
        identifier,
        r#"<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="integer"/>"#,
        r#"<qti-portable-custom-interaction response-identifier="RESPONSE" custom-interaction-type-identifier="urn:fdc:example.org:pci:graph" module="graph">
    <qti-interaction-markup><div class="graph"/></qti-interaction-markup>
  </qti-portable-custom-interaction>"#,
    );
    package(&[
        (ITEM_TYPE, ITEM.to_owned(), graph),
        (
            "webcontent",
            "modules/module_resolution.js".to_owned(),
            format!(r#"{{"paths": {{"graph": "{module}"}}}}"#),
        ),
        ("webcontent", format!("{module}.js"), MODULE.to_owned()),
    ])
}

/// Imports the package of `files`, returning its root and its item.
async fn import(client: &TenantClient, files: &[(String, Vec<u8>)]) -> (String, String) {
    let import = client.import(files).await;
    assert_eq!(import.status, StatusCode::CREATED, "{}", import.text());
    let import = import.json();
    let text = |value: &Value| value.as_str().expect("an identifier").to_owned();
    (text(&import["root"]), text(&import["items"][0]["id"]))
}

/// Stores `document` as the next version of `item` at [`ITEM`] of `root`.
async fn add_version(client: &TenantClient, (root, item): &(String, String), document: &str) {
    let added = client
        .create_version(item, root, ITEM, document, None)
        .await;
    assert_eq!(added.status, StatusCode::CREATED, "{}", added.text());
}

/// Asks for a root that holds `items`, with the idempotency key `key` when
/// given.
async fn post_root(client: &TenantClient, items: &Value, key: Option<&str>) -> Checked {
    client
        .post_json("/v1/roots", &json!({ "items": items }), key)
        .await
}

/// Creates a root that holds `items`, returning its identifier and the
/// path of each item.
async fn create_root(client: &TenantClient, items: &Value) -> (String, Vec<String>) {
    let created = post_root(client, items, None).await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.text());
    let root = created.json();
    let placed = root["items"].as_array().expect("the items placed");
    let paths = placed.iter().map(|placed| {
        let path = placed["path"].as_str().expect("a path");
        path.to_owned()
    });
    (created.created_id(), paths.collect())
}

/// Asks to create the test `assembled` at `test.xml` of `root`, whose item
/// references `I1`, `I2`, and so on name `paths`.
async fn post_test(client: &TenantClient, root: &str, paths: &[String]) -> Checked {
    let references = paths.iter().zip(1..);
    let members: String = references
        .map(|(path, number)| item_ref(&format!("I{number}"), path))
        .collect();
    let document = test("assembled", &members);
    client
        .create_content(root, "test.xml", &document, None)
        .await
}

/// The item and the version of each item reference of the test `created`
/// answers with.
fn pinned(created: &Checked) -> Vec<Value> {
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.text());
    let created = created.json();
    let items = created["items"].as_array().expect("the pinned items");
    items
        .iter()
        .map(|pinned| json!([pinned["item"], pinned["version"]]))
        .collect()
}

/// The image the attempt's current item shows, loaded by its asset URL.
async fn shown_image(attempt: &CandidateAttempt) -> String {
    let view = attempt.view().await;
    let markup = view["markup"].as_str().expect("the view has markup");
    let loaded = attempt.get(image_source(markup), &attempt.token).await;
    assert_eq!(loaded.status, StatusCode::OK, "{}", loaded.text());
    loaded.text().to_owned()
}

/// Exports version 1 of the test `created` answers with.
async fn export(client: &TenantClient, created: &Checked) -> Checked {
    let body = json!({ "test": created.created_id(), "test_version": 1 });
    client.post_json("/v1/exports", &body, None).await
}

/// Another tenant that imported the package `exported` holds, and the
/// identifier its test has there.
async fn imported_elsewhere(exported: &Checked) -> (Tenant, String) {
    let other = Tenant::new(&SCOPES).await;
    let imported = other.client.import_archive(exported.body().to_vec()).await;
    assert_eq!(imported.status, StatusCode::CREATED, "{}", imported.text());
    let test = imported.json()["tests"][0]["id"].clone();
    (other, test.as_str().expect("the test").to_owned())
}

/// The package `exported` answers with.
fn exported_package(exported: &Checked) -> Package {
    assert_eq!(exported.status, StatusCode::OK, "{}", exported.text());
    Package::read(&Bytes::copy_from_slice(exported.body()), Limits::default())
        .expect("the export is a package")
}

/// kernel/content-repository#Items of two imports
/// kernel/content-repository#Export of a test of placed items
#[tokio::test]
async fn items_of_two_imports_are_presented_with_their_own_files_before_and_after_an_export() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let (mars_root, mars) = import(client, &planet_package("mars", "red")).await;
    let (venus_root, venus) = import(client, &planet_package("venus", "gold")).await;
    let (root, paths) = create_root(client, &json!([{ "item": venus }, { "item": mars }])).await;
    assert_eq!(
        paths,
        [
            format!("{venus_root}/{ITEM}"),
            format!("{mars_root}/{ITEM}")
        ]
    );
    let created = post_test(client, &root, &paths).await;
    assert_eq!(pinned(&created), [json!([venus, 1]), json!([mars, 1])]);

    let exported = export(client, &created).await;
    let package = exported_package(&exported);
    for (root, fill) in [(&venus_root, "gold"), (&mars_root, "red")] {
        assert_eq!(
            package
                .file(&format!("{root}/{IMAGE}"))
                .map(PackagedFile::bytes)
                .as_deref(),
            Some(image(fill).as_bytes())
        );
    }
    let (other, copy) = imported_elsewhere(&exported).await;

    for (tenant, test) in [(tenant, created.created_id()), (other, copy)] {
        let attempt = CandidateAttempt::start_of_test(tenant, async |_| test).await;
        assert_eq!(shown_image(&attempt).await, image("gold"));
        let view = attempt.view().await;
        assert_eq!(view["stimuli"].as_array().map(Vec::len), Some(1), "{view}");
        let moved = attempt.move_from("I1", "next").await;
        assert_eq!(moved.status, StatusCode::OK, "{}", moved.text());
        assert_eq!(shown_image(&attempt).await, image("red"));
    }
}

/// Creates a root that holds an item and a section, in version 1 of 2, of
/// two items of other roots, the first of them in version 1 of 2, of one of
/// its own in a section of its own, and of an image.
async fn root_with_section(client: &TenantClient) -> SectionRoot {
    let (mars_root, mars) = import(client, &planet_package("mars", "red")).await;
    let (_, venus) = import(client, &planet_package("venus", "gold")).await;
    let (source, paths) = create_root(client, &json!([{ "item": mars }, { "item": venus }])).await;
    let own = item("earth", "Earth", None);
    let inner = section("INNER", "Inner", &item_ref("Q3", "../items/earth.xml"));
    let rubric = r#"<qti-rubric-block use="instructions" view="candidate"><qti-content-body><p><img src="../images/set.svg" alt="The set"/></p></qti-content-body></qti-rubric-block>"#;
    let members = [
        rubric.to_owned(),
        item_ref("Q1", &format!("../{}", paths[0])),
        item_ref("Q2", &format!("../{}", paths[1])),
        section_ref("INNER", "inner.xml"),
    ]
    .concat();
    let outer = section("SET", "The set", &members);
    let documents = [
        ("items/earth.xml", own),
        ("sets/inner.xml", inner),
        ("sets/set.xml", outer),
    ];
    let set_image = image("blue").into_bytes();
    let uploaded = client
        .upload(&source, "images/set.svg", "image/svg+xml", &set_image, None)
        .await;
    assert_eq!(uploaded.status, StatusCode::CREATED, "{}", uploaded.text());
    let created = client.create_each(&source, documents).await;
    let later = section("SET", "The set", &item_ref("Q1", "../items/earth.xml"));
    let set = created[2].clone();
    let stored = client
        .create_version(&set, &source, "sets/set.xml", &later, None)
        .await;
    assert_eq!(stored.status, StatusCode::CREATED, "{}", stored.text());
    let mars_later = (mars_root, mars.clone());
    add_version(client, &mars_later, &item("mars", "Mars again", None)).await;

    let (_, saturn) = import(client, &planet_package("saturn", "green")).await;
    let request = json!({
        "items": [{ "item": saturn }],
        "sections": [{ "section": set, "version": 1 }],
    });
    let root = client.post_json("/v1/roots", &request, Some("set")).await;
    assert_eq!(root.status, StatusCode::CREATED, "{}", root.text());
    let repeated = client.post_json("/v1/roots", &request, Some("set")).await;
    assert_eq!(repeated.json(), root.json());
    SectionRoot {
        root: root.json(),
        inner: created[1].clone(),
        set,
        items: [saturn, mars, venus, created[0].clone()],
    }
}

/// What [`root_with_section`] creates.
struct SectionRoot {
    /// The root, as created.
    root: Value,
    /// The section placed, and the one it refers to.
    set: String,
    inner: String,
    /// The item placed, and the three the section refers to.
    items: [String; 4],
}

/// kernel/content-repository#Section of another root
#[tokio::test]
async fn a_section_of_another_root_is_presented_with_its_own_items_before_and_after_an_export() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let placed = root_with_section(client).await;
    let [saturn, mars, venus, earth] = &placed.items;
    let text = |value: &Value| value.as_str().expect("a text").to_owned();
    let path = text(&placed.root["sections"][0]["path"]);
    assert_eq!(path, format!("{}-1/sets/set.xml", placed.set));
    let members = [
        item_ref("I1", &text(&placed.root["items"][0]["path"])),
        section_ref("SET", &path),
    ]
    .concat();
    let root = text(&placed.root["id"]);
    let created = client
        .create_content(&root, "test.xml", &test("assembled", &members), None)
        .await;
    assert_eq!(
        pinned(&created),
        [
            json!([saturn, 1]),
            json!([mars, 1]),
            json!([venus, 1]),
            json!([earth, 1])
        ]
    );
    assert_eq!(
        created.json()["sections"],
        json!([
            { "section": placed.inner, "version": 1, "path": format!("{}-1/sets/inner.xml", placed.set) },
            { "section": placed.set, "version": 1, "path": path },
        ])
    );
    let refused = client.delete(&format!("/v1/content/{}", placed.set)).await;
    assert_eq!(refused.code(), json!("content_in_use"));

    let exported = export(client, &created).await;
    exported_package(&exported);
    let (other, copy) = imported_elsewhere(&exported).await;
    for (tenant, test) in [(tenant, created.created_id()), (other, copy)] {
        let described = format!("/v1/content/{test}/versions/1/description");
        let description = tenant.client.get(&described).await.json();
        let items = json!([
            { "qti_identifier": "earth", "title": "Earth" },
            { "qti_identifier": "mars", "title": "mars" },
            { "qti_identifier": "saturn", "title": "saturn" },
            { "qti_identifier": "venus", "title": "venus" },
        ]);
        assert_eq!(description["items"], items, "{description}");
        let attempt = CandidateAttempt::start_of_test(tenant, async |_| test).await;
        for (reference, fill) in [("I1", "green"), ("Q1", "red"), ("Q2", "gold")] {
            let view = attempt.view().await;
            assert_eq!(view["item"], reference, "{view}");
            assert_eq!(shown_image(&attempt).await, image(fill));
            if reference != "I1" {
                let block = view["rubric_blocks"][0].as_str().expect("a rubric block");
                let loaded = attempt.get(image_source(block), &attempt.token).await;
                assert_eq!(loaded.text(), image("blue"));
            }
            let moved = attempt.move_from(reference, "next").await;
            assert_eq!(moved.status, StatusCode::OK, "{}", moved.text());
        }
        assert_eq!(attempt.view().await["item"], "Q3");
    }
}

/// Creates a root that holds the item `mars` and two sections of one other
/// root, each of `mars` and of an item of that root, and in it a test that
/// refers to `mars` and to both sections.
async fn test_sharing_items(client: &TenantClient, mars: &str) -> Checked {
    let (source, paths) = create_root(client, &json!([{ "item": mars }])).await;
    let mars_there = format!("../{}", paths[0]);
    let section_of = |identifier: &str, [first, second]: [&str; 2]| {
        let members = [
            item_ref(first, &mars_there),
            item_ref(second, "../items/earth.xml"),
        ];
        section(identifier, identifier, &members.concat())
    };
    let documents = [
        ("items/earth.xml", item("earth", "Earth", None)),
        ("sets/a.xml", section_of("A", ["A1", "A2"])),
        ("sets/b.xml", section_of("B", ["B1", "B2"])),
    ];
    let created = client.create_each(&source, documents).await;
    let request = json!({
        "items": [{ "item": mars }],
        "sections": [{ "section": created[1] }, { "section": created[2] }],
    });
    let root = client.post_json("/v1/roots", &request, None).await;
    assert_eq!(root.status, StatusCode::CREATED, "{}", root.text());
    let placed = root.json();
    let path = |placed: &Value| placed["path"].as_str().expect("a path").to_owned();
    let members = [
        item_ref("I1", &path(&placed["items"][0])),
        section_ref("A", &path(&placed["sections"][0])),
        section_ref("B", &path(&placed["sections"][1])),
    ];
    let document = test("assembled", &members.concat());
    client
        .create_content(&root.created_id(), "test.xml", &document, None)
        .await
}

/// kernel/content-repository#One version reached in several ways
#[tokio::test]
async fn a_version_that_a_test_reaches_in_several_ways_is_exported_once_and_runs_the_same() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let (_, mars) = import(client, &planet_package("mars", "red")).await;
    let created = test_sharing_items(client, &mars).await;
    assert_eq!(pinned(&created).len(), 5);

    let exported = export(client, &created).await;
    let package = exported_package(&exported);
    let held = [
        package.items().len(),
        package.sections().len(),
        package.stimuli().len(),
    ];
    assert_eq!(held, [2, 2, 1]);
    let (other, copy) = imported_elsewhere(&exported).await;
    let mut presented = Vec::new();
    for (tenant, test) in [(tenant, created.created_id()), (other, copy)] {
        let attempt = CandidateAttempt::start_of_test(tenant, async |_| test).await;
        let mut seen = Vec::new();
        for reference in ["I1", "A1", "A2", "B1", "B2"] {
            let view = attempt.view().await;
            assert_eq!(view["item"], reference, "{view}");
            let is_mars = !reference.ends_with('2');
            if is_mars {
                assert_eq!(shown_image(&attempt).await, image("red"));
            }
            let stimuli = view["stimuli"].as_array().map_or(0, Vec::len);
            assert_eq!(stimuli, usize::from(is_mars), "{view}");
            seen.push((view["title"].clone(), stimuli));
            if reference != "B2" {
                let moved = attempt.move_from(reference, "next").await;
                assert_eq!(moved.status, StatusCode::OK, "{}", moved.text());
            }
        }
        presented.push(seen);
    }
    assert_eq!(presented[0], presented[1]);
}

/// kernel/content-repository#Two versions of an item in an export
#[tokio::test]
async fn an_export_that_would_hold_two_versions_of_an_item_is_refused() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let mars = import(client, &planet_package("mars", "red")).await;
    add_version(client, &mars, &item("mars", "Mars again", None)).await;
    let (_, id) = &mars;
    let both = json!([{ "item": id, "version": 1 }, { "item": id, "version": 2 }]);
    let (root, paths) = create_root(client, &both).await;
    let created = post_test(client, &root, &paths).await;
    assert_eq!(pinned(&created).len(), 2);

    let of_items = client
        .post_json("/v1/exports", &json!({ "items": both }), None)
        .await;
    let [first, second] = [format!(" at {}", paths[0]), format!(" at {}", paths[1])];
    for (refused, field, [first, second]) in [
        (
            export(client, &created).await,
            "/test_version",
            [first, second],
        ),
        (of_items, "/items", [String::new(), String::new()]),
    ] {
        assert_eq!(
            (refused.status, refused.code()),
            (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_request"))
        );
        assert_eq!(
            refused.json()["errors"],
            json!([{
                "field": field,
                "detail": format!("holds the item mars in version 1{first} and in version 2{second}, and a package holds one document of a QTI identifier"),
            }])
        );
    }
}

/// kernel/content-repository#Earlier version of an item
/// kernel/content-repository#Two versions of one path
#[tokio::test]
async fn versions_stored_at_one_path_are_each_placed_at_a_path_of_their_own() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let mars = import(client, &planet_package("mars", "red")).await;
    let entry = item_of(
        "mars",
        r#"<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="integer"/>"#,
        r#"<p>Mars has <qti-text-entry-interaction response-identifier="RESPONSE"/> moons.</p>"#,
    );
    add_version(client, &mars, &entry).await;
    let (source, id) = &mars;
    let items = json!([{ "item": id, "version": 1 }, { "item": id }, { "item": id, "version": 1 }]);
    let (root, paths) = create_root(client, &items).await;
    let [first, second] = [format!("{source}/{ITEM}"), format!("{source}-2/{ITEM}")];
    assert_eq!(paths, [first.as_str(), second.as_str(), first.as_str()]);
    add_version(client, &mars, &item("mars", "Mars again", None)).await;

    let created = post_test(client, &root, &[first, second.clone()]).await;
    assert_eq!(pinned(&created), [json!([id, 1]), json!([id, 2])]);
    assert_eq!(client.root_file(&root, &second).await.text(), entry);
    let description = client
        .get(&format!(
            "/v1/content/{}/versions/1/description",
            created.created_id()
        ))
        .await
        .json();
    assert_eq!(
        description["interactions"],
        json!(["qti-choice-interaction", "qti-text-entry-interaction"]),
        "the description reads both versions"
    );
}

/// kernel/content-repository#File whose path in an export is too long
#[tokio::test]
async fn an_export_is_refused_when_a_file_beside_a_placed_item_gets_too_long_a_path() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    let picture = format!("images/{}.svg", "m".repeat(1_000));
    let uploaded = client
        .upload(&root, &picture, "image/svg+xml", b"<svg/>", None)
        .await;
    assert_eq!(uploaded.status, StatusCode::CREATED, "{}", uploaded.text());
    let created = client
        .create_each(&root, [(ITEM, item("mars", "Mars", None))])
        .await;
    let (placed, paths) = create_root(client, &json!([{ "item": created[0] }])).await;
    let test = post_test(client, &placed, &paths).await;
    let refused = export(client, &test).await;
    assert_eq!(
        refused.status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "{}",
        refused.text()
    );
    assert_eq!(
        refused.json()["errors"],
        json!([{
            "field": "/test_version",
            "detail": format!("holds the item mars at {}, whose root has a file that would be at {root}/{picture}, longer than the 1,024 bytes of a path of a package", paths[0]),
        }])
    );
}

/// kernel/content-repository#Item the tenant does not hold
#[tokio::test]
async fn a_root_holding_a_version_the_tenant_lacks_or_too_many_items_is_not_created() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let (_, mars) = import(client, &planet_package("mars", "red")).await;
    let other = tenant.other_tenant(&SCOPES).await;
    let (_, venus) = import(&other, &planet_package("venus", "gold")).await;
    let held = json!({ "item": mars });
    for (items, field) in [
        (json!([held, { "item": mars, "version": 2 }]), "/items/1"),
        (json!([held, { "item": venus }]), "/items/1"),
        (
            json!([held, { "item": mars, "version": 0 }]),
            "/items/1/version",
        ),
        (
            json!([held, { "item": mars, "path": "q.xml" }]),
            "/items/1/path",
        ),
        (json!([{ "version": 1 }]), "/items/0/item"),
        (Value::Array(vec![held.clone(); 1001]), "/items"),
    ] {
        let refused = post_root(client, &items, Some("planets")).await;
        assert_eq!(
            (refused.status, refused.code()),
            (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_request"))
        );
        assert_eq!(refused.json()["errors"][0]["field"], field);
    }
    // No endpoint lists roots.
    let roots: i64 = sqlx::query_scalar("SELECT count(*) FROM content_roots")
        .fetch_one(&tenant.database())
        .await
        .expect("the roots are counted");
    assert_eq!(roots, 2, "the installation holds the imports' roots alone");
    let most = Value::Array(vec![held; 1000]);
    let created = post_root(client, &most, Some("planets")).await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.text());
}

/// kernel/content-repository#Placed path too long
#[tokio::test]
async fn an_item_whose_path_in_the_root_would_pass_1_024_bytes_is_not_placed() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    let path = format!("items/{}.xml", "q".repeat(990));
    let created = client
        .create_content(&root, &path, &item("mars", "Mars", None), None)
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.text());
    let refused = post_root(client, &json!([{ "item": created.created_id() }]), None).await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_request")),
        "{}",
        refused.text()
    );
    assert_eq!(refused.json()["errors"][0]["field"], "/items/0");
    // No endpoint lists roots.
    let roots: i64 = sqlx::query_scalar("SELECT count(*) FROM content_roots")
        .fetch_one(&tenant.database())
        .await
        .expect("the roots are counted");
    assert_eq!(roots, 1, "the installation holds the item's root alone");
}

/// Creates a root that holds the section `section`, and a test in it that
/// refers to the section.
async fn post_test_of_section(client: &TenantClient, section: &str) -> Checked {
    let placed = json!({ "sections": [{ "section": section }] });
    let root = client.post_json("/v1/roots", &placed, None).await;
    assert_eq!(root.status, StatusCode::CREATED, "{}", root.text());
    let held = root.json()["sections"][0]["path"].clone();
    let path = held.as_str().expect("the path of the section");
    let document = test("assembled", &section_ref("S", path));
    client
        .create_content(&root.created_id(), "test.xml", &document, None)
        .await
}

/// kernel/content-repository#Path too long through a placed section
#[tokio::test]
async fn a_test_that_leads_to_an_item_at_a_path_past_1_024_bytes_is_refused() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    let path = format!("{}.xml", "q".repeat(996));
    let documents = [
        (path.as_str(), item("mars", "Mars", None)),
        ("set.xml", section("SET", "The set", &item_ref("Q1", &path))),
    ];
    let created = client.create_each(&root, documents).await;
    let refused = post_test_of_section(client, &created[1]).await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_content")),
        "{}",
        refused.text()
    );
    let errors = &refused.json()["errors"];
    assert_eq!(errors.as_array().map(Vec::len), Some(1), "{errors}");
    assert_eq!(errors[0]["file"], format!("{}-1/set.xml", created[1]));
    let detail = errors[0]["detail"].as_str().expect("a detail");
    assert!(detail.starts_with("item reference Q1 names"), "{detail}");
}

/// kernel/content-repository#Section that many paths lead to
#[tokio::test]
async fn a_section_that_many_paths_lead_to_is_described_once_and_held_by_no_test() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    let documents = [
        ("mars.xml", item("mars", "Mars", None)),
        ("a.xml", section("A0", "Low", &item_ref("Q1", "mars.xml"))),
        ("b.xml", section("B0", "Low", &item_ref("Q2", "mars.xml"))),
    ];
    let mut below = client.create_each(&root, documents).await.split_off(1);
    let describe = async |section: &str| {
        let path = format!("/v1/content/{section}/versions/1/description");
        let described = client.get(&path).await;
        assert_eq!(described.status, StatusCode::OK, "{}", described.text());
        described.json()["interactions"].clone()
    };
    let lowest = describe(&below[0]).await;
    assert_eq!(lowest, json!(["qti-choice-interaction"]));

    // The paths from a section to the item double with each level.
    for level in 1..=20 {
        let placed: Vec<Value> = below.iter().map(|id| json!({ "section": id })).collect();
        let mut here = Vec::new();
        for side in ["A", "B"] {
            let root = client
                .post_json("/v1/roots", &json!({ "sections": placed }), None)
                .await;
            assert_eq!(root.status, StatusCode::CREATED, "{}", root.text());
            let held = root.json()["sections"].clone();
            let references: String = held
                .as_array()
                .expect("the sections placed")
                .iter()
                .zip(1..)
                .map(|(held, place)| {
                    let path = held["path"].as_str().expect("a path");
                    section_ref(&format!("{side}{level}-{place}"), path)
                })
                .collect();
            let document = section(&format!("{side}{level}"), "Higher", &references);
            let documents = [("set.xml", document)];
            here.extend(client.create_each(&root.created_id(), documents).await);
        }
        below = here;
    }
    assert_eq!(describe(&below[0]).await, lowest);
    let refused = post_test_of_section(client, &below[0]).await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_content")),
        "{}",
        refused.text()
    );
    let detail = refused.json()["detail"].clone();
    assert!(
        detail
            .as_str()
            .is_some_and(|detail| !detail.contains("too large")),
        "{detail}"
    );
}

/// Stores in a root of its own, for each of `identifiers`, a section that
/// refers to the item `item`, placed there, and returns a root that holds
/// the sections, with a test that refers to each of them.
async fn sections_of_one_item(
    client: &TenantClient,
    item: &str,
    identifiers: &[String],
) -> (String, String) {
    let mut sections = Vec::new();
    for identifier in identifiers {
        let (root, paths) = create_root(client, &json!([{ "item": item }])).await;
        let document = section(
            identifier,
            "Set",
            &item_ref(&format!("Q{identifier}"), &paths[0]),
        );
        let created = client.create_each(&root, [("set.xml", document)]).await;
        sections.push(json!({ "section": created[0] }));
    }
    let placed = json!({ "sections": sections });
    let root = client.post_json("/v1/roots", &placed, None).await;
    assert_eq!(root.status, StatusCode::CREATED, "{}", root.text());
    let held = root.json()["sections"].clone();
    let references: String = held
        .as_array()
        .expect("the sections placed")
        .iter()
        .zip(identifiers)
        .map(|(held, identifier)| {
            section_ref(
                &format!("S{identifier}"),
                held["path"].as_str().expect("a path"),
            )
        })
        .collect();
    (root.created_id(), test("planets", &references))
}

/// A root keeps the version of a section document that it places, while an
/// item to which only an earlier version refers may be deleted.
///
/// kernel/content-repository#Item deleted under a placed section document
#[tokio::test]
async fn a_test_whose_placed_section_refers_to_a_deleted_item_is_refused_naming_the_section() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let source = client.create_root().await;
    let documents = [
        ("q2.xml", item("q2", "Moons", None)),
        (
            "set.xml",
            section("moons", "Moons", &item_ref("I2", "q2.xml")),
        ),
    ];
    let created = client.create_each(&source, documents).await;
    let placed = json!({ "sections": [{ "section": created[1] }] });
    let root = client.post_json("/v1/roots", &placed, None).await;
    assert_eq!(root.status, StatusCode::CREATED, "{}", root.text());
    let held = root.json()["sections"][0]["path"].clone();
    let path = held.as_str().expect("the path of the section");
    let empty = section("moons", "Moons", "");
    let later = client
        .create_version(&created[1], &source, "set.xml", &empty, None)
        .await;
    assert_eq!(later.status, StatusCode::CREATED, "{}", later.text());
    let deleted = client.delete(&format!("/v1/content/{}", created[0])).await;
    assert_eq!(deleted.status, StatusCode::NO_CONTENT, "{}", deleted.text());
    let refused = client
        .create_content(
            &root.created_id(),
            "test.xml",
            &test("planets", &section_ref("M", path)),
            None,
        )
        .await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_content"))
    );
    assert_eq!(
        refused.json()["errors"],
        json!([{ "file": path, "detail": "item reference I2 names q2.xml, which is not an item of the root" }])
    );
}

/// kernel/content-repository#Stimuli of an item that many sections lead to
#[tokio::test]
async fn a_test_that_leads_to_too_many_stimuli_is_refused() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let mut named = String::new();
    let mut resources = Vec::new();
    for number in 0..1_000 {
        let name = format!("s{number}");
        let _ = write!(
            named,
            r#"<qti-assessment-stimulus-ref identifier="M{number}" href="{name}.xml"/>"#
        );
        let passage = stimulus(&name, "Mars");
        resources.push((STIMULUS_TYPE, format!("items/{name}.xml"), passage));
    }
    named.push_str("<qti-item-body>");
    let question = item("q1", "Mars", None).replace("<qti-item-body>", &named);
    resources.push((ITEM_TYPE, ITEM.to_owned(), question));
    let (_, question) = import(client, &package(&resources)).await;
    let identifiers: Vec<String> = (1..=101).map(|number| format!("set{number}")).collect();
    let (root, document) = sections_of_one_item(client, &question, &identifiers).await;
    let created = client
        .create_content(&root, "test.xml", &document, None)
        .await;
    refused_for_its_pins(&created);
}

/// kernel/content-repository#Path too long through a placed section
#[tokio::test]
async fn a_stimulus_is_refused_for_the_longest_of_the_paths_that_lead_to_it() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    // Its path takes 31 bytes more where the item is placed, and 64 more
    // where the section is.
    let path = format!("{}.xml", "m".repeat(976));
    let documents = [
        (path.as_str(), stimulus("moons", "Moons")),
        ("mars.xml", item("mars", "Mars", Some(&path))),
    ];
    let created = client.create_each(&root, documents).await;
    let placed = json!([{ "item": created[1] }]);
    let (root, paths) = create_root(client, &placed).await;
    let set = section("set", "Set", &item_ref("Q1", &paths[0]));
    let set = client.create_each(&root, [("set.xml", set)]).await;
    let placed = json!({ "items": placed, "sections": [{ "section": set[0] }] });
    let root = client.post_json("/v1/roots", &placed, None).await;
    assert_eq!(root.status, StatusCode::CREATED, "{}", root.text());
    let held = root.json();
    let at = |list: &str| {
        let path = held[list][0]["path"].as_str().expect("a path");
        path.to_owned()
    };
    let post = async |members: &str| {
        let document = test("planets", members);
        let root = root.created_id();
        client
            .create_content(&root, "test.xml", &document, None)
            .await
    };
    let (direct, through) = (
        item_ref("Q2", &at("items")),
        section_ref("S", &at("sections")),
    );
    let refused = post(&format!("{direct}{through}")).await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_content")),
        "{}",
        refused.text()
    );
    let errors = refused.json()["errors"].clone();
    let file = at("sections").replace("set.xml", &paths[0]);
    assert_eq!(errors[0]["file"], file, "{errors}");
    assert_eq!(errors.as_array().map(Vec::len), Some(1), "{errors}");
    let stored = post(&direct).await;
    assert_eq!(stored.status, StatusCode::CREATED, "{}", stored.text());
}

/// kernel/content-repository#Document at the path of a placed item
#[tokio::test]
async fn nothing_is_created_at_the_path_of_a_placed_item() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let (_, mars) = import(client, &planet_package("mars", "red")).await;
    let (root, paths) = create_root(client, &json!([{ "item": mars }])).await;
    let [path] = paths.as_slice() else {
        panic!("one item is placed: {paths:?}")
    };
    let (own, other) = (item("mars", "Mars", None), item("venus", "Venus", None));
    for refused in [
        client.create_version(&mars, &root, path, &own, None).await,
        client.create_content(&root, path, &other, None).await,
        client.upload(&root, path, "image/svg+xml", b"", None).await,
    ] {
        assert_path_in_use(&refused);
    }
}

/// Checks that `refused` is the refusal of a path that is in use.
fn assert_path_in_use(refused: &Checked) {
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::CONFLICT, json!("path_in_use")),
        "{}",
        refused.text()
    );
}

/// A test finds what a placed version refers to in the directory of the
/// placement, where a file of the root's own would take its place.
///
/// kernel/content-repository#Stimulus beside a placed item
#[tokio::test]
async fn nothing_is_created_in_the_directory_of_a_placed_item_or_section() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let SectionRoot { root, .. } = root_with_section(client).await;
    let id = root["id"].as_str().expect("the root");
    let passage = stimulus("own", "The blue planet");
    for placed in [&root["items"][0], &root["sections"][0]] {
        let path = placed["path"].as_str().expect("a path");
        let (directory, _) = path.split_once('/').expect("a directory");
        let (beside, image) = (
            format!("{directory}/stimuli/passage.xml"),
            format!("{directory}/{IMAGE}"),
        );
        for refused in [
            client.create_content(id, &beside, &passage, None).await,
            client.upload(id, &image, "image/svg+xml", b"", None).await,
        ] {
            assert_path_in_use(&refused);
        }
    }
    let elsewhere = client
        .create_content(id, "stimuli/passage.xml", &passage, None)
        .await;
    assert_eq!(
        elsewhere.status,
        StatusCode::CREATED,
        "{}",
        elsewhere.text()
    );
}

/// kernel/content-repository#Placed item deleted
#[tokio::test]
async fn a_placed_item_is_deleted_unless_a_test_pins_it_and_its_path_then_holds_nothing() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let (_, mars) = import(client, &planet_package("mars", "red")).await;
    let (_, venus) = import(client, &planet_package("venus", "gold")).await;
    let items = json!([{ "item": mars }, { "item": venus }]);
    let created = post_root(client, &items, Some("planets")).await.json();
    let (root, paths) = create_root(client, &items).await;

    let deleted = client.delete(&format!("/v1/content/{mars}")).await;
    assert_eq!(deleted.status, StatusCode::NO_CONTENT);
    let refused = post_test(client, &root, &paths[..1]).await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_content"))
    );
    let problem = &refused.json()["errors"][0];
    assert_eq!(problem["file"], "test.xml");
    assert!(
        problem["detail"]
            .as_str()
            .is_some_and(|detail| detail.contains("item reference I1")),
        "{problem}"
    );

    let created_test = post_test(client, &root, &paths[1..]).await;
    assert_eq!(pinned(&created_test), [json!([venus, 1])]);
    let refused = client.delete(&format!("/v1/content/{venus}")).await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::CONFLICT, json!("content_in_use"))
    );

    let repeated = post_root(client, &items, Some("planets")).await.json();
    assert_eq!(repeated["id"], created["id"]);
    assert_eq!(
        repeated["items"],
        json!([created["items"][1]]),
        "the item deleted since is left out"
    );
    let other = post_root(client, &json!([{ "item": venus }]), Some("planets")).await;
    assert_eq!(other.code(), json!("idempotency_key_reused"));
}

/// kernel/content-repository#Placed item with a module
#[tokio::test]
async fn an_export_holds_the_modules_of_a_placed_item_where_its_locations_name_them() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let (_, graph) = import(client, &graph_package("graph", "modules/graph")).await;
    let (_, chart) = import(client, &graph_package("chart", "modules/chart")).await;
    let (root, paths) = create_root(client, &json!([{ "item": graph }, { "item": chart }])).await;

    let created = post_test(client, &root, &paths[..1]).await;
    let exported = export(client, &created).await;
    let package = exported_package(&exported);
    for path in ["modules/module_resolution.js", "modules/graph.js"] {
        assert!(package.file(path).is_some(), "the package holds {path}");
    }
    let (other, copy) = imported_elsewhere(&exported).await;
    for (tenant, test) in [(&other, copy), (&tenant, created.created_id())] {
        let delivery = tenant.client.deliver_test(&test).await;
        let attempt = CandidateAttempt::start_through(tenant, &delivery, "candidate-1").await;
        let view = attempt.view().await;
        let module = &view["portable_custom_interactions"][0]["modules"]["graph"];
        let url = module["primary"]["url"].as_str().expect("a module URL");
        assert_eq!(attempt.get(url, &attempt.token).await.text(), MODULE);
    }

    let (root, paths) = create_root(client, &json!([{ "item": graph }, { "item": chart }])).await;
    let document = test(
        "both",
        &[item_ref("I1", &paths[0]), item_ref("I2", &paths[1])].concat(),
    );
    let both = client
        .create_content(&root, "test.xml", &document, None)
        .await;
    assert_eq!(pinned(&both), [json!([graph, 1]), json!([chart, 1])]);
    let refused = export(client, &both).await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_request"))
    );
    let detail = format!(
        "holds the item graph at {} and the item chart at {}, whose roots have different files at modules/module_resolution.js, and a package holds one file at a path",
        paths[0], paths[1]
    );
    assert_eq!(
        refused.json()["errors"],
        json!([{ "field": "/test_version", "detail": detail }])
    );
}

/// A request for an asset of an assembled test looks at none of its items,
/// however many there are, each from a root of its own.
#[tokio::test]
async fn an_asset_of_an_assembled_test_is_found_without_its_items() {
    let mut loads = Vec::new();
    for count in [1, 10] {
        let tenant = Tenant::logging_statements(&SCOPES).await;
        let mut items = Vec::new();
        for n in 0..count {
            let (_, item) = import(
                &tenant.client,
                &planet_package(&format!("planet-{n}"), "red"),
            )
            .await;
            items.push(json!({ "item": item, "version": 1 }));
        }
        let (root, paths) = create_root(&tenant.client, &Value::Array(items)).await;
        let created = post_test(&tenant.client, &root, &paths).await;
        let delivery = tenant.client.deliver_test(&created.created_id()).await;
        let attempt = CandidateAttempt::start_through(&tenant.client, &delivery, CANDIDATE).await;
        let view = attempt.view().await;
        let markup = view["markup"].as_str().expect("the view has markup");
        let image = image_source(markup);
        let first = tenant.client.api.load(image).await;
        assert_eq!(first.status, StatusCode::OK, "{}", first.text());
        let (again, statements) = tenant.statements_of(tenant.client.api.load(image)).await;
        assert_eq!(again.status, StatusCode::OK, "{}", again.text());
        assert!(
            !statements
                .iter()
                .any(|statement| statement.message.contains("test_version_items")),
            "{statements:#?}"
        );
        loads.push(statements);
    }
    assert_constant("asset", &loads[0], &loads[1]);
}
