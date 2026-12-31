//! Following the event log of a kernel that the test stands in for: a log
//! that holds an event twice, one of a resource that is gone, or one of a
//! change still under way, a log whose next events are deleted, and one that
//! the kernel refuses.

use std::collections::HashMap;
use std::iter;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use axum::extract::{Path, Query};
use axum::http::HeaderMap;
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get};
use axum::{Json, Router};
use provatia_kernel_testing::answer;
use provatia_platform::access::Role;
use provatia_platform::database::organization_transaction;
use provatia_platform::examinations::closing;
use provatia_platform::examinations::kernel_requests::{self, Asked};
use provatia_platform::id::{ExaminationId, OrganizationId, StaffMemberId};
use provatia_platform::organizations;
use provatia_platform::records::Actor;
use provatia_service_testing::LocalServer;
use reqwest::header::{AUTHORIZATION, CONTENT_TYPE};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use sqlx::AssertSqlSafe;
use time::OffsetDateTime;
use tokio::sync::watch;

use crate::instance::exports::{EXPORT_DEADLINE, collector, latest};
use crate::instance::results::{description, final_results};
use crate::instance::{Instance, PlatformDatabase, SendChecked, Served};
use crate::kernel::{ATTEMPT, DELIVERY, admit, enter, refusal};
use crate::outages::{HeldEnd, kernel_holding, state_ends};
use crate::support::published_entries;

/// When the outage began and ended that the stand-in's log tells of.
const OUTAGE: (&str, &str) = ("2027-01-11T08:10:00Z", "2027-01-11T08:30:00Z");

/// When an attempt completed that an event of the stand-in completes, 20
/// minutes before the event was recorded.
const COMPLETED_AT: &str = "2999-01-11T08:40:00Z";

/// An instance whose one entry is admitted to [`ATTEMPT`], and that follows
/// the event log of a stand-in kernel.
pub(crate) struct Followed {
    // Declared first, so that the instance stops before its kernel.
    pub(crate) instance: Instance,
    kernel: LocalServer,
    organization: OrganizationId,
    examination: ExaminationId,
    /// The candidate's entry token.
    pub(crate) token: String,
    /// How many of its events the log holds.
    happened: Arc<AtomicUsize>,
    /// Whether the rescoring that an event is the end of skipped [`ATTEMPT`].
    is_skipped: Arc<AtomicBool>,
}

impl Followed {
    /// Such an instance of `kernel`, which holds nothing that it does not
    /// answer for, and whose log is to hold `events`, each a type and the
    /// resource it concerns, and holds none yet.
    pub(crate) async fn new(kernel: Router, events: &'static [(&str, &str)]) -> Self {
        let happened = Arc::new(AtomicUsize::new(0));
        let recorded = Arc::clone(&happened);
        let is_skipped = Arc::new(AtomicBool::new(false));
        let skips = Arc::clone(&is_skipped);
        let log = async move |Query(query): Query<HashMap<String, String>>| {
            tokio::time::sleep(Duration::from_millis(20)).await;
            let read: usize = query
                .get("after")
                .map_or(0, |after| after.parse().expect("a position given out"));
            let recorded = recorded.load(Ordering::Relaxed);
            let skipped = [ATTEMPT].repeat(skips.load(Ordering::Relaxed).into());
            let data: Vec<Value> = (read..recorded)
                .map(|index| {
                    let (kind, resource) = events[index];
                    json!({
                        "position": (index + 1).to_string(),
                        "type": kind,
                        "occurred_at": "2999-01-11T09:00:00Z",
                        "actor": { "kind": "kernel" },
                        "resource": { "id": resource },
                        "state": {
                            "delivery": DELIVERY,
                            "completed_at": COMPLETED_AT,
                            "reason": "time_limit_elapsed",
                            "attempt": ATTEMPT,
                            "skipped": skipped,
                            "began_at": OUTAGE.0,
                            "ended_at": OUTAGE.1,
                        },
                    })
                })
                .collect();
            Json(json!({ "data": data, "position": recorded.to_string() }))
        };
        let app = kernel
            .route("/v1/events", get(log))
            .fallback(async || refusal(StatusCode::NOT_FOUND, "not_found"));
        let kernel = LocalServer::start(std::future::ready(app)).await;
        let (instance, organization, examination, entries) =
            published_entries(kernel.url().as_str(), 1).await;
        let (entry, access_code) = &entries[0];
        let token = enter(&instance, access_code).await;
        let started_at = Some(OffsetDateTime::now_utc());
        admit(&instance, organization, *entry, started_at).await;
        Self {
            instance,
            kernel,
            organization,
            examination,
            token,
            happened,
            is_skipped,
        }
    }

    /// Has the log hold its first `count` events, one of which completes the
    /// attempt, and returns once the candidate, who waits meanwhile, reads that
    /// their entry is completed.
    pub(crate) async fn complete(&self, count: usize) {
        let read = self
            .instance
            .request(Method::GET, "/v1/entry?seen=admitted&wait=55")
            .header(AUTHORIZATION, format!("Bearer {}", self.token))
            .send_checked();
        let happen = async { self.happened.store(count, Ordering::Relaxed) };
        // Sooner than the wait ends by itself.
        let read = tokio::time::timeout(Duration::from_secs(30), async {
            tokio::join!(biased; read, happen).0
        });
        let entry: Value = read.await.expect("the candidate is told").json();
        assert_eq!(entry["state"], "completed", "{entry}");
    }

    /// The types of the events recorded of what the kernel's log says, in
    /// order.
    async fn recorded(&self) -> Vec<String> {
        recorded(&self.instance).await
    }

    /// The state of the one row of `table`.
    async fn state_of(&self, table: &str) -> String {
        sqlx::query_scalar(AssertSqlSafe(format!("SELECT state FROM {table}")))
            .fetch_one(&self.instance.database.pool)
            .await
            .expect("the row")
    }
}

/// [`DELIVERY`] as the kernel holds it while no rescoring runs.
async fn delivery() -> Json<Value> {
    Json(answer("Delivery", json!({ "id": DELIVERY })))
}

/// The final result of `attempt`, of no item, as of its completion.
async fn result(Path(attempt): Path<String>) -> Json<Value> {
    Json(answer(
        "AttemptResult",
        json!({
            "attempt": attempt, "delivery": DELIVERY, "status": "final", "items": [],
            "revised_at": "2027-01-11T09:41:07Z", "completed_at": "2027-01-11T09:41:07Z",
        }),
    ))
}

/// The types of the events that `instance` recorded in its own name, in order.
async fn recorded(instance: &Instance) -> Vec<String> {
    sqlx::query_scalar(
        "SELECT type FROM events WHERE actor = 'assessment_platform' ORDER BY sequence",
    )
    .fetch_all(&instance.database.pool)
    .await
    .expect("the events")
}

/// Returns once `instance` has applied the kernel's events up to `position`.
pub(crate) async fn applied(instance: &Instance, position: &str) {
    let applied = async || -> Option<String> {
        sqlx::query_scalar("SELECT position FROM kernel_positions")
            .fetch_optional(&instance.database.pool)
            .await
            .expect("the position")
    };
    tokio::time::timeout(Duration::from_secs(30), async {
        while applied().await.as_deref() != Some(position) {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("the events up to {position} are applied"));
}

/// platform/operations#Event log unread since the start
#[tokio::test]
async fn a_log_that_the_kernel_refuses_from_the_start_on_lags_until_its_organisation_is_removed() {
    let revoked =
        Router::new().fallback(async || refusal(StatusCode::UNAUTHORIZED, "unauthenticated"));
    let kernel = LocalServer::start(std::future::ready(revoked)).await;
    let database = PlatformDatabase::create().await;
    let organization = database.store_organization("Northfield").await;
    let collector = collector().await;

    let _served = Served::exporting(
        &database,
        env!("CARGO_BIN_EXE_provatia-platform"),
        kernel.url().as_str(),
        &collector,
    )
    .await;

    let name = organization.to_string();
    let of_the_organization = Some(("organization", name.as_str()));
    let lag = || {
        latest(
            &collector,
            "provatia.platform.event_log.lag",
            of_the_organization,
        )
    };
    let mut first = None;
    tokio::time::timeout(EXPORT_DEADLINE, async {
        while first.is_none() || lag() <= first {
            first = first.or_else(lag);
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("the lag grows: {first:?}, and then {:?}", lag()));

    organizations::delete(&database.pool, organization, false)
        .await
        .expect("the organisation is removed");
    tokio::time::timeout(EXPORT_DEADLINE, async {
        let mut last = None;
        while last != lag() {
            last = lag();
            // Meanwhile each value exported is greater than the one before.
            tokio::time::sleep(Duration::from_secs(3)).await;
        }
    })
    .await
    .expect("the lag of a removed organisation is exported no longer");
}

/// One that released a result as it was completed shows solutions from its
/// close on, for which the kernel is asked.
///
/// platform/operations#Delivery deleted by another client
#[tokio::test]
async fn the_events_of_a_delivery_the_kernel_no_longer_holds_keep_no_later_one_back() {
    let events = &[
        ("delivery.rescored", DELIVERY),
        ("delivery.closed", DELIVERY),
        ("attempt.completed", ATTEMPT),
    ];
    let followed = Followed::new(Router::new(), events).await;
    for statement in [
        "UPDATE examinations
         SET results_released = 'at_completion', candidates_read = 'score_responses_and_solutions',
             solutions_shown = 'at_close'",
        "UPDATE entries SET released_at = now(), released_by = 'assessment_platform'",
    ] {
        sqlx::query(statement)
            .execute(&followed.instance.database.pool)
            .await
            .expect("a released result");
    }

    followed.complete(3).await;

    assert_eq!(followed.state_of("examinations").await, "closed");
}

/// Two attempts end one after the other, results being released as each does.
///
/// platform/results-release#Wrong key of a tryout that stays open
#[tokio::test]
async fn an_attempt_that_ends_has_the_answers_counted_a_day_later_unless_they_are_to_be() {
    let events = &[
        ("attempt.completed", ATTEMPT),
        ("attempt.completed", ATTEMPT),
    ];
    let followed = Followed::new(Router::new(), events).await;
    let pool = &followed.instance.database.pool;
    let due = async || -> Option<(OffsetDateTime, bool)> {
        sqlx::query_as(
            "SELECT due_at, due_at BETWEEN now() + interval '23 hours' AND now() + interval '1 day'
             FROM right_answers",
        )
        .fetch_optional(pool)
        .await
        .expect("the count")
    };
    sqlx::query("UPDATE examinations SET results_released = 'at_completion'")
        .execute(pool)
        .await
        .expect("its results are released at completion");

    followed.complete(1).await;
    let first = due().await.expect("a count is due");
    assert!(first.1, "{first:?}");

    sqlx::query(
        "UPDATE entry_attempts SET completed_at = NULL, attempt_end = NULL, finalized_at = NULL",
    )
    .execute(pool)
    .await
    .expect("another attempt is open");
    followed.happened.store(2, Ordering::Relaxed);
    applied(&followed.instance, "2").await;
    assert_eq!(due().await.expect("it is still due").0, first.0);
}

/// platform/examinations#Delivery deleted by another client
#[tokio::test]
async fn an_examination_whose_delivery_is_gone_is_closed_by_a_request_and_when_it_is_due() {
    for is_requested in [true, false] {
        let followed = Followed::new(Router::new(), &[("attempt.completed", ATTEMPT)]).await;
        followed.complete(1).await;
        let (instance, organization) = (&followed.instance, followed.organization);
        if is_requested {
            let session = instance
                .staff_session(organization, "rina@example.org", &[Role::Invigilator])
                .await;
            let close = format!("/v1/examinations/{}/close", followed.examination);
            let closed = instance.post(&close, &session, None).await;
            assert_eq!(closed.json_with(StatusCode::OK)["state"], "closed");
        } else {
            sqlx::query("UPDATE examinations SET closes_at = now() - interval '1 minute'")
                .execute(&instance.database.pool)
                .await
                .expect("its admission has ended");
            let kernel = followed.kernel.url();
            let tenant = instance.database.tenant(organization, kernel.as_str());
            closing::close_due(&tenant.await)
                .await
                .expect("it is closed");
        }
        assert_eq!(followed.state_of("examinations").await, "closed");
    }
}

/// The workers of two instances find one close due at once, and the event of
/// it is read once it is recorded, as by an instance that is behind.
///
/// platform/operations#Close with two instances
#[tokio::test]
async fn a_close_that_two_instances_find_due_and_the_log_tells_of_is_recorded_once() {
    let events = &[
        ("attempt.completed", ATTEMPT),
        ("delivery.closed", DELIVERY),
    ];
    let followed = Followed::new(Router::new(), events).await;
    followed.complete(1).await;
    let database = &followed.instance.database;
    sqlx::query("UPDATE examinations SET closes_at = now() - interval '1 minute'")
        .execute(&database.pool)
        .await
        .expect("its admission has ended");
    let kernel = followed.kernel.url();
    let tenant = database
        .tenant(followed.organization, kernel.as_str())
        .await;

    let (first, second) = tokio::join!(closing::close_due(&tenant), closing::close_due(&tenant));
    followed.happened.store(2, Ordering::Relaxed);
    applied(&followed.instance, "2").await;

    first.and(second).expect("it is closed");
    let recorded = followed.recorded().await;
    assert_eq!(recorded, ["entry.completed", "examination.closed"]);
}

/// platform/outages#Outage of the kernel alone
#[tokio::test]
async fn an_end_that_the_kernel_moved_is_the_examinations_and_its_outage_is_told_with_it() {
    let end = HeldEnd::default();
    let followed = Followed::new(
        kernel_holding(&end, "open"),
        &[("delivery.updated", DELIVERY), ("outage.ended", DELIVERY)],
    )
    .await;
    state_ends(&followed.instance.database.pool).await;
    let session = followed
        .instance
        .staff_session(
            followed.organization,
            "sari@example.org",
            &[Role::Invigilator],
        )
        .await;
    let path = format!("/v1/examinations/{}", followed.examination);
    let first = followed.instance.read(&path, &session).await;
    let moved = "2999-01-11T10:00:00Z";
    *end.lock().expect("the delivery") = json!(moved);

    followed.happened.store(2, Ordering::Relaxed);
    let after = tokio::time::timeout(Duration::from_secs(30), async {
        loop {
            let read = followed.instance.read(&path, &session).await;
            if read["ends_at"] == moved && read["outages"].is_array() {
                break read;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("the examination ends when its delivery does");

    let (began_at, ended_at) = OUTAGE;
    assert_eq!(first.get("outages"), None);
    assert_eq!(
        after["outages"],
        json!([{ "began_at": began_at, "ended_at": ended_at }])
    );
    assert_eq!(after["closes_at"], first["closes_at"]);
    assert_eq!(followed.recorded().await, ["examination.changed"]);
}

/// The log of a tenant tells of its other clients' deliveries too. The kernel
/// fails for this one, which would hold every later event back if the platform
/// asked about it.
#[tokio::test]
async fn nothing_is_asked_about_the_rescoring_of_another_client_s_delivery() {
    const OTHER: &str = "dlv_01m92pkxq2ebc9va3d6mefk9v5";
    let fails = async || refusal(StatusCode::SERVICE_UNAVAILABLE, "temporarily_unavailable");
    let kernel = Router::new().route("/v1/deliveries/{delivery}", get(fails));
    let events = &[("delivery.rescored", OTHER), ("attempt.completed", ATTEMPT)];
    let followed = Followed::new(kernel, events).await;

    followed.complete(2).await;
}

/// platform/rescoring#Attempt that a rescoring skipped
#[tokio::test]
async fn a_result_that_a_rescoring_skipped_is_counted_and_found_until_a_later_one_skips_none() {
    let kernel = Router::new()
        .route("/v1/deliveries/{delivery}", get(delivery))
        .route(
            "/v1/deliveries/{delivery}/results",
            get(async |query| final_results(query, |_| 1.0)),
        )
        .route(
            "/v1/content/{content}/versions/{version}/description",
            get(async || Json(description())),
        );
    let events = &[
        ("attempt.completed", ATTEMPT),
        ("delivery.rescored", DELIVERY),
        ("delivery.rescored", DELIVERY),
    ];
    let followed = Followed::new(kernel, events).await;
    followed.complete(1).await;
    let session = followed
        .instance
        .staff_session(
            followed.organization,
            "rina@example.org",
            &[Role::Administrator],
        )
        .await;
    let read = async |path: &str| {
        let path = format!("/v1/examinations/{}/{path}", followed.examination);
        followed.instance.read(&path, &session).await
    };
    // Once the log holds `events`, the last the end of a rescoring that
    // skipped the attempt if it `is_skipped`: how many results were not
    // rescored, and what each listed as such says.
    let left = async |events: usize, is_skipped: bool| {
        followed.is_skipped.store(is_skipped, Ordering::Relaxed);
        followed.happened.store(events, Ordering::Relaxed);
        applied(&followed.instance, &events.to_string()).await;
        let counted = read("release").await["not_rescored"].clone();
        let listed = read("results?not_rescored=true").await;
        let listed: Vec<Value> = listed["data"]
            .as_array()
            .expect("the results")
            .iter()
            .map(|entry| entry["attempts"][0]["not_rescored"].clone())
            .collect();
        (counted, listed)
    };

    assert_eq!(left(2, true).await, (json!(1), vec![json!(true)]));
    assert_eq!(left(3, false).await, (json!(0), vec![]));
}

/// The result awaits no score of anybody.
///
/// platform/results-release#Result that rests on an unread answer
#[tokio::test]
async fn a_result_that_rests_on_an_answer_the_kernel_could_not_read_is_not_released() {
    let unread = async |attempt| {
        let Json(mut result) = result(attempt).await;
        result["status"] = json!("pending_external_scoring");
        result["unsettled_outcomes"] = json!(["SCORE"]);
        Json(result)
    };
    let kernel = Router::new()
        .route(
            "/v1/attempts/{attempt}/candidate-session-tokens",
            delete(async || StatusCode::NO_CONTENT),
        )
        .route("/v1/attempts/{attempt}/result", get(unread));
    let events = &[
        ("attempt.completed", ATTEMPT),
        ("delivery.closed", DELIVERY),
    ];
    let followed = Followed::new(kernel, events).await;
    followed.complete(2).await;
    applied(&followed.instance, "2").await;
    let session = followed
        .instance
        .staff_session(
            followed.organization,
            "rina@example.org",
            &[Role::Administrator],
        )
        .await;

    let release = format!("/v1/examinations/{}/release", followed.examination);
    let released = followed.instance.post(&release, &session, None).await;

    let released: Value = released.json_with(StatusCode::OK);
    assert_eq!(released["released"], json!([]), "{released}");
    let reason = &released["not_released"][0]["reason"];
    assert_eq!(reason, "result_not_final", "{released}");
}

/// The event of an attempt that another client of the kernel erased names
/// nothing the kernel can be asked about any more.
#[tokio::test]
async fn the_completion_of_an_attempt_the_kernel_no_longer_holds_completes_its_entry() {
    let followed = Followed::new(Router::new(), &[("attempt.completed", ATTEMPT)]).await;
    followed.complete(1).await;
}

/// platform/results#Time that ran out before an end the kernel missed
#[tokio::test]
async fn an_attempt_whose_time_ran_out_before_an_end_that_the_kernel_missed_is_dated_and_told_so() {
    let results = async |query| {
        let Json(mut page) = final_results(query, |_| 1.0);
        page["data"][0]["completed_at"] = json!(COMPLETED_AT);
        Json(page)
    };
    let kernel = Router::new()
        .route("/v1/deliveries/{delivery}/results", get(results))
        .route(
            "/v1/content/{content}/versions/{version}/description",
            get(async || Json(description())),
        );
    let events = &[
        ("attempt.completed", ATTEMPT),
        ("delivery.closed", DELIVERY),
    ];
    let followed = Followed::new(kernel, events).await;
    // An end that passes takes longer than a test may.
    sqlx::query("UPDATE examinations SET ends_at = '2999-01-11T08:50:00Z'")
        .execute(&followed.instance.database.pool)
        .await
        .expect("the examination has an end");

    followed.complete(2).await;
    // A report is of a closed examination.
    applied(&followed.instance, "2").await;

    let told = followed
        .instance
        .request(Method::GET, "/v1/entry")
        .header(AUTHORIZATION, format!("Bearer {}", followed.token))
        .send_checked()
        .await;
    let told: Value = told.json();
    assert_eq!(told["attempt_end"], "time_limit_elapsed", "{told}");
    let session = followed
        .instance
        .staff_session(
            followed.organization,
            "rina@example.org",
            &[Role::Administrator],
        )
        .await;
    let read = async |path: &str| {
        let path = format!("/v1/examinations/{}/{path}", followed.examination);
        followed.instance.read(&path, &session).await
    };
    let report = read("report").await;
    assert_eq!(
        report["attendance"][0]["attempts"][0]["completed_at"],
        COMPLETED_AT
    );
    let results = read("results").await;
    assert_eq!(
        results["data"][0]["attempts"][0]["completed_at"],
        COMPLETED_AT
    );
}

/// What is read from the kernel's resources, once its events are deleted, may
/// stand in its log too, after the position it goes on from.
#[tokio::test]
async fn the_end_of_an_attempt_read_twice_leaves_the_entry_admitted_since() {
    let events = &[
        ("attempt.completed", ATTEMPT),
        ("result.finalized", ATTEMPT),
        ("attempt.completed", ATTEMPT),
        ("result.finalized", ATTEMPT),
    ];
    let kernel = Router::new()
        .route(
            "/v1/attempts/{attempt}/candidate-session-tokens",
            delete(async || StatusCode::NO_CONTENT),
        )
        .route("/v1/attempts/{attempt}/result", get(result));
    let followed = Followed::new(kernel, events).await;
    followed.complete(2).await;
    let ended = ["entry.completed", "result.finalized"];
    assert_eq!(followed.recorded().await, ended);
    sqlx::query("UPDATE entries SET state = 'admitted'")
        .execute(&followed.instance.database.pool)
        .await
        .expect("the entry admitted to another attempt");

    followed.happened.store(4, Ordering::Relaxed);
    applied(&followed.instance, "4").await;

    assert_eq!(followed.state_of("entries").await, "admitted");
    assert_eq!(followed.recorded().await, ended);
}

/// The kernel has closed the delivery at a staff member's request, whose
/// answer the platform has not recorded: that request closes the examination,
/// in their name.
#[tokio::test]
async fn a_close_under_way_is_left_to_the_request_that_asked_for_it() {
    let events = &[
        ("delivery.closed", DELIVERY),
        ("attempt.completed", ATTEMPT),
    ];
    let followed = Followed::new(Router::new(), events).await;
    let organization = followed.organization;
    let mut transaction = organization_transaction(&followed.instance.database.pool, organization)
        .await
        .expect("a transaction of the organisation");
    kernel_requests::insert(
        &mut transaction,
        organization,
        followed.examination,
        Asked::Close,
        Actor::StaffMember(StaffMemberId::generate()),
    )
    .await
    .expect("the request of a close");
    transaction.commit().await.expect("the close is asked for");

    followed.complete(2).await;

    assert_eq!(followed.state_of("examinations").await, "published");
    assert_eq!(followed.recorded().await, ["entry.completed"]);
}

/// A read that carries an API credential replaced since is refused, and the
/// next carries the one stored, before any time has passed: the clock of the
/// instance stands still.
#[tokio::test]
async fn a_read_that_fails_after_others_is_repeated_at_once() {
    let reads = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&reads);
    let log = async move || match count.fetch_add(1, Ordering::Relaxed) {
        1 => refusal(StatusCode::UNAUTHORIZED, "unauthorized"),
        _ => Json(json!({ "data": [], "position": "1" })).into_response(),
    };
    let app = Router::new().route("/v1/events", get(log));
    let kernel = LocalServer::start(std::future::ready(app)).await;
    let database = PlatformDatabase::create().await;
    database.store_organization("Northfield").await;
    let _instance = Instance::on_with_test_clock(database, kernel.url().as_str()).await;

    tokio::time::timeout(Duration::from_secs(30), async {
        while reads.load(Ordering::Relaxed) < 3 {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("the log is read again");
}

/// The organisation whose log is read first gets half a page each time, and
/// the other its page once that read has failed.
///
/// platform/operations#Page of events that cannot be read
#[tokio::test]
async fn a_page_that_cannot_be_read_is_asked_for_again_and_holds_back_no_other_organisation() {
    let first = Arc::new(OnceLock::new());
    let (failures, mut failed) = watch::channel(0);
    let log = {
        let failed = failed.clone();
        async move |headers: HeaderMap, Query(query): Query<HashMap<String, String>>| {
            let credential = headers[AUTHORIZATION].clone();
            if *first.get_or_init(|| credential.clone()) == credential {
                failures.send_modify(|count| *count += 1);
                return ([(CONTENT_TYPE, "application/json")], r#"{ "data": ["#).into_response();
            }
            if query.contains_key("after") {
                // No event follows, and the read waits for one.
                std::future::pending::<()>().await;
            }
            let once = failed.clone().wait_for(|count| *count > 0).await.is_ok();
            assert!(once, "the stand-in counts the failures");
            Json(json!({ "data": [], "position": "1" })).into_response()
        }
    };
    let app = Router::new().route("/v1/events", get(log));
    let kernel = LocalServer::start(std::future::ready(app)).await;
    let database = PlatformDatabase::create().await;
    for name in ["Northfield", "Southfield"] {
        database.store_organization(name).await;
    }
    let instance = Instance::on(database, kernel.url().as_str()).await;

    applied(&instance, "1").await;
    tokio::time::timeout(Duration::from_secs(30), failed.wait_for(|count| *count > 1))
        .await
        .expect("the page is asked for again")
        .expect("the stand-in serves");
}

/// The trail of an attempt in which nothing was heard of the candidate for 2
/// minutes, and then 100 times for 9, and those as the platform keeps them.
fn silences() -> (Vec<Value>, Vec<Value>) {
    let silence = |day: &str, from: String, to: String| {
        [from, to].map(|time| format!("2026-07-{day}T{time}:00Z"))
    };
    let long = (0..100).map(|place| {
        let at = |minute| format!("{:02}:{}{minute}", place / 6, place % 6);
        silence("18", at(0), at(9))
    });
    let short = silence("17", "09:12".to_owned(), "09:14".to_owned());
    let told = long.clone().map(|[last_heard_at, ended_at]| {
        json!({ "last_heard_at": last_heard_at, "ended_at": ended_at, "heard_again": true })
    });
    let held = iter::once(short)
        .chain(long)
        .map(|[last_heard_at, occurred_at]| {
            json!({ "sequence": 2, "kind": "reconnected", "actor": { "kind": "candidate" },
                "occurred_at": occurred_at, "last_heard_at": last_heard_at })
        });
    (held.collect(), told.collect())
}

/// The events of 51 attempts are deleted, two of each, of which a transaction
/// applies 100, and the kernel fails for the last attempt until the others are
/// completed. Nothing was heard of each candidate for 9 minutes 100 times, and
/// for 2 minutes before, which its trail tells.
///
/// platform/operations#Kernel events deleted before they are read
/// platform/invigilation#Silences beyond the longest
#[tokio::test]
async fn what_is_read_again_and_fails_half_way_is_read_to_its_end() {
    const LAST: &str = "att_01m92pkxv0e2gsdxbq5m1vj051";
    let are_deleted = Arc::new(AtomicBool::new(false));
    let serves_last = Arc::new(AtomicBool::new(false));
    let (deleted, served) = (Arc::clone(&are_deleted), Arc::clone(&serves_last));
    let log = async move |Query(query): Query<HashMap<String, String>>| -> Response {
        let after = query.get("after").map_or("1", String::as_str);
        if after == "1" && deleted.load(Ordering::Relaxed) {
            let expired = json!({ "status": 410, "code": "position_expired", "position": "2",
                                  "detail": "events after the position are deleted" });
            let headers = [(CONTENT_TYPE, "application/problem+json")];
            return (StatusCode::GONE, headers, expired.to_string()).into_response();
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
        Json(json!({ "data": [], "position": after })).into_response()
    };
    let revoked = async move |Path(attempt): Path<String>| {
        if attempt == LAST && !served.load(Ordering::Relaxed) {
            return refusal(StatusCode::SERVICE_UNAVAILABLE, "unavailable");
        }
        StatusCode::NO_CONTENT.into_response()
    };
    let none = async || Json(json!({ "data": [], "next_cursor": null }));
    let (held, longest) = silences();
    let trail = async move || Json(json!({ "data": held, "next_cursor": null }));
    let app = Router::new()
        .route("/v1/events", get(log))
        .route("/v1/attempts/{attempt}/trail", get(trail))
        .route("/v1/deliveries/{delivery}", get(delivery))
        .route("/v1/deliveries/{delivery}/attempts", get(none))
        .route(
            "/v1/deliveries/{delivery}/results",
            get(async |query| final_results(query, |_| 4.0)),
        )
        .route(
            "/v1/attempts/{attempt}/candidate-session-tokens",
            delete(revoked),
        )
        .route("/v1/attempts/{attempt}/result", get(result));
    let kernel = LocalServer::start(std::future::ready(app)).await;
    let (instance, ..) = published_entries(kernel.url().as_str(), 51).await;
    let pool = &instance.database.pool;
    sqlx::query(
        "WITH admitted AS (
             UPDATE entries SET state = 'admitted',
                    attempt_id = 'att_01m92pkxv0e2gsdxbq5m1vj' || lpad(number::text, 3, '0')
             RETURNING organization_id, attempt_id, entry_id)
         INSERT INTO entry_attempts (organization_id, attempt_id, entry_id, started_at)
         SELECT organization_id, attempt_id, entry_id, now() FROM admitted",
    )
    .execute(pool)
    .await
    .expect("the entries admitted");
    sqlx::query(
        "INSERT INTO erasures (organization_id, erasure_id, candidate_record_id, candidate,
                               accepted_at, asked_at, kernel_erasure_id, settled)
         SELECT organization_id, organization_id, organization_id, 'candidate-7f3a',
                now(), now(), 'ers_1', true
         FROM organizations",
    )
    .execute(pool)
    .await
    .expect("an erasure that the kernel was asked for");
    applied(&instance, "1").await;

    are_deleted.store(true, Ordering::Relaxed);
    let ended = async || recorded(&instance).await.len();
    tokio::time::timeout(Duration::from_secs(30), async {
        while ended().await < 100 {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("the attempts before the last are completed");
    applied(&instance, "1").await;
    serves_last.store(true, Ordering::Relaxed);
    applied(&instance, "2").await;

    let open: i64 = sqlx::query_scalar("SELECT count(*) FROM entries WHERE state <> 'completed'")
        .fetch_one(pool)
        .await
        .expect("the entries");
    assert_eq!((open, ended().await), (0, 102));
    let told: Vec<Value> = sqlx::query_scalar("SELECT DISTINCT silences FROM entry_attempts")
        .fetch_all(pool)
        .await
        .expect("the silences");
    assert_eq!(told, [json!(longest)]);
    // The event that it is complete may be among those deleted.
    let to_ask_again: i64 =
        sqlx::query_scalar("SELECT count(*) FROM erasures WHERE asked_at IS NULL")
            .fetch_one(pool)
            .await
            .expect("the erasures");
    assert_eq!(to_ask_again, 1);
}
