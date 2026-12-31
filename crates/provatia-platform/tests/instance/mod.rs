//! Helpers that each test binary of the assessment platform includes: its
//! database, created for the test and migrated, whose commits a test can
//! make fail and whose statements it can read, with the commands of its
//! executable run on it; an instance served on a local port as a client of
//! a kernel, with the bundles of `bundles/` as its interfaces; the
//! executable served as a process of its own, and what it exports to a
//! collector; staff members invited, enrolled, and signed in to it; a stand-in
//! kernel that holds results; the documents of its reports, read; and the
//! answers of its API, each checked against
//! its description.

mod answer;
pub(crate) mod document;
pub(crate) mod exports;
pub(crate) mod results;
mod served;
mod staff;
pub(crate) mod staff_operations;
mod statements;
pub(crate) mod waiting;

pub(crate) use answer::{Answer, SendChecked};
pub(crate) use provatia_service_testing::wait_for_locks;
pub(crate) use served::{Served, readiness_once};
pub(crate) use staff::{
    DEVICE_COOKIE, Enrolled, PASSWORD, SESSION_COOKIE, clear_of_step_end, code_now, cookie_of,
    disclosed, session_of,
};

use std::process::Command;
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use provatia_kernel_client::{ApiCredential, KernelUrl, TenantId};
use provatia_platform::configuration::{self, Configuration};
use provatia_platform::database::{self, DATABASE, Database, organization_transaction};
use provatia_platform::id::{ExaminationId, OrganizationId};
use provatia_platform::kernel::{Kernel, Tenant};
use provatia_platform::organizations::{self, OrganizationName};
use provatia_platform::pages::Pages;
use provatia_platform::score_reports::document::ReportFonts;
use provatia_platform::score_reports::keys;
use provatia_platform::state::ApiState;
use provatia_service::sealing::{SealingKey, SealingKeys};
use provatia_service::{Configured, Variables};
use provatia_service_testing::{LocalServer, StatementLog, TestDatabase, database_now};
use reqwest::Url;
use sqlx::{AssertSqlSafe, PgConnection, PgPool};
use tokio::net::TcpListener;

/// The staff interface's base URL the tests serve the assessment platform
/// with.
pub(crate) const PUBLIC_URL: &str = "https://platform.example/";

/// The key the tests seal secrets under: 32 bytes in base64.
pub(crate) const SECRET_KEY: &str = "AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8=";

/// The bundle the tests serve as the staff interface: a page, and the hash
/// sources of the frame scripts a bundle of the player's elements carries.
pub(crate) const STAFF_INTERFACE_BUNDLE: &str =
    concat!(env!("CARGO_MANIFEST_DIR"), "/tests/instance/bundles/staff");

/// The bundle the tests serve as the candidate interface, as
/// [`STAFF_INTERFACE_BUNDLE`] is the staff interface's.
pub(crate) const CANDIDATE_INTERFACE_BUNDLE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/instance/bundles/candidate"
);

/// The fonts of the documents of score reports, as
/// `crates/provatia-platform/fonts/fetch-fonts.sh` fetches them.
pub(crate) const FONT_DIRECTORY: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/fonts/fetched");

/// The assessment platform's database, created for one test with the
/// migrations applied, and dropped when this is dropped.
#[derive(Debug)]
pub(crate) struct PlatformDatabase {
    /// A pool of connections to it.
    pub(crate) pool: PgPool,
    database: TestDatabase,
    /// The log of the statements sent to it, when the test reads them.
    log: Option<StatementLog>,
}

/// The command that runs the assessment platform's executable, at
/// `executable`, on the database at `url` as a client of the kernel at
/// `kernel_url`, with [`PUBLIC_URL`], [`SECRET_KEY`], the fonts, and the
/// bundles of the tests, and no other variable. A test binary of
/// `provatia-platform` names the executable with
/// `env!("CARGO_BIN_EXE_provatia-platform")`.
pub(crate) fn command(executable: &str, url: &str, kernel_url: &str) -> Command {
    let mut command = Command::new(executable);
    command
        .env_clear()
        .env(configuration::DATABASE_URL, url)
        .env(configuration::KERNEL_URL, kernel_url)
        .env(configuration::PUBLIC_URL, PUBLIC_URL)
        .env(configuration::SECRET_KEY, SECRET_KEY)
        .env(
            configuration::STAFF_INTERFACE_DIRECTORY,
            STAFF_INTERFACE_BUNDLE,
        )
        .env(
            configuration::CANDIDATE_INTERFACE_DIRECTORY,
            CANDIDATE_INTERFACE_BUNDLE,
        )
        .env(configuration::FONT_DIRECTORY, FONT_DIRECTORY);
    command
}

/// Applies the assessment platform's migrations to the database at `url`.
async fn migrate(url: &str) {
    DATABASE.migrate(url).await.expect("the migrations apply");
}

impl PlatformDatabase {
    /// `organization` with its tenant in the kernel at `kernel_url`, as the
    /// worker of another instance reaches both.
    pub(crate) async fn tenant(&self, organization: OrganizationId, kernel_url: &str) -> Tenant {
        let database = Database::open(self.pool.clone()).await.expect("an outbox");
        Tenant::new(database, kernel_at(kernel_url), organization)
    }

    /// Creates a database with the assessment platform's migrations.
    pub(crate) async fn create() -> Self {
        Self::open(TestDatabase::create_migrated(migrate).await, None).await
    }

    /// [`create`](Self::create), with a clock that is `shift`, as
    /// [`TestDatabase::create_with_clock_off`] takes it, off the instance's.
    pub(crate) async fn create_with_clock_off(shift: &str) -> Self {
        Self::migrated(TestDatabase::create_with_clock_off(shift).await).await
    }

    /// [`create`](Self::create), as the user of an installation, who is no
    /// superuser.
    pub(crate) async fn create_as_installed() -> Self {
        // The server has the platform's roles from here on.
        drop(Self::create().await);
        Self::migrated(TestDatabase::create_as_installed().await).await
    }

    /// [`create`](Self::create), in the locale `C`.
    ///
    /// # Panics
    ///
    /// Panics if the database cannot be created or migrated.
    pub(crate) async fn create_in_locale_c() -> Self {
        Self::migrated(TestDatabase::create_with_encoding("UTF8").await).await
    }

    /// [`create`](Self::create), of a database whose statements
    /// [`statements_of`](Self::statements_of) reads.
    pub(crate) async fn create_logged() -> Self {
        let database = TestDatabase::create_migrated(migrate).await;
        let log = StatementLog::start(&database).await;
        Self::open(database, Some(log)).await
    }

    /// `database` with the migrations applied.
    async fn migrated(database: TestDatabase) -> Self {
        migrate(database.url()).await;
        Self::open(database, None).await
    }

    /// `database`, which has the migrations, and `log`.
    async fn open(database: TestDatabase, log: Option<StatementLog>) -> Self {
        let pool = DATABASE
            .open(database.url())
            .await
            .expect("the test database is reachable");
        Self {
            pool,
            database,
            log,
        }
    }

    /// The database its backup restores.
    pub(crate) async fn restored(&self) -> Self {
        let database = self.database.restored().await;
        Self {
            pool: DATABASE
                .open(database.url())
                .await
                .expect("the restored database is reachable"),
            database,
            log: None,
        }
    }

    /// The database's URL.
    pub(crate) fn url(&self) -> &str {
        self.database.url()
    }

    /// The database's name.
    pub(crate) fn name(&self) -> &str {
        self.database.name()
    }

    /// Stores an organisation named `name`, bound to a tenant of its own
    /// that no kernel holds, for a test whose requests do not reach the
    /// kernel, as `organization create` stores one, and returns its
    /// identifier.
    pub(crate) async fn store_organization(&self, name: &str) -> OrganizationId {
        let tenant = provatia_api::Id::<UnheldTenant>::generate();
        self.bind_organization(name, &format!("pvk_{tenant}_{}", "0f".repeat(32)))
            .await
    }

    /// Stores an organisation named `name`, bound to the tenant of the API
    /// credential `credential` without asking the kernel, as `organization
    /// create` stores one, and returns its identifier.
    pub(crate) async fn bind_organization(&self, name: &str, credential: &str) -> OrganizationId {
        let credential = ApiCredential::new(credential.to_owned()).expect("an API credential");
        organizations::create(
            &self.pool,
            &sealing_key(),
            &name
                .parse::<OrganizationName>()
                .expect("an organisation's name"),
            &TenantId::from(credential.tenant().to_owned()),
            &credential,
        )
        .await
        .expect("the organisation is stored")
    }

    /// Lets `examination` issue score reports, and issues one of each attempt
    /// completed by now, as the queue does by the results of a kernel, which a
    /// suite may run without: numbered by the attempt's identifier, of the
    /// score 4 of 4.
    pub(crate) async fn issue_reports(
        &self,
        organization: OrganizationId,
        examination: ExaminationId,
    ) {
        let mut transaction = organization_transaction(&self.pool, organization)
            .await
            .expect("a transaction of the organisation");
        let now = database_now(&self.pool).await;
        let key = keys::insert(&mut transaction, &sealing_key(), organization, now)
            .await
            .expect("a report key");
        transaction.commit().await.expect("the key is stored");
        sqlx::query("UPDATE examinations SET score_reports = true WHERE examination_id = $1")
            .bind(examination.uuid())
            .execute(&self.pool)
            .await
            .expect("the examination issues reports");
        sqlx::query(
            "INSERT INTO score_reports (organization_id, report_number, entry_id, attempt_id, held,
                                        statement, report_key_id, issued_at)
             SELECT entry.organization_id, upper(left(md5(attempt.attempt_id), 16)), entry.entry_id,
                    attempt.attempt_id,
                    jsonb_build_object(
                        'organization_name', organization.name, 'examination', $2,
                        'examination_title', examination.title, 'name', record.name,
                        'reference', record.reference, 'entry_number', entry.number,
                        'completed_at', to_char(attempt.completed_at AT TIME ZONE 'UTC',
                                                'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"'),
                        'outcomes', '[{\"identifier\": \"SCORE\", \"value\": {\"base\": {\"float\": 4}},
                                       \"maximum\": 4}]'::jsonb),
                    repeat('e', 800), $3, now()
             FROM entries AS entry
             JOIN examinations AS examination USING (organization_id, examination_id)
             JOIN organization_directory AS organization USING (organization_id)
             JOIN candidate_records AS record USING (organization_id, candidate_record_id)
             JOIN entry_attempts AS attempt USING (organization_id, entry_id)
             WHERE entry.examination_id = $1 AND attempt.completed_at IS NOT NULL",
        )
        .bind(examination.uuid())
        .bind(examination.to_string())
        .bind(key.id)
        .execute(&self.pool)
        .await
        .expect("the reports are issued");
    }

    /// As [`command`], on this database.
    pub(crate) fn command(&self, executable: &str, kernel_url: &str) -> Command {
        command(executable, self.url(), kernel_url)
    }

    /// Lets the database accept connections or not, as
    /// [`TestDatabase::allow_connections`] does.
    pub(crate) async fn allow_connections(&self, allowed: bool) {
        self.database.allow_connections(allowed).await;
    }

    /// Leaves the database room on the disk or none, as
    /// [`TestDatabase::leave_room`] does.
    pub(crate) async fn leave_room(&self, room: bool) {
        self.database.leave_room(room).await;
    }

    /// Makes every transaction that inserts, updates, or deletes a row of
    /// `table` fail at its commit, until [`Self::allow_commits_writing`]:
    /// a request that asks the kernel and then commits its own change
    /// fails between the kernel's answer and its commit. A constraint
    /// trigger deferred to the commit raises the failure, so the statements
    /// before it succeed, as they do when the commit itself fails.
    pub(crate) async fn fail_commits_writing(&self, table: &str) {
        let mut connection = self.database.connect().await;
        sqlx::query(
            "CREATE OR REPLACE FUNCTION provatia_test_commit_failure() RETURNS trigger
             LANGUAGE plpgsql AS $$
             BEGIN
               RAISE EXCEPTION 'the commit fails, as the test makes it';
             END
             $$",
        )
        .execute(&mut connection)
        .await
        .expect("the function that fails a commit is created");
        sqlx::query(AssertSqlSafe(format!(
            "CREATE CONSTRAINT TRIGGER provatia_test_commit_failure
             AFTER INSERT OR UPDATE OR DELETE ON {}
             DEFERRABLE INITIALLY DEFERRED
             FOR EACH ROW EXECUTE FUNCTION provatia_test_commit_failure()",
            quoted(table)
        )))
        .execute(&mut connection)
        .await
        .unwrap_or_else(|error| {
            panic!("the commits writing {table} cannot be made to fail: {error}")
        });
    }

    /// Lets the transactions that write `table` commit again, after
    /// [`Self::fail_commits_writing`].
    pub(crate) async fn allow_commits_writing(&self, table: &str) {
        let mut connection = self.database.connect().await;
        sqlx::query(AssertSqlSafe(format!(
            "DROP TRIGGER provatia_test_commit_failure ON {}",
            quoted(table)
        )))
        .execute(&mut connection)
        .await
        .unwrap_or_else(|error| panic!("the commits writing {table} cannot be allowed: {error}"));
    }
}

/// The kernel at `url`, as an instance reaches it.
pub(crate) fn kernel_at(url: &str) -> Kernel {
    let url = KernelUrl::new(url.parse().expect("a URL")).expect("a kernel's base URL");
    Kernel::new(url, sealing_key())
}

/// The key of [`SECRET_KEY`], with which an instance seals and digests.
pub(crate) fn sealing_key() -> SealingKeys {
    SealingKey::new(
        BASE64
            .decode(SECRET_KEY)
            .ok()
            .and_then(|bytes| bytes.try_into().ok())
            .expect("SECRET_KEY holds 32 bytes"),
    )
    .into()
}

/// An instance of the assessment platform on the database at `url`, with
/// `configuration`, which nothing serves yet.
pub(crate) async fn open(
    url: &str,
    configuration: &Configuration,
) -> provatia_platform::instance::Instance {
    let pool = DATABASE
        .open(url)
        .await
        .expect("the test database is reachable");
    let pages = Pages::read(
        &configuration.staff_interface_directory,
        &configuration.candidate_interface_directory,
        &configuration.kernel_url,
    )
    .await
    .expect("the bundles of the tests are read");
    let fonts = ReportFonts::read(&configuration.font_directory)
        .await
        .unwrap_or_else(|error| panic!("{error}"));
    let state = ApiState::start(pool, configuration, fonts)
        .await
        .expect("the instance listens for notifications");
    provatia_platform::instance::Instance::new(state, pages)
}

/// The assessment platform, served on a local port of the test's process
/// on a database of its own, as a client of a kernel. It stops serving when
/// this is dropped.
#[derive(Debug)]
pub(crate) struct Instance {
    // Declared first, so that the instance stops before its database is
    // dropped.
    server: LocalServer,
    /// The instance's database, dropped with the instance.
    pub(crate) database: PlatformDatabase,
    /// The configuration the instance is served with.
    pub(crate) configuration: Configuration,
}

impl Instance {
    /// Serves the assessment platform on a database of its own as a client
    /// of the kernel at `kernel_url`.
    pub(crate) async fn start(kernel_url: &str) -> Self {
        Self::on(PlatformDatabase::create().await, kernel_url).await
    }

    /// [`Self::start`], with a clock that moves only by [`Self::advance`]
    /// ([`LocalServer::serve_with_test_clock`]).
    pub(crate) async fn start_with_test_clock(kernel_url: &str) -> Self {
        Self::on_with_test_clock(PlatformDatabase::create().await, kernel_url).await
    }

    /// [`Self::on`], with the clock of [`Self::start_with_test_clock`].
    pub(crate) async fn on_with_test_clock(database: PlatformDatabase, kernel_url: &str) -> Self {
        Self::serve(database, kernel_url, true).await
    }

    /// Moves the clock of an instance started by
    /// [`Self::start_with_test_clock`] on by `duration`.
    pub(crate) async fn advance(&self, duration: Duration) {
        self.server.advance(duration).await;
    }

    /// Serves the assessment platform on `database` as a client of the
    /// kernel at `kernel_url`.
    pub(crate) async fn on(database: PlatformDatabase, kernel_url: &str) -> Self {
        Self::serve(database, kernel_url, false).await
    }

    /// [`Self::on`], with a test clock when `test_clock`.
    async fn serve(database: PlatformDatabase, kernel_url: &str, test_clock: bool) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
        let address = listener.local_addr().expect("an address").to_string();
        let variables: Variables = [
            (configuration::DATABASE_URL, database.url()),
            (configuration::KERNEL_URL, kernel_url),
            (configuration::LISTEN_ADDRESS, &address),
            (configuration::PUBLIC_URL, PUBLIC_URL),
            (configuration::SECRET_KEY, SECRET_KEY),
            (
                configuration::STAFF_INTERFACE_DIRECTORY,
                STAFF_INTERFACE_BUNDLE,
            ),
            (
                configuration::CANDIDATE_INTERFACE_DIRECTORY,
                CANDIDATE_INTERFACE_BUNDLE,
            ),
            (configuration::FONT_DIRECTORY, FONT_DIRECTORY),
        ]
        .into_iter()
        .collect();
        let configuration = Configuration::from_variables(&variables)
            .unwrap_or_else(|error| panic!("the instance's configuration: {error}"));
        // The instance connects on the server's runtime, so that its
        // connections close when the server stops.
        let url = database.url().to_owned();
        let state = configuration.clone();
        let app = async move { provatia_service::app(&open(&url, &state).await) };
        let server = if test_clock {
            LocalServer::serve_with_test_clock(listener, app).await
        } else {
            LocalServer::serve(listener, app).await
        }
        .expect("the instance's address");
        if test_clock {
            // While its clock stands still, it notes nothing, which is no outage.
            sqlx::query("DELETE FROM serving")
                .execute(&database.pool)
                .await
                .expect("the note is deleted");
        }
        Self {
            server,
            database,
            configuration,
        }
    }

    /// The instance's base URL: `http://`, its address, and the path `/`.
    pub(crate) fn url(&self) -> &Url {
        self.server.url()
    }

    /// Stops the instance, its follower and its workers with it, and keeps
    /// its database, as when an installation's every instance is stopped.
    pub(crate) fn into_database(self) -> PlatformDatabase {
        let Self {
            server, database, ..
        } = self;
        drop(server);
        database
    }
}

// The tenants of the organisations `store_organization` stores.
provatia_api::resource!(
    UnheldTenant,
    "ten",
    "a tenant no kernel holds",
    "UnheldTenantId"
);

/// `name` as an SQL identifier, in double quotes.
fn quoted(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}
