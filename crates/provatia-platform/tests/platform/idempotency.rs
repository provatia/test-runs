//! Pagination and idempotency, shared with the kernel: lists a page at a
//! time, and a request that creates a resource or acts on one made once
//! for each idempotency key of an organisation within 24 hours.

use provatia_platform::access::Role;
use provatia_platform::database::organization_transaction;
use provatia_platform::expiry;
use provatia_platform::id::OrganizationId;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use tokio::task::JoinSet;

use crate::instance::{Answer, Instance, SendChecked};
use crate::support::{KERNEL, description, published_entries};

/// An instance with an organisation, and a staff session in it of an
/// administrator.
async fn administrator() -> (Instance, OrganizationId, String) {
    let instance = Instance::start(KERNEL).await;
    let organization = instance.database.store_organization("Northfield").await;
    let session = instance
        .staff_session(organization, "rina@example.org", &[Role::Administrator])
        .await;
    (instance, organization, session)
}

/// The answer to the creation of the candidate record `body` with the staff
/// session `session` and the idempotency key `key`.
async fn create_record(instance: &Instance, session: &str, key: &str, body: &Value) -> Answer {
    instance
        .with_session(Method::POST, "/v1/candidate-records", session)
        .header("Idempotency-Key", key)
        .json(body)
        .send_checked()
        .await
}

/// The candidate records the database of `instance` holds.
async fn records(instance: &Instance) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM candidate_records")
        .fetch_one(&instance.database.pool)
        .await
        .expect("the records are counted")
}

/// platform/api-conventions#Repeated staff member creation
#[tokio::test]
async fn a_repeated_creation_of_a_staff_member_creates_one_and_discloses_no_link_again() {
    let (instance, _, session) = administrator().await;
    let create = || async {
        instance
            .with_session(Method::POST, "/v1/staff-members", &session)
            .header("Idempotency-Key", "create-ani")
            .json(&json!({
                "email_address": "ani@example.org",
                "display_name": "Ani Wijaya",
                "roles": ["marker"],
            }))
            .send_checked()
            .await
    };

    let first = create().await;
    let second = create().await;

    assert_eq!(first.status(), StatusCode::CREATED);
    assert_eq!(second.status(), StatusCode::CREATED);
    let (first, second): (Value, Value) = (first.json(), second.json());
    assert!(first["invitation_link"].is_string());
    assert!(second.get("invitation_link").is_none(), "{second}");
    assert_eq!(second["staff_member"]["id"], first["staff_member"]["id"]);
    let created: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM staff_members WHERE email_address = 'ani@example.org'",
    )
    .fetch_one(&instance.database.pool)
    .await
    .expect("the staff members are counted");
    assert_eq!(created, 1);
}

#[tokio::test]
async fn a_key_repeated_with_another_body_is_refused() {
    let (instance, _, session) = administrator().await;
    let first = create_record(
        &instance,
        &session,
        "create-1",
        &json!({ "name": "Budi Santoso", "reference": "2027-0042" }),
    )
    .await;

    let other = create_record(
        &instance,
        &session,
        "create-1",
        &json!({ "name": "Budi Santoso", "reference": "2027-0043" }),
    )
    .await;

    assert_eq!(first.status(), StatusCode::CREATED);
    assert_eq!(other.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(other.json::<Value>()["code"], "idempotency_key_reused");
    assert_eq!(records(&instance).await, 1);
}

#[tokio::test]
async fn repeats_sent_together_create_one_resource() {
    let (instance, _, session) = administrator().await;
    let mut repeats = JoinSet::new();
    for _ in 0..8 {
        let request = instance
            .with_session(Method::POST, "/v1/candidate-records", &session)
            .header("Idempotency-Key", "create-1")
            .json(&json!({ "name": "Budi Santoso", "reference": "2027-0042" }));
        repeats.spawn(async move {
            let answer = request.send_checked().await;
            assert_eq!(answer.status(), StatusCode::CREATED);
            answer.json::<Value>()["id"].clone()
        });
    }

    let identifiers = repeats.join_all().await;

    assert_eq!(records(&instance).await, 1);
    assert!(identifiers.iter().all(|id| *id == identifiers[0]));
}

/// platform/candidates#Same reference in two organisations
#[tokio::test]
async fn one_key_in_two_organizations_creates_a_resource_in_each() {
    let (instance, _, session) = administrator().await;
    let other = instance.database.store_organization("Southfield").await;
    let other_session = instance
        .staff_session(other, "dewi@example.org", &[Role::Administrator])
        .await;
    let body = json!({ "name": "Budi Santoso", "reference": "2027-0042" });

    let ours = create_record(&instance, &session, "create-1", &body).await;
    let theirs = create_record(&instance, &other_session, "create-1", &body).await;

    assert_eq!(ours.status(), StatusCode::CREATED);
    assert_eq!(theirs.status(), StatusCode::CREATED);
    assert_ne!(ours.json::<Value>()["id"], theirs.json::<Value>()["id"]);
}

#[tokio::test]
async fn a_key_past_its_24_hours_is_new_and_the_queue_deletes_it() {
    let (instance, organization, session) = administrator().await;
    let body = json!({ "name": "Budi Santoso", "reference": "2027-0042" });
    create_record(&instance, &session, "create-1", &body).await;
    // A key is kept for 24 hours, longer than a test may wait.
    sqlx::query("UPDATE idempotency_keys SET created_at = now() - interval '25 hours'")
        .execute(&instance.database.pool)
        .await
        .expect("the key used 25 hours ago");

    // Another request with the key, which a key still in use would refuse.
    let other = json!({ "name": "Ani Wulandari", "reference": "2027-0043" });
    let later = create_record(&instance, &session, "create-1", &other).await;
    // A key is kept for 24 hours, longer than a test may wait.
    sqlx::query("UPDATE idempotency_keys SET created_at = now() - interval '25 hours'")
        .execute(&instance.database.pool)
        .await
        .expect("the key used 25 hours ago");
    expiry::delete_expired(&instance.database.pool, organization)
        .await
        .expect("the expired records are deleted");

    assert_eq!(later.status(), StatusCode::CREATED);
    assert_eq!(records(&instance).await, 2);
    let mut transaction = organization_transaction(&instance.database.pool, organization)
        .await
        .expect("a transaction of the organisation");
    let keys: i64 = sqlx::query_scalar("SELECT count(*) FROM idempotency_keys")
        .fetch_one(&mut *transaction)
        .await
        .expect("the keys are counted");
    assert_eq!(keys, 0);
}

/// platform/api-conventions#Iterating to the end
#[tokio::test]
async fn the_250_entries_of_an_examination_come_in_pages_of_100_100_and_50() {
    let (instance, organization, _, _) = published_entries(KERNEL, 250).await;
    let session = instance
        .staff_session(organization, "rina@example.org", &[Role::Administrator])
        .await;
    let listed: Value = instance
        .with_session(Method::GET, "/v1/examinations", &session)
        .send_checked()
        .await
        .json();
    let examination = listed["data"][0]["id"].as_str().expect("an examination");

    let mut pages = Vec::new();
    let mut seen = Vec::new();
    let mut cursor: Option<String> = None;
    loop {
        let query = cursor.map_or_else(String::new, |cursor| format!("?cursor={cursor}"));
        let page: Value = instance
            .with_session(
                Method::GET,
                &format!("/v1/examinations/{examination}/entries{query}"),
                &session,
            )
            .send_checked()
            .await
            .json();
        let data = page["data"].as_array().expect("a page");
        pages.push(data.len());
        seen.extend(data.iter().map(|entry| entry["id"].clone()));
        cursor = page["next_cursor"].as_str().map(ToOwned::to_owned);
        if cursor.is_none() {
            break;
        }
    }

    assert_eq!(pages, [100, 100, 50]);
    let mut distinct = seen.clone();
    distinct.sort_by_key(ToString::to_string);
    distinct.dedup();
    assert_eq!(distinct.len(), 250);
}

/// platform/api-conventions#Limit too large
#[tokio::test]
async fn a_limit_of_101_is_refused_naming_it() {
    let (instance, _, session) = administrator().await;

    let description = description();
    let paths = description["paths"].as_object().expect("the paths");
    let lists: Vec<&String> = paths
        .iter()
        .filter(|(path, item)| {
            let parameters = item["get"]["parameters"].as_array();
            !path.contains('{')
                && parameters
                    .is_some_and(|all| all.iter().any(|parameter| parameter["name"] == "cursor"))
        })
        .map(|(path, _)| path)
        .collect();
    assert!(lists.len() >= 8, "{lists:?}");
    for list in lists {
        for (query, field) in [("limit=101", "limit"), ("cursor=none", "cursor")] {
            let refused = instance
                .with_session(Method::GET, &format!("{list}?{query}"), &session)
                .send_checked()
                .await;
            assert_eq!(
                refused.status(),
                StatusCode::UNPROCESSABLE_ENTITY,
                "{list}?{query}"
            );
            assert_eq!(refused.json::<Value>()["errors"][0]["field"], field);
        }
    }
}
