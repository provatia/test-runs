//! Helpers for the tests of the LTI tool, which both of its test binaries
//! use: the tool's database, created for the test and migrated; the tool,
//! served on a local port; the test learning platform, registered with the
//! tool; an instructor's deep linking through the two; and a delivery as the
//! kernel serves it.

use std::env;
use std::io::Read;
use std::net::SocketAddr;
use std::process::{Child, Command, ExitStatus, Output, Stdio};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use provatia_kernel_client::ApiCredential;
use provatia_lti::Platform;
use provatia_lti_tool::configuration::{self, Configuration};
use provatia_lti_tool::database::DATABASE;
use provatia_lti_tool::id::RegistrationId;
use provatia_lti_tool::registrations::{self, Registration};
use provatia_lti_tool::state::ToolState;
use provatia_service::sealing::{KEY_BYTES, SealingKey, SealingKeys};
use provatia_service::{Configured, Variables};
use provatia_service_testing::{LocalServer, TestDatabase, free_address, http_client};
use provatia_test_learning_platform::{
    Browser, DeepLinkingRequest, Page, Role, Submission, TestLearningPlatform, Tool,
};
use reqwest::{StatusCode, Url};
use serde_json::{Value, json};
use sqlx::PgPool;
use tokio::net::TcpListener;

/// The client identifier the test learning platform assigns to the tool.
const CLIENT_ID: &str = "provatia-tool";
/// The client identifier of the test learning platform's second
/// registration, by [`Installation::register_platform_again`].
pub const SECOND_CLIENT_ID: &str = "provatia-tool-2";
/// The key the tool's secrets are sealed under, 32 bytes of 7 in base64.
pub const SECRET_KEY: &str = "BwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwc=";
/// The tool's deployment on the test learning platform.
pub const DEPLOYMENT_ID: &str = "deployment-1";

/// The keys the tool's secrets are sealed under, that of [`SECRET_KEY`]
/// alone.
#[must_use]
pub fn secret_keys() -> SealingKeys {
    SealingKey::new([7; KEY_BYTES]).into()
}

/// The delivery `id` of the test "Planets" as the kernel serves it.
#[must_use]
pub fn served_delivery(id: &str) -> Value {
    json!({
        "id": id,
        "title": "Planets",
        "test": "tst_01m92px12yf8qvgv88322cfnjs",
        "test_version": 1,
        "state": "open",
        "review_policy": "none",
        "end_waits_for_answers": false,
        "answers_final_when_chosen": false,
        "time_warning_minutes": 5,
        "replacements": [],
        "accepted_rescorings": [],
        "created_at": "2026-12-05T10:00:00Z",
    })
}

/// The tool's database, created for one test with the tool's migrations
/// applied, and dropped when this is dropped.
#[derive(Debug)]
pub struct ToolDatabase {
    /// A pool of connections to it.
    pub pool: PgPool,
    database: TestDatabase,
}

impl ToolDatabase {
    /// Creates a database and applies the tool's migrations.
    ///
    /// # Panics
    ///
    /// Panics if the database cannot be created or migrated.
    pub async fn create() -> Self {
        Self::on(TestDatabase::create().await).await
    }

    /// [`create`](Self::create), with a clock that is `shift`, as
    /// [`TestDatabase::create_with_clock_off`] takes it, off the tool's.
    ///
    /// # Panics
    ///
    /// Panics if the database cannot be created or migrated.
    pub async fn create_with_clock_off(shift: &str) -> Self {
        Self::on(TestDatabase::create_with_clock_off(shift).await).await
    }

    /// `database` with the migrations applied.
    async fn on(database: TestDatabase) -> Self {
        DATABASE
            .migrate(database.url())
            .await
            .expect("the migrations apply");
        let pool = DATABASE
            .open(database.url())
            .await
            .expect("the test database is reachable");
        Self { pool, database }
    }

    /// The database's URL.
    #[must_use]
    pub fn url(&self) -> &str {
        self.database.url()
    }

    /// The database, whose statements a test logs.
    #[must_use]
    pub fn test_database(&self) -> &TestDatabase {
        &self.database
    }
}

/// The tool, served on a local port with a signing key, and a test
/// learning platform that has registered it. The tool stops serving when
/// this is dropped.
#[derive(Debug)]
pub struct Installation {
    // Declared first, so that the tool stops before its database is
    // dropped.
    server: Server,
    /// The tool's database, dropped with the installation.
    pub database: ToolDatabase,
    /// The configuration the tool is served with.
    pub configuration: Configuration,
    /// The learning platform that has registered the tool.
    pub platform: TestLearningPlatform,
}

impl Installation {
    /// Serves the tool on a database of its own as a client of the kernel
    /// at `kernel_url`, and starts a learning platform that has registered it.
    ///
    /// # Panics
    ///
    /// Panics if the database, the signing key, a local port, or the
    /// learning platform cannot be set up.
    pub async fn start(kernel_url: &str) -> Self {
        Self::on(ToolDatabase::create().await, kernel_url).await
    }

    /// As [`Self::start`], on `database`.
    ///
    /// # Panics
    ///
    /// As [`Self::start`].
    pub async fn on(database: ToolDatabase, kernel_url: &str) -> Self {
        Self::serve(database, kernel_url, false).await
    }

    /// As [`Self::start`], with a clock that only [`Self::advance`] moves.
    ///
    /// # Panics
    ///
    /// As [`Self::start`].
    pub async fn start_with_test_clock(kernel_url: &str) -> Self {
        Self::serve(ToolDatabase::create().await, kernel_url, true).await
    }

    /// Moves the clock of a tool started by [`Self::start_with_test_clock`].
    ///
    /// # Panics
    ///
    /// Panics if the tool has another clock.
    pub async fn advance(&self, duration: Duration) {
        let Server::InProcess(server) = &self.server else {
            panic!("the tool is served by its executable");
        };
        server.advance(duration).await;
    }

    async fn serve(database: ToolDatabase, kernel_url: &str, test_clock: bool) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
        let address = listener.local_addr().expect("an address");
        let configuration = configuration(&database, address, kernel_url);
        // The tool connects on the server's runtime, so that its connections
        // close when the server stops.
        let app = {
            let (url, configuration) = (database.url().to_owned(), configuration.clone());
            async move {
                let pool = DATABASE
                    .open(&url)
                    .await
                    .expect("the test database is reachable");
                let state = ToolState::load(pool, configuration)
                    .await
                    .expect("a signing key");
                provatia_service::app(&state)
            }
        };
        let server = if test_clock {
            LocalServer::serve_with_test_clock(listener, app).await
        } else {
            LocalServer::serve(listener, app).await
        }
        .expect("the tool's address");
        let platform = platform_registering(&configuration).await;
        Self {
            server: Server::InProcess(server),
            database,
            configuration,
            platform,
        }
    }

    /// Serves the tool as `provatia-lti-tool serve` at `executable` does,
    /// keeping what it writes to its standard output, on a database of its
    /// own as a client of the kernel at `kernel_url`, with a learning
    /// platform that has registered it and that the tool has registered,
    /// bound to the tenant of `credential`, before it starts, and with the
    /// further environment variables `variables`.
    ///
    /// # Panics
    ///
    /// Panics if the database, a local port, the learning platform, or the
    /// executable cannot be set up, or the tool does not answer within 30
    /// seconds of its start.
    pub async fn serve_executable(
        kernel_url: &str,
        credential: &str,
        executable: &str,
        variables: &[(&str, &str)],
    ) -> (Self, RegistrationId) {
        let database = ToolDatabase::create().await;
        let address = free_address();
        let configuration = configuration(&database, address, kernel_url);
        let platform = platform_registering(&configuration).await;
        let registration = register(&database, &platform, CLIENT_ID, credential).await;
        let mut command = command(&database, &configuration, executable, &["serve"]);
        command
            .env(configuration::LISTEN_ADDRESS, address.to_string())
            .envs(variables.iter().copied());
        let installation = Self {
            server: Server::Executable(ServedExecutable::spawn(&mut command)),
            database,
            configuration,
            platform,
        };
        installation.wait_until_serving().await;
        (installation, registration)
    }

    /// What the tool's executable has written to its standard output, its
    /// log records, one per line.
    ///
    /// # Panics
    ///
    /// Panics if the tool is not served by its executable.
    #[must_use]
    pub fn logs(&self) -> String {
        let Server::Executable(served) = &self.server else {
            panic!("the tool is not served by its executable");
        };
        served.output()
    }

    /// Sends `SIGTERM` to the tool's executable, as an orchestrator stopping
    /// it does.
    ///
    /// # Panics
    ///
    /// Panics if the tool is not served by its executable, or `kill` fails.
    pub fn terminate(&self) {
        let Server::Executable(served) = &self.server else {
            panic!("the tool is not served by its executable");
        };
        let sent = provatia_service_testing::output(
            Command::new("kill").args(["-TERM", &served.child.id().to_string()]),
        )
        .expect("kill runs");
        assert!(sent.status.success(), "the tool is sent SIGTERM");
    }

    /// Kills the tool's executable, which ends in the middle of what it
    /// does.
    ///
    /// # Panics
    ///
    /// Panics if the tool is not served by its executable, or it cannot be
    /// killed.
    pub fn kill(&mut self) {
        let Server::Executable(served) = &mut self.server else {
            panic!("the tool is not served by its executable");
        };
        served.child.kill().expect("the tool is killed");
        served.child.wait().expect("the tool has ended");
    }

    /// Serves the tool at `executable` again, once the one before has ended,
    /// at the same address, on the same database, and with the further
    /// environment variables `variables`.
    ///
    /// # Panics
    ///
    /// Panics if the tool does not answer within 30 seconds of its start.
    pub async fn serve_again(&mut self, executable: &str, variables: &[(&str, &str)]) {
        let launch = &self.configuration.public_urls.launch;
        let address = launch.socket_addrs(|| None).expect("the tool's address")[0];
        let mut command = command(&self.database, &self.configuration, executable, &["serve"]);
        command
            .env(configuration::LISTEN_ADDRESS, address.to_string())
            .envs(variables.iter().copied());
        self.server = Server::Executable(ServedExecutable::spawn(&mut command));
        self.wait_until_serving().await;
    }

    /// The exit status of the tool's executable once it has exited. Nothing
    /// announces an exit, so the process is checked every 100 ms, until
    /// `deadline`.
    ///
    /// # Panics
    ///
    /// Panics if the tool is not served by its executable, or it has not
    /// exited by `deadline`.
    pub fn exit_status_within(&mut self, deadline: Duration) -> ExitStatus {
        let Server::Executable(served) = &mut self.server else {
            panic!("the tool is not served by its executable");
        };
        let until = Instant::now() + deadline;
        loop {
            if let Some(status) = served.child.try_wait().expect("the tool's status") {
                return status;
            }
            assert!(Instant::now() < until, "the tool exits within {deadline:?}");
            thread::sleep(Duration::from_millis(100));
        }
    }

    /// Runs the tool's executable, at `executable`, with `arguments`,
    /// configured as the served tool is, and returns what it did. A test
    /// binary of `provatia-lti-tool` names the executable with
    /// `env!("CARGO_BIN_EXE_provatia-lti-tool")`.
    ///
    /// # Panics
    ///
    /// Panics if the executable cannot run within the total timeout of
    /// `provatia_service_testing::output`.
    #[must_use]
    pub fn run(&self, executable: &str, arguments: &[&str]) -> Output {
        provatia_service_testing::output(&mut self.command(executable, arguments))
            .expect("the tool's executable runs")
    }

    /// The command that [`Self::run`] runs.
    #[must_use]
    pub fn command(&self, executable: &str, arguments: &[&str]) -> Command {
        command(&self.database, &self.configuration, executable, arguments)
    }

    /// Waits until the tool answers its configuration document. Nothing
    /// announces that an executable listens, so the document is requested
    /// every 100 ms, until a deadline of 30 seconds.
    async fn wait_until_serving(&self) {
        let url = self.configuration.public_urls.configuration.clone();
        let serving = async {
            loop {
                let answer = http_client().get(url.clone()).send().await;
                if answer.is_ok_and(|answer| answer.status().is_success()) {
                    return;
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        };
        tokio::time::timeout(Duration::from_secs(30), serving)
            .await
            .unwrap_or_else(|_| panic!("the tool serves within 30 seconds: {}", self.logs()));
    }

    /// Registers the learning platform with the tool, bound to the tenant of
    /// `credential`.
    ///
    /// # Panics
    ///
    /// Panics if `credential` is not an API credential, or the registration
    /// cannot be stored.
    pub async fn register_platform(&self, credential: &str) -> RegistrationId {
        register(&self.database, &self.platform, CLIENT_ID, credential).await
    }

    /// Registers the learning platform with the tool a second time, as the
    /// client [`SECOND_CLIENT_ID`], bound to the tenant of `credential`.
    ///
    /// # Panics
    ///
    /// Panics as [`Self::register_platform`] does.
    pub async fn register_platform_again(&self, credential: &str) -> RegistrationId {
        register(&self.database, &self.platform, SECOND_CLIENT_ID, credential).await
    }
}

/// An instructor's deep linking through the test learning platform, in a
/// browser of its own.
#[derive(Debug)]
pub struct DeepLinking {
    /// The browser, which carries the instructor's cookies.
    pub browser: Browser,
    /// The picker the deep linking request opened.
    pub picker: Page,
}

impl DeepLinking {
    /// Opens a deep linking request of an instructor from `platform` at the
    /// tool, and arrives at the tool's picker.
    ///
    /// # Panics
    ///
    /// Panics if a request fails, or the tool answers with no picker.
    pub async fn open(platform: &TestLearningPlatform) -> Self {
        Self::open_in(platform, None).await
    }

    /// As [`Self::open`], with the request naming the language `locale`.
    ///
    /// # Panics
    ///
    /// Panics as [`Self::open`] does.
    pub async fn open_in(platform: &TestLearningPlatform, locale: Option<&str>) -> Self {
        let browser = Browser::new();
        let request = DeepLinkingRequest {
            user: "instructor-1".to_owned(),
            role: Role::Instructor,
            locale: locale.map(str::to_owned),
            files_only: false,
        };
        let picker = browser
            .open(platform.deep_linking_url(&request))
            .await
            .expect("a picker");
        assert_eq!(picker.status, StatusCode::OK, "{}", picker.body);
        Self { browser, picker }
    }

    /// Posts `choice`, the fields of a form of the picker, and returns the
    /// tool's answer.
    ///
    /// # Panics
    ///
    /// Panics if the request fails.
    pub async fn choose(&self, choice: &[(&str, &str)]) -> Page {
        let submission = Submission {
            action: self.picker.url.clone(),
            fields: choice
                .iter()
                .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
                .collect(),
        };
        self.browser.submit(&submission).await.expect("an answer")
    }

    /// Posts the deep linking response that `answer`, the tool's page
    /// returning it, holds to the learning platform, as the page's script
    /// does, and returns the learning platform's page.
    ///
    /// # Panics
    ///
    /// Panics if `answer` holds no deep linking response, or the request
    /// fails.
    pub async fn return_response(&self, answer: &Page) -> Page {
        let field = |name: &str| {
            answer
                .body
                .split_once(&format!("{name}=\""))
                .and_then(|(_, rest)| rest.split_once('"'))
                .map_or_else(
                    || panic!("no {name} in {}", answer.body),
                    |(value, _)| value.replace("&amp;", "&"),
                )
        };
        let submission = Submission {
            action: Url::parse(&field("action")).expect("a return URL"),
            fields: vec![("JWT".to_owned(), field("name=\"JWT\" value"))],
        };
        self.browser.submit(&submission).await.expect("a page")
    }
}

/// How the tool is served.
#[derive(Debug)]
enum Server {
    /// In the test's process, until the server is dropped.
    InProcess(LocalServer),
    /// By its executable.
    Executable(ServedExecutable),
}

/// The tool's executable, serving, with what it writes to its standard
/// output. It is killed when dropped.
#[derive(Debug)]
struct ServedExecutable {
    child: Child,
    output: Arc<Mutex<Vec<u8>>>,
    reader: Option<JoinHandle<()>>,
}

impl ServedExecutable {
    /// Spawns `command`, keeping its standard output.
    fn spawn(command: &mut Command) -> Self {
        let mut child = command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .expect("the tool's executable starts");
        let mut stdout = child.stdout.take().expect("the executable's output");
        let output = Arc::new(Mutex::new(Vec::new()));
        let kept = Arc::clone(&output);
        let reader = thread::spawn(move || {
            let mut chunk = [0; 4096];
            // The pipe ends when the executable is killed; an error reading
            // it ends the output kept, which the test then shows.
            while let Ok(read @ 1..) = stdout.read(&mut chunk) {
                kept.lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .extend_from_slice(&chunk[..read]);
            }
        });
        Self {
            child,
            output,
            reader: Some(reader),
        }
    }

    /// What the executable has written so far.
    fn output(&self) -> String {
        let output = self.output.lock().unwrap_or_else(PoisonError::into_inner);
        String::from_utf8_lossy(&output).into_owned()
    }
}

impl Drop for ServedExecutable {
    fn drop(&mut self) {
        // An executable that has exited already cannot be killed, and is
        // reaped by the wait below.
        let _ = self.child.kill();
        let _ = self.child.wait();
        if let Some(reader) = self.reader.take() {
            // A reader that panicked has kept what it read before.
            let _ = reader.join();
        }
    }
}

/// Registers `platform` with the tool of `database` as the client
/// `client_id`, bound to the tenant of `credential`.
///
/// # Panics
///
/// Panics if `credential` is not an API credential, or the registration
/// cannot be stored.
async fn register(
    database: &ToolDatabase,
    platform: &TestLearningPlatform,
    client_id: &str,
    credential: &str,
) -> RegistrationId {
    let registration = Registration {
        platform: Platform {
            issuer: platform.issuer(),
            client_id: client_id.to_owned(),
            deployment_ids: vec![DEPLOYMENT_ID.to_owned()],
            key_set_url: platform.key_set_url(),
            authorization_url: platform.authorization_url(),
            token_url: platform.token_url(),
            token_audience: None,
        },
        api_credential: ApiCredential::new(credential.to_owned()).expect("an API credential"),
    };
    registrations::insert(&database.pool, &secret_keys(), &registration)
        .await
        .expect("a registration")
}

/// The command that runs the tool's executable, at `executable`, with
/// `arguments`, configured with `configuration` on `database`.
///
/// # Panics
///
/// Panics if the tool's public URL has no base.
fn command(
    database: &ToolDatabase,
    configuration: &Configuration,
    executable: &str,
    arguments: &[&str],
) -> Command {
    let urls = &configuration.public_urls;
    let base = urls.launch.join("./").expect("the tool's base URL");
    let mut command = Command::new(executable);
    command
        .args(arguments)
        .env(configuration::DATABASE_URL, database.url())
        .env(configuration::PUBLIC_URL, base.as_str())
        .env(
            configuration::KERNEL_URL,
            configuration.kernel_url.as_url().as_str(),
        )
        .env(
            configuration::PLAYER_DIRECTORY,
            &configuration.player_directory,
        )
        .env(configuration::SECRET_KEY, SECRET_KEY);
    command
}

/// A test learning platform that has registered the tool configured with
/// `configuration`.
///
/// # Panics
///
/// Panics if the learning platform cannot be started.
async fn platform_registering(configuration: &Configuration) -> TestLearningPlatform {
    let urls = &configuration.public_urls;
    TestLearningPlatform::start(
        TcpListener::bind("127.0.0.1:0").await.expect("a port"),
        Tool {
            client_id: CLIENT_ID.to_owned(),
            deployment_id: DEPLOYMENT_ID.to_owned(),
            login_url: urls.login.clone(),
            launch_url: urls.launch.clone(),
            key_set_url: urls.key_set.clone(),
        },
    )
    .await
    .expect("a learning platform")
}

/// The directory the tool serves as the player's bundle: in a suite against
/// the kernel that `PROVATIA_URL` names, the bundle that `pnpm build` writes;
/// in any other, which needs no player built, its hash sources alone.
#[must_use]
pub fn player_directory() -> &'static str {
    if env::var_os("PROVATIA_URL").is_some() {
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../packages/player/dist/bundle"
        )
    } else {
        concat!(env!("CARGO_MANIFEST_DIR"), "/player")
    }
}

/// A configuration of the tool on `database`, published at `address`, a
/// client of the kernel at `kernel_url`.
///
/// # Panics
///
/// Panics if the kernel's URL is not one the configuration accepts.
fn configuration(database: &ToolDatabase, address: SocketAddr, kernel_url: &str) -> Configuration {
    let public_url = format!("http://{address}/");
    let variables: Variables = [
        (configuration::DATABASE_URL, database.url()),
        (configuration::PUBLIC_URL, public_url.as_str()),
        (configuration::KERNEL_URL, kernel_url),
        (configuration::PLAYER_DIRECTORY, player_directory()),
        (configuration::SECRET_KEY, SECRET_KEY),
    ]
    .into_iter()
    .collect();
    Configuration::from_variables(&variables).expect("a configuration")
}
