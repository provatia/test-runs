//! Tests whose sections a CAT engine selects: packages of them, their
//! deliveries and attempts, and the configuration of a kernel that delivers
//! them with the test CAT engine, served by the test or run as a process
//! whose log the test reads.

use std::collections::BTreeMap;
use std::fmt::Write;
use std::ops::Deref;
use std::sync::Arc;

use provatia_kernel::configuration::{self, DatabaseName};
use provatia_test_cat_engine::{CLIENT_ID, CLIENT_SECRET, SectionSettings, TestCatEngine};
use reqwest::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;
use time::OffsetDateTime;

use super::candidate::Starter;
use super::documents::{QTI, item, item_ref};
use super::installation::KernelProcess;
use super::{CANDIDATE, CandidateAttempt, Installation, SCOPES, Tenant, TenantClient, poll};

/// The key a test kernel seals CAT engine credentials with.
pub(crate) const CREDENTIAL_KEY: &str =
    "5ea1ed0f0a5ea1ed0f0a5ea1ed0f0a5ea1ed0f0a5ea1ed0f0a5ea1ed0f0a5ea1";

/// The variables of a kernel that seals CAT engine credentials, and calls
/// the test CAT engine, which listens over HTTP on a local address.
pub(crate) const CAT_ENGINE_VARIABLES: [(&str, &str); 2] = [
    (configuration::ALLOW_INSECURE_CAT_ENGINES, "true"),
    (configuration::CAT_CREDENTIAL_KEY, CREDENTIAL_KEY),
];

/// The scopes of a client that creates and reads deliveries.
pub(crate) fn scopes() -> Vec<&'static str> {
    SCOPES.into_iter().chain(["deliveries:read"]).collect()
}

/// A `provatia-kernel serve` process that calls the test CAT engine and seals
/// its credentials, and a client of a tenant of its installation with the
/// [`scopes`].
pub(crate) struct CatKernel {
    /// The client authenticated as the tenant.
    pub(crate) client: TenantClient,
    /// The tenant's API credential.
    credential: String,
    // Declared before the installation, so that the process stops before
    // the databases are dropped.
    kernel: KernelProcess,
    installation: Installation,
}

impl CatKernel {
    /// Starts a kernel on a new installation.
    pub(crate) async fn start() -> Self {
        let installation = Installation::new().await;
        let credential = installation.credential(&scopes());
        let kernel = installation.spawn(&CAT_ENGINE_VARIABLES).await;
        Self {
            client: TenantClient::new(&kernel.url, credential.clone()).await,
            credential,
            kernel,
            installation,
        }
    }

    /// Starts another kernel on the installation, then interrupts this one,
    /// whose workers stop with it wherever they are, and serves the client
    /// from the other one.
    pub(crate) async fn replace(&mut self) {
        let other = self.installation.spawn(&CAT_ENGINE_VARIABLES).await;
        self.kernel.stop().await;
        self.client = TenantClient::new(&other.url, self.credential.clone()).await;
        self.kernel = other;
    }

    /// Starts another kernel on the installation, then kills this one, as
    /// the failure of its host does, and serves the client from the other
    /// one.
    pub(crate) async fn fail_over(&mut self) {
        let other = self.installation.spawn(&CAT_ENGINE_VARIABLES).await;
        self.client = TenantClient::new(&other.url, self.credential.clone()).await;
        // A process dropped before it is stopped is killed.
        self.kernel = other;
    }

    /// A pool of the installation's database.
    pub(crate) fn database(&self) -> PgPool {
        self.installation.pool(&DatabaseName::main())
    }

    /// Interrupts the kernel, waits for it to exit, and returns the records
    /// it logged.
    pub(crate) async fn stop(&mut self) -> Vec<Value> {
        self.kernel
            .stop()
            .await
            .iter()
            .map(|line| serde_json::from_str(line).expect("each line is a JSON record"))
            .collect()
    }
}

/// An adaptive section of a package.
pub(crate) struct AdaptiveSection<'a> {
    /// The section's QTI identifier.
    pub(crate) identifier: &'a str,
    /// The `href` of its `qti-adaptive-engine-ref`.
    pub(crate) engine: &'a str,
    /// Its settings, packaged as `cat/<identifier>.json`, which its
    /// `qti-adaptive-settings-ref` names; none named when `None`.
    pub(crate) settings: Option<SectionSettings>,
    /// The identifiers of its item references, each to a choice item of the
    /// same identifier in `items/`.
    pub(crate) pool: &'a [&'a str],
    /// Its maximum time, in seconds, when it has one.
    pub(crate) max_time: Option<u32>,
}

/// The adaptive section `identifier` of the items `pool`, on the engine at
/// `engine`, which answers with [`two_stages`], with no time limit.
pub(crate) fn adaptive_section<'a>(
    identifier: &'a str,
    engine: &'a str,
    pool: &'a [&'a str],
) -> AdaptiveSection<'a> {
    AdaptiveSection {
        identifier,
        engine,
        settings: Some(two_stages(pool)),
        pool,
        max_time: None,
    }
}

/// The files of a package of a test whose one part, navigated in linear
/// mode, holds `sections`, with their items and settings.
pub(crate) fn adaptive_package(sections: &[AdaptiveSection<'_>]) -> Vec<(String, Vec<u8>)> {
    let mut members = String::new();
    let mut test_files = String::from(r#"<file href="test.xml"/>"#);
    let mut files = Vec::new();
    let mut item_resources = String::new();
    for section in sections {
        let settings_ref = section
            .settings
            .as_ref()
            .map_or_else(String::new, |settings| {
                let path = format!("cat/{}.json", section.identifier);
                write!(test_files, r#"<file href="{path}"/>"#)
                    .expect("writing to a string succeeds");
                files.push((path.clone(), settings.to_json().into_bytes()));
                format!(r#"<qti-adaptive-settings-ref identifier="settings" href="{path}"/>"#)
            });
        let time_limits = section.max_time.map_or_else(String::new, |seconds| {
            format!(r#"<qti-time-limits max-time="{seconds}"/>"#)
        });
        let mut references = String::new();
        for reference in section.pool {
            let path = format!("items/{reference}.xml");
            references.push_str(&item_ref(reference, &path));
            write!(
                item_resources,
                r#"<resource identifier="{reference}" type="imsqti_item_xmlv3p0" href="{path}"><file href="{path}"/></resource>"#
            )
            .expect("writing to a string succeeds");
            files.push((path, item(reference, "Red planet", None).into_bytes()));
        }
        write!(
            members,
            r#"<qti-assessment-section identifier="{identifier}" title="Adaptive" visible="true">
      {time_limits}
      <qti-adaptive-selection>
        <qti-adaptive-engine-ref identifier="engine" href="{engine}"/>
        {settings_ref}
      </qti-adaptive-selection>
      {references}
    </qti-assessment-section>"#,
            identifier = section.identifier,
            engine = section.engine,
        )
        .expect("writing to a string succeeds");
    }
    let test = format!(
        r#"<qti-assessment-test xmlns="{QTI}" identifier="adaptive-planets" title="Adaptive planets">
  <qti-outcome-declaration identifier="THETA" cardinality="single" base-type="float" external-scored="externalMachine"/>
  <qti-test-part identifier="P1" navigation-mode="linear" submission-mode="individual">
    {members}
  </qti-test-part>
</qti-assessment-test>
"#
    );
    let manifest = format!(
        r#"<manifest xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imscp_v1p1" identifier="adaptive"><metadata><schema>QTI Package</schema><schemaversion>3.0.0</schemaversion></metadata><organizations/><resources><resource identifier="test" type="imsqti_test_xmlv3p0" href="test.xml">{test_files}</resource>{item_resources}</resources></manifest>"#
    );
    [
        ("imsmanifest.xml".to_owned(), manifest.into_bytes()),
        ("test.xml".to_owned(), test.into_bytes()),
    ]
    .into_iter()
    .chain(files)
    .collect()
}

/// A section of the items `pool`, which `engine` answers with a stage of
/// the first item and then one of the rest, reporting `THETA` with each
/// Submit Results.
pub(crate) fn two_stages(pool: &[&str]) -> SectionSettings {
    let pool: Vec<String> = pool.iter().map(|item| (*item).to_owned()).collect();
    SectionSettings {
        stages: vec![pool[..1].to_vec(), pool[1..].to_vec()],
        pool,
        outcomes: vec![json!({
            "identifier": "THETA",
            "cardinality": "single",
            "baseType": "float",
            "value": [{ "value": "0.4" }],
        })],
        item_outcomes: BTreeMap::new(),
        held: false,
    }
}

/// The CAT engine credentials of a request for `engine`, the test CAT
/// engine, named by `reference`.
pub(crate) fn engine_credentials(reference: &str, engine: &TestCatEngine) -> Value {
    json!({
        "engine": reference,
        "client_id": CLIENT_ID,
        "client_secret": CLIENT_SECRET,
        "token_endpoint": engine.token_url().as_str(),
    })
}

/// An attempt, for [`CANDIDATE`], of a delivery of the test of `sections`,
/// on the test CAT engines `engines`, each named by its URL, started with
/// the PNP document `pnp_document` when given, by a tenant of a kernel that
/// calls the engines.
pub(crate) async fn adaptive_attempt(
    engines: &[&TestCatEngine],
    sections: &[AdaptiveSection<'_>],
    pnp_document: Option<&str>,
) -> CandidateAttempt {
    let tenant = Tenant::with_variables(&SCOPES, &CAT_ENGINE_VARIABLES).await;
    adaptive_attempt_of(tenant, engines, sections, pnp_document).await
}

/// [`adaptive_attempt`], started by `tenant`, whose kernel is configured
/// with [`CAT_ENGINE_VARIABLES`].
pub(crate) async fn adaptive_attempt_of(
    tenant: Tenant,
    engines: &[&TestCatEngine],
    sections: &[AdaptiveSection<'_>],
    pnp_document: Option<&str>,
) -> CandidateAttempt {
    let files = adaptive_package(sections);
    adaptive_attempt_of_package(tenant, engines, &files, pnp_document).await
}

/// [`adaptive_attempt_of`], of the test of the package of `files`.
pub(crate) async fn adaptive_attempt_of_package(
    tenant: Tenant,
    engines: &[&TestCatEngine],
    files: &[(String, Vec<u8>)],
    pnp_document: Option<&str>,
) -> CandidateAttempt {
    let delivery = adaptive_delivery_of(&tenant.client, engines, files).await;
    let mut start = json!({ "candidate": CANDIDATE });
    if let Some(document) = pnp_document {
        start["pnp_document"] = json!(document);
    }
    let (id, token) = tenant.client.start_attempt_with(&delivery, &start).await;
    CandidateAttempt {
        tenant: Arc::new(tenant),
        delivery,
        id,
        token,
    }
}

/// A tenant of a kernel that calls the test CAT engine and seals its
/// credentials.
pub(crate) async fn adaptive_tenant() -> Tenant {
    Tenant::with_variables(&scopes(), &CAT_ENGINE_VARIABLES).await
}

/// The identifier of the test `client` imports from the package of
/// `sections`.
pub(crate) async fn imported_test(
    client: &TenantClient,
    sections: &[AdaptiveSection<'_>],
) -> String {
    let import = client.import(&adaptive_package(sections)).await;
    assert_eq!(import.status, StatusCode::CREATED, "{}", import.text());
    import.json()["tests"][0]["id"]
        .as_str()
        .expect("the import holds a test")
        .to_owned()
}

/// The request creating a delivery of version 1 of `test`, with
/// `credentials`.
pub(crate) fn delivery_request(test: &str, credentials: &[Value]) -> Value {
    json!({ "test": test, "test_version": 1, "cat_engine_credentials": credentials })
}

/// The attempt of a test of one adaptive section of the items `pool` on
/// `engine`, at its second item once the first stage, of its first item,
/// is answered and submitted, with the state the move to the next stage
/// answered.
pub(crate) async fn awaiting_second_stage(
    engine: &TestCatEngine,
    section: AdaptiveSection<'_>,
) -> (CandidateAttempt, Value) {
    let tenant = Tenant::with_variables(&SCOPES, &CAT_ENGINE_VARIABLES).await;
    awaiting_second_stage_of(tenant, engine, section).await
}

/// [`awaiting_second_stage`], with the attempt started by `tenant`.
pub(crate) async fn awaiting_second_stage_of(
    tenant: Tenant,
    engine: &TestCatEngine,
    section: AdaptiveSection<'_>,
) -> (CandidateAttempt, Value) {
    let attempt = adaptive_attempt_of(tenant, &[engine], &[section], None).await;
    assert_eq!(presented(&attempt, None).await["position"], "Q1");
    let moved = answer_and_move(&attempt, "Q1").await;
    (attempt, moved)
}

/// Makes the calls of `database` due at once, as the time of their waits
/// passing would.
pub(crate) async fn due_now(database: &PgPool) {
    sqlx::query("UPDATE cat_engine_calls SET due_at = $1")
        .bind(OffsetDateTime::now_utc())
        .execute(database)
        .await
        .expect("the calls are made due");
}

/// Asserts that `wait`, between a failure and when its call is due again,
/// is `seconds` and what recording the failure took, less than would pass
/// for the next wait: twice this one, or 32 s where 30 s is the longest.
pub(crate) fn assert_wait(wait: time::Duration, seconds: f64, failure: i32) {
    let wait = wait.as_seconds_f64();
    assert!(
        (seconds..seconds + seconds.min(2.0)).contains(&wait),
        "after failure {failure}, due again in {wait} s, not {seconds} s"
    );
}

/// The state of `attempt` once the candidate has answered and submitted the
/// item it presents, `item`, and moved on, as the move answered it.
pub(crate) async fn answer_and_move<S: Clone + Deref<Target: Starter>>(
    attempt: &CandidateAttempt<S>,
    item: &str,
) -> Value {
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    let saved = attempt
        .save(item, &format!("save-{item}"), 0, "ChoiceB")
        .await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
    let revision = saved.json()["revision"].as_i64().expect("a revision");
    assert_eq!(attempt.submit(item, revision).await.status, StatusCode::OK);
    let moved = attempt.move_from(item, "next").await;
    assert_eq!(moved.status, StatusCode::OK, "{}", moved.text());
    moved.json()
}

/// The identifier of a delivery of the test of `sections`, on `engines`,
/// which `client` creates.
pub(crate) async fn adaptive_delivery(
    client: &TenantClient,
    engines: &[&TestCatEngine],
    sections: &[AdaptiveSection<'_>],
) -> String {
    adaptive_delivery_of(client, engines, &adaptive_package(sections)).await
}

/// [`adaptive_delivery`], of the test of the package of `files`.
pub(crate) async fn adaptive_delivery_of(
    client: &TenantClient,
    engines: &[&TestCatEngine],
    files: &[(String, Vec<u8>)],
) -> String {
    let credentials: Vec<Value> = engines
        .iter()
        .map(|engine| engine_credentials(engine.url().as_str(), engine))
        .collect();
    let members = json!({ "cat_engine_credentials": credentials });
    client.deliver_with(files, &members).await.1
}

/// The units of the `adaptive_stage_received` entries of the trail of
/// `attempt`, in order.
pub(crate) async fn stages_received(attempt: &CandidateAttempt) -> Vec<Value> {
    attempt
        .trail(50)
        .await
        .into_iter()
        .filter(|entry| entry["kind"] == "adaptive_stage_received")
        .map(|entry| entry["unit"].clone())
        .collect()
}

/// The number of End Session calls queued in `database`, a database of the
/// kernel's.
pub(crate) async fn queued_end_sessions(database: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM cat_engine_calls WHERE operation = 'end_session'")
        .fetch_one(database)
        .await
        .expect("the calls are counted")
}

/// The state of `attempt` once it presents an item other than `left`, or
/// any item when `left` is `None`, as the candidate's following requests
/// read it while the attempt waits for a stage.
pub(crate) async fn presented<S: Clone + Deref<Target: Starter>>(
    attempt: &CandidateAttempt<S>,
    left: Option<&str>,
) -> Value {
    poll(
        async || attempt.follow(None, 0).await,
        |state| {
            state
                .get("position")
                .and_then(Value::as_str)
                .is_some_and(|position| Some(position) != left)
        },
    )
    .await
}
