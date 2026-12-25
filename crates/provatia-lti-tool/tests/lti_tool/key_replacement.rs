//! The key the tool's secrets are sealed under: what it keeps from who
//! reads or writes the database without it, its replacement by another
//! while the tool serves, and its loss.

use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

use provatia_lti_tool::configuration::{self, SECOND_SECRET_KEY, SECRET_KEY as FIRST};
use provatia_lti_tool::id::RegistrationId;
use provatia_lti_tool::registrations;
use provatia_lti_tool::signing_keys::{self, ParsedKeys, SigningKeyError};
use provatia_lti_tool_testing::{Installation, SECOND_CLIENT_ID, SECRET_KEY as OLD, secret_keys};
use provatia_service::sealing::{OpenError, SealingKey, SealingKeys};
use provatia_service_testing::{http_client_builder, output, output_with_input};
use reqwest::StatusCode;
use reqwest::redirect::Policy;
use sqlx::{PgPool, Postgres, Transaction};

use crate::registrations::{SCOPES, credential, kernel_granting};
use crate::support::{KERNEL, UNUSED_CREDENTIAL, rotate};

const EXECUTABLE: &str = env!("CARGO_BIN_EXE_provatia-lti-tool");
/// The key that takes the place of [`OLD`]: 32 bytes of 9.
const NEW: &str = "CQkJCQkJCQkJCQkJCQkJCQkJCQkJCQkJCQkJCQkJCQk=";
/// How long a test waits for the command to seal what is not held.
const DEADLINE: Duration = Duration::from_secs(30);

/// The key of [`NEW`].
fn new_key() -> SealingKey {
    SealingKey::new([9; 32])
}

/// The tool's executable with `arguments` on the database at `url`, with
/// every variable a command needs, and [`NEW`] in the place of [`OLD`].
pub(crate) fn replacing(url: &str, arguments: &[&str]) -> Command {
    let mut command = Command::new(EXECUTABLE);
    command
        .args(arguments)
        .env_clear()
        .env(configuration::DATABASE_URL, url)
        .env(configuration::PUBLIC_URL, "https://lti.example/")
        .env(configuration::KERNEL_URL, KERNEL)
        .env(configuration::PLAYER_DIRECTORY, env!("CARGO_MANIFEST_DIR"))
        .env(FIRST, NEW)
        .env(SECOND_SECRET_KEY, OLD);
    command
}

/// What `command` did.
pub(crate) fn run(mut command: Command) -> Output {
    output(&mut command).expect("the tool runs and exits")
}

/// What `output` printed, of a command that succeeded.
fn printed(output: &Output) -> String {
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{error}");
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// The status a login of the learning platform of `tool` is answered with,
/// as the client `client_id`.
async fn login(tool: &Installation, client_id: &str) -> StatusCode {
    let urls = &tool.configuration.public_urls;
    let mut login = urls.login.clone();
    login
        .query_pairs_mut()
        .append_pair("iss", &tool.platform.issuer())
        .append_pair("client_id", client_id)
        .append_pair("login_hint", "learner-1")
        .append_pair("target_link_uri", urls.launch.as_str());
    http_client_builder()
        .redirect(Policy::none())
        .build()
        .expect("the HTTP client builds")
        .get(login)
        .send()
        .await
        .expect("an answer")
        .status()
}

/// How many keys `tool` publishes.
async fn published(tool: &Installation) -> usize {
    let key_set: serde_json::Value = provatia_service_testing::http_client()
        .get(tool.configuration.public_urls.key_set.clone())
        .send()
        .await
        .expect("a response")
        .json()
        .await
        .expect("a key set");
    key_set["keys"].as_array().map_or(0, Vec::len)
}

/// How many of the tool's secrets are sealed under the first of `keys`.
async fn sealed_under(pool: &PgPool, keys: &SealingKeys) -> i64 {
    sqlx::query_scalar(
        "SELECT (SELECT count(*) FROM registrations
                 WHERE substring(api_credential FROM 1 FOR 8) = $1)
              + (SELECT count(*) FROM signing_keys
                 WHERE substring(private_key FROM 1 FOR 8) = $1)",
    )
    .bind(keys.first().id().as_slice())
    .fetch_one(pool)
    .await
    .expect("the secrets are counted")
}

/// Waits until one secret is left under [`OLD`].
async fn one_left(pool: &PgPool) {
    let started = Instant::now();
    while sealed_under(pool, &secret_keys()).await != 1 {
        assert!(started.elapsed() < DEADLINE, "the command seals the rest");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

/// Locks the signing keys, as another replacement does.
async fn hold_signing_keys(pool: &PgPool) -> Transaction<'static, Postgres> {
    let mut held = pool.begin().await.expect("a transaction");
    sqlx::query("SELECT FROM signing_keys FOR NO KEY UPDATE")
        .execute(&mut *held)
        .await
        .expect("the signing keys are held");
    held
}

/// The tool served with [`OLD`] to seal and [`NEW`] to read, with a
/// registration.
async fn sealed_under_the_old_key() -> (Installation, RegistrationId) {
    let ahead = [(SECOND_SECRET_KEY, NEW)];
    Installation::serve_executable(KERNEL, UNUSED_CREDENTIAL, EXECUTABLE, &ahead).await
}

/// services/secrets#Copy of the database
#[tokio::test]
async fn a_dump_of_the_database_holds_no_secret_in_clear() {
    let tool = Installation::start(KERNEL).await;
    tool.register_platform(UNUSED_CREDENTIAL).await;
    let pool = &tool.database.pool;
    let keys = signing_keys::list(pool, &secret_keys(), &ParsedKeys::default())
        .await
        .expect("the signing key");

    let dump = tool.database.test_database().dump().await;

    assert!(dump.contains(&tool.platform.issuer()), "{dump}");
    let (_, secret) = UNUSED_CREDENTIAL.rsplit_once('_').expect("a credential");
    // A line of the PEM's body, which its header does not give away.
    let line = keys[0].as_pem().lines().nth(1).expect("a line of base64");
    for secret in [secret, line] {
        let hexadecimal = base16ct::lower::encode_string(secret.as_bytes());
        assert!(!dump.contains(secret), "in clear");
        assert!(!dump.contains(&hexadecimal), "in hexadecimal");
    }
}

/// services/secrets#Secret moved to another row
#[tokio::test]
async fn a_secret_moved_to_another_row_or_tenant_does_not_open() {
    let tool = Installation::start(KERNEL).await;
    let first = tool.register_platform(&credential('1')).await;
    let second = tool.register_platform_again(&credential('2')).await;
    let pool = &tool.database.pool;
    assert_eq!(login(&tool, SECOND_CLIENT_ID).await, StatusCode::SEE_OTHER);

    sqlx::query(
        "UPDATE registrations SET api_credential =
             (SELECT api_credential FROM registrations WHERE client_id = 'provatia-tool')
         WHERE client_id = $1",
    )
    .bind(SECOND_CLIENT_ID)
    .execute(pool)
    .await
    .expect("the credential moved");
    let moved = registrations::load(pool, &secret_keys(), second).await;
    assert_unopened(moved);
    assert_eq!(
        login(&tool, SECOND_CLIENT_ID).await,
        StatusCode::INTERNAL_SERVER_ERROR
    );

    assert!(
        registrations::load(pool, &secret_keys(), first)
            .await
            .is_ok()
    );
    sqlx::query("UPDATE registrations SET tenant_id = 'ten_01m92pkxq2ebc9va3d6mefk9v5'")
        .execute(pool)
        .await
        .expect("the registration of another tenant");
    assert_unopened(registrations::load(pool, &secret_keys(), first).await);

    rotate(&tool).await;
    sqlx::query(
        "UPDATE signing_keys SET private_key =
             (SELECT private_key FROM signing_keys ORDER BY signing_key_id LIMIT 1)",
    )
    .execute(pool)
    .await
    .expect("the signing key moved");
    let moved = signing_keys::list(pool, &secret_keys(), &ParsedKeys::default()).await;
    assert!(
        matches!(moved, Err(SigningKeyError::Sealed(OpenError::Unopened))),
        "{moved:?}"
    );
}

/// Checks that the API credential of the registration `read` did not open.
fn assert_unopened<T>(read: Result<T, sqlx::Error>) {
    let Err(sqlx::Error::Decode(error)) = read else {
        panic!("a credential that opens");
    };
    assert_eq!(
        error.downcast_ref::<OpenError>(),
        Some(&OpenError::Unopened)
    );
}

/// services/secrets#Another key
#[tokio::test]
async fn a_command_given_another_key_is_refused_with_what_to_do() {
    let (tool, _) = sealed_under_the_old_key().await;
    let issuer = tool.platform.issuer();
    for arguments in [
        ["serve"].as_slice(),
        &["key", "rotate"],
        &["platform", "remove", "--issuer", &issuer],
    ] {
        let mut command = replacing(tool.database.url(), arguments);
        command.env_remove(SECOND_SECRET_KEY);
        let refused = run(command);
        let error = String::from_utf8_lossy(&refused.stderr);
        assert_eq!(refused.status.code(), Some(2), "{arguments:?}: {error}");
        assert!(
            error.contains(
                "sealed under another key than the one PROVATIA_LTI_SECRET_KEY holds; give that key there"
            ),
            "{error}"
        );
        assert!(!error.contains(NEW), "{error}");
    }
    assert_eq!(login(&tool, "provatia-tool").await, StatusCode::SEE_OTHER);
}

/// services/secrets#Key replaced while the LTI tool serves
#[tokio::test]
async fn a_key_is_replaced_while_an_instance_that_seals_under_the_old_one_serves() {
    let (tool, registration) = sealed_under_the_old_key().await;
    let pool = &tool.database.pool;
    // An instance or a command that is ahead seals under the new key.
    let mut second = registrations::load(pool, &secret_keys(), registration)
        .await
        .expect("the database answers")
        .expect("the registration");
    SECOND_CLIENT_ID.clone_into(&mut second.platform.client_id);
    registrations::insert(pool, &new_key().into(), &second)
        .await
        .expect("a second registration");
    printed(&run(replacing(tool.database.url(), &["key", "rotate"])));
    let served = async || {
        for client_id in ["provatia-tool", SECOND_CLIENT_ID] {
            assert_eq!(login(&tool, client_id).await, StatusCode::SEE_OTHER);
        }
        assert_eq!(published(&tool).await, 2);
    };
    served().await;
    assert_eq!(sealed_under(pool, &secret_keys()).await, 2);

    let held = hold_signing_keys(pool).await;
    let command = replacing(tool.database.url(), &["replace-key"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the command starts");
    one_left(pool).await;
    served().await;
    held.rollback().await.expect("the signing keys are let go");
    let output = command.wait_with_output().expect("the command ends");

    assert_eq!(
        printed(&output),
        "sealed again: 2\nleft under the second key: 0\n"
    );
    assert_eq!(sealed_under(pool, &secret_keys()).await, 0);
    assert_eq!(sealed_under(pool, &new_key().into()).await, 4);
    served().await;
}

/// services/secrets#Replacement interrupted
#[tokio::test]
async fn a_replacement_that_is_killed_leaves_every_secret_readable_and_goes_on() {
    let (tool, _) = sealed_under_the_old_key().await;
    let pool = &tool.database.pool;
    let held = hold_signing_keys(pool).await;
    let mut command = replacing(tool.database.url(), &["replace-key"])
        .stdout(Stdio::null())
        .spawn()
        .expect("the command starts");
    one_left(pool).await;
    command.kill().expect("the command is killed");
    command.wait().expect("the command ends");
    held.rollback().await.expect("the signing keys are let go");

    assert_eq!(login(&tool, "provatia-tool").await, StatusCode::SEE_OTHER);
    let again = [(); 2].map(|()| printed(&run(replacing(tool.database.url(), &["replace-key"]))));

    assert_eq!(
        again,
        [1, 0].map(|sealed| format!("sealed again: {sealed}\nleft under the second key: 0\n"))
    );
}

/// services/secrets#Second key taken away too soon
#[tokio::test]
async fn the_new_key_serves_alone_only_once_the_old_one_is_replaced() {
    let (mut tool, _) = sealed_under_the_old_key().await;
    tool.kill();
    let mut alone = replacing(tool.database.url(), &["serve"]);
    alone.env_remove(SECOND_SECRET_KEY);
    let refused = run(alone);
    let error = String::from_utf8_lossy(&refused.stderr);
    assert_eq!(refused.status.code(), Some(2), "{error}");
    assert!(error.contains(FIRST), "{error}");

    printed(&run(replacing(tool.database.url(), &["replace-key"])));
    tool.serve_again(EXECUTABLE, &[(FIRST, NEW)]).await;
    assert_eq!(login(&tool, "provatia-tool").await, StatusCode::SEE_OTHER);
}

#[tokio::test]
async fn a_replacement_without_the_key_to_replace_is_refused() {
    let tool = Installation::start(KERNEL).await;
    let refused = tool.run(EXECUTABLE, &["replace-key"]);
    let error = String::from_utf8_lossy(&refused.stderr);
    assert_eq!(refused.status.code(), Some(2), "{error}");
    assert!(
        error.contains("give the key to replace in PROVATIA_LTI_SECOND_SECRET_KEY"),
        "{error}"
    );
}

/// A value that names the key without opening under it, as one a disk
/// damaged, keeps no replacement from its end.
#[tokio::test]
async fn a_replacement_ends_beside_a_value_that_does_not_open() {
    let tool = Installation::start(KERNEL).await;
    tool.register_platform(UNUSED_CREDENTIAL).await;
    sqlx::raw_sql(
        "UPDATE registrations SET api_credential = substring(api_credential FROM 1 FOR 30);
         UPDATE signing_keys SET private_key = substring(private_key FROM 1 FOR 30)",
    )
    .execute(&tool.database.pool)
    .await
    .expect("the secrets are damaged");
    assert_eq!(
        printed(&run(replacing(tool.database.url(), &["replace-key"]))),
        "sealed again: 0\nleft under the second key: 2\nno key opens what is left\n"
    );
}

/// lti/operations#Tool that goes on under another key
#[tokio::test]
async fn a_tool_whose_key_is_lost_goes_on_under_another() {
    let (mut tool, _) = sealed_under_the_old_key().await;
    tool.kill();
    let alone = |arguments: &[&str]| {
        let mut command = replacing(tool.database.url(), arguments);
        command.env_remove(SECOND_SECRET_KEY);
        command
    };
    printed(&run(alone(&["replace-lost-key"])));
    let kernel = kernel_granting(&SCOPES).await;
    let mut update = alone(&[
        "platform",
        "update",
        "--issuer",
        &tool.platform.issuer(),
        "--api-credential",
    ]);
    update.env(configuration::KERNEL_URL, kernel.url().as_str());

    tool.serve_again(EXECUTABLE, &[(FIRST, NEW)]).await;
    assert_eq!(published(&tool).await, 1);
    assert_eq!(
        login(&tool, "provatia-tool").await,
        StatusCode::INTERNAL_SERVER_ERROR
    );
    let given = format!("{}\n", credential('2')).into_bytes();
    // Off the runtime, on which the kernel answers the command.
    let updated = tokio::task::spawn_blocking(move || output_with_input(&mut update, given))
        .await
        .expect("the command is waited for")
        .expect("the tool runs and exits");
    printed(&updated);
    assert_eq!(login(&tool, "provatia-tool").await, StatusCode::SEE_OTHER);
}
