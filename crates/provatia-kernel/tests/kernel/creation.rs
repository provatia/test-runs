//! Creating a content object of each kind from a QTI document at a path of a
//! root, storing its next versions, reading each back, and what either
//! request refuses.

use std::sync::LazyLock;

use provatia_service_testing::wait_for_locks;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::support::documents::{QTI, item, item_of, item_ref, section, stimulus, test};
use crate::support::{Tenant, TenantClient, lock_table};

/// The scopes of the credential of each test.
const SCOPES: [&str; 2] = ["content:read", "content:write"];

/// The first item of the planets package.
static RED_PLANET: LazyLock<String> = LazyLock::new(|| {
    String::from_utf8(provatia_service_testing::content::file("items/item-1.xml"))
        .expect("the item is UTF-8")
});

/// A document of a kind with the QTI identifier `planets` and the title it is
/// given, whose reference, if the kind has any, is to `items/q1.xml`.
type Planets = fn(&str) -> String;

/// Each kind of content, with the prefix of its identifiers.
const KINDS: [(&str, &str, Planets); 4] = [
    ("item", "itm_", |title| {
        item("planets", title, None).replace(
            "Which planet is known as the red planet?",
            "<p>Choose <em>one</em>.</p>",
        )
    }),
    ("test", "tst_", planets_test),
    ("section", "sec_", |title| {
        section("planets", title, &item_ref("I1", "items/q1.xml"))
    }),
    ("stimulus", "stm_", |title| stimulus("planets", title)),
];

/// A test with the QTI identifier `planets` and the title `title`, whose item
/// reference is to `items/q1.xml`.
fn planets_test(title: &str) -> String {
    let titled = format!(r#"title="{title}""#);
    test("planets", &item_ref("I1", "items/q1.xml")).replacen(r#"title="Planets""#, &titled, 1)
}

/// Creates the item that the tests and sections of [`KINDS`] refer to in
/// `root`.
async fn create_q1(client: &TenantClient, root: &str) {
    let q1 = item("q1", "Red planet", None);
    let created = client.create_content(root, "items/q1.xml", &q1, None).await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.text());
}

/// Objects of different kinds may have one QTI identifier, so each kind is
/// created in the same root.
///
/// kernel/content-repository#Valid item
/// kernel/content-repository#Retrieving a stored item
/// kernel/content-repository#Updating an item
#[tokio::test]
async fn a_document_of_each_kind_is_stored_versioned_and_returned_as_submitted() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    create_q1(client, &root).await;
    for (kind, prefix, document) in KINDS {
        let path = format!("{kind}.xml");
        let (first, second) = (document("Planets"), document("The planets"));

        let created = client.create_content(&root, &path, &first, None).await;
        let id = created.created_id();
        assert!(id.starts_with(prefix), "{id}");
        let object = format!("/v1/content/{id}");
        assert_eq!(created.header("location"), object);
        let created = created.json();
        for (member, expected) in [
            ("kind", json!(kind)),
            ("qti_identifier", json!("planets")),
            ("title", json!("Planets")),
            ("version", json!(1)),
            ("root", json!(root)),
            ("path", json!(path)),
        ] {
            assert_eq!(created[member], expected, "{member} of {created}");
        }

        let updated = client
            .create_version(&id, &root, &path, &second, None)
            .await;
        assert_eq!(updated.status, StatusCode::CREATED, "{}", updated.text());
        assert_eq!(updated.header("location"), object);
        let updated = updated.json();
        assert_eq!(
            [
                &updated["version"],
                &updated["title"],
                &updated["created_at"]
            ],
            [&json!(2), &json!("The planets"), &created["created_at"]]
        );
        assert_eq!(client.get(&object).await.json(), updated);
        let earlier = client.get(&format!("{object}?version=1")).await;
        assert_eq!(earlier.json(), created);

        for (version, submitted) in [(1, &first), (2, &second)] {
            let read = client.get(&format!("{object}/versions/{version}")).await;
            assert_eq!(
                (read.content_type(), read.text()),
                ("application/xml", submitted.as_str())
            );
        }
        let absent = client.get(&format!("{object}/versions/3")).await;
        assert_eq!(
            (absent.status, absent.code()),
            (StatusCode::NOT_FOUND, json!("not_found"))
        );
    }
}

/// kernel/content-repository#QTI identifier in use
/// kernel/content-repository#Path held by another item
/// kernel/content-repository#Document of no kind
/// kernel/content-repository#Version of another QTI identifier
/// kernel/content-repository#Version of another kind
#[tokio::test]
async fn a_document_that_its_place_or_its_object_does_not_admit_is_refused_and_not_stored() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    let mars = item("mars", "Mars", None);
    let stored = client.create_content(&root, "mars.xml", &mars, None).await;
    let stored = stored.created_id();
    let venus = item("venus", "Venus", None);
    let other = client
        .create_content(&root, "venus.xml", &venus, None)
        .await;
    assert_eq!(other.status, StatusCode::CREATED, "{}", other.text());
    let before = client.content().await;

    let declaration = format!(
        r#"<qti-outcome-declaration xmlns="{QTI}" identifier="mars" cardinality="single"/>"#
    );
    let of_no_kind = "the root element is qti-outcome-declaration; expected qti-assessment-item, \
                      qti-assessment-test, qti-assessment-section, or qti-assessment-stimulus";
    let refused = |status: StatusCode, code: &'static str| (status, json!(code));
    let conflict = |code| refused(StatusCode::CONFLICT, code);
    let invalid = || refused(StatusCode::UNPROCESSABLE_ENTITY, "invalid_content");
    let absent = "itm_01m92px12tetsrnqd61a3davm3";
    for (of, path, document, expected, says) in [
        (
            None,
            "mars.xml",
            item("earth", "Earth", None),
            conflict("path_in_use"),
            "mars.xml",
        ),
        (
            None,
            "copy.xml",
            mars.clone(),
            conflict("qti_identifier_in_use"),
            "mars",
        ),
        (None, "new.xml", declaration, invalid(), of_no_kind),
        (
            Some(stored.as_str()),
            "venus.xml",
            mars.clone(),
            conflict("path_in_use"),
            "venus.xml",
        ),
        (
            Some(&stored),
            "mars.xml",
            venus,
            invalid(),
            "the document is of the item venus",
        ),
        (
            Some(&stored),
            "mars.xml",
            stimulus("mars", "Mars"),
            invalid(),
            "the document is of the stimulus mars",
        ),
        (
            Some(absent),
            "mars.xml",
            mars,
            refused(StatusCode::NOT_FOUND, "not_found"),
            absent,
        ),
    ] {
        let answer = match of {
            None => client.create_content(&root, path, &document, None).await,
            Some(id) => {
                client
                    .create_version(id, &root, path, &document, None)
                    .await
            }
        };
        assert_eq!(
            (answer.status, answer.code()),
            expected,
            "{}",
            answer.text()
        );
        assert!(answer.text().contains(says), "{says}: {}", answer.text());
    }
    assert_eq!(client.content().await, before);
}

/// kernel/content-repository#Item created without a path
/// kernel/content-repository#Item at the path of the manifest
#[tokio::test]
async fn a_document_placed_nowhere_or_outside_its_root_is_refused_naming_what_is_wrong() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    for (place, field) in [
        (vec![("root", root.as_str())], "path"),
        (vec![("root", &root), ("path", "../item.xml")], "path"),
        (vec![("root", &root), ("path", "items/./item.xml")], "path"),
        (vec![("root", &root), ("path", "imsmanifest.xml")], "path"),
        (
            vec![
                ("root", "tst_00000000000000000000000000"),
                ("path", "item.xml"),
            ],
            "root",
        ),
        (
            vec![
                ("root", "rot_00000000000000000000000000"),
                ("path", "item.xml"),
            ],
            "root",
        ),
    ] {
        let request = client
            .request(Method::POST, "/v1/content")
            .query(&place)
            .header("content-type", "application/xml")
            .body(RED_PLANET.clone());
        let refused = client.send(request).await;
        assert_eq!(
            (refused.status, refused.code()),
            (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_request")),
            "{place:?}"
        );
        let errors = &refused.json()["errors"];
        assert_eq!(errors.as_array().map(Vec::len), Some(1), "{errors}");
        assert_eq!(errors[0]["field"], field, "{place:?}");
    }
    assert_eq!(
        client.get("/v1/content").await.json(),
        json!({ "data": [] })
    );
}

#[tokio::test]
async fn a_document_that_no_package_may_hold_is_refused() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    let formula = r#"<qti-item-body><p><m:math xmlns:m="http://www.w3.org/1998/Math/MathML"><m:mi style="background: url(//other.example/x.png)">x</m:mi></m:math></p>"#;
    let sound = item("planets", "Planets", None);
    let styled = sound.replace("<qti-item-body>", formula);
    for (path, document, named) in [
        ("items/film.m3u8", &sound, "playlist"),
        ("items/formula.xml", &styled, "//other.example/x.png"),
    ] {
        let refused = client.create_content(&root, path, document, None).await;
        assert_eq!(
            (refused.status, refused.code()),
            (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_content")),
            "{path}"
        );
        let error = &refused.json()["errors"][0];
        assert_eq!(error["file"], path);
        let detail = error["detail"].as_str().unwrap_or_default();
        assert!(detail.contains(named), "{path}: {detail}");
    }
}

/// kernel/content-repository#Invalid item
#[tokio::test]
async fn an_invalid_item_is_refused_with_its_diagnostics() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    let invalid = RED_PLANET.replace(r#" title="Red planet""#, "").replace(
        r#"cardinality="single" base-type="identifier""#,
        r#"cardinality="several" base-type="identifier""#,
    );
    let refused = client
        .create_content(&root, "items/item-1.xml", &invalid, None)
        .await;
    assert_eq!(
        (refused.status, refused.content_type(), refused.code()),
        (
            StatusCode::UNPROCESSABLE_ENTITY,
            "application/problem+json",
            json!("invalid_content")
        )
    );
    let problem = refused.json();
    let errors = problem["errors"]
        .as_array()
        .expect("the problem lists the diagnostics");
    assert_eq!(errors.len(), 2, "{problem}");
    for (error, line, mentions) in [(&errors[0], 2, "title"), (&errors[1], 5, "several")] {
        assert_eq!(error["line"], line, "{error}");
        assert!(
            error["column"].as_u64().is_some_and(|column| column > 0),
            "{error}"
        );
        let detail = error["detail"].as_str().expect("an error has a detail");
        assert!(detail.contains(mentions), "{error}");
    }
    assert_eq!(
        client.get("/v1/content").await.json(),
        json!({ "data": [] })
    );
}

/// services/api-conventions#More than a hundred problems
#[tokio::test]
async fn an_item_with_150_diagnostics_is_refused_listing_100_and_counting_the_rest() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    let declarations = (0..150)
        .map(|index| format!("<qti-outcome-declaration identifier=\"O{index}\"/>"))
        .collect::<Vec<_>>()
        .join("\n");
    let item = format!(
        r#"<qti-assessment-item xmlns="{QTI}" identifier="i" title="Planets" time-dependent="false">{declarations}</qti-assessment-item>"#
    );
    let refused = client
        .create_content(&root, "items/item-1.xml", &item, None)
        .await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_content"))
    );
    let problem = refused.json();
    assert_eq!(problem["errors"].as_array().map(Vec::len), Some(100));
    assert!(
        problem["detail"]
            .as_str()
            .expect("the problem has a detail")
            .ends_with("; 50 more problems were found and are not listed"),
        "{problem}"
    );
}

/// Each reference is refused once, where it is first written: an absolute URL,
/// one that is no reference to a file, one that leaves the root, and one to a
/// file yet to be uploaded.
///
/// kernel/content-repository#Item created with an image of another host
#[tokio::test]
async fn an_item_is_refused_where_it_names_what_is_no_asset_of_its_root() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    let absent = [
        "https://other.example/mars.png",
        "%",
        "../../mars.png",
        "../images/a b.png",
    ];
    let shown = absent.map(|file| format!("<p><img src=\"{file}\" alt=\"Mars\"/></p>\n"));
    let body = format!(
        "\n<p><a href=\"https://other.example/\">Mars</a></p>\n{}{}",
        shown.concat(),
        shown[0]
    );
    let refused = client
        .create_content(&root, "items/q1.xml", &item_of("q1", "", &body), None)
        .await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_content"))
    );
    let errors = &refused.json()["errors"];
    assert_eq!(errors.as_array().map(Vec::len), Some(4), "{errors}");
    let first = errors[0]["line"].as_u64().expect("an error has a line");
    for (error, (line, file)) in errors
        .as_array()
        .into_iter()
        .flatten()
        .zip((first..).zip(absent))
    {
        assert_eq!(
            (&error["line"], &error["column"]),
            (&json!(line), &json!(9))
        );
        let detail = error["detail"].as_str().expect("an error has a detail");
        assert!(
            detail.starts_with(&format!("{file} names no asset")),
            "{detail}"
        );
    }
    assert_eq!(
        client.get("/v1/content").await.json(),
        json!({ "data": [] })
    );
}

/// kernel/content-repository#Item created before its stimulus
#[tokio::test]
async fn a_document_that_refers_to_content_its_root_does_not_hold_is_refused() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    let absent = "../stimuli/passage.xml";
    for (path, document, detail) in [
        (
            "items/q1.xml",
            item("q1", "Red planet", Some(absent)),
            format!(
                "stimulus reference passage names {absent}, which is not a stimulus of the root"
            ),
        ),
        (
            "sections/set.xml",
            section("S1", "Planets", &item_ref("I1", absent)),
            format!("item reference I1 names {absent}, which is not an item of the root"),
        ),
    ] {
        let refused = client.create_content(&root, path, &document, None).await;
        assert_eq!(
            (refused.status, refused.code()),
            (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_content")),
            "{path}"
        );
        assert_eq!(
            refused.json()["errors"],
            json!([{ "file": path, "detail": detail }])
        );
    }
    assert_eq!(client.content().await, json!({ "data": [] }));
}

/// kernel/content-repository#Document created before its image
#[tokio::test]
async fn a_document_of_each_kind_is_created_once_its_root_holds_the_files_it_names() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    create_q1(client, &root).await;
    let image = r#"<p><img src="../images/mars.png" alt="Mars"/></p>"#;
    let rubric = format!(
        r#"<qti-rubric-block use="instructions" view="candidate"><qti-content-body>{image}</qti-content-body></qti-rubric-block>"#
    );
    let members = format!("{rubric}{}", item_ref("I1", "../items/q1.xml"));
    let documents = [
        ("items/a.xml", item_of("a", "", image)),
        ("sections/a.xml", section("a", "A", &rubric)),
        ("tests/a.xml", test("a", &members)),
        (
            "stimuli/a.xml",
            stimulus("a", "A").replace("<p>Mars has", &format!("{image}<p>Mars has")),
        ),
    ];
    for (path, document) in &documents {
        let refused = client.create_content(&root, path, document, None).await;
        assert_eq!(
            (refused.status, refused.code()),
            (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_content")),
            "{path}"
        );
        let errors = &refused.json()["errors"];
        assert_eq!(errors.as_array().map(Vec::len), Some(1), "{path}: {errors}");
        let detail = errors[0]["detail"].as_str().expect("an error has a detail");
        assert!(
            detail.starts_with("../images/mars.png "),
            "{path}: {detail}"
        );
    }
    let uploaded = client
        .upload(&root, "images/mars.png", "image/png", b"mars", None)
        .await;
    assert_eq!(uploaded.status, StatusCode::CREATED, "{}", uploaded.text());
    client
        .create_each(&root, documents.map(|(path, document)| (path, document)))
        .await;
}

/// A creation repeated once what it created is deleted creates nothing.
///
/// kernel/content-repository#Version repeated after a later one
/// services/api-conventions#Key reused with a different body
#[tokio::test]
async fn a_repeated_creation_is_answered_with_the_version_it_stored() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let root = &client.create_root().await;
    create_q1(client, root).await;
    let create = async |title: &str| {
        let document = planets_test(title);
        client
            .create_content(root, "test.xml", &document, Some("1"))
            .await
    };
    let first = create("First").await;
    let id = &first.created_id();
    let store = async |title: &str, key: &str| {
        let document = planets_test(title);
        let stored = client
            .create_version(id, root, "test.xml", &document, Some(key))
            .await;
        assert_eq!(stored.status, StatusCode::CREATED, "{}", stored.text());
        stored.json()
    };
    let second = store("Second", "2").await;
    // An author who undoes a change stores the first document again.
    let third = store("First", "3").await;
    let fourth = store("Fourth", "4").await;

    assert_eq!(create("First").await.json(), first.json());
    assert_eq!(store("Second", "2").await, second);
    assert_eq!(store("First", "3").await, third);
    assert_eq!(third["version"], 3);
    let object = format!("/v1/content/{id}");
    assert_eq!(client.get(&object).await.json(), fourth);

    let reused = create("Fifth").await;
    assert_eq!(
        (reused.status, reused.code()),
        (
            StatusCode::UNPROCESSABLE_ENTITY,
            json!("idempotency_key_reused")
        )
    );
    assert_eq!(client.get(&object).await.json(), fourth);

    assert_eq!(client.delete(&object).await.status, StatusCode::NO_CONTENT);
    let repeated = create("First").await;
    assert_eq!(
        (repeated.status, repeated.code()),
        (StatusCode::NOT_FOUND, json!("not_found"))
    );
}

/// kernel/content-repository#Two versions that follow one
#[tokio::test]
async fn of_two_versions_that_follow_one_the_second_is_refused_and_stores_nothing() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    create_q1(client, &root).await;
    let document = planets_test("Planets");
    let created = client
        .create_content(&root, "test.xml", &document, None)
        .await;
    let object = format!("/v1/content/{}", created.created_id());
    let follow = async |key: &str| {
        let request = client
            .request(Method::POST, &format!("{object}/versions"))
            .query(&[
                ("root", root.as_str()),
                ("path", "test.xml"),
                ("follows", "1"),
            ])
            .header("content-type", "application/xml")
            .header("idempotency-key", key)
            .body(document.clone());
        client.send(request).await
    };
    let (one, other) = tokio::join!(follow("one"), follow("other"));
    let ((stored, key), refused) = if one.status == StatusCode::CREATED {
        ((one, "one"), other)
    } else {
        ((other, "other"), one)
    };
    assert_eq!(stored.status, StatusCode::CREATED, "{}", stored.text());
    assert_eq!(stored.json()["version"], 2);
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::CONFLICT, json!("stale_version"))
    );
    assert_eq!(follow(key).await.json(), stored.json(), "a repeat");
    assert_eq!(client.get(&object).await.json()["version"], 2);
}

/// Neither request may store its version while the test holds the table, so
/// each would number it 2. Each is sent to an instance of its own, since one
/// instance reads and stores one document at a time.
#[tokio::test]
async fn two_versions_stored_at_once_are_numbered_one_after_the_other() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    let path = "items/q1.xml";
    let first = item("q1", "First", None);
    let created = client.create_content(&root, path, &first, None).await;
    let id = created.created_id();
    let database = tenant.database();
    let held = lock_table(&database, "content_versions").await;
    let second = tenant.serve_again().await;
    let through = TenantClient::new(second.url(), client.credential().to_owned()).await;
    let (one, other) = (item("q1", "One", None), item("q1", "Other", None));
    let (one, other, ()) = tokio::join!(
        client.create_version(&id, &root, path, &one, None),
        through.create_version(&id, &root, path, &other, None),
        async {
            wait_for_locks(&database, 2).await;
            held.rollback().await.expect("the table is released");
        }
    );
    let mut stored = Vec::new();
    for (created, title) in [(one, "One"), (other, "Other")] {
        assert_eq!(created.status, StatusCode::CREATED, "{}", created.text());
        let version = created.json()["version"].as_i64().expect("a number");
        let kept: Value = client
            .get(&format!("/v1/content/{id}?version={version}"))
            .await
            .json();
        assert_eq!(kept["title"], title);
        stored.push(version);
    }
    stored.sort_unstable();
    assert_eq!(stored, [2, 3]);
}
