//! Creating items at a root and path, and retrieving them by version.

use std::sync::LazyLock;

use provatia_kernel::id::ItemId;
use provatia_service_testing::wait_for_locks;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::support::documents::item;
use crate::support::{BACKENDS, Checked, Tenant, TenantClient, lock_table};

/// The first item of the planets package.
static ITEM: LazyLock<String> = LazyLock::new(|| {
    String::from_utf8(provatia_service_testing::content::file("items/item-1.xml"))
        .expect("the item is UTF-8")
});

/// A tenant that may read and write content, with the requests of these
/// tests.
struct Items(Tenant);

impl Items {
    /// A new tenant that may read and write content.
    async fn new() -> Self {
        Self(Tenant::new(&["content:read", "content:write"]).await)
    }

    async fn get(&self, path: &str) -> Checked {
        self.0.client.get(path).await
    }

    /// The tenant's content, which a refused creation leaves as it was.
    async fn content(&self) -> Value {
        self.0.client.content().await
    }

    /// Creates a root, returning its identifier.
    async fn create_root(&self) -> String {
        self.0.client.create_root().await
    }

    /// Creates an item of `document` at `path` of `root`.
    async fn create_item(&self, root: &str, path: &str, document: &str) -> Checked {
        self.create_item_with_key(root, path, document, None).await
    }

    /// Creates an item of `document` at `path` of `root`, with the
    /// idempotency key `key` when given.
    async fn create_item_with_key(
        &self,
        root: &str,
        path: &str,
        document: &str,
        key: Option<&str>,
    ) -> Checked {
        self.0
            .client
            .post_document("/v1/items", root, path, document, key)
            .await
    }

    /// Creates an item with the QTI identifier `identifier` at
    /// `<identifier>.xml`, returning its identifier.
    async fn create_numbered_item(&self, root: &str, identifier: &str) -> String {
        let document = ITEM.replace("red-planet", identifier);
        let response = self
            .create_item(root, &format!("{identifier}.xml"), &document)
            .await;
        assert_eq!(response.status, StatusCode::CREATED);
        response.json()["id"]
            .as_str()
            .expect("an item has an identifier")
            .to_owned()
    }

    /// The identifiers in the list of items, following its cursors with
    /// `limit`; `between` runs after the first page.
    async fn follow_cursors(&self, limit: usize, between: impl AsyncFnOnce()) -> Vec<String> {
        self.0
            .client
            .follow_cursors("/v1/content?kind=item", limit, between)
            .await
            .iter()
            .map(|item| {
                item["id"]
                    .as_str()
                    .expect("an item has an identifier")
                    .to_owned()
            })
            .collect()
    }
}

/// kernel/content-repository#Valid item
#[tokio::test]
async fn a_valid_item_is_stored_and_returned_unchanged() {
    let repository = Items::new().await;
    let root = repository.create_root().await;
    let response = repository
        .create_item(&root, "items/item-1.xml", &ITEM)
        .await;
    assert_eq!(response.status, StatusCode::CREATED);
    let location = response.header("location").to_owned();
    let item = response.json();
    let id = item["id"].as_str().expect("the item has an identifier");
    assert!(id.starts_with("itm_"), "{item}");
    assert_eq!(location, format!("/v1/items/{id}"));
    assert_eq!(
        (
            &item["version"],
            &item["root"],
            &item["path"],
            &item["qti_identifier"],
            &item["title"]
        ),
        (
            &json!(1),
            &json!(root),
            &json!("items/item-1.xml"),
            &json!("red-planet"),
            &json!("Red planet")
        )
    );

    let response = repository.get(&format!("/v1/items/{id}/versions/1")).await;
    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.content_type(), "application/xml");
    assert_eq!(response.text(), ITEM.as_str());
    let response = repository.get(&format!("/v1/items/{id}/versions/2")).await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::NOT_FOUND, json!("not_found"))
    );
}

/// kernel/content-repository#Retrieving a stored item
#[tokio::test]
async fn an_item_whose_prompt_holds_a_paragraph_is_returned_as_submitted() {
    let repository = Items::new().await;
    let root = repository.create_root().await;
    let prompt = "<qti-prompt><p>Choose <em>one</em>.</p></qti-prompt>";
    let document = ITEM.replace(
        "<qti-prompt>Which planet is known as the red planet?</qti-prompt>",
        prompt,
    );
    assert!(document.contains(prompt), "the item has its prompt");
    let response = repository
        .create_item(&root, "items/item-1.xml", &document)
        .await;
    assert_eq!(response.status, StatusCode::CREATED);
    let id = response.json()["id"]
        .as_str()
        .expect("the item has an identifier")
        .to_owned();

    let response = repository.get(&format!("/v1/items/{id}/versions/1")).await;
    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.text(), document);
}

/// kernel/api-conventions#More than a hundred problems
#[tokio::test]
async fn an_item_with_150_diagnostics_is_refused_listing_100_and_counting_the_rest() {
    let repository = Items::new().await;
    let root = repository.create_root().await;
    let declarations = (0..150)
        .map(|index| format!("<qti-outcome-declaration identifier=\"O{index}\"/>"))
        .collect::<Vec<_>>()
        .join("\n");
    let item = format!(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="Planets" time-dependent="false">{declarations}</qti-assessment-item>"#
    );
    let before = repository.content().await;
    let response = repository
        .create_item(&root, "items/item-1.xml", &item)
        .await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_content"))
    );
    assert_eq!(repository.content().await, before);
    let problem = response.json();
    assert_eq!(
        problem["errors"]
            .as_array()
            .expect("the problem lists the diagnostics")
            .len(),
        100,
        "{problem}"
    );
    assert!(
        problem["detail"]
            .as_str()
            .expect("the problem has a detail")
            .ends_with("; 50 more problems were found and are not listed"),
        "{problem}"
    );
}

/// kernel/content-repository#Invalid item
#[tokio::test]
async fn an_invalid_item_is_refused_with_its_diagnostics() {
    let repository = Items::new().await;
    let root = repository.create_root().await;
    let invalid = ITEM.replace(r#" title="Red planet""#, "").replace(
        r#"cardinality="single" base-type="identifier""#,
        r#"cardinality="several" base-type="identifier""#,
    );
    let response = repository
        .create_item(&root, "items/item-1.xml", &invalid)
        .await;
    assert_eq!(response.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(response.content_type(), "application/problem+json");
    assert_eq!(response.code(), "invalid_content");
    let problem = response.json();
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
        assert!(
            error["detail"]
                .as_str()
                .expect("an error has a detail")
                .contains(mentions),
            "{error}"
        );
    }

    let listing: Value = repository.get("/v1/content").await.json();
    assert_eq!(listing, json!({ "data": [] }), "nothing is stored");
}

/// kernel/content-repository#QTI identifier in use
/// kernel/content-repository#Path held by another item
#[tokio::test]
async fn a_location_outside_the_root_or_in_use_is_refused() {
    let repository = Items::new().await;
    let root = repository.create_root().await;
    let empty = repository.content().await;
    for (root, path, field) in [
        (root.as_str(), "../item.xml", "path"),
        (root.as_str(), "items/./item.xml", "path"),
        ("tst_00000000000000000000000000", "item.xml", "root"),
        ("rot_00000000000000000000000000", "item.xml", "root"),
    ] {
        let response = repository.create_item(root, path, &ITEM).await;
        assert_eq!(
            response.status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{root} {path}"
        );
        assert_eq!(
            (response.code(), &response.json()["errors"][0]["field"]),
            (json!("invalid_request"), &json!(field))
        );
    }
    assert_eq!(repository.content().await, empty);

    assert_eq!(
        repository
            .create_item(&root, "item.xml", &ITEM)
            .await
            .status,
        StatusCode::CREATED
    );
    let created = repository.content().await;
    let other = ITEM.replace("red-planet", "another-planet");
    let response = repository.create_item(&root, "item.xml", &other).await;
    assert_eq!(response.status, StatusCode::CONFLICT);
    assert_eq!(response.code(), "path_in_use");
    let response = repository.create_item(&root, "copy.xml", &ITEM).await;
    assert_eq!(response.status, StatusCode::CONFLICT);
    assert_eq!(response.code(), "qti_identifier_in_use");
    assert_eq!(repository.content().await, created);
}

/// kernel/content-repository#Item created without a path
#[tokio::test]
async fn an_item_created_without_a_path_is_refused_naming_the_path_on_each_backend() {
    for backend in BACKENDS {
        let tenant = Tenant::on_backend(backend, &["content:read", "content:write"]).await;
        let client = &tenant.client;
        let root = client.create_root().await;
        let request = client
            .request(Method::POST, "/v1/items")
            .query(&[("root", root.as_str())])
            .header("content-type", "application/xml")
            .body(ITEM.clone());
        let response = client.send(request).await;
        assert_eq!(
            (response.status, response.code()),
            (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_request")),
            "{backend:?}"
        );
        assert_eq!(
            response.json()["errors"],
            json!([{ "field": "path", "detail": "is required" }])
        );
        let listing: Value = client.get("/v1/content").await.json();
        assert_eq!(
            listing,
            json!({ "data": [] }),
            "{backend:?}: nothing is stored"
        );
    }
}

/// kernel/content-repository#Updating an item
#[tokio::test]
async fn updating_an_item_adds_a_version_and_leaves_the_first_unchanged() {
    let repository = Items::new().await;
    let root = repository.create_root().await;
    let created = repository
        .create_item(&root, "items/item-1.xml", &ITEM)
        .await
        .json();
    let id = created["id"].as_str().expect("the item has an identifier");
    let revised = ITEM.replace(r#"title="Red planet""#, r#"title="The red planet""#);
    let response = repository
        .0
        .client
        .post_document(
            &format!("/v1/items/{id}/versions"),
            &root,
            "items/item-1.xml",
            &revised,
            None,
        )
        .await;
    assert_eq!(response.status, StatusCode::CREATED);
    assert_eq!(response.header("location"), format!("/v1/items/{id}"));
    let updated = response.json();
    assert_eq!(
        (
            &updated["version"],
            &updated["title"],
            &updated["created_at"]
        ),
        (&json!(2), &json!("The red planet"), &created["created_at"])
    );
    assert_eq!(
        repository.get(&format!("/v1/items/{id}")).await.json(),
        updated
    );
    let first = repository.get(&format!("/v1/items/{id}/versions/1")).await;
    assert_eq!(first.text(), ITEM.as_str());
    let second = repository.get(&format!("/v1/items/{id}/versions/2")).await;
    assert_eq!(second.text(), revised);
}

/// Neither request may store its version while the test holds the table, so
/// each would number it 2. Each is sent to an instance of its own, since one
/// instance reads and stores one document at a time.
#[tokio::test]
async fn two_versions_stored_at_once_are_numbered_one_after_the_other() {
    let tenant = Tenant::new(&["content:read", "content:write"]).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    let path = "items/q1.xml";
    let first = item("q1", "First", None);
    let created = client
        .post_document("/v1/items", &root, path, &first, None)
        .await;
    let versions = format!("/v1/items/{}/versions", created.created_id());
    let database = tenant.database();
    let held = lock_table(&database, "content_versions").await;
    let second = tenant.serve_again().await;
    let through = TenantClient::new(second.url(), client.credential().to_owned()).await;
    let (one, other) = (item("q1", "One", None), item("q1", "Other", None));
    let (one, other, ()) = tokio::join!(
        client.post_document(&versions, &root, path, &one, None),
        through.post_document(&versions, &root, path, &other, None),
        async {
            wait_for_locks(&database, 2).await;
            held.rollback().await.expect("the table is released");
        }
    );
    let mut stored = Vec::new();
    for (created, title) in [(one, "One"), (other, "Other")] {
        assert_eq!(created.status, StatusCode::CREATED, "{}", created.text());
        let version = created.json()["version"].as_i64().expect("a number");
        let kept = client.get(&format!("{versions}/{version}")).await;
        assert!(kept.text().contains(&format!(r#"title="{title}""#)));
        stored.push(version);
    }
    stored.sort_unstable();
    assert_eq!(stored, [2, 3]);
}

/// kernel/content-repository#Version of another QTI identifier
#[tokio::test]
async fn a_version_of_another_qti_identifier_or_at_a_path_held_by_another_item_is_refused() {
    let repository = Items::new().await;
    let root = repository.create_root().await;
    let created = repository
        .create_item(&root, "item.xml", &ITEM)
        .await
        .json();
    let id = created["id"].as_str().expect("the item has an identifier");
    let other = ITEM.replace("red-planet", "another-planet");
    assert_eq!(
        repository
            .create_item(&root, "other.xml", &other)
            .await
            .status,
        StatusCode::CREATED
    );
    let before = repository.content().await;
    let versions = format!("/v1/items/{id}/versions");
    let client = &repository.0.client;
    let response = client
        .post_document(&versions, &root, "item.xml", &other, None)
        .await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_content"))
    );
    let response = client
        .post_document(&versions, &root, "other.xml", &ITEM, None)
        .await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::CONFLICT, json!("path_in_use"))
    );
    let absent = format!("/v1/items/{}/versions", ItemId::generate());
    let response = client
        .post_document(&absent, &root, "item.xml", &ITEM, None)
        .await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::NOT_FOUND, json!("not_found"))
    );
    assert_eq!(repository.content().await, before);
    assert_eq!(
        repository.get(&format!("/v1/items/{id}")).await.json(),
        created
    );
}

/// kernel/api-conventions#Iterating to the end
/// kernel/api-conventions#Resource created during iteration
#[tokio::test]
async fn following_cursors_returns_every_item_once_while_items_are_created() {
    let repository = Items::new().await;
    let root = repository.create_root().await;
    let mut existing = Vec::new();
    for number in 0..7 {
        existing.push(
            repository
                .create_numbered_item(&root, &format!("item-{number}"))
                .await,
        );
    }

    let received = repository.follow_cursors(3, async || {}).await;
    assert_eq!(received, existing, "every item, oldest first, each once");

    let mut created = Vec::new();
    let received = repository
        .follow_cursors(3, async || {
            for number in 7..9 {
                created.push(
                    repository
                        .create_numbered_item(&root, &format!("item-{number}"))
                        .await,
                );
            }
        })
        .await;
    for id in &existing {
        assert_eq!(
            received.iter().filter(|received| *received == id).count(),
            1,
            "{id}"
        );
    }
    assert_eq!(
        received.len(),
        existing.len() + created.len(),
        "no item is returned twice"
    );
}

/// kernel/api-conventions#Limit too large
#[tokio::test]
async fn an_invalid_limit_or_cursor_is_refused() {
    let repository = Items::new().await;
    for (parameter, value) in [
        ("limit", "0"),
        ("limit", "101"),
        ("limit", "ten"),
        ("cursor", "itm_x"),
    ] {
        let response = repository
            .get(&format!("/v1/content?{parameter}={value}"))
            .await;
        assert_eq!(
            response.status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{parameter}={value}"
        );
        assert_eq!(
            (response.code(), &response.json()["errors"][0]["field"]),
            (json!("invalid_request"), &json!(parameter))
        );
    }
}

#[tokio::test]
async fn a_repeated_creation_with_the_same_key_and_body_creates_no_second_item() {
    let repository = Items::new().await;
    let root = repository.create_root().await;
    let first = repository
        .create_item_with_key(&root, "item.xml", &ITEM, Some("create-red-planet"))
        .await;
    assert_eq!(first.status, StatusCode::CREATED);
    let first = first.json();
    let repeat = repository
        .create_item_with_key(&root, "item.xml", &ITEM, Some("create-red-planet"))
        .await;
    assert_eq!(repeat.status, StatusCode::CREATED);
    assert_eq!(repeat.json(), first);

    let listing: Value = repository.get("/v1/content?kind=item").await.json();
    assert_eq!(
        listing["data"].as_array().expect("a page has data").len(),
        1
    );
}

/// kernel/api-conventions#Key reused with a different body
#[tokio::test]
async fn a_key_reused_with_a_different_body_is_refused() {
    let repository = Items::new().await;
    let root = repository.create_root().await;
    let key = Some("create-item");
    assert_eq!(
        repository
            .create_item_with_key(&root, "item.xml", &ITEM, key)
            .await
            .status,
        StatusCode::CREATED
    );
    let created = repository.content().await;
    let other = ITEM.replace("red-planet", "another-planet");
    let response = repository
        .create_item_with_key(&root, "other.xml", &other, key)
        .await;
    assert_eq!(response.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(response.code(), "idempotency_key_reused");
    assert_eq!(repository.content().await, created);
}

#[tokio::test]
async fn a_document_longer_than_2_mib_is_refused_as_too_large() {
    let repository = Items::new().await;
    let root = repository.create_root().await;
    let before = repository.content().await;
    let response = repository
        .0
        .client
        .post_document(
            "/v1/items",
            &root,
            "item.xml",
            &" ".repeat(3 * 1024 * 1024),
            None,
        )
        .await;
    assert_eq!(
        (response.status, response.content_type(), response.code()),
        (
            StatusCode::PAYLOAD_TOO_LARGE,
            "application/problem+json",
            json!("body_too_large")
        )
    );
    assert_eq!(repository.content().await, before);
}

/// kernel/api-conventions#Idempotency key with a space
#[tokio::test]
async fn an_idempotency_key_holding_a_space_or_a_tab_is_refused() {
    let repository = Items::new().await;
    let root = repository.create_root().await;
    let before: Value = repository.get("/v1/content?kind=item").await.json();
    for key in ["create red planet", "create\tred-planet"] {
        let response = repository
            .create_item_with_key(&root, "item.xml", &ITEM, Some(key))
            .await;
        assert_eq!(
            (
                response.status,
                response.code(),
                &response.json()["errors"][0]["field"]
            ),
            (
                StatusCode::UNPROCESSABLE_ENTITY,
                json!("invalid_request"),
                &json!("Idempotency-Key")
            ),
            "{key:?}"
        );
    }
    let after: Value = repository.get("/v1/content?kind=item").await.json();
    assert_eq!(after, before);
}

/// kernel/content-repository#Item created with an image of another host
#[tokio::test]
async fn an_item_that_names_an_asset_of_another_host_is_refused_where_it_does() {
    let repository = Items::new().await;
    let root = repository.create_root().await;
    let before = repository.content().await;
    let item = ITEM.replace(
        "<qti-item-body>",
        r#"<qti-item-body>
<p><a href="https://other.example/">Mars</a></p>
<p><img src="https://other.example/mars.png" alt="Mars"/></p>"#,
    );
    let line = item
        .lines()
        .position(|line| line.contains("mars.png"))
        .expect("the item shows the image")
        + 1;
    let response = repository
        .create_item(&root, "items/item-1.xml", &item)
        .await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_content"))
    );
    let errors = &response.json()["errors"];
    assert_eq!(errors.as_array().map(Vec::len), Some(1), "{errors}");
    assert_eq!(
        (&errors[0]["line"], &errors[0]["column"]),
        (&json!(line), &json!(9))
    );
    let detail = errors[0]["detail"].as_str().expect("an error has a detail");
    assert!(
        detail.contains("https://other.example/mars.png"),
        "{detail}"
    );
    assert_eq!(repository.content().await, before);
}
