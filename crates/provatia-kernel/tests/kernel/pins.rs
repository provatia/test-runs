//! Creating tests at a root and path, and what each test version pins: the
//! latest version at the path each of its references names in its root.

use std::fmt::Write;

use reqwest::StatusCode;
use serde_json::{Value, json};

use crate::support::documents::{
    ITEM_TYPE, QTI, SECTION_TYPE, STIMULUS_TYPE, TEST_TYPE, item, item_ref, package, section,
    section_ref, stimulus, test,
};
use crate::support::{Checked, Tenant};

/// A tenant that may read and write content, with a root of its own.
struct Repository {
    tenant: Tenant,
    root: String,
}

impl Repository {
    /// A new tenant that may read and write content, and a new root.
    async fn new() -> Self {
        let tenant = Tenant::new(&["content:read", "content:write"]).await;
        let root = tenant.client.create_root().await;
        Self { tenant, root }
    }

    /// Asks to create a content object from `document` at `path` in the root.
    async fn post(&self, path: &str, document: &str) -> Checked {
        self.tenant
            .client
            .create_content(&self.root, path, document, None)
            .await
    }

    /// Creates a content object from `document` at `path` in the root,
    /// returning its representation.
    async fn create(&self, path: &str, document: &str) -> Value {
        let response = self.post(path, document).await;
        assert_eq!(response.status, StatusCode::CREATED, "{}", response.text());
        response.json()
    }

    /// Stores `document` at `path` in the root as the next version of
    /// `object`, returning its representation.
    async fn add_version(&self, object: &Value, path: &str, document: &str) -> Value {
        let response = self
            .tenant
            .client
            .create_version(id(object), &self.root, path, document, None)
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
async fn a_test_created_in_a_root_pins_the_item_at_the_path_it_refers_to() {
    let repository = Repository::new().await;
    let q1 = repository
        .create("items/q1.xml", &item("q1", "Red planet", None))
        .await;
    let response = repository
        .post(
            "test.xml",
            &test("planets", &item_ref("I1", "items/q1.xml")),
        )
        .await;
    assert_eq!(response.status, StatusCode::CREATED);
    let created = response.json();
    let location = response.header("location");
    assert_eq!(location, format!("/v1/content/{}", id(&created)));
    assert_eq!(
        (&created["version"], &created["root"], &created["path"]),
        (&json!(1), &json!(repository.root), &json!("test.xml"))
    );
    assert_eq!(pinned_items(&created), [("I1", id(&q1), 1)]);
    let retrieved = repository.tenant.client.get(location).await;
    assert_eq!(retrieved.json(), created);
}

/// kernel/content-repository#Item updated after the test is created
/// kernel/content-repository#Test read as of an earlier version
#[tokio::test]
async fn a_test_version_pins_the_item_version_of_its_time_and_is_read_with_it_later() {
    let repository = Repository::new().await;
    let q1 = repository
        .create("items/q1.xml", &item("q1", "Red planet", None))
        .await;
    let document = test("planets", &item_ref("I1", "items/q1.xml"));
    let first = repository.create("test.xml", &document).await;
    repository
        .add_version(&q1, "items/q1.xml", &item("q1", "The red planet", None))
        .await;
    let read = async |query: &str| {
        let client = &repository.tenant.client;
        client
            .get(&format!("/v1/content/{}{query}", id(&first)))
            .await
    };
    assert_eq!(pinned_items(&read("").await.json()), [("I1", id(&q1), 1)]);

    let second = repository.add_version(&first, "test.xml", &document).await;
    assert_eq!(pinned_items(&second), [("I1", id(&q1), 2)]);
    assert_eq!(read("").await.json(), second);
    assert_eq!(read("?version=1").await.json(), first);
    assert_eq!(read("?version=3").await.code(), "not_found");
    let refused = read("?version=0").await;
    assert_eq!(refused.code(), "invalid_request");
    assert_eq!(refused.json()["errors"][0]["field"], "version");
}

/// kernel/content-repository#Item updated twice at one path
#[tokio::test]
async fn a_test_pins_the_latest_version_at_a_path_updated_twice() {
    let repository = Repository::new().await;
    let q1 = repository
        .create("items/q1.xml", &item("q1", "Red planet", None))
        .await;
    for title in ["The red planet", "Mars"] {
        repository
            .add_version(&q1, "items/q1.xml", &item("q1", title, None))
            .await;
    }
    let created = repository
        .create(
            "test.xml",
            &test("planets", &item_ref("I1", "items/q1.xml")),
        )
        .await;
    assert_eq!(pinned_items(&created), [("I1", id(&q1), 3)]);
}

/// kernel/content-repository#Unresolved reference
#[tokio::test]
async fn a_test_referring_to_an_absent_item_is_refused_naming_the_reference() {
    let repository = Repository::new().await;
    repository
        .create("items/q1.xml", &item("q1", "Red planet", None))
        .await;
    let before = repository.content().await;
    let members = [
        item_ref("I1", "items/q1.xml"),
        item_ref("I2", "items/absent.xml"),
        item_ref("I3", "../outside.xml"),
    ]
    .concat();
    let response = repository
        .post("test.xml", &test("planets", &members))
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
        .create("items/q1.xml", &item("q1", "Red planet", None))
        .await;
    let before = repository.content().await;
    let member = r#"<qti-assessment-item-ref identifier="I1" href="items/q1.xml"><qti-pre-condition><qti-is-null><qti-variable identifier="I1.NOPE"/></qti-is-null></qti-pre-condition></qti-assessment-item-ref>"#;
    let response = repository.post("test.xml", &test("planets", member)).await;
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
            "stimuli/passage.xml",
            &stimulus("passage", "The red planet"),
        )
        .await;
    let q1 = repository
        .create(
            "items/q1.xml",
            &item("q1", "Red planet", Some("../stimuli/passage.xml")),
        )
        .await;
    let q2 = repository
        .create("items/q2.xml", &item("q2", "Moons", None))
        .await;
    let moons = repository
        .create(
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
        .create("test.xml", &test("planets", &members))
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

    let updated = repository
        .add_version(
            &moons,
            "sections/moons.xml",
            &section("moons", "The moons", &item_ref("I2", "../items/q2.xml")),
        )
        .await;
    assert_eq!(updated["version"], 2);
    let versioned = repository
        .add_version(&created, "test.xml", &test("planets", &members))
        .await;
    assert_eq!(versioned["version"], 2);
    assert_eq!(
        versioned["sections"],
        json!([{ "section": id(&moons), "version": 2, "path": "sections/moons.xml" }])
    );
    let object = format!("/v1/content/{}", id(&created));
    let read = repository.tenant.client.get(&object).await;
    assert_eq!(read.json(), versioned);
}

/// kernel/content-repository#Adaptive section file a CAT engine is not sent
#[tokio::test]
async fn a_test_whose_adaptive_section_names_absent_settings_is_refused_naming_them() {
    let repository = Repository::new().await;
    repository
        .create("items/q1.xml", &item("q1", "Red planet", None))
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
    let response = repository.post("test.xml", &document).await;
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
        .create("items/q1.xml", &item("q1", "Red planet", None))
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
    repository.create("sections/adaptive.xml", &adaptive).await;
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
    let response = repository.post("test.xml", &document).await;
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

/// Asserts that `answer` refuses the document `file`, and no other, with a
/// detail that begins as `taken` does and states the limit `limit`.
fn refused_for_its_size(answer: &Checked, file: &str, (taken, limit): (&str, &str)) {
    assert_eq!(
        (answer.status, answer.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_content")),
        "{}",
        answer.text()
    );
    let errors = &answer.json()["errors"];
    assert_eq!(errors.as_array().map(Vec::len), Some(1), "{errors}");
    assert_eq!(errors[0]["file"], file, "{errors}");
    let detail = errors[0]["detail"].as_str().expect("a detail");
    assert!(detail.starts_with(taken), "{detail}");
    assert!(detail.contains(limit), "{detail}");
}

/// Asserts that `answer` refuses the document `file` for the memory that it
/// takes.
fn refused_for_its_memory(answer: &Checked, file: &str) {
    refused_for_its_size(answer, file, ("takes ", "may take 128 MiB"));
}

/// Asserts that `answer` refuses what was sent for the number of versions
/// that it leads to.
pub(crate) fn refused_for_its_pins(answer: &Checked) {
    assert_eq!(
        (answer.status, answer.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_content")),
        "{}",
        answer.text()
    );
    let detail = answer.json()["detail"].clone();
    let limit = |detail: &str| detail.contains("more than 100,000 items");
    assert!(detail.as_str().is_some_and(limit), "{detail}");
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
        let created = client.create_content(&root, &path, &document, None).await;
        assert_eq!(created.status, StatusCode::CREATED, "{}", created.text());
        members.push_str(&section_ref(&format!("r-{name}"), &path));
    }
    let created = client
        .create_content(&root, "test.xml", &test("planets", &members), None)
        .await;
    refused_for_its_memory(&created, "test.xml");
}

/// kernel/content-repository#Item whose stimuli take too much memory
#[tokio::test]
async fn an_item_whose_stimuli_take_too_much_memory_is_refused() {
    let tenant = Tenant::new(&["content:read", "content:write"]).await;
    let client = &tenant.client;
    let body = format!("<qti-stimulus-body><div>{}</div>", "<p/>".repeat(90_000));
    let mut resources = Vec::new();
    let mut references = String::new();
    for name in ["one", "two"] {
        let passage = stimulus(name, "Mars").replace("<qti-stimulus-body>", &body);
        resources.push((STIMULUS_TYPE, format!("{name}.xml"), passage));
        let _ = write!(
            references,
            r#"<qti-assessment-stimulus-ref identifier="{name}" href="{name}.xml"/>"#
        );
    }
    let question = item("q1", "Mars", None)
        .replace("<qti-item-body>", &format!("{references}<qti-item-body>"));
    let imported = client.import(&package(&resources)).await;
    assert_eq!(imported.status, StatusCode::CREATED, "{}", imported.text());
    let root = imported.json()["root"].as_str().expect("a root").to_owned();
    let created = client
        .create_content(&root, "q1.xml", &question, None)
        .await;
    refused_for_its_memory(&created, "q1.xml");
    resources.push((ITEM_TYPE, "q1.xml".to_owned(), question));
    refused_for_its_memory(&client.import(&package(&resources)).await, "q1.xml");
}

/// kernel/content-repository#Test of items that take too much memory
/// kernel/content-repository#Section document that leads to too much
#[tokio::test]
async fn a_test_or_a_section_of_items_that_take_too_much_memory_is_refused() {
    let tenant = Tenant::new(&["content:read", "content:write"]).await;
    let client = &tenant.client;
    let names = ["q1", "q2", "q3"];
    let large = |name: &str| {
        let body = format!("<qti-item-body><div>{}</div>", "<p/>".repeat(50_000));
        item(name, "Mars", None).replace("<qti-item-body>", &body)
    };
    let items: Vec<_> = names
        .iter()
        .map(|name| (ITEM_TYPE, format!("{name}.xml"), large(name)))
        .collect();
    let references: String = names
        .iter()
        .map(|name| item_ref(&format!("r-{name}"), &format!("{name}.xml")))
        .collect();
    let set = section("set", "Planets", &references);
    let planets = test("planets", &references);
    let before = client.content().await;
    for (kind, path, document) in [
        (TEST_TYPE, "test.xml", &planets),
        (SECTION_TYPE, "set.xml", &set),
    ] {
        let holder = (kind, path.to_owned(), document.clone());
        let resources: Vec<_> = items.iter().cloned().chain([holder]).collect();
        refused_for_its_memory(&client.import(&package(&resources)).await, path);
    }
    assert_eq!(client.content().await, before, "nothing is stored");

    let imported = client.import(&package(&items)).await;
    assert_eq!(imported.status, StatusCode::CREATED, "{}", imported.text());
    let root = imported.json()["root"].as_str().expect("a root").to_owned();
    for (path, document) in [("test.xml", &planets), ("set.xml", &set)] {
        let created = client.create_content(&root, path, document, None).await;
        refused_for_its_memory(&created, path);
    }

    // A section document names the latest version at each path, so its items
    // may outgrow it once it is stored.
    let root = client.create_root().await;
    let small = names.map(|name| item(&format!("small-{name}"), "Mars", None));
    let paths = names.map(|name| format!("{name}.xml"));
    let ids = client
        .create_each(&root, paths.iter().map(String::as_str).zip(small))
        .await;
    let set = client.create_content(&root, "set.xml", &set, None).await;
    let description = format!("/v1/content/{}/versions/1/description", set.created_id());
    let described = client.get(&description).await;
    assert_eq!(described.status, StatusCode::OK, "{}", described.text());
    for ((id, path), name) in ids.iter().zip(&paths).zip(names) {
        let document = large(&format!("small-{name}"));
        let grown = client
            .create_version(id, &root, path, &document, None)
            .await;
        assert_eq!(grown.status, StatusCode::CREATED, "{}", grown.text());
    }
    refused_for_its_memory(&client.get(&description).await, "set.xml");
}

/// Nine references to a passage of a million letters pass 8 MiB of text, and
/// eight do not.
///
/// kernel/content-repository#Item that refers to a long stimulus many times
/// kernel/content-repository#Stimulus that grew since its item was stored
#[tokio::test]
async fn an_item_of_too_much_text_with_its_stimuli_is_refused() {
    let tenant = Tenant::new(&["content:read", "content:write"]).await;
    let client = &tenant.client;
    let passage = |letters: usize| {
        let text = format!("<p>{} Mars has", "a".repeat(letters));
        stimulus("passage", "Mars").replace("<p>Mars has", &text)
    };
    let question = |references: usize| {
        let mut named = String::new();
        for number in 0..references {
            let _ = write!(
                named,
                r#"<qti-assessment-stimulus-ref identifier="M{number}" href="passage.xml"/>"#
            );
        }
        named.push_str("<qti-item-body>");
        item("q1", "Mars", None).replace("<qti-item-body>", &named)
    };
    let refused = |answer: &Checked| {
        refused_for_its_size(answer, "q1.xml", ("holds 9 MiB of text", "may hold 8 MiB"));
    };
    let packaged = package(&[
        (STIMULUS_TYPE, "passage.xml".to_owned(), passage(1_000_000)),
        (ITEM_TYPE, "q1.xml".to_owned(), question(9)),
    ]);
    refused(&client.import(&packaged).await);

    let root = client.create_root().await;
    let stored = [("passage.xml", passage(1_000_000))];
    let passage_id = client.create_each(&root, stored).await.remove(0);
    let sent = question(9);
    refused(&client.create_content(&root, "q1.xml", &sent, None).await);
    client.create_each(&root, [("q1.xml", question(8))]).await;
    let grown = client
        .create_version(&passage_id, &root, "passage.xml", &passage(1_100_000), None)
        .await;
    assert_eq!(grown.status, StatusCode::CREATED, "{}", grown.text());
    let document = test("planets", &item_ref("I1", "q1.xml"));
    let created = client
        .create_content(&root, "test.xml", &document, None)
        .await;
    refused(&created);
}

/// kernel/content-repository#Tests that share a large section document
#[tokio::test]
async fn a_package_whose_tests_lead_to_too_many_versions_is_refused() {
    let tenant = Tenant::new(&["content:read", "content:write"]).await;
    let references: String = (0..1_000)
        .map(|number| item_ref(&format!("r{number}"), "q1.xml"))
        .collect();
    let mut resources = vec![
        (ITEM_TYPE, "q1.xml".to_owned(), item("q1", "Mars", None)),
        (
            SECTION_TYPE,
            "set.xml".to_owned(),
            section("set", "Planets", &references),
        ),
    ];
    for number in 0..100 {
        let document = test(&format!("t{number}"), &section_ref("M", "set.xml"));
        resources.push((TEST_TYPE, format!("t{number}.xml"), document));
    }
    let refused = tenant.client.import(&package(&resources)).await;
    refused_for_its_pins(&refused);
    assert_eq!(tenant.client.content().await, json!({ "data": [] }));
}
