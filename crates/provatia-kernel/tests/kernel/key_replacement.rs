//! The key CAT engine credentials are sealed under: another refused, one
//! replaced by another while the kernel serves, and one lost.

use std::process::{Child, Stdio};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use provatia_kernel::configuration::{
    ALLOW_INSECURE_CAT_ENGINES, CAT_CREDENTIAL_KEY, DatabaseName, LISTEN_ADDRESS,
    SECOND_CAT_CREDENTIAL_KEY,
};
use provatia_service::sealing::{KEY_BYTES, SealingKey};
use provatia_service_testing::output;
use provatia_test_cat_engine::{Injection, Operation, TestCatEngine};
use reqwest::StatusCode;
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgConnection, PgPool};
use time::OffsetDateTime;

use crate::support::adaptive::{
    adaptive_delivery, adaptive_section, answer_and_move, due_now, engine_credentials, presented,
    scopes,
};
use crate::support::{
    CANDIDATE, CandidateAttempt, Installation, KernelProcess, TenantClient, eu2, intervene, poll,
};

/// The bytes of the key that is replaced, and of the one that takes its
/// place, each a byte repeated.
const OLD: u8 = 0x0f;
const NEW: u8 = 0xa0;
/// The tables whose rows hold sealed credentials.
const TABLES: [&str; 2] = ["delivery_cat_engines", "cat_engine_calls"];
/// The items of the adaptive section.
const POOL: [&str; 2] = ["Q1", "Q2"];

/// The variables of a kernel that calls the test CAT engine, and seals under
/// the first of `keys` and reads the second, if there is one.
fn variables(keys: &[u8]) -> Vec<(&'static str, String)> {
    [CAT_CREDENTIAL_KEY, SECOND_CAT_CREDENTIAL_KEY]
        .into_iter()
        .zip(keys.iter().map(|key| BASE64.encode([*key; KEY_BYTES])))
        .chain([(ALLOW_INSECURE_CAT_ENGINES, "true".to_owned())])
        .collect()
}

async fn kernel(installation: &Installation, keys: &[u8]) -> KernelProcess {
    let variables = variables(keys);
    let variables: Vec<(&str, &str)> = variables
        .iter()
        .map(|(name, value)| (*name, value.as_str()))
        .collect();
    installation.spawn(&variables).await
}

async fn client(kernel: &KernelProcess, credential: &str) -> TenantClient {
    TenantClient::new(&kernel.url, credential.to_owned()).await
}

/// `provatia-kernel replace-key` running on `installation`, with [`NEW`] in
/// the place of [`OLD`].
fn replace_key(installation: &Installation) -> Child {
    installation
        .command(&["replace-key"])
        .envs(variables(&[NEW, OLD]))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the command starts")
}

/// What `command` prints, which succeeds.
fn printed(command: Child) -> String {
    let output = command.wait_with_output().expect("the command ends");
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{error}");
    String::from_utf8(output.stdout).expect("the command prints text")
}

/// What the command prints that sealed `count` credentials again.
fn sealed_again(count: u32) -> String {
    format!("sealed again: {count}\nleft under the second key: 0\n")
}

/// How many of the sealed credentials of `table` in `database` begin with
/// the identifier of the key `key`.
async fn count_under(database: &PgPool, table: &str, key: u8) -> i64 {
    // The table's name is one of TABLES, never a value.
    sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT count(*) FROM {table} WHERE substring(credentials FROM 1 FOR 8) = $1"
    )))
    .bind(SealingKey::new([key; KEY_BYTES]).id().as_slice())
    .fetch_one(database)
    .await
    .expect("the credentials are counted")
}

/// Whether, within the time of [`poll`], `count` credentials of deliveries
/// are left under [`OLD`] in `database`.
async fn left_once(database: &PgPool, count: i64) -> bool {
    poll(
        async || count_under(database, TABLES[0], OLD).await,
        |left| *left == count,
    )
    .await
        == count
}

/// Returns once the command has looked twice for the transactions that read
/// the old credentials.
async fn waits_for_readers(database: &PgPool) {
    let last_look = async || -> Option<OffsetDateTime> {
        sqlx::query_scalar(
            "SELECT max(query_start) FROM pg_stat_activity
             WHERE datname = current_database() AND query LIKE 'SELECT DISTINCT virtualtransaction%'",
        )
        .fetch_one(database)
        .await
        .expect("the activity of the server")
    };
    let first = poll(&last_look, Option::is_some).await;
    assert!(poll(&last_look, |look| *look > first).await > first);
}

/// Queues an End Section of the first adaptive section `connection` reads,
/// which no worker claims within the hour, with `credentials`, as read from
/// its delivery.
async fn queue_end_section(connection: &mut PgConnection, credentials: &[u8]) {
    sqlx::query(
        "INSERT INTO cat_engine_calls (tenant_id, call_id, operation, delivery_id, engine,
                                       credentials, engine_section, due_at)
         SELECT tenant_id, gen_random_uuid(), 'end_section', delivery_id, engine,
                $1, engine_section, $2 + interval '1 hour'
         FROM adaptive_sections ORDER BY delivery_id LIMIT 1",
    )
    .bind(credentials)
    .bind(OffsetDateTime::now_utc())
    .execute(connection)
    .await
    .expect("the call is queued");
}

/// The sealed credentials of the first delivery `connection` reads.
async fn sealed_credentials(connection: &mut PgConnection) -> Vec<u8> {
    sqlx::query_scalar("SELECT credentials FROM delivery_cat_engines ORDER BY delivery_id LIMIT 1")
        .fetch_one(connection)
        .await
        .expect("the credentials are read")
}

/// services/secrets#Key replaced during an adaptive attempt
#[tokio::test]
async fn an_adaptive_attempt_goes_on_under_the_key_that_took_the_place_of_another() {
    let engine = TestCatEngine::start().await;
    let installation = Installation::with_databases(&[DatabaseName::main(), eu2()]).await;
    let old = kernel(&installation, &[OLD, NEW]).await;
    let sections = [adaptive_section("S1", engine.url().as_str(), &POOL)];
    let mut attempts = Vec::new();
    for database in [DatabaseName::main(), eu2()] {
        let tenant = installation.create_tenant(&database);
        let credential = installation.issue_credential(&tenant, &scopes());
        let through = client(&old, &credential).await;
        let delivery = adaptive_delivery(&through, &[&engine], &sections).await;
        let attempt = CandidateAttempt::start_through(&through, &delivery, CANDIDATE).await;
        assert_eq!(presented(&attempt, None).await["position"], "Q1");
        let (id, token) = (attempt.id.clone(), attempt.token.clone());
        let pool = installation.pool(&database);
        let mut connection = pool.acquire().await.expect("a connection");
        let sealed = sealed_credentials(&mut connection).await;
        queue_end_section(&mut connection, &sealed).await;
        drop(connection);
        attempts.push((pool, credential, (delivery, id, token)));
    }

    assert_eq!(printed(replace_key(&installation)), sealed_again(4));
    drop(old);

    let new = kernel(&installation, &[NEW]).await;
    for (database, credential, (delivery, id, token)) in attempts {
        for table in TABLES {
            assert_eq!(count_under(&database, table, OLD).await, 0, "{table}");
            assert_eq!(count_under(&database, table, NEW).await, 1, "{table}");
        }
        let through = client(&new, &credential).await;
        let attempt = CandidateAttempt {
            tenant: &through,
            delivery,
            id,
            token,
        };
        answer_and_move(&attempt, "Q1").await;
        assert_eq!(presented(&attempt, Some("Q1")).await["position"], "Q2");
    }
}

/// An installation with two deliveries of an adaptive test on `engine`, whose
/// credentials are sealed under [`OLD`], and its database.
async fn sealed_under_the_old_key(engine: &TestCatEngine) -> (Installation, PgPool) {
    let installation = Installation::new().await;
    let kernel = kernel(&installation, &[OLD]).await;
    let through = client(&kernel, &installation.credential(&scopes())).await;
    let sections = [adaptive_section("S1", engine.url().as_str(), &POOL)];
    for _ in 0..2 {
        adaptive_delivery(&through, &[engine], &sections).await;
    }
    let database = installation.pool(&DatabaseName::main());
    (installation, database)
}

/// services/secrets#Replacement interrupted
#[tokio::test]
async fn a_replacement_that_is_killed_goes_on_with_what_is_left() {
    let engine = TestCatEngine::start().await;
    let (installation, database) = sealed_under_the_old_key(&engine).await;
    let mut held = database.begin().await.expect("a transaction");
    sqlx::query("SELECT FROM delivery_cat_engines LIMIT 1 FOR UPDATE")
        .execute(&mut *held)
        .await
        .expect("a delivery is held");

    let mut command = replace_key(&installation);
    assert!(left_once(&database, 1).await, "the other is sealed again");
    command.kill().expect("the command is killed");
    command.wait().expect("the command ends");
    held.rollback().await.expect("the delivery is let go");

    for count in [1, 0] {
        assert_eq!(printed(replace_key(&installation)), sealed_again(count));
    }
}

/// A request that read the credentials of a delivery before they were sealed
/// again queues a call with them after.
#[tokio::test]
async fn a_replacement_seals_the_call_of_a_transaction_that_read_the_old_credentials() {
    let engine = TestCatEngine::start().await;
    let (installation, database) = sealed_under_the_old_key(&engine).await;
    let mut request = database.begin().await.expect("a transaction");
    let read = sealed_credentials(&mut request).await;

    let command = replace_key(&installation);
    assert!(left_once(&database, 0).await, "both are sealed again");
    queue_end_section(&mut request, &read).await;
    waits_for_readers(&database).await;
    request.commit().await.expect("the request ends");

    assert_eq!(printed(command), sealed_again(3));
    assert_eq!(count_under(&database, TABLES[1], OLD).await, 0);
}

/// A worker that sent Create Session before the replacement, and learns after
/// it that the attempt no longer waits, queues the End Session of what it
/// created.
#[tokio::test]
async fn a_call_queued_by_a_worker_that_read_the_old_credentials_is_sealed_under_the_new_key() {
    let engine = TestCatEngine::start().await;
    let installation = Installation::new().await;
    let database = installation.pool(&DatabaseName::main());
    let credential = installation.credential(&scopes());
    let sections = [adaptive_section("S1", engine.url().as_str(), &POOL)];
    let old = kernel(&installation, &[OLD]).await;
    let through = client(&old, &credential).await;
    let delivery = adaptive_delivery(&through, &[&engine], &sections).await;
    drop(old);
    let new = kernel(&installation, &[NEW, OLD]).await;
    let through = client(&new, &credential).await;
    engine.hold(Operation::CreateSession);
    engine.hold(Operation::EndSession);
    let attempt = CandidateAttempt::start_through(&through, &delivery, CANDIDATE).await;
    let created = engine.received_until(Operation::CreateSession, 1).await;
    assert_eq!(created.len(), 1);

    let terminated = intervene(&through, &attempt.id, "termination", None).await;
    assert_eq!(terminated.status, StatusCode::OK, "{}", terminated.text());
    assert_eq!(printed(replace_key(&installation)), sealed_again(1));
    engine.release(Operation::CreateSession);

    let ended = engine.received_until(Operation::EndSession, 1).await;
    assert_eq!(ended.len(), 1);
    assert_eq!(count_under(&database, TABLES[1], OLD).await, 0);
    assert_eq!(count_under(&database, TABLES[1], NEW).await, 1);
    engine.release(Operation::EndSession);
}

/// What `provatia-kernel` with `arguments` says as it refuses `keys` for
/// `installation`, in words that hold none of them.
fn refused(installation: &Installation, arguments: &[&str], keys: &[u8]) -> String {
    let mut command = installation.command(arguments);
    command
        .envs(variables(keys))
        .env(LISTEN_ADDRESS, "127.0.0.1:0");
    let refused = output(&mut command).expect("the command ends");
    let error = String::from_utf8(refused.stderr).expect("the command prints text");
    assert_eq!(refused.status.code(), Some(2), "{arguments:?}: {error}");
    for key in keys {
        assert!(
            !error.contains(&BASE64.encode([*key; KEY_BYTES])),
            "{error}"
        );
    }
    error
}

/// services/secrets#Another key
/// services/secrets#Second key taken away too soon
#[tokio::test]
async fn a_kernel_refuses_another_key_until_every_credential_is_sealed_under_it() {
    let engine = TestCatEngine::start().await;
    let (installation, _) = sealed_under_the_old_key(&engine).await;
    let another = 0x33;
    for (arguments, keys) in [
        (["serve"], [NEW].as_slice()),
        (["serve"], &[NEW, another]),
        (["replace-key"], &[NEW, another]),
    ] {
        let error = refused(&installation, &arguments, keys);
        assert!(
            error.contains(
                "sealed under another key than the one PROVATIA_CAT_CREDENTIAL_KEY holds; give that key there"
            ),
            "{error}"
        );
    }

    assert_eq!(printed(replace_key(&installation)), sealed_again(2));
    kernel(&installation, &[NEW]).await;
    refused(&installation, &["serve"], &[OLD]);
}

/// kernel/operations#Key left out of the configuration
#[tokio::test]
async fn a_kernel_without_a_key_is_refused_while_a_section_on_an_engine_has_not_ended() {
    let engine = TestCatEngine::start().await;
    let installation = Installation::new().await;
    let sealing = kernel(&installation, &[OLD]).await;
    let through = client(&sealing, &installation.credential(&scopes())).await;
    let sections = [adaptive_section("S1", engine.url().as_str(), &POOL)];
    let delivery = adaptive_delivery(&through, &[&engine], &sections).await;

    let error = refused(&installation, &["serve"], &[]);
    assert!(
        error.contains("PROVATIA_CAT_CREDENTIAL_KEY is not set"),
        "{error}"
    );

    let closed = through.close_delivery(&delivery, None).await;
    assert_eq!(closed.status, StatusCode::OK, "{}", closed.text());
    calls_ended(&installation.pool(&DatabaseName::main())).await;
    assert_eq!(engine.received_for(Operation::EndSection).len(), 1);
    drop(sealing);
    kernel(&installation, &[]).await;
}

/// Returns once no call to a CAT engine is queued in `database`, each sent or
/// given up.
async fn calls_ended(database: &PgPool) {
    let left = poll(
        async || -> i64 {
            sqlx::query_scalar("SELECT count(*) FROM cat_engine_calls")
                .fetch_one(database)
                .await
                .expect("the calls are counted")
        },
        |left| *left == 0,
    )
    .await;
    assert_eq!(left, 0, "each call is sent or given up");
}

/// A kernel with a delivery on `engine`, which refuses every End Section from
/// then on, and what reaches the two.
async fn with_an_engine_that_ends_no_section(
    engine: &TestCatEngine,
) -> (Installation, KernelProcess, TenantClient, String) {
    let installation = Installation::new().await;
    let sealing = kernel(&installation, &[OLD]).await;
    let through = client(&sealing, &installation.credential(&scopes())).await;
    let sections = [adaptive_section("S1", engine.url().as_str(), &POOL)];
    let delivery = adaptive_delivery(&through, &[engine], &sections).await;
    engine.inject_always(
        Operation::EndSection,
        Injection::Status(StatusCode::SERVICE_UNAVAILABLE),
    );
    (installation, sealing, through, delivery)
}

/// kernel/operations#Key left out of the configuration
#[tokio::test]
async fn a_deleted_delivery_needs_the_key_until_its_section_has_ended_but_no_credentials_anew() {
    let engine = TestCatEngine::start().await;
    let (installation, sealing, through, delivery) =
        with_an_engine_that_ends_no_section(&engine).await;
    let database = installation.pool(&DatabaseName::main());
    let mut held = database.begin().await.expect("a transaction");
    sqlx::query("SELECT FROM delivery_cat_engines FOR UPDATE")
        .execute(&mut *held)
        .await
        .expect("the removal is held up");

    let deleted = through.delete(&format!("/v1/deliveries/{delivery}")).await;
    assert!(deleted.status.is_success(), "{}", deleted.text());
    engine.received_until(Operation::EndSection, 1).await;
    assert_eq!(
        replace_lost_key(&installation),
        recorded(0),
        "no client can give a deleted delivery credentials"
    );

    held.rollback().await.expect("the removal goes on");
    assert!(left_once(&database, 0).await, "the delivery is removed");
    drop(sealing);
    let error = refused(&installation, &["serve"], &[]);
    assert!(
        error.contains("PROVATIA_CAT_CREDENTIAL_KEY is not set"),
        "{error}"
    );
}

/// kernel/operations#Kernel that goes on under another key
#[tokio::test]
async fn a_lost_key_names_an_engine_that_has_yet_to_end_the_section_of_a_closed_delivery() {
    let engine = TestCatEngine::start().await;
    let (installation, sealing, through, delivery) =
        with_an_engine_that_ends_no_section(&engine).await;
    let closed = through.close_delivery(&delivery, None).await;
    assert_eq!(closed.status, StatusCode::OK, "{}", closed.text());
    engine.received_until(Operation::EndSection, 1).await;
    drop(sealing);

    let printed = replace_lost_key(&installation);
    assert!(printed.starts_with(&recorded(1)), "{printed}");
}

/// What `provatia-kernel replace-lost-key` prints on `installation`, given
/// [`NEW`] in the place of [`OLD`], which is lost.
fn replace_lost_key(installation: &Installation) -> String {
    let mut command = installation.command(&["replace-lost-key"]);
    let replaced = output(command.envs(variables(&[NEW]))).expect("the command ends");
    let error = String::from_utf8_lossy(&replaced.stderr);
    assert!(replaced.status.success(), "{error}");
    String::from_utf8(replaced.stdout).expect("the command prints text")
}

/// The first line that the command prints, and how it counts `engines`.
fn recorded(engines: usize) -> String {
    format!("recorded\nCAT engines that need their credentials anew: {engines}\n")
}

/// kernel/operations#Kernel that goes on under another key
#[tokio::test]
async fn an_attempt_goes_on_under_another_key_once_its_engine_has_its_credentials_anew() {
    let engine = TestCatEngine::start().await;
    let installation = Installation::new().await;
    let tenant = installation.create_tenant(&DatabaseName::main());
    let credential = installation.issue_credential(&tenant, &scopes());
    let old = kernel(&installation, &[OLD]).await;
    let through = client(&old, &credential).await;
    let sections = [adaptive_section("S1", engine.url().as_str(), &POOL)];
    let ended = adaptive_delivery(&through, &[&engine], &sections).await;
    let closed = through.close_delivery(&ended, None).await;
    assert_eq!(closed.status, StatusCode::OK, "{}", closed.text());
    let database = installation.pool(&DatabaseName::main());
    calls_ended(&database).await;
    let delivery = adaptive_delivery(&through, &[&engine], &sections).await;
    let attempt = CandidateAttempt::start_through(&through, &delivery, CANDIDATE).await;
    assert_eq!(presented(&attempt, None).await["position"], "Q1");
    let (id, token) = (attempt.id.clone(), attempt.token.clone());
    drop(old);

    let printed = replace_lost_key(&installation);
    let named = printed
        .strip_prefix(&recorded(1))
        .unwrap_or_else(|| panic!("one engine is counted: {printed}"));
    let named: Value = serde_json::from_str(named).expect("the engine is one JSON object");
    let reference = engine.url().as_str();
    assert_eq!(
        named,
        json!({ "tenant": tenant, "delivery": delivery, "engine": reference })
    );

    let new = kernel(&installation, &[NEW]).await;
    let through = client(&new, &credential).await;
    let attempt = CandidateAttempt {
        tenant: &through,
        delivery: delivery.clone(),
        id,
        token,
    };
    answer_and_move(&attempt, "Q1").await;
    let failures = poll(
        async || -> i32 {
            sqlx::query_scalar("SELECT max(processing_failures) FROM cat_engine_calls")
                .fetch_one(&database)
                .await
                .expect("the call is read")
        },
        |failures| *failures > 0,
    )
    .await;
    assert!(failures > 0, "the call waits for the credentials");
    let given = through
        .merge_patch(
            &format!("/v1/deliveries/{delivery}"),
            &json!({ "cat_engine_credentials": [engine_credentials(reference, &engine)] }),
        )
        .await;
    assert_eq!(given.status, StatusCode::OK, "{}", given.text());
    assert_eq!(presented(&attempt, Some("Q1")).await["position"], "Q2");
    assert_eq!(replace_lost_key(&installation), recorded(0));
}

/// kernel/adaptive-delivery#Ending call sealed under a lost key
#[tokio::test]
async fn an_ending_call_sealed_under_a_lost_key_is_given_up_and_logged() {
    let engine = TestCatEngine::start().await;
    let installation = Installation::new().await;
    let credential = installation.credential(&scopes());
    let old = kernel(&installation, &[OLD]).await;
    let through = client(&old, &credential).await;
    let sections = [adaptive_section("S1", engine.url().as_str(), &POOL)];
    let delivery = adaptive_delivery(&through, &[&engine], &sections).await;
    drop(old);
    replace_lost_key(&installation);

    let mut new = kernel(&installation, &[NEW]).await;
    let through = client(&new, &credential).await;
    let closed = through.close_delivery(&delivery, None).await;
    assert_eq!(closed.status, StatusCode::OK, "{}", closed.text());
    let database = installation.pool(&DatabaseName::main());
    // The first failure was 10 minutes ago, as the clock would have it.
    let moved_back = poll(
        async || {
            sqlx::query(
                "UPDATE cat_engine_calls SET first_failed_at = first_failed_at - interval '10 minutes'
                 WHERE failures > 0 AND claimed_until IS NULL",
            )
            .execute(&database)
            .await
            .expect("the call is moved back")
            .rows_affected()
        },
        |calls| *calls == 1,
    )
    .await;
    assert_eq!(moved_back, 1, "the call has failed");
    due_now(&database).await;
    calls_ended(&database).await;

    let errors: Vec<Value> = new
        .stop()
        .await
        .iter()
        .map(|line| serde_json::from_str(line).expect("each line is a JSON record"))
        .filter(|record: &Value| record["level"] == "error")
        .collect();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(
        (&errors[0]["engine"], &errors[0]["call"]),
        (&json!(engine.url().as_str()), &json!("End Section"))
    );
    assert_eq!(engine.received_for(Operation::EndSection).len(), 0);
}
