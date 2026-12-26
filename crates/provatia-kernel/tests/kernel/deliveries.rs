//! Creating, retrieving, changing, and listing deliveries.

use std::sync::Arc;

use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::support::documents::{ITEM_TYPE, TEST_TYPE, item, item_ref, package, test};
use crate::support::{
    CANDIDATE, CandidateAttempt, Checked, SCOPES, Tenant, delivery_uuid, poll, rows_passed_over,
};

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

/// The answer to a request of `tenant` for a delivery of version 1 of `test`,
/// with the members of `members` besides, or in the place of the version.
pub(crate) async fn create(tenant: &Tenant, test: &str, members: &Value) -> Checked {
    let mut body = json!({ "test": test, "test_version": 1 });
    let members = members.as_object().expect("the members are an object");
    body.as_object_mut()
        .expect("the body is an object")
        .extend(members.clone());
    tenant.client.post_json("/v1/deliveries", &body, None).await
}

/// The members that `refused`, a request refused as invalid, names.
pub(crate) fn members_named(refused: &Checked) -> Vec<Value> {
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_request")),
        "{}",
        refused.text()
    );
    refused.json()["errors"]
        .as_array()
        .expect("the problem lists the errors")
        .iter()
        .map(|error| error["field"].clone())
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
    let created = create(&tenant, &test, &json!({})).await;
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
    let given = json!({ "title": "Planets, spring examination", "review_policy": "responses" });
    let created = create(&tenant, &test, &given).await;
    assert_eq!(created.status, StatusCode::CREATED);
    let delivery = created.json();
    assert_eq!(
        (&delivery["title"], &delivery["review_policy"]),
        (&given["title"], &given["review_policy"])
    );
    let id = delivery["id"]
        .as_str()
        .expect("the delivery has an identifier");
    let retrieved = tenant.client.get(&format!("/v1/deliveries/{id}")).await;
    assert_eq!(retrieved.json(), delivery);

    let invalid = json!({ "title": "", "review_policy": "all" });
    let refused = create(&tenant, &test, &invalid).await;
    assert_eq!(members_named(&refused), ["/title", "/review_policy"]);
    assert_eq!(deliveries(&tenant).await["data"], json!([delivery]));
}

/// A delivery carries each setting its request states, and the default of
/// one it leaves out.
///
/// kernel/deliveries#Delivery whose end waits
/// kernel/deliveries#Delivery that states nothing of the end
/// kernel/deliveries#Delivery whose answers are final when chosen
/// kernel/deliveries#Delivery that states nothing of final answers
/// kernel/deliveries#Delivery that warns at one minute
/// kernel/deliveries#Delivery that states no warning
#[tokio::test]
async fn a_delivery_carries_the_settings_stated_and_the_defaults_of_the_others() {
    let (tenant, test) = planets().await;
    let defaults = json!({
        "end_waits_for_answers": false,
        "answers_final_when_chosen": false,
        "time_warning_minutes": 5,
    });
    let stated = json!({
        "end_waits_for_answers": true,
        "answers_final_when_chosen": true,
        "time_warning_minutes": 1,
        "break_seconds": 0,
    });
    for (given, expected) in [(&json!({}), &defaults), (&stated, &stated)] {
        let created = create(&tenant, &test, given).await;
        let path = format!("/v1/deliveries/{}", created.created_id());
        let delivery = tenant.client.get(&path).await.json();
        let carried: Value = stated
            .as_object()
            .expect("the settings are an object")
            .keys()
            .filter_map(|setting| Some((setting.clone(), delivery.get(setting)?.clone())))
            .collect();
        assert_eq!(&carried, expected);
    }
}

/// kernel/deliveries#Warning out of range
/// kernel/deliveries#Limit out of range
#[tokio::test]
async fn a_delivery_takes_each_setting_at_its_bounds_and_refuses_it_past_them() {
    let (tenant, test) = planets().await;
    let keys = |count: usize| {
        json!({
            "config_key": "ab".repeat(32),
            "browser_exam_keys": vec!["cd".repeat(32); count],
        })
    };
    for (setting, taken, refused, named) in [
        (
            "time_warning_minutes",
            [json!(1), json!(60)],
            [json!(0), json!(61)],
            "/time_warning_minutes",
        ),
        (
            "break_seconds",
            [json!(0), json!(86_400)],
            [json!(-1), json!(86_401)],
            "/break_seconds",
        ),
        (
            "safe_exam_browser",
            [keys(1), keys(20)],
            [keys(0), keys(21)],
            "/safe_exam_browser/browser_exam_keys",
        ),
    ] {
        for value in taken {
            let created = create(&tenant, &test, &json!({ setting: value })).await;
            assert_eq!(created.status, StatusCode::CREATED, "{}", created.text());
        }
        let before = deliveries(&tenant).await;
        for value in refused {
            let refused = create(&tenant, &test, &json!({ setting: value })).await;
            assert_eq!(members_named(&refused), [named]);
        }
        assert_eq!(deliveries(&tenant).await, before, "{setting}");
    }
}

/// kernel/deliveries#Changing the title
/// kernel/deliveries#Changing the pinned test
#[tokio::test]
async fn a_client_changes_a_delivery_s_title_and_review_policy_and_nothing_else() {
    let (tenant, test) = planets().await;
    let created = create(&tenant, &test, &json!({})).await.json();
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
    for change in [
        json!({ "title": "", "review_policy": "all" }),
        json!({ "title": null, "review_policy": null }),
    ] {
        let refused = tenant.client.merge_patch(&path, &change).await;
        assert_eq!(members_named(&refused), ["/title", "/review_policy"]);
        assert_eq!(tenant.client.get(&path).await.json(), before, "{change}");
    }
}

/// services/api-conventions#Another's change first
/// services/api-conventions#Change without a tag
/// services/api-conventions#Delivery closed meanwhile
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

    let closed = tenant.client.close_delivery(&delivery, None).await;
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
        .create_version(
            test_id,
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
    let refused = create(&tenant, &test, &json!({ "test_version": 2 })).await;
    assert_eq!(members_named(&refused), ["/test_version"]);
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

/// kernel/deliveries#Open deliveries of a title, the newest first
#[tokio::test]
async fn the_newest_deliveries_of_a_title_lead_and_a_page_repeats_nothing_when_more_are_created() {
    let (tenant, test) = planets().await;
    let deliver = async |title: &str| {
        create(&tenant, &test, &json!({ "title": title }))
            .await
            .created_id()
    };
    let closed = deliver("Épreuve 0").await;
    let response = tenant.client.close_delivery(&closed, None).await;
    assert_eq!(response.status, StatusCode::OK);
    for title in ["Épreuve 1", "Essay", "E\u{301}PREUVE 2", "Épreuve 3"] {
        deliver(title).await;
    }
    let newest = tenant
        .client
        .follow_cursors(
            "/v1/deliveries?state=open&title=épreuve&order=newest_first",
            2,
            async || {
                deliver("Épreuve 4").await;
            },
        )
        .await;
    let titles: Vec<&str> = newest
        .iter()
        .filter_map(|delivery| delivery["title"].as_str())
        .collect();
    assert_eq!(titles, ["Épreuve 3", "E\u{301}PREUVE 2", "Épreuve 1"]);
}

/// 3,000 deliveries closed over the years, and as many ends to come, cost
/// nothing to who looks for a title among the open ones, lists those of
/// another test, or deletes one.
#[tokio::test]
async fn a_list_and_a_deletion_of_deliveries_read_no_others() {
    let tenant =
        Tenant::logging_plans(&["content:write", "deliveries:read", "deliveries:write"]).await;
    let client = &tenant.client;
    let database = tenant.database();
    client.deliver_planets().await;
    for statement in [
        "INSERT INTO deliveries SELECT copy.* FROM deliveries AS copied
         CROSS JOIN generate_series(1, 3000) AS number
         CROSS JOIN LATERAL jsonb_populate_record(copied, jsonb_build_object(
             'delivery_id', gen_random_uuid(), 'title', 'Planets ' || number, 'state', 'closed'
         )) AS copy",
        "INSERT INTO delivery_ends (tenant_id, delivery_id, due_at)
         SELECT tenant_id, delivery_id, now() + interval '1 day' FROM deliveries",
        "ANALYZE deliveries, delivery_ends",
    ] {
        sqlx::query(statement)
            .execute(&database)
            .await
            .unwrap_or_else(|error| panic!("{statement}: {error}"));
    }
    let (import, other) = client
        .deliver_with(
            &package_of_items(&[item("q1", "Red planet", None)]),
            &json!({ "title": "Comets" }),
        )
        .await;
    let test = import["tests"][0]["id"]
        .as_str()
        .expect("the import holds a test");
    for path in [
        "/v1/deliveries?state=open&title=planets&order=oldest_first".to_owned(),
        "/v1/deliveries?state=open&title=planets&order=newest_first".to_owned(),
        format!("/v1/deliveries?test={test}"),
    ] {
        let (page, statements) = tenant.statements_of(client.get(&path)).await;
        assert_eq!(
            page.json()["data"].as_array().map(Vec::len),
            Some(1),
            "{path}"
        );
        let passed = rows_passed_over(&statements, 2);
        assert!(passed.is_empty(), "{path}: {}", passed.join("\n\n"));
    }
    let removal = async {
        let deleted = client.delete(&format!("/v1/deliveries/{other}")).await;
        assert_eq!(deleted.status, StatusCode::ACCEPTED, "{}", deleted.text());
        poll(
            async || -> bool {
                sqlx::query_scalar(
                    "SELECT NOT EXISTS (SELECT FROM deliveries WHERE delivery_id = $1)",
                )
                .bind(delivery_uuid(&other))
                .fetch_one(&database)
                .await
                .expect("the delivery is looked for")
            },
            |removed| *removed,
        )
        .await
    };
    let (removed, statements) = tenant.statements_of(removal).await;
    assert!(removed, "the delivery is removed");
    let passed = rows_passed_over(&statements, 2);
    assert!(passed.is_empty(), "a deletion: {}", passed.join("\n\n"));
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
async fn a_list_refuses_an_unknown_state_and_order_and_another_type_s_identifier_naming_each() {
    let tenant = Tenant::new(&["deliveries:read"]).await;
    let refused = tenant
        .client
        .get("/v1/deliveries?state=archived&test=dlv_01m92q79rwft48nwwxbdjt2j29&order=title")
        .await;
    assert_eq!(members_named(&refused), ["state", "test", "order"]);
}
