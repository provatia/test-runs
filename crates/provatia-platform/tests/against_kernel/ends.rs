//! The window of a published examination changed, its end with the end of
//! its delivery in the kernel: moved later, refused once it has passed, asked
//! for again after a failure, recorded though its answer was lost, and
//! asked for by several requests at once.

use std::time::Duration;

use provatia_kernel_client::{ANY_TAG, AttemptState, DeliveryState, UpdateDelivery};
use provatia_platform::access::Role;
use provatia_platform::examinations::changes;
use reqwest::StatusCode;
use serde_json::{Value, json};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::instance::Answer;
use crate::support::{
    Published, examination_with_entries, from_now, kernel, open_window, pass, publish, signed_in,
    within,
};

/// The end of the delivery of `published`, as the API writes a time.
async fn delivery_end(published: &Published) -> Option<String> {
    published
        .kernel
        .get_delivery(&published.delivery)
        .await
        .expect("the delivery")
        .ends_at
        .map(|ends_at| ends_at.format(&Rfc3339).expect("an RFC 3339 time"))
}

/// The end of the examination of `published`.
async fn examination_end(published: &Published) -> Option<String> {
    published.read().await["ends_at"]
        .as_str()
        .map(str::to_owned)
}

/// Returns once `time`, as the API writes it, is a second ago.
async fn once_passed(time: &str) {
    let time = OffsetDateTime::parse(time, &Rfc3339).expect("an RFC 3339 time");
    let left = time + time::Duration::SECOND - OffsetDateTime::now_utc();
    tokio::time::sleep(Duration::try_from(left).unwrap_or_default()).await;
}

/// The audit records `examination.update`, the events
/// `examination.changed`, and the changes of an end not settled.
async fn recorded(published: &Published) -> (i64, i64, i64) {
    sqlx::query_as(
        "SELECT (SELECT count(*) FROM audit_records
                 WHERE action = 'examination.update' AND actor = 'staff_member'),
                (SELECT count(*) FROM events WHERE type = 'examination.changed'),
                (SELECT count(*) FROM kernel_requests)",
    )
    .fetch_one(&published.instance.database.pool)
    .await
    .expect("the records")
}

/// The fields that the last change of the examination of `published` names in
/// the audit trail.
async fn fields_changed(published: &Published) -> Value {
    let (instance, examination) = (&published.instance, &published.examination);
    let path = format!("/v1/audit-records?action=examination.update&resource={examination}");
    let administrator = published
        .staff_session("auditor@example.org", &[Role::Administrator])
        .await;
    let trail = instance.read(&path, &administrator).await;
    let last = trail["data"].as_array().expect("the records").last();
    last.expect("a record")["changes"].clone()
}

/// Settles the changes left unsettled, as the queue does, once each was
/// asked for long enough ago, which no test may wait for.
async fn settle(published: &Published) {
    let pool = &published.instance.database.pool;
    sqlx::query("UPDATE kernel_requests SET due_at = due_at - interval '5 minutes'")
        .execute(pool)
        .await
        .expect("the requests made earlier");
    changes::settle_each(&published.tenant().await)
        .await
        .expect("the changes are settled");
}

/// The answer to a change of the end to `ends_at` that fails between the
/// kernel's answer and its own commit.
async fn change_failing_to_commit(published: &Published, ends_at: &str) -> Answer {
    let database = &published.instance.database;
    database.fail_commits_writing("examinations").await;
    let failed = published.change(&json!({ "ends_at": ends_at })).await;
    database.allow_commits_writing("examinations").await;
    failed
}

/// platform/examinations#Window extended
#[tokio::test]
async fn an_entry_is_admitted_after_the_first_end_of_admission_once_it_is_extended() {
    let published = Published::with_entries(1).await;
    let entry = published.entry();
    let closing_soon = published
        .change(&json!({ "closes_at": from_now(time::Duration::minutes(10)) }))
        .await;
    assert_eq!(closing_soon.status(), StatusCode::OK);

    let extended = published
        .change(&json!({ "closes_at": from_now(time::Duration::minutes(40)) }))
        .await;
    assert_eq!(extended.status(), StatusCode::OK);
    pass(&published.instance, time::Duration::minutes(20)).await;

    published.started(entry).await;
}

/// platform/examinations#End moved later
#[tokio::test]
async fn an_attempt_goes_on_past_the_first_end_once_it_is_moved_later() {
    let published = Published::with_entries(1).await;
    let entry = published.entry();
    published.started(entry).await;
    let first = from_now(time::Duration::seconds(8));
    let later = from_now(time::Duration::minutes(15));
    let ending = published
        .change(&json!({ "closes_at": first, "ends_at": first }))
        .await;
    assert_eq!(ending.status(), StatusCode::OK, "{}", ending.text());
    assert_eq!(delivery_end(&published).await.as_ref(), Some(&first));

    let moved = published.change(&json!({ "ends_at": later })).await;

    assert_eq!(moved.status(), StatusCode::OK, "{}", moved.text());
    assert_eq!(moved.json::<Value>()["ends_at"], later);
    once_passed(&first).await;
    assert_eq!(published.attempts(None).await, [AttemptState::InProgress]);
    assert_eq!(delivery_end(&published).await, Some(later));
    assert_eq!(recorded(&published).await, (2, 2, 0));
}

/// platform/audit#End moved by a colleague
#[tokio::test]
async fn the_trail_tells_the_end_before_and_after_and_names_the_title_alone() {
    let published = Published::with_entries(1).await;
    let [first, later] = [5, 6].map(|hours| from_now(time::Duration::hours(hours)));
    let ending = published.change(&json!({ "ends_at": first })).await;
    assert_eq!(ending.status(), StatusCode::OK, "{}", ending.text());

    let moved = json!({ "ends_at": later, "title": "Algebra for Budi" });
    let moved = published.change(&moved).await;

    assert_eq!(moved.status(), StatusCode::OK, "{}", moved.text());
    assert_eq!(
        fields_changed(&published).await,
        json!([{ "field": "/ends_at", "before": first, "after": later }, { "field": "/title" }])
    );
}

/// platform/examinations#End moved after it has passed
#[tokio::test]
async fn an_end_that_has_passed_is_not_moved() {
    let published = Published::with_entries(1).await;
    let end = from_now(time::Duration::seconds(4));
    let ending = published
        .change(&json!({ "closes_at": end, "ends_at": end }))
        .await;
    assert_eq!(ending.status(), StatusCode::OK, "{}", ending.text());
    within(Duration::from_secs(30), || async {
        let delivery = published.kernel.get_delivery(&published.delivery).await;
        delivery.expect("the delivery").state == DeliveryState::Closed
    })
    .await;

    let later = json!({ "ends_at": from_now(time::Duration::minutes(15)) });
    let mut refused = published.change(&later).await;
    while refused.status() == StatusCode::PRECONDITION_FAILED {
        // The platform took in the close between the reading and the change.
        refused = published.change(&later).await;
    }

    assert_eq!(refused.status(), StatusCode::CONFLICT);
    let problem: Value = refused.json();
    assert_eq!(problem["code"], "examination_closed", "{problem}");
    assert_eq!(examination_end(&published).await, Some(end));
    assert_eq!(recorded(&published).await, (1, 1, 0));
}

#[tokio::test]
async fn an_end_the_kernel_refuses_changes_nothing_and_is_named() {
    let published = Published::with_entries(1).await;
    let before = published.read().await;

    let refused = published
        .change(&json!({
            "opens_at": from_now(-time::Duration::hours(3)),
            "closes_at": from_now(-time::Duration::hours(2)),
            "ends_at": from_now(-time::Duration::HOUR),
        }))
        .await;

    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let problem: Value = refused.json();
    assert_eq!(problem["code"], "invalid_request");
    assert_eq!(problem["errors"][0]["field"], "/ends_at", "{problem}");
    assert_eq!(published.read().await, before);
    assert_eq!(recorded(&published).await, (0, 0, 0));
}

#[tokio::test]
async fn a_change_of_the_end_repeated_after_a_failed_commit_is_made_once() {
    let published = Published::with_entries(1).await;
    let end = from_now(time::Duration::hours(5));

    let failed = change_failing_to_commit(&published, &end).await;
    assert_eq!(failed.status(), StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(examination_end(&published).await, None);
    let repeated = published.change(&json!({ "ends_at": end })).await;

    assert_eq!(repeated.status(), StatusCode::OK);
    assert_eq!(examination_end(&published).await.as_ref(), Some(&end));
    assert_eq!(delivery_end(&published).await.as_ref(), Some(&end));
    settle(&published).await;
    assert_eq!(examination_end(&published).await, Some(end));
    assert_eq!(recorded(&published).await, (1, 1, 0));
}

/// A change the kernel made whose answer was lost, and which is not
/// repeated, is recorded with who asked for it.
#[tokio::test]
async fn a_change_of_the_end_that_is_not_repeated_is_recorded_by_the_queue() {
    let published = Published::with_entries(1).await;
    let end = from_now(time::Duration::hours(5));
    change_failing_to_commit(&published, &end).await;
    assert_eq!(recorded(&published).await, (0, 0, 1));

    settle(&published).await;

    assert_eq!(examination_end(&published).await.as_ref(), Some(&end));
    assert_eq!(delivery_end(&published).await.as_ref(), Some(&end));
    assert_eq!(recorded(&published).await, (1, 1, 0));
    assert_eq!(
        fields_changed(&published).await,
        json!([{ "field": "/ends_at", "after": end }])
    );
}

/// platform/examinations#Examination that ended by a change whose answer was lost
#[tokio::test]
async fn an_examination_that_ended_by_a_change_whose_answer_was_lost_names_who_asked() {
    let published = Published::with_entries(1).await;
    published.started(published.entry()).await;
    let end = from_now(time::Duration::seconds(4));
    let database = &published.instance.database;
    database.fail_commits_writing("examinations").await;
    let failed = published
        .change(&json!({ "closes_at": end, "ends_at": end }))
        .await;
    database.allow_commits_writing("examinations").await;
    assert_eq!(failed.status(), StatusCode::INTERNAL_SERVER_ERROR);
    within(Duration::from_secs(30), || async {
        published.read().await["state"] == "closed"
    })
    .await;
    assert_eq!(recorded(&published).await, (0, 0, 1));

    settle(&published).await;

    let closed = published.read().await;
    assert_eq!(closed["state"], "closed");
    assert_eq!([&closed["closes_at"], &closed["ends_at"]], [&end, &end]);
    assert_eq!(recorded(&published).await, (1, 1, 0));
}

/// The end of a change whose answer was lost may precede an end of
/// admission moved since; the delivery then takes the examination's again.
#[tokio::test]
async fn an_end_the_window_no_longer_takes_is_taken_back_from_the_delivery() {
    let published = Published::with_entries(1).await;
    let end = from_now(time::Duration::hours(5));
    change_failing_to_commit(&published, &end).await;
    let extended = published
        .change(&json!({ "closes_at": from_now(time::Duration::hours(6)) }))
        .await;
    assert_eq!(extended.status(), StatusCode::OK);
    assert_eq!(delivery_end(&published).await, Some(end));

    settle(&published).await;

    assert_eq!(examination_end(&published).await, None);
    assert_eq!(delivery_end(&published).await, None);
    assert_eq!(recorded(&published).await, (1, 1, 0));
}

#[tokio::test]
async fn of_changes_of_the_end_made_at_once_on_one_read_one_is_made_and_both_services_keep_it() {
    let published = Published::with_entries(1).await;
    let path = format!("/v1/examinations/{}", published.examination);
    let tag = published.instance.tag_of(&path, &published.session).await;
    let changes = (5..13).map(|hours| {
        let change = json!({ "ends_at": from_now(time::Duration::hours(hours)) });
        let (published, path, tag) = (&published, &path, tag.as_deref());
        async move {
            published
                .instance
                .patch_tagged(path, &published.session, tag, &change)
                .await
        }
    });

    let answers = futures_util::future::join_all(changes).await;

    let statuses: Vec<StatusCode> = answers.iter().map(Answer::status).collect();
    assert_eq!(
        statuses
            .iter()
            .filter(|status| **status == StatusCode::OK)
            .count(),
        1,
        "{statuses:?}"
    );
    assert!(
        statuses
            .iter()
            .all(|status| [StatusCode::OK, StatusCode::PRECONDITION_FAILED].contains(status)),
        "{statuses:?}"
    );
    let kept = examination_end(&published).await;
    assert!(kept.is_some());
    assert_eq!(delivery_end(&published).await, kept);
    assert_eq!(recorded(&published).await, (1, 1, 0));
}

/// The examination is locked while a change waits to be recorded, and
/// another instance has the kernel make a second and records it: the first,
/// made on a read before the second, is refused, and the delivery is given
/// the second's end again.
#[tokio::test]
async fn a_change_of_the_end_read_before_another_recorded_is_refused_and_undone() {
    let published = Published::with_entries(1).await;
    let end = from_now(time::Duration::hours(5));
    let other_at = from_now(time::Duration::hours(6));
    let other = OffsetDateTime::parse(&other_at, &Rfc3339).expect("an RFC 3339 time");
    let pool = &published.instance.database.pool;
    let mut other_instance = pool.begin().await.expect("a transaction");
    sqlx::query("SELECT FROM examinations FOR NO KEY UPDATE")
        .execute(&mut *other_instance)
        .await
        .expect("the examination locked");

    let change = json!({ "ends_at": end });
    let change = published.change(&change);
    let changed_meanwhile = async {
        within(Duration::from_secs(8), || async {
            delivery_end(&published).await.as_ref() == Some(&end)
        })
        .await;
        let update = UpdateDelivery {
            ends_at: Some(Some(other)),
            ..UpdateDelivery::default()
        };
        published
            .kernel
            .update_delivery(&published.delivery, &update, ANY_TAG)
            .await
            .expect("the other change");
        // Another instance records its change while the first waits, which no
        // request can be timed to.
        sqlx::query("UPDATE examinations SET ends_at = $1, end_changes = end_changes + 1")
            .bind(other)
            .execute(&mut *other_instance)
            .await
            .expect("the other change recorded");
        other_instance.commit().await.expect("the commit");
    };
    let (changed, ()) = tokio::join!(change, changed_meanwhile);

    assert_eq!(
        changed.status(),
        StatusCode::PRECONDITION_FAILED,
        "{}",
        changed.text()
    );
    assert_eq!(examination_end(&published).await, Some(other_at.clone()));
    assert_eq!(delivery_end(&published).await, Some(other_at));
    assert_eq!(recorded(&published).await, (0, 0, 0));
}

/// The first change names no read of the examination, and the second, which
/// another instance records while the first waits, moves the end of
/// admission past the end the first asked for: asked for again, the first is
/// refused, so the delivery keeps no end of it.
#[tokio::test]
async fn a_change_of_the_end_refused_when_asked_for_again_is_undone() {
    let published = Published::with_entries(1).await;
    let end = from_now(time::Duration::hours(5));
    let pool = &published.instance.database.pool;
    let mut other_instance = pool.begin().await.expect("a transaction");
    sqlx::query("SELECT FROM examinations FOR NO KEY UPDATE")
        .execute(&mut *other_instance)
        .await
        .expect("the examination locked");

    let path = format!("/v1/examinations/{}", published.examination);
    let change = json!({ "ends_at": end });
    let change = published
        .instance
        .patch_tagged(&path, &published.session, Some(ANY_TAG), &change);
    let changed_meanwhile = async {
        within(Duration::from_secs(8), || async {
            delivery_end(&published).await.as_ref() == Some(&end)
        })
        .await;
        sqlx::query(
            "UPDATE examinations
             SET closes_at = now() + interval '6 hours', end_changes = end_changes + 1",
        )
        .execute(&mut *other_instance)
        .await
        .expect("the other change recorded");
        other_instance.commit().await.expect("the commit");
    };
    let (refused, ()) = tokio::join!(change, changed_meanwhile);

    assert_eq!(
        refused.status(),
        StatusCode::UNPROCESSABLE_ENTITY,
        "{}",
        refused.text()
    );
    assert_eq!(examination_end(&published).await, None);
    assert_eq!(delivery_end(&published).await, None);
    assert_eq!(recorded(&published).await, (0, 0, 0));
}

/// The draft is locked, and its end changed, before the publication reads
/// it, and the change committed once the kernel holds the delivery of the
/// earlier end.
#[tokio::test]
async fn a_draft_changed_while_its_publication_waits_for_the_kernel_is_not_published() {
    let (instance, session, credential) = signed_in(&[Role::Author, Role::Invigilator]).await;
    let examination = examination_with_entries(
        &instance,
        &session,
        (&provatia_service_testing::content::files(), 1),
        &open_window(),
    )
    .await;
    let kernel = kernel(&credential);
    let mut change = instance.database.pool.begin().await.expect("a transaction");
    // A change that holds the draft until the publication has asked the
    // kernel, which no request can be timed to.
    sqlx::query("UPDATE examinations SET ends_at = closes_at")
        .execute(&mut *change)
        .await
        .expect("the draft changed");

    let deliveries = async || {
        kernel
            .list_deliveries(&provatia_kernel_client::DeliveryQuery::default())
            .await
            .expect("the tenant's deliveries")
            .data
    };
    let publication = publish(&instance, &session, &examination);
    let changed_meanwhile = async {
        within(Duration::from_secs(8), || async {
            deliveries().await.len() == 1
        })
        .await;
        change.commit().await.expect("the change commits");
    };
    let (refused, ()) = tokio::join!(publication, changed_meanwhile);

    assert_eq!(refused.status(), StatusCode::CONFLICT, "{}", refused.text());
    assert_eq!(refused.json::<Value>()["code"], "examination_changed");
    let published = publish(&instance, &session, &examination).await;
    assert_eq!(published.status(), StatusCode::OK, "{}", published.text());
    let published: Value = published.json();
    let named = deliveries()
        .await
        .into_iter()
        .find(|delivery| published["delivery"] == delivery.id.as_str())
        .expect("the delivery the examination names");
    assert!(named.ends_at.is_some());
}
