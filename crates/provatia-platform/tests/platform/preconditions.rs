//! Changes made on the resource as it was read: the `ETag` of a `GET` and
//! of a `PATCH`, and the `If-Match` every `PATCH` needs.

use provatia_platform::access::Role;
use reqwest::StatusCode;
use reqwest::header::ETAG;
use serde_json::{Value, json};

use crate::examinations::draft;
use crate::instance::{Answer, Instance};
use crate::support::{KERNEL, published_entries};

/// The code of the problem `answer` holds.
fn code(answer: &Answer) -> Value {
    answer.json::<Value>()["code"].clone()
}

/// The entity tag `answer` carries.
fn tag(answer: &Answer) -> String {
    answer
        .headers()
        .get(ETAG)
        .expect("an ETag")
        .to_str()
        .expect("a tag is ASCII")
        .to_owned()
}

/// services/api-conventions#Another's change first
#[tokio::test]
async fn a_change_made_on_a_staff_member_read_before_a_colleagues_is_refused() {
    let instance = Instance::start(KERNEL).await;
    let organization = instance.database.store_organization("Northfield").await;
    let rina = instance
        .staff_session(organization, "rina@example.org", &[Role::Administrator])
        .await;
    let budi = instance
        .staff_session(organization, "budi@example.org", &[Role::Administrator])
        .await;
    let created: Value = instance
        .post(
            "/v1/staff-members",
            &rina,
            &json!({
                "email_address": "ani@example.org",
                "display_name": "Ani Wijaya",
                "roles": ["invigilator"],
            }),
        )
        .await
        .json();
    let path = format!(
        "/v1/staff-members/{}",
        created["staff_member"]["id"]
            .as_str()
            .expect("an identifier")
    );
    let read = instance.tag_of(&path, &rina).await;
    assert_eq!(read, instance.tag_of(&path, &budi).await);

    let first = instance
        .patch_tagged(
            &path,
            &rina,
            read.as_deref(),
            &json!({ "display_name": "Ani W." }),
        )
        .await;
    let second = instance
        .patch_tagged(
            &path,
            &budi,
            read.as_deref(),
            &json!({ "roles": ["marker"] }),
        )
        .await;

    assert_eq!(first.status(), StatusCode::OK, "{}", first.text());
    assert_eq!(second.status(), StatusCode::PRECONDITION_FAILED);
    assert_eq!(code(&second), "precondition_failed");
    let now: Value = instance.get(&path, &rina).await.json();
    assert_eq!(now["display_name"], "Ani W.");
    assert_eq!(now["roles"], json!(["invigilator"]));
}

/// services/api-conventions#Candidate's progress meanwhile
#[tokio::test]
async fn an_entry_read_before_its_candidate_entered_takes_a_room() {
    let (instance, organization, examination, entries) = published_entries(KERNEL, 1).await;
    let (entry, access_code) = entries[0].clone();
    let session = instance
        .staff_session(organization, "rina@example.org", &[Role::Administrator])
        .await;
    let path = format!("/v1/examinations/{examination}/entries/{entry}");
    let read = instance.tag_of(&path, &session).await;
    let entered = instance.enter(&access_code).await;
    assert!(entered.status().is_success(), "{}", entered.text());

    let changed = instance
        .patch_tagged(
            &path,
            &session,
            read.as_deref(),
            &json!({ "room": "Lab 2" }),
        )
        .await;

    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
    let changed: Value = changed.json();
    assert_eq!(changed["state"], "waiting");
    assert_eq!(changed["room"], "Lab 2");
}

/// services/api-conventions#Tag of a change
#[tokio::test]
async fn the_tag_of_a_change_is_that_of_the_resource_read_after_it() {
    let instance = Instance::start(KERNEL).await;
    let organization = instance.database.store_organization("Northfield").await;
    let session = instance
        .staff_session(organization, "rina@example.org", &[Role::Administrator])
        .await;
    let path = format!("/v1/examinations/{}", draft(&instance, &session).await);

    let changed = instance
        .patch(&path, &session, &json!({ "title": "Algebra 2" }))
        .await;
    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
    let after = tag(&changed);
    let again = instance
        .patch_tagged(
            &path,
            &session,
            Some(&after),
            &json!({ "attempt_limit": 2 }),
        )
        .await;

    assert_eq!(
        instance.tag_of(&path, &session).await.as_deref(),
        Some(tag(&again).as_str())
    );
    assert_eq!(again.status(), StatusCode::OK, "{}", again.text());
    assert_ne!(after, tag(&again));
}
