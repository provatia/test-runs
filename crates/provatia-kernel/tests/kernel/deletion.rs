//! Deleting content objects: every version, once nothing references one.

use std::sync::atomic::{AtomicBool, Ordering};

use provatia_service_testing::wait_for_locks;
use reqwest::StatusCode;
use serde_json::{Value, json};
use sqlx::postgres::PgDatabaseError;

use crate::support::documents::{
    ITEM_TYPE, SECTION_TYPE, STIMULUS_TYPE, TEST_TYPE, item, item_ref, package, section,
    section_ref, stimulus, test,
};
use crate::support::operations::EVERY_SCOPE;
use crate::support::{
    CANDIDATE, Checked, Tenant, TenantClient, hold_after_insertion, server_process, waiting_for,
};

/// The scopes of these tests' tenants.
const DELETING_CONTENT: [&str; 3] = ["content:read", "content:write", "deliveries:write"];

/// Creates the item `identifier` at `items/<identifier>.xml` of `root`,
/// with the idempotency key `key` when given, returning the answer.
async fn create_item(
    client: &TenantClient,
    root: &str,
    identifier: &str,
    key: Option<&str>,
) -> Checked {
    let path = format!("items/{identifier}.xml");
    let document = item(identifier, "Red planet", None);
    client.create_content(root, &path, &document, key).await
}

/// Creates the test `planets` at `test.xml` of `root`, of one reference to
/// the item at `items/<item>.xml`, returning its identifier.
async fn create_test(client: &TenantClient, root: &str, item: &str) -> String {
    let document = test("planets", &item_ref("I1", &format!("items/{item}.xml")));
    client
        .create_content(root, "test.xml", &document, None)
        .await
        .created_id()
}

/// Asks to delete the content object at `path`, which is refused with
/// `content_in_use`, asserting that the tenant's content, the object, and
/// its first version stay as they were; returns the resources the refusal
/// names.
async fn refused(client: &TenantClient, path: &str) -> Value {
    let content = client.content().await;
    let object = client.get(path).await.json();
    let first = client.get(&format!("{path}/versions/1")).await;
    let response = client.delete(path).await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::CONFLICT, json!("content_in_use")),
        "{}",
        response.text()
    );
    assert_eq!(client.content().await, content);
    assert_eq!(client.get(path).await.json(), object);
    assert_eq!(
        client.get(&format!("{path}/versions/1")).await.body(),
        first.body()
    );
    response.json()["referenced_by"].clone()
}

/// The test version refers to the section document, whose item refers to the
/// stimulus.
#[tokio::test]
async fn a_section_and_a_stimulus_a_test_version_pins_are_deleted_only_once_the_test_is() {
    let tenant = Tenant::new(&DELETING_CONTENT).await;
    let client = &tenant.client;
    let members = item_ref("I1", "../items/q1.xml");
    let question = item("q1", "Red planet", Some("../stimuli/passage.xml"));
    let passage = stimulus("passage", "The red planet");
    let import = client
        .import(&package(&[
            (
                TEST_TYPE,
                "test.xml".to_owned(),
                test("planets", &section_ref("S2", "sections/warm-up.xml")),
            ),
            (
                SECTION_TYPE,
                "sections/warm-up.xml".to_owned(),
                section("S2", "Warm-up", &members),
            ),
            (ITEM_TYPE, "items/q1.xml".to_owned(), question),
            (STIMULUS_TYPE, "stimuli/passage.xml".to_owned(), passage),
        ]))
        .await;
    assert_eq!(import.status, StatusCode::CREATED, "{}", import.text());
    let import = import.json();
    let path = |kind: &str| {
        let id = import[kind][0]["id"].as_str().expect("an identifier");
        format!("/v1/content/{id}")
    };
    let pinning = json!([{ "test": import["tests"][0]["id"], "version": 1 }]);
    let presenting = json!([{ "content": import["items"][0]["id"], "version": 1 }]);
    for (kind, referring) in [("sections", json!([])), ("stimuli", presenting)] {
        assert_eq!(
            refused(client, &path(kind)).await,
            json!({ "deliveries": [], "test_versions": pinning, "content": referring }),
            "{kind}"
        );
    }
    for kind in ["tests", "sections", "items", "stimuli"] {
        let deleted = client.delete(&path(kind)).await;
        assert_eq!(
            deleted.status,
            StatusCode::NO_CONTENT,
            "{kind}: {}",
            deleted.text()
        );
    }
}

/// kernel/content-repository#Delivered item
#[tokio::test]
async fn an_item_a_delivery_references_is_not_deleted_and_the_delivery_is_named() {
    let tenant = Tenant::new(&DELETING_CONTENT).await;
    let client = &tenant.client;
    let (import, delivery) = client.deliver_planets().await;
    let item = import["items"][0]["id"]
        .as_str()
        .expect("the import holds an item");
    let test = import["tests"][0]["id"].clone();
    let referenced_by = refused(client, &format!("/v1/content/{item}")).await;
    assert_eq!(
        referenced_by,
        json!({
            "deliveries": [delivery],
            "test_versions": [{ "test": test, "version": 1 }],
            "content": [],
        })
    );
}

/// An attempt's plan names the item versions it delivers and refers to no
/// content, since what it delivers is kept without it: the attempt refers
/// to its delivery, the delivery to its test version, and the test version
/// to each item version it pins.
#[tokio::test]
async fn an_item_an_attempt_delivers_is_not_deleted_once_its_delivery_is_closed() {
    let tenant = Tenant::new(&EVERY_SCOPE).await;
    let client = &tenant.client;
    let (import, delivery) = client.deliver_planets().await;
    client.start_attempt(&delivery, CANDIDATE).await;
    let closed = client.close_delivery(&delivery, None).await;
    assert_eq!(closed.status, StatusCode::OK, "{}", closed.text());
    let item = import["items"][0]["id"]
        .as_str()
        .expect("the import holds an item");
    let referenced_by = refused(client, &format!("/v1/content/{item}")).await;
    assert_eq!(referenced_by["deliveries"], json!([delivery]));

    let database = tenant.database();
    for (delete, table) in [
        ("DELETE FROM deliveries", "attempts"),
        (
            "DELETE FROM content_versions v
             USING attempt_plans, unnest(item_ids, item_versions) AS planned (item, version)
             WHERE v.content_id = planned.item AND v.version = planned.version",
            "test_version_items",
        ),
    ] {
        let error = sqlx::query(delete)
            .execute(&database)
            .await
            .expect_err("the rows are referred to");
        let error = error.as_database_error().expect("the database refuses");
        assert!(error.is_foreign_key_violation(), "{delete}: {error}");
        assert_eq!(
            error.downcast_ref::<PgDatabaseError>().table(),
            Some(table),
            "{delete}: {error}"
        );
    }
}

/// kernel/content-repository#Stimulus that an item presents
#[tokio::test]
async fn a_stimulus_is_deleted_only_once_no_latest_version_of_an_item_presents_it() {
    let tenant = Tenant::new(&DELETING_CONTENT).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    let presenting = item("q1", "Red planet", Some("../stimuli/passage.xml"));
    let passage = stimulus("passage", "The red planet");
    let created = client
        .create_each(
            &root,
            [
                ("stimuli/passage.xml", passage),
                ("items/q1.xml", presenting),
            ],
        )
        .await;
    let passage = format!("/v1/content/{}", created[0]);
    assert_eq!(
        refused(client, &passage).await,
        json!({
            "deliveries": [],
            "test_versions": [],
            "content": [{ "content": created[1], "version": 1 }],
        })
    );
    let alone = item("q1", "Red planet", None);
    let revised = client
        .create_version(&created[1], &root, "items/q1.xml", &alone, None)
        .await;
    assert_eq!(revised.status, StatusCode::CREATED, "{}", revised.text());
    let deleted = client.delete(&passage).await;
    assert_eq!(deleted.status, StatusCode::NO_CONTENT, "{}", deleted.text());
}

/// kernel/content-repository#Item placed for a section document
#[tokio::test]
async fn an_item_placed_for_a_section_document_is_deleted_only_once_that_is() {
    let tenant = Tenant::new(&DELETING_CONTENT).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    let question = create_item(client, &root, "q1", None).await.created_id();
    let placing = json!({ "items": [{ "item": question }] });
    let root = client.post_json("/v1/roots", &placing, None).await.json();
    let path = root["items"][0]["path"].as_str().expect("a path");
    let set = section("S1", "Planets", &item_ref("I1", &format!("../{path}")));
    let set = client
        .create_content(
            root["id"].as_str().expect("a root"),
            "sections/set.xml",
            &set,
            None,
        )
        .await
        .created_id();
    let question = format!("/v1/content/{question}");
    assert_eq!(
        refused(client, &question).await["content"],
        json!([{ "content": set, "version": 1 }])
    );
    for content in [format!("/v1/content/{set}"), question] {
        let deleted = client.delete(&content).await;
        assert_eq!(deleted.status, StatusCode::NO_CONTENT, "{}", deleted.text());
    }
}

/// kernel/content-repository#Stimulus deleted while an item that presents it is stored
#[tokio::test]
async fn a_deletion_waits_for_an_item_that_presents_the_stimulus_and_then_refuses() {
    let tenant = Tenant::new(&DELETING_CONTENT).await;
    let client = &tenant.client;
    let database = tenant.database();
    let root = client.create_root().await;
    let passages = [
        ("stimuli/first.xml", stimulus("first", "Mars")),
        ("stimuli/second.xml", stimulus("second", "Moons")),
    ];
    let first = client.create_each(&root, passages).await.remove(0);
    let second = r#"<qti-assessment-stimulus-ref identifier="second" href="../stimuli/second.xml"/>
  <qti-item-body>"#;
    let presenting =
        item("q1", "Red planet", Some("../stimuli/first.xml")).replace("<qti-item-body>", second);

    // Whether by the index or through the table, the creation comes to the
    // first passage first, so it has that one while it waits for the second.
    let mut holder = database.begin().await.expect("a transaction begins");
    sqlx::query("SELECT 1 FROM content_objects WHERE qti_identifier = 'second' FOR UPDATE")
        .execute(&mut *holder)
        .await
        .expect("the second passage is held");
    let (created, deleted, ()) = tokio::join!(
        client.create_content(&root, "items/q1.xml", &presenting, None),
        async {
            wait_for_locks(&database, 1).await;
            client.delete(&format!("/v1/content/{first}")).await
        },
        async {
            wait_for_locks(&database, 2).await;
            holder.commit().await.expect("the creation goes on");
        }
    );
    let question = created.created_id();
    assert_eq!(
        (deleted.status, &deleted.json()["referenced_by"]["content"]),
        (
            StatusCode::CONFLICT,
            &json!([{ "content": question, "version": 1 }])
        )
    );
}

/// kernel/content-repository#Stimulus deleted while an item that presents it is stored
#[tokio::test]
async fn an_item_is_refused_whose_stimulus_is_deleted_while_it_is_stored() {
    let tenant = Tenant::new(&DELETING_CONTENT).await;
    let client = &tenant.client;
    let database = tenant.database();
    let root = client.create_root().await;
    let passage = ("stimuli/passage.xml", stimulus("passage", "Mars"));
    let passage = client.create_each(&root, [passage]).await.remove(0);
    let presenting = item("q1", "Red planet", Some("../stimuli/passage.xml"));

    let holder = hold_after_insertion(&database, "content_references").await;
    let (refused, ()) = tokio::join!(
        client.create_content(&root, "items/q1.xml", &presenting, None),
        async {
            wait_for_locks(&database, 1).await;
            let deleted = client.delete(&format!("/v1/content/{passage}")).await;
            assert_eq!(deleted.status, StatusCode::NO_CONTENT, "{}", deleted.text());
            holder.commit().await.expect("the creation goes on");
        }
    );
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_content")),
        "{}",
        refused.text()
    );
    assert_eq!(client.content().await, json!({ "data": [] }));
}

/// kernel/content-repository#Unreferenced item
#[tokio::test]
async fn an_item_nothing_references_is_deleted_with_every_version() {
    let tenant = Tenant::new(&DELETING_CONTENT).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    let id = create_item(client, &root, "q1", None).await.created_id();
    let revised = client
        .create_version(&id, &root, "items/q1.xml", &item("q1", "Mars", None), None)
        .await;
    assert_eq!(revised.status, StatusCode::CREATED);

    let response = client.delete(&format!("/v1/content/{id}")).await;
    assert_eq!(response.status, StatusCode::NO_CONTENT);
    for path in [
        format!("/v1/content/{id}"),
        format!("/v1/content/{id}/versions/1"),
        format!("/v1/content/{id}/versions/2"),
    ] {
        let response = client.get(&path).await;
        assert_eq!(response.status, StatusCode::NOT_FOUND, "{path}");
    }
    assert_eq!(client.content().await, json!({ "data": [] }));
    let reused = create_item(client, &root, "q1", None).await;
    assert_eq!(
        reused.status,
        StatusCode::CREATED,
        "the path and the QTI identifier are free"
    );
}

#[tokio::test]
async fn an_item_a_test_version_pins_is_deleted_only_once_the_test_is() {
    let tenant = Tenant::new(&DELETING_CONTENT).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    let item_id = create_item(client, &root, "q1", None).await.created_id();
    let test_id = create_test(client, &root, "q1").await;

    let referenced_by = refused(client, &format!("/v1/content/{item_id}")).await;
    assert_eq!(
        referenced_by,
        json!({
            "deliveries": [],
            "test_versions": [{ "test": test_id, "version": 1 }],
            "content": [],
        })
    );
    assert_eq!(
        client
            .delete(&format!("/v1/content/{test_id}"))
            .await
            .status,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        client
            .delete(&format!("/v1/content/{item_id}"))
            .await
            .status,
        StatusCode::NO_CONTENT
    );
    let missing = client.delete(&format!("/v1/content/{item_id}")).await;
    assert_eq!(
        (missing.status, missing.code()),
        (StatusCode::NOT_FOUND, json!("not_found"))
    );
}

#[tokio::test]
async fn a_refusal_lists_the_first_100_test_versions_and_counts_the_rest() {
    let tenant = Tenant::new(&DELETING_CONTENT).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    let item_id = create_item(client, &root, "q1", None).await.created_id();
    let test_id = create_test(client, &root, "q1").await;
    let document = test("planets", &item_ref("I1", "items/q1.xml"));
    for _ in 2..=103 {
        let added = client
            .create_version(&test_id, &root, "test.xml", &document, None)
            .await;
        assert_eq!(added.status, StatusCode::CREATED, "{}", added.text());
    }

    let refused = client.delete(&format!("/v1/content/{item_id}")).await;

    assert_eq!(refused.code(), json!("content_in_use"));
    let problem = refused.json();
    let listed: Vec<Value> = (1..=100)
        .map(|version| json!({ "test": test_id, "version": version }))
        .collect();
    assert_eq!(problem["referenced_by"]["test_versions"], json!(listed));
    assert!(
        problem["detail"]
            .as_str()
            .is_some_and(|detail| detail.ends_with("so it stays; 3 more are not listed")),
        "{problem}"
    );
}

#[tokio::test]
async fn a_delivered_test_is_not_deleted() {
    let tenant = Tenant::new(&DELETING_CONTENT).await;
    let client = &tenant.client;
    let (import, delivery) = client.deliver_planets().await;
    let test = import["tests"][0]["id"]
        .as_str()
        .expect("the import holds a test");
    let referenced_by = refused(client, &format!("/v1/content/{test}")).await;
    assert_eq!(
        referenced_by,
        json!({ "deliveries": [delivery], "test_versions": [], "content": [] })
    );
}

/// kernel/content-repository#Test of a delivery being removed
#[tokio::test]
async fn a_test_of_a_delivery_being_removed_is_refused_without_listing_it() {
    let tenant = Tenant::new(&DELETING_CONTENT).await;
    let client = &tenant.client;
    let (import, _) = client.deliver_planets().await;
    let test = import["tests"][0]["id"]
        .as_str()
        .expect("the import holds a test");
    // The removal that a deletion queues, left unprocessed.
    sqlx::query("UPDATE deliveries SET removal_job = gen_random_uuid()")
        .execute(&tenant.database())
        .await
        .expect("the delivery is being removed");
    let path = format!("/v1/content/{test}");
    let referenced_by = refused(client, &path).await;
    assert_eq!(
        referenced_by,
        json!({ "deliveries": [], "test_versions": [], "content": [] })
    );
    let detail = client.delete(&path).await.json()["detail"].clone();
    assert!(
        detail
            .as_str()
            .is_some_and(|detail| detail.contains("removal is in progress")),
        "{detail}"
    );
}

#[tokio::test]
async fn a_deletion_waits_for_a_test_version_pinning_the_item_and_then_refuses() {
    let tenant = Tenant::new(&DELETING_CONTENT).await;
    let client = &tenant.client;
    let database = tenant.database();
    let root = client.create_root().await;
    let item_id = create_item(client, &root, "q1", None).await.created_id();
    create_item(client, &root, "q2", None).await.created_id();
    let test_id = create_test(client, &root, "q2").await;

    // A transaction that pins q1 as a test version's creation does: it holds
    // q1's content object against a deletion, then pins its version.
    let mut pinning = database.begin().await.expect("a transaction begins");
    let holder = server_process(&mut pinning).await;
    sqlx::query(
        "SELECT 1 FROM content_objects WHERE kind = 'item' AND qti_identifier = 'q1'
         FOR KEY SHARE",
    )
    .execute(&mut *pinning)
    .await
    .expect("q1 is held");
    sqlx::query(
        "INSERT INTO test_version_items (tenant_id, test_id, test_version, reference, item_id, item_version, path)
         SELECT p.tenant_id, p.test_id, p.test_version, 'I2', o.content_id, 1, 'items/q1.xml'
         FROM test_version_items p, content_objects o
         WHERE o.kind = 'item' AND o.qti_identifier = 'q1'",
    )
    .execute(&mut *pinning)
    .await
    .expect("q1 is pinned");
    let path = format!("/v1/content/{item_id}");
    let ended = AtomicBool::new(false);
    let (response, waited) = tokio::join!(
        async {
            let response = client.delete(&path).await;
            ended.store(true, Ordering::SeqCst);
            response
        },
        async {
            let waiting = waiting_for(&database, holder, &ended).await;
            pinning.commit().await.expect("the pinning commits");
            waiting
        },
    );
    assert!(waited.is_some(), "the deletion waits for the pinning");

    assert_eq!(
        (response.status, response.code()),
        (StatusCode::CONFLICT, json!("content_in_use")),
        "{}",
        response.text()
    );
    assert_eq!(
        response.json()["referenced_by"]["test_versions"],
        json!([{ "test": test_id, "version": 1 }])
    );
}

#[tokio::test]
async fn a_creation_repeated_after_its_item_was_deleted_answers_not_found() {
    let tenant = Tenant::new(&DELETING_CONTENT).await;
    let client = &tenant.client;
    let root = client.create_root().await;
    let id = create_item(client, &root, "q1", Some("create-q1"))
        .await
        .created_id();
    assert_eq!(
        client.delete(&format!("/v1/content/{id}")).await.status,
        StatusCode::NO_CONTENT
    );
    let repeated = create_item(client, &root, "q1", Some("create-q1")).await;
    assert_eq!(
        (repeated.status, repeated.code()),
        (StatusCode::NOT_FOUND, json!("not_found"))
    );
}

/// A path that a creation finds in use, and whose item is deleted before the
/// creation reads which it is, holds what is created.
#[tokio::test]
async fn an_item_is_created_at_a_path_whose_item_is_deleted_at_that_moment() {
    let tenant = Tenant::new(&DELETING_CONTENT).await;
    let client = &tenant.client;
    let database = tenant.database();
    let root = client.create_root().await;
    let deleted = create_item(client, &root, "q1", None).await.created_id();
    let holder = hold_after_insertion(&database, "root_paths").await;
    let document = item("q2", "Moons of Mars", None);
    let (created, ()) = tokio::join!(
        client.create_content(&root, "items/q1.xml", &document, None),
        async {
            wait_for_locks(&database, 1).await;
            let deletion = client.delete(&format!("/v1/content/{deleted}")).await;
            assert_eq!(deletion.status, StatusCode::NO_CONTENT);
            holder.commit().await.expect("the creation goes on");
        }
    );
    created.created_id();
    let stored = client.root_file(&root, "items/q1.xml").await;
    assert_eq!(stored.text(), document);
}
