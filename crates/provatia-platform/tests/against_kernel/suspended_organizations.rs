//! An organisation whose tenant the operator has suspended in the kernel:
//! what its staff and its candidates are answered, how its attempts go on
//! once the tenant is reinstated, and the work that waits for that.

use std::time::Duration;

use provatia_kernel_client::DeliveryState;
use provatia_kernel_testing::recording::RecordingProxy;
use provatia_kernel_testing::{reinstate, send_as_candidate, suspend};
use reqwest::{Method, StatusCode};
use serde_json::Value;
use sqlx::PgPool;

use crate::instance::exports::{EXPORT_DEADLINE, collector, latest};
use crate::instance::{Answer, Served};
use crate::support::{
    EXECUTABLE, Published, end, hold_next_page, left, pass, taken_attempt, timed_package, within,
};

/// How long after the reinstatement of its tenant the work of an
/// organisation is done (`specs/platform/organisations` "Work of a suspended
/// organisation").
const WORK_DEADLINE: Duration = Duration::from_secs(300);

/// The tenant of the organisation of `published`.
pub(crate) async fn the_tenant(published: &Published) -> String {
    sqlx::query_scalar("SELECT tenant_id FROM organization_directory")
        .fetch_one(&published.instance.database.pool)
        .await
        .expect("the tenant")
}

/// The answer to a staff member's `GET` of `path`.
async fn read_by_staff(published: &Published, path: &str) -> Answer {
    published.instance.get(path, &published.session).await
}

/// Fails unless `answer` says that the organisation is suspended.
fn assert_suspended(answer: &Answer) {
    assert_eq!(answer.status(), StatusCode::FORBIDDEN, "{}", answer.text());
    assert_eq!(answer.json::<Value>()["code"], "organization_suspended");
}

/// platform/organisations#Staff of a suspended organisation
/// platform/organisations#Candidate of a suspended organisation
/// platform/organisations#Attempt that goes on after a suspension
#[tokio::test]
async fn a_suspended_organization_is_refused_as_such_and_its_attempts_go_on_once_reinstated() {
    let published = Published::of_package(&timed_package(1..=1, 1200), 2).await;
    let (started, admitted) = (published.codes[0].0, published.codes[1].0);
    let entry_token = published.started(started).await;
    let (token, attempt) = taken_attempt(&published, &entry_token).await;
    let session = ["v1", "attempts", attempt.as_str(), "item"];
    let before = send_as_candidate(&token, Method::GET, &session, None).await;
    let unstarted = published.enter(admitted).await;
    assert_eq!(published.admit(admitted).await.status(), StatusCode::OK);
    let tenant = the_tenant(&published).await;

    suspend(&tenant).await;

    let observation = format!("/v1/examinations/{}/observation", published.examination);
    assert_suspended(&read_by_staff(&published, "/v1/content").await);
    assert_suspended(&read_by_staff(&published, &observation).await);
    assert_suspended(&published.start(&unstarted).await);
    // What needs no kernel is served.
    let entries = format!("/v1/examinations/{}/entries", published.examination);
    let listed = read_by_staff(&published, &entries).await;
    assert_eq!(listed.status(), StatusCode::OK, "{}", listed.text());
    // Time that the kernel counts, whose clock the suite cannot move.
    tokio::time::sleep(Duration::from_secs(2)).await;

    reinstate(&tenant).await;

    let after = send_as_candidate(&token, Method::GET, &session, None).await;
    let (before, after) = (left(&before, "timed"), left(&after, "timed"));
    assert!(
        after <= before - 2.0,
        "the time went on: {before} s were left, and then {after} s"
    );
    let late = published.start(&unstarted).await;
    assert_eq!(late.status(), StatusCode::OK, "{}", late.text());
}

/// The records of `served` at the level of a warning or above.
fn warnings(served: &Served) -> Vec<String> {
    let level = |record: &str| {
        serde_json::from_str::<Value>(record)
            .ok()
            .and_then(|record| Some(record["level"].as_str()?.to_lowercase()))
    };
    let mut records = served.log();
    records.retain(|record| level(record).is_none_or(|level| level != "info"));
    records
}

/// The state of the one examination of `pool`.
async fn examination_state(pool: &PgPool) -> String {
    sqlx::query_scalar("SELECT state FROM examinations")
        .fetch_one(pool)
        .await
        .expect("the examination")
}

/// platform/organisations#Close due while the organisation is suspended
/// platform/organisations#No alarm for a suspended organisation
#[tokio::test]
async fn a_close_due_in_a_suspension_waits_without_an_alarm_and_is_carried_out_after_it() {
    let published = Published::with_entries(1).await;
    let entry_token = published.started(published.entry()).await;
    let (token, attempt) = taken_attempt(&published, &entry_token).await;
    let tenant = the_tenant(&published).await;
    pass(&published.instance, time::Duration::hours(4)).await;
    let Published {
        instance,
        kernel,
        delivery,
        ..
    } = published;
    // The one instance is served through the proxy, so that the test knows
    // when it reads the event log.
    let database = instance.into_database();
    let proxy = RecordingProxy::start().await;
    let collector = collector().await;
    let served = Served::exporting(&database, EXECUTABLE, proxy.url().as_str(), &collector).await;
    let next = hold_next_page(&proxy).await;
    let lag = || latest(&collector, "provatia.platform.event_log.lag", None);

    // The attempt was the last the close waited for.
    end(&token, &attempt).await;
    next.arrived().await;
    within(EXPORT_DEADLINE, async || lag().is_some()).await;
    suspend(&tenant).await;
    let asked = |path: &str| {
        let recorded = proxy.recorded();
        recorded
            .iter()
            .filter(|one| one.path.ends_with(path))
            .count()
    };
    let read_before = asked("/v1/events");
    next.release();

    // The kernel has refused the close twice, and the log twice.
    within(Duration::from_secs(90), async || {
        asked("/close") > 1 && asked("/v1/events") > read_before + 1
    })
    .await;
    assert_eq!(warnings(&served), [] as [String; 0]);
    assert_eq!(latest(&collector, "provatia.queue.failures", None), None);
    // Two more exports, since the first may have begun before this.
    let exports = || collector.bodies("/v1/metrics").len();
    let (last, received) = (lag(), exports());
    within(EXPORT_DEADLINE, async || exports() > received + 1).await;
    assert_eq!(lag(), last, "the lag of the organisation is still exported");
    let mut told = served.log();
    told.retain(|record| record.contains("the organisation is suspended in the kernel"));
    assert_eq!(told.len(), 1, "{told:?}");
    assert_eq!(examination_state(&database.pool).await, "published");

    reinstate(&tenant).await;

    within(WORK_DEADLINE, async || {
        examination_state(&database.pool).await == "closed"
    })
    .await;
    let closed = kernel.get_delivery(&delivery).await.expect("the delivery");
    assert_eq!(closed.state, DeliveryState::Closed);
    assert_eq!(warnings(&served), [] as [String; 0]);
}
