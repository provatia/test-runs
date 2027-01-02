//! What refers to a content object: the tests, sections, and items whose
//! latest versions hold a version of it, and the deliveries whose tests do.

use reqwest::StatusCode;
use serde_json::{Value, json};

use crate::results::labelled_choice;
use crate::support::documents::{
    ITEM_TYPE, SECTION_TYPE, STIMULUS_TYPE, TEST_TYPE, item, item_ref, package, section,
    section_ref, stimulus, test,
};
use crate::support::{Tenant, TenantClient, assert_constant};

const SCOPES: [&str; 2] = ["content:read", "content:write"];

/// Creates a content object from `document` at `path` of `root`, and returns
/// its identifier.
async fn create(client: &TenantClient, root: &str, path: &str, document: &str) -> String {
    let created = client.create_content(root, path, document, None).await;
    created.created_id()
}

/// Stores `document` at `path` of `root` as the next version of `content`.
async fn revise(client: &TenantClient, content: &str, root: &str, path: &str, document: &str) {
    let stored = client
        .create_version(content, root, path, document, None)
        .await;
    assert_eq!(stored.status, StatusCode::CREATED, "{}", stored.text());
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
    let question = create(client, &root, "q1.xml", &q1).await;
    let other = item("q2", "Moons of Mars", None);
    create(client, &root, "q2.xml", &other).await;
    let of_q1 = item_ref("I1", "q1.xml");
    let first = create(client, &root, "t1.xml", &test("t1", &of_q1)).await;
    let left = create(client, &root, "t3.xml", &test("t3", &of_q1)).await;
    revise(client, &question, &root, "q1.xml", &q1).await;
    let second = create(client, &root, "t2.xml", &test("t2", &of_q1)).await;
    let without = test("t3", &item_ref("I1", "q2.xml"));
    revise(client, &left, &root, "t3.xml", &without).await;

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
        ]))
        .await;
    assert_eq!(imported.status, StatusCode::CREATED, "{}", imported.text());
    let imported = imported.json();
    let (root, passage) = (&imported["root"], &imported["stimuli"][0]["id"]);
    let (root, passage) = (text(root), text(passage));
    let q3 = item("q3", "q3", Some("../stimuli/passage.xml"));
    let third = create(client, root, "items/q3.xml", &q3).await;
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
    revise(client, passage, root, "stimuli/passage.xml", &revised).await;
    assert_eq!(referring(client, passage).await, expected(2));

    let alone = item("q3", "q3", None);
    revise(client, &third, root, "items/q3.xml", &alone).await;
    let deleted = text(&imported["items"][0]["id"]);
    let deleted = client.delete(&format!("/v1/content/{deleted}")).await;
    assert_eq!(deleted.status, StatusCode::NO_CONTENT, "{}", deleted.text());
    assert_eq!(referring(client, passage).await, expected(2)[1..2]);
}

/// A test refers to an item through a section document too, and a section
/// document to the version of an item that its root holds placed.
///
/// kernel/content-repository#Item held through a section
#[tokio::test]
async fn an_item_is_referred_to_by_a_section_and_by_the_test_that_holds_it() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    let q1 = item("q1", "Red planet", None);
    let question = create(client, &root, "q1.xml", &q1).await;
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
    revise(client, &question, &root, "q1.xml", &q1).await;

    let planets = section("planets", "Planets", &item_ref("I1", path));
    let planets = create(client, other, "planets.xml", &planets).await;
    let of_section = test("t1", &section_ref("S", "planets.xml"));
    let of_section = create(client, other, "t1.xml", &of_section).await;

    let expected = json!([of_section, "test", 1, [1]]);
    assert_eq!(
        referring(client, &question).await,
        [json!([planets, "section", 1, [1]]), expected.clone()]
    );
    assert_eq!(referring(client, &planets).await, [expected]);
    let through = async |content: &str| {
        let path = format!("/v1/content/{content}/references");
        let listed = client.get(&path).await.json();
        let referring = listed["data"].as_array().expect("a page has data").clone();
        referring
            .iter()
            .map(|each| each.get("through").cloned())
            .collect::<Vec<_>>()
    };
    let planets = json!([{ "id": planets, "title": "Planets", "referenced_versions": [1] }]);
    assert_eq!(through(&question).await, [None, Some(planets)]);
    assert_eq!(through(text(&json!(of_section))).await, [None; 0]);
}

/// kernel/content-repository#Object of another tenant
#[tokio::test]
async fn what_refers_to_an_object_of_another_tenant_is_not_found() {
    let tenant = Tenant::new(&SCOPES).await;
    let other = tenant.other_tenant(&SCOPES).await;
    let root = other.create_root().await;
    let q1 = item("q1", "Red planet", None);
    let question = create(&other, &root, "q1.xml", &q1).await;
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

/// The scopes of a client that delivers what it stores.
const DELIVERING: [&str; 4] = [
    "content:read",
    "content:write",
    "deliveries:read",
    "deliveries:write",
];

/// The deliveries of `item`, each with the versions of it that score it and
/// whether it is annulled there, read `limit` at a time.
async fn deliveries_of(client: &TenantClient, item: &str, limit: usize) -> Vec<(String, Value)> {
    let path = format!("/v1/content/{item}/deliveries");
    let listed = client.follow_cursors(&path, limit, async || ()).await;
    listed
        .iter()
        .map(|each| {
            let scored = json!([each["versions"], each["annulled"]]);
            (text(&each["delivery"]).to_owned(), scored)
        })
        .collect()
}

/// The version 2 of the test holds the question no more, and a delivery of it
/// is not one of the question's; one that is deleted is none any more.
///
/// kernel/content-repository#Item of two deliveries, one of them rescored
/// kernel/content-repository#Item annulled in one of its deliveries
#[tokio::test]
async fn an_item_names_its_deliveries_with_the_version_that_scores_each() {
    let tenant = Tenant::new(&DELIVERING).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    let q1 = labelled_choice("q1", 1);
    let question = create(client, &root, "q1.xml", &q1).await;
    create(client, &root, "q2.xml", &item("q2", "Moons", None)).await;
    let holding = test("t1", &item_ref("I1", "q1.xml"));
    let of_question = create(client, &root, "t1.xml", &holding).await;
    let first = client.deliver_test(&of_question).await;
    let second = client.deliver_test(&of_question).await;
    let deleted = client.deliver_test(&of_question).await;
    revise(client, &question, &root, "q1.xml", &q1).await;
    let without = test("t1", &item_ref("I1", "q2.xml"));
    revise(client, &of_question, &root, "t1.xml", &without).await;
    let exchanged = json!({ "test_version": 2 });
    client.deliver_test_with(&of_question, &exchanged).await;
    let rescored = client
        .post_json(
            &format!("/v1/deliveries/{first}/rescoring"),
            &json!({ "item": question, "version": 2 }),
            None,
        )
        .await;
    assert_eq!(rescored.status, StatusCode::ACCEPTED, "{}", rescored.text());
    let removed = client.delete(&format!("/v1/deliveries/{deleted}")).await;
    assert_eq!(removed.status, StatusCode::ACCEPTED, "{}", removed.text());

    let mut expected = [
        (second, json!([[1], false])),
        (first.clone(), json!([[2], false])),
    ];
    assert_eq!(deliveries_of(client, &question, 100).await, expected);
    assert_eq!(deliveries_of(client, &question, 1).await, expected);
    let path = format!("/v1/deliveries/{first}/rescoring");
    let annulled = json!({ "item": question, "annulled": true });
    let annulled = client.post_json(&path, &annulled, None).await;
    assert_eq!(annulled.status, StatusCode::ACCEPTED, "{}", annulled.text());
    expected[1].1 = json!([[2], true]);
    assert_eq!(deliveries_of(client, &question, 100).await, expected);

    let other = tenant.other_tenant(&DELIVERING).await;
    for (reader, id) in [(&other, &question), (client, &of_question)] {
        let path = format!("/v1/content/{id}/deliveries");
        let refused = reader.get(&path).await;
        assert_eq!(
            (refused.status, refused.code()),
            (StatusCode::NOT_FOUND, json!("not_found")),
            "{id}"
        );
    }
}

/// kernel/content-repository#Passage of three deliveries
#[tokio::test]
async fn a_passage_names_its_deliveries_with_the_version_that_who_starts_next_is_presented() {
    let tenant = Tenant::new(&DELIVERING).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    let passage = |title: &str| stimulus("p", title);
    let moons = create(client, &root, "p.xml", &passage("Moons")).await;
    for name in ["q1", "q2"] {
        let question = item(name, name, Some("p.xml"));
        create(client, &root, &format!("{name}.xml"), &question).await;
    }
    let holding = test("t1", &item_ref("I1", "q1.xml"));
    let of_moons = create(client, &root, "t1.xml", &holding).await;
    let first = client.deliver_test(&of_moons).await;
    let second = client.deliver_test(&of_moons).await;
    revise(client, &moons, &root, "p.xml", &passage("Two moons")).await;
    revise(client, &of_moons, &root, "t1.xml", &holding).await;
    let latest = json!({ "test_version": 2 });
    let third = client.deliver_test_with(&of_moons, &latest).await;
    assert_eq!(
        deliveries_of(client, &moons, 100).await,
        [
            (third.clone(), json!([[2], false])),
            (second.clone(), json!([[1], false])),
            (first.clone(), json!([[1], false])),
        ]
    );
    let path = format!("/v1/deliveries/{first}/rescoring");
    let rescored = client.post_json(&path, &latest, None).await;
    assert_eq!(rescored.status, StatusCode::ACCEPTED, "{}", rescored.text());
    assert_eq!(
        deliveries_of(client, &moons, 1).await,
        [
            (third, json!([[2], false])),
            (second, json!([[1], false])),
            (first, json!([[2], false])),
        ]
    );
}

/// The growth test of the list, on an item and its stimulus of 2 deliveries and
/// on those of 40.
#[tokio::test]
async fn a_page_of_the_deliveries_of_content_sends_as_many_statements_for_forty_as_for_two() {
    let tenant = Tenant::logging_statements(&DELIVERING).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    let mut sent = Vec::new();
    for deliveries in [2, 40] {
        let name = format!("q{deliveries}");
        let path = format!("{name}.xml");
        let passage = format!("p{path}");
        let document = stimulus(&format!("p{name}"), &name);
        let stimulus_id = create(client, &root, &passage, &document).await;
        let document = item(&name, &name, Some(&passage));
        let question = create(client, &root, &path, &document).await;
        let of_question = test(&format!("t{deliveries}"), &item_ref("I1", &path));
        let of_question = create(client, &root, &format!("t{path}"), &of_question).await;
        for _ in 0..deliveries {
            client.deliver_test(&of_question).await;
        }
        for content in [question, stimulus_id] {
            let path = format!("/v1/content/{content}/deliveries");
            let (page, statements) = tenant.statements_of(client.get(&path)).await;
            assert_eq!(
                page.json()["data"].as_array().map(Vec::len),
                Some(deliveries)
            );
            sent.push(statements);
        }
    }
    assert_constant("a page of an item's deliveries", &sent[0], &sent[2]);
    assert_constant("a page of a stimulus's deliveries", &sent[1], &sent[3]);
}
