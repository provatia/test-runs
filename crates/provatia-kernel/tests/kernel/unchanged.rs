//! Importing a package of which the tenant holds some documents already.

use provatia_service_testing::content::{archive, edited, file, files, package_files, unpacked};
use reqwest::StatusCode;
use serde_json::{Value, json};

use crate::support::documents::{
    ITEM_TYPE, SECTION_TYPE, STIMULUS_TYPE, TEST_TYPE, item, item_ref, keyed_item, package,
    section, section_ref, stimulus, test,
};
use crate::support::operations::EVERY_SCOPE;
use crate::support::{CandidateAttempt, Checked, Tenant, TenantClient};

/// A tenant that may read and write content.
async fn content_tenant() -> Tenant {
    Tenant::new(&["content:read", "content:write"]).await
}

/// Imports the package of `files`, returning what the kernel answers.
async fn import(client: &TenantClient, files: &[(String, Vec<u8>)]) -> Value {
    let import = client.import(files).await;
    assert_eq!(import.status, StatusCode::CREATED, "{}", import.text());
    import.json()
}

/// The text of the member `name` of `object`.
fn text<'v>(object: &'v Value, name: &str) -> &'v str {
    object[name].as_str().expect("the member is a text")
}

/// The path of each document of `import` with the number of the version it
/// lists, and whether the import found it unchanged: stimuli, items, sections,
/// and tests.
fn versions(import: &Value) -> Vec<(String, i64, bool)> {
    let unchanged = import["unchanged"]
        .as_array()
        .expect("the import lists what is unchanged");
    ["stimuli", "items", "sections", "tests"]
        .iter()
        .flat_map(|kind| import[kind].as_array().expect("the import lists each kind"))
        .map(|object| {
            assert_eq!(object["root"], import["root"], "{object}");
            (
                text(object, "path").to_owned(),
                object["version"].as_i64().expect("a version has a number"),
                unchanged.contains(&object["id"]),
            )
        })
        .collect()
}

/// `expected` as [`versions`] gives it.
fn listed(expected: &[(&str, i64, bool)]) -> Vec<(String, i64, bool)> {
    expected
        .iter()
        .map(|(path, version, unchanged)| ((*path).to_owned(), *version, *unchanged))
        .collect()
}

/// The files of the package that holds `test` of `import` in `version`.
async fn exported(client: &TenantClient, test: &str, version: i64) -> Vec<(String, Vec<u8>)> {
    package_of(client, &json!({ "test": test, "test_version": version })).await
}

/// The files of the package that the export `body` asks for.
async fn package_of(client: &TenantClient, body: &Value) -> Vec<(String, Vec<u8>)> {
    let exported = client.post_json("/v1/exports", body, None).await;
    assert_eq!(exported.status, StatusCode::OK, "{}", exported.text());
    unpacked(exported.body())
}

/// The bytes of the file at `path` among `files`.
fn bytes_at<'f>(files: &'f [(String, Vec<u8>)], path: &str) -> &'f [u8] {
    let found = files.iter().find(|(name, _)| name == path);
    &found
        .unwrap_or_else(|| panic!("the package holds {path}"))
        .1
}

/// kernel/content-repository#Package imported twice
#[tokio::test]
async fn a_package_imported_twice_stores_no_version() {
    let tenant = content_tenant().await;
    let client = &tenant.client;
    let first = import(client, &files()).await;
    let second = import(client, &files()).await;

    assert_ne!(first["root"], second["root"]);
    let held = [
        ("items/item-1.xml", 1, true),
        ("items/item-2.xml", 1, true),
        ("items/item-3.xml", 1, true),
        ("test.xml", 1, true),
    ];
    assert_eq!(versions(&second), listed(&held));
    assert_eq!(second["restored"], json!([]));
    assert_eq!(first["unchanged"], json!([]));
    assert_eq!(second["items"][0]["id"], first["items"][0]["id"]);
    let document = client
        .root_file(text(&second, "root"), "items/item-1.xml")
        .await;
    assert_eq!(document.body(), file("items/item-1.xml"));
}

/// kernel/content-repository#Re-importing a revised package
#[tokio::test]
async fn a_revised_package_adds_a_version_to_each_document_that_changed() {
    let tenant = content_tenant().await;
    let client = &tenant.client;
    import(client, &files()).await;
    let revised = edited("items/item-2.xml", "title=", r#"data-revised="1" title="#);
    let second = import(client, &revised).await;

    let expected = [
        ("items/item-1.xml", 1, true),
        ("items/item-2.xml", 2, false),
        ("items/item-3.xml", 1, true),
        ("test.xml", 2, false),
    ];
    assert_eq!(versions(&second), listed(&expected));
    let pinned = second["tests"][0]["items"]
        .as_array()
        .expect("the test lists what it pins");
    let pinned: Vec<&Value> = pinned.iter().map(|item| &item["version"]).collect();
    assert_eq!(pinned, [1, 2, 1]);

    let test = text(&second["tests"][0], "id");
    let package = exported(client, test, 2).await;
    let mut names: Vec<&String> = package.iter().map(|(name, _)| name).collect();
    let mut sent: Vec<&String> = revised.iter().map(|(name, _)| name).collect();
    names.sort_unstable();
    sent.sort_unstable();
    assert_eq!(names, sent, "each file once");
    for (path, bytes) in revised.iter().filter(|(path, _)| path != "imsmanifest.xml") {
        assert_eq!(bytes_at(&package, path), bytes, "{path}");
    }
    let manifest = String::from_utf8_lossy(bytes_at(&package, "imsmanifest.xml")).into_owned();
    assert!(manifest.contains(r#"identifier="item-1""#), "{manifest}");
}

/// kernel/content-repository#Picture that changed beneath the same document
/// kernel/content-repository#Export of a test whose picture changed
#[tokio::test]
async fn a_document_whose_files_changed_gains_a_version() {
    let red = br#"<svg xmlns="http://www.w3.org/2000/svg" width="9" height="9"><rect width="9" height="9" fill="red"/></svg>"#;
    for (path, expected) in [
        // The image of the first item alone.
        ("images/mars.png", [2, 1, 1, 2]),
        // The stylesheet of the three items loads it.
        ("images/starfield.png", [2, 2, 2, 2]),
        ("styles/planets.css", [2, 2, 2, 2]),
    ] {
        let tenant = content_tenant().await;
        let client = &tenant.client;
        import(client, &files()).await;
        let mut changed = files();
        for (_, bytes) in changed.iter_mut().filter(|(name, _)| name == path) {
            if path.starts_with("styles/") {
                bytes.extend_from_slice(b"\np { color: teal }\n");
            } else {
                *bytes = red.to_vec();
            }
        }
        let second = import(client, &changed).await;
        let numbers: Vec<i64> = versions(&second).iter().map(|found| found.1).collect();
        assert_eq!(numbers, expected, "{path}");

        let of_test = json!({ "test": second["tests"][0]["id"], "test_version": 2 });
        let items = second["items"].as_array().expect("the items").iter();
        let items: Vec<Value> = items
            .map(|item| json!({ "item": item["id"], "version": item["version"] }))
            .collect();
        for body in [of_test, json!({ "items": items })] {
            let package = package_of(client, &body).await;
            let sent = changed
                .iter()
                .filter(|(path, _)| !["imsmanifest.xml", "test.xml"].contains(&path.as_str()));
            for (path, bytes) in sent {
                assert_eq!(bytes_at(&package, path), bytes, "{path} of the import");
            }
        }
    }
}

/// kernel/content-repository#File that a module may load changed
#[tokio::test]
async fn an_item_with_a_module_gains_a_version_where_any_file_changed() {
    let tenant = content_tenant().await;
    let client = &tenant.client;
    let mut moons = package_files("moons");
    let other = item("other", "Other", None);
    let added = [
        ("items/other.xml", ITEM_TYPE, other.as_str()),
        ("data/moons.json", "webcontent", "[2]"),
    ];
    let declared = added
        .iter()
        .map(|(path, of, _)| {
            format!(r#"<resource identifier="{}" type="{of}" href="{path}"><file href="{path}"/></resource>"#, path.replace('/', "-"))
        })
        .collect::<Vec<String>>()
        .concat();
    for (_, manifest) in moons
        .iter_mut()
        .filter(|(name, _)| name == "imsmanifest.xml")
    {
        let text = String::from_utf8_lossy(manifest);
        *manifest = text
            .replace("</resources>", &format!("{declared}</resources>"))
            .into_bytes();
    }
    moons.extend(added.map(|(path, _, text)| (path.to_owned(), text.as_bytes().to_vec())));
    import(client, &moons).await;
    let again = import(client, &moons).await;
    assert!(versions(&again).iter().all(|(_, _, unchanged)| *unchanged));

    let mut changed = moons;
    for (_, bytes) in changed
        .iter_mut()
        .filter(|(name, _)| name == "data/moons.json")
    {
        *bytes = b"[2, 95]".to_vec();
    }
    let third = import(client, &changed).await;
    assert_eq!(
        versions(&third),
        listed(&[
            ("items/moons.xml", 2, false),
            ("items/other.xml", 1, true),
            ("test.xml", 2, false)
        ])
    );
}

/// kernel/content-repository#Passage that changed beneath the same question
#[tokio::test]
async fn an_item_and_a_section_gain_a_version_with_what_they_refer_to() {
    let tenant = content_tenant().await;
    let client = &tenant.client;
    let of = |title: &str| {
        package(&[
            (
                STIMULUS_TYPE,
                "p.xml".to_owned(),
                stimulus("passage", title),
            ),
            (
                ITEM_TYPE,
                "about.xml".to_owned(),
                item("about", "About it", Some("p.xml")),
            ),
            (
                ITEM_TYPE,
                "other.xml".to_owned(),
                item("other", "Other", None),
            ),
            (
                SECTION_TYPE,
                "inner.xml".to_owned(),
                section("inner", "Inner", &item_ref("I1", "about.xml")),
            ),
            (
                SECTION_TYPE,
                "outer.xml".to_owned(),
                section("outer", "Outer", &section_ref("N1", "inner.xml")),
            ),
            (
                SECTION_TYPE,
                "second.xml".to_owned(),
                section("second", "Second", &item_ref("I2", "other.xml")),
            ),
            (
                TEST_TYPE,
                "test.xml".to_owned(),
                test(
                    "whole",
                    &(section_ref("A", "outer.xml") + &section_ref("B", "second.xml")),
                ),
            ),
        ])
    };
    import(client, &of("Mars")).await;
    let again = import(client, &of("Mars")).await;
    assert!(
        versions(&again).iter().all(|(_, _, unchanged)| *unchanged),
        "{again}"
    );

    let changed = of("Mars, revised");
    let second = import(client, &changed).await;
    let expected = [
        ("p.xml", 2, false),
        ("about.xml", 2, false),
        ("other.xml", 1, true),
        ("inner.xml", 2, false),
        ("outer.xml", 2, false),
        ("second.xml", 1, true),
        ("test.xml", 2, false),
    ];
    assert_eq!(versions(&second), listed(&expected));

    let package = exported(client, text(&second["tests"][0], "id"), 2).await;
    for (path, bytes) in changed.iter().filter(|(path, _)| path != "imsmanifest.xml") {
        assert_eq!(bytes_at(&package, path), bytes, "{path}");
    }
}

/// kernel/content-repository#Test that pins an earlier version
#[tokio::test]
async fn a_test_gains_a_version_where_its_latest_pins_an_earlier_question() {
    let tenant = content_tenant().await;
    let client = &tenant.client;
    let of = |key: &str| {
        package(&[
            (ITEM_TYPE, "red.xml".to_owned(), keyed_item("red", key, "")),
            (
                TEST_TYPE,
                "test.xml".to_owned(),
                test("planets", &item_ref("I1", "red.xml")),
            ),
        ])
    };
    let first = import(client, &of("ChoiceA")).await;
    let mended = client
        .create_version(
            text(&first["items"][0], "id"),
            text(&first, "root"),
            "red.xml",
            &keyed_item("red", "ChoiceB", ""),
            None,
        )
        .await;
    assert_eq!(mended.status, StatusCode::CREATED, "{}", mended.text());

    let second = import(client, &of("ChoiceB")).await;
    assert_eq!(
        versions(&second),
        listed(&[("red.xml", 2, true), ("test.xml", 2, false)])
    );
    assert_eq!(second["tests"][0]["items"][0]["version"], 2);
}

/// kernel/content-repository#Package that brings an earlier document back
#[tokio::test]
async fn an_import_names_each_document_it_brings_back() {
    let tenant = content_tenant().await;
    let client = &tenant.client;
    let of = |key: &str| package(&[(ITEM_TYPE, "red.xml".to_owned(), keyed_item("red", key, ""))]);
    import(client, &of("ChoiceA")).await;
    import(client, &of("ChoiceB")).await;
    let request = || {
        client
            .request(reqwest::Method::POST, "/v1/packages")
            .header("content-type", "application/zip")
            .header("idempotency-key", "the-old-key")
            .body(archive(&of("ChoiceA")))
    };
    let third = client.send(request()).await.json();
    assert_eq!(versions(&third), listed(&[("red.xml", 3, false)]));
    let item = &third["items"][0]["id"];
    assert_eq!(
        third["restored"],
        json!([{ "content": item, "version": 1 }])
    );

    import(client, &of("ChoiceB")).await;
    let repeated = client.send(request()).await.json();
    assert_eq!(repeated, third, "a repeat says what the first did");
}

/// kernel/content-repository#Export of the tenant imported again
#[tokio::test]
async fn an_export_imported_where_it_came_from_stores_no_version() {
    let tenant = content_tenant().await;
    let client = &tenant.client;
    let mut placed = Vec::new();
    for name in ["earth", "mars"] {
        let root = client.create_root().await;
        let created = client
            .create_content(&root, "question.xml", &item(name, name, None), None)
            .await;
        placed.push(json!({ "item": created.created_id() }));
    }
    let root = client
        .post_json("/v1/roots", &json!({ "items": placed }), None)
        .await;
    let references: String = root.json()["items"]
        .as_array()
        .expect("the root lists what it holds")
        .iter()
        .zip(["I1", "I2"])
        .map(|(item, reference)| item_ref(reference, text(item, "path")))
        .collect();
    let created = client
        .create_content(
            &root.created_id(),
            "test.xml",
            &test("assembled", &references),
            None,
        )
        .await;
    let package = exported(client, &created.created_id(), 1).await;

    let again = import(client, &package).await;
    let numbers: Vec<(i64, bool)> = versions(&again).iter().map(|it| (it.1, it.2)).collect();
    assert_eq!(numbers, [(1, true); 3], "{again}");
}

/// kernel/content-repository#Unchanged question revised after the import
#[tokio::test]
async fn a_path_of_an_unchanged_document_takes_its_next_version() {
    let tenant = content_tenant().await;
    let client = &tenant.client;
    import(client, &files()).await;
    let second = import(client, &files()).await;
    let root = text(&second, "root");
    let red = &second["items"][0];
    let path = text(red, "path");
    let revised = item("red-planet", "The red planet, revised", None);
    let stored = client
        .create_version(text(red, "id"), root, path, &revised, None)
        .await;
    assert_eq!(stored.status, StatusCode::CREATED, "{}", stored.text());

    let members = item_ref("I1", path) + &item_ref("I2", "items/item-2.xml");
    let test = client
        .create_content(root, "two.xml", &test("two", &members), None)
        .await;
    assert_eq!(test.status, StatusCode::CREATED, "{}", test.text());
    let pinned: Vec<i64> = test.json()["items"]
        .as_array()
        .expect("the test lists what it pins")
        .iter()
        .map(|item| item["version"].as_i64().expect("a number"))
        .collect();
    assert_eq!(pinned, [2, 1], "the version stored there, and the one held");
}

/// kernel/content-repository#Section of an import placed in a root
#[tokio::test]
async fn a_placed_section_brings_the_unchanged_questions_of_its_import() {
    let tenant = content_tenant().await;
    let client = &tenant.client;
    let picture = r#"<svg xmlns="http://www.w3.org/2000/svg" width="9" height="9"/>"#;
    let shown = r#"<qti-item-body><p><img src="../images/red.svg" alt="Red"/></p>"#;
    let red = item("red", "Red", None).replace("<qti-item-body>", shown);
    let of = |title: &str| {
        package(&[
            (ITEM_TYPE, "q/red.xml".to_owned(), red.clone()),
            (
                "webcontent",
                "images/red.svg".to_owned(),
                picture.to_owned(),
            ),
            (
                SECTION_TYPE,
                "set.xml".to_owned(),
                section("set", title, &item_ref("I1", "q/red.xml")),
            ),
        ])
    };
    let first = import(client, &of("A set")).await;
    let second = import(client, &of("A set, revised")).await;
    assert_eq!(
        versions(&second),
        listed(&[("q/red.xml", 1, true), ("set.xml", 2, false)])
    );
    // The set by itself, and beside the question that it holds.
    let [set, red] = ["sections", "items"].map(|kind| second[kind][0]["id"].clone());
    assert_eq!(red, first["items"][0]["id"]);
    for (name, items) in [("alone", json!([])), ("beside", json!([{ "item": red }]))] {
        let placed = json!({ "sections": [{ "section": set }], "items": items });
        let root = client.post_json("/v1/roots", &placed, None).await;
        assert_eq!(root.status, StatusCode::CREATED, "{}", root.text());
        let holds = root.json();
        let mut members = section_ref("S", text(&holds["sections"][0], "path"));
        for item in holds["items"].as_array().expect("the items placed") {
            members += &item_ref("I2", text(item, "path"));
        }
        let created = client
            .create_content(&root.created_id(), "test.xml", &test(name, &members), None)
            .await;
        assert_eq!(created.status, StatusCode::CREATED, "{}", created.text());
        let package = exported(client, &created.created_id(), 1).await;
        let questions: Vec<&str> = package
            .iter()
            .filter_map(|(path, _)| path.strip_suffix("q/red.xml"))
            .collect();
        assert_eq!(questions.len(), 1, "{name}: the question once");
        let shown = format!("{}images/red.svg", questions[0]);
        assert_eq!(bytes_at(&package, &shown), picture.as_bytes(), "{name}");
        let other = content_tenant().await;
        import(&other.client, &package).await;
    }
}

/// The questions `one` and `two`, titled as `titles` says, below `directory`
/// of a package, with the passage that both are about, and a test of them.
fn about_one_passage(directory: &str, titles: [&str; 2]) -> Vec<(String, Vec<u8>)> {
    let at = |name: &str| format!("{directory}{name}");
    let [one, two] = titles;
    package(&[
        (STIMULUS_TYPE, at("p.xml"), stimulus("passage", "Moons")),
        (ITEM_TYPE, at("one.xml"), item("one", one, Some("p.xml"))),
        (ITEM_TYPE, at("two.xml"), item("two", two, Some("p.xml"))),
        (
            TEST_TYPE,
            "test.xml".to_owned(),
            test(
                "moons",
                &(item_ref("I1", &at("two.xml")) + &item_ref("I2", &at("one.xml"))),
            ),
        ),
    ])
}

/// kernel/content-repository#Changed question of an unchanged passage
#[tokio::test]
async fn a_candidate_reads_the_unchanged_passage_of_a_changed_question() {
    for directory in ["", "again/"] {
        let tenant = Tenant::new(&EVERY_SCOPE).await;
        import(&tenant.client, &about_one_passage("", ["One", "Two"])).await;
        let revised = about_one_passage(directory, ["One", "Two, revised"]);
        let attempt = CandidateAttempt::start_of(tenant, &revised).await;
        let view = attempt.view().await;
        assert_eq!(view["item"], "I1", "the question revised");
        let passage = view["stimuli"][0]["markup"].as_str();
        assert!(
            passage.is_some_and(|markup| markup.contains("Mars has two moons")),
            "{directory}: {view}"
        );
    }
}

/// kernel/content-repository#Export of questions that share a passage
#[tokio::test]
async fn an_export_holds_a_passage_once_for_the_questions_of_two_imports() {
    for directory in ["", "again/"] {
        let tenant = content_tenant().await;
        let client = &tenant.client;
        import(client, &about_one_passage("", ["One", "Two"])).await;
        let revised = about_one_passage(directory, ["One", "Two, revised"]);
        let second = import(client, &revised).await;
        let numbers: Vec<(i64, bool)> = versions(&second).iter().map(|it| (it.1, it.2)).collect();
        // The passage, the questions, and the test.
        assert_eq!(numbers, [(1, true), (1, true), (2, false), (2, false)]);
        let [one, two] = [0, 1].map(|index| text(&second["items"][index], "id").to_owned());

        let items = json!([{ "item": one }, { "item": two }]);
        let root = client
            .post_json("/v1/roots", &json!({ "items": items }), None)
            .await;
        let placed = root.json();
        let references = item_ref("I1", text(&placed["items"][0], "path"))
            + &item_ref("I2", text(&placed["items"][1], "path"));
        let created = client
            .create_content(
                &root.created_id(),
                "test.xml",
                &test("assembled", &references),
                None,
            )
            .await;
        assert_eq!(created.status, StatusCode::CREATED, "{}", created.text());
        let of_test = json!({ "test": created.created_id(), "test_version": 1 });
        let of_items =
            json!({ "items": [{ "item": one, "version": 1 }, { "item": two, "version": 2 }] });
        for body in [of_test, of_items] {
            let package = package_of(client, &body).await;
            let passages = package.iter().filter(|(path, _)| path.ends_with("p.xml"));
            assert_eq!(passages.count(), 1, "{directory}: {body}");
            let other = content_tenant().await;
            let taken = import(&other.client, &package).await;
            assert_eq!(taken["stimuli"].as_array().map(Vec::len), Some(1));
            assert_eq!(taken["items"].as_array().map(Vec::len), Some(2));
        }
    }
}

/// Stores two versions of the passage of [`about_one_passage`] at the path at
/// which `import` holds it, the second with `sentence`, and both with a picture.
async fn revise_passage(client: &TenantClient, import: &Value, sentence: &str) {
    let passage = &import["stimuli"][0];
    let root = text(import, "root");
    let picture = r#"<svg xmlns="http://www.w3.org/2000/svg" width="9" height="9"/>"#;
    let path = text(passage, "path").replace("p.xml", "moon.svg");
    let stored = client
        .upload(root, &path, "image/svg+xml", picture.as_bytes(), None)
        .await;
    assert_eq!(stored.status, StatusCode::CREATED, "{}", stored.text());
    let (passage, path) = (text(passage, "id"), text(passage, "path"));
    for sentence in ["Mars has a moon.", sentence] {
        let shown = format!(r#"{sentence} <img src="moon.svg" alt="A moon"/>"#);
        let revised =
            stimulus("passage", "Moons").replace("Mars has two moons, Phobos and Deimos.", &shown);
        let stored = client
            .create_version(passage, root, path, &revised, None)
            .await;
        assert_eq!(stored.status, StatusCode::CREATED, "{}", stored.text());
    }
}

/// The answer to creating the test `name`, in the root of `holder`, an import
/// or a root of placements, of its second item and then its first.
async fn create_test_of(client: &TenantClient, holder: &Value, name: &str) -> Checked {
    let root = holder["root"]
        .as_str()
        .unwrap_or_else(|| text(holder, "id"));
    let [one, two] = [0, 1].map(|index| text(&holder["items"][index], "path"));
    let members = item_ref("I1", two) + &item_ref("I2", one);
    let path = format!("{name}.xml");
    client
        .create_content(root, &path, &test(name, &members), None)
        .await
}

/// The sentence about the moons of Mars that the passage of the item has which
/// `attempt` is at.
async fn passage_read(attempt: &CandidateAttempt) -> String {
    let view = attempt.view().await;
    let markup = text(&view["stimuli"][0], "markup");
    let (_, sentence) = markup.split_once("Mars has ").expect("the passage");
    sentence
        .split_inclusive('.')
        .next()
        .unwrap_or("")
        .to_owned()
}

/// kernel/content-repository#Unchanged passage revised after the import
#[tokio::test]
async fn a_candidate_reads_the_revision_of_a_passage_that_an_import_found_unchanged() {
    for directory in ["", "again/"] {
        let tenant = Tenant::new(&EVERY_SCOPE).await;
        let first = import(&tenant.client, &about_one_passage("", ["One", "Two"])).await;
        let revised = about_one_passage(directory, ["One", "Two, revised"]);
        import(&tenant.client, &revised).await;
        let third = import(&tenant.client, &revised).await;
        assert!(versions(&third).iter().all(|(_, _, unchanged)| *unchanged));
        revise_passage(&tenant.client, &first, "Mars has moons.").await;
        let attempt = CandidateAttempt::start_of_test(tenant, async |tenant| {
            let test = create_test_of(&tenant.client, &third, "now").await;
            let test = test.created_id();
            let later = format!("/v1/content/{test}/versions/1/superseded-content");
            let later = tenant.client.get(&later).await;
            assert_eq!(later.json()["data"], json!([]), "{directory}");
            test
        })
        .await;
        for item in ["I1", "I2"] {
            assert_eq!(passage_read(&attempt).await, "moons.", "{directory} {item}");
            attempt.move_from(item, "next").await;
        }
    }
}

/// kernel/content-repository#Passage revised in the roots of both imports
#[tokio::test]
async fn a_candidate_reads_with_each_question_the_passage_stored_beside_it() {
    for (titles, read) in [
        (["One", "Two, revised"], ["a pair of moons.", "moons."]),
        (["One, revised", "Two"], ["moons.", "a pair of moons."]),
    ] {
        let tenant = Tenant::new(&EVERY_SCOPE).await;
        let first = import(&tenant.client, &about_one_passage("", ["One", "Two"])).await;
        let second = import(&tenant.client, &about_one_passage("", titles)).await;
        revise_passage(&tenant.client, &second, "Mars has a pair of moons.").await;
        revise_passage(&tenant.client, &first, "Mars has moons.").await;
        let attempt = CandidateAttempt::start_of_test(tenant, async |tenant| {
            let items = [0, 1].map(|index| json!({ "item": second["items"][index]["id"] }));
            let root = json!({ "items": items });
            let root = tenant.client.post_json("/v1/roots", &root, None).await;
            let test = create_test_of(&tenant.client, &root.json(), "now").await;
            test.created_id()
        })
        .await;
        for (item, sentence) in ["I1", "I2"].into_iter().zip(read) {
            assert_eq!(passage_read(&attempt).await, sentence, "{titles:?} {item}");
            attempt.move_from(item, "next").await;
        }
    }
}

/// kernel/content-repository#Path that leads to two versions
#[tokio::test]
async fn a_test_whose_questions_find_two_passages_at_one_path_is_refused() {
    for (titles, unchanged) in [(["One", "Two, revised"], 0), (["One, revised", "Two"], 1)] {
        let tenant = Tenant::new(&EVERY_SCOPE).await;
        let client = &tenant.client;
        import(client, &about_one_passage("", ["One", "Two"])).await;
        let second = import(client, &about_one_passage("", titles)).await;
        revise_passage(client, &second, "Mars has a pair of moons.").await;
        let refused = create_test_of(client, &second, "now").await;
        assert_eq!(
            refused.status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{}",
            refused.text()
        );
        let refused = refused.json();
        assert_eq!(refused["code"], "invalid_content");
        assert_eq!(refused["errors"][0]["file"], "p.xml", "{refused}");
        assert_eq!(refused["errors"].as_array().map(Vec::len), Some(1));

        let question = &second["items"][unchanged];
        let (root, path) = (text(&second, "root"), text(question, "path"));
        let document = client.root_file(root, path).await;
        let stored = client
            .create_version(text(question, "id"), root, path, document.text(), None)
            .await;
        assert_eq!(stored.status, StatusCode::CREATED, "{}", stored.text());
        let attempt = CandidateAttempt::start_of_test(tenant, async |tenant| {
            let test = create_test_of(&tenant.client, &second, "now").await;
            test.created_id()
        })
        .await;
        for item in ["I1", "I2"] {
            let read = passage_read(&attempt).await;
            assert_eq!(read, "a pair of moons.", "{titles:?} {item}");
            attempt.move_from(item, "next").await;
        }
    }
}

/// kernel/content-repository#Section that leads to an earlier version of a question
#[tokio::test]
async fn a_test_that_leads_to_two_versions_of_a_question_is_refused() {
    let tenant = content_tenant().await;
    let client = &tenant.client;
    let red = |title: &str| item("red", title, None);
    let set = section("set", "A set", &item_ref("I1", "red.xml"));
    let files = package(&[
        (ITEM_TYPE, "red.xml".to_owned(), red("Red")),
        (SECTION_TYPE, "set.xml".to_owned(), set),
    ]);
    import(client, &files).await;
    let again = import(client, &files).await;
    let (question, root) = (text(&again["items"][0], "id"), text(&again, "root"));
    let stored = client
        .create_version(question, root, "red.xml", &red("Redder"), None)
        .await;
    assert_eq!(stored.status, StatusCode::CREATED, "{}", stored.text());
    let members = section_ref("S2", "set.xml") + &item_ref("I2", "red.xml");
    let refused = client
        .create_content(root, "now.xml", &test("now", &members), None)
        .await;
    assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY);
    let refused = refused.json();
    assert_eq!(refused["code"], "invalid_content");
    assert_eq!(refused["errors"][0]["file"], "red.xml", "{refused}");
    assert_eq!(refused["errors"].as_array().map(Vec::len), Some(1));
}

/// kernel/content-repository#Passage revised after a test was delivered
#[tokio::test]
async fn a_candidate_reads_the_passage_that_the_test_delivered_pins() {
    let tenant = Tenant::new(&EVERY_SCOPE).await;
    let first = import(&tenant.client, &about_one_passage("", ["One", "Two"])).await;
    let revised = about_one_passage("", ["One", "Two, revised"]);
    let second = import(&tenant.client, &revised).await;
    let not_begun = create_test_of(&tenant.client, &second, "now").await;
    let not_begun = tenant.client.deliver_test(&not_begun.created_id()).await;
    let begun = CandidateAttempt::start_of(tenant, &revised).await;
    begun.view().await;
    for import in [&first, &second] {
        revise_passage(&begun.tenant.client, import, "Mars has moons.").await;
    }

    let later = CandidateAttempt::start_through(begun.tenant.clone(), &not_begun, "late").await;
    for attempt in [&begun, &later] {
        for item in ["I1", "I2"] {
            let read = passage_read(attempt).await;
            assert_eq!(read, "two moons, Phobos and Deimos.", "{item}");
            attempt.move_from(item, "next").await;
        }
    }
}

/// kernel/content-repository#Package from before the revision of a passage
#[tokio::test]
async fn an_import_after_the_revision_of_a_passage_brings_its_own() {
    let tenant = Tenant::new(&EVERY_SCOPE).await;
    let client = &tenant.client;
    let revised = about_one_passage("", ["One", "Two, revised"]);
    let first = import(client, &about_one_passage("", ["One", "Two"])).await;
    import(client, &revised).await;
    revise_passage(client, &first, "Mars has moons.").await;

    let last = import(client, &revised).await;
    let expected = [
        ("p.xml", 4, false),
        ("one.xml", 2, false),
        ("two.xml", 3, false),
        ("test.xml", 3, false),
    ];
    assert_eq!(versions(&last), listed(&expected));
    let passage = &last["stimuli"][0]["id"];
    assert_eq!(
        last["restored"],
        json!([{ "content": passage, "version": 1 }])
    );
    let attempt = CandidateAttempt::start_of_test(tenant, async |tenant| {
        let test = create_test_of(&tenant.client, &last, "now").await;
        test.created_id()
    })
    .await;
    let read = passage_read(&attempt).await;
    assert_eq!(read, "two moons, Phobos and Deimos.");
}

/// kernel/content-repository#Export of a passage revised after an import found it unchanged
#[tokio::test]
async fn an_export_holds_the_revision_of_a_passage_with_its_picture() {
    for directory in ["", "again/"] {
        let tenant = content_tenant().await;
        let client = &tenant.client;
        let first = import(client, &about_one_passage("", ["One", "Two"])).await;
        let revised = about_one_passage(directory, ["One", "Two, revised"]);
        let second = import(client, &revised).await;
        revise_passage(client, &first, "Mars has moons.").await;

        let [one, two] = [0, 1].map(|index| text(&second["items"][index], "id"));
        let items = json!({ "items": [{ "item": two }, { "item": one }] });
        let root = client.post_json("/v1/roots", &items, None).await;
        let assembled = create_test_of(client, &root.json(), "assembled").await;
        let assembled = assembled.created_id();
        let of_second = create_test_of(client, &second, "now").await.created_id();
        let of_test = |test: &str| json!({ "test": test, "test_version": 1 });
        let alone = json!({ "items": [{ "item": two, "version": 2 }] });
        for (body, count) in [
            (of_test(&assembled), 2),
            (of_test(&of_second), 2),
            (alone, 1),
        ] {
            let package = package_of(client, &body).await;
            let passages: Vec<&str> = package
                .iter()
                .filter_map(|(path, _)| path.strip_suffix("p.xml"))
                .collect();
            assert_eq!(passages.len(), 1, "{directory}: {body}");
            let passage = bytes_at(&package, &format!("{}p.xml", passages[0]));
            assert!(String::from_utf8_lossy(passage).contains("Mars has moons."));
            bytes_at(&package, &format!("{}moon.svg", passages[0]));
            let other = content_tenant().await;
            let taken = import(&other.client, &package).await;
            assert_eq!(taken["items"].as_array().map(Vec::len), Some(count));
        }
    }
}

/// kernel/content-repository#Export of a passage revised with another picture than its question's
#[tokio::test]
async fn an_export_of_two_pictures_at_one_path_is_refused_naming_it() {
    let tenant = content_tenant().await;
    let client = &tenant.client;
    let first = import(client, &about_one_passage("", ["One", "Two"])).await;
    let shown = r#"<qti-item-body><p><img src="moon.svg" alt="A moon"/></p>"#;
    let two = item("two", "Two", Some("p.xml")).replace("<qti-item-body>", shown);
    let picture = r#"<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"/>"#;
    let with_picture = package(&[
        (
            STIMULUS_TYPE,
            "p.xml".to_owned(),
            stimulus("passage", "Moons"),
        ),
        (
            ITEM_TYPE,
            "one.xml".to_owned(),
            item("one", "One", Some("p.xml")),
        ),
        (ITEM_TYPE, "two.xml".to_owned(), two),
        ("webcontent", "moon.svg".to_owned(), picture.to_owned()),
    ]);
    let second = import(client, &with_picture).await;
    revise_passage(client, &first, "Mars has moons.").await;

    let test = create_test_of(client, &second, "now").await.created_id();
    let asked = json!({ "test": test, "test_version": 1 });
    let refused = client.post_json("/v1/exports", &asked, None).await;
    assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(refused.text().contains("moon.svg"), "{}", refused.text());
}
