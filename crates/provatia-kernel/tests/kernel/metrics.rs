//! The operational metrics: request rate, errors, and latency per
//! operation, and the gauges, whose counts one instance of an installation
//! reads.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use opentelemetry_proto::tonic::collector::metrics::v1::ExportMetricsServiceRequest;
use opentelemetry_proto::tonic::common::v1::KeyValue;
use opentelemetry_proto::tonic::common::v1::any_value::Value as Attribute;
use opentelemetry_proto::tonic::metrics::v1::metric::Data;
use opentelemetry_proto::tonic::metrics::v1::number_data_point::Value as Number;
use prost::Message;
use provatia_test_cat_engine::{Injection, Operation, TestCatEngine};
use reqwest::StatusCode;
use serde_json::{Value, json};
use time::OffsetDateTime;
use tokio::io::AsyncWriteExt;
use tokio::net::TcpStream;
use tokio::task::JoinSet;
use uuid::Uuid;

use crate::support::adaptive::{
    CAT_ENGINE_VARIABLES, adaptive_package, adaptive_section, engine_credentials,
};
use crate::support::documents::timed_planets;
use crate::support::{
    CandidateAttempt, Installation, ORIGIN, ObservedKernel, POLL_DEADLINE, SCOPES, TenantClient,
    attempt_uuid, choice, lock_table, poll, poll_within, server_process, waiting_for,
};

/// The scopes with which a tenant runs attempts and follows the event log.
const FOLLOWING: [&str; 4] = [
    "content:write",
    "deliveries:write",
    "attempts:write",
    "events:read",
];

/// The term of the lease on the gauges, which each read of them extends.
const LEASE: Duration = Duration::from_secs(15);

/// The longest the lease on the gauges takes to be extended past the end of
/// a term: the term, one read of the gauges every 5 s, and a margin.
const LEASE_EXTENDED_DEADLINE: Duration = Duration::from_secs(30);

/// The longest the third failure of a call to a CAT engine takes to be
/// exported: the tries 1 and 2 s apart after the first failure, a read of
/// the gauges every 5 s, an export every second, and a margin.
const CAT_FAILURES_DEADLINE: Duration = Duration::from_secs(20);

/// The attempts in progress of the scenario of that name.
const IN_PROGRESS: u16 = 1000;

/// The requests that start them at once.
const STARTS_AT_ONCE: u16 = 8;

/// The value of the attribute `key` of `attributes`, if it has one.
fn attribute<'a>(attributes: &'a [KeyValue], key: &str) -> Option<&'a Attribute> {
    attributes
        .iter()
        .find(|attribute| attribute.key == key)
        .and_then(|attribute| attribute.value.as_ref()?.value.as_ref())
}

/// Whether the attribute `key` of `attributes` is the text `value`.
fn has_text(attributes: &[KeyValue], key: &str, value: &str) -> bool {
    matches!(attribute(attributes, key), Some(Attribute::StringValue(text)) if text == value)
}

/// The values `kernel` exported of the gauge or the counter `name`, in the
/// order exported, each with the attributes of its data point.
fn exported_values(kernel: &ObservedKernel, name: &str) -> Vec<(f64, Vec<KeyValue>)> {
    kernel
        .metric_data(name)
        .into_iter()
        .filter_map(|data| match data {
            Data::Gauge(gauge) => Some(gauge.data_points),
            Data::Sum(sum) => Some(sum.data_points),
            _ => None,
        })
        .flatten()
        .filter_map(|point| {
            let value = match point.value? {
                #[expect(clippy::cast_precision_loss, reason = "the counts are far below 2^53")]
                Number::AsInt(value) => value as f64,
                Number::AsDouble(value) => value,
            };
            Some((value, point.attributes))
        })
        .collect()
}

/// Waits until `kernel` exports the gauge `name` as `expected` for a data
/// point whose attributes `selected` accepts, returning the value it last
/// exported for such a point.
async fn gauge_once(
    kernel: &ObservedKernel,
    name: &str,
    selected: impl Fn(&[KeyValue]) -> bool,
    expected: f64,
) -> Option<f64> {
    gauge_within(POLL_DEADLINE, kernel, name, selected, expected).await
}

/// [`gauge_once`], waiting at most `limit`.
async fn gauge_within(
    limit: Duration,
    kernel: &ObservedKernel,
    name: &str,
    selected: impl Fn(&[KeyValue]) -> bool,
    expected: f64,
) -> Option<f64> {
    poll_within(
        limit,
        async || {
            exported_values(kernel, name)
                .into_iter()
                .filter(|(_, attributes)| selected(attributes))
                .map(|(value, _)| value)
                .next_back()
        },
        |value| *value == Some(expected),
    )
    .await
}

/// The instances, by `service.instance.id`, that have exported the metric
/// `name` to the collector of `kernel`.
fn exporting_instances(kernel: &ObservedKernel, name: &str) -> BTreeSet<String> {
    let mut instances = BTreeSet::new();
    for body in kernel.collector.bodies("/v1/metrics") {
        let request =
            ExportMetricsServiceRequest::decode(body.as_ref()).expect("an export is protobuf");
        for resource in request.resource_metrics {
            let exported = resource
                .scope_metrics
                .iter()
                .flat_map(|scope| &scope.metrics)
                .any(|metric| metric.name == name);
            let instance = resource.resource.and_then(|resource| {
                match attribute(&resource.attributes, "service.instance.id") {
                    Some(Attribute::StringValue(instance)) => Some(instance.clone()),
                    _ => None,
                }
            });
            if let (true, Some(instance)) = (exported, instance) {
                instances.insert(instance);
            }
        }
    }
    instances
}

/// The data points of the gauge `name` in the last metric export that the
/// collector of `kernel` received holding the gauge `present`, which is
/// reported whenever the counts are read.
fn last_points(kernel: &ObservedKernel, name: &str, present: &str) -> Option<Vec<Vec<KeyValue>>> {
    kernel
        .collector
        .bodies("/v1/metrics")
        .iter()
        .rev()
        .map(|body| {
            ExportMetricsServiceRequest::decode(body.as_ref()).expect("an export is protobuf")
        })
        .map(|request| {
            request
                .resource_metrics
                .into_iter()
                .flat_map(|resource| resource.scope_metrics)
                .flat_map(|scope| scope.metrics)
                .collect::<Vec<_>>()
        })
        .find(|metrics| metrics.iter().any(|metric| metric.name == present))
        .map(|metrics| {
            metrics
                .into_iter()
                .filter(|metric| metric.name == name)
                .filter_map(|metric| match metric.data {
                    Some(Data::Gauge(gauge)) => Some(gauge.data_points),
                    _ => None,
                })
                .flatten()
                .map(|point| point.attributes)
                .collect()
        })
}

/// An attempt of `delivery` that `kernel`'s client starts for `candidate`,
/// whose first item is then retrieved, which presents it.
async fn presented(
    kernel: &ObservedKernel,
    delivery: &str,
    candidate: &str,
) -> CandidateAttempt<Arc<TenantClient>> {
    let attempt =
        CandidateAttempt::start_through(Arc::clone(&kernel.client), delivery, candidate).await;
    attempt.view().await;
    attempt
}

/// kernel/operations#Request metrics
#[tokio::test(flavor = "multi_thread")]
async fn the_save_operation_counts_its_requests_and_errors_with_a_latency_for_each() {
    let mut kernel = ObservedKernel::exporting_every_second(&SCOPES, &[]).await;
    let client = &kernel.client;
    let (_, delivery) = client.deliver_planets().await;
    let attempt = presented(&kernel, &delivery, "candidate-7f3a").await;
    let mut refused = 0;
    for number in 0..10 {
        // The last two are based on the first revision, no longer current.
        let revision = if number < 8 { number } else { 0 };
        let status = attempt
            .save("I1", &format!("save-{number}"), revision, "ChoiceB")
            .await
            .status;
        if status != StatusCode::OK {
            refused += 1;
        }
    }
    assert_eq!(refused, 2);
    kernel.stop().await;

    // Each export holds the counts since the start, by status.
    let mut counts = BTreeMap::new();
    let mut bounds = Vec::new();
    for data in kernel.metric_data("http.server.request.duration") {
        let Data::Histogram(histogram) = data else {
            continue;
        };
        for point in histogram.data_points {
            if has_text(
                &point.attributes,
                "http.route",
                "/v1/attempts/{attempt}/items/{item_key}/responses",
            ) && let Some(Attribute::IntValue(status)) =
                attribute(&point.attributes, "http.response.status_code")
            {
                let count = counts.entry(*status).or_insert(0);
                *count = point.count.max(*count);
                bounds = point.explicit_bounds;
            }
        }
    }
    let requests: u64 = counts.values().sum();
    let errors: u64 = counts
        .iter()
        .filter(|(status, _)| **status >= 400)
        .map(|(_, count)| count)
        .sum();
    assert_eq!((requests, errors), (10, 2), "{counts:?}");
    assert_eq!(
        (bounds.first(), bounds.last()),
        (Some(&0.005), Some(&10.0)),
        "{bounds:?}"
    );
}

/// services/operations#Request whose client disconnects
///
/// The save waits to lock its attempt's record, which the test holds, so
/// that its client closes the connection while the kernel handles it.
#[tokio::test(flavor = "multi_thread")]
async fn a_request_whose_client_disconnects_is_logged_and_counted_as_aborted() {
    const ROUTE: &str = "/v1/attempts/{attempt}/items/{item_key}/responses";
    let mut kernel = ObservedKernel::exporting_every_second(&SCOPES, &[]).await;
    let (_, delivery) = kernel.client.deliver_planets().await;
    let attempt = presented(&kernel, &delivery, "candidate-5c1e").await;
    let mut held = lock_table(&kernel.database(), "attempts").await;
    let holder = server_process(&mut held).await;
    let url = kernel.url().clone();
    let mut connection = TcpStream::connect((
        url.host_str().expect("the kernel's URL has a host"),
        url.port().expect("the kernel's URL has a port"),
    ))
    .await
    .expect("the kernel accepts");
    let body =
        json!({ "save": "save-1", "revision": 0, "responses": choice("ChoiceB") }).to_string();
    let request = format!(
        "POST /v1/attempts/{}/items/I1/responses HTTP/1.1\r\nHost: {}\r\n\
         Authorization: Bearer {}\r\nOrigin: {ORIGIN}\r\n\
         Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        attempt.id,
        url.authority(),
        attempt.token,
        body.len()
    );
    connection
        .write_all(request.as_bytes())
        .await
        .expect("the request is sent");
    let waiting = waiting_for(&kernel.database(), holder, &AtomicBool::new(false)).await;
    assert!(waiting.is_some(), "the save waits for the record");
    drop(connection);
    let aborted = |data: &Vec<Data>| {
        data.iter().any(|data| {
            matches!(data, Data::Histogram(histogram) if histogram.data_points.iter().any(|point| {
                has_text(&point.attributes, "http.route", ROUTE)
                    && has_text(&point.attributes, "error.type", "aborted")
            }))
        })
    };
    let counted = poll(
        async || kernel.metric_data("http.server.request.duration"),
        aborted,
    )
    .await;
    held.rollback().await.expect("the record is released");
    let lines = kernel.stop().await;
    assert!(aborted(&counted), "the request is counted as aborted");
    let records: Vec<Value> = lines
        .iter()
        .map(|line| serde_json::from_str(line).expect("each line is a JSON record"))
        .collect();
    let record = records
        .iter()
        .find(|record| record["message"] == "request" && record["route"] == ROUTE)
        .expect("the request is logged");
    assert_eq!(
        (&record["error"], &record["status"]),
        (&json!("aborted"), &Value::Null)
    );
}

/// kernel/operations#Attempts in progress
#[tokio::test(flavor = "multi_thread")]
async fn the_attempts_in_progress_are_counted() {
    let mut kernel = ObservedKernel::exporting_every_second(&SCOPES, &[]).await;
    let (_, delivery) = kernel.client.deliver_planets().await;
    let mut starts = JoinSet::new();
    for first in 0..STARTS_AT_ONCE {
        let (url, credential) = (kernel.url().clone(), kernel.client.credential().to_owned());
        let delivery = delivery.clone();
        starts.spawn(async move {
            let client = TenantClient::new(&url, credential).await;
            for number in (first..IN_PROGRESS).step_by(usize::from(STARTS_AT_ONCE)) {
                client
                    .start_attempt(&delivery, &format!("candidate-{number}"))
                    .await;
            }
        });
    }
    starts.join_all().await;
    let ended = presented(&kernel, &delivery, "candidate-ended").await;
    assert_eq!(ended.end().await.status, StatusCode::OK);
    // The job that removes an attempt takes its row with it, unless many wait.
    let removed = presented(&kernel, &delivery, "candidate-removed").await;
    sqlx::query("UPDATE attempts SET removal_job = gen_random_uuid() WHERE attempt_id = $1")
        .bind(attempt_uuid(&removed.id))
        .execute(&kernel.database())
        .await
        .expect("the attempt is to be removed");
    let counted = gauge_once(
        &kernel,
        "provatia.attempts.in_progress",
        |_| true,
        f64::from(IN_PROGRESS),
    )
    .await;
    kernel.stop().await;
    assert_eq!(counted, Some(f64::from(IN_PROGRESS)));
}

/// kernel/operations#Overdue attempts
#[tokio::test(flavor = "multi_thread")]
async fn the_attempts_whose_maximum_time_elapsed_unprocessed_are_counted() {
    let mut kernel = ObservedKernel::exporting_every_second(&SCOPES, &[]).await;
    let client = &kernel.client;
    let (_, delivery) = client
        .deliver(&timed_planets(r#"<qti-time-limits max-time="3600"/>"#, ""))
        .await;
    for number in 0..2 {
        presented(&kernel, &delivery, &format!("candidate-{number}")).await;
    }
    // The deadlines elapse, claimed for an hour, so that no deadline worker
    // applies them while the gauge is read.
    let elapsed = sqlx::query(
        "UPDATE attempt_deadlines
         SET due_at = $1 - interval '1 second', claimed_until = $1 + interval '1 hour'",
    )
    .bind(OffsetDateTime::now_utc())
    .execute(&kernel.database())
    .await
    .expect("the deadlines are moved");
    assert_eq!(elapsed.rows_affected(), 2);
    presented(&kernel, &delivery, "candidate-in-time").await;
    let counted = gauge_once(&kernel, "provatia.attempts.overdue", |_| true, 2.0).await;
    kernel.stop().await;
    assert_eq!(counted, Some(2.0));
}

/// Has the client of `kernel` read its tenant's event log, and records 5
/// events after those it read.
async fn record_unread(kernel: &ObservedKernel) {
    let client = &kernel.client;
    let (import, _) = client.deliver_planets().await;
    client
        .events("delivery.created", |events| !events.is_empty())
        .await;
    let test = import["tests"][0]["id"].as_str().expect("a test");
    for _ in 0..5 {
        client.deliver_test(test).await;
    }
}

/// The lag of the tenant of the client of `kernel`, in seconds, once
/// `expected` holds for the one last exported.
async fn lag_once(kernel: &ObservedKernel, expected: impl Fn(f64) -> bool) -> Option<f64> {
    poll(
        async || {
            exported_values(kernel, "provatia.events.lag")
                .into_iter()
                .filter(|(_, attributes)| {
                    has_text(attributes, "provatia.tenant", kernel.client.tenant())
                })
                .map(|(value, _)| value)
                .next_back()
        },
        |lag| lag.is_some_and(&expected),
    )
    .await
}

/// The lag is that of the client furthest behind.
///
/// kernel/operations#Event log lag
#[tokio::test(flavor = "multi_thread")]
async fn the_age_of_the_first_event_a_client_has_not_read_is_its_lag() {
    let mut kernel = ObservedKernel::exporting_every_second(&FOLLOWING, &[]).await;
    record_unread(&kernel).await;
    let other = kernel.run(&[
        "credential",
        "issue",
        "--tenant",
        kernel.client.tenant(),
        "--scope",
        "events:read",
    ]);
    TenantClient::new(kernel.url(), other)
        .await
        .events("delivery.created", |events| events.len() == 6)
        .await;
    let aged = sqlx::query(
        "UPDATE events SET occurred_at = now() - interval '1 hour'
         WHERE sequence = (SELECT min(sequence) FROM events
                           WHERE sequence > (SELECT min(sequence) FROM event_reads))",
    )
    .execute(&kernel.database())
    .await
    .expect("the first event that one client has not read is an hour old");
    assert_eq!(aged.rows_affected(), 1);

    let lag = lag_once(&kernel, |seconds| seconds >= 3600.0).await;
    kernel.stop().await;
    assert!(
        lag.is_some_and(|seconds| (3600.0..3700.0).contains(&seconds)),
        "a lag of {lag:?} seconds"
    );
}

/// kernel/operations#Event log lag
#[tokio::test(flavor = "multi_thread")]
async fn a_client_that_reads_the_log_again_from_its_start_is_no_further_behind() {
    let mut kernel = ObservedKernel::exporting_every_second(&FOLLOWING, &[]).await;
    record_unread(&kernel).await;
    let database = kernel.database();
    let read_to = async || -> i64 {
        sqlx::query_scalar("SELECT sequence FROM event_reads")
            .fetch_one(&database)
            .await
            .expect("the position read")
    };
    let everything = kernel.client.get("/v1/events").await;
    assert_eq!(everything.status, StatusCode::OK, "{}", everything.text());
    let last = read_to().await;

    let first = kernel.client.get("/v1/events?limit=1").await;
    assert_eq!(first.json()["data"].as_array().map(Vec::len), Some(1));
    assert_eq!(read_to().await, last);
    kernel.stop().await;
}

/// kernel/operations#Lag of a filtered read
#[tokio::test(flavor = "multi_thread")]
async fn the_events_a_filtered_read_examined_are_no_lag() {
    let mut kernel = ObservedKernel::exporting_every_second(&FOLLOWING, &[]).await;
    record_unread(&kernel).await;
    let behind = lag_once(&kernel, |seconds| seconds > 0.0).await;
    assert!(behind.is_some_and(|seconds| seconds > 0.0), "{behind:?}");

    let read = kernel.client.get("/v1/events?types=attempt.started").await;
    assert_eq!(
        read.json()["data"],
        json!([]),
        "no event of the type is recorded"
    );
    let lag = lag_once(&kernel, |seconds| seconds == 0.0).await;
    kernel.stop().await;
    assert_eq!(lag, Some(0.0));
}

/// Asserts that the lag of a tenant is reported no longer once `end`, given
/// the kernel, ends the reading of its only following credential, though
/// events follow the last position it read, and though the clock of the
/// kernel's computer is an hour behind that of its database, which says when
/// a credential ends.
async fn assert_unreported_once_ended(end: impl AsyncFnOnce(&ObservedKernel)) {
    let installation = Installation::with_clock_off("1 hour").await;
    let mut kernel = ObservedKernel::exporting_every_second_of(installation, &FOLLOWING, &[]).await;
    record_unread(&kernel).await;
    let behind = lag_once(&kernel, |seconds| seconds > 0.0).await;
    assert!(behind.is_some_and(|seconds| seconds > 0.0), "{behind:?}");
    end(&kernel).await;
    let tenant =
        |attributes: &[KeyValue]| has_text(attributes, "provatia.tenant", kernel.client.tenant());
    let reported = poll(
        async || {
            last_points(
                &kernel,
                "provatia.events.lag",
                "provatia.attempts.in_progress",
            )
        },
        |points| {
            points
                .as_ref()
                .is_some_and(|points| !points.iter().any(|point| tenant(point)))
        },
    )
    .await;
    kernel.stop().await;
    assert_eq!(reported, Some(Vec::new()));
}

/// A tenant whose only following credential is revoked has no lag, and its
/// series is no longer exported.
#[tokio::test(flavor = "multi_thread")]
async fn the_lag_of_a_revoked_credential_is_no_longer_reported() {
    assert_unreported_once_ended(async |kernel: &ObservedKernel| {
        let tenant = kernel.client.tenant();
        let listed = kernel.run(&["credential", "list", "--tenant", tenant]);
        let credential: Value = serde_json::from_str(&listed).expect("the one credential");
        let id = credential["id"]
            .as_str()
            .expect("a credential has an identifier");
        kernel.run(&[
            "credential",
            "revoke",
            "--tenant",
            tenant,
            "--credential",
            id,
        ]);
    })
    .await;
}

/// kernel/operations#Lag of an expired credential
#[tokio::test(flavor = "multi_thread")]
async fn the_lag_of_an_expired_credential_is_no_longer_reported() {
    assert_unreported_once_ended(async |kernel: &ObservedKernel| {
        // A credential expires only at its time, which a test may not wait for.
        sqlx::query("UPDATE api_credentials SET expires_at = now() - interval '1 second'")
            .execute(&kernel.database())
            .await
            .expect("the credential expires");
    })
    .await;
}

/// kernel/operations#Lag of a suspended tenant
#[tokio::test(flavor = "multi_thread")]
async fn the_lag_of_a_suspended_tenant_is_not_reported() {
    assert_unreported_once_ended(async |kernel: &ObservedKernel| {
        kernel.run(&["tenant", "suspend", "--tenant", kernel.client.tenant()]);
    })
    .await;
}

/// Two instances of one installation: only the one holding the lease on the
/// gauges exports the counts, and each exports the share of its own pool in
/// use.
#[tokio::test(flavor = "multi_thread")]
async fn one_instance_of_an_installation_exports_the_counts() {
    let mut kernel = ObservedKernel::exporting_every_second(&SCOPES, &[]).await;
    let mut other = kernel.spawn_another().await;
    let both = poll(
        async || exporting_instances(&kernel, "provatia.db.client.connection.utilization"),
        |instances| instances.len() == 2,
    )
    .await;
    // The lease holds for 15 s from each read of the gauges. Once its holder
    // has extended it past the end of the term it held when both instances
    // ran, the other instance has had that term's end to take it.
    let database = kernel.database();
    let lease = async || -> (Uuid, OffsetDateTime) {
        sqlx::query_as("SELECT holder, held_until FROM leases WHERE name = 'gauges'")
            .fetch_one(&database)
            .await
            .expect("an instance holds the lease on the gauges")
    };
    let (holder, term) = lease().await;
    let extended = poll_within(LEASE_EXTENDED_DEADLINE, lease, |(current, until)| {
        *current != holder || *until >= term + LEASE
    })
    .await;
    let counting = exporting_instances(&kernel, "provatia.attempts.in_progress");
    other.stop().await;
    kernel.stop().await;
    assert_eq!(both.len(), 2, "both instances export");
    assert_eq!(extended.0, holder, "the lease stays with its holder");
    assert!(
        extended.1 >= term + LEASE,
        "the lease is extended: {extended:?}"
    );
    assert_eq!(counting.len(), 1, "{counting:?}");
}

/// services/operations#Database connections in use
#[tokio::test(flavor = "multi_thread")]
async fn the_share_of_the_pool_that_requests_hold_is_reported() {
    let mut kernel =
        ObservedKernel::exporting_every_second(&SCOPES, &[("PROVATIA_DATABASE_POOL_SIZE", "32")])
            .await;
    let client = &kernel.client;
    let (_, delivery) = client.deliver_planets().await;
    let mut attempts = Vec::new();
    for number in 0..8 {
        attempts.push(presented(&kernel, &delivery, &format!("candidate-{number}")).await);
    }
    // Each save holds a connection while it waits to lock its attempt's
    // record.
    let held = lock_table(&kernel.database(), "attempts").await;
    let mut saves = JoinSet::new();
    for attempt in attempts {
        saves.spawn(async move { attempt.save("I1", "save-1", 0, "ChoiceB").await.status });
    }
    let share = gauge_once(
        &kernel,
        "provatia.db.client.connection.utilization",
        <[KeyValue]>::is_empty,
        0.25,
    )
    .await;
    held.rollback().await.expect("the records are released");
    for status in saves.join_all().await {
        assert_eq!(status, StatusCode::OK);
    }
    kernel.stop().await;
    assert_eq!(share, Some(0.25));
}

/// kernel/operations#CAT engine calls
///
/// The engine refuses three Create Session, and holds its answer to the
/// fourth, sent 4 seconds later, which is less than the gauges take to be read
/// again: the call stays at three failures for as long as the kernel waits.
#[tokio::test(flavor = "multi_thread")]
async fn the_failures_of_a_call_that_waits_for_a_cat_engine_are_counted() {
    let engine = TestCatEngine::start().await;
    engine.inject(
        Operation::CreateSession,
        vec![Injection::Status(StatusCode::SERVICE_UNAVAILABLE); 3],
    );
    engine.hold(Operation::CreateSession);
    for _ in 0..3 {
        engine.release(Operation::CreateSession);
    }
    let mut kernel = ObservedKernel::exporting_every_second(&SCOPES, &CAT_ENGINE_VARIABLES).await;
    let client = &kernel.client;
    let sections = [adaptive_section("S1", engine.url().as_str(), &["Q1", "Q2"])];
    let import = client.import(&adaptive_package(&sections)).await;
    assert_eq!(import.status, StatusCode::CREATED, "{}", import.text());
    let delivery = json!({
        "test": import.json()["tests"][0]["id"],
        "test_version": 1,
        "cat_engine_credentials": [engine_credentials(engine.url().as_str(), &engine)],
    });
    let created = client.post_json("/v1/deliveries", &delivery, None).await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.text());
    let delivery = created.json()["id"]
        .as_str()
        .expect("a delivery")
        .to_owned();
    client.start_attempt(&delivery, "candidate-5c1e").await;

    let failed = gauge_within(
        CAT_FAILURES_DEADLINE,
        &kernel,
        "provatia.cat_engine.calls.failed",
        |_| true,
        3.0,
    )
    .await;
    kernel.stop().await;
    assert_eq!(failed, Some(3.0));
}

/// kernel/operations#Stored data that cannot be used
#[tokio::test(flavor = "multi_thread")]
async fn stored_data_that_cannot_be_used_is_counted_by_its_kind() {
    let mut kernel = ObservedKernel::exporting_every_second(&SCOPES, &[]).await;
    let (_, delivery) = kernel.client.deliver_planets().await;
    let attempt = presented(&kernel, &delivery, "candidate-7f3a").await;
    sqlx::query("UPDATE attempts SET test_session = '{}'")
        .execute(&kernel.database())
        .await
        .expect("the stored session is replaced");
    assert_eq!(
        attempt.item().await.status,
        StatusCode::INTERNAL_SERVER_ERROR
    );
    kernel.stop().await;
    let counted = exported_values(&kernel, "provatia.stored_data.unusable");
    assert!(
        counted.iter().all(|(_, attributes)| has_text(
            attributes,
            "provatia.stored_data",
            "attempt"
        )),
        "{counted:?}"
    );
    assert_eq!(counted.last().map(|(count, _)| *count), Some(1.0));
}

/// kernel/operations#Queue whose rows cannot be claimed
#[tokio::test(flavor = "multi_thread")]
async fn a_row_and_a_claim_that_fail_are_counted_by_queue() {
    let mut kernel = ObservedKernel::exporting_every_second(&SCOPES, &[]).await;
    let short = timed_planets(r#"<qti-time-limits max-time="3"/>"#, "");
    let (_, delivery) = kernel.client.deliver(&short).await;
    presented(&kernel, &delivery, "candidate-7f3a").await;
    for fault in [
        // No kernel writes an item session of version 0.
        "UPDATE item_sessions SET session = '{\"version\": 0}'",
        "REVOKE EXECUTE ON FUNCTION provatia_claim_bulk_jobs FROM provatia_directory",
    ] {
        sqlx::query(fault)
            .execute(&kernel.database())
            .await
            .expect("the work is made to fail");
    }
    for queue in ["attempt_deadlines", "bulk_jobs"] {
        let counted = poll(
            async || {
                exported_values(&kernel, "provatia.queue.failures")
                    .iter()
                    .any(|(_, attributes)| has_text(attributes, "provatia.queue", queue))
            },
            |counted| *counted,
        )
        .await;
        assert!(counted, "the failures of {queue}");
    }
    kernel.stop().await;
}
