//! Creating tests at a root and path, and what each test version pins: the
//! latest version at the path each of its references names in its root.

use reqwest::StatusCode;
use serde_json::{Value, json};

use crate::support::documents::{QTI, item, item_ref, section, section_ref, stimulus, test};
use crate::support::{BACKENDS, Backend, Checked, Tenant};

/// A tenant that may read and write content, with a root of its own.
struct Repository {
    tenant: Tenant,
    root: String,
}

impl Repository {
    /// A new tenant that may read and write content, and a new root.
    async fn new() -> Self {
        Self::on_backend(Backend::Filesystem).await
    }

    /// [`Self::new`], with the installation storing on `backend`.
    async fn on_backend(backend: Backend) -> Self {
        let tenant = Tenant::on_backend(backend, &["content:read", "content:write"]).await;
        let root = tenant.client.create_root().await;
        Self { tenant, root }
    }

    /// POSTs `document` to `collection`, placing it at `path` in the root.
    async fn post(&self, collection: &str, path: &str, document: &str) -> Checked {
        self.tenant
            .client
            .post_document(collection, &self.root, path, document, None)
            .await
    }

    /// Creates the document `document` at `path` in the root as a new
    /// content object of `collection`, returning its representation.
    async fn create(&self, collection: &str, path: &str, document: &str) -> Value {
        let response = self.post(collection, path, document).await;
        assert_eq!(response.status, StatusCode::CREATED, "{}", response.text());
        response.json()
    }

    /// Stores `document` at `path` in the root as the next version of
    /// `object`, the path of a content object, returning its
    /// representation.
    async fn add_version(&self, object: &str, path: &str, document: &str) -> Value {
        let response = self
            .post(&format!("{object}/versions"), path, document)
            .await;
        assert_eq!(response.status, StatusCode::CREATED, "{}", response.text());
        response.json()
    }

    /// The tenant's content, which a refused creation leaves as it was.
    async fn content(&self) -> Value {
        self.tenant.client.content().await
    }
}

/// The item version `test` pins for each item reference.
fn pinned_items(test: &Value) -> Vec<(&str, &str, i64)> {
    test["items"]
        .as_array()
        .expect("a test lists the items it pins")
        .iter()
        .map(|pinned| {
            (
                pinned["reference"]
                    .as_str()
                    .expect("a pin names its reference"),
                pinned["item"].as_str().expect("a pin names its item"),
                pinned["version"].as_i64().expect("a pin names its version"),
            )
        })
        .collect()
}

/// The identifier of the content object `object` represents.
fn id(object: &Value) -> &str {
    object["id"]
        .as_str()
        .expect("a content object has an identifier")
}

/// kernel/content-repository#Test created through the API
#[tokio::test]
async fn a_test_created_in_a_root_pins_the_item_at_the_path_it_refers_to_on_each_backend() {
    for backend in BACKENDS {
        let repository = Repository::on_backend(backend).await;
        let q1 = repository
            .create("/v1/items", "items/q1.xml", &item("q1", "Red planet", None))
            .await;
        let response = repository
            .post(
                "/v1/tests",
                "test.xml",
                &test("planets", &item_ref("I1", "items/q1.xml")),
            )
            .await;
        assert_eq!(response.status, StatusCode::CREATED);
        let created = response.json();
        let location = response.header("location");
        assert_eq!(location, format!("/v1/tests/{}", id(&created)));
        assert_eq!(
            (&created["version"], &created["root"], &created["path"]),
            (&json!(1), &json!(repository.root), &json!("test.xml"))
        );
        assert_eq!(pinned_items(&created), [("I1", id(&q1), 1)]);
        let retrieved = repository.tenant.client.get(location).await;
        assert_eq!(retrieved.json(), created);
    }
}

/// kernel/content-repository#Item updated after the test is created
#[tokio::test]
async fn a_test_version_keeps_the_item_version_it_pinned_when_the_item_is_updated() {
    let repository = Repository::new().await;
    let q1 = repository
        .create("/v1/items", "items/q1.xml", &item("q1", "Red planet", None))
        .await;
    let created = repository
        .create(
            "/v1/tests",
            "test.xml",
            &test("planets", &item_ref("I1", "items/q1.xml")),
        )
        .await;
    let object = format!("/v1/items/{}", id(&q1));
    let updated = repository
        .add_version(&object, "items/q1.xml", &item("q1", "The red planet", None))
        .await;
    assert_eq!(updated["version"], 2);

    let retrieved = repository
        .tenant
        .client
        .get(&format!("/v1/tests/{}", id(&created)))
        .await
        .json();
    assert_eq!(pinned_items(&retrieved), [("I1", id(&q1), 1)]);
}

/// kernel/content-repository#Test read as of an earlier version
#[tokio::test]
async fn a_test_read_as_of_an_earlier_version_gives_what_that_version_pins() {
    let repository = Repository::new().await;
    let q1 = repository
        .create("/v1/items", "items/q1.xml", &item("q1", "Red planet", None))
        .await;
    let document = test("planets", &item_ref("I1", "items/q1.xml"));
    let first = repository.create("/v1/tests", "test.xml", &document).await;
    let object = format!("/v1/items/{}", id(&q1));
    repository
        .add_version(&object, "items/q1.xml", &item("q1", "The red planet", None))
        .await;
    let object = format!("/v1/tests/{}", id(&first));
    let second = repository.add_version(&object, "test.xml", &document).await;
    assert_eq!(pinned_items(&second), [("I1", id(&q1), 2)]);

    let read = async |query: &str| {
        let client = &repository.tenant.client;
        client.get(&format!("{object}{query}")).await
    };
    assert_eq!(read("").await.json(), second);
    assert_eq!(read("?version=1").await.json(), first);
    assert_eq!(read("?version=3").await.code(), "not_found");
    let refused = read("?version=0").await;
    assert_eq!(refused.code(), "invalid_request");
    assert_eq!(refused.json()["errors"][0]["field"], "version");
}

/// kernel/content-repository#Two versions that follow one
#[tokio::test]
async fn of_two_versions_that_follow_one_the_second_is_refused_and_stores_nothing() {
    let repository = Repository::new().await;
    repository
        .create("/v1/items", "items/q1.xml", &item("q1", "Red planet", None))
        .await;
    let document = test("planets", &item_ref("I1", "items/q1.xml"));
    let created = repository.create("/v1/tests", "test.xml", &document).await;
    let object = format!("/v1/tests/{}", id(&created));
    let versions = format!("{object}/versions?follows=1");
    let follow = |key: &'static str| {
        let client = &repository.tenant.client;
        client.post_document(
            &versions,
            &repository.root,
            "test.xml",
            &document,
            Some(key),
        )
    };
    let (one, other) = tokio::join!(follow("one"), follow("other"));
    let ((stored, key), refused) = if one.status == StatusCode::CREATED {
        ((one, "one"), other)
    } else {
        ((other, "other"), one)
    };
    assert_eq!(stored.status, StatusCode::CREATED, "{}", stored.text());
    assert_eq!(stored.json()["version"], 2);
    assert_eq!(refused.status, StatusCode::CONFLICT, "{}", refused.text());
    assert_eq!(refused.code(), "stale_version");
    assert_eq!(follow(key).await.json(), stored.json(), "a repeat");
    let read = repository.tenant.client.get(&object).await;
    assert_eq!(read.json()["version"], 2);
}

/// kernel/content-repository#Item updated twice at one path
#[tokio::test]
async fn a_test_pins_the_latest_version_at_a_path_updated_twice_on_each_backend() {
    for backend in BACKENDS {
        let repository = Repository::on_backend(backend).await;
        let q1 = repository
            .create("/v1/items", "items/q1.xml", &item("q1", "Red planet", None))
            .await;
        let object = format!("/v1/items/{}", id(&q1));
        for title in ["The red planet", "Mars"] {
            repository
                .add_version(&object, "items/q1.xml", &item("q1", title, None))
                .await;
        }
        let created = repository
            .create(
                "/v1/tests",
                "test.xml",
                &test("planets", &item_ref("I1", "items/q1.xml")),
            )
            .await;
        assert_eq!(pinned_items(&created), [("I1", id(&q1), 3)]);
    }
}

/// kernel/content-repository#Unresolved reference
#[tokio::test]
async fn a_test_referring_to_an_absent_item_is_refused_naming_the_reference() {
    let repository = Repository::new().await;
    repository
        .create("/v1/items", "items/q1.xml", &item("q1", "Red planet", None))
        .await;
    let before = repository.content().await;
    let members = [
        item_ref("I1", "items/q1.xml"),
        item_ref("I2", "items/absent.xml"),
        item_ref("I3", "../outside.xml"),
    ]
    .concat();
    let response = repository
        .post("/v1/tests", "test.xml", &test("planets", &members))
        .await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_content"))
    );
    let problem = response.json();
    assert_eq!(
        problem["errors"],
        json!([
            { "file": "test.xml", "detail": "item reference I2 names items/absent.xml, which is not an item of the root" },
            { "file": "test.xml", "detail": "item reference I3 names ../outside.xml, which is not a path within the root" }
        ]),
        "{problem}"
    );
    assert_eq!(repository.content().await, before, "nothing is stored");
}

/// A test created through the API is read with the items its references
/// resolve to, and refused where it reads what an item does not declare.
#[tokio::test]
async fn a_test_reading_what_its_item_does_not_declare_is_refused_where_it_reads_it() {
    let repository = Repository::new().await;
    repository
        .create("/v1/items", "items/q1.xml", &item("q1", "Red planet", None))
        .await;
    let before = repository.content().await;
    let member = r#"<qti-assessment-item-ref identifier="I1" href="items/q1.xml"><qti-pre-condition><qti-is-null><qti-variable identifier="I1.NOPE"/></qti-is-null></qti-pre-condition></qti-assessment-item-ref>"#;
    let response = repository
        .post("/v1/tests", "test.xml", &test("planets", member))
        .await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_content"))
    );
    let problem = response.json();
    assert_eq!(
        problem["errors"],
        json!([{
            "line": 4,
            "column": 100,
            "detail": "qti-variable names I1.NOPE, which item I1 does not declare",
        }]),
        "{problem}"
    );
    assert_eq!(repository.content().await, before, "nothing is stored");
}

/// kernel/content-repository#Test read with what it pins
#[tokio::test]
async fn a_test_pins_its_section_documents_their_items_and_the_stimuli_of_its_items() {
    let repository = Repository::new().await;
    let passage = repository
        .create(
            "/v1/stimuli",
            "stimuli/passage.xml",
            &stimulus("passage", "The red planet"),
        )
        .await;
    let q1 = repository
        .create(
            "/v1/items",
            "items/q1.xml",
            &item("q1", "Red planet", Some("../stimuli/passage.xml")),
        )
        .await;
    let q2 = repository
        .create("/v1/items", "items/q2.xml", &item("q2", "Moons", None))
        .await;
    let moons = repository
        .create(
            "/v1/sections",
            "sections/moons.xml",
            &section("moons", "Moons", &item_ref("I2", "../items/q2.xml")),
        )
        .await;
    let members = [
        item_ref("I1", "items/q1.xml"),
        section_ref("M", "sections/moons.xml"),
    ]
    .concat();
    let created = repository
        .create("/v1/tests", "test.xml", &test("planets", &members))
        .await;
    assert_eq!(
        pinned_items(&created),
        [("I1", id(&q1), 1), ("I2", id(&q2), 1)]
    );
    assert_eq!(
        created["sections"],
        json!([{ "section": id(&moons), "version": 1, "path": "sections/moons.xml" }])
    );
    assert_eq!(
        created["stimuli"],
        json!([{ "stimulus": id(&passage), "version": 1 }])
    );

    let object = format!("/v1/sections/{}", id(&moons));
    let updated = repository
        .add_version(
            &object,
            "sections/moons.xml",
            &section("moons", "The moons", &item_ref("I2", "../items/q2.xml")),
        )
        .await;
    assert_eq!(updated["version"], 2);
    let object = format!("/v1/tests/{}", id(&created));
    let versioned = repository
        .add_version(&object, "test.xml", &test("planets", &members))
        .await;
    assert_eq!(versioned["version"], 2);
    assert_eq!(
        versioned["sections"],
        json!([{ "section": id(&moons), "version": 2, "path": "sections/moons.xml" }])
    );
    let read = repository.tenant.client.get(&object).await;
    assert_eq!(read.status, StatusCode::OK, "{}", read.text());
    assert_eq!(read.json(), versioned);
}

#[tokio::test]
async fn a_test_whose_section_document_refers_to_an_absent_item_is_refused_naming_the_document() {
    let repository = Repository::new().await;
    repository
        .create(
            "/v1/sections",
            "sections/moons.xml",
            &section("moons", "Moons", &item_ref("I2", "../items/q2.xml")),
        )
        .await;
    let before = repository.content().await;
    let response = repository
        .post(
            "/v1/tests",
            "test.xml",
            &test("planets", &section_ref("M", "sections/moons.xml")),
        )
        .await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_content"))
    );
    assert_eq!(
        response.json()["errors"],
        json!([{ "file": "sections/moons.xml", "detail": "item reference I2 names ../items/q2.xml, which is not an item of the root" }])
    );
    assert_eq!(repository.content().await, before);
}

/// kernel/content-repository#Adaptive section file a CAT engine is not sent
#[tokio::test]
async fn a_test_whose_adaptive_section_names_absent_settings_is_refused_naming_them() {
    let repository = Repository::new().await;
    repository
        .create("/v1/items", "items/q1.xml", &item("q1", "Red planet", None))
        .await;
    let before = repository.content().await;
    let document = format!(
        r#"<qti-assessment-test xmlns="{QTI}" identifier="adaptive-planets" title="Adaptive planets">
  <qti-test-part identifier="P1" navigation-mode="linear" submission-mode="individual">
    <qti-assessment-section identifier="S1" title="Adaptive" visible="true">
      <qti-adaptive-selection>
        <qti-adaptive-engine-ref identifier="engine" href="https://cat.example.org/engines/planets"/>
        <qti-adaptive-settings-ref identifier="settings" href="cat/absent.json"/>
      </qti-adaptive-selection>
      {item_ref}
    </qti-assessment-section>
  </qti-test-part>
</qti-assessment-test>
"#,
        item_ref = item_ref("I1", "items/q1.xml"),
    );
    let response = repository.post("/v1/tests", "test.xml", &document).await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_content")),
        "{}",
        response.text()
    );
    assert_eq!(
        response.json()["errors"],
        json!([{ "file": "test.xml", "detail": "cat/absent.json is not an asset of the root" }])
    );
    assert_eq!(repository.content().await, before, "nothing is stored");
}

/// kernel/content-repository#Adaptive section file a CAT engine is not sent
#[tokio::test]
async fn a_test_whose_section_document_names_absent_adaptive_settings_is_refused_naming_it() {
    let repository = Repository::new().await;
    repository
        .create("/v1/items", "items/q1.xml", &item("q1", "Red planet", None))
        .await;
    let adaptive = format!(
        r#"<qti-assessment-section xmlns="{QTI}" identifier="CAT" title="Adaptive" visible="true">
  <qti-adaptive-selection>
    <qti-adaptive-engine-ref identifier="engine" href="https://cat.example.org/engines/planets"/>
    <qti-adaptive-settings-ref identifier="settings" href="../cat/absent.json"/>
  </qti-adaptive-selection>
  {item_ref}
</qti-assessment-section>
"#,
        item_ref = item_ref("I1", "../items/q1.xml"),
    );
    repository
        .create("/v1/sections", "sections/adaptive.xml", &adaptive)
        .await;
    let before = repository.content().await;
    let document = format!(
        r#"<qti-assessment-test xmlns="{QTI}" identifier="adaptive-planets" title="Adaptive planets">
  <qti-test-part identifier="P1" navigation-mode="linear" submission-mode="individual">
    {section_ref}
  </qti-test-part>
</qti-assessment-test>
"#,
        section_ref = section_ref("A", "sections/adaptive.xml"),
    );
    let response = repository.post("/v1/tests", "test.xml", &document).await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_content")),
        "{}",
        response.text()
    );
    assert_eq!(
        response.json()["errors"],
        json!([{
            "file": "sections/adaptive.xml",
            "detail": "../cat/absent.json is not an asset of the root"
        }])
    );
    assert_eq!(repository.content().await, before, "nothing is stored");
}

/// kernel/content-repository#Test whose section documents take too much memory
#[tokio::test]
async fn a_test_whose_section_documents_take_too_much_memory_is_refused() {
    let tenant = Tenant::new(&["content:read", "content:write"]).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    let rubric = format!(
        r#"<qti-rubric-block use="instructions" view="candidate"><qti-content-body>{}</qti-content-body></qti-rubric-block>"#,
        "<p/>".repeat(90_000)
    );
    let mut members = String::new();
    for name in ["one", "two"] {
        let path = format!("{name}.xml");
        let document = section(name, "Planets", &rubric);
        let created = client
            .post_document("/v1/sections", &root, &path, &document, None)
            .await;
        assert_eq!(created.status, StatusCode::CREATED, "{}", created.text());
        members.push_str(&section_ref(&format!("r-{name}"), &path));
    }
    let refused = client
        .post_document(
            "/v1/tests",
            &root,
            "test.xml",
            &test("planets", &members),
            None,
        )
        .await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_content"))
    );
    assert_eq!(refused.json()["errors"][0]["file"], "two.xml");
}
