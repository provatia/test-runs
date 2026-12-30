//! Installations for tests: each test gets databases of its own and an
//! object store of its own, a directory or a bucket of the S3-compatible
//! service, all removed when the test ends, and the migrations applied by
//! `provatia-kernel migrate`.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::PoisonError;
use std::time::Duration;

use object_store::aws::{AmazonS3, AmazonS3Builder};
use object_store::local::LocalFileSystem;
use object_store::{ClientOptions, ObjectStore, ObjectStoreExt};
use provatia_kernel::collection::{self, Collected};
use provatia_kernel::configuration::{self, Configuration, DatabaseName};
use provatia_kernel::database::Databases;
use provatia_kernel::instance::Instance;
use provatia_kernel::storage::Storage;
use provatia_kernel::tenancy::Directory;
use provatia_service::{Configured, Variables};
use provatia_service_testing::{
    CONNECT_TIMEOUT, LocalServer, TOTAL_TIMEOUT, TestDatabase, http_client, output, remove_on_drop,
};
use reqwest::Url;
use serde_json::Value;
use sqlx::PgPool;
use time::OffsetDateTime;
use tokio::net::TcpStream;
use tokio::sync::mpsc;
use uuid::Uuid;

use super::poll;
use super::sensitive::{self, Sensitive, Texts};

/// The longest a `provatia-kernel serve` process takes to announce its
/// address, or to exit once interrupted.
const PROCESS_DEADLINE: Duration = Duration::from_secs(30);

/// The variable naming the S3-compatible service of the tests that store in
/// a bucket.
const S3_ENDPOINT: &str = "PROVATIA_TEST_S3_ENDPOINT";

/// The variables whose values a kernel's records may not hold: the keys CAT
/// engine credentials are sealed with.
const SECRET_VARIABLES: [&str; 2] = [
    configuration::CAT_CREDENTIAL_KEY,
    configuration::SECOND_CAT_CREDENTIAL_KEY,
];

/// The kernel's binary of this build.
const KERNEL_BINARY: &str = env!("CARGO_BIN_EXE_provatia-kernel");

/// The pool size of each instance of an installation whose test sets none,
/// so that a test's connections stay within the bound `docs/testing.md`
/// derives the test server's `max_connections` from. With the default of
/// 32, no instance serving a test of the suite held more than 11
/// connections to a database: its pool, at least one connection of the
/// tenant directory's pool, and the two of its notifications, so a pool of
/// 8 holds what the most demanding test uses.
const POOL_SIZE: &str = "8";

/// The object store backends of the kernel, on each of which the tests of
/// storage run.
pub(crate) const BACKENDS: [Backend; 2] = [Backend::Filesystem, Backend::S3];

/// Where an installation stores binary content.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Backend {
    /// A directory of the local filesystem.
    Filesystem,
    /// A bucket of the S3-compatible service `PROVATIA_TEST_S3_ENDPOINT`
    /// names.
    S3,
}

/// The databases of an installation of the kernel, each by the name it is
/// configured under, and its object store.
pub(crate) struct Installation {
    databases: Vec<InstalledDatabase>,
    object_store: InstalledObjectStore,
    /// What the clients of its kernels sent or received that the kernels'
    /// records may not hold.
    sensitive: Sensitive,
}

impl Installation {
    /// An installation with the one database `main`, storing in a directory.
    pub(crate) async fn new() -> Self {
        Self::with_databases(&[DatabaseName::main()]).await
    }

    /// An installation with the one database `main`, storing on `backend`.
    pub(crate) async fn on_backend(backend: Backend) -> Self {
        Self::with(&[DatabaseName::main()], backend).await
    }

    /// An installation with a migrated database for each name, the first
    /// being `main`, storing in a directory.
    pub(crate) async fn with_databases(names: &[DatabaseName]) -> Self {
        Self::with(names, Backend::Filesystem).await
    }

    /// [`Self::with_databases`], storing on `backend`.
    pub(crate) async fn with(names: &[DatabaseName], backend: Backend) -> Self {
        assert_eq!(
            names.first(),
            Some(&DatabaseName::main()),
            "the first database is main"
        );
        let mut databases = Vec::with_capacity(names.len());
        for name in names {
            databases.push((name.clone(), TestDatabase::create().await));
        }
        Self::migrated(databases, backend).await
    }

    /// An installation with the one database `main`, whose clock is `shift`,
    /// as [`TestDatabase::create_with_clock_off`] takes it, off that of the
    /// kernel's computer.
    pub(crate) async fn with_clock_off(shift: &str) -> Self {
        let database = TestDatabase::create_with_clock_off(shift).await;
        Self::migrated(vec![(DatabaseName::main(), database)], Backend::Filesystem).await
    }

    /// An installation with the one database `main`, whose user is no
    /// superuser, as `docs/installing.md#on-one-machine` has it.
    pub(crate) async fn without_superuser() -> Self {
        // The server has the kernel's roles from here on.
        drop(Self::new().await);
        let database = TestDatabase::create_as_installed().await;
        Self::migrated(vec![(DatabaseName::main(), database)], Backend::Filesystem).await
    }

    /// The installation as its backup restores it on other databases and
    /// another object store: each database dumped, and then every object
    /// copied, as `docs/operating.md#backup` describes.
    pub(crate) async fn restored(&self) -> Self {
        let mut databases = Vec::with_capacity(self.databases.len());
        for installed in &self.databases {
            let database = installed.database.restored().await;
            databases.push(InstalledDatabase {
                name: installed.name.clone(),
                pool: database.pool(),
                database,
            });
        }
        let restored = Self {
            databases,
            object_store: match &self.object_store {
                InstalledObjectStore::Directory(_) => {
                    InstalledObjectStore::Directory(ObjectStoreDirectory::new())
                }
                InstalledObjectStore::Bucket(_) => {
                    InstalledObjectStore::Bucket(TestBucket::create().await)
                }
            },
            sensitive: Sensitive::default(),
        };
        for key in self.objects_under("").await {
            let object = self
                .object_store
                .client()
                .get(&object_store::path::Path::from(key.as_str()))
                .await
                .expect("the object is read");
            let bytes = object.bytes().await.expect("the object is read whole");
            restored.store_object(&key, &bytes).await;
        }
        restored
    }

    /// The key of each object of the installation's tenants, in order.
    pub(crate) async fn stored_objects(&self) -> Vec<String> {
        self.objects_under("tenants/").await
    }

    /// The key of each object of the installation's object store whose key
    /// begins with `prefix`, in order.
    pub(crate) async fn objects_under(&self, prefix: &str) -> Vec<String> {
        let mut objects: Vec<String> = listed(self.object_store.client().as_ref())
            .await
            .expect("the object store is listed")
            .into_iter()
            .map(|path| path.to_string())
            .filter(|key| key.starts_with(prefix))
            .collect();
        objects.sort();
        objects
    }

    /// The variables that configure the installation's object store.
    pub(crate) fn object_store_variables(&self) -> Vec<(String, String)> {
        self.object_store.variables()
    }

    /// The directory of the installation's object store, which is a
    /// directory.
    pub(crate) fn object_store_directory(&self) -> &Path {
        let InstalledObjectStore::Directory(directory) = &self.object_store else {
            panic!("the installation stores its objects in a directory")
        };
        &directory.0
    }

    /// Unmounts the installation's object store, which is a directory: its
    /// objects are gone, and an empty mount point is in its place.
    pub(crate) fn unmount_object_store(&self) -> Unmounted {
        let mount_point = self.object_store_directory().to_owned();
        let directory = mount_point.with_extension("unmounted");
        std::fs::rename(&mount_point, &directory).expect("the directory is moved away");
        std::fs::create_dir(&mount_point).expect("its mount point stays");
        Unmounted {
            directory,
            mount_point,
        }
    }

    /// The time by the clock of the installation's object store, as of an
    /// object written now: a service in another machine has a clock of its
    /// own.
    pub(crate) async fn object_store_now(&self) -> OffsetDateTime {
        let store = self.object_store.client();
        let probe = object_store::path::Path::from("clock");
        store
            .put(&probe, Vec::new().into())
            .await
            .expect("an object is stored");
        let written = store.head(&probe).await.expect("the object is read");
        store.delete(&probe).await.expect("the object is deleted");
        OffsetDateTime::from(std::time::SystemTime::from(written.last_modified))
    }

    /// Stores `bytes` as the object of the key `key` in the installation's
    /// object store, as a request whose commit failed leaves one that no
    /// row names.
    pub(crate) async fn store_object(&self, key: &str, bytes: &[u8]) {
        self.object_store
            .client()
            .put(&object_store::path::Path::from(key), bytes.to_vec().into())
            .await
            .expect("the object is stored");
    }

    /// Removes the object of the key `key` from the installation's object
    /// store.
    pub(crate) async fn delete_object(&self, key: &str) {
        self.object_store
            .client()
            .delete(&object_store::path::Path::from(key))
            .await
            .expect("the object is removed");
    }

    pub(crate) fn database(&self, name: &DatabaseName) -> &TestDatabase {
        &self.installed(name).database
    }

    /// A pool of connections to the database configured as `name`, as the
    /// test server's user, whom row-level security does not limit.
    pub(crate) fn pool(&self, name: &DatabaseName) -> PgPool {
        self.installed(name).pool.clone()
    }

    /// Creates a tenant whose data the database configured as `database`
    /// holds, returning its identifier.
    pub(crate) fn create_tenant(&self, database: &DatabaseName) -> String {
        self.run(&[
            "tenant",
            "create",
            "--name",
            "Example School",
            "--database",
            database.as_str(),
        ])
    }

    /// Issues `tenant` an API credential with `scopes`, returning the
    /// credential.
    pub(crate) fn issue_credential(&self, tenant: &str, scopes: &[&str]) -> String {
        self.run(&issue_arguments(tenant, scopes))
    }

    /// Issues `tenant` an API credential with `scopes`, whether or not
    /// another starts attempts already, returning the credential.
    pub(crate) fn issue_another_credential(&self, tenant: &str, scopes: &[&str]) -> String {
        let mut arguments = issue_arguments(tenant, scopes);
        arguments.push("--even-if-another-starts-attempts");
        self.run(&arguments)
    }

    /// Creates a tenant on `main` and issues it an API credential with
    /// `scopes`, returning the credential.
    pub(crate) fn credential(&self, scopes: &[&str]) -> String {
        let tenant = self.create_tenant(&DatabaseName::main());
        self.issue_credential(&tenant, scopes)
    }

    /// Starts `provatia-kernel serve` on a free local port, configured with the
    /// installation's databases and `variables`.
    pub(crate) async fn spawn(&self, variables: &[(&str, &str)]) -> KernelProcess {
        let mut environment = self.variables();
        environment.extend(
            variables
                .iter()
                .map(|(name, value)| ((*name).to_owned(), (*value).to_owned())),
        );
        self.spawn_with(Path::new(KERNEL_BINARY), environment).await
    }

    /// Starts `serve` of `binary`, a build of the kernel, as [`Self::spawn`]
    /// starts this build's.
    pub(crate) async fn spawn_build(&self, binary: &Path) -> KernelProcess {
        self.spawn_with(binary, self.variables()).await
    }

    /// What the clients of the installation's kernels sent or received that
    /// its records may not hold.
    pub(crate) fn sensitive_texts(&self) -> Texts {
        self.sensitive.texts()
    }

    /// The installation's databases, connected as the kernel connects them.
    pub(crate) async fn databases(&self) -> Databases {
        connect(&self.configuration()).await
    }

    /// Returns once an instance has ended the run of the leased work `work`,
    /// by its name in `leases`, that it begins as it starts. The next is half
    /// an hour or a day later, so that what a test then does is the test's.
    pub(crate) async fn first_run_ended(&self, work: &str) {
        let main = self.pool(&DatabaseName::main());
        let ended = poll(
            async || {
                sqlx::query_scalar::<_, bool>(
                    "SELECT EXISTS (SELECT FROM leases WHERE name = $1 AND ran_at IS NOT NULL)",
                )
                .bind(work)
                .fetch_one(&main)
                .await
                .expect("the lease is read")
            },
            |ended| *ended,
        )
        .await;
        assert!(ended, "an instance runs {work} as it starts");
    }

    /// Collects the installation's object store as the kernel does, with
    /// every object last written before `written_before` old enough to be
    /// removed when no row names it.
    pub(crate) async fn collect(&self, written_before: OffsetDateTime) -> Collected {
        let configuration = self.configuration();
        let directory = Directory::new(connect(&configuration).await);
        let main = directory.databases().main().pool();
        let storage = Storage::open(&configuration.object_store, main)
            .await
            .expect("the object store opens");
        collection::collect(&directory, &storage, written_before)
            .await
            .expect("the object store is collected")
    }

    /// Serves the API at a free local port until the returned server is
    /// dropped, which closes the kernel's connections.
    pub(crate) async fn serve(&self) -> LocalServer {
        self.serve_configured(self.configuration()).await
    }

    /// [`Self::serve`], configured by `variables` besides the installation's
    /// own, which they take precedence over.
    pub(crate) async fn serve_with(&self, variables: &[(&str, &str)]) -> LocalServer {
        let mut configured: BTreeMap<_, _> = self.variables().into_iter().collect();
        configured.extend(
            variables
                .iter()
                .map(|(name, value)| ((*name).to_owned(), (*value).to_owned())),
        );
        let configuration = Configuration::from_variables(&configured.into_iter().collect())
            .expect("the configuration is valid");
        self.serve_configured(configuration).await
    }

    /// Runs `provatia-kernel` configured with the installation's databases,
    /// which must fail, returning its standard error.
    pub(crate) fn run_failing(&self, arguments: &[&str]) -> String {
        self.run_ending_with(1, arguments)
    }

    /// [`Self::run_failing`], for a command that must refuse, having changed
    /// nothing.
    pub(crate) fn run_refused(&self, arguments: &[&str]) -> String {
        self.run_ending_with(2, arguments)
    }

    /// The command `provatia-kernel` with `arguments`, configured with the
    /// installation's variables.
    pub(crate) fn command(&self, arguments: &[&str]) -> Command {
        let mut command = kernel_binary_command(arguments);
        command.envs(self.variables());
        command
    }

    /// Runs `provatia-kernel`, a command other than `serve`, configured with
    /// the installation's database URLs alone, returning its standard output.
    pub(crate) fn run(&self, arguments: &[&str]) -> String {
        let mut environment = self.variables();
        environment.retain(|(name, _)| name.starts_with(configuration::DATABASE_URL));
        Self::run_with(Path::new(KERNEL_BINARY), arguments, environment)
    }

    /// The JSON objects that [`Self::run`] prints, each on a line of its own.
    pub(crate) fn objects(&self, arguments: &[&str]) -> Vec<Value> {
        self.run(arguments)
            .lines()
            .map(|line| serde_json::from_str(line).expect("each line is a JSON object"))
            .collect()
    }

    /// [`Self::run`], configured with the installation's object store too.
    pub(crate) fn run_with_stores(&self, arguments: &[&str]) -> String {
        self.run_build(Path::new(KERNEL_BINARY), arguments)
    }

    /// Runs `binary`, a build of the kernel, configured with every variable
    /// of the installation, returning its standard output.
    pub(crate) fn run_build(&self, binary: &Path, arguments: &[&str]) -> String {
        Self::run_with(binary, arguments, self.variables())
    }

    /// An installation with `databases`, which it migrates, storing on
    /// `backend`.
    async fn migrated(databases: Vec<(DatabaseName, TestDatabase)>, backend: Backend) -> Self {
        let databases = databases
            .into_iter()
            .map(|(name, database)| InstalledDatabase {
                name,
                pool: database.pool(),
                database,
            })
            .collect();
        let object_store = match backend {
            Backend::Filesystem => InstalledObjectStore::Directory(ObjectStoreDirectory::new()),
            Backend::S3 => InstalledObjectStore::Bucket(TestBucket::create().await),
        };
        let installation = Self {
            databases,
            object_store,
            sensitive: Sensitive::default(),
        };
        installation.run(&["migrate"]);
        installation
    }

    /// Starts `serve` of `binary`, a build of the kernel, on a free local
    /// port, with `environment`, and registers what its records may not
    /// hold of the installation's.
    async fn spawn_with(&self, binary: &Path, environment: Vec<(String, String)>) -> KernelProcess {
        let secrets: Vec<String> = environment
            .iter()
            .filter(|(name, _)| SECRET_VARIABLES.contains(&name.as_str()))
            .map(|(_, value)| value.clone())
            .collect();
        let mut child = kernel_command(binary, &["serve"])
            .envs(environment)
            .env(configuration::LISTEN_ADDRESS, "127.0.0.1:0")
            .stdout(Stdio::piped())
            .spawn()
            .expect("provatia-kernel serve starts");
        let stdout = child.stdout.take().expect("the standard output is piped");
        let (lines, mut received) = mpsc::unbounded_channel();
        std::thread::spawn(move || {
            // Reading fails only once the process has closed its output,
            // which `stop` waits for.
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if lines.send(line).is_err() {
                    break;
                }
            }
        });
        // The records logged before the kernel listens, such as a warning
        // about its configuration, are kept with the later ones.
        let mut lines = Vec::new();
        let record = tokio::time::timeout(PROCESS_DEADLINE, async {
            while let Some(line) = received.recv().await {
                let record: Value = serde_json::from_str(&line).expect("a log record is JSON");
                lines.push(line);
                if record["message"] == "listening" {
                    return record;
                }
            }
            panic!("the kernel exits before it logs that it listens: {lines:?}")
        })
        .await
        .unwrap_or_else(|_| panic!("the kernel listens within {PROCESS_DEADLINE:?}"));
        let address = record["address"]
            .as_str()
            .expect("the record names the address");
        let url = Url::parse(&format!("http://{address}/")).expect("a local URL");
        self.sensitive.serve(&url);
        for secret in &secrets {
            sensitive::register(&url, secret);
        }
        KernelProcess {
            url,
            child,
            lines,
            received,
            sensitive: self.sensitive.texts(),
        }
    }

    /// Serves the API as `configuration` configures it, as [`Self::serve`]
    /// does, registering what is sent to it as the installation's.
    async fn serve_configured(&self, configuration: Configuration) -> LocalServer {
        // The kernel connects on the server's runtime, so that its
        // connections close when the server stops.
        let server = LocalServer::start(async move {
            let directory = Directory::new(connect(&configuration).await);
            let main = directory.databases().main().pool();
            let storage = Storage::open(&configuration.object_store, main)
                .await
                .expect("the object store opens");
            let instance = Instance::new(directory, storage, &configuration)
                .await
                .expect("the kernel instance starts on the test databases");
            provatia_service::app(&instance)
        })
        .await;
        self.sensitive.serve(server.url());
        server
    }

    /// Runs `provatia-kernel` configured with the installation's databases,
    /// which must exit with `status`, returning its standard error.
    fn run_ending_with(&self, status: i32, arguments: &[&str]) -> String {
        let output = output(&mut self.command(arguments)).expect("provatia-kernel runs");
        assert_eq!(
            output.status.code(),
            Some(status),
            "provatia-kernel {arguments:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stderr).expect("provatia-kernel prints text")
    }

    /// Runs `binary`, a build of the kernel, with `arguments` and
    /// `environment`, returning its standard output.
    fn run_with(binary: &Path, arguments: &[&str], environment: Vec<(String, String)>) -> String {
        let output =
            output(kernel_command(binary, arguments).envs(environment)).expect("the kernel runs");
        assert!(
            output.status.success(),
            "{} {arguments:?} failed: {}",
            binary.display(),
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout)
            .expect("provatia-kernel prints text")
            .trim()
            .to_owned()
    }

    /// The installed database configured as `name`.
    fn installed(&self, name: &DatabaseName) -> &InstalledDatabase {
        self.databases
            .iter()
            .find(|installed| installed.name == *name)
            .unwrap_or_else(|| panic!("the installation has no database {name}"))
    }

    /// The configuration the installation's variables give.
    fn configuration(&self) -> Configuration {
        Configuration::from_variables(&self.variables().into_iter().collect::<Variables>())
            .expect("the configuration is valid")
    }

    /// The variables that configure the installation's databases, their pool
    /// size, and its object store.
    fn variables(&self) -> Vec<(String, String)> {
        self.databases
            .iter()
            .map(|InstalledDatabase { name, database, .. }| {
                let variable = if *name == DatabaseName::main() {
                    configuration::DATABASE_URL.to_owned()
                } else {
                    format!(
                        "{}{}",
                        configuration::DATABASE_URL_PREFIX,
                        name.as_str().to_ascii_uppercase()
                    )
                };
                (variable, database.url().to_owned())
            })
            .chain(self.object_store.variables())
            .chain([(
                configuration::DATABASE_POOL_SIZE.to_owned(),
                POOL_SIZE.to_owned(),
            )])
            .collect()
    }
}

/// A running `provatia-kernel serve` process, killed when dropped before it is
/// stopped, as when its test fails.
pub(crate) struct KernelProcess {
    /// The base URL of its API.
    pub(crate) url: Url,
    child: Child,
    lines: Vec<String>,
    received: mpsc::UnboundedReceiver<String>,
    /// What its records may not hold.
    sensitive: Texts,
}

impl KernelProcess {
    /// Interrupts the process as an operator would, waits for it to exit,
    /// and returns every line of its standard output.
    pub(crate) async fn stop(&mut self) -> Vec<String> {
        self.signal("-INT");
        self.exited().await
    }

    /// Sends the process `SIGTERM`, as an orchestrator stopping it does.
    pub(crate) fn terminate(&self) {
        self.signal("-TERM");
    }

    /// Has the process stand still, as one does whose machine is suspended.
    pub(crate) fn freeze(&self) {
        self.signal("-STOP");
    }

    /// Has the process go on where it stood still.
    pub(crate) fn thaw(&self) {
        self.signal("-CONT");
    }

    /// Returns once the process refuses a new connection, as it does once a
    /// signal has stopped it serving.
    pub(crate) async fn refuses_connections(&self) {
        let address = *self
            .url
            .socket_addrs(|| None)
            .expect("the kernel's address")
            .first()
            .expect("the kernel has an address");
        let refused = poll(
            async || {
                // A connection that does not open within the timeout is not
                // refused either.
                matches!(
                    tokio::time::timeout(CONNECT_TIMEOUT, TcpStream::connect(address)).await,
                    Ok(Err(_))
                )
            },
            |refused| *refused,
        )
        .await;
        assert!(refused, "the kernel refuses new connections");
    }

    /// Waits for the process to exit, which it must do successfully with a
    /// log that holds nothing registered as what it may not, and returns
    /// every line of its standard output.
    pub(crate) async fn exited(&mut self) -> Vec<String> {
        tokio::time::timeout(PROCESS_DEADLINE, async {
            while let Some(line) = self.received.recv().await {
                self.lines.push(line);
            }
        })
        .await
        .unwrap_or_else(|_| panic!("the kernel exits within {PROCESS_DEADLINE:?}"));
        let status = self.child.wait().expect("the kernel exits");
        assert!(status.success(), "the kernel exits successfully: {status}");
        let lines = std::mem::take(&mut self.lines);
        self.assert_undisclosed(&lines.iter().map(String::as_bytes).collect::<Vec<_>>());
        lines
    }

    /// Whether `text` is registered as what the process's records may not
    /// hold.
    pub(crate) fn registers(&self, text: &str) -> bool {
        self.sensitive
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .contains(text)
    }

    /// Fails if a record of `records`, a line of the process's log or the
    /// body of an export it sent, holds a text registered as what it may
    /// not.
    pub(crate) fn assert_undisclosed(&self, records: &[&[u8]]) {
        assert_eq!(
            sensitive::disclosed(&self.sensitive, records),
            Vec::<String>::new(),
            "the kernel's records hold nothing they may not"
        );
    }

    /// Sends the process the signal `option` names to `kill`.
    fn signal(&self, option: &str) {
        let sent = output(Command::new("kill").args([option, &self.child.id().to_string()]))
            .expect("kill runs");
        assert!(sent.status.success(), "the kernel is sent {option}");
    }
}

impl Drop for KernelProcess {
    fn drop(&mut self) {
        if matches!(self.child.try_wait(), Ok(None)) {
            // `kill` and `wait` fail only for a process that has already
            // exited.
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
        // A failing test shows what the kernel logged, such as the cause of
        // an answer 500, which a CI run keeps only in the test's output.
        if std::thread::panicking() {
            while let Ok(line) = self.received.try_recv() {
                self.lines.push(line);
            }
            for line in &self.lines {
                eprintln!("{line}");
            }
        }
    }
}

/// The kernel's binary run with `arguments`, in an environment holding no
/// variable until the caller adds some.
pub(crate) fn kernel_binary_command(arguments: &[&str]) -> Command {
    kernel_command(Path::new(KERNEL_BINARY), arguments)
}

/// The base URL of the S3-compatible service of the tests, which
/// `PROVATIA_TEST_S3_ENDPOINT` names.
pub(crate) fn test_s3_endpoint() -> String {
    std::env::var(S3_ENDPOINT).unwrap_or_else(|_| {
        panic!(
            "{S3_ENDPOINT} is not set: set it to the base URL of an S3-compatible service, \
             as docs/testing.md describes"
        )
    })
}

/// The arguments of the command that issues `tenant` an API credential with
/// `scopes`.
fn issue_arguments<'a>(tenant: &'a str, scopes: &[&'a str]) -> Vec<&'a str> {
    let mut arguments = vec!["credential", "issue", "--tenant", tenant];
    for scope in scopes {
        arguments.extend(["--scope", scope]);
    }
    arguments
}

/// [`kernel_binary_command`], of `binary`, a build of the kernel.
fn kernel_command(binary: &Path, arguments: &[&str]) -> Command {
    let mut command = Command::new(binary);
    command.args(arguments).env_clear();
    command
}

/// The databases `configuration` names, connected as the kernel connects
/// them.
async fn connect(configuration: &Configuration) -> Databases {
    Databases::connect(&configuration.databases, configuration.database_pool_size)
        .await
        .expect("the test databases are reachable")
}

/// A database of an installation, with the name it is configured under and
/// a pool of the test server's connections to it.
struct InstalledDatabase {
    name: DatabaseName,
    database: TestDatabase,
    pool: PgPool,
}

enum InstalledObjectStore {
    Directory(ObjectStoreDirectory),
    Bucket(TestBucket),
}

impl InstalledObjectStore {
    fn client(&self) -> Box<dyn ObjectStore> {
        match self {
            InstalledObjectStore::Directory(directory) => Box::new(
                LocalFileSystem::new_with_prefix(&directory.0)
                    .expect("the object store directory opens"),
            ),
            InstalledObjectStore::Bucket(bucket) => Box::new(
                bucket_client(&bucket.endpoint, &bucket.name)
                    .expect("the bucket's client is built"),
            ),
        }
    }

    /// The variables that configure the object store.
    fn variables(&self) -> Vec<(String, String)> {
        match self {
            InstalledObjectStore::Directory(directory) => vec![(
                configuration::OBJECT_STORE_URL.to_owned(),
                format!("file://{}", directory.0.display()),
            )],
            InstalledObjectStore::Bucket(bucket) => [
                (
                    configuration::OBJECT_STORE_URL,
                    format!("s3://{}", bucket.name),
                ),
                (configuration::S3_ENDPOINT, bucket.endpoint.clone()),
                (configuration::S3_ACCESS_KEY_ID, "provatia".to_owned()),
                (configuration::S3_SECRET_ACCESS_KEY, "provatia".to_owned()),
            ]
            .map(|(name, value)| (name.to_owned(), value))
            .into(),
        }
    }
}

/// A bucket of the S3-compatible service `PROVATIA_TEST_S3_ENDPOINT` names,
/// created for one installation, whose requests are signed with the
/// credential `provatia`, and emptied and deleted when this is dropped.
struct TestBucket {
    endpoint: String,
    name: String,
}

impl TestBucket {
    /// Creates a bucket of a name no other installation has.
    async fn create() -> Self {
        let endpoint = test_s3_endpoint();
        let name = format!("provatia-test-{}", Uuid::now_v7().simple());
        let response = http_client()
            .put(format!("{endpoint}/{name}"))
            .send()
            .await
            .expect("the S3-compatible service answers");
        assert!(
            response.status().is_success(),
            "the bucket {name} is created: {}",
            response.status()
        );
        Self { endpoint, name }
    }
}

impl Drop for TestBucket {
    fn drop(&mut self) {
        let (endpoint, name) = (self.endpoint.clone(), self.name.clone());
        remove_on_drop(&format!("the bucket {name}"), move || async move {
            empty(&endpoint, &name).await?;
            // The service deletes only an empty bucket.
            http_client()
                .delete(format!("{endpoint}/{name}"))
                .send()
                .await?
                .error_for_status()?;
            Ok(())
        });
    }
}

/// Deletes every object of the bucket `name` of the service at `endpoint`.
async fn empty(endpoint: &str, name: &str) -> Result<(), object_store::Error> {
    let store = bucket_client(endpoint, name)?;
    for object in listed(&store).await? {
        store.delete(&object).await?;
    }
    Ok(())
}

/// A client of the bucket `name` of the service at `endpoint`, signing with
/// the credential `provatia`.
fn bucket_client(endpoint: &str, name: &str) -> Result<AmazonS3, object_store::Error> {
    AmazonS3Builder::new()
        .with_endpoint(endpoint)
        .with_bucket_name(name)
        .with_access_key_id("provatia")
        .with_secret_access_key("provatia")
        .with_client_options(
            ClientOptions::new()
                .with_allow_http(true)
                .with_connect_timeout(CONNECT_TIMEOUT)
                .with_timeout(TOTAL_TIMEOUT),
        )
        .build()
}

/// The key of every object of `store`.
async fn listed(
    store: &dyn ObjectStore,
) -> Result<Vec<object_store::path::Path>, object_store::Error> {
    // `list` streams the objects under every prefix (object_store,
    // `ObjectStore::list`). The stream is polled with `poll_fn`, since the
    // kernel depends on no crate of stream helpers.
    let mut objects = store.list(None);
    let mut keys = Vec::new();
    while let Some(object) =
        std::future::poll_fn(|context| objects.as_mut().poll_next(context)).await
    {
        keys.push(object?.location);
    }
    Ok(keys)
}

/// A directory, removed when the test ends, that serves as an
/// installation's object store.
struct ObjectStoreDirectory(PathBuf);

impl ObjectStoreDirectory {
    fn new() -> Self {
        let directory =
            std::env::temp_dir().join(format!("provatia-test-objects-{}", Uuid::now_v7().simple()));
        std::fs::create_dir(&directory).expect("the object store directory is created");
        Self(directory)
    }
}

impl Drop for ObjectStoreDirectory {
    fn drop(&mut self) {
        if std::fs::remove_dir_all(&self.0).is_err() {
            eprintln!(
                "the object store directory {} was not removed",
                self.0.display()
            );
        }
    }
}

/// The directory that [`Installation::unmount_object_store`] took away.
pub(crate) struct Unmounted {
    directory: PathBuf,
    mount_point: PathBuf,
}

impl Unmounted {
    /// Mounts the directory again; how many files and directories were made
    /// at its mount point meanwhile.
    pub(crate) fn mount(self) -> usize {
        let made = std::fs::read_dir(&self.mount_point)
            .expect("the mount point is read")
            .count();
        std::fs::remove_dir_all(&self.mount_point).expect("the mount point is removed");
        std::fs::rename(&self.directory, &self.mount_point).expect("the directory is back");
        made
    }
}
