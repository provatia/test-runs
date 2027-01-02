//! The deletion of closed examinations whose retention has passed: with
//! their results in the kernel and the candidate records they leave, once
//! however often it is tried, and stopped by a retention taken away in
//! time.

use std::time::Duration;

use provatia_kernel_client::ProblemCode;
use provatia_kernel_testing::recording::RecordingProxy;
use provatia_platform::access::Role;
use provatia_platform::examinations::deletion;
use reqwest::StatusCode;
use serde_json::{Value, json};

use crate::deleted_examinations::{admitted_and_closed, refused};
use crate::support::{
    Published, erasure_completed, examination_members, open_window, within, work_done, work_due,
};

/// An administrator's staff session in the organisation of `published`.
async fn administrator(published: &Published) -> String {
    published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await
}

/// Gives closed examinations in the organisation of `published` the
/// retention `days`, or with `None` takes it away, as `administrator`.
async fn retain(published: &Published, administrator: &str, days: Option<i32>) {
    let changed = published
        .instance
        .patch(
            "/v1/organization",
            administrator,
            &json!({ "examination_retention_days": days }),
        )
        .await;
    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
}

/// Passes `time`, which no test may wait for, since each close and since
/// the retention was given.
async fn pass(published: &Published, time: time::Duration) {
    let time = Duration::try_from(time).expect("a time that passes");
    for statement in [
        "UPDATE examinations SET closed_at = closed_at - $1",
        "UPDATE organizations
         SET examination_retention_set_at = examination_retention_set_at - $1",
    ] {
        sqlx::query(statement)
            .bind(time)
            .execute(&published.instance.database.pool)
            .await
            .expect("the times moved");
    }
}

/// The status of the answer to a GET of `path` with `session`.
async fn status(published: &Published, session: &str, path: &str) -> StatusCode {
    published.instance.get(path, session).await.status()
}

/// The status of the answer to reading the examination of `published`.
async fn examination(published: &Published) -> StatusCode {
    let path = format!("/v1/examinations/{}", published.examination);
    status(published, &published.session, &path).await
}

/// Whether the kernel holds the delivery of `published`.
async fn is_delivery_held(published: &Published) -> bool {
    match published.kernel.get_delivery(&published.delivery).await {
        Ok(_) => true,
        answer => {
            assert_eq!(refused(answer), ProblemCode::NotFound);
            false
        }
    }
}

/// How many rows `statement` counts.
async fn count(published: &Published, statement: &'static str) -> i64 {
    sqlx::query_scalar(statement)
        .fetch_one(&published.instance.database.pool)
        .await
        .expect("a count")
}

/// The records and the events of the deletion of examinations.
async fn recorded(published: &Published) -> (i64, i64) {
    (
        count(
            published,
            "SELECT count(*) FROM audit_records WHERE action LIKE 'examination.%'
                 AND action IN ('examination.expire', 'examination.delete')",
        )
        .await,
        count(
            published,
            "SELECT count(*) FROM events WHERE type = 'examination.deleted'",
        )
        .await,
    )
}

/// platform/examinations#Retention of a closed examination passed
/// platform/candidates#Candidate of the deleted examination alone
/// platform/candidates#Candidate of a group or of another examination
#[tokio::test]
async fn a_closed_examination_goes_with_its_results_and_the_records_it_leaves() {
    let published = Published::with_entries(3).await;
    let instance = &published.instance;
    let attempts = admitted_and_closed(&published).await;
    let administrator = administrator(&published).await;
    let records: Vec<String> = published
        .entries()
        .await
        .iter()
        .map(|entry| {
            entry["candidate_record"]
                .as_str()
                .expect("a record")
                .to_owned()
        })
        .collect();
    let group = instance
        .post("/v1/groups", &administrator, &json!({ "name": "Year 12" }))
        .await
        .json_with(StatusCode::CREATED);
    let members = format!(
        "/v1/groups/{}/members",
        group["id"].as_str().expect("an id")
    );
    instance
        .post(
            &members,
            &administrator,
            &json!({ "candidate_records": [records[0]] }),
        )
        .await
        .json_with(StatusCode::OK);
    let held = published.read().await;
    let test = json!({ "id": held["test"], "version": held["test_version"] });
    let draft = instance
        .post(
            "/v1/examinations",
            &administrator,
            &examination_members(&test, &open_window()),
        )
        .await
        .json_with(StatusCode::CREATED);
    let draft = draft["id"].as_str().expect("an id");
    instance
        .post(
            &format!("/v1/examinations/{draft}/entries"),
            &administrator,
            &json!({ "candidate_records": [records[1]] }),
        )
        .await
        .json_with(StatusCode::OK);
    retain(&published, &administrator, Some(90)).await;

    pass(
        &published,
        time::Duration::days(90) - time::Duration::hours(1),
    )
    .await;
    work_done(instance, "deletions").await;
    assert_eq!(examination(&published).await, StatusCode::OK);
    assert!(is_delivery_held(&published).await);

    pass(&published, time::Duration::hours(1)).await;
    work_done(instance, "deletions").await;
    assert_eq!(examination(&published).await, StatusCode::NOT_FOUND);
    assert!(!is_delivery_held(&published).await);
    for attempt in &attempts {
        assert_eq!(
            refused(published.kernel.get_result(attempt).await),
            ProblemCode::NotFound
        );
    }
    let mut held = Vec::new();
    for record in &records {
        let path = format!("/v1/candidate-records/{record}");
        held.push(status(&published, &administrator, &path).await);
    }
    assert_eq!(
        held,
        [StatusCode::OK, StatusCode::OK, StatusCode::NOT_FOUND]
    );
    erasure_completed(instance).await;
    let erased: Vec<String> =
        sqlx::query_scalar("SELECT resource FROM events WHERE type = 'candidate.erased'")
            .fetch_all(&instance.database.pool)
            .await
            .expect("the events");
    assert_eq!(erased, [records[2].clone()]);
}

/// platform/examinations#Retention given with old examinations
/// platform/audit#Examination deleted by its retention
#[tokio::test]
async fn an_old_examination_stays_7_days_after_the_retention_is_given_and_its_end_is_recorded() {
    let published = Published::with_entries(2).await;
    let instance = &published.instance;
    admitted_and_closed(&published).await;
    let administrator = administrator(&published).await;
    pass(&published, time::Duration::days(730)).await;
    retain(&published, &administrator, Some(365)).await;

    pass(
        &published,
        time::Duration::days(7) - time::Duration::hours(1),
    )
    .await;
    work_done(instance, "deletions").await;
    assert_eq!(examination(&published).await, StatusCode::OK);

    pass(&published, time::Duration::hours(1)).await;
    work_done(instance, "deletions").await;
    assert_eq!(examination(&published).await, StatusCode::NOT_FOUND);
    let me = instance.read("/v1/me", &administrator).await;
    let trail = instance
        .read(
            &format!(
                "/v1/audit-records?actor={}",
                me["id"].as_str().expect("an id")
            ),
            &administrator,
        )
        .await;
    let mut actions: Vec<&str> = trail["data"]
        .as_array()
        .expect("the audit records")
        .iter()
        .map(|record: &Value| record["action"].as_str().expect("an action"))
        .filter(|action| !action.starts_with("staff."))
        .collect();
    actions.sort_unstable();
    assert_eq!(
        actions,
        [
            "candidate.expire",
            "candidate.expire",
            "examination.expire",
            "organization.set_examination_retention",
        ]
    );
    assert_eq!(recorded(&published).await, (1, 1));
}

/// platform/examinations#Retention taken away in time
#[tokio::test]
async fn no_examination_goes_once_the_retention_is_taken_away() {
    let published = Published::with_entries(1).await;
    admitted_and_closed(&published).await;
    let administrator = administrator(&published).await;
    retain(&published, &administrator, Some(90)).await;
    pass(
        &published,
        time::Duration::days(90) - time::Duration::hours(1),
    )
    .await;

    retain(&published, &administrator, None).await;

    pass(&published, time::Duration::hours(2)).await;
    work_done(&published.instance, "deletions").await;
    assert_eq!(examination(&published).await, StatusCode::OK);
    assert!(is_delivery_held(&published).await);
}

/// The queue has asked for the deletion since an hour ago, as while no kernel
/// answered, and the record holds when it was made.
///
/// platform/examinations#Retention taken away after the delivery is deleted
#[tokio::test]
async fn a_deletion_the_kernel_made_is_completed_though_the_retention_is_taken_away() {
    let published = Published::with_entries(1).await;
    let instance = &published.instance;
    admitted_and_closed(&published).await;
    let administrator = administrator(&published).await;
    retain(&published, &administrator, Some(90)).await;
    pass(&published, time::Duration::days(91)).await;
    let deletions = "examination_deletions";
    instance.database.fail_commits_writing(deletions).await;
    within(Duration::from_secs(60), || async {
        work_due(instance, "deletions").await;
        !is_delivery_held(&published).await
    })
    .await;

    retain(&published, &administrator, None).await;
    assert_eq!(recorded(&published).await, (0, 0));
    sqlx::query("UPDATE kernel_requests SET asked_at = asked_at - interval '1 hour'")
        .execute(&instance.database.pool)
        .await
        .expect("the deletion asked for earlier");
    instance.database.allow_commits_writing(deletions).await;
    work_done(instance, "deletions").await;

    assert_eq!(examination(&published).await, StatusCode::NOT_FOUND);
    assert_eq!(recorded(&published).await, (1, 1));
    let within_the_hour = "SELECT count(*) FROM audit_records
         WHERE action = 'examination.expire' AND recorded_at > now() - interval '30 minutes'";
    assert_eq!(count(&published, within_the_hour).await, 1);
    assert_eq!(
        count(&published, "SELECT count(*) FROM candidate_records").await,
        0
    );
}

/// platform/examinations#Retention taken away while the kernel is gone
#[tokio::test]
async fn an_examination_stays_whose_retention_is_taken_away_while_the_kernel_is_gone() {
    let proxy = RecordingProxy::start().await;
    let files = provatia_service_testing::content::files();
    let published = Published::through(proxy.url().as_str(), &files, 1).await;
    let instance = &published.instance;
    let attempts = admitted_and_closed(&published).await;
    let administrator = administrator(&published).await;
    retain(&published, &administrator, Some(90)).await;
    pass(&published, time::Duration::days(91)).await;
    proxy.stop_after("", 0);
    within(Duration::from_secs(60), || async {
        work_due(instance, "deletions").await;
        count(
            &published,
            "SELECT count(*) FROM queued_work WHERE kind = 'deletions' AND failures > 0",
        )
        .await
            == 1
    })
    .await;

    retain(&published, &administrator, None).await;
    proxy.restart();
    work_done(instance, "deletions").await;

    assert_eq!(examination(&published).await, StatusCode::OK);
    published
        .kernel
        .get_result(&attempts[0])
        .await
        .expect("the result stays");
    let left = count(&published, "SELECT count(*) FROM kernel_requests").await;
    assert_eq!((left, recorded(&published).await), (0, (0, 0)));
}

/// platform/examinations#Two instances delete one examination
#[tokio::test]
async fn two_instances_that_delete_one_examination_leave_what_one_does() {
    let published = Published::with_entries(2).await;
    admitted_and_closed(&published).await;
    let administrator = administrator(&published).await;
    retain(&published, &administrator, Some(90)).await;
    let proxy = RecordingProxy::start().await;
    let organization = published.organization().await;
    let delete_through = async |url: &str| {
        let tenant = published.instance.database.tenant(organization, url).await;
        deletion::delete_due(&tenant)
            .await
            .expect("the examination is deleted");
    };
    let held = proxy.hold(published.delivery.as_str());
    pass(&published, time::Duration::days(91)).await;

    tokio::join!(delete_through(proxy.url().as_str()), async {
        held.arrived().await;
        delete_through(provatia_kernel_testing::kernel_url().as_str()).await;
        held.release();
    });

    assert_eq!(examination(&published).await, StatusCode::NOT_FOUND);
    assert_eq!(recorded(&published).await, (1, 1));
    let erased = count(
        &published,
        "SELECT count(*) FROM audit_records WHERE action = 'candidate.expire'",
    )
    .await;
    let erasures = count(&published, "SELECT count(*) FROM erasures").await;
    assert_eq!((erased, erasures), (2, 2));
}
