//! Registering learning platforms with the tool's commands, changing their
//! registrations, and removing them.

use std::collections::HashSet;
use std::process::{Command, Output};

use provatia_kernel_client::DeliveryId;
use provatia_lti_tool::binding::Binding;
use provatia_lti_tool::configuration;
use provatia_lti_tool::id::RegistrationId;
use provatia_lti_tool::links::{self, Link};
use provatia_lti_tool::registrations::{self, IssuerRegistration, Registration};
use provatia_lti_tool_testing::{
    DEPLOYMENT_ID, Installation, SECRET_KEY, ToolDatabase, secret_keys,
};
use provatia_service_testing::{
    StandIn, http_client_builder, refuse_limited_deletions, rows_by_table,
};
use provatia_test_learning_platform::{Browser, LaunchRequest, Role};
use reqwest::StatusCode;
use reqwest::header::LOCATION;
use reqwest::redirect::Policy;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::support::{KERNEL, UNUSED_CREDENTIAL, command};

const ISSUER: &str = "https://platform.example";

/// The exit status of a command that refuses what it was given.
const REFUSED: i32 = 2;

/// An API credential of `ten_01m92pkxq2ebc9va3d6mefk9v4` ending in `digit`
/// repeated.
pub(crate) fn credential(digit: char) -> String {
    format!(
        "pvk_ten_01m92pkxq2ebc9va3d6mefk9v4_{}",
        String::from(digit).repeat(64)
    )
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// The JSON objects a command printed, each on a line.
pub(crate) fn printed(output: &Output) -> Vec<Value> {
    assert!(output.status.success(), "{output:?}");
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(|line| serde_json::from_str(line).expect("a JSON object on a line"))
        .collect()
}

/// Every scope a registration's API credential carries.
pub(crate) const SCOPES: [&str; 7] = [
    "content:read",
    "deliveries:read",
    "deliveries:write",
    "attempts:read",
    "attempts:write",
    "events:read",
    "results:read",
];

/// A stand-in kernel that returns any API credential it is sent, of the
/// tenant of [`credential`], with `scopes`.
pub(crate) async fn kernel_granting(scopes: &[&str]) -> StandIn {
    let credential = json!({
        "id": "crd_01m92pkxv0e2gsdxbq5m1vj0hw",
        "tenant": "ten_01m92pkxq2ebc9va3d6mefk9v4",
        "scopes": scopes,
        "expires_at": null,
    });
    StandIn::start(StatusCode::OK, "application/json", credential.to_string()).await
}

/// Runs `provatia-lti-tool platform` with `arguments` on `database`, as a
/// client of `kernel`, with `input` as a line of standard input, and no
/// variable but the database's and the kernel's URLs and the key.
async fn platform_of(
    kernel: &StandIn,
    database: &ToolDatabase,
    arguments: &[&str],
    input: &str,
) -> Output {
    platform_at(kernel.url().as_str(), database, arguments, input).await
}

/// [`platform_of`] the kernel at `kernel_url`.
async fn platform_at(
    kernel_url: &str,
    database: &ToolDatabase,
    arguments: &[&str],
    input: &str,
) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_provatia-lti-tool"));
    command
        .arg("platform")
        .args(arguments)
        .env_clear()
        .env(configuration::DATABASE_URL, database.url())
        .env(configuration::KERNEL_URL, kernel_url)
        .env(configuration::SECRET_KEY, SECRET_KEY);
    let input = format!("{input}\n").into_bytes();
    // Off the runtime, on which the kernel answers the command.
    tokio::task::spawn_blocking(move || {
        provatia_service_testing::output_with_input(&mut command, input)
    })
    .await
    .expect("the command is waited for")
    .expect("the tool runs and exits")
}

/// [`platform_of`] a kernel that grants every scope of [`SCOPES`].
async fn platform(database: &ToolDatabase, arguments: &[&str], input: &str) -> Output {
    platform_of(&kernel_granting(&SCOPES).await, database, arguments, input).await
}

/// The arguments of `platform register` for the client identifier
/// `client_id` and `deployments`.
fn registration<'a>(client_id: &'a str, deployments: &[&'a str]) -> Vec<&'a str> {
    let mut arguments = vec![
        "register",
        "--issuer",
        ISSUER,
        "--client-id",
        client_id,
        "--key-set-url",
        "https://platform.example/jwks",
        "--authorization-url",
        "https://platform.example/authorize",
        "--token-url",
        "https://platform.example/token",
    ];
    for deployment in deployments {
        arguments.extend(["--deployment-id", deployment]);
    }
    arguments
}

/// Runs `provatia-lti-tool platform register` on `database` for the client
/// identifier `client_id` and two deployments, with `credential` on standard
/// input.
async fn register(database: &ToolDatabase, client_id: &str, credential: &str) -> Output {
    register_deployments(
        database,
        client_id,
        &["deployment-1", "deployment-2"],
        credential,
    )
    .await
}

/// [`register`], for `deployments`.
async fn register_deployments(
    database: &ToolDatabase,
    client_id: &str,
    deployments: &[&str],
    credential: &str,
) -> Output {
    platform(database, &registration(client_id, deployments), credential).await
}

/// What the registrations of `issuer` on `database` are.
async fn found(database: &ToolDatabase, issuer: &str) -> IssuerRegistration {
    registrations::find_by_issuer(&database.pool, issuer, None)
        .await
        .expect("the database answers")
}

/// The identifier of the registration of [`ISSUER`] on `database`.
async fn stored_id(database: &ToolDatabase) -> RegistrationId {
    let IssuerRegistration::Registered(id) = found(database, ISSUER).await else {
        panic!("the registration");
    };
    id
}

/// The registration of [`ISSUER`] on `database`.
async fn stored(database: &ToolDatabase) -> Registration {
    registrations::load(&database.pool, &secret_keys(), stored_id(database).await)
        .await
        .expect("the database answers")
        .expect("the registration")
}

/// The deployments of the one registration on `database`, in order.
async fn deployments(database: &ToolDatabase) -> Vec<String> {
    sqlx::query_scalar("SELECT deployment_id FROM deployments ORDER BY deployment_id")
        .fetch_all(&database.pool)
        .await
        .expect("the deployments")
}

/// The rows of `table` on `database`.
async fn rows(database: &ToolDatabase, table: &str) -> i64 {
    // The table is one of the tool's, which the test names.
    sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT count(*) FROM {table}")))
        .fetch_one(&database.pool)
        .await
        .expect("the rows are counted")
}

/// A learner's launch of `link-1` from the test learning platform of
/// `tool`, from its deployment [`DEPLOYMENT_ID`], answered with the page's
/// status.
async fn launch(tool: &Installation) -> StatusCode {
    let request = LaunchRequest::of("learner-1", "link-1", Role::Learner);
    Browser::new()
        .open(tool.platform.launch_url(&request))
        .await
        .expect("a page")
        .status
}

/// lti/registrations#Registering a learning platform
#[tokio::test]
async fn a_registered_learning_platform_is_stored_and_its_logins_sent_to_its_authorisation() {
    let tool = Installation::start(KERNEL).await;
    let database = &tool.database;
    let output = register(database, "provatia-tool", &credential('1')).await;
    assert!(output.status.success(), "{output:?}");
    let mut login = tool.configuration.public_urls.login.clone();
    login
        .query_pairs_mut()
        .append_pair("iss", ISSUER)
        .append_pair("client_id", "provatia-tool")
        .append_pair("login_hint", "learner-1")
        .append_pair(
            "target_link_uri",
            tool.configuration.public_urls.launch.as_str(),
        );
    let answer = http_client_builder()
        .redirect(Policy::none())
        .build()
        .expect("the HTTP client builds")
        .get(login)
        .send()
        .await
        .expect("an answer");
    assert_eq!(answer.status(), StatusCode::SEE_OTHER);
    let location = answer
        .headers()
        .get(LOCATION)
        .and_then(|location| location.to_str().ok())
        .expect("a redirect");
    assert!(
        location.starts_with("https://platform.example/authorize?"),
        "{location}"
    );
    let registration = stored(database).await;
    let platform = &registration.platform;
    assert_eq!(platform.client_id, "provatia-tool");
    assert_eq!(
        deployments(database).await,
        ["deployment-1", "deployment-2"]
    );
    assert_eq!(
        platform.key_set_url.as_str(),
        "https://platform.example/jwks"
    );
    assert_eq!(
        platform.authorization_url.as_str(),
        "https://platform.example/authorize"
    );
    assert_eq!(
        platform.token_url.as_str(),
        "https://platform.example/token"
    );
    assert_eq!(registration.api_credential.secret(), credential('1'));
}

#[tokio::test]
async fn a_learning_platform_is_registered_once_for_an_issuer_and_client_identifier() {
    let database = ToolDatabase::create().await;
    assert!(
        register(&database, "provatia-tool", &credential('1'))
            .await
            .status
            .success()
    );
    let second = register(&database, "provatia-tool", &credential('2')).await;
    assert_eq!(second.status.code(), Some(REFUSED), "{second:?}");
    assert!(
        stderr(&second)
            .contains("a learning platform with this issuer and client identifier is registered"),
        "{second:?}"
    );
    let registration = stored(&database).await;
    assert_eq!(registration.api_credential.secret(), credential('1'));
}

#[tokio::test]
async fn a_deployment_named_twice_is_registered_once() {
    let database = ToolDatabase::create().await;
    let output = register_deployments(
        &database,
        "provatia-tool",
        &["deployment-1", "deployment-1"],
        &credential('0'),
    )
    .await;
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(deployments(&database).await, ["deployment-1"]);
}

/// lti/registrations#Credential without a scope the tool uses
#[tokio::test]
async fn a_registration_with_a_credential_lacking_a_scope_is_refused_naming_it() {
    let database = ToolDatabase::create().await;
    let kernel = kernel_granting(&SCOPES[..5]).await;

    let output = platform_of(
        &kernel,
        &database,
        &registration("provatia-tool", &["deployment-1"]),
        &credential('1'),
    )
    .await;

    assert_eq!(output.status.code(), Some(REFUSED), "{output:?}");
    assert!(
        stderr(&output).contains("the API credential lacks the scopes events:read, results:read"),
        "{output:?}"
    );
    assert_eq!(kernel.requests(), ["/v1/credential"]);
    assert_eq!(
        found(&database, ISSUER).await,
        IssuerRegistration::Unregistered
    );
}

/// lti/registrations#Credential without a scope the tool uses
#[tokio::test]
async fn a_change_to_a_credential_lacking_a_scope_is_refused_naming_it() {
    let database = ToolDatabase::create().await;
    assert!(
        register(&database, "provatia-tool", &credential('1'))
            .await
            .status
            .success()
    );
    let kernel = kernel_granting(&SCOPES[1..]).await;

    let output = platform_of(
        &kernel,
        &database,
        &["update", "--issuer", ISSUER, "--api-credential"],
        &credential('2'),
    )
    .await;

    assert_eq!(output.status.code(), Some(REFUSED), "{output:?}");
    assert!(
        stderr(&output).contains("the API credential lacks the scopes content:read"),
        "{output:?}"
    );
    let registration = stored(&database).await;
    assert_eq!(registration.api_credential.secret(), credential('1'));
}

/// lti/registrations#Credential of the assessment platform
#[tokio::test]
async fn a_credential_of_another_client_is_refused_naming_the_scopes_the_tool_does_not_use() {
    let database = ToolDatabase::create().await;
    let kernel =
        kernel_granting(&[&SCOPES[..], &["content:write", "results:score"]].concat()).await;
    let refusal = "provatia-lti-tool: this credential is another client's: it has the scopes \
                   content:write and results:score, which the LTI tool does not use. Issue one \
                   for the tool, in a tenant that holds no examinations.\n";

    let arguments = registration("provatia-tool", &["deployment-1"]);
    let output = platform_of(&kernel, &database, &arguments, &credential('1')).await;

    assert_eq!(output.status.code(), Some(REFUSED), "{output:?}");
    assert_eq!(stderr(&output), refusal);
    assert_eq!(
        found(&database, ISSUER).await,
        IssuerRegistration::Unregistered
    );
    let registered = register(&database, "provatia-tool", &credential('1')).await;
    assert!(registered.status.success(), "{registered:?}");

    let arguments = ["update", "--issuer", ISSUER, "--api-credential"];
    let output = platform_of(&kernel, &database, &arguments, &credential('2')).await;

    assert_eq!(output.status.code(), Some(REFUSED), "{output:?}");
    assert_eq!(stderr(&output), refusal);
    let registration = stored(&database).await;
    assert_eq!(registration.api_credential.secret(), credential('1'));
}

#[tokio::test]
async fn a_registration_without_a_credential_is_refused() {
    let database = ToolDatabase::create().await;
    let output = register(&database, "provatia-tool", "").await;
    assert_eq!(output.status.code(), Some(REFUSED), "{output:?}");
    assert!(
        stderr(&output).contains(
            "give the API credential of the learning platform's tenant on standard input"
        ),
        "{output:?}"
    );
    assert_eq!(
        found(&database, ISSUER).await,
        IssuerRegistration::Unregistered
    );
}

#[tokio::test]
async fn a_registration_with_text_that_is_not_an_api_credential_is_refused() {
    let database = ToolDatabase::create().await;
    let output = register(&database, "provatia-tool", "pvk_ten_secret").await;
    assert_eq!(output.status.code(), Some(REFUSED), "{output:?}");
    assert!(!stderr(&output).contains("pvk_ten_secret"), "{output:?}");
    assert_eq!(
        found(&database, ISSUER).await,
        IssuerRegistration::Unregistered
    );
}

#[tokio::test]
async fn a_login_without_a_client_identifier_finds_the_issuers_only_registration() {
    let database = ToolDatabase::create().await;
    assert!(
        register(&database, "first", &credential('1'))
            .await
            .status
            .success()
    );
    let registration = stored(&database).await;
    assert_eq!(registration.platform.client_id, "first");
    assert!(
        register(&database, "second", &credential('2'))
            .await
            .status
            .success()
    );
    assert_eq!(
        found(&database, ISSUER).await,
        IssuerRegistration::Ambiguous
    );
    assert_eq!(
        found(&database, "https://other.example").await,
        IssuerRegistration::Unregistered
    );
}

/// Binds a link in `deployment_id` of the only registration in `database`.
async fn bind_link(database: &ToolDatabase, deployment_id: &str) {
    let link = Link {
        registration_id: stored_id(database).await,
        deployment_id,
        resource_link_id: "link-1",
    };
    let binding = Binding {
        delivery: DeliveryId::from("dlv_01m92q79rwft48nwwxbdjt2j29".to_owned()),
        attempt_limit: None,
    };
    links::insert(&database.pool, &link, &binding, None)
        .await
        .expect("a binding");
}

/// lti/registrations#Registrations listed
#[tokio::test]
async fn the_registrations_are_listed_with_the_links_of_each_deployment_and_no_credential() {
    let database = ToolDatabase::create().await;
    for client_id in ["provatia-tool", "provatia-tool-2"] {
        let registered = register(&database, client_id, &credential('1')).await;
        assert!(registered.status.success(), "{registered:?}");
        if client_id == "provatia-tool" {
            bind_link(&database, "deployment-1").await;
        }
    }

    let output = platform(&database, &["list"], "").await;

    let registration = |number: u32, client_id: &str, links: [u32; 2]| {
        json!({
            "registration": number,
            "issuer": ISSUER,
            "client_id": client_id,
            "tenant": "ten_01m92pkxq2ebc9va3d6mefk9v4",
            "key_set_url": "https://platform.example/jwks",
            "authorization_url": "https://platform.example/authorize",
            "token_url": "https://platform.example/token",
            "token_audience": null,
            "deployments": [
                { "deployment_id": "deployment-1", "links": links[0] },
                { "deployment_id": "deployment-2", "links": links[1] },
            ],
        })
    };
    assert_eq!(
        printed(&output),
        [
            registration(1, "provatia-tool", [1, 0]),
            registration(2, "provatia-tool-2", [0, 0]),
        ]
    );
}

/// The first registration has more links, and more attempts, than are read
/// at a time. The kernel starts attempts, which this suite runs without.
///
/// lti/personal-data#Learning platform that leaves
#[tokio::test]
async fn an_export_holds_every_link_and_attempt_of_a_registration_and_none_of_another() {
    let tool = Installation::start(KERNEL).await;
    tool.register_platform(UNUSED_CREDENTIAL).await;
    tool.register_platform_again(UNUSED_CREDENTIAL).await;
    let issuer = tool.platform.issuer();
    // Of the first, `att_0001` was launched later through the second, and
    // `att_other` through the second alone.
    sqlx::raw_sql(
        "INSERT INTO deployments
             SELECT registration_id, 'deployment-2' FROM registrations;
         INSERT INTO links
                 (registration_id, deployment_id, resource_link_id, delivery_id, attempt_limit, bound_at)
             SELECT registration_id, deployment_id, 'link-' || to_char(number, 'FM0000'), 'dlv_1', 2,
                    '2026-12-07T10:00:00Z'
             FROM deployments, generate_series(1, 700) AS number WHERE registration_id = 1;
         INSERT INTO links (registration_id, deployment_id, resource_link_id, delivery_id)
             VALUES (2, 'deployment-1', 'link-other', 'dlv_1');
         INSERT INTO attempts (attempt_id, registration_id, delivery_id, subject, created_at)
             SELECT 'att_' || to_char(number, 'FM0000'), CASE number WHEN 1 THEN 2 ELSE 1 END, 'dlv_1',
                    'learner-' || number, '2026-12-07T10:00:00Z'
             FROM generate_series(1, 1400) AS number
             UNION ALL VALUES ('att_other', 2, 'dlv_1', 'learner-other', now());
         INSERT INTO attempt_line_items (attempt_id, line_item, registration_id, deployment_id)
             VALUES ('att_0001', 'https://platform.example/lineitems/1', 1, 'deployment-1'),
                    ('att_0001', 'https://platform.example/lineitems/2', 2, 'deployment-1'),
                    ('att_other', 'https://platform.example/lineitems/2', 2, 'deployment-1');",
    )
    .execute(&tool.database.pool)
    .await
    .expect("the links and attempts");
    // The database does so by itself at a time of its own, and may then read
    // the rows in another order.
    sqlx::raw_sql("ANALYZE attempts; ANALYZE attempt_line_items")
        .execute(&tool.database.pool)
        .await
        .expect("the statistics of the tables");

    let of_the_first = [
        "export",
        "--issuer",
        &issuer,
        "--client-id",
        "provatia-tool",
    ];
    let exported = printed(&platform(&tool.database, &of_the_first, "").await);

    let candidate = Sha256::digest(format!("{issuer}\0learner-1"));
    let (links, attempts) = exported.split_at(1400);
    assert_eq!(
        links[0],
        json!({
            "deployment_id": "deployment-1",
            "resource_link_id": "link-0001",
            "delivery": "dlv_1",
            "attempt_limit": 2,
            "bound_at": "2026-12-07T10:00:00Z",
        })
    );
    assert_eq!(
        attempts[0],
        json!({
            "attempt": "att_0001",
            "candidate": base16ct::lower::encode_string(&candidate),
            "subject": "learner-1",
            "created_at": "2026-12-07T10:00:00Z",
            "line_items": ["https://platform.example/lineitems/1"],
        })
    );
    let named = |lines: &[Value], member: &str| -> HashSet<String> {
        lines.iter().map(|line| line[member].to_string()).collect()
    };
    assert_eq!(named(links, "resource_link_id").len(), 700);
    assert_eq!(named(links, "deployment_id").len(), 2);
    assert_eq!(attempts.len(), 1400);
    assert_eq!(named(attempts, "attempt").len(), 1400);
    assert!(!named(attempts, "attempt").contains("\"att_other\""));

    let of_either = platform(&tool.database, &["export", "--issuer", &issuer], "").await;
    assert_eq!(of_either.status.code(), Some(REFUSED), "{of_either:?}");
}

/// lti/registrations#Registration changed
#[tokio::test]
async fn a_change_replaces_the_values_given_and_deletes_the_links_of_a_deployment_left_out() {
    let database = ToolDatabase::create().await;
    assert!(
        register(&database, "provatia-tool", &credential('1'))
            .await
            .status
            .success()
    );
    bind_link(&database, "deployment-1").await;

    let output = platform(
        &database,
        &[
            "update",
            "--issuer",
            ISSUER,
            "--deployment-id",
            "deployment-2",
            "--deployment-id",
            "deployment-3",
            "--token-url",
            "https://platform.example/oauth2/token",
            "--api-credential",
        ],
        &credential('2'),
    )
    .await;
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "updated\ndeleted deployment deployment-1, and the links bound in it: 1\n"
    );

    let registration = stored(&database).await;
    let platform = &registration.platform;
    assert_eq!(
        deployments(&database).await,
        ["deployment-2", "deployment-3"]
    );
    assert_eq!(
        platform.token_url.as_str(),
        "https://platform.example/oauth2/token"
    );
    assert_eq!(
        platform.key_set_url.as_str(),
        "https://platform.example/jwks"
    );
    assert_eq!(registration.api_credential.secret(), credential('2'));
    assert_eq!(rows(&database, "links").await, 0);
}

/// lti/registrations#Token endpoint without TLS
#[tokio::test]
async fn an_endpoint_without_tls_is_refused_but_on_a_loopback_address() {
    let database = ToolDatabase::create().await;
    let endpoints = ["--key-set-url", "--authorization-url", "--token-url"];
    for option in endpoints {
        let mut arguments = registration("provatia-tool", &["deployment-1"]);
        let position = arguments.iter().position(|argument| *argument == option);
        arguments[position.expect("the option") + 1] = "http://platform.example/token";
        let refused = platform(&database, &arguments, &credential('1')).await;
        assert!(!refused.status.success(), "{option}: {refused:?}");
        let message = String::from_utf8_lossy(&refused.stderr);
        assert!(message.contains(option), "{message}");
    }
    let registered = register(&database, "provatia-tool", &credential('1')).await;
    assert!(registered.status.success(), "{registered:?}");
    for option in endpoints {
        for (url, taken) in [
            ("http://platform.example/token", false),
            ("http://localhost.example/token", false),
            ("ftp://127.0.0.1/token", false),
            ("http://127.0.0.1:7300/token", true),
            ("http://[::1]:7300/token", true),
        ] {
            let change = ["update", "--issuer", ISSUER, option, url];
            let output = platform(&database, &change, "").await;
            assert_eq!(output.status.success(), taken, "{option} {url}: {output:?}");
        }
    }
}

/// The learning platform of the tests takes an assertion for its token
/// endpoint alone.
///
/// lti/registrations#Audience of a learning platform's own
#[tokio::test]
async fn a_token_audience_is_registered_replaced_and_taken_back() {
    let database = ToolDatabase::create().await;
    let mut arguments = registration("provatia-tool", &["deployment-1"]);
    arguments.extend(["--token-audience", "https://api.platform.example/token"]);
    let output = platform(&database, &arguments, &credential('1')).await;
    assert!(output.status.success(), "{output:?}");
    let audience = async || stored(&database).await.platform.token_audience;
    let first = audience().await;
    assert_eq!(first.as_deref(), Some("https://api.platform.example/token"));
    let changes = [
        (
            ["--token-url", "https://platform.example/oauth2/token"],
            Some("https://api.platform.example/token"),
        ),
        (["--token-audience", "platform-api"], Some("platform-api")),
        (["--token-audience", ""], None),
    ];
    for ([option, value], kept) in changes {
        let change = ["update", "--issuer", ISSUER, option, value];
        let output = platform(&database, &change, "").await;
        assert!(output.status.success(), "{output:?}");
        assert_eq!(audience().await.as_deref(), kept, "{option} {value}");
    }
}

/// lti/registrations#Deployment added
#[tokio::test]
async fn a_launch_from_a_deployment_added_by_a_change_is_accepted() {
    let tool = Installation::start(KERNEL).await;
    tool.register_platform(UNUSED_CREDENTIAL).await;
    let change = async |deployment: &str| {
        let output = platform(
            &tool.database,
            &[
                "update",
                "--issuer",
                &tool.platform.issuer(),
                "--deployment-id",
                deployment,
            ],
            "",
        )
        .await;
        assert!(output.status.success(), "{output:?}");
    };

    change("deployment-2").await;
    let refused = launch(&tool).await;
    change(DEPLOYMENT_ID).await;
    let accepted = launch(&tool).await;

    assert_eq!(refused, StatusCode::UNAUTHORIZED);
    // The launch is valid, and its link is bound to no delivery.
    assert_eq!(accepted, StatusCode::NOT_FOUND);
}

/// services/operations#Refusal and failure of a command
///
/// Nothing listens on port 1 of the test's host.
#[tokio::test]
async fn a_command_exits_with_2_when_it_refuses_and_with_1_when_the_kernel_does_not_answer() {
    let database = ToolDatabase::create().await;
    let arguments = registration("provatia-tool", &["deployment-1"]);
    let revoked = json!({
        "type": "about:blank",
        "title": "Unauthorized",
        "status": 401,
        "code": "invalid_token",
        "detail": "the credential is revoked",
    });
    let kernel = StandIn::start(
        StatusCode::UNAUTHORIZED,
        "application/problem+json",
        revoked.to_string(),
    )
    .await;
    let refused = platform_of(&kernel, &database, &arguments, &credential('1')).await;
    assert_eq!(refused.status.code(), Some(REFUSED), "{refused:?}");
    let failed = platform_at(
        "http://127.0.0.1:1",
        &database,
        &arguments,
        &credential('1'),
    )
    .await;
    assert_eq!(failed.status.code(), Some(1), "{failed:?}");
    assert_eq!(rows(&database, "registrations").await, 0);
}

/// lti/registrations#Password in the address of an endpoint
#[tokio::test]
async fn a_registration_with_a_password_in_an_address_is_refused() {
    let database = ToolDatabase::create().await;
    let arguments: Vec<&str> = registration("provatia-tool", &["deployment-1"])
        .into_iter()
        .map(|argument| match argument {
            "https://platform.example/token" => "https://tool:secret@platform.example/token",
            argument => argument,
        })
        .collect();
    let output = platform(&database, &arguments, &credential('1')).await;
    assert_eq!(output.status.code(), Some(REFUSED), "{output:?}");
    assert!(
        stderr(&output).contains("without a user name or password"),
        "{output:?}"
    );
    assert_eq!(rows(&database, "registrations").await, 0);
}

/// lti/registrations#Credential of another tenant
#[tokio::test]
async fn a_change_to_a_credential_of_another_tenant_is_refused() {
    let database = ToolDatabase::create().await;
    assert!(
        register(&database, "provatia-tool", &credential('1'))
            .await
            .status
            .success()
    );
    let other = format!("pvk_ten_01m92pkxq2ebc9va3d6mefk9v5_{}", "2".repeat(64));
    let output = platform(
        &database,
        &[
            "update",
            "--issuer",
            ISSUER,
            "--token-url",
            "https://platform.example/oauth2/token",
            "--api-credential",
        ],
        &other,
    )
    .await;
    assert_eq!(output.status.code(), Some(REFUSED), "{output:?}");
    assert!(stderr(&output).contains("another tenant"), "{output:?}");
    let registration = stored(&database).await;
    assert_eq!(registration.api_credential.secret(), credential('1'));
    assert_eq!(
        registration.platform.token_url.as_str(),
        "https://platform.example/token"
    );
}

#[tokio::test]
async fn a_change_that_gives_no_value_is_refused() {
    let database = ToolDatabase::create().await;
    assert!(
        register(&database, "provatia-tool", &credential('1'))
            .await
            .status
            .success()
    );
    let output = platform(&database, &["update", "--issuer", ISSUER], "").await;
    assert_eq!(output.status.code(), Some(REFUSED), "{output:?}");
}

/// lti/score-publication#One of two registrations removed
#[tokio::test]
async fn a_removed_registration_leaves_another_the_attempts_its_scores_are_of() {
    let tool = Installation::start(KERNEL).await;
    tool.register_platform(UNUSED_CREDENTIAL).await;
    tool.register_platform_again(UNUSED_CREDENTIAL).await;
    // Both attempts were launched last through the first registration, and one
    // of them before through the second.
    sqlx::raw_sql(
        "INSERT INTO attempts (attempt_id, registration_id, delivery_id, subject, created_at)
             SELECT attempt, min(registration_id), 'dlv_1', 'learner-1', now()
             FROM registrations, unnest(ARRAY['att_1', 'att_2']) AS attempt GROUP BY attempt;
         INSERT INTO attempt_line_items (attempt_id, line_item, registration_id, deployment_id)
             SELECT attempt_id, 'https://platform.example/lineitems/' || registrations.registration_id,
                    registrations.registration_id, 'deployment-1'
             FROM attempts, registrations
             WHERE attempt_id = 'att_1' OR registrations.registration_id = attempts.registration_id;",
    )
    .execute(&tool.database.pool)
    .await
    .expect("the attempts");
    command(
        &tool,
        &[
            "platform",
            "remove",
            "--issuer",
            &tool.platform.issuer(),
            "--client-id",
            "provatia-tool",
        ],
    );
    let left: Vec<(String, String)> = sqlx::query_as(
        "SELECT attempt_id, line_item
         FROM attempts LEFT JOIN attempt_line_items USING (attempt_id)",
    )
    .fetch_all(&tool.database.pool)
    .await
    .expect("the attempts left");
    let line_item = "https://platform.example/lineitems/2".to_owned();
    assert_eq!(left, [("att_1".to_owned(), line_item)]);
}

/// Adds a row of each registration to every table that holds something of a
/// learning platform and that registering one leaves empty.
const FILLED: &str = "
    INSERT INTO links (registration_id, deployment_id, resource_link_id, delivery_id)
        SELECT registration_id, deployment_id, 'link-1', 'dlv_01m92q79rwft48nwwxbdjt2j29' FROM deployments;
    INSERT INTO pending_logins (state, nonce, registration_id)
        SELECT 'state-' || registration_id, 'nonce-' || registration_id, registration_id FROM registrations;
    INSERT INTO deep_links (deep_link_id, registration_id, delivery_id)
        SELECT gen_random_uuid(), registration_id, 'dlv_01m92q79rwft48nwwxbdjt2j29' FROM registrations;
    INSERT INTO deep_linking_sessions (session_id, registration_id, deployment_id, return_url, locale)
        SELECT 'session-' || registration_id, registration_id, deployment_id, 'https://platform.example/return', 'en'
        FROM deployments;
    INSERT INTO attempts (attempt_id, registration_id, delivery_id, subject, created_at)
        SELECT 'att_' || registration_id, registration_id, 'dlv_01m92q79rwft48nwwxbdjt2j29', 'learner-1', now()
        FROM registrations;
    INSERT INTO attempt_line_items (attempt_id, line_item, registration_id, deployment_id)
        SELECT attempt_id, 'https://platform.example/lineitems/7/lineitem', registration_id, 'deployment-1'
        FROM attempts;
    INSERT INTO launch_starts (registration_id, candidate, delivery_id, deployment_id, subject, launches)
        SELECT registration_id, 'candidate-1', 'dlv_01m92q79rwft48nwwxbdjt2j29', deployment_id, 'learner-1', 1
        FROM deployments;
    INSERT INTO launch_choices (choice_id, registration_id, attempt_id, deployment_id, locale)
        SELECT 'choice-' || registration_id, registration_id, attempt_id, 'deployment-1', 'en' FROM attempts;
    INSERT INTO pending_scores (registration_id, deployment_id, line_item, subject, attempt_id, occurred_at)
        SELECT registration_id, 'deployment-1', 'https://platform.example/lineitems/7/lineitem', subject,
               attempt_id, now()
        FROM attempts;
    INSERT INTO publication_holds (registration_id, held_until, failures)
        SELECT registration_id, now(), 1 FROM registrations;
    INSERT INTO event_positions (registration_id, position)
        SELECT registration_id, '5k2m9q7v1h3x8c0t4w6r2n8p1d' FROM registrations;";

/// Those of `rows` that `kept` holds for.
fn tables(rows: &[(String, i64)], kept: impl Fn(i64) -> bool) -> Vec<&str> {
    let kept = rows.iter().filter(|(_, count)| kept(*count));
    kept.map(|(table, _)| table.as_str()).collect()
}

/// lti/registrations#Registration removed
/// lti/registrations#Registration with many attempts removed
///
/// A table that a migration adds fails this by its name until [`FILLED`]
/// fills it, and from then on if the removal leaves a row there.
#[tokio::test]
async fn a_removed_registration_leaves_no_row_in_any_table_and_another_every_one() {
    let tool = Installation::start(KERNEL).await;
    tool.register_platform(UNUSED_CREDENTIAL).await;
    tool.register_platform_again(UNUSED_CREDENTIAL).await;
    let pool = &tool.database.pool;
    sqlx::raw_sql(FILLED)
        .execute(pool)
        .await
        .expect("a row of each registration in every table");
    let registrations: Vec<String> = sqlx::query_scalar(
        "SELECT registration_id::text FROM registrations ORDER BY registration_id",
    )
    .fetch_all(pool)
    .await
    .expect("the registrations");
    let [removed, other] = registrations.as_slice() else {
        panic!("two registrations: {registrations:?}");
    };
    for registration in [removed, other] {
        let rows = rows_by_table(pool, "registration_id", registration).await;
        assert_eq!(tables(&rows, |count| count == 0), Vec::<&str>::new());
    }
    let others = rows_by_table(pool, "registration_id", other).await;
    refuse_limited_deletions(pool, "registrations").await;
    let issuer = tool.platform.issuer();
    let removal = [
        "remove",
        "--issuer",
        &issuer,
        "--client-id",
        "provatia-tool",
    ];

    let output = platform(&tool.database, &removal, "").await;

    assert!(output.status.success(), "{output:?}");
    assert_eq!(launch(&tool).await, StatusCode::FORBIDDEN);
    let left = rows_by_table(pool, "registration_id", removed).await;
    assert_eq!(tables(&left, |count| count > 0), Vec::<&str>::new());
    assert_eq!(rows_by_table(pool, "registration_id", other).await, others);
    let again = platform(&tool.database, &removal, "").await;
    assert_eq!(again.status.code(), Some(REFUSED), "{again:?}");
}
