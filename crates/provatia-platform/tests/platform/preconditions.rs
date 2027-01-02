//! Changes made on the resource as it was read: the `ETag` of a `GET` and
//! of a `PATCH`, the `If-Match` every `PATCH` needs, and that of a deletion.

use provatia_platform::access::Role;
use provatia_platform::examinations::entries;
use reqwest::header::{ETAG, IF_MATCH};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::entries::records;
use crate::examinations::draft;
use crate::instance::{Answer, Instance, SendChecked, wait_for_locks};
use crate::support::{KERNEL, published_entries, signed_in, transaction_of_the_organization};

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

/// The answer to the deletion of `path` on what a `GET` of it was tagged
/// `read` with.
async fn delete_on(instance: &Instance, path: &str, session: &str, read: &str) -> Answer {
    let request = instance.with_session(Method::DELETE, path, session);
    request.header(IF_MATCH, read).send_checked().await
}

/// platform/examinations#Examination published and closed since it was read
/// platform/examinations#Draft changed as it is deleted
#[tokio::test]
async fn an_examination_is_deleted_as_its_client_read_it_or_not_at_all() {
    let (instance, session) = signed_in(&[Role::Administrator]).await;
    let pool = &instance.database.pool;
    let path = format!("/v1/examinations/{}", draft(&instance, &session).await);
    let read = async || instance.tag_of(&path, &session).await.expect("a tag");
    let deleted_as_changed = async |title: &str| {
        let as_read = read().await;
        let mut held = pool.begin().await.expect("a transaction");
        sqlx::query("UPDATE examinations SET title = $1")
            .bind(title)
            .execute(&mut *held)
            .await
            .expect("a colleague's change");
        let deletion = delete_on(&instance, &path, &session, &as_read);
        let (deleted, ()) = tokio::join!(deletion, async {
            wait_for_locks(pool, 1).await;
            held.commit().await.expect("the change is made");
        });
        deleted
    };

    let changed = deleted_as_changed("Algebra 2").await;
    let changed_draft = read().await;
    // A close asks a kernel, which this suite runs without.
    sqlx::query(
        "UPDATE examinations SET state = 'closed', closed_at = now(), delivery_id = 'dlv_1'",
    )
    .execute(pool)
    .await
    .expect("the examination closed");
    let closed = delete_on(&instance, &path, &session, &changed_draft).await;
    let changed_since = deleted_as_changed("Algebra 3").await;

    for refused in [changed, closed, changed_since] {
        assert_eq!(refused.status(), StatusCode::PRECONDITION_FAILED);
        assert_eq!(code(&refused), "precondition_failed");
    }
    let kept: Value = instance.get(&path, &session).await.json();
    assert_eq!(kept["title"], "Algebra 3");
}

/// platform/examinations#Result released since it was read
#[tokio::test]
async fn an_examination_is_not_deleted_once_a_result_was_released_since_it_was_read() {
    let (instance, organization, examination, entered) = published_entries(KERNEL, 2).await;
    let session = instance
        .staff_session(organization, "dewi@example.org", &[Role::Administrator])
        .await;
    let path = format!("/v1/examinations/{examination}");
    // A close asks a kernel, which this suite runs without.
    sqlx::query("UPDATE examinations SET state = 'closed', closed_at = now()")
        .execute(&instance.database.pool)
        .await
        .expect("the examination closed");
    let read = async || instance.tag_of(&path, &session).await.expect("a tag");
    let unreleased = read().await;
    let mut tags = vec![unreleased.clone(), read().await];
    for (entry, _) in &entered {
        let (mut transaction, _) = transaction_of_the_organization(&instance).await;
        entries::update_released(&mut transaction, &[*entry], None)
            .await
            .expect("a colleague's release");
        transaction.commit().await.expect("the release is made");
        tags.push(read().await);
    }

    let refused = delete_on(&instance, &path, &session, &unreleased).await;

    assert_eq!(refused.status(), StatusCode::PRECONDITION_FAILED);
    assert_eq!(code(&refused), "precondition_failed");
    assert_eq!(tags[0], tags[1]);
    assert_ne!(tags[1], tags[2]);
    assert_ne!(tags[2], tags[3]);
    let title = json!({ "title": "Algebra 2" });
    let changed = instance
        .patch_tagged(&path, &session, Some(&tags[3]), &title)
        .await;
    assert_eq!(tag(&changed), read().await);
}

/// platform/entries#Entry changed since it was read
#[tokio::test]
async fn an_entry_is_deleted_as_its_client_read_it_or_not_at_all() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    let examination = draft(&instance, &session).await;
    let entries = format!("/v1/examinations/{examination}/entries");
    let entered = json!({ "candidate_records": records(&instance, &session, 1).await });
    let entered = instance.post(&entries, &session, &entered).await;
    let entry = &entered.json::<Value>()["added"][0]["id"];
    let path = format!("{entries}/{}", entry.as_str().expect("an entry"));
    let read = async || instance.tag_of(&path, &session).await.expect("a tag");
    let before = read().await;
    let given = json!({ "room": "Lab 2" });
    instance.patch(&path, &session, &given).await;

    let refused = delete_on(&instance, &path, &session, &before).await;
    let kept = instance.read(&path, &session).await;
    let deleted = delete_on(&instance, &path, &session, &read().await).await;

    assert_eq!(refused.status(), StatusCode::PRECONDITION_FAILED);
    assert_eq!(code(&refused), "precondition_failed");
    assert_eq!(kept["room"], "Lab 2");
    assert_eq!(deleted.status(), StatusCode::NO_CONTENT);
}
