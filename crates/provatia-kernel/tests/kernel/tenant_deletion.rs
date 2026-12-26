//! The deletion of a tenant from the command line, with everything the
//! kernel holds of it.

use std::collections::BTreeSet;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use provatia_kernel::configuration::DatabaseName;
use provatia_kernel::id::TenantId;
use provatia_service_testing::{output, wait_for_locks};
use provatia_test_cat_engine::TestCatEngine;
use reqwest::StatusCode;
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgPool};

use crate::support::adaptive::{
    CAT_ENGINE_VARIABLES, adaptive_attempt_of, adaptive_section, presented,
};
use crate::support::documents::{PDF, item_package};
use crate::support::operations::EVERY_SCOPE;
use crate::support::{
    BACKENDS, Backend, CandidateAttempt, Installation, OperatorClient, Tenant, TenantClient,
    hold_after_insertion, image_source, kernel_month, server_process, waiting_for,
};

/// The declaration of the response of an upload interaction.
const FILE_RESPONSE: &str =
    r#"<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="file"/>"#;
/// The upload interaction a candidate answers with a file.
const UPLOAD: &str = r#"<qti-upload-interaction response-identifier="RESPONSE">
  <qti-prompt>Upload your report on Mars.</qti-prompt>
</qti-upload-interaction>"#;

/// Adds rows of the tenant `$1` to every table its requests leave empty, and
/// more rows than one transaction deletes to a table of each kind. What is
/// queued is never due.
const FILLED: [&str; 20] = [
    "INSERT INTO deliveries (tenant_id, delivery_id, test_id, test_version, title, review_policy, state,
                             end_waits_for_answers, answers_final_when_chosen, time_warning_minutes)
     SELECT tenant_id, gen_random_uuid(), test_id, test_version, title, 'none', 'closed',
            end_waits_for_answers, answers_final_when_chosen, time_warning_minutes
     FROM (SELECT * FROM deliveries WHERE tenant_id = $1 LIMIT 1) one, generate_series(1, 25)",
    "INSERT INTO attempts (tenant_id, attempt_id, delivery_id, candidate, preview, state, position_change,
                           awaiting_stage, test_session, timers, breaks_granted, pinned_rescoring,
                           scored_rescoring)
     SELECT tenant_id, gen_random_uuid(), delivery_id, 'candidate', false, 'completed', 'ended', false,
            '{}', '{}', false, 0, 0
     FROM (SELECT * FROM deliveries WHERE tenant_id = $1 LIMIT 1) one, generate_series(1, 25)",
    "INSERT INTO attempt_deadlines (tenant_id, attempt_id, due_at)
     SELECT tenant_id, attempt_id, 'infinity' FROM attempts WHERE tenant_id = $1
     ON CONFLICT DO NOTHING",
    "INSERT INTO break_requests (tenant_id, attempt_id, save)
     SELECT tenant_id, attempt_id, 'break-1' FROM attempts WHERE tenant_id = $1",
    "INSERT INTO bulk_jobs (tenant_id, job_id, kind, preview, queued_at, claimed_until)
     VALUES ($1, gen_random_uuid(), 'rescoring', false, now(), 'infinity')",
    "INSERT INTO candidate_files (tenant_id, file_id, attempt_id, media_type, size)
     SELECT tenant_id, gen_random_uuid(), attempt_id, 'application/pdf', 5 FROM attempts WHERE tenant_id = $1",
    "INSERT INTO cat_engine_calls (tenant_id, call_id, operation, delivery_id, engine, credentials,
                                   engine_section, due_at)
     SELECT tenant_id, gen_random_uuid(), 'end_section', delivery_id, 'https://engine.example', '',
            's1', 'infinity' FROM deliveries WHERE tenant_id = $1",
    "INSERT INTO content_references (tenant_id, content_id, root_id, path)
     SELECT tenant_id, content_id, root_id, path FROM content_versions WHERE tenant_id = $1",
    "INSERT INTO delivery_ends (tenant_id, delivery_id, due_at)
     SELECT tenant_id, delivery_id, 'infinity' FROM deliveries WHERE tenant_id = $1",
    "INSERT INTO delivery_replacements
         (tenant_id, delivery_id, rescoring, content_id, version, annulled, with_test)
     SELECT tenant_id, delivery_id, 1, test_id, test_version, false, false FROM deliveries
     WHERE tenant_id = $1",
    "INSERT INTO event_reads (tenant_id, credential_id, sequence)
     SELECT tenant_id, credential_id, 0 FROM api_credentials WHERE tenant_id = $1",
    "INSERT INTO events (tenant_id, type, actor, resource_type, state, preview)
     SELECT $1, 'candidate.erased', 'kernel', 'candidate', '{}', false FROM generate_series(1, 250)",
    "INSERT INTO idempotency_keys (tenant_id, key, request_hash, resource_id)
     SELECT $1, 'key-' || n, '', gen_random_uuid() FROM generate_series(1, 250) n",
    "INSERT INTO item_modules (tenant_id, item_id, item_version, module, primary_path, primary_wait_seconds)
     SELECT tenant_id, content_id, version, 'module', 'modules/graph.js', 0
     FROM content_versions WHERE tenant_id = $1",
    "INSERT INTO item_sessions (tenant_id, attempt_id, plan_index, session, revision, interaction_states)
     SELECT tenant_id, attempt_id, 0, '{}', 0, '{}' FROM attempts WHERE tenant_id = $1",
    "INSERT INTO parts (tenant_id, root_id, path, bytes)
     SELECT tenant_id, root_id, path, '' FROM root_paths WHERE tenant_id = $1",
    "INSERT INTO results (tenant_id, result_id, attempt_id, delivery_id, candidate, preview, status, revision, completed_at)
     SELECT tenant_id, attempt_id, attempt_id, delivery_id, candidate, preview, 'final', 1, now()
     FROM attempts WHERE tenant_id = $1",
    "INSERT INTO result_revisions (tenant_id, result_id, revision, reason, status, content, items, created_at)
     SELECT tenant_id, result_id, 1, 'completion', 'final', '{}', '[]', completed_at FROM results WHERE tenant_id = $1",
    "INSERT INTO test_version_documents (tenant_id, test_id, test_version, content_id, content_version, path)
     SELECT tenant_id, content_id, version, content_id, version, 'test.xml' FROM content_versions WHERE tenant_id = $1",
    "INSERT INTO topics (tenant_id, topic_id, topic, key)
     VALUES ($1, gen_random_uuid(), 'Ratios', 'ratios')",
];

/// The tables of `database` that hold rows of tenants, with how many rows of
/// `tenant` each holds, read as the test server's user, whom row-level
/// security does not limit.
async fn rows_of(database: &PgPool, tenant: &str) -> Vec<(String, i64)> {
    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT held.relname::text FROM pg_attribute key
         JOIN pg_class held ON held.oid = key.attrelid
         WHERE key.attname = 'tenant_id' AND held.relkind = 'r'
           AND held.relnamespace = 'public'::regnamespace
         ORDER BY held.relname",
    )
    .fetch_all(database)
    .await
    .expect("the tables are listed");
    let mut rows = Vec::new();
    for table in tables {
        // The name comes from the catalogue of the test's own database.
        let count = sqlx::query_scalar(AssertSqlSafe(format!(
            "SELECT count(*) FROM {table} WHERE tenant_id = $1"
        )))
        .bind(uuid(tenant))
        .fetch_one(database)
        .await
        .expect("the rows are counted");
        rows.push((table, count));
    }
    rows
}

/// Those of `rows` that are not 0.
fn held(rows: &[(String, i64)]) -> Vec<(&str, i64)> {
    rows.iter()
        .filter(|(_, count)| *count > 0)
        .map(|(table, count)| (table.as_str(), *count))
        .collect()
}

fn uuid(tenant: &str) -> uuid::Uuid {
    tenant
        .parse::<TenantId>()
        .expect("a tenant identifier")
        .uuid()
}

/// The records of the log `tenant delete` prints, run on `installation` with
/// `options` besides the tenant.
fn deleted(installation: &Installation, tenant: &str, options: &[&str]) -> Vec<Value> {
    let arguments = [&["tenant", "delete", "--tenant", tenant], options].concat();
    installation
        .run_with_stores(&arguments)
        .lines()
        .map(|line| serde_json::from_str(line).expect("a log record is JSON"))
        .collect()
}

/// Uploads a file as the response of the item of `attempt`, and ends the
/// attempt.
async fn upload_and_end(attempt: &CandidateAttempt) {
    let uploaded = attempt
        .upload(
            "I1",
            ("upload-1", 0),
            ("report.pdf", "application/pdf"),
            PDF.to_vec(),
        )
        .await;
    assert_eq!(uploaded.status, StatusCode::OK, "{}", uploaded.text());
    let ended = attempt.end().await;
    assert_eq!(ended.status, StatusCode::OK, "{}", ended.text());
}

/// A tenant with an attempt completed in a closed delivery, with a file.
async fn tenant_with_a_file(backend: Backend) -> CandidateAttempt {
    let tenant = Tenant::on_backend(backend, &EVERY_SCOPE).await;
    let attempt = CandidateAttempt::start_of(tenant, &item_package(FILE_RESPONSE, UPLOAD)).await;
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    upload_and_end(&attempt).await;
    let closed = attempt
        .tenant
        .client
        .close_delivery(&attempt.delivery, None)
        .await;
    assert_eq!(closed.status, StatusCode::OK, "{}", closed.text());
    attempt
}

/// kernel/access#Tenant deleted
#[tokio::test]
async fn a_deleted_tenant_leaves_no_row_and_no_object_and_another_tenant_as_it_was() {
    for backend in BACKENDS {
        let attempt = tenant_with_a_file(backend).await;
        let tenant = &attempt.tenant;
        let id = tenant.client.tenant().to_owned();
        let other = tenant.other_tenant(&EVERY_SCOPE).await;
        other.deliver_planets().await;
        let database = tenant.database();
        let other_rows = rows_of(&database, other.tenant()).await;
        let objects = tenant.stored_objects().await;
        let (own, others): (Vec<_>, Vec<_>) =
            objects.into_iter().partition(|object| object.contains(&id));
        assert!(
            own.iter().any(|object| object.contains("/files/")),
            "{own:?}"
        );

        let records = deleted(tenant.installation(), &id, &[]);

        assert_eq!(
            held(&rows_of(&database, &id).await),
            [("deleted_tenants", 1)],
            "{backend:?}"
        );
        assert_eq!(tenant.stored_objects().await, others, "{backend:?}");
        assert_eq!(rows_of(&database, other.tenant()).await, other_rows);
        let refused = tenant.client.get("/v1/content").await;
        assert_eq!(
            (refused.status, refused.code()),
            (StatusCode::UNAUTHORIZED, json!("unauthenticated"))
        );
        let last = records.last().expect("the deletion is logged");
        assert_eq!(
            (
                &last["message"],
                &last["tenant"],
                &last["deliveries"],
                &last["attempts"],
                &last["objects"]
            ),
            (
                &json!("a tenant was deleted"),
                &json!(id),
                &json!(1),
                &json!(1),
                &json!(own.len())
            )
        );
        let log = json!(records).to_string();
        assert!(!log.contains("Example School"), "{log}");
    }
}

/// kernel/access#Tenant with an open delivery deleted all the same
///
/// Every table that holds rows of tenants holds some of this one, so that a
/// table the deletion forgets fails it.
#[tokio::test]
async fn a_tenant_with_rows_in_every_table_is_deleted_though_in_use() {
    let engine = TestCatEngine::start().await;
    let pool = ["Q1", "Q2", "Q3"];
    let sections = [adaptive_section("S1", engine.url().as_str(), &pool)];
    let tenant = Tenant::with_variables(&EVERY_SCOPE, &CAT_ENGINE_VARIABLES).await;
    let attempt = adaptive_attempt_of(tenant, &[&engine], &sections, None).await;
    presented(&attempt, None).await;
    let tenant = &attempt.tenant;
    tenant.client.deliver_planets().await;
    let id = tenant.client.tenant().to_owned();
    let database = tenant.database();
    for statement in FILLED {
        sqlx::query(statement)
            .bind(uuid(&id))
            .execute(&database)
            .await
            .unwrap_or_else(|error| panic!("{statement}: {error}"));
    }
    let empty: BTreeSet<String> = rows_of(&database, &id)
        .await
        .into_iter()
        .filter(|(_, count)| *count == 0)
        .map(|(table, _)| table)
        .collect();
    assert_eq!(empty, BTreeSet::from(["deleted_tenants".to_owned()]));

    deleted(tenant.installation(), &id, &["--even-if-open"]);

    assert_eq!(
        held(&rows_of(&database, &id).await),
        [("deleted_tenants", 1)]
    );
}

/// kernel/access#Tenant with an open delivery
#[tokio::test]
async fn a_tenant_with_an_open_delivery_is_not_deleted() {
    let tenant = Tenant::new(&EVERY_SCOPE).await;
    tenant.client.deliver_planets().await;
    let id = tenant.client.tenant();
    let before = rows_of(&tenant.database(), id).await;

    let refusal = tenant
        .installation()
        .run_refused(&["tenant", "delete", "--tenant", id]);

    assert!(refusal.contains("open deliveries: 1"), "{refusal}");
    assert_eq!(rows_of(&tenant.database(), id).await, before);
    assert_eq!(
        tenant.client.get("/v1/content").await.status,
        StatusCode::OK
    );
}

/// kernel/access#Delivery created as its tenant is deleted
///
/// The creation waits once its row stands, before its transaction ends.
#[tokio::test]
async fn a_tenant_whose_delivery_is_being_created_is_not_deleted() {
    let tenant = Tenant::new(&EVERY_SCOPE).await;
    let (_, delivery) = tenant.client.deliver_planets().await;
    let closed = tenant.client.close_delivery(&delivery, None).await;
    let test = closed.json()["test"].clone();
    let database = tenant.database();
    let held = hold_after_insertion(&database, "deliveries").await;
    let mut deletion =
        tenant
            .installation()
            .command(&["tenant", "delete", "--tenant", tenant.client.tenant()]);
    let body = json!({ "test": test, "test_version": 1 });
    let (created, refused) = tokio::join!(
        tenant.client.post_json("/v1/deliveries", &body, None),
        async {
            wait_for_locks(&database, 1).await;
            let deletion = tokio::task::spawn_blocking(move || output(&mut deletion));
            wait_for_locks(&database, 2).await;
            held.rollback().await.expect("the creation goes on");
            deletion
                .await
                .expect("the command is waited for")
                .expect("the command runs")
        }
    );
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.text());
    let refusal = String::from_utf8_lossy(&refused.stderr);
    assert!(refusal.contains("open deliveries: 1"), "{refusal}");
    assert_eq!(
        tenant.client.get("/v1/content").await.status,
        StatusCode::OK
    );
}

/// kernel/access#Deletion interrupted
/// kernel/access#Deletion given again
///
/// The deletion is stopped by a right taken from the kernel's role once the
/// attempts are gone and a delivery is still open.
#[tokio::test]
async fn an_interrupted_deletion_is_completed_by_the_command_given_again() {
    let attempt = tenant_with_a_file(Backend::Filesystem).await;
    let tenant = &attempt.tenant;
    let id = tenant.client.tenant();
    let database = tenant.database();
    tenant.client.deliver_planets().await;
    sqlx::query("REVOKE DELETE ON deliveries FROM provatia_tenant")
        .execute(&database)
        .await
        .expect("the right is taken");
    let command = ["tenant", "delete", "--tenant", id, "--even-if-open"];
    let failure = tenant.installation().run_failing(&command);
    assert!(failure.contains("give the command again"), "{failure}");
    let rows = rows_of(&database, id).await;
    let left = held(&rows);
    assert!(
        left.iter().all(|(table, _)| *table != "attempts")
            && left.iter().any(|(table, _)| *table == "deliveries"),
        "{left:?}"
    );
    let operator = tenant.operator().await;
    let path = format!("/v1/tenants/{id}");
    assert_eq!(operator.get(&path).await.json()["state"], "deleting");
    for change in ["suspension", "reinstatement"] {
        let refused = operator
            .post_json(&format!("{path}/{change}"), &json!({}), None)
            .await;
        assert_eq!(
            (refused.status, refused.code()),
            (StatusCode::CONFLICT, json!("tenant_deleting")),
            "{change}"
        );
    }
    let month = kernel_month(&database).await;
    let refused = operator.get(&format!("{path}/usage?month={month}")).await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::CONFLICT, json!("tenant_deleting"))
    );

    sqlx::query("GRANT DELETE ON deliveries TO provatia_tenant")
        .execute(&database)
        .await
        .expect("the right is given back");
    deleted(tenant.installation(), id, &[]);
    assert_eq!(
        held(&rows_of(&database, id).await),
        [("deleted_tenants", 1)]
    );
    assert_eq!(tenant.stored_objects().await, Vec::<String>::new());
    assert_eq!(deleted(tenant.installation(), id, &[]), Vec::<Value>::new());
}

/// kernel/access#Row written during the deletion
///
/// The tenant is deleted even if in use, since a deletion that asks whether it
/// is waits for the request before it begins.
#[tokio::test]
async fn a_row_committed_once_its_table_was_gone_through_is_deleted_too() {
    let installation = Installation::new().await;
    let id = installation.create_tenant(&DatabaseName::main());
    let database = installation.pool(&DatabaseName::main());
    let mut request = database.begin().await.expect("the transaction opens");
    sqlx::query(
        "INSERT INTO topics (tenant_id, topic_id, topic, key) VALUES ($1, $1, 'Mars', 'mars')",
    )
    .bind(uuid(&id))
    .execute(&mut *request)
    .await
    .expect("a topic is stored");
    let holder = server_process(&mut request).await;

    let tenant = id.clone();
    let deleting = tokio::task::spawn_blocking(move || {
        deleted(&installation, &tenant, &["--even-if-open"]);
        installation
    });
    waiting_for(&database, holder, &AtomicBool::new(false))
        .await
        .expect("the deletion waits for the request");
    request.commit().await.expect("the request commits");
    let _installation = deleting.await.expect("the tenant is deleted");

    assert_eq!(
        held(&rows_of(&database, &id).await),
        [("deleted_tenants", 1)]
    );
}

/// kernel/access#Object written during the deletion
#[tokio::test]
async fn an_object_written_for_a_deleted_tenant_is_collected_and_an_unknown_tenants_is_not() {
    for backend in BACKENDS {
        let installation = Installation::on_backend(backend).await;
        let id = installation.create_tenant(&DatabaseName::main());
        deleted(&installation, &id, &[]);
        let unknown = TenantId::generate();
        let kept = format!("tenants/{unknown}/uploads/{}", uuid::Uuid::now_v7());
        for key in [
            &format!("tenants/{id}/uploads/{}", uuid::Uuid::now_v7()),
            &kept,
        ] {
            installation.store_object(key, b"%PDF").await;
        }

        let collected = installation
            .collect(installation.object_store_now().await + Duration::from_secs(1))
            .await;

        assert_eq!(collected.objects, 1);
        assert_eq!(installation.stored_objects().await, [kept]);
    }
}

/// kernel/access#Tenant deleted
///
/// An instance that placed the tenant before its deletion, and never read
/// its asset key, answers its asset URL as one of no delivery.
#[tokio::test]
async fn an_asset_url_of_a_deleted_tenant_is_not_found() {
    let attempt = CandidateAttempt::start_with(Tenant::new(&EVERY_SCOPE).await).await;
    let view = attempt.view().await;
    let url = image_source(view["markup"].as_str().expect("the item has markup"));
    let tenant = &attempt.tenant;
    let server = tenant.serve_again().await;
    let other = TenantClient::new(server.url(), tenant.client.credential().to_owned()).await;
    assert_eq!(other.get("/v1/content").await.status, StatusCode::OK);
    deleted(
        tenant.installation(),
        tenant.client.tenant(),
        &["--even-if-open"],
    );
    let refused = other.api.load(url).await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::NOT_FOUND, json!("not_found"))
    );
}

/// kernel/access#Tenant deleted
///
/// The instance placed the tenant before its deletion.
#[tokio::test]
async fn the_credentials_of_a_deleted_tenant_are_not_found() {
    let installation = Installation::new().await;
    let server = installation.serve().await;
    let operator = OperatorClient::new(server.url()).await;
    let tenant = operator.create_tenant("Northfield", "main").await;
    let id = tenant["id"].as_str().expect("the tenant has an identifier");
    operator.issue_credential(id, &["content:read"]).await;
    let path = format!("/v1/tenants/{id}/credentials");
    assert_eq!(operator.get(&path).await.status, StatusCode::OK);
    deleted(&installation, id, &[]);

    let listed = operator.get(&path).await;
    let scopes = json!({ "scopes": ["content:read"] });
    let issued = operator.post_json(&path, &scopes, None).await;
    for refused in [listed, issued] {
        assert_eq!(
            (refused.status, refused.code()),
            (StatusCode::NOT_FOUND, json!("not_found"))
        );
    }
}
