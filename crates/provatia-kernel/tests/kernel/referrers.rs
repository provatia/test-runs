//! What refers to a content object: the tests, sections, and items whose
//! latest versions hold a version of it.

use reqwest::StatusCode;
use serde_json::{Value, json};

use crate::support::documents::{
    ITEM_TYPE, SECTION_TYPE, STIMULUS_TYPE, TEST_TYPE, item, item_ref, package, section,
    section_ref, stimulus, test,
};
use crate::support::{Tenant, TenantClient, assert_constant};

const SCOPES: [&str; 2] = ["content:read", "content:write"];

/// Stores `document` at `path` of `root` through `collection`, and returns
/// the identifier of its content object.
async fn stored(
    client: &TenantClient,
    root: &str,
    collection: &str,
    path: &str,
    document: &str,
) -> String {
    let created = client
        .post_document(collection, root, path, document, None)
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.text());
    created.created_id()
}

/// The title, the version, and the versions it refers to of each content
/// object that refers to `content`, in the list's order.
async fn referring(client: &TenantClient, content: &str) -> Vec<Value> {
    let listed = client
        .get(&format!("/v1/content/{content}/references"))
        .await;
    assert_eq!(listed.status, StatusCode::OK, "{}", listed.text());
    listed.json()["data"]
        .as_array()
        .expect("a page has data")
        .iter()
        .map(|each| {
            json!([
                each["id"],
                each["kind"],
                each["version"],
                each["referenced_versions"]
            ])
        })
        .collect()
}

/// The string that `member` is.
fn text(member: &Value) -> &str {
    member.as_str().expect("the member is a string")
}

/// kernel/content-repository#Item of two tests
#[tokio::test]
async fn an_item_is_referred_to_by_the_tests_whose_latest_versions_pin_it() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    let q1 = item("q1", "Red planet", None);
    let question = stored(client, &root, "/v1/items", "q1.xml", &q1).await;
    let other = item("q2", "Moons of Mars", None);
    stored(client, &root, "/v1/items", "q2.xml", &other).await;
    let of_q1 = item_ref("I1", "q1.xml");
    let first = stored(client, &root, "/v1/tests", "t1.xml", &test("t1", &of_q1)).await;
    let left = stored(client, &root, "/v1/tests", "t3.xml", &test("t3", &of_q1)).await;
    let versions = format!("/v1/items/{question}/versions");
    stored(client, &root, &versions, "q1.xml", &q1).await;
    let second = stored(client, &root, "/v1/tests", "t2.xml", &test("t2", &of_q1)).await;
    let without = test("t3", &item_ref("I1", "q2.xml"));
    stored(
        client,
        &root,
        &format!("/v1/tests/{left}/versions"),
        "t3.xml",
        &without,
    )
    .await;

    assert_eq!(
        referring(client, &question).await,
        [
            json!([first, "test", 1, [1]]),
            json!([second, "test", 1, [2]])
        ]
    );
    assert_eq!(referring(client, &first).await, [] as [Value; 0]);
    let references = format!("/v1/content/{question}/references");
    let listed = client.get(&references).await.json();
    assert_eq!(listed["data"][0]["qti_identifier"], "t1");
}

/// kernel/content-repository#Items of a stimulus
#[tokio::test]
async fn a_stimulus_is_referred_to_by_the_items_that_present_it() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let presenting = |name: &str| {
        (
            ITEM_TYPE,
            format!("items/{name}.xml"),
            item(name, name, Some("../stimuli/passage.xml")),
        )
    };
    let imported = client
        .import(&package(&[
            (
                STIMULUS_TYPE,
                "stimuli/passage.xml".to_owned(),
                stimulus("passage", "The red planet"),
            ),
            presenting("q1"),
            presenting("q2"),
            ("webcontent", "images/mars.png".to_owned(), String::new()),
        ]))
        .await;
    assert_eq!(imported.status, StatusCode::CREATED, "{}", imported.text());
    let imported = imported.json();
    let (root, passage) = (&imported["root"], &imported["stimuli"][0]["id"]);
    let (root, passage) = (text(root), text(passage));
    let q3 = item("q3", "q3", Some("../stimuli/passage.xml"));
    let third = stored(client, root, "/v1/items", "items/q3.xml", &q3).await;
    let expected = |version: i32| {
        [
            &imported["items"][0]["id"],
            &imported["items"][1]["id"],
            &json!(third),
        ]
        .map(|id| json!([id, "item", 1, [version]]))
    };
    assert_eq!(referring(client, passage).await, expected(1));

    let revised = stimulus("passage", "The rusty planet");
    let versions = format!("/v1/stimuli/{passage}/versions");
    stored(client, root, &versions, "stimuli/passage.xml", &revised).await;
    assert_eq!(referring(client, passage).await, expected(2));

    let alone = item("q3", "q3", None);
    let versions = format!("/v1/items/{third}/versions");
    stored(client, root, &versions, "items/q3.xml", &alone).await;
    let deleted = text(&imported["items"][0]["id"]);
    let deleted = client.delete(&format!("/v1/items/{deleted}")).await;
    assert_eq!(deleted.status, StatusCode::NO_CONTENT, "{}", deleted.text());
    assert_eq!(referring(client, passage).await, expected(2)[1..2]);
}

/// A test refers to an item through a section document too, and a section
/// document to the version of an item that its root holds placed.
#[tokio::test]
async fn an_item_is_referred_to_by_a_section_and_by_the_test_that_holds_it() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    let q1 = item("q1", "Red planet", None);
    let question = stored(client, &root, "/v1/items", "q1.xml", &q1).await;
    let placed = client
        .post_json(
            "/v1/roots",
            &json!({ "items": [{ "item": question }] }),
            None,
        )
        .await
        .json();
    let (other, path) = (&placed["id"], &placed["items"][0]["path"]);
    let (other, path) = (text(other), text(path));
    let versions = format!("/v1/items/{question}/versions");
    stored(client, &root, &versions, "q1.xml", &q1).await;

    let planets = section("planets", "Planets", &item_ref("I1", path));
    let planets = stored(client, other, "/v1/sections", "planets.xml", &planets).await;
    let of_section = test("t1", &section_ref("S", "planets.xml"));
    let of_section = stored(client, other, "/v1/tests", "t1.xml", &of_section).await;

    let expected = json!([of_section, "test", 1, [1]]);
    assert_eq!(
        referring(client, &question).await,
        [json!([planets, "section", 1, [1]]), expected.clone()]
    );
    assert_eq!(referring(client, &planets).await, [expected]);
}

/// kernel/content-repository#Object of another tenant
#[tokio::test]
async fn what_refers_to_an_object_of_another_tenant_is_not_found() {
    let tenant = Tenant::new(&SCOPES).await;
    let other = tenant.other_tenant(&SCOPES).await;
    let root = other.create_root().await;
    let q1 = item("q1", "Red planet", None);
    let question = stored(&other, &root, "/v1/items", "q1.xml", &q1).await;
    let malformed = [root.as_str(), "itm_mars", "mars"];
    for id in [question.as_str()].into_iter().chain(malformed) {
        let path = format!("/v1/content/{id}/references");
        let refused = tenant.client.get(&path).await;
        assert_eq!(
            (refused.status, refused.code()),
            (StatusCode::NOT_FOUND, json!("not_found")),
            "{id}"
        );
    }
}

/// The growth test of the list, on an item of 2 tests and on one of 40.
#[tokio::test]
async fn a_page_of_what_refers_to_an_item_sends_as_many_statements_for_forty_tests_as_for_two() {
    let tenant = Tenant::logging_statements(&SCOPES).await;
    let client = &tenant.client;
    let mut sent = Vec::new();
    for tests in [2, 40] {
        let name = format!("q{tests}");
        let mut resources = vec![
            (ITEM_TYPE, "q.xml".to_owned(), item(&name, &name, None)),
            (
                SECTION_TYPE,
                "s.xml".to_owned(),
                section(&name, &name, &item_ref("I1", "q.xml")),
            ),
        ];
        resources.extend((1..=tests).map(|number| {
            (
                TEST_TYPE,
                format!("t{number}.xml"),
                test(&format!("{name}-{number}"), &item_ref("I1", "q.xml")),
            )
        }));
        let imported = client.import(&package(&resources)).await;
        assert_eq!(imported.status, StatusCode::CREATED, "{}", imported.text());
        let question = imported.json()["items"][0]["id"].clone();
        let path = format!("/v1/content/{}/references", text(&question));
        let listed = client.follow_cursors(&path, 7, async || ()).await;
        let mut ids: Vec<&Value> = listed.iter().map(|each| &each["id"]).collect();
        ids.dedup();
        assert_eq!(ids.len(), tests + 1);
        let (page, statements) = tenant.statements_of(client.get(&path)).await;
        assert_eq!(
            page.json()["data"].as_array().map(Vec::len),
            Some(tests + 1)
        );
        sent.push(statements);
    }
    assert_constant("a page of what refers to an item", &sent[0], &sent[1]);
}
