//! Creating section documents and stimuli at a root and path, adding
//! versions of them, and retrieving them by version.

use reqwest::StatusCode;
use serde_json::{Value, json};

use crate::support::Tenant;
use crate::support::documents::{item, item_ref, section, stimulus, test};

/// A kind of document of this module.
struct Kind {
    /// The path of its collection.
    collection: &'static str,
    /// The prefix of its identifiers.
    prefix: &'static str,
    /// A document of the kind with the QTI identifier `planets`, titled by
    /// the argument.
    document: fn(&str) -> String,
}

/// The kinds of document of this module.
const KINDS: [Kind; 2] = [
    Kind {
        collection: "/v1/sections",
        prefix: "sec_",
        document: |title| section("planets", title, &item_ref("I1", "items/q1.xml")),
    },
    Kind {
        collection: "/v1/stimuli",
        prefix: "stm_",
        document: |title| stimulus("planets", title),
    },
];

/// Tests, whose item reference resolves to the item at `items/q1.xml`.
const TESTS: Kind = Kind {
    collection: "/v1/tests",
    prefix: "tst_",
    document: |title| {
        test("planets", &item_ref("I1", "items/q1.xml")).replacen(
            "title=\"Planets\"",
            &format!("title=\"{title}\""),
            1,
        )
    },
};

/// A section document or a stimulus is stored at its path in its root, a
/// new version at each update, and each version returned byte for byte.
#[tokio::test]
async fn a_section_or_a_stimulus_is_stored_versioned_and_returned_as_submitted() {
    let tenant = Tenant::new(&["content:read", "content:write"]).await;
    let client = &tenant.client;
    for Kind {
        collection,
        prefix,
        document,
    } in KINDS
    {
        let root = client.create_root().await;
        let first = document("Planets");
        let response = client
            .post_document(collection, &root, "planets.xml", &first, None)
            .await;
        assert_eq!(response.status, StatusCode::CREATED, "{collection}");
        let created = response.json();
        let id = created["id"]
            .as_str()
            .expect("the document has an identifier");
        assert!(id.starts_with(prefix), "{created}");
        let object = format!("{collection}/{id}");
        assert_eq!(response.header("location"), object);
        assert_eq!(
            (
                &created["qti_identifier"],
                &created["title"],
                &created["version"]
            ),
            (&json!("planets"), &json!("Planets"), &json!(1))
        );

        let second = document("The planets");
        let response = client
            .post_document(
                &format!("{object}/versions"),
                &root,
                "planets.xml",
                &second,
                None,
            )
            .await;
        assert_eq!(response.status, StatusCode::CREATED, "{collection}");
        let updated: Value = response.json();
        assert_eq!(
            (&updated["version"], &updated["title"]),
            (&json!(2), &json!("The planets"))
        );
        assert_eq!(client.get(&object).await.json(), updated);
        for (version, submitted) in [(1, &first), (2, &second)] {
            let response = client.get(&format!("{object}/versions/{version}")).await;
            assert_eq!(
                (response.content_type(), response.text()),
                ("application/xml", submitted.as_str())
            );
        }
    }
}

/// A section document or a stimulus whose QTI identifier another of its
/// kind holds, or that is invalid, is refused, and the content stays as it
/// was.
#[tokio::test]
async fn a_section_or_a_stimulus_with_a_qti_identifier_in_use_or_invalid_is_refused() {
    let tenant = Tenant::new(&["content:read", "content:write"]).await;
    let client = &tenant.client;
    for Kind {
        collection,
        document,
        ..
    } in KINDS
    {
        let root = client.create_root().await;
        let created = client
            .post_document(collection, &root, "planets.xml", &document("Planets"), None)
            .await;
        assert_eq!(created.status, StatusCode::CREATED);
        let before = client.get("/v1/content").await.json();
        let response = client
            .post_document(collection, &root, "copy.xml", &document("Planets"), None)
            .await;
        assert_eq!(
            (response.status, response.code()),
            (StatusCode::CONFLICT, json!("qti_identifier_in_use")),
            "{collection}"
        );
        let invalid = document("Planets").replace(r#" title="Planets""#, "");
        let response = client
            .post_document(collection, &root, "invalid.xml", &invalid, None)
            .await;
        assert_eq!(
            (response.status, response.code()),
            (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_content")),
            "{collection}"
        );
        assert_eq!(client.get("/v1/content").await.json(), before);
    }
}

/// Every kind of document that is stored at a path of a root refuses, when
/// it is created and at each new version, a path that another object holds
/// and a document that is invalid; and a creation repeated once what it
/// created is deleted creates nothing.
#[tokio::test]
async fn a_document_is_refused_at_another_s_path_when_invalid_and_once_deleted() {
    let tenant = Tenant::new(&["content:read", "content:write"]).await;
    let client = &tenant.client;
    for Kind {
        collection,
        document,
        ..
    } in KINDS.into_iter().chain([TESTS])
    {
        let root = client.create_root().await;
        let q1 = item("q1", "Red planet", None);
        let q1 = client
            .post_document("/v1/items", &root, "items/q1.xml", &q1, None)
            .await;
        let created = client
            .post_document(
                collection,
                &root,
                "a.xml",
                &document("Planets"),
                Some(collection),
            )
            .await;
        let id = created.created_id();
        let versions = format!("{collection}/{id}/versions");
        let invalid = document("Planets").replacen(r#" title="Planets""#, "", 1);
        let held = "items/q1.xml";
        for (path, at, sent, status, code) in [
            (
                collection,
                held,
                document("Planets").replace(r#""planets""#, r#""moons""#),
                StatusCode::CONFLICT,
                "path_in_use",
            ),
            (
                collection,
                "b.xml",
                document("Planets"),
                StatusCode::CONFLICT,
                "qti_identifier_in_use",
            ),
            (
                &versions,
                held,
                document("Planets"),
                StatusCode::CONFLICT,
                "path_in_use",
            ),
            (
                &versions,
                "a.xml",
                invalid,
                StatusCode::UNPROCESSABLE_ENTITY,
                "invalid_content",
            ),
        ] {
            let refused = client.post_document(path, &root, at, &sent, None).await;
            assert_eq!(
                (refused.status, refused.code()),
                (status, json!(code)),
                "{path} at {at}: {}",
                refused.text()
            );
        }
        let object = format!("{collection}/{id}");
        assert_eq!(client.delete(&object).await.status, StatusCode::NO_CONTENT);
        let repeated = client
            .post_document(
                collection,
                &root,
                "a.xml",
                &document("Planets"),
                Some(collection),
            )
            .await;
        assert_eq!(
            (repeated.status, repeated.code()),
            (StatusCode::NOT_FOUND, json!("not_found")),
            "{collection}"
        );
        let item = format!("/v1/items/{}", q1.created_id());
        assert_eq!(client.delete(&item).await.status, StatusCode::NO_CONTENT);
    }
}

/// kernel/content-repository#Version repeated after a later one
#[tokio::test]
async fn a_repeated_creation_is_answered_with_the_version_it_stored() {
    let tenant = Tenant::new(&["content:read", "content:write"]).await;
    let client = &tenant.client;
    let items = Kind {
        collection: "/v1/items",
        prefix: "itm_",
        document: |title| item("planets", title, None),
    };
    for Kind {
        collection,
        document,
        ..
    } in KINDS.into_iter().chain([TESTS, items])
    {
        let root = client.create_root().await;
        let q1 = item("q1", "Red planet", None);
        let q1 = client
            .post_document("/v1/items", &root, "items/q1.xml", &q1, None)
            .await;
        let store = async |path: &str, title: &str, key: &str| {
            let key = format!("{collection}-{key}");
            let stored = client
                .post_document(path, &root, "a.xml", &document(title), Some(&key))
                .await;
            assert_eq!(stored.status, StatusCode::CREATED, "{}", stored.text());
            stored.json()
        };
        let first = store(collection, "First", "1").await;
        let object = format!("{collection}/{}", first["id"].as_str().expect("an id"));
        let versions = format!("{object}/versions");
        let second = store(&versions, "Second", "2").await;
        // An author who undoes a change stores the first document again.
        let third = store(&versions, "First", "3").await;
        let fourth = store(&versions, "Fourth", "4").await;

        assert_eq!(store(collection, "First", "1").await, first);
        assert_eq!(store(&versions, "Second", "2").await, second);
        assert_eq!(store(&versions, "First", "3").await, third);
        assert_eq!(third["version"], 3);
        assert_eq!(client.get(&object).await.json(), fourth);

        for held in [object, format!("/v1/items/{}", q1.created_id())] {
            assert_eq!(client.delete(&held).await.status, StatusCode::NO_CONTENT);
        }
    }
}
