//! The bulk job queue: a job whose worker stopped is finished by a worker
//! of any instance, an attempt half removed is removed from what is left,
//! a claim takes one job, two instances end one job once, a job queued
//! behind a long one need not wait for its end, and each attempt is removed
//! as its own tenant.

use std::collections::BTreeMap;

use provatia_kernel::id::TenantId;
use reqwest::{Method, StatusCode};
use serde_json::json;
use sqlx::PgPool;
use time::OffsetDateTime;
use uuid::Uuid;

use provatia_service_testing::LoggedStatement;

use crate::support::documents::PDF;
use crate::support::{
    CANDIDATE, CandidateAttempt, SCOPES, Tenant, TenantClient, assert_acting_for, attempt_uuid,
    poll,
};

/// The scopes of a client that also follows the event log.
fn observing() -> Vec<&'static str> {
    SCOPES.into_iter().chain(["events:read"]).collect()
}

/// Starts `count` attempts of a new delivery of the planets test as `client`,
/// each for a candidate of its own, and returns their identifiers.
async fn attempts(client: &TenantClient, count: usize) -> Vec<String> {
    let (_, delivery) = client.deliver_planets().await;
    let mut started = Vec::with_capacity(count);
    for index in 0..count {
        let candidate = format!("candidate-{index:04}");
        started.push(client.start_attempt(&delivery, &candidate).await.0);
    }
    started
}

/// The UUID of the tenant `client` is authenticated as.
fn tenant_uuid(client: &TenantClient) -> Uuid {
    client
        .tenant()
        .parse::<TenantId>()
        .expect("a tenant identifier")
        .uuid()
}

/// Queues in `database`, in one transaction, as a request to erase their
/// candidates does, an erasure for each of `jobs`: the attempts of the
/// tenant of a client, held until a moment by a worker that may have
/// stopped, or unclaimed. The jobs are claimed in their order, and before
/// any job a worker queues again once it has removed a slice of it. A job
/// held by a worker that stopped, or queued in the past, only the database
/// holds.
async fn queue_erasures(
    database: &PgPool,
    jobs: &[(&TenantClient, &[String], Option<OffsetDateTime>)],
) -> Vec<Uuid> {
    let mut transaction = database.begin().await.expect("a transaction begins");
    let mut queued = Vec::with_capacity(jobs.len());
    for (order, (client, attempts, claimed_until)) in jobs.iter().enumerate() {
        let job = Uuid::now_v7();
        let tenant = tenant_uuid(client);
        let ids: Vec<Uuid> = attempts
            .iter()
            .map(|attempt| attempt_uuid(attempt))
            .collect();
        sqlx::query("UPDATE attempts SET removal_job = $2 WHERE attempt_id = ANY ($1)")
            .bind(&ids)
            .bind(job)
            .execute(&mut *transaction)
            .await
            .expect("the attempts are marked");
        sqlx::query(
            "INSERT INTO bulk_jobs (tenant_id, job_id, kind, attempts, preview, queued_at, claimed_until)
             VALUES ($1, $2, 'erasure', $3, false, $6 - make_interval(secs => $4), $5)",
        )
        .bind(tenant)
        .bind(job)
        .bind(&ids)
        .bind(f64::from(
            u32::try_from(jobs.len() - order).expect("a few jobs"),
        ))
        .bind(claimed_until)
        .bind(OffsetDateTime::now_utc())
        .execute(&mut *transaction)
        .await
        .expect("the job is queued");
        queued.push(job);
    }
    transaction.commit().await.expect("the jobs are queued");
    queued
}

/// The rows of `attempts`, and the bulk jobs, `database` holds once none
/// is left or the poll's deadline passes.
async fn left(database: &PgPool, attempts: &[String]) -> (i64, i64) {
    let ids: Vec<Uuid> = attempts
        .iter()
        .map(|attempt| attempt_uuid(attempt))
        .collect();
    poll(
        async || -> (i64, i64) {
            sqlx::query_as(
                "SELECT (SELECT count(*) FROM attempts WHERE attempt_id = ANY ($1)),
                        (SELECT count(*) FROM bulk_jobs)",
            )
            .bind(&ids)
            .fetch_one(database)
            .await
            .expect("the rows are counted")
        },
        |counts| *counts == (0, 0),
    )
    .await
}

/// A job whose lease ended while its worker held it, as when the worker's
/// instance stopped, is claimed again and finished, while a job whose lease
/// still runs, queued before it, is left to its holder.
#[tokio::test]
async fn a_job_whose_lease_ended_is_finished_by_another_claim() {
    let tenant = Tenant::new(&observing()).await;
    let database = tenant.database();
    let held = attempts(&tenant.client, 1).await;
    let started = attempts(&tenant.client, 3).await;
    // At the microsecond, to which PostgreSQL keeps a time.
    let now = OffsetDateTime::now_utc();
    let now = now
        .replace_microsecond(now.microsecond())
        .expect("a microsecond of a second");
    let running = now + time::Duration::hours(1);
    let ended = now - time::Duration::seconds(1);
    let jobs = queue_erasures(
        &database,
        &[
            (&tenant.client, &held, Some(running)),
            (&tenant.client, &started, Some(ended)),
        ],
    )
    .await;
    assert_eq!(tenant.client.removals(1).await.len(), 1);
    let ids: Vec<Uuid> = started
        .iter()
        .chain(&held)
        .map(|attempt| attempt_uuid(attempt))
        .collect();
    let (removed, kept): (i64, Option<OffsetDateTime>) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM attempts WHERE attempt_id = ANY ($1)),
                (SELECT claimed_until FROM bulk_jobs WHERE job_id = $2)",
    )
    .bind(&ids)
    .bind(jobs[0])
    .fetch_one(&database)
    .await
    .expect("the rows are counted");
    assert_eq!((removed, kept), (1, Some(running)));
}

/// An attempt whose candidate file left the object store before its
/// worker stopped, while the file's row, its item session, and its other
/// rows stayed, as a removal whose transaction failed leaves it, is removed
/// from what is left.
#[tokio::test]
async fn an_attempt_half_removed_is_removed_from_what_is_left() {
    let attempt = CandidateAttempt::presenting(
        r#"<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="file"/>"#,
        r#"<qti-upload-interaction response-identifier="RESPONSE"/>"#,
    )
    .await;
    let uploaded = attempt
        .upload(
            "I1",
            ("upload-1", 0),
            ("report.pdf", "application/pdf"),
            PDF.to_vec(),
        )
        .await;
    assert_eq!(uploaded.status, StatusCode::OK, "{}", uploaded.text());
    let tenant = &attempt.tenant;
    let database = tenant.database();
    let objects = async || -> Vec<String> {
        tenant
            .stored_objects()
            .await
            .into_iter()
            .filter(|object| object.contains(&attempt.id))
            .collect()
    };
    let files = objects().await;
    assert_eq!(files.len(), 1, "{files:?}");
    tenant.delete_object(&files[0]).await;
    let rows: (i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM candidate_files WHERE attempt_id = $1),
                (SELECT count(*) FROM item_sessions WHERE attempt_id = $1)",
    )
    .bind(attempt_uuid(&attempt.id))
    .fetch_one(&database)
    .await
    .expect("the rows are counted");
    assert_eq!(rows, (1, 1), "the attempt's rows stay");
    let started = [attempt.id.clone()];
    let ended = OffsetDateTime::now_utc() - time::Duration::seconds(1);
    queue_erasures(&database, &[(&tenant.client, &started, Some(ended))]).await;
    assert_eq!(left(&database, &started).await, (0, 0));
    assert_eq!(objects().await, Vec::<String>::new());
}

/// Each claim takes one job, however many are queued, so that a worker
/// leaves to the others the jobs it is not processing. The statistics of
/// the queue, gathered while it held one job, lead PostgreSQL to join the
/// queue with the job a claim selects by selecting that job again for each
/// job of the queue.
#[tokio::test]
async fn a_claim_takes_one_job_however_many_are_queued() {
    let tenant = Tenant::new(&observing()).await;
    let database = tenant.database();
    let started = attempts(&tenant.client, 4).await;
    // Each job is held, as by an instance that stopped while it held it,
    // until after the moment of the claim below, so that no worker of the
    // running kernel claims it first.
    let held = OffsetDateTime::now_utc() + time::Duration::hours(1);
    for (index, attempt) in started.iter().enumerate() {
        queue_erasures(
            &database,
            &[(&tenant.client, std::slice::from_ref(attempt), Some(held))],
        )
        .await;
        if index == 0 {
            sqlx::query("ANALYZE bulk_jobs")
                .execute(&database)
                .await
                .expect("the queue's statistics are gathered");
        }
    }
    let claimed: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM provatia_claim_bulk_jobs($1 + interval '2 hours', interval '60 seconds', '{}')",
    )
    .bind(OffsetDateTime::now_utc())
    .fetch_one(&database)
    .await
    .expect("a job is claimed");
    assert_eq!(claimed, 1);
}

/// Two instances whose workers both claim the jobs of one database remove
/// every attempt of a job longer than one claim removes, and end it once.
#[tokio::test]
async fn two_instances_end_a_job_once() {
    let tenant = Tenant::new(&observing()).await;
    let _second = tenant.serve_again().await;
    let client = &tenant.client;
    let (_, delivery) = client.deliver_planets().await;
    let mut started = Vec::new();
    for _ in 0..25 {
        let (attempt, token) = client.start_attempt(&delivery, CANDIDATE).await;
        let ended = client
            .send(
                client
                    .api
                    .request(Method::POST, &format!("/v1/attempts/{attempt}/end"))
                    .bearer_auth(&token),
            )
            .await;
        assert_eq!(ended.status, StatusCode::OK, "{}", ended.text());
        started.push(attempt);
    }
    let erased = client
        .post_json("/v1/erasures", &json!({ "candidate": CANDIDATE }), None)
        .await;
    assert_eq!(erased.status, StatusCode::ACCEPTED);
    assert_eq!(left(&tenant.database(), &started).await, (0, 0));
    let removed = client.removals(1).await;
    assert_eq!(
        removed[0]["state"]["attempts"]
            .as_array()
            .expect("the attempts erased")
            .len(),
        25
    );
    let recorded = client.events("candidate.removed", |_| true).await;
    assert_eq!(recorded.len(), 1, "the job ends once");
}

/// A worker releases a job once it has removed a slice of its attempts, so
/// that a job queued behind it, of another tenant, ends before it.
#[tokio::test]
async fn a_job_queued_behind_a_long_one_ends_before_it() {
    let tenant = Tenant::new(&observing()).await;
    let other = tenant.other_tenant(&observing()).await;
    let long = attempts(&tenant.client, 15).await;
    let short = attempts(&other, 1).await;
    let jobs = queue_erasures(
        &tenant.database(),
        &[(&tenant.client, &long, None), (&other, &short, None)],
    )
    .await;
    tenant.client.removals(1).await;
    other.removals(1).await;
    let ended: Vec<Uuid> = sqlx::query_scalar(
        "SELECT tenant_id FROM events WHERE type = 'candidate.removed'
         ORDER BY sequence",
    )
    .fetch_all(&tenant.database())
    .await
    .expect("the events are read");
    assert_eq!(
        ended,
        [tenant_uuid(&other), tenant_uuid(&tenant.client)],
        "the short job {} ends before the long one {}",
        jobs[1],
        jobs[0]
    );
}

/// The worker claims the jobs of two tenants of one database through a
/// function that returns only identifiers, and removes each attempt in
/// transactions of its own tenant: no statement of a session names an
/// attempt of a tenant other than the one its transaction acts for.
#[tokio::test]
async fn the_bulk_job_worker_removes_each_attempt_as_its_tenant_only() {
    let first = Tenant::logging_statements(&observing()).await;
    let second = first.other_tenant(&observing()).await;
    let mut tenants = BTreeMap::new();
    for client in [&first.client, &second] {
        let started = attempts(client, 1).await;
        tenants.insert(
            attempt_uuid(&started[0]).to_string(),
            tenant_uuid(client).to_string(),
        );
        let erased = client
            .post_json(
                "/v1/erasures",
                &json!({ "candidate": "candidate-0000" }),
                None,
            )
            .await;
        assert_eq!(erased.status, StatusCode::ACCEPTED, "{}", erased.text());
    }
    for client in [&first.client, &second] {
        assert_eq!(client.removals(1).await.len(), 1, "the erasure ends");
    }
    let deletions = |statements: &[LoggedStatement]| {
        statements
            .iter()
            .filter(|statement| statement.message.contains("DELETE FROM attempts"))
            .count()
    };
    let statements = first
        .statements_once(|statements| {
            statements
                .iter()
                .any(|statement| statement.message.contains("provatia_claim_bulk_jobs"))
                && deletions(statements) >= 2
        })
        .await;
    assert_acting_for(&statements, &tenants);
}
