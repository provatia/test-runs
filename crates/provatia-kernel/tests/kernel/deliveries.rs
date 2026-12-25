//! Creating, retrieving, changing, and listing deliveries.

use std::sync::Arc;

use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::support::documents::{ITEM_TYPE, TEST_TYPE, item, item_ref, package, test};
use crate::support::{CANDIDATE, CandidateAttempt, SCOPES, Tenant};

/// A tenant that may import content and create deliveries, with `package`
/// imported; returns the identifier of the package's test.
pub(crate) async fn imported(package: &[(String, Vec<u8>)]) -> (Tenant, String) {
    let tenant = Tenant::new(&[
        "content:read",
        "content:write",
        "deliveries:read",
        "deliveries:write",
    ])
    .await;
    let import = tenant.client.import(package).await;
    assert_eq!(import.status, StatusCode::CREATED);
    let test = import.json()["tests"][0]["id"]
        .as_str()
        .expect("the import holds a test")
        .to_owned();
    (tenant, test)
}

/// [`imported`] with the planets package.
pub(crate) async fn planets() -> (Tenant, String) {
    imported(&provatia_service_testing::content::files()).await
}

/// The files of a package of a test whose references name `items`, the
/// texts of items: the `n`th, counted from 1, by the reference `I<n>` and
/// at `items/item-<n>.xml`, which name the item apart from its QTI
/// identifier.
pub(crate) fn package_of_items(items: &[String]) -> Vec<(String, Vec<u8>)> {
    let paths: Vec<String> = (1..=items.len())
        .map(|n| format!("items/item-{n}.xml"))
        .collect();
    let references: String = paths
        .iter()
        .enumerate()
        .map(|(index, path)| item_ref(&format!("I{}", index + 1), path))
        .collect();
    let mut resources = vec![(
        TEST_TYPE,
        "test.xml".to_owned(),
        test("orbits", &references),
    )];
    resources.extend(
        paths
            .into_iter()
            .zip(items)
            .map(|(path, text)| (ITEM_TYPE, path, text.clone())),
    );
    package(&resources)
}

/// The type and state of each of the tenant's events of `types`, once
/// there are `count`.
pub(crate) async fn logged(tenant: &Tenant, types: &str, count: usize) -> Vec<(Value, Value)> {
    tenant
        .client
        .events(types, |events| events.len() == count)
        .await
        .iter()
        .map(|event| (event["type"].clone(), event["state"].clone()))
        .collect()
}

/// The first page of the tenant's deliveries, which a refused creation leaves
/// as it was.
pub(crate) async fn deliveries(tenant: &Tenant) -> Value {
    let response = tenant.client.get("/v1/deliveries").await;
    assert_eq!(response.status, StatusCode::OK);
    response.json()
}

/// kernel/review#Default policy
/// kernel/deliveries#Default title
#[tokio::test]
async fn a_delivery_reports_its_title_pinned_test_version_and_open_state() {
    let (tenant, test) = planets().await;
    let created = tenant
        .client
        .post_json(
            "/v1/deliveries",
            &json!({ "test": test, "test_version": 1 }),
            None,
        )
        .await;
    assert_eq!(created.status, StatusCode::CREATED);
    let delivery = created.json();
    let id = delivery["id"]
        .as_str()
        .expect("the delivery has an identifier");
    assert!(id.starts_with("dlv_"), "{delivery}");
    assert_eq!(
        created.header("location"),
        format!("/v1/deliveries/{id}").as_str()
    );
    assert_eq!(
        (
            &delivery["title"],
            &delivery["test"],
            &delivery["test_version"],
            &delivery["state"],
            &delivery["review_policy"]
        ),
        (
            &json!("Planets"),
            &json!(test),
            &json!(1),
            &json!("open"),
            &json!("none")
        )
    );

    let retrieved = tenant.client.get(&format!("/v1/deliveries/{id}")).await;
    assert_eq!(
        (retrieved.status, retrieved.json()),
        (StatusCode::OK, delivery.clone())
    );
    assert_eq!(
        deliveries(&tenant).await["data"],
        json!([delivery]),
        "the open delivery is listed"
    );
}

#[tokio::test]
async fn a_delivery_takes_the_title_and_review_policy_its_request_gives() {
    let (tenant, test) = planets().await;
    let created = tenant
        .client
        .post_json(
            "/v1/deliveries",
            &json!({
                "test": test,
                "test_version": 1,
                "title": "Planets, spring examination",
                "review_policy": "responses"
            }),
            None,
        )
        .await;
    assert_eq!(created.status, StatusCode::CREATED);
    let delivery = created.json();
    assert_eq!(
        (&delivery["title"], &delivery["review_policy"]),
        (&json!("Planets, spring examination"), &json!("responses"))
    );
    let id = delivery["id"]
        .as_str()
        .expect("the delivery has an identifier");
    let retrieved = tenant.client.get(&format!("/v1/deliveries/{id}")).await;
    assert_eq!(retrieved.json(), delivery);

    let refused = tenant
        .client
        .post_json(
            "/v1/deliveries",
            &json!({ "test": test, "test_version": 1, "title": "", "review_policy": "all" }),
            None,
        )
        .await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_request"))
    );
    let fields: Vec<Value> = refused.json()["errors"]
        .as_array()
        .expect("the problem lists the errors")
        .iter()
        .map(|error| error["field"].clone())
        .collect();
    assert_eq!(fields, [json!("/title"), json!("/review_policy")]);
    assert_eq!(deliveries(&tenant).await["data"], json!([delivery]));
}

/// kernel/deliveries#Delivery whose end waits
/// kernel/deliveries#Delivery that states nothing of the end
#[tokio::test]
async fn a_delivery_carries_whether_the_end_waits_for_every_answer_false_unless_stated() {
    let (tenant, test) = planets().await;
    let mut carried = Vec::new();
    for members in [
        json!({ "test": test, "test_version": 1, "end_waits_for_answers": true }),
        json!({ "test": test, "test_version": 1 }),
    ] {
        let created = tenant
            .client
            .post_json("/v1/deliveries", &members, None)
            .await;
        assert_eq!(created.status, StatusCode::CREATED, "{}", created.text());
        let id = created.json()["id"]
            .as_str()
            .expect("the delivery has an identifier")
            .to_owned();
        let retrieved = tenant.client.get(&format!("/v1/deliveries/{id}")).await;
        carried.push(retrieved.json()["end_waits_for_answers"].clone());
    }
    assert_eq!(carried, [json!(true), json!(false)]);
}

/// kernel/deliveries#Delivery that warns at one minute
/// kernel/deliveries#Delivery that states no warning
/// kernel/deliveries#Warning out of range
#[tokio::test]
async fn a_delivery_carries_its_warning_minutes_5_unless_stated_and_refuses_them_out_of_range() {
    let (tenant, test) = planets().await;
    let mut carried = Vec::new();
    for members in [
        json!({ "test": test, "test_version": 1, "time_warning_minutes": 1 }),
        json!({ "test": test, "test_version": 1 }),
    ] {
        let created = tenant
            .client
            .post_json("/v1/deliveries", &members, None)
            .await;
        assert_eq!(created.status, StatusCode::CREATED, "{}", created.text());
        let id = created.json()["id"]
            .as_str()
            .expect("the delivery has an identifier")
            .to_owned();
        let retrieved = tenant.client.get(&format!("/v1/deliveries/{id}")).await;
        carried.push(retrieved.json()["time_warning_minutes"].clone());
    }
    assert_eq!(carried, [json!(1), json!(5)]);
    let before = deliveries(&tenant).await;
    let refused = tenant
        .client
        .post_json(
            "/v1/deliveries",
            &json!({ "test": test, "test_version": 1, "time_warning_minutes": 61 }),
            None,
        )
        .await;
    assert_eq!(
        (
            refused.status,
            refused.code(),
            &refused.json()["errors"][0]["field"]
        ),
        (
            StatusCode::UNPROCESSABLE_ENTITY,
            json!("invalid_request"),
            &json!("/time_warning_minutes")
        )
    );
    assert_eq!(deliveries(&tenant).await, before);
}

/// kernel/deliveries#Limit out of range
#[tokio::test]
async fn a_delivery_carries_its_limit_of_breaks_and_refuses_one_out_of_range() {
    let (tenant, test) = planets().await;
    let create = async |seconds: Option<i64>| {
        let mut members = json!({ "test": test, "test_version": 1 });
        if let Some(seconds) = seconds {
            members["break_seconds"] = json!(seconds);
        }
        tenant
            .client
            .post_json("/v1/deliveries", &members, None)
            .await
    };
    for seconds in [Some(0), Some(86_400), None] {
        let created = create(seconds).await;
        assert_eq!(created.status, StatusCode::CREATED, "{}", created.text());
        let path = format!("/v1/deliveries/{}", created.created_id());
        assert_eq!(
            tenant.client.get(&path).await.json().get("break_seconds"),
            seconds.map(Value::from).as_ref()
        );
    }
    for seconds in [-1, 86_401] {
        let refused = create(Some(seconds)).await;
        assert_eq!(
            (
                refused.status,
                refused.code(),
                &refused.json()["errors"][0]["field"]
            ),
            (
                StatusCode::UNPROCESSABLE_ENTITY,
                json!("invalid_request"),
                &json!("/break_seconds")
            )
        );
    }
}

/// kernel/deliveries#Changing the title
/// kernel/deliveries#Changing the pinned test
#[tokio::test]
async fn a_client_changes_a_delivery_s_title_and_review_policy_and_nothing_else() {
    let (tenant, test) = planets().await;
    let created = tenant
        .client
        .post_json(
            "/v1/deliveries",
            &json!({ "test": test, "test_version": 1 }),
            None,
        )
        .await
        .json();
    let path = format!(
        "/v1/deliveries/{}",
        created["id"]
            .as_str()
            .expect("the delivery has an identifier")
    );

    let retitled = tenant
        .client
        .merge_patch(&path, &json!({ "title": "Planets, resit" }))
        .await;
    assert_eq!(retitled.status, StatusCode::OK);
    let mut expected = created.clone();
    expected["title"] = json!("Planets, resit");
    assert_eq!(retitled.json(), expected, "only the title changes");

    let released = tenant
        .client
        .merge_patch(
            &path,
            &json!({ "review_policy": "responses_and_solutions" }),
        )
        .await;
    expected["review_policy"] = json!("responses_and_solutions");
    assert_eq!(
        (released.status, released.json()),
        (StatusCode::OK, expected.clone())
    );
    assert_eq!(tenant.client.get(&path).await.json(), expected);

    for change in [
        json!({ "test_version": 2 }),
        json!({ "test": test, "title": "Planets, other" }),
        json!({ "state": "closed" }),
    ] {
        let refused = tenant.client.merge_patch(&path, &change).await;
        assert_eq!(
            (refused.status, refused.code()),
            (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_request")),
            "{change}"
        );
        assert_eq!(
            tenant.client.get(&path).await.json(),
            expected,
            "a refused change leaves the delivery as it was: {change}"
        );
    }
}

#[tokio::test]
async fn a_change_with_invalid_values_is_refused_naming_each_member() {
    let tenant = Tenant::new(&["content:write", "deliveries:read", "deliveries:write"]).await;
    let (_, delivery) = tenant.client.deliver_planets().await;
    let path = format!("/v1/deliveries/{delivery}");
    let before = tenant.client.get(&path).await.json();
    for (change, invalid) in [
        (
            json!({ "title": "", "review_policy": "all" }),
            vec![json!("/title"), json!("/review_policy")],
        ),
        (
            json!({ "title": null, "review_policy": null }),
            vec![json!("/title"), json!("/review_policy")],
        ),
    ] {
        let refused = tenant.client.merge_patch(&path, &change).await;
        assert_eq!(
            (refused.status, refused.code()),
            (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_request")),
            "{change}"
        );
        let fields: Vec<Value> = refused.json()["errors"]
            .as_array()
            .expect("the problem lists the errors")
            .iter()
            .map(|error| error["field"].clone())
            .collect();
        assert_eq!(fields, invalid, "{change}");
        assert_eq!(tenant.client.get(&path).await.json(), before, "{change}");
    }
}

/// kernel/api-conventions#Two clients change a delivery
/// kernel/api-conventions#Change of a delivery without a tag
/// kernel/api-conventions#Delivery closed meanwhile
#[tokio::test]
async fn a_change_is_made_on_the_delivery_as_it_was_read() {
    let tenant = Tenant::new(&["content:write", "deliveries:read", "deliveries:write"]).await;
    let (_, delivery) = tenant.client.deliver_planets().await;
    let path = format!("/v1/deliveries/{delivery}");
    let read = tenant.client.get(&path).await;
    let tag = read.header("etag").to_owned();

    let first = tenant
        .client
        .merge_patch_tagged(&path, Some(&tag), &json!({ "title": "Planets, resit" }))
        .await;
    let second = tenant
        .client
        .merge_patch_tagged(
            &path,
            Some(&tag),
            &json!({ "review_policy": "responses_and_solutions" }),
        )
        .await;
    let untagged = tenant
        .client
        .merge_patch_tagged(&path, None, &json!({ "title": "Planets, third sitting" }))
        .await;

    assert_eq!(first.status, StatusCode::OK);
    assert_eq!(
        (second.status, second.code()),
        (
            StatusCode::PRECONDITION_FAILED,
            json!("precondition_failed")
        )
    );
    assert_eq!(
        (untagged.status, untagged.code()),
        (
            StatusCode::PRECONDITION_REQUIRED,
            json!("precondition_required")
        )
    );
    let now = tenant.client.get(&path).await;
    assert_eq!(now.header("etag"), first.header("etag"));
    assert_ne!(now.header("etag"), tag);
    assert_eq!(now.json()["title"], "Planets, resit");
    assert_eq!(now.json()["review_policy"], read.json()["review_policy"]);

    let closed = tenant
        .client
        .send(
            tenant
                .client
                .request(Method::POST, &format!("{path}/close")),
        )
        .await;
    assert_eq!(closed.status, StatusCode::OK);
    let after_close = tenant
        .client
        .merge_patch_tagged(
            &path,
            Some(now.header("etag")),
            &json!({ "title": "Planets, closed" }),
        )
        .await;
    assert_eq!(after_close.status, StatusCode::OK);
    assert_eq!(
        after_close.header("etag"),
        tenant.client.get(&path).await.header("etag")
    );
}

#[tokio::test]
async fn a_change_sent_as_plain_json_is_refused_naming_the_patch_format() {
    let tenant = Tenant::new(&["content:write", "deliveries:read", "deliveries:write"]).await;
    let (_, delivery) = tenant.client.deliver_planets().await;
    let path = format!("/v1/deliveries/{delivery}");
    let before = tenant.client.get(&path).await.json();
    let refused = tenant
        .client
        .send(
            tenant
                .client
                .request(Method::PATCH, &path)
                .json(&json!({ "title": "Planets, resit" })),
        )
        .await;
    assert_eq!(
        (
            refused.status,
            refused.code(),
            refused.header("accept-patch")
        ),
        (
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            json!("unsupported_media_type"),
            "application/merge-patch+json"
        )
    );
    assert_eq!(tenant.client.get(&path).await.json(), before);
}

/// kernel/events#Delivery updated
#[tokio::test]
async fn each_change_of_a_delivery_records_an_event_and_a_repeated_change_none() {
    let tenant = Tenant::new(&["content:write", "deliveries:write", "events:read"]).await;
    let (_, delivery) = tenant.client.deliver_planets().await;
    let path = format!("/v1/deliveries/{delivery}");
    // The last change records an event, which becomes visible after any
    // the repeated changes before it would have recorded.
    for change in [
        json!({ "title": "Planets, resit" }),
        json!({ "title": "Planets, resit" }),
        json!({}),
        json!({ "title": "Planets, resit", "review_policy": "responses" }),
        json!({ "ends_at": "2999-01-11T12:30:00Z" }),
    ] {
        let response = tenant.client.merge_patch(&path, &change).await;
        assert_eq!(response.status, StatusCode::OK, "{change}");
    }
    assert_eq!(
        logged(&tenant, "delivery.updated", 3).await,
        [
            (
                json!("delivery.updated"),
                json!({ "title": "Planets, resit", "review_policy": "none" })
            ),
            (
                json!("delivery.updated"),
                json!({ "title": "Planets, resit", "review_policy": "responses" })
            ),
            (
                json!("delivery.updated"),
                json!({
                    "title": "Planets, resit",
                    "review_policy": "responses",
                    "ends_at": "2999-01-11T12:30:00Z",
                })
            ),
        ]
    );
}

/// kernel/deliveries#Test updated after the delivery is created
#[tokio::test]
async fn an_attempt_delivers_the_test_version_of_its_delivery_after_a_newer_version() {
    let mut scopes = SCOPES.to_vec();
    scopes.push("deliveries:read");
    let tenant = Tenant::new(&scopes).await;
    let (import, delivery) = tenant.client.deliver_planets().await;
    let root = import["root"].as_str().expect("the import names its root");
    let test_id = import["tests"][0]["id"]
        .as_str()
        .expect("the import holds a test");
    let newer = tenant
        .client
        .post_document(
            &format!("/v1/tests/{test_id}/versions"),
            root,
            "test.xml",
            &test("planets", &item_ref("I3", "items/item-3.xml")),
            None,
        )
        .await;
    assert_eq!(newer.json()["version"], 2, "{}", newer.text());

    let (id, token) = tenant.client.start_attempt(&delivery, CANDIDATE).await;
    let attempt = CandidateAttempt {
        tenant: Arc::new(tenant),
        delivery,
        id,
        token,
    };
    let item = attempt.item().await;
    assert_eq!(
        (item.status, &item.json()["item"]),
        (StatusCode::OK, &json!("I1")),
        "the attempt starts at the first item of version 1"
    );
    let retrieved = attempt
        .tenant
        .client
        .get(&format!("/v1/deliveries/{}", attempt.delivery))
        .await;
    assert_eq!(retrieved.json()["test_version"], 1);
}

#[tokio::test]
async fn a_test_version_that_does_not_exist_is_refused() {
    let (tenant, test) = planets().await;
    let response = tenant
        .client
        .post_json(
            "/v1/deliveries",
            &json!({ "test": test, "test_version": 2 }),
            None,
        )
        .await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_request"))
    );
    assert_eq!(response.json()["errors"][0]["field"], "/test_version");
    assert_eq!(deliveries(&tenant).await, json!({ "data": [] }));
}

/// kernel/deliveries#Open deliveries
#[tokio::test]
async fn a_list_by_state_returns_only_the_deliveries_in_that_state() {
    let tenant = Tenant::new(&["content:write", "deliveries:read", "deliveries:write"]).await;
    let (_, open) = tenant.client.deliver_planets().await;
    let (_, closed) = tenant.client.deliver_planets().await;
    let response = tenant.client.close_delivery(&closed, None).await;
    assert_eq!(response.status, StatusCode::OK);
    for (state, delivery) in [("open", &open), ("closed", &closed)] {
        let listed = tenant
            .client
            .get(&format!("/v1/deliveries?state={state}"))
            .await;
        assert_eq!(listed.status, StatusCode::OK);
        let retrieved = tenant
            .client
            .get(&format!("/v1/deliveries/{delivery}"))
            .await
            .json();
        assert_eq!(
            (
                &retrieved["state"],
                &retrieved["title"],
                &retrieved["review_policy"]
            ),
            (&json!(state), &json!("Planets"), &json!("none"))
        );
        assert_eq!(listed.json()["data"], json!([retrieved]), "{state}");
    }
}

/// kernel/deliveries#Deliveries of one test
#[tokio::test]
async fn a_list_by_test_returns_only_the_deliveries_of_that_test() {
    let tenant = Tenant::new(&["content:write", "deliveries:read", "deliveries:write"]).await;
    let (import, first) = tenant.client.deliver_planets().await;
    let test = import["tests"][0]["id"]
        .as_str()
        .expect("the import holds a test");
    let second = tenant.client.deliver_test(test).await;
    tenant
        .client
        .deliver(&package_of_items(&[item("q1", "Red planet", None)]))
        .await;
    let listed = tenant
        .client
        .get(&format!("/v1/deliveries?test={test}"))
        .await;
    assert_eq!(listed.status, StatusCode::OK);
    let ids: Vec<Value> = listed.json()["data"]
        .as_array()
        .expect("a page has data")
        .iter()
        .map(|delivery| delivery["id"].clone())
        .collect();
    assert_eq!(ids, [json!(first), json!(second)]);
    assert_eq!(
        deliveries(&tenant).await["data"]
            .as_array()
            .expect("a page has data")
            .len(),
        3,
        "unfiltered, the list holds every delivery"
    );
}

#[tokio::test]
async fn a_list_of_deliveries_without_an_end_due_is_read_in_one_transaction() {
    let tenant =
        Tenant::logging_statements(&["content:write", "deliveries:read", "deliveries:write"]).await;
    let (_, delivery) = tenant.client.deliver_planets().await;
    let (listed, statements) = tenant
        .statements_of(tenant.client.get("/v1/deliveries"))
        .await;
    assert_eq!(listed.json()["data"][0]["id"], json!(delivery));
    let ends_read = statements
        .iter()
        .position(|statement| statement.message.contains("FROM delivery_ends"))
        .expect("the list looks for ends that have passed");
    let begun_since = statements[ends_read..]
        .iter()
        .any(|statement| statement.message.starts_with("statement: BEGIN"));
    assert!(!begun_since, "{statements:?}");
}

#[tokio::test]
async fn a_list_with_an_unknown_state_and_another_type_s_identifier_is_refused_naming_both() {
    let tenant = Tenant::new(&["deliveries:read"]).await;
    let response = tenant
        .client
        .get("/v1/deliveries?state=archived&test=dlv_01m92q79rwft48nwwxbdjt2j29")
        .await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_request"))
    );
    let fields: Vec<Value> = response.json()["errors"]
        .as_array()
        .expect("the problem lists the errors")
        .iter()
        .map(|error| error["field"].clone())
        .collect();
    assert_eq!(fields, [json!("state"), json!("test")]);
}
