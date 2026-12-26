//! The topic of an item, and the topics that items have.

use provatia_service_testing::wait_for_locks;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::support::documents::{item, item_ref, test};
use crate::support::{Checked, Tenant, TenantClient, hold_after_insertion, lock_table};

const SCOPES: [&str; 2] = ["content:read", "content:write"];

/// Creates an item of the QTI identifier `name`, and returns its path.
async fn created(client: &TenantClient, root: &str, name: &str) -> String {
    let created = client
        .create_content(root, &format!("{name}.xml"), &item(name, name, None), None)
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.text());
    format!("/v1/content/{}", created.created_id())
}

/// The files of a package of the item `document`, whose resource classifies
/// it by the discipline `topic`.
fn classified(document: &str, topic: &str) -> Vec<(String, Vec<u8>)> {
    let manifest = format!(
        r#"<manifest xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imscp_v1p1" identifier="classified"><metadata><schema>QTI Package</schema><schemaversion>3.0.0</schemaversion></metadata><organizations/><resources><resource identifier="item" type="imsqti_item_xmlv3p0" href="item.xml"><metadata><lom xmlns="http://ltsc.ieee.org/xsd/LOM"><classification><purpose><value>discipline</value></purpose><taxonPath><taxon><entry><string>{topic}</string></entry></taxon></taxonPath></classification></lom></metadata><file href="item.xml"/></resource></resources></manifest>"#
    );
    vec![
        ("imsmanifest.xml".to_owned(), manifest.into_bytes()),
        ("item.xml".to_owned(), document.as_bytes().to_vec()),
    ]
}

/// Gives the item at `path` the topic `topic`.
async fn give(client: &TenantClient, path: &str, topic: &Value) -> Checked {
    let given = client.merge_patch(path, &json!({ "topic": topic })).await;
    assert_eq!(given.status, StatusCode::OK, "{}", given.text());
    given
}

/// The topics that the tenant's items have, in the list's order.
async fn topics(client: &TenantClient) -> Vec<Value> {
    let listed = client.follow_cursors("/v1/topics", 1, async || ()).await;
    listed.iter().map(|each| each["topic"].clone()).collect()
}

/// kernel/content-repository#Items of a topic
#[tokio::test]
async fn the_items_of_a_topic_are_listed_with_it_and_have_no_new_version() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    let q1 = created(client, &root, "q1").await;
    let q2 = created(client, &root, "q2").await;
    created(client, &root, "q3").await;
    give(client, &q1, &json!("  Ratios ")).await;
    assert_eq!(
        give(client, &q2, &json!("RATIOS")).await.json()["topic"],
        "Ratios"
    );

    let found = client.get("/v1/content?topic=%20ratios").await.json();
    let found: Vec<Value> = found["data"]
        .as_array()
        .expect("a page has data")
        .iter()
        .map(|each| json!([each["qti_identifier"], each["topic"], each["version"]]))
        .collect();
    assert_eq!(
        found,
        [json!(["q1", "Ratios", 1]), json!(["q2", "Ratios", 1])]
    );
    assert_eq!(client.get(&q1).await.json()["topic"], "Ratios");
    let none = client.get("/v1/content?topic=ratio").await.json();
    assert_eq!(none["data"], json!([]));
}

/// kernel/content-repository#Topic of a test
#[tokio::test]
async fn an_object_that_is_no_item_is_refused_a_topic() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    let q1 = ("q1.xml", item("q1", "Red planet", None));
    let of_q1 = ("test.xml", test("planets", &item_ref("I1", "q1.xml")));
    let created = client.create_each(&root, [q1, of_q1]).await;
    let object = format!("/v1/content/{}", created[1]);
    let before = client.get(&object).await;
    for topic in [json!("Ratios"), Value::Null] {
        let body = json!({ "topic": topic });
        let refused = client.merge_patch(&object, &body).await;
        assert_eq!(
            (refused.status, refused.code()),
            (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_request"))
        );
        assert_eq!(refused.json()["errors"][0]["field"], "/topic");
    }
    assert_eq!(client.get(&object).await.json(), before.json());
}

/// kernel/content-repository#Accent given as a character of its own
#[tokio::test]
async fn a_topic_whose_accents_are_characters_of_their_own_is_the_composed_one() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    let composed = "G\u{e9}om\u{e9}trie";
    let combining = "Ge\u{301}ome\u{301}trie";
    for (name, topic) in [("q1", composed), ("q2", combining)] {
        let item = created(client, &root, name).await;
        assert_eq!(
            give(client, &item, &json!(topic)).await.json()["topic"],
            composed
        );
    }
    assert_eq!(topics(client).await, [composed]);
    for spelling in [composed, combining] {
        let request = client.request(Method::GET, "/v1/content");
        let found = client.send(request.query(&[("topic", spelling)])).await;
        assert_eq!(found.json()["data"].as_array().map(Vec::len), Some(2));
    }
}

/// kernel/content-repository#Topic changed by two clients
#[tokio::test]
async fn the_second_of_two_topics_given_to_an_item_as_it_was_read_is_refused() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    let path = created(client, &root, "q1").await;
    let read = client.get(&path).await;
    let tag = Some(read.header("etag"));
    let bodies = ["Ratios", "Percentages"].map(|topic| json!({ "topic": topic }));
    let (first, second) = tokio::join!(
        client.merge_patch_tagged(&path, tag, &bodies[0]),
        client.merge_patch_tagged(&path, tag, &bodies[1]),
    );
    let mut statuses = [first.status, second.status];
    statuses.sort();
    assert_eq!(statuses, [StatusCode::OK, StatusCode::PRECONDITION_FAILED]);
    assert_eq!(topics(client).await.len(), 1);

    let untagged = client.merge_patch_tagged(&path, None, &bodies[0]).await;
    assert_eq!(untagged.status, StatusCode::PRECONDITION_REQUIRED);
}

/// kernel/content-repository#Topics in use
#[tokio::test]
async fn a_topic_is_listed_while_an_item_has_it() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    let q1 = created(client, &root, "q1").await;
    let q2 = created(client, &root, "q2").await;
    give(client, &q1, &json!("Ratios")).await;
    give(client, &q2, &json!("ratios")).await;
    give(client, &q1, &json!("Percentages")).await;
    assert_eq!(topics(client).await, ["Ratios", "Percentages"]);
    give(client, &q2, &json!("Percentages")).await;
    assert_eq!(topics(client).await, ["Percentages"]);

    let without = give(client, &q1, &Value::Null).await;
    assert_eq!(without.json().get("topic"), None, "{}", without.text());
    assert_eq!(topics(client).await, ["Percentages"]);
    let deleted = client.delete(&q2).await;
    assert_eq!(deleted.status, StatusCode::NO_CONTENT, "{}", deleted.text());
    assert_eq!(topics(client).await, [] as [Value; 0]);
}

/// Items given one topic at once, each in a case of its own, have it in the
/// case of one of them.
#[tokio::test]
async fn items_given_a_topic_at_once_have_one_topic() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    let mut given = Vec::new();
    for topic in ["Ratios", "ratios", "RATIOS", "rAtios"] {
        let path = created(client, &root, topic).await;
        given.push((path, json!({ "topic": topic })));
    }
    let (first, second, third, fourth) = tokio::join!(
        client.merge_patch(&given[0].0, &given[0].1),
        client.merge_patch(&given[1].0, &given[1].1),
        client.merge_patch(&given[2].0, &given[2].1),
        client.merge_patch(&given[3].0, &given[3].1),
    );
    let [topic] = topics(client)
        .await
        .try_into()
        .expect("one topic is listed");
    for each in [first, second, third, fourth] {
        assert_eq!(each.json()["topic"], topic, "{}", each.text());
    }
}

/// A topic that one item loses while another is given it stays: whoever takes
/// it waits for whoever has found it.
#[tokio::test]
async fn a_topic_that_an_item_loses_while_another_is_given_it_is_kept() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    let holder = created(client, &root, "q1").await;
    let next = created(client, &root, "q2").await;
    let (ratios, none) = (json!("Ratios"), Value::Null);
    give(client, &holder, &ratios).await;
    let database = tenant.database();
    let held = hold_after_insertion(&database, "topics").await;
    let taken = async {
        wait_for_locks(&database, 1).await;
        give(client, &holder, &none).await
    };
    let release = async {
        wait_for_locks(&database, 2).await;
        held.commit().await.expect("the lock is given up");
    };
    tokio::join!(give(client, &next, &ratios), taken, release);
    assert_eq!(topics(client).await, ["Ratios"]);
}

/// An import and a change of one item's topic, made at once, do not each
/// hold what the other waits for.
#[tokio::test]
async fn an_item_is_given_a_topic_while_an_import_gives_it_one() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    let q1 = created(client, &root, "q1").await;
    let package = classified(&item("q1", "q1", None), "Fractions");
    let database = tenant.database();
    let held = lock_table(&database, "topics").await;
    let ratios = json!("Ratios");
    let change = async {
        wait_for_locks(&database, 1).await;
        give(client, &q1, &ratios).await
    };
    let release = async {
        wait_for_locks(&database, 2).await;
        held.commit().await.expect("the lock is given up");
    };
    let (imported, _, ()) = tokio::join!(client.import(&package), change, release);
    assert_eq!(imported.status, StatusCode::CREATED, "{}", imported.text());
    let read = client.get(&q1).await.json();
    assert_eq!((&read["version"], &read["topic"]), (&json!(2), &ratios));
    assert_eq!(topics(client).await, ["Ratios"]);
}

/// kernel/content-repository#Topic with a vertical tab
#[tokio::test]
async fn a_topic_is_a_text_of_1_to_100_characters_that_xml_can_hold() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    let path = created(client, &root, "q1").await;
    let longest = "é".repeat(100);
    give(client, &path, &json!(longest)).await;
    for refused in [
        json!("  "),
        json!(format!("{longest}é")),
        json!("Ratios\u{b}and rates"),
        json!("Ratios\u{fffe}"),
        json!(7),
    ] {
        let answer = client
            .merge_patch(&path, &json!({ "topic": refused }))
            .await;
        assert_eq!(answer.status, StatusCode::UNPROCESSABLE_ENTITY, "{refused}");
        assert_eq!(answer.json()["errors"][0]["field"], "/topic", "{refused}");
    }
    let nothing = client.merge_patch(&path, &json!({})).await;
    assert_eq!(nothing.json()["topic"], json!(longest));
}
