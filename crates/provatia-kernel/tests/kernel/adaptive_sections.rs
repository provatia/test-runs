//! Creating the adaptive sections of a delivery on their CAT engines: the
//! credentials, the addresses and answers refused, and the item pools.

use std::net::TcpListener;
use std::time::{Duration, Instant};

use axum::Router;
use axum::response::Redirect;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use provatia_kernel::configuration;
use provatia_test_cat_engine::{CLIENT_ID, CLIENT_SECRET, Injection, Operation, TestCatEngine};
use reqwest::StatusCode;
use serde_json::{Value, json};
use time::OffsetDateTime;

use crate::support::adaptive::{
    AdaptiveSection, CAT_ENGINE_VARIABLES, adaptive_delivery, adaptive_delivery_of,
    adaptive_package, adaptive_section, adaptive_tenant, delivery_request, engine_credentials,
    imported_test, scopes, two_stages,
};
use crate::support::{Checked, Installation, Tenant, TenantClient, poll};

/// A delivery whose section's pool names exactly the items it references
/// is created, after one access token, Create Section, and Get Section.
///
/// The test of interpretations INT-066 and INT-067 of the conformance suite.
/// kernel/adaptive-delivery#Adaptive section registered
#[tokio::test]
async fn a_delivery_creates_its_adaptive_section_on_the_engine_with_the_section_settings() {
    let engine = TestCatEngine::start().await;
    let tenant = adaptive_tenant().await;
    let pool = ["Q1", "Q2", "Q3"];
    adaptive_delivery(
        &tenant.client,
        &[&engine],
        &[adaptive_section("S1", engine.url().as_str(), &pool)],
    )
    .await;
    let sections = engine.received_for(Operation::CreateSection);
    assert_eq!(sections.len(), 1);
    assert_eq!(
        sections[0].body["sectionConfiguration"],
        json!(BASE64.encode(two_stages(&pool).to_json()))
    );
    assert_eq!(sections[0].status, StatusCode::CREATED);
    let operations: Vec<Operation> = engine
        .received()
        .iter()
        .map(|received| received.operation)
        .collect();
    assert_eq!(
        operations,
        [
            Operation::Token,
            Operation::CreateSection,
            Operation::GetSection
        ]
    );
    assert_eq!(
        engine.received_for(Operation::Token)[0].body["scope"],
        "https://purl.imsglobal.org/cat/v1p0/scope/api"
    );
}

/// A token the engine refuses is let go of, so that the next call asks for
/// another, though the first has not expired.
#[tokio::test]
async fn an_access_token_the_engine_refuses_is_replaced_for_the_next_call() {
    let engine = TestCatEngine::start().await;
    engine.inject(
        Operation::GetSection,
        [Injection::Status(StatusCode::UNAUTHORIZED)],
    );
    let tenant = adaptive_tenant().await;
    let refused = create_with_one_section(&tenant, &engine).await;
    assert_eq!(refused.code(), "cat_engine_failed", "{}", refused.text());
    // The refusal ends the section it created, with a new token.
    let ended = engine.received_until(Operation::EndSection, 1).await;
    assert_eq!(ended[0].status, StatusCode::NO_CONTENT);
    assert_eq!(engine.received_for(Operation::Token).len(), 2);
}

/// An error status, and an answer that is not the operation's, each refuse
/// the delivery, saying what the engine did not do.
#[tokio::test]
async fn an_error_status_or_an_unreadable_answer_refuses_the_delivery() {
    for injected in [
        Injection::Status(StatusCode::INTERNAL_SERVER_ERROR),
        Injection::Answer(json!("an answer of no section")),
    ] {
        let engine = TestCatEngine::start().await;
        engine.inject(Operation::GetSection, [injected]);
        let refused = create_with_one_section(&adaptive_tenant().await, &engine).await;
        assert_eq!(
            (refused.status, refused.code()),
            (StatusCode::BAD_GATEWAY, json!("cat_engine_failed"))
        );
        assert!(
            refused.text().contains("report the item pool"),
            "{}",
            refused.text()
        );
    }
}

/// kernel/adaptive-delivery#Retrieved delivery with CAT engine credentials
/// kernel/adaptive-delivery#Copy of the database with CAT engine credentials
#[tokio::test]
async fn a_delivery_names_its_engines_and_returns_no_credential() {
    let engine = TestCatEngine::start().await;
    let tenant = adaptive_tenant().await;
    let reference = engine.url().as_str();
    let created = create_with_one_section(&tenant, &engine).await;
    let id = created.created_id();
    for answered in [
        created,
        tenant.client.get(&format!("/v1/deliveries/{id}")).await,
        tenant.client.get("/v1/deliveries").await,
    ] {
        assert!(answered.status.is_success(), "{}", answered.text());
        let body = answered.text();
        assert!(
            body.contains(&format!(r#""cat_engines":["{reference}"]"#)),
            "{body}"
        );
        for credential in [CLIENT_ID, CLIENT_SECRET, engine.token_url().as_str()] {
            assert!(!body.contains(credential), "{body}");
        }
    }
    let sealed: Vec<Vec<u8>> = sqlx::query_scalar("SELECT credentials FROM delivery_cat_engines")
        .fetch_all(&tenant.database())
        .await
        .expect("the credentials are read");
    assert_eq!(sealed.len(), 1);
    assert!(
        !sealed[0]
            .windows(CLIENT_SECRET.len())
            .any(|window| window == CLIENT_SECRET.as_bytes()),
        "the secret is sealed"
    );
}

/// kernel/adaptive-delivery#Adaptive test without a key
#[tokio::test]
async fn an_adaptive_test_is_refused_by_a_kernel_without_a_key_for_credentials() {
    let engine = TestCatEngine::start().await;
    let tenant = Tenant::with_variables(
        &scopes(),
        &[(configuration::ALLOW_INSECURE_CAT_ENGINES, "true")],
    )
    .await;
    let refused = create_with_one_section(&tenant, &engine).await;
    assert_eq!(
        (refused.status, refused.code()),
        (
            StatusCode::UNPROCESSABLE_ENTITY,
            json!("content_not_deliverable")
        )
    );
    assert!(
        refused.text().contains("holds no key"),
        "{}",
        refused.text()
    );
    assert_eq!(engine.received_for(Operation::CreateSection).len(), 0);
}

/// kernel/adaptive-delivery#Credentials for 17 CAT engines
/// kernel/adaptive-delivery#Engine or token endpoint URL with a password
#[tokio::test]
async fn credentials_the_kernel_does_not_take_are_refused_naming_the_member() {
    let engine = TestCatEngine::start().await;
    let tenant = adaptive_tenant().await;
    let of =
        |number: usize| engine_credentials(&format!("https://engine-{number}.example"), &engine);
    let with = |member: &str, value: &str| {
        let mut credentials = of(1);
        credentials[member] = json!(value);
        vec![credentials]
    };
    let all = "/cat_engine_credentials";
    let secret = "/cat_engine_credentials/0/client_secret";
    let token_endpoint = "/cat_engine_credentials/0/token_endpoint";
    let secret_length = "must be a string of 1 to 1024 characters";
    let token_url = "must be an http or https URL without a user name or password";
    for (credentials, field, detail) in [
        (
            (0..17).map(of).collect(),
            all,
            "must be an array of at most 16 objects",
        ),
        (
            vec![of(1), of(1)],
            all,
            "names the CAT engine https://engine-1.example more than once",
        ),
        (
            with("client_secret", &"s".repeat(1_025)),
            secret,
            secret_length,
        ),
        (with("client_secret", ""), secret, secret_length),
        (
            with("token_endpoint", "ftp://engine-1.example/token"),
            token_endpoint,
            token_url,
        ),
        (
            with("token_endpoint", "https://kernel@engine-1.example/token"),
            token_endpoint,
            token_url,
        ),
        (
            with("token_endpoint", "https://:secret@engine-1.example/token"),
            token_endpoint,
            token_url,
        ),
    ] {
        let body = delivery_request("tst_01m92px12yf8qvgv88322cfnjs", &credentials);
        let refused = tenant.client.post_json("/v1/deliveries", &body, None).await;
        assert_eq!(
            (refused.status, refused.code()),
            (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_request"))
        );
        assert_eq!(
            refused.json()["errors"],
            json!([{ "field": field, "detail": detail }])
        );
    }
}

/// `files`, an [`adaptive_package`] of one section, whose selection names
/// the metadata `metadata` besides.
fn with_metadata(mut files: Vec<(String, Vec<u8>)>, metadata: &[u8]) -> Vec<(String, Vec<u8>)> {
    for (path, content) in &mut files {
        let text = String::from_utf8(std::mem::take(content)).expect("the files are text");
        *content = match path.as_str() {
            "imsmanifest.xml" => text.replace(
                r#"<file href="test.xml"/>"#,
                r#"<file href="test.xml"/><file href="cat/metadata.json"/>"#,
            ),
            "test.xml" => text.replace(
                "</qti-adaptive-selection>",
                r#"<qti-metadata-ref identifier="metadata" href="cat/metadata.json"/></qti-adaptive-selection>"#,
            ),
            _ => text,
        }
        .into_bytes();
    }
    files.push(("cat/metadata.json".to_owned(), metadata.to_vec()));
    files
}

/// The test of interpretation INT-068 of the conformance suite.
#[tokio::test]
async fn a_section_s_metadata_is_sent_as_the_object_its_file_holds() {
    let engine = TestCatEngine::start().await;
    let section = adaptive_section("S1", engine.url().as_str(), &["Q1", "Q2"]);
    let files = with_metadata(
        adaptive_package(&[section]),
        br#"{ "itemTemplate": false }"#,
    );
    let tenant = adaptive_tenant().await;
    adaptive_delivery_of(&tenant.client, &[&engine], &files).await;
    assert_eq!(
        engine.received_for(Operation::CreateSection)[0].body["qtiMetadata"],
        json!({ "itemTemplate": false })
    );
}

/// kernel/adaptive-delivery#Adaptive section a CAT engine cannot be sent
#[tokio::test]
async fn a_section_an_engine_cannot_be_sent_is_refused_naming_it() {
    let engine = TestCatEngine::start().await;
    let tenant = adaptive_tenant().await;
    let pool = ["Q1", "Q2"];
    let named = adaptive_package(&[adaptive_section("S1", "engine-a", &pool)]);
    let reference = engine.url().as_str();
    let described = with_metadata(
        adaptive_package(&[adaptive_section("S1", reference, &pool)]),
        b"[]",
    );
    for (files, engine_name, reason) in [
        (named, "engine-a", "is not a URL"),
        (described, reference, "is not the JSON object"),
    ] {
        let imported = tenant.client.import(&files).await;
        assert_eq!(imported.status, StatusCode::CREATED, "{}", imported.text());
        let test = imported.json()["tests"][0].clone();
        let body = json!({
            "test": test["id"],
            "test_version": test["version"],
            "cat_engine_credentials": [engine_credentials(engine_name, &engine)],
        });
        let refused = tenant.client.post_json("/v1/deliveries", &body, None).await;
        assert_eq!(
            refused.code(),
            "content_not_deliverable",
            "{}",
            refused.text()
        );
        let detail = refused.json()["detail"].to_string();
        assert!(detail.contains("S1") && detail.contains(reason), "{detail}");
    }
    assert_eq!(engine.received_for(Operation::CreateSection).len(), 0);
}

/// kernel/adaptive-delivery#Credentials for a test without adaptive sections
#[tokio::test]
async fn credentials_for_a_test_without_adaptive_sections_are_refused() {
    let engine = TestCatEngine::start().await;
    let tenant = adaptive_tenant().await;
    let reference = engine.url().as_str();
    let imported = tenant
        .client
        .import(&provatia_service_testing::content::files())
        .await;
    let test = imported.json()["tests"][0]["id"]
        .as_str()
        .expect("the import holds a test")
        .to_owned();
    let refused = tenant
        .client
        .post_json(
            "/v1/deliveries",
            &delivery_request(&test, &[engine_credentials(reference, &engine)]),
            None,
        )
        .await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_request"))
    );
    assert_eq!(
        refused.json()["errors"][0]["field"],
        "/cat_engine_credentials/0/engine"
    );
}

/// kernel/adaptive-delivery#Missing CAT engine credentials
#[tokio::test]
async fn a_delivery_without_the_credentials_of_its_engine_is_refused_naming_the_engine() {
    let engine = TestCatEngine::start().await;
    let tenant = adaptive_tenant().await;
    let reference = engine.url().as_str();
    let section = adaptive_section("S1", reference, &["Q1", "Q2"]);
    let refused = create(&tenant, section, &[]).await;
    assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY);
    let problem = refused.json();
    assert_eq!(problem["code"], "invalid_request");
    assert_eq!(problem["errors"][0]["field"], "/cat_engine_credentials");
    assert!(
        problem["errors"][0]["detail"]
            .as_str()
            .is_some_and(|detail| detail.contains(reference)),
        "{problem}"
    );
    assert_eq!(engine.received(), [], "no engine was called");
    assert_eq!(
        tenant.client.get("/v1/deliveries").await.json()["data"],
        json!([])
    );
}

/// The other of the two is at a public address, and nothing answers at the
/// internal one: a request to either would fail with `cat_engine_failed`.
///
/// kernel/adaptive-delivery#Engine name on an internal address with a public token endpoint
#[tokio::test]
async fn an_engine_or_token_endpoint_named_on_an_internal_address_refuses_the_delivery() {
    let engine = TestCatEngine::start().await;
    for (reference, token_endpoint) in [
        ("https://localhost/engine", "https://93.184.215.14/token"),
        ("https://93.184.215.14/engine", "https://localhost/token"),
        ("https://93.184.215.14/engine", "https://127.0.0.1/token"),
    ] {
        let tenant = Tenant::with_variables(&scopes(), &CAT_ENGINE_VARIABLES[1..]).await;
        let mut credentials = engine_credentials(reference, &engine);
        credentials["token_endpoint"] = json!(token_endpoint);
        let section = adaptive_section("S1", reference, &["Q1", "Q2"]);
        let refused = create(&tenant, section, &[credentials]).await;
        assert_eq!(
            (refused.status, refused.code()),
            (
                StatusCode::UNPROCESSABLE_ENTITY,
                json!("cat_engine_refused")
            ),
            "{}",
            refused.text()
        );
    }
}

/// Nothing listens at the proxy, so that a call through it would fail.
///
/// kernel/adaptive-delivery#Proxy in the environment
#[tokio::test]
async fn an_engine_is_called_past_the_proxy_the_environment_names() {
    let engine = TestCatEngine::start().await;
    let installation = Installation::new().await;
    let proxied = [
        &CAT_ENGINE_VARIABLES[..],
        &[("HTTP_PROXY", "http://127.0.0.1:1")],
    ]
    .concat();
    let kernel = installation.spawn(&proxied).await;
    let client = TenantClient::new(&kernel.url, installation.credential(&scopes())).await;

    let section = adaptive_section("S1", engine.url().as_str(), &["Q1", "Q2"]);
    adaptive_delivery(&client, &[&engine], &[section]).await;

    assert_eq!(engine.received_for(Operation::CreateSection).len(), 1);
}

/// The redirect leads to the engine, which would grant the token.
///
/// kernel/adaptive-delivery#Token endpoint that redirects
#[tokio::test]
async fn a_token_endpoint_that_redirects_refuses_the_delivery_and_is_not_followed() {
    let engine = TestCatEngine::start().await;
    let tenant = adaptive_tenant().await;
    let reference = engine.url().as_str();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("a local port");
    let address = listener.local_addr().expect("the listener's address");
    let elsewhere = engine.token_url();
    let redirecting =
        Router::new().fallback(move || async move { Redirect::temporary(elsewhere.as_str()) });
    tokio::spawn(async move { axum::serve(listener, redirecting).await });
    let mut credentials = engine_credentials(reference, &engine);
    credentials["token_endpoint"] = json!(format!("http://{address}/token"));
    let refused = create(
        &tenant,
        adaptive_section("S1", reference, &["Q1", "Q2"]),
        &[credentials],
    )
    .await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::BAD_GATEWAY, json!("cat_engine_failed")),
        "{}",
        refused.text()
    );
    assert_eq!(engine.received(), [], "the redirect is not followed");
}

/// kernel/adaptive-delivery#Engine that accepts no connection
#[tokio::test]
async fn an_engine_that_accepts_no_connection_refuses_the_delivery_after_10_seconds() {
    let engine = TestCatEngine::start().await;
    let tenant = adaptive_tenant().await;
    // The system takes a connection request to the listener, which never
    // answers the TLS handshake that makes the connection: no connection
    // is made, whether or not the host routes an address that answers none.
    let silent = TcpListener::bind("127.0.0.1:0").expect("a local port");
    let port = silent.local_addr().expect("the listener's address").port();
    let reference = format!("https://127.0.0.1:{port}/engine");
    let mut credentials = engine_credentials(&reference, &engine);
    credentials["token_endpoint"] = json!(format!("https://127.0.0.1:{port}/token"));
    let began = Instant::now();
    let refused = create(
        &tenant,
        adaptive_section("S1", &reference, &["Q1", "Q2"]),
        &[credentials],
    )
    .await;
    let waited = began.elapsed();
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::BAD_GATEWAY, json!("cat_engine_failed")),
        "{}",
        refused.text()
    );
    // The handshake ends at the connect timeout, 10 s; the bound above it
    // leaves out the total timeout of 40 s, with room for a loaded host.
    assert!(
        (Duration::from_secs(10)..Duration::from_secs(30)).contains(&waited),
        "refused after {waited:?}: {}",
        refused.text()
    );
}

/// kernel/adaptive-delivery#Engine answer over 1 MiB
#[tokio::test]
async fn an_engine_answer_over_1_mib_refuses_the_delivery() {
    let engine = TestCatEngine::start().await;
    let tenant = adaptive_tenant().await;
    engine.inject(
        Operation::CreateSection,
        [Injection::Answer(
            json!({ "sectionIdentifier": "section-1", "padding": "x".repeat(1024 * 1024) }),
        )],
    );
    let refused = create_with_one_section(&tenant, &engine).await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::BAD_GATEWAY, json!("cat_engine_failed")),
        "{}",
        refused.text()
    );
    assert!(
        refused.text().contains("create the section"),
        "the answer itself is refused: {}",
        refused.text()
    );
    assert_eq!(
        tenant.client.get("/v1/deliveries").await.json()["data"],
        json!([])
    );
}

/// The access token granted for the delivery before is not used for the next.
///
/// kernel/adaptive-delivery#Engine started again since the last delivery
/// kernel/adaptive-delivery#Secret replaced since the last delivery
/// kernel/adaptive-delivery#Token endpoint refusing the client
#[tokio::test]
async fn each_delivery_is_granted_an_access_token_for_the_credentials_it_gives() {
    let engine = TestCatEngine::start().await;
    let tenant = adaptive_tenant().await;
    let first = create_with_one_section(&tenant, &engine).await;
    assert_eq!(first.status, StatusCode::CREATED, "{}", first.text());
    engine.forget_access_tokens();
    let second = create_with_one_section(&tenant, &engine).await;
    assert_eq!(second.status, StatusCode::CREATED, "{}", second.text());

    engine.set_client_secret("another-secret");
    let refused = create_with_one_section(&tenant, &engine).await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::BAD_GATEWAY, json!("cat_engine_failed"))
    );
    let detail = refused.json()["detail"].to_string();
    assert!(
        detail.contains("the token endpoint of the CAT engine"),
        "{detail}"
    );
    assert_eq!(engine.received_for(Operation::CreateSection).len(), 2);
}

/// kernel/adaptive-delivery#Engine reference of more than 2,048 bytes
#[tokio::test]
async fn an_engine_reference_of_more_than_2048_bytes_is_refused_without_a_request() {
    let engine = TestCatEngine::start().await;
    let tenant = adaptive_tenant().await;
    // Characters all but different, as PostgreSQL compresses what it indexes.
    let query: String = (0..2_000)
        .filter_map(|n| char::from_u32(0x4e00 + n * 7_919 % 20_000))
        .collect();
    let reference = format!("{}?{query}", engine.url());
    let section = adaptive_section("S1", &reference, &["Q1", "Q2"]);
    let refused = create(&tenant, section, &[engine_credentials(&reference, &engine)]).await;
    assert_eq!(
        refused.status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "{}",
        refused.text()
    );
    assert_eq!(
        refused.json()["errors"][0]["field"],
        "/cat_engine_credentials/0/engine"
    );
    assert_eq!(engine.received_for(Operation::CreateSection).len(), 0);
}

/// A worker ends a section whose claim has ended, so a creation that takes
/// longer than a claim lasts would lose the sections it has created.
#[tokio::test]
async fn a_section_created_stays_claimed_while_its_engine_takes_long_to_report_it() {
    let engine = TestCatEngine::start().await;
    let tenant = adaptive_tenant().await;
    let database = tenant.database();
    let claimed_until = async || {
        sqlx::query_scalar::<_, OffsetDateTime>("SELECT claimed_until FROM cat_engine_calls")
            .fetch_one(&database)
            .await
            .expect("the End Section of the section is queued and claimed")
    };
    engine.hold(Operation::GetSection);
    let (created, ()) = tokio::join!(create_with_one_section(&tenant, &engine), async {
        engine.received_until(Operation::GetSection, 1).await;
        let claimed = claimed_until().await;
        let extended = poll(&claimed_until, |until| *until > claimed).await;
        assert!(extended > claimed, "the claim is extended during the call");
        engine.release(Operation::GetSection);
    });
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.text());
    assert_eq!(engine.received_for(Operation::EndSection).len(), 0);
}

/// kernel/operations#Adaptive delivery without the object store
#[tokio::test]
async fn a_delivery_whose_section_files_cannot_be_read_may_be_requested_again() {
    let engine = TestCatEngine::start().await;
    let tenant = adaptive_tenant().await;
    let reference = engine.url().as_str();
    let section = adaptive_section("S1", reference, &["Q1", "Q2"]);
    let test = imported_test(&tenant.client, &[section]).await;
    let body = delivery_request(&test, &[engine_credentials(reference, &engine)]);
    let request = async || tenant.client.post_json("/v1/deliveries", &body, None).await;

    let unmounted = tenant.installation().unmount_object_store();
    let refused = request().await;
    unmounted.mount();

    assert_eq!(
        (refused.status, refused.code()),
        (
            StatusCode::SERVICE_UNAVAILABLE,
            json!("temporarily_unavailable")
        ),
        "{}",
        refused.text()
    );
    assert_eq!(engine.received_for(Operation::CreateSection).len(), 0);
    let created = request().await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.text());
}

/// The answer to a request of `tenant` for a delivery of a test of the one
/// adaptive section `section`, with the CAT engine credentials `credentials`.
async fn create(tenant: &Tenant, section: AdaptiveSection<'_>, credentials: &[Value]) -> Checked {
    let test = imported_test(&tenant.client, &[section]).await;
    let body = delivery_request(&test, credentials);
    tenant.client.post_json("/v1/deliveries", &body, None).await
}

/// [`create`], with a section on `engine` and its credentials.
async fn create_with_one_section(tenant: &Tenant, engine: &TestCatEngine) -> Checked {
    let reference = engine.url().as_str();
    let section = adaptive_section("S1", reference, &["Q1", "Q2"]);
    create(tenant, section, &[engine_credentials(reference, engine)]).await
}

/// The test of interpretation INT-072 of the conformance suite.
#[tokio::test]
async fn a_section_that_names_no_settings_is_sent_with_empty_settings() {
    let engine = TestCatEngine::start().await;
    let tenant = adaptive_tenant().await;
    let reference = engine.url().as_str();
    let unset = AdaptiveSection {
        settings: None,
        ..adaptive_section("S1", reference, &["Q1", "Q2"])
    };
    let refused = create(&tenant, unset, &[engine_credentials(reference, &engine)]).await;
    assert_eq!(
        refused.code(),
        "cat_engine_failed",
        "the test engine reads no settings from nothing"
    );
    let sections = engine.received_for(Operation::CreateSection);
    assert_eq!(sections[0].body["sectionConfiguration"], "");
}

/// kernel/adaptive-delivery#Pool mismatch
#[tokio::test]
async fn an_engine_pool_that_differs_from_the_sections_items_refuses_the_delivery() {
    let engine = TestCatEngine::start().await;
    let tenant = adaptive_tenant().await;
    let reference = engine.url().as_str();
    let mut settings = two_stages(&["Q1", "Q2"]);
    settings.pool = vec!["Q1".to_owned(), "Q9".to_owned()];
    let mismatched = AdaptiveSection {
        settings: Some(settings),
        ..adaptive_section("S1", reference, &["Q1", "Q2"])
    };
    let refused = create(
        &tenant,
        mismatched,
        &[engine_credentials(reference, &engine)],
    )
    .await;
    assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY);
    let problem = refused.json();
    assert_eq!(problem["code"], "item_pool_mismatch");
    let differences: Vec<&Value> = problem["errors"]
        .as_array()
        .expect("errors")
        .iter()
        .map(|error| &error["detail"])
        .collect();
    assert_eq!(
        differences,
        [
            &json!("the engine's pool holds Q9, which the section does not reference"),
            &json!("the section references Q2, which the engine's pool lacks"),
        ]
    );
    let ended = engine.received_until(Operation::EndSection, 1).await;
    assert_eq!(
        (ended.len(), ended[0].status),
        (1, StatusCode::NO_CONTENT),
        "the section created is ended"
    );
    assert_eq!(
        tenant.client.get("/v1/deliveries").await.json()["data"],
        json!([])
    );
}
