//! What a version of a test pins in an earlier version than there is.

use reqwest::StatusCode;
use serde_json::{Value, json};

use crate::support::documents::{
    ITEM_TYPE, STIMULUS_TYPE, item, item_ref, package, section, section_ref, stimulus, test,
};
use crate::support::{Tenant, TenantClient};

/// Creates a content object from `document` at `path` of `root`, and returns
/// its identifier.
async fn create(client: &TenantClient, (root, path): (&str, &str), document: &str) -> String {
    let created = client.create_content(root, path, document, None).await;
    created.created_id()
}

/// Stores `document` at `path` of `root` as the next version of `content`.
async fn revise(client: &TenantClient, content: &str, (root, path): (&str, &str), document: &str) {
    let stored = client
        .create_version(content, root, path, document, None)
        .await;
    assert_eq!(stored.status, StatusCode::CREATED, "{}", stored.text());
}

/// What version `version` of `test` names, a page of `limit` at a time.
async fn superseded(client: &TenantClient, test: &str, version: u32, limit: u32) -> Vec<Value> {
    let path = format!("/v1/content/{test}/versions/{version}/superseded-content?limit={limit}");
    let (mut named, mut next) = (Vec::new(), String::new());
    loop {
        let page = client.get(&format!("{path}{next}")).await;
        assert_eq!(page.status, StatusCode::OK, "{}", page.text());
        let page = page.json();
        let data = page["data"].as_array().expect("a page has data");
        named.extend(data.iter().cloned());
        let Some(cursor) = page["next_cursor"].as_str() else {
            return named;
        };
        next = format!("&cursor={cursor}");
    }
}

/// kernel/content-repository#Question, passage, and section revised after the test
/// kernel/content-repository#Same document stored again
#[tokio::test]
async fn a_version_of_a_test_names_what_it_pins_in_an_earlier_version_than_there_is() {
    let tenant = Tenant::new(&["content:read", "content:write"]).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    let at = |path| (root.as_str(), path);
    let about = |title: &str| item("q1", title, Some("passage.xml"));
    let of_moons = item_ref("I2", "q2.xml");
    let passage = stimulus("passage", "The red planet");
    let passage = create(client, at("passage.xml"), &passage).await;
    let first = create(client, at("q1.xml"), &about("Red planet")).await;
    let moon = item("q2", "Moon", None);
    let second = create(client, at("q2.xml"), &moon).await;
    let moons = section("moons", "Moons", &of_moons);
    let moons = create(client, at("moons.xml"), &moons).await;
    let whole = item_ref("I1", "q1.xml") + &section_ref("M", "moons.xml");
    let whole = test("planets", &whole);
    let planets = create(client, at("test.xml"), &whole).await;
    revise(client, &second, at("q2.xml"), &moon).await;
    assert_eq!(superseded(client, &planets, 1, 100).await, [json!(null); 0]);

    let revised = stimulus("passage", "The rusty planet");
    revise(client, &passage, at("passage.xml"), &revised).await;
    revise(client, &first, at("q1.xml"), &about("Rusty planet")).await;
    let revised = section("moons", "The moons", &of_moons);
    revise(client, &moons, at("moons.xml"), &revised).await;
    let named = |id: &str, kind: &str, title: &str| json!({ "id": id, "kind": kind, "title": title, "version": 1, "latest_version": 2 });
    let expected = [
        named(&passage, "stimulus", "The red planet"),
        named(&first, "item", "Red planet"),
        named(&moons, "section", "Moons"),
    ];
    assert_eq!(superseded(client, &planets, 1, 2).await, expected);

    revise(client, &planets, at("test.xml"), &whole).await;
    assert_eq!(superseded(client, &planets, 2, 100).await, [json!(null); 0]);
    assert_eq!(superseded(client, &planets, 1, 100).await, expected);
}

/// kernel/content-repository#Picture revised beneath the same document
#[tokio::test]
async fn an_item_whose_picture_was_revised_is_named_though_its_document_is_the_same() {
    let tenant = Tenant::new(&["content:read", "content:write"]).await;
    let client = &tenant.client;
    let shown = r#"<qti-item-body><p><img src="mars.svg" alt="Mars"/></p>"#;
    let mars = item("mars", "Mars", None).replace("<qti-item-body>", shown);
    let of = |colour: &str| {
        let picture = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="9" height="9" fill="{colour}"/>"#
        );
        package(&[
            (ITEM_TYPE, "mars.xml".to_owned(), mars.clone()),
            ("webcontent", "mars.svg".to_owned(), picture),
        ])
    };
    let imported = client.import(&of("red")).await.json();
    let member = |name: &str| imported[name].as_str().expect("a text").to_owned();
    let of_mars = test("planets", &item_ref("I1", "mars.xml"));
    let planets = create(client, (&member("root"), "test.xml"), &of_mars).await;
    client.import(&of("teal")).await;

    let named = superseded(client, &planets, 1, 100).await;
    let item = &imported["items"][0]["id"];
    assert_eq!(
        named,
        [json!({
            "id": item, "kind": "item", "title": "Mars", "version": 1, "latest_version": 2
        })]
    );
}

/// kernel/content-repository#Passage revised beside one of its questions
#[tokio::test]
async fn a_passage_is_named_where_a_question_about_it_finds_a_later_version() {
    let tenant = Tenant::new(&["content:read", "content:write"]).await;
    let client = &tenant.client;
    let passage = |title: &str| {
        let document = stimulus("passage", title);
        (STIMULUS_TYPE, "p.xml".to_owned(), document)
    };
    let about = |name: &str| {
        let document = item(name, name, Some("p.xml"));
        (ITEM_TYPE, format!("{name}.xml"), document)
    };
    let whole = package(&[passage("Moons"), about("one"), about("two")]);
    let first = client.import(&whole).await.json();
    let part = package(&[passage("Moons of Mars"), about("two")]);
    let second = client.import(&part).await.json();

    let items = [0, 1].map(|index| json!({ "item": first["items"][index]["id"] }));
    let placed = json!({ "items": items });
    let placed = client.post_json("/v1/roots", &placed, None).await;
    let (root, placed) = (placed.created_id(), placed.json());
    let [one, two] = [0, 1].map(|index| placed["items"][index]["path"].as_str().expect("a path"));
    let both = test("planets", &(item_ref("I1", one) + &item_ref("I2", two)));
    let planets = create(client, (&root, "test.xml"), &both).await;
    assert_eq!(superseded(client, &planets, 1, 100).await, [json!(null); 0]);

    let passage = second["stimuli"][0]["id"].as_str().expect("an identifier");
    let at = (second["root"].as_str().expect("a root"), "p.xml");
    let revised = stimulus("passage", "The moons of Mars");
    revise(client, passage, at, &revised).await;
    assert_eq!(
        superseded(client, &planets, 1, 100).await,
        [json!({
            "id": passage, "kind": "stimulus", "title": "Moons of Mars", "version": 2, "latest_version": 3
        })]
    );
}

/// kernel/content-repository#Question put back after the test
#[tokio::test]
async fn a_question_put_back_after_the_test_is_named_as_the_version_that_it_is_again() {
    let tenant = Tenant::new(&["content:read", "content:write"]).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    let at = |path| (root.as_str(), path);
    let wrong = item("q1", "Red planet", None);
    let right = wrong.replace("<qti-value>ChoiceB<", "<qti-value>ChoiceA<");
    let question = create(client, at("q1.xml"), &wrong).await;
    revise(client, &question, at("q1.xml"), &right).await;
    let whole = test("planets", &item_ref("I1", "q1.xml"));
    let planets = create(client, at("test.xml"), &whole).await;

    revise(client, &question, at("q1.xml"), &wrong).await;

    let expected = json!({
        "id": question, "kind": "item", "title": "Red planet",
        "version": 2, "latest_version": 3, "restored_version": 1,
    });
    assert_eq!(superseded(client, &planets, 1, 100).await, [expected]);
}
