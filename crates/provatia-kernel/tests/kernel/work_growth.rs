//! The statements and the requests to the object store that background work
//! on attempts sends, for one attempt and for nine, which one slice of a job
//! holds, and the rows that the claims of the queues and the deletions of
//! what has expired read.

use std::collections::BTreeMap;
use std::time::Duration;

use futures_util::future::join_all;
use provatia_kernel::configuration::DatabaseName;
use provatia_kernel::id::{ItemId, TenantId};
use provatia_service_testing::LoggedStatement;
use reqwest::{Method, StatusCode};
use serde_json::json;
use sqlx::{AssertSqlSafe, PgPool, Postgres, Transaction};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::rescoring::{reader, red_planet, rescore_accepted, revise_item};
use crate::support::documents::item_package;
use crate::support::operations::EVERY_SCOPE;
use crate::support::{
    CANDIDATE, CandidateAttempt, Installation, ORIGIN, SCOPES, Tenant, TenantClient, WAIT_SECONDS,
    assert_constant, attempt_uuid, delivery_uuid, poll, rows_passed_over,
};

/// The numbers of attempts compared.
const SIZES: [usize; 2] = [1, 9];

/// The identifiers of `count` completed attempts of a new delivery, each of
/// [`CANDIDATE`], whose test asks for a file, the last of them after its
/// candidate uploaded one and then cleared the response, which deletes the
/// file's row as a replacement does; and the delivery.
async fn completed(client: &TenantClient, count: usize) -> (String, Vec<String>) {
    let uploads = item_package(
        r#"<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="file"/>"#,
        r#"<qti-upload-interaction response-identifier="RESPONSE"/>"#,
    );
    let (_, delivery) = client.deliver(&uploads).await;
    let mut attempts = Vec::with_capacity(count);
    for number in 1..=count {
        let attempt = CandidateAttempt::start_through(client, &delivery, CANDIDATE).await;
        assert_eq!(attempt.item().await.status, StatusCode::OK);
        if number == count {
            let file = ("mars.txt", "text/plain");
            let uploaded = attempt
                .upload("I1", ("upload-1", 0), file, b"Mars is red.".to_vec())
                .await;
            assert_eq!(uploaded.status, StatusCode::OK, "{}", uploaded.text());
            let nothing = json!({ "RESPONSE": { "base": null } });
            let cleared = attempt.save_responses("I1", "save-1", 1, &nothing).await;
            assert_eq!(cleared.status, StatusCode::OK, "{}", cleared.text());
        }
        let ended = attempt.end().await;
        assert_eq!(ended.status, StatusCode::OK, "{}", ended.text());
        attempts.push(attempt.id);
    }
    (delivery, attempts)
}

/// What removing `count` completed attempts sends, by `remove`, which asks
/// for the removal of a delivery's attempts, until the job has ended: its
/// statements, and its requests to the object store.
async fn removal(
    tenant: &Tenant,
    count: usize,
    remove: impl AsyncFn(&TenantClient, &str),
) -> (Vec<LoggedStatement>, Vec<String>) {
    let (delivery, attempts) = completed(&tenant.client, count).await;
    let database = tenant.database();
    let ids: Vec<_> = attempts.iter().map(|id| attempt_uuid(id)).collect();
    let removing = async {
        remove(&tenant.client, &delivery).await;
        poll(
            async || -> i64 {
                sqlx::query_scalar(
                    "SELECT (SELECT count(*) FROM attempts WHERE attempt_id = ANY ($1))
                            + (SELECT count(*) FROM bulk_jobs)",
                )
                .bind(&ids)
                .fetch_one(&database)
                .await
                .expect("the rows are counted")
            },
            |left| *left == 0,
        )
        .await
    };
    let ((left, requests), statements) = tenant
        .statements_of(tenant.object_requests_of(removing))
        .await;
    assert_eq!(left, 0, "the attempts are removed, and the job ends");
    let objects = tenant.stored_objects().await;
    assert!(
        !objects.iter().any(|object| object.contains("/attempts/")),
        "{objects:?}"
    );
    (statements, requests)
}

/// Compares what removing [`SIZES`] attempts by `remove` sends.
async fn assert_removal_constant(operation: &str, remove: impl AsyncFn(&TenantClient, &str)) {
    let tenant = Tenant::counting_object_requests(&SCOPES).await;
    let (small, of_one) = removal(&tenant, SIZES[0], &remove).await;
    let (large, of_nine) = removal(&tenant, SIZES[1], &remove).await;
    assert_constant(operation, &small, &large);
    // One attempt of each was uploaded to: its objects are listed, and the
    // one it has is removed.
    assert_eq!((of_one.len(), of_nine.len()), (2, 2), "{of_nine:?}");
}

#[tokio::test]
async fn an_erasure_sends_as_many_statements_for_nine_attempts_as_for_one() {
    Box::pin(assert_removal_constant("an erasure", async |client, _| {
        let erased = client
            .post_json("/v1/erasures", &json!({ "candidate": CANDIDATE }), None)
            .await;
        assert_eq!(erased.status, StatusCode::ACCEPTED, "{}", erased.text());
    }))
    .await;
}

#[tokio::test]
async fn a_deletion_of_a_delivery_sends_as_many_statements_for_nine_attempts_as_for_one() {
    Box::pin(assert_removal_constant(
        "the deletion of a delivery",
        async |client, delivery| {
            let deleted = client.delete(&format!("/v1/deliveries/{delivery}")).await;
            assert_eq!(deleted.status, StatusCode::ACCEPTED, "{}", deleted.text());
        },
    ))
    .await;
}

/// A delivery of more attempts than a slice holds is removed whole, each
/// slice after the last attempt the one before it removed.
#[tokio::test]
async fn a_delivery_of_more_attempts_than_a_slice_is_removed_from_the_last_visited() {
    let tenant = Tenant::logging_statements(&SCOPES).await;
    let client = &tenant.client;
    let (_, delivery) = client.deliver_planets().await;
    let mut attempts = Vec::new();
    for _ in 0..12 {
        let attempt = CandidateAttempt::start_through(client, &delivery, CANDIDATE).await;
        assert_eq!(attempt.end().await.status, StatusCode::OK);
        attempts.push(attempt_uuid(&attempt.id).to_string());
    }
    let database = tenant.database();
    let deleting = async {
        let deleted = client.delete(&format!("/v1/deliveries/{delivery}")).await;
        assert_eq!(deleted.status, StatusCode::ACCEPTED, "{}", deleted.text());
        poll(
            async || -> i64 {
                sqlx::query_scalar(
                    "SELECT (SELECT count(*) FROM deliveries) + (SELECT count(*) FROM attempts)",
                )
                .fetch_one(&database)
                .await
                .expect("the rows are counted")
            },
            |left| *left == 0,
        )
        .await
    };
    let (left, statements) = tenant.statements_of(deleting).await;
    assert_eq!(left, 0);
    let after: Vec<&String> = statements
        .iter()
        .filter(|statement| {
            statement
                .message
                .contains("FROM attempts WHERE delivery_id = $1 AND attempt_id > $2")
        })
        .map(|statement| &statement.detail)
        .collect();
    assert_eq!(after.len(), 2, "{after:?}");
    assert!(
        after[1].contains(&format!("$2 = '{}'", attempts[9])),
        "the second slice begins after the tenth attempt: {}",
        after[1]
    );
}

/// A rescoring counts the attempts it will re-evaluate before it locks the
/// delivery, whose lock keeps its starts and completions waiting.
#[tokio::test]
async fn a_rescoring_counts_its_attempts_before_it_locks_its_delivery() {
    let attempt = CandidateAttempt::start_logging_statements().await;
    let reader = reader(&attempt).await;
    let (item, version) = revise_item(
        &attempt,
        &reader,
        "items/item-1.xml",
        &red_planet("ChoiceA"),
    )
    .await;
    let asked = rescore_accepted(&attempt, &item, version);
    let (_, statements) = attempt.tenant.statements_of(asked).await;
    let place = |text: &str| {
        statements
            .iter()
            .position(|statement| statement.message.contains(text))
            .unwrap_or_else(|| panic!("no statement holds {text}"))
    };
    assert!(
        place("SELECT count(*) FROM attempts")
            < place(
                "rescoring_job FROM deliveries WHERE delivery_id = $1 AND removal_job IS NULL FOR UPDATE"
            ),
        "{statements:?}"
    );
}

/// The ends that have passed and that no worker has applied yet are the
/// workers' to apply: a list, whose page need hold none of them, sends as much
/// for nine as for one.
#[tokio::test]
async fn a_list_of_deliveries_sends_as_many_statements_for_nine_ends_passed_as_for_one() {
    let tenant =
        Tenant::logging_statements(&["content:write", "deliveries:read", "deliveries:write"]).await;
    let client = &tenant.client;
    let (_, first) = client.deliver_planets().await;
    let mut sent = Vec::new();
    for count in SIZES {
        // Their identifiers follow that of the first delivery.
        sqlx::query(
            "WITH ended AS (
                 INSERT INTO deliveries SELECT copy.* FROM deliveries AS copied
                 CROSS JOIN generate_series(1, $2) AS number
                 CROSS JOIN LATERAL jsonb_populate_record(copied, jsonb_build_object(
                     'delivery_id', overlay(gen_random_uuid()::text PLACING 'f' FROM 1),
                     'title', 'Planets ' || number, 'ends_at', now() - interval '1 second'
                 )) AS copy
                 WHERE copied.delivery_id = $1
                 RETURNING tenant_id, delivery_id, ends_at)
             INSERT INTO delivery_ends (tenant_id, delivery_id, due_at, claimed_until)
             SELECT tenant_id, delivery_id, ends_at, now() + interval '1 hour' FROM ended",
        )
        .bind(delivery_uuid(&first))
        .bind(i32::try_from(count).expect("a small number"))
        .execute(&tenant.database())
        .await
        .expect("deliveries have ended");
        let mut lists = Vec::new();
        for path in [
            "/v1/deliveries?limit=1",
            "/v1/deliveries?limit=1&state=open",
            "/v1/deliveries?limit=1&state=closed",
        ] {
            let (listed, statements) = tenant.statements_of(client.get(path)).await;
            assert_eq!(listed.status, StatusCode::OK, "{}", listed.text());
            lists.push((path, statements));
        }
        sent.push(lists);
    }
    for ((path, few), (_, many)) in sent[0].iter().zip(&sent[1]) {
        assert_constant(path, few, many);
    }
}

/// A start, and each request that restores its attempt, reads the rescorings
/// of the delivery once, for the versions they put in place, and none of what
/// the delivery's representation lists of them. The instance holds the test,
/// for want of which a start begins again.
#[tokio::test]
async fn a_start_and_a_request_of_its_attempt_read_the_rescorings_of_the_delivery_once() {
    let tenant = Tenant::logging_plans(&SCOPES).await;
    let client = &tenant.client;
    let (import, delivery) = client.deliver_planets().await;
    let item = import["items"][0]["id"].as_str().expect("an identifier");
    let item = item.parse::<ItemId>().expect("an item identifier");
    for (count, candidate) in SIZES.into_iter().zip([CANDIDATE, "candidate-second"]) {
        sqlx::query(
            "WITH recorded AS (
                 INSERT INTO delivery_replacements
                     (tenant_id, delivery_id, rescoring, content_id, version, annulled, with_test)
                 SELECT tenant_id, delivery_id, rescoring, $2, 1, false, false
                 FROM deliveries, generate_series(latest_rescoring + 1, $3) AS rescoring
                 WHERE delivery_id = $1)
             UPDATE deliveries SET latest_rescoring = $3 WHERE delivery_id = $1",
        )
        .bind(delivery_uuid(&delivery))
        .bind(item.uuid())
        .bind(i32::try_from(count).expect("a small number"))
        .execute(&tenant.database())
        .await
        .expect("the delivery is rescored");
        let before = format!("{candidate}-before");
        client.start_attempt(&delivery, &before).await;
        let starting = client.start_attempt(&delivery, candidate);
        let ((attempt, token), started) = tenant.statements_of(starting).await;
        let item = client
            .api
            .request(Method::GET, &format!("/v1/attempts/{attempt}/item"))
            .bearer_auth(token)
            .header("origin", ORIGIN);
        let (item, viewed) = tenant.statements_of(client.api.send(item)).await;
        assert_eq!(item.status, StatusCode::OK, "{}", item.text());
        for (request, statements) in [("the start", started), ("the item", viewed)] {
            let found = rows_passed_over(&statements, 0).join("\n");
            let reads: Vec<&str> = found
                .lines()
                .filter(|read| read.contains("of \"delivery_replacements\""))
                .collect();
            assert_eq!(reads.len(), 1, "{request}, {count} rescorings: {reads:?}");
            assert!(reads[0].starts_with(&format!("{count} rows")), "{reads:?}");
        }
    }
}

async fn rows_read(transaction: &mut Transaction<'_, Postgres>, table: &str) -> i64 {
    sqlx::query_scalar(
        "SELECT seq_tup_read + idx_tup_fetch FROM pg_stat_xact_user_tables WHERE relname = $1",
    )
    .bind(table)
    .fetch_one(&mut **transaction)
    .await
    .expect("the rows read are counted")
}

/// Queues `count` calls to `engine`, the first due `first` seconds ago and
/// each a millisecond after the one before, as only time and thousands of
/// attempts would queue them.
async fn queue_calls(pool: &PgPool, engine: &str, count: i32, first: f64) {
    sqlx::query(
        "INSERT INTO cat_engine_calls (tenant_id, call_id, operation, delivery_id, engine,
                                       credentials, engine_section, due_at)
         SELECT gen_random_uuid(), gen_random_uuid(), 'end_section', gen_random_uuid(), $1, '', 'section',
                now() - make_interval(secs => $3 - number / 1000.0)
         FROM generate_series(1, $2) AS number",
    )
    .bind(engine)
    .bind(count)
    .bind(first)
    .execute(pool)
    .await
    .expect("the calls are queued");
}

/// A claim takes the calls due earliest, at most 8 of an engine and as many
/// as the 64 sent at once leave room for, and reads none of the calls that
/// wait for a busy engine.
#[tokio::test]
async fn a_claim_of_calls_passes_over_none_of_a_busy_engine() {
    const BUSY: &str = "https://busy.example/cat";
    let installation = Installation::new().await;
    let pool = installation.pool(&DatabaseName::main());
    queue_calls(&pool, BUSY, 5000, 3600.0).await;
    queue_calls(&pool, "https://a.example/cat", 3, 60.0).await;
    queue_calls(&pool, "https://z.example/cat", 10, 90.0).await;
    sqlx::query("ANALYZE cat_engine_calls")
        .execute(&pool)
        .await
        .expect("the statistics are gathered");

    let mut transaction = pool.begin().await.expect("the transaction opens");
    let mut claimed: Vec<String> = sqlx::query_scalar(
        "SELECT key FROM provatia_claim_cat_engine_calls(now(), interval '60 seconds',
             array_fill($1::text, ARRAY[8]) || array_fill('https://other.example/cat'::text, ARRAY[47]))",
    )
    .bind(BUSY)
    .fetch_all(&mut *transaction)
    .await
    .expect("calls are claimed");
    let read = rows_read(&mut transaction, "cat_engine_calls").await;
    claimed.sort();

    let mut due = vec!["https://z.example/cat"; 9];
    due[0] = "https://a.example/cat";
    assert_eq!(claimed, due);
    assert!(
        (9..=40).contains(&read),
        "{read} rows are read for a claim, where 25 were measured"
    );
}

/// The keys of the rows of `table` that a claim made in `transaction` takes,
/// in order. It fails once it has waited 5 s for a lock.
async fn claim(transaction: &mut Transaction<'_, Postgres>, table: &str) -> Vec<String> {
    sqlx::query("SET LOCAL lock_timeout = '5s'")
        .execute(&mut **transaction)
        .await
        .expect("the wait for a lock is bounded");
    let mut claimed: Vec<String> = sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT key FROM provatia_claim_{table}(now(), interval '60 seconds', '{{}}')"
    )))
    .fetch_all(&mut **transaction)
    .await
    .expect("rows are claimed");
    claimed.sort();
    claimed
}

/// A claim takes the row due longest of those that failed and of those that
/// did not, and reads none of the rows held back, however many they are. The
/// claim of another instance, made meanwhile, passes over both.
#[tokio::test]
async fn a_claim_takes_a_row_that_failed_and_one_that_did_not_and_reads_none_held_back() {
    let installation = Installation::new().await;
    let pool = installation.pool(&DatabaseName::main());
    for (table, columns, values) in [
        ("attempt_deadlines", "attempt_id, due_at", ""),
        ("delivery_ends", "delivery_id, due_at", ""),
        (
            "bulk_jobs",
            "job_id, queued_at, kind, preview",
            ", 'rescoring', false",
        ),
    ] {
        // Only thousands of rows whose processing fails would queue them; the
        // tenants and deliveries they would name are left out.
        sqlx::raw_sql(AssertSqlSafe(format!(
            "BEGIN;
             SET LOCAL session_replication_role = replica;
             INSERT INTO {table} (claimed_until, processing_failures, tenant_id, {columns})
             SELECT held, failures, gen_random_uuid(), gen_random_uuid(), now() - interval '1 hour'{values}
             FROM (VALUES (5000, 5, now() + interval '1 hour'), (1, 5, NULL), (1, 0, NULL))
                      AS queued (count, failures, held),
                  generate_series(1, count);
             COMMIT;
             ANALYZE {table}"
        )))
        .execute(&pool)
        .await
        .expect("the rows are queued");

        let mut transaction = pool.begin().await.expect("the transaction opens");
        let claimed = claim(&mut transaction, table).await;
        let read = rows_read(&mut transaction, table).await;
        let mut meanwhile = pool.begin().await.expect("the transaction opens");
        let left = claim(&mut meanwhile, table).await;

        assert_eq!(claimed, ["false", "true"], "{table}");
        assert!(left.is_empty(), "{left:?} of {table} are claimed twice");
        assert!(
            (2..=10).contains(&read),
            "{read} rows of {table} are read for a claim, where 6 were measured"
        );
    }
}

/// The count of the attempts overdue, which every export of the metrics
/// carries, reads none of the deadlines to come.
#[tokio::test]
async fn the_attempts_overdue_are_counted_without_reading_the_deadlines_to_come() {
    let installation = Installation::new().await;
    let pool = installation.pool(&DatabaseName::main());
    // The attempts and tenants they would name are left out.
    sqlx::raw_sql(
        "BEGIN;
         SET LOCAL session_replication_role = replica;
         INSERT INTO attempt_deadlines (tenant_id, attempt_id, due_at)
         SELECT gen_random_uuid(), gen_random_uuid(),
                now() + make_interval(hours => CASE WHEN n <= 3 THEN -1 ELSE 1 END)
         FROM generate_series(1, 5000) AS n;
         COMMIT;
         ANALYZE attempt_deadlines",
    )
    .execute(&pool)
    .await
    .expect("the deadlines are stored");

    let mut transaction = pool.begin().await.expect("the transaction opens");
    let overdue: i64 = sqlx::query_scalar("SELECT provatia_attempts_overdue(now())")
        .fetch_one(&mut *transaction)
        .await
        .expect("the attempts overdue are counted");
    let read = rows_read(&mut transaction, "attempt_deadlines").await;

    assert_eq!(overdue, 3);
    assert!(read <= 3, "{read} rows are read to count 3");
}

/// Expects `deletion`, a call of a function of the schema that deletes the
/// expired rows of `table`, to delete `deleted` rows and to read those, and
/// at most `most_read`.
async fn assert_deletion_reads(
    pool: &PgPool,
    (table, deletion): (&str, &str),
    (deleted, most_read): (i64, i64),
) {
    let mut transaction = pool.begin().await.expect("the transaction opens");
    let count: i64 = sqlx::query_scalar(AssertSqlSafe(format!("SELECT {deletion}")))
        .fetch_one(&mut *transaction)
        .await
        .expect("what has expired is deleted");
    let read = rows_read(&mut transaction, table).await;
    transaction.commit().await.expect("the rows are deleted");
    assert_eq!(count, deleted, "rows of {table} deleted");
    assert!(
        (deleted..=most_read).contains(&read),
        "{read} rows of {table} are read to delete {deleted}"
    );
}

/// With nothing to delete, the deletion of expired events reads the first
/// event alone, however many the database holds; otherwise it reads a batch
/// and what it deletes of it.
#[tokio::test]
async fn a_deletion_of_expired_events_reads_no_more_than_a_batch() {
    let installation = Installation::new().await;
    let pool = installation.pool(&DatabaseName::main());
    let tenant = installation.create_tenant(&DatabaseName::main());
    let tenant: TenantId = tenant.parse().expect("a tenant identifier");
    // Only time ages an event, and 50,000 take the API longer than a test may.
    sqlx::query(
        "INSERT INTO events (tenant_id, type, occurred_at, actor, resource_type, resource_id, state, preview)
         SELECT $1, 'delivery.removed', now() - make_interval(days => CASE WHEN n <= 10 THEN 100 ELSE 1 END),
                'kernel', 'delivery', gen_random_uuid(), '{}', false
         FROM generate_series(1, 50000) AS n",
    )
    .bind(tenant.uuid())
    .execute(&pool)
    .await
    .expect("the events are recorded");
    sqlx::query("ANALYZE events")
        .execute(&pool)
        .await
        .expect("the statistics are gathered");

    let deletion = (
        "events",
        "provatia_delete_expired_events(now() - interval '90 days', 100)",
    );
    assert_deletion_reads(&pool, deletion, (10, 1 + 100 + 10)).await;
    assert_deletion_reads(&pool, deletion, (0, 1)).await;
}

/// A deletion of expired idempotency keys or candidate session tokens reads
/// those it deletes, and none of the others.
#[tokio::test]
async fn a_deletion_of_expired_keys_or_tokens_reads_those_it_deletes() {
    let attempt = CandidateAttempt::start().await;
    let pool = attempt.tenant.database();
    // Only time ages a key or a token, and 50,000 take longer than a test may.
    for insertion in [
        "INSERT INTO idempotency_keys (tenant_id, key, request_hash, resource_id, created_at)
         SELECT tenant_id, 'key-' || n, '\\x00', tenant_id,
                now() - make_interval(hours => CASE WHEN n <= 10 THEN 25 ELSE 1 END)
         FROM tenants, generate_series(1, 50000) AS n",
        "INSERT INTO candidate_session_tokens (tenant_id, token_digest, attempt_id, expires_at)
         SELECT tenant_id, sha256(n::text::bytea), attempt_id,
                now() + make_interval(hours => CASE WHEN n <= 10 THEN -1 ELSE 1 END)
         FROM attempts, generate_series(1, 50000) AS n",
        "ANALYZE idempotency_keys, candidate_session_tokens",
    ] {
        sqlx::query(insertion)
            .execute(&pool)
            .await
            .expect("the keys and the tokens are stored");
    }

    for deletion in [
        (
            "idempotency_keys",
            "provatia_delete_expired_idempotency_keys(now() - interval '24 hours', 100)",
        ),
        (
            "candidate_session_tokens",
            "provatia_delete_expired_candidate_session_tokens(now(), 100)",
        ),
    ] {
        assert_deletion_reads(&pool, deletion, (10, 10 + 10)).await;
        assert_deletion_reads(&pool, deletion, (0, 0)).await;
    }
}

/// The transactions among some statements that apply a time limit or an end,
/// each of which locks an attempt's record.
#[derive(Debug, Default, PartialEq, Eq)]
struct Applications {
    transactions: usize,
    statements: usize,
    /// The most that were open at once.
    at_once: usize,
}

impl Applications {
    fn among(statements: &[LoggedStatement]) -> Self {
        let mut found = Self::default();
        // The statements of each session's open transaction, and whether it
        // has locked an attempt's record.
        let mut open: BTreeMap<&str, (usize, bool)> = BTreeMap::new();
        for LoggedStatement {
            message, session, ..
        } in statements
        {
            if message.starts_with("statement: BEGIN") {
                open.insert(session, (0, false));
            }
            let Some((sent, locks)) = open.get_mut(session.as_str()) else {
                continue;
            };
            *sent += 1;
            *locks |= message.contains("FOR UPDATE OF attempt");
            let at_once = open.values().filter(|(_, locks)| *locks).count();
            found.at_once = found.at_once.max(at_once);
            if ["COMMIT", "ROLLBACK"]
                .iter()
                .any(|end| message.ends_with(end))
                && let Some((sent, true)) = open.remove(session.as_str())
            {
                found.transactions += 1;
                found.statements += sent;
            }
        }
        found
    }
}

/// What applies the end of a delivery of `tenant` to `count` attempts whose
/// candidates wait: the worker, or, when `held` keeps it from the end, the
/// waiting requests.
async fn applied_to_waiting(tenant: &Tenant, count: usize, held: Option<Duration>) -> Applications {
    let ends_at = OffsetDateTime::now_utc() + Duration::from_mins(30);
    let ends_at = ends_at.format(&Rfc3339).expect("a time is written");
    let members = json!({ "ends_at": ends_at });
    let (_, delivery) = tenant
        .client
        .deliver_with(&provatia_service_testing::content::files(), &members)
        .await;
    let mut attempts = Vec::with_capacity(count);
    for number in 0..count {
        let candidate = format!("candidate-{number}");
        let attempt = CandidateAttempt::start_through(&tenant.client, &delivery, &candidate).await;
        let seen = attempt.follow(None, 0).await["version"].as_i64();
        attempts.push((attempt, seen));
    }
    // A request that arrives after the end applies it as it first reads the
    // attempt, without a turn, and 16 took over 2 seconds to arrive under
    // the load of several suites.
    let ends_at = OffsetDateTime::now_utc() + Duration::from_secs(10);
    let ends_at = ends_at.format(&Rfc3339).expect("a time is written");
    let moved = tenant
        .client
        .merge_patch(
            &format!("/v1/deliveries/{delivery}"),
            &json!({ "ends_at": ends_at }),
        )
        .await;
    assert_eq!(moved.status, StatusCode::OK, "{}", moved.text());
    if let Some(held) = held {
        // Only an instance that stopped while it held the end keeps every
        // worker from it. An end a worker has claimed or applied is not
        // held, and the worker's statements would be counted as the
        // requests'.
        let held = sqlx::query(
            "UPDATE delivery_ends SET claimed_until = $2 + $1 WHERE claimed_until IS NULL",
        )
        .bind(held)
        .bind(OffsetDateTime::now_utc())
        .execute(&tenant.database())
        .await
        .expect("the end is held");
        assert_eq!(held.rows_affected(), 1, "the end is held before it is due");
    }
    let waiting = attempts
        .iter()
        .map(|(attempt, seen)| attempt.follow(*seen, WAIT_SECONDS));
    let (states, statements) = tenant.statements_of(join_all(waiting)).await;
    for state in states {
        assert_eq!(state["state"], "completed", "{state}");
    }
    Applications::among(&statements)
}

/// Requests that apply a late end take turns, one transaction for each
/// attempt, of as many statements as the worker sends.
#[tokio::test]
async fn waiting_requests_apply_a_late_end_one_at_a_time_as_the_worker_does() {
    let hour = Some(Duration::from_hours(1));
    let mut tenants = Vec::new();
    for count in [4, 16] {
        // One after the other: the commands that set up a tenant block the
        // thread, on which the connections of another would time out.
        let (one, other) = (
            Tenant::logging_statements(&EVERY_SCOPE).await,
            Tenant::logging_statements(&EVERY_SCOPE).await,
        );
        tenants.push((count, one, other));
    }
    let applied = join_all(tenants.iter().map(async |(count, one, other)| {
        let (by_worker, by_requests) = tokio::join!(
            applied_to_waiting(one, *count, None),
            applied_to_waiting(other, *count, hour)
        );
        (*count, by_worker, by_requests)
    }));
    for (count, by_worker, by_requests) in applied.await {
        assert_eq!(by_requests, by_worker, "{count} attempts");
        assert_eq!((by_requests.transactions, by_requests.at_once), (count, 1));
    }
}
