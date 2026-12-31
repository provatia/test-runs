//! Erasing a candidate: the candidate's attempts stop being retrievable at
//! once, and a bulk job removes their data while other candidates' stays,
//! after which nothing derived from the candidate's identifier or from the
//! attempts' PNP documents stays.

use reqwest::StatusCode;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::AssertSqlSafe;
use uuid::Uuid;

use crate::files::upload_package;
use crate::support::{
    BACKENDS, CANDIDATE, CandidateAttempt, SCOPES, Tenant, TenantClient, attempt_uuid, poll,
};

/// The candidate whose data stays when [`CANDIDATE`] is erased.
const OTHER_CANDIDATE: &str = "candidate-9b21";

/// The physical environment [`PNP_DOCUMENT`] describes.
const ENVIRONMENT: &str = "A room without fluorescent lighting";

/// A PNP document of [`CANDIDATE`], whose description of the environment
/// the candidate needs, [`ENVIRONMENT`], is free text.
const PNP_DOCUMENT: &str = "<access-for-all-pnp xmlns=\"http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0\"><environment><description>A room without fluorescent lighting</description></environment></access-for-all-pnp>";

/// The scopes of a client that also follows the event log.
fn observing() -> Vec<&'static str> {
    SCOPES.into_iter().chain(["events:read"]).collect()
}

/// Asks to erase `candidate`, with the idempotency key `key` when given,
/// and returns the identifier of the erasure accepted.
async fn erase(client: &TenantClient, candidate: &str, key: Option<&str>) -> String {
    let erased = client
        .post_json("/v1/erasures", &json!({ "candidate": candidate }), key)
        .await;
    assert_eq!(erased.status, StatusCode::ACCEPTED, "{}", erased.text());
    let id = erased.json()["id"]
        .as_str()
        .expect("the answer identifies the erasure")
        .to_owned();
    assert!(id.starts_with("ers_"), "{id}");
    id
}

/// Completes `attempt`, an attempt of the planets test, after answering its
/// first item.
async fn complete(attempt: &CandidateAttempt<&TenantClient>) {
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    let saved = attempt.save("I1", "save-1", 0, "ChoiceB").await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
    let ended = attempt.end().await;
    assert_eq!(ended.status, StatusCode::OK, "{}", ended.text());
}

/// The tables that hold a row of the attempts
/// `attempts`, and `bulk_jobs` while it holds a job.
async fn tables_holding(tenant: &Tenant, attempts: &[Uuid]) -> Vec<String> {
    let database = tenant.database();
    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT table_name::text FROM information_schema.columns
         JOIN information_schema.tables USING (table_schema, table_name)
         WHERE column_name = 'attempt_id' AND table_type = 'BASE TABLE'
         ORDER BY table_name",
    )
    .fetch_all(&database)
    .await
    .expect("the tables of attempts are listed");
    let of_attempts = tables
        .iter()
        .map(|table| (table.as_str(), "attempt_id = ANY ($1)"));
    let mut holding = Vec::new();
    for (table, condition) in of_attempts.chain([("bulk_jobs", "$1 IS NOT NULL")]) {
        // The table's name is one of the kernel's, never a value.
        let holds: bool = sqlx::query_scalar(AssertSqlSafe(format!(
            "SELECT EXISTS (SELECT FROM {table} WHERE {condition})"
        )))
        .bind(attempts)
        .fetch_one(&database)
        .await
        .expect("the rows are looked for");
        if holds {
            holding.push(table.to_owned());
        }
    }
    holding
}

/// Uploads a file as the response to the first item of `attempt`, an
/// attempt of a test of uploads, and returns its identifier.
async fn upload(attempt: &CandidateAttempt<&TenantClient>) -> String {
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    let uploaded = attempt
        .upload(
            "I1",
            ("upload-1", 0),
            ("mars.txt", "text/plain"),
            b"Mars is red.".to_vec(),
        )
        .await;
    assert_eq!(uploaded.status, StatusCode::OK, "{}", uploaded.text());
    uploaded.json()["responses"]["RESPONSE"]["base"]["file"]["id"]
        .as_str()
        .expect("the file has an identifier")
        .to_owned()
}

/// Asserts that no request retrieves the attempt `attempt`, its trail, or
/// its result, or issues a candidate session token for it.
async fn assert_not_retrievable(client: &TenantClient, attempt: &str) {
    for path in [
        format!("/v1/attempts/{attempt}"),
        format!("/v1/attempts/{attempt}/trail"),
        format!("/v1/attempts/{attempt}/result"),
    ] {
        let refused = client.get(&path).await;
        assert_eq!(
            (refused.status, refused.code()),
            (StatusCode::NOT_FOUND, json!("not_found")),
            "{path}"
        );
    }
    let issued = client.issue_token(attempt).await;
    assert_eq!(issued.status, StatusCode::NOT_FOUND);
}

/// kernel/attempts#Erasure request
#[tokio::test]
async fn an_erased_candidates_attempts_files_and_results_are_not_retrievable_and_others_stay() {
    let tenant = Tenant::new(&observing()).await;
    let client = &tenant.client;
    let mut deliveries = Vec::new();
    for _ in 0..2 {
        deliveries.push(client.deliver_planets().await.1);
    }
    let uploads = upload_package(None);
    deliveries.push(client.deliver(&uploads).await.1);

    let completed = CandidateAttempt::start_through(client, &deliveries[0], CANDIDATE).await;
    complete(&completed).await;
    let open = CandidateAttempt::start_through(client, &deliveries[1], CANDIDATE).await;
    let uploading = CandidateAttempt::start_through(client, &deliveries[2], CANDIDATE).await;
    let file = upload(&uploading).await;
    let other = CandidateAttempt::start_through(client, &deliveries[0], OTHER_CANDIDATE).await;
    complete(&other).await;
    let other_result = client
        .get(&format!("/v1/attempts/{}/result", other.id))
        .await
        .json();
    let objects_before = tenant.stored_objects().await;
    let erased = [&completed, &open, &uploading];
    let ids = erased.map(|attempt| attempt_uuid(&attempt.id));
    assert_eq!(
        tables_holding(&tenant, &ids).await,
        [
            "attempt_plans",
            "attempt_trail",
            "attempts",
            "candidate_files",
            "candidate_session_tokens",
            "heard_attempts",
            "item_sessions",
            "results"
        ]
    );

    erase(client, CANDIDATE, None).await;

    for attempt in erased {
        assert_not_retrievable(client, &attempt.id).await;
    }
    let download = client.get(&format!("/v1/files/{file}")).await;
    assert_eq!(download.status, StatusCode::NOT_FOUND);
    let state = format!("/v1/attempts/{}/state", open.id);
    assert_eq!(
        open.get(&state, &open.token).await.status,
        StatusCode::UNAUTHORIZED,
        "the candidate's tokens no longer hold"
    );
    let listed = client
        .get(&format!("/v1/deliveries/{}/attempts", deliveries[0]))
        .await
        .json();
    assert_eq!(
        listed["data"]
            .as_array()
            .expect("a page of attempts")
            .iter()
            .map(|attempt| attempt["id"].clone())
            .collect::<Vec<_>>(),
        [json!(other.id)]
    );

    let holding = poll(async || tables_holding(&tenant, &ids).await, Vec::is_empty).await;
    assert!(
        holding.is_empty(),
        "the bulk job removes every row of the attempts, and ends: {holding:?}"
    );
    let objects_after = tenant.stored_objects().await;
    let removed_objects: Vec<&String> = objects_before
        .iter()
        .filter(|object| !objects_after.contains(object))
        .collect();
    assert_eq!(removed_objects.len(), 1, "{removed_objects:?}");
    assert!(removed_objects[0].ends_with(&file), "{removed_objects:?}");
    assert_eq!(
        client
            .get(&format!("/v1/attempts/{}/result", other.id))
            .await
            .json(),
        other_result,
        "the other candidate's result is unchanged"
    );
}

/// kernel/events#After erasure
/// kernel/events#Erasure event
#[tokio::test]
async fn erasure_keeps_earlier_events_and_records_one_listing_the_attempts() {
    let tenant = Tenant::new(&observing()).await;
    let client = &tenant.client;
    let first = client.deliver_planets().await.1;
    let second = client.deliver_planets().await.1;
    let (one, _) = client.start_attempt(&first, CANDIDATE).await;
    let (two, _) = client.start_attempt(&second, CANDIDATE).await;
    let erasure_id = erase(client, CANDIDATE, None).await;

    let events = client
        .events("attempt.started,candidate.erased", |events| {
            events.len() == 3
        })
        .await;
    let started: Vec<&Value> = events[..2]
        .iter()
        .map(|event| &event["resource"]["id"])
        .collect();
    assert_eq!(started, [&json!(one), &json!(two)], "earlier events stay");
    let erasure = &events[2];
    assert_eq!(
        (
            &erasure["type"],
            &erasure["resource"],
            &erasure["state"],
            &erasure["actor"]["kind"]
        ),
        (
            &json!("candidate.erased"),
            &json!({ "type": "candidate" }),
            &json!({ "erasure": erasure_id, "attempts": [one, two] }),
            &json!("credential")
        )
    );
    assert!(
        !erasure.to_string().contains(CANDIDATE),
        "the event holds no candidate identifier"
    );
    for attempt in [&one, &two] {
        assert_eq!(
            client.get(&format!("/v1/attempts/{attempt}")).await.status,
            StatusCode::NOT_FOUND
        );
    }
}

/// services/api-conventions#Repeat after the resource was erased
#[tokio::test]
async fn a_start_repeated_after_its_candidate_was_erased_is_not_found_until_the_data_is_removed() {
    let tenant = Tenant::new(&observing()).await;
    let client = &tenant.client;
    let (_, delivery) = client.deliver_planets().await;
    let started = client
        .post_attempt(&delivery, CANDIDATE, Some("start-7f3a"))
        .await;
    assert_eq!(started.status, StatusCode::CREATED);
    let attempt = started.json()["attempt"]["id"]
        .as_str()
        .map(attempt_uuid)
        .expect("the attempt has an identifier");
    // The removal deletes the attempt's plan, so it waits for this
    // transaction, and the repeat below comes before the data is removed.
    let mut held = tenant
        .database()
        .begin()
        .await
        .expect("a transaction begins");
    sqlx::query("SELECT FROM attempt_plans WHERE attempt_id = $1 FOR UPDATE")
        .bind(attempt)
        .execute(&mut *held)
        .await
        .expect("the plan is locked");
    let erasure = erase(client, CANDIDATE, Some("erase-7f3a")).await;
    assert_eq!(
        erase(client, CANDIDATE, Some("erase-7f3a")).await,
        erasure,
        "a repeat answers the same erasure"
    );
    let repeated = client
        .post_attempt(&delivery, CANDIDATE, Some("start-7f3a"))
        .await;
    assert_eq!(
        (repeated.status, repeated.code()),
        (StatusCode::NOT_FOUND, json!("not_found"))
    );
    assert_eq!(
        client
            .get(&format!("/v1/deliveries/{delivery}/attempts"))
            .await
            .json()["data"],
        json!([]),
        "the repeat starts no attempt"
    );
    held.commit().await.expect("the transaction commits");
    client.removals(1).await;
    let forgotten = client
        .post_attempt(&delivery, CANDIDATE, Some("start-7f3a"))
        .await;
    assert_eq!(
        forgotten.status,
        StatusCode::CREATED,
        "once the data is removed, the key is forgotten and the start is new"
    );
}

/// kernel/attempts#Erasure completed
#[tokio::test]
async fn an_erasure_records_when_its_attempts_data_is_removed() {
    let tenant = Tenant::new(&observing()).await;
    let client = &tenant.client;
    let first = client.deliver_planets().await.1;
    let second = client.deliver_planets().await.1;
    let (one, _) = client.start_attempt(&first, CANDIDATE).await;
    let (two, _) = client.start_attempt(&second, CANDIDATE).await;
    let erasure = erase(client, CANDIDATE, None).await;

    let events = client
        .events("candidate.erased,candidate.removed", |events| {
            events.len() == 2
        })
        .await;
    let removal = &events[1];
    assert_eq!(
        (
            &removal["type"],
            &removal["resource"],
            &removal["state"],
            &removal["actor"]["kind"],
            &removal["preview"]
        ),
        (
            &json!("candidate.removed"),
            &json!({ "type": "candidate" }),
            &json!({ "erasure": erasure, "attempts": [one, two] }),
            &json!("kernel"),
            &json!(false)
        ),
        "it follows the erasure's acceptance and names the erasure"
    );
    let ids = [attempt_uuid(&one), attempt_uuid(&two)];
    let holding = tables_holding(&tenant, &ids).await;
    assert!(
        holding.is_empty(),
        "the attempts' data is removed when it is recorded: {holding:?}"
    );
}

/// kernel/attempts#Erasure while the directory of the files is not mounted
#[tokio::test]
async fn an_erasure_is_not_recorded_before_the_directory_of_the_files_is_mounted() {
    let tenant = Tenant::new(&observing()).await;
    let client = &tenant.client;
    let (_, delivery) = client.deliver(&upload_package(None)).await;
    let attempt = CandidateAttempt::start_through(client, &delivery, CANDIDATE).await;
    upload(&attempt).await;
    let files = async || {
        let mut stored = tenant.stored_objects().await;
        stored.retain(|object| object.contains("/files/"));
        stored
    };
    assert_eq!(files().await.len(), 1);
    let unmounted = tenant.installation().unmount_object_store();

    erase(client, CANDIDATE, None).await;
    let database = tenant.database();
    let failures = async || {
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM bulk_jobs WHERE processing_failures > 0")
            .fetch_one(&database)
            .await
            .expect("the failures are counted")
    };
    let failed = poll(failures, |failed| *failed > 0).await;
    let recorded = client.events("candidate.removed", |_| true).await;

    unmounted.mount();
    assert_eq!((failed, recorded.len()), (1, 0));
    client.removals(1).await;
    assert_eq!(files().await, Vec::<String>::new());
    let tenants = tenant
        .installation()
        .object_store_directory()
        .join("tenants");
    let left = std::fs::read_dir(tenants)
        .expect("the tenants are listed")
        .map(|own| own.expect("the tenant's directory").path().join("attempts"));
    assert_eq!(left.filter(|attempts| attempts.exists()).count(), 0);
}

/// An erasure of a candidate who has no attempt is accepted, and recorded
/// as removed once its job has run.
#[tokio::test]
async fn an_erasure_of_a_candidate_without_attempts_ends_too() {
    let tenant = Tenant::new(&observing()).await;
    let erasure = erase(&tenant.client, CANDIDATE, None).await;
    let events = tenant.client.removals(1).await;
    assert_eq!(
        events[0]["state"],
        json!({ "erasure": erasure, "attempts": [] })
    );
}

/// An erasure whose attempts are all previews records both its events as
/// concerning previews.
#[tokio::test]
async fn an_erasure_of_preview_attempts_only_is_marked_as_preview() {
    let tenant = Tenant::new(&observing()).await;
    let client = &tenant.client;
    let (_, delivery) = client.deliver_planets().await;
    let previewed = client
        .post_json(
            &format!("/v1/deliveries/{delivery}/attempts"),
            &json!({ "candidate": CANDIDATE, "preview": true }),
            None,
        )
        .await;
    assert_eq!(
        previewed.status,
        StatusCode::CREATED,
        "{}",
        previewed.text()
    );
    erase(client, CANDIDATE, None).await;
    let events = client
        .events("candidate.erased,candidate.removed", |events| {
            events.len() == 2
        })
        .await;
    assert_eq!(
        events
            .iter()
            .map(|event| &event["preview"])
            .collect::<Vec<_>>(),
        [&json!(true), &json!(true)]
    );
}

/// kernel/attempts#Upload under way at an erasure
#[tokio::test]
async fn a_file_that_arrives_after_its_candidates_erasure_is_not_kept() {
    for backend in BACKENDS {
        let tenant = Tenant::on_backend(backend, &observing()).await;
        let client = &tenant.client;
        let (_, delivery) = client.deliver(&upload_package(None)).await;
        let attempt = CandidateAttempt::start_through(client, &delivery, CANDIDATE).await;
        attempt.view().await;
        let (save, named) = (("upload-1", 0), ("mars.txt", "text/plain"));
        let upload = attempt
            .begin_upload(&tenant.database(), "I1", save, named, b"Mars is ")
            .await;
        erase(client, CANDIDATE, None).await;
        client.removals(1).await;

        let answer = upload.finish(b"red.").await;
        assert!(answer.starts_with("HTTP/1.1 404 "), "{answer}");
        let objects = tenant.stored_objects().await;
        assert!(
            !objects.iter().any(|object| object.contains("/files/")),
            "{backend:?}: {objects:?}"
        );
    }
}

/// kernel/attempts#Nothing of the candidate left
#[tokio::test]
async fn nothing_derived_from_an_erased_candidates_identifier_stays() {
    let tenant = Tenant::new(&observing()).await;
    let client = &tenant.client;
    let uploads = upload_package(None);
    let (_, delivery) = client.deliver(&uploads).await;
    let started = client
        .post_attempt(&delivery, CANDIDATE, Some("start-7f3a"))
        .await;
    assert_eq!(started.status, StatusCode::CREATED, "{}", started.text());
    let attempt = CandidateAttempt {
        tenant: client,
        delivery: delivery.clone(),
        id: started.json()["attempt"]["id"]
            .as_str()
            .expect("the attempt has an identifier")
            .to_owned(),
        token: started.json()["candidate_session_token"]["token"]
            .as_str()
            .expect("the attempt has a candidate session token")
            .to_owned(),
    };
    let other = client
        .post_attempt(&delivery, OTHER_CANDIDATE, Some("start-9b21"))
        .await;
    assert_eq!(other.status, StatusCode::CREATED, "{}", other.text());
    let (_, accommodated) = client.deliver_planets().await;
    let body = json!({ "candidate": CANDIDATE, "pnp_document": PNP_DOCUMENT });
    let with_pnp = client
        .post_attempt_with(&accommodated, &body, Some("start-pnp-7f3a"))
        .await;
    assert_eq!(with_pnp.status, StatusCode::CREATED, "{}", with_pnp.text());
    let hashes: Vec<Vec<u8>> = sqlx::query_scalar(
        "SELECT request_hash FROM idempotency_keys WHERE key IN ('start-7f3a', 'start-9b21')
         ORDER BY key",
    )
    .fetch_all(&tenant.database())
    .await
    .expect("the keys are read");
    assert_eq!(
        hashes[0], hashes[1],
        "two starts that differ only in their candidate have one fingerprint"
    );
    let file = upload(&attempt).await;
    let attempt = attempt.id;
    let tenant_id = client.tenant().to_owned();
    let orphan = format!("tenants/{tenant_id}/attempts/{attempt}/files/fil_orphaned-upload");
    tenant.store_object(&orphan, b"Mars is red.").await;

    let erasure = erase(client, CANDIDATE, Some("erase-7f3a")).await;
    client.removals(1).await;

    let digest = base16ct::lower::encode_string(&Sha256::digest(CANDIDATE.as_bytes()));
    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT c.relname::text FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace
         WHERE n.nspname = 'public' AND c.relkind = 'r'
         ORDER BY c.relname",
    )
    .fetch_all(&tenant.database())
    .await
    .expect("the tables are listed");
    assert!(tables.contains(&"attempts".to_owned()), "{tables:?}");
    for table in &tables {
        // The name comes from the catalogue of the test's own database.
        let holding: i64 = sqlx::query_scalar(AssertSqlSafe(format!(
            r#"SELECT count(*) FROM "{table}" row
               WHERE strpos(row::text, $1) > 0 OR strpos(row::text, $2) > 0
                   OR strpos(row::text, $3) > 0"#
        )))
        .bind(CANDIDATE)
        .bind(&digest)
        .bind(ENVIRONMENT)
        .fetch_one(&tenant.database())
        .await
        .expect("the table is read");
        assert_eq!(
            holding, 0,
            "{table} holds the candidate, its digest, or the PNP document"
        );
    }
    let keys: Vec<String> = sqlx::query_scalar("SELECT key FROM idempotency_keys ORDER BY key")
        .fetch_all(&tenant.database())
        .await
        .expect("the keys are read");
    assert_eq!(
        keys,
        ["start-9b21"],
        "the keys of the erasure and of the candidate's starts are forgotten"
    );
    let objects = tenant.stored_objects().await;
    assert!(
        !objects.iter().any(|object| object.contains(&attempt)),
        "{objects:?} hold the file {file} or the orphaned upload"
    );
    assert_ne!(
        erase(client, CANDIDATE, Some("erase-7f3a")).await,
        erasure,
        "a key forgotten starts a new erasure"
    );
}

/// A start that repeats an idempotency key with another candidate is
/// refused, as one with another body is, though its fingerprint leaves the
/// candidate out.
///
/// services/api-conventions#Key reused with a different body
#[tokio::test]
async fn a_start_repeating_a_key_for_another_candidate_is_refused() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let (_, delivery) = client.deliver_planets().await;
    let started = client
        .post_attempt(&delivery, CANDIDATE, Some("start-7f3a"))
        .await;
    assert_eq!(started.status, StatusCode::CREATED);
    let refused = client
        .post_attempt(&delivery, OTHER_CANDIDATE, Some("start-7f3a"))
        .await;
    assert_eq!(
        (refused.status, refused.code()),
        (
            StatusCode::UNPROCESSABLE_ENTITY,
            json!("idempotency_key_reused")
        )
    );
    let listed = client
        .get(&format!("/v1/deliveries/{delivery}/attempts"))
        .await
        .json();
    assert_eq!(
        listed["data"].as_array().map(Vec::len),
        Some(1),
        "the refused start starts nothing: {listed}"
    );
}
