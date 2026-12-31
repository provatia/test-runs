//! A database of one test's own, on the PostgreSQL server that
//! `PROVATIA_TEST_DATABASE_URL` names, as `docs/testing.md` describes.

use std::error::Error;
use std::str::FromStr;
use std::time::Duration;

use reqwest::Url;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use sqlx::{AssertSqlSafe, ConnectOptions, PgConnection, PgExecutor, PgPool};
use time::OffsetDateTime;
use tokio::sync::OnceCell;
use tokio::time::timeout;

use crate::test_run::TestRun;
use crate::{CONNECT_TIMEOUT, TOTAL_TIMEOUT, remove_on_drop};

/// The variable naming a database on the server, as a user who may create
/// and drop databases.
const SERVER: &str = "PROVATIA_TEST_DATABASE_URL";

/// What sets the clock of a database off the server's.
const SHIFTED_CLOCK: &str = include_str!("shifted_clock.sql");

/// The connections a test's pool keeps to its database. With the pool's
/// default of 10 (sqlx, `PoolOptions::new`), no test of the kernel's suite
/// held more than 3 connections to its database at once, those of
/// [`TestDatabase::connect`] included.
const POOL_SIZE: u32 = 3;

/// The time a database's removal may take. PostgreSQL writes every changed
/// page of the server to the disk first, which took over a minute under the
/// load of several suites; a removal stopped on the way leaves a database
/// that nothing can use.
const REMOVAL_TIMEOUT: Duration = Duration::from_mins(10);

/// The URL of the database that `PROVATIA_TEST_DATABASE_URL` names, which the
/// tests that need no table share.
///
/// # Panics
///
/// Panics if the variable is not set.
#[must_use]
pub fn server_url() -> String {
    std::env::var(SERVER).unwrap_or_else(|_| {
        panic!("{SERVER} is not set: set it to a PostgreSQL URL whose user may create databases, as docs/testing.md describes")
    })
}

/// Takes the use of its schema from every role that is not given it, as
/// whoever hardens a database does.
const HARDENED: &str = "REVOKE ALL ON SCHEMA public FROM PUBLIC";

/// An empty database created for one test, and dropped when this is
/// dropped.
#[derive(Debug)]
pub struct TestDatabase {
    server: String,
    name: String,
    url: String,
    /// Whether the database has an owner of its name.
    has_owner: bool,
}

impl TestDatabase {
    /// Creates an empty database.
    ///
    /// # Panics
    ///
    /// Panics if `PROVATIA_TEST_DATABASE_URL` is not set to a URL, or the
    /// database cannot be created within the timeouts.
    pub async fn create() -> Self {
        Self::create_owned(false, "").await
    }

    /// Creates a database with the migrations of the service that this process
    /// tests, which `migrate` applies to the database at a URL: a copy of one
    /// that the first test migrates, made in 50 ms where the migrations of the
    /// assessment platform take 270. That one serves the process to its end,
    /// and the next run removes it.
    ///
    /// # Panics
    ///
    /// Panics as [`create`](Self::create) does.
    pub async fn create_migrated(migrate: impl AsyncFnOnce(&str)) -> Self {
        static MIGRATED: OnceCell<TestDatabase> = OnceCell::const_new();
        let migrated = MIGRATED.get_or_init(async || {
            let database = Self::create().await;
            migrate(&database.url).await;
            database
        });
        let options = format!(" TEMPLATE {}", migrated.await.name);
        Self::create_owned(false, &options).await
    }

    /// Creates an empty database of `encoding`, PostgreSQL's name of it, and
    /// of the locale `C`, whose `lower()` leaves every letter outside ASCII as
    /// it is, whichever the server gives its databases.
    ///
    /// # Panics
    ///
    /// Panics as [`create`](Self::create) does.
    pub async fn create_with_encoding(encoding: &str) -> Self {
        let options = format!(" TEMPLATE template0 ENCODING '{encoding}' LOCALE 'C'");
        Self::create_owned(false, &options).await
    }

    /// Creates an empty database as `docs/installing.md#on-one-machine` has
    /// it: its owner, whom [`url`](Self::url) names, is no superuser, and may
    /// create roles. The roles of the services that the server has already are
    /// granted to the owner as PostgreSQL grants a role to the user who
    /// creates it, who may grant it and not act as it (PostgreSQL
    /// documentation, "Role Attributes"). A role that another test creates
    /// later is not among them, so the caller migrates a database of
    /// [`create`](Self::create) first, after which the server has them all.
    ///
    /// # Panics
    ///
    /// Panics as [`create`](Self::create) does.
    pub async fn create_as_installed() -> Self {
        Self::create_owned(true, "").await
    }

    /// Creates an empty database whose clock is `shift`, an interval of
    /// PostgreSQL's such as `60 s` or `-60 s`, off the server's.
    ///
    /// # Panics
    ///
    /// Panics as [`create`](Self::create) does, or if `shift` is no interval.
    pub async fn create_with_clock_off(shift: &str) -> Self {
        let database = Self::create().await;
        let shifted = async {
            let mut connection = connect(&database.url).await?;
            sqlx::query("SELECT set_config('test.clock_shift', $1, false)")
                .bind(shift)
                .execute(&mut connection)
                .await?;
            sqlx::raw_sql(SHIFTED_CLOCK)
                .execute(&mut connection)
                .await?;
            Ok::<_, Box<dyn Error + Send + Sync>>(())
        };
        shifted
            .await
            .unwrap_or_else(|error| panic!("the clock is not set off by {shift}: {error}"));
        database
    }

    /// Creates an empty database with `options` of `CREATE DATABASE`, of an
    /// owner of its own if `has_owner`.
    async fn create_owned(has_owner: bool, options: &str) -> Self {
        let server = server_url();
        let name = TestRun::of(&server).new_name();
        let mut url = Url::parse(&server).unwrap_or_else(|_| panic!("{SERVER} is a URL"));
        url.set_path(&name);
        let as_superuser = url.to_string();
        // Dropped from here on, whichever statement below fails.
        let mut database = Self {
            server,
            name,
            url: String::new(),
            has_owner,
        };
        // The name is fixed text, hexadecimal digits, and a number.
        let name = &database.name;
        let mut statements = vec![format!("CREATE DATABASE {name}{options}")];
        if has_owner {
            url.set_username(name).expect("the URL has a host");
            url.set_password(Some(name)).expect("the URL has a host");
            statements = vec![
                format!("CREATE ROLE {name} LOGIN CREATEROLE PASSWORD '{name}'"),
                format!(
                    "DO $$
                     DECLARE service_role name;
                     BEGIN
                         FOR service_role IN SELECT rolname FROM pg_roles
                             WHERE rolname LIKE 'provatia\\_%' AND NOT rolcanlogin
                         LOOP
                             EXECUTE format('GRANT %I TO {name} WITH ADMIN TRUE, INHERIT FALSE, SET FALSE',
                                            service_role);
                         END LOOP;
                     END $$"
                ),
                format!("CREATE DATABASE {name} OWNER {name}{options}"),
            ];
        }
        for statement in statements {
            execute_on_server(&database.server, statement, TOTAL_TIMEOUT)
                .await
                .unwrap_or_else(|error| panic!("the test database {name} is not created: {error}"));
        }
        execute_on_server(&as_superuser, HARDENED.to_owned(), TOTAL_TIMEOUT)
            .await
            .unwrap_or_else(|error| panic!("the test database {name} is not hardened: {error}"));
        database.url = url.into();
        database
    }

    /// The database's name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The database's URL, as its owner.
    #[must_use]
    pub fn url(&self) -> &str {
        &self.url
    }

    /// A connection to the database, as the server's user, whom row-level
    /// security does not limit.
    ///
    /// # Panics
    ///
    /// Panics if the database cannot be reached within the connect timeout.
    pub async fn connect(&self) -> PgConnection {
        connect(&self.url)
            .await
            .unwrap_or_else(|error| panic!("the test database is not reachable: {error}"))
    }

    /// A pool of connections to the database, as the server's user, opened
    /// when first used and as many as a test of the kernel's suite uses.
    ///
    /// # Panics
    ///
    /// Panics if the database's URL is not a PostgreSQL URL.
    #[must_use]
    pub fn pool(&self) -> PgPool {
        PgPoolOptions::new()
            .max_connections(POOL_SIZE)
            .acquire_timeout(CONNECT_TIMEOUT)
            .connect_lazy_with(options(&self.url).expect("the database's URL is a PostgreSQL URL"))
    }

    /// A connection to the database `PROVATIA_TEST_DATABASE_URL` names, as
    /// its user, who may change any database's settings and read the
    /// server's log.
    ///
    /// # Panics
    ///
    /// Panics if the server cannot be reached within the connect timeout.
    pub async fn connect_to_server(&self) -> PgConnection {
        connect(&self.server)
            .await
            .unwrap_or_else(|error| panic!("the test database server is not reachable: {error}"))
    }

    /// Lets the database accept connections or not, ending each it holds when
    /// it does not, as a failure of the network or of the server does.
    ///
    /// # Panics
    ///
    /// Panics if the server does not do so.
    pub async fn allow_connections(&self, allowed: bool) {
        let mut server = self.connect_to_server().await;
        sqlx::query(AssertSqlSafe(format!(
            "ALTER DATABASE {} ALLOW_CONNECTIONS {allowed}",
            self.name
        )))
        .execute(&mut server)
        .await
        .expect("the database's connections are allowed or not");
        if !allowed {
            self.end_connections(&mut server).await;
        }
    }

    /// Lets PostgreSQL write no file for the database that outgrows 64 kB, or
    /// any again, and ends each connection the database holds, since only a new
    /// one follows the setting. What needs no such file is written still, as on
    /// a full disk.
    ///
    /// # Panics
    ///
    /// Panics if the server does not do so.
    pub async fn leave_room(&self, room: bool) {
        let limit = if room { "-1" } else { "'64kB'" };
        let mut server = self.connect_to_server().await;
        sqlx::query(AssertSqlSafe(format!(
            "ALTER DATABASE {} SET temp_file_limit = {limit}",
            self.name
        )))
        .execute(&mut server)
        .await
        .expect("the size of files is limited or not");
        self.end_connections(&mut server).await;
    }

    async fn end_connections(&self, server: &mut PgConnection) {
        sqlx::query("SELECT pg_terminate_backend(pid) FROM pg_stat_activity WHERE datname = $1")
            .bind(&self.name)
            .execute(server)
            .await
            .expect("the database's connections are ended");
    }

    /// What `pg_dump` of the test server writes of the database as SQL, with
    /// each column of bytes in hexadecimal.
    ///
    /// # Panics
    ///
    /// Panics if the database cannot be dumped.
    pub async fn dump(&self) -> String {
        let mut server = self.connect_to_server().await;
        let user: String = sqlx::query_scalar("SELECT current_user")
            .fetch_one(&mut server)
            .await
            .expect("the server names its user");
        // The names are the test server's user and its test database. A dump
        // holds neither character of the format, so each line is one value;
        // one of COPY statements would hold the line that ends a COPY.
        sqlx::raw_sql(AssertSqlSafe(format!(
            "SET statement_timeout = 0;
             CREATE TEMPORARY TABLE dump (line text);
             COPY dump FROM PROGRAM 'pg_dump --username={user} --inserts {}'
                 WITH (FORMAT csv, DELIMITER E'\\x01', QUOTE E'\\x02')",
            self.name,
        )))
        .execute(&mut server)
        .await
        .expect("the server dumps the database");
        sqlx::query_scalar("SELECT string_agg(line, E'\\n') FROM dump")
            .fetch_one(&mut server)
            .await
            .expect("the dump is read")
    }

    /// A database that holds what this one does, as its backup restores it:
    /// dumped and restored by the `pg_dump` and `pg_restore` of the test
    /// server, so that they are of its version.
    ///
    /// # Panics
    ///
    /// Panics if the database cannot be dumped or restored.
    pub async fn restored(&self) -> Self {
        let restored = Self::create().await;
        let mut server = restored.connect_to_server().await;
        let user: String = sqlx::query_scalar("SELECT current_user")
            .fetch_one(&mut server)
            .await
            .expect("the server names its user");
        // A busy server takes longer than a statement of a test may.
        sqlx::query("SET statement_timeout = 0")
            .execute(&mut server)
            .await
            .expect("the setting is taken");
        // The names are the test server's user and its test databases.
        sqlx::query(AssertSqlSafe(format!(
            "COPY (SELECT) TO PROGRAM 'cat >/dev/null; pg_dump --username={user} --format=custom {} \
             | pg_restore --username={user} --exit-on-error --dbname={}'",
            self.name, restored.name,
        )))
        .execute(&mut server)
        .await
        .expect("the server dumps the database and restores it");
        restored
    }
}

impl Drop for TestDatabase {
    fn drop(&mut self) {
        let (server, name, has_owner) = (self.server.clone(), self.name.clone(), self.has_owner);
        remove_on_drop(&format!("the test database {name}"), move || async move {
            execute_on_server(
                &server,
                format!("DROP DATABASE IF EXISTS {name} WITH (FORCE)"),
                REMOVAL_TIMEOUT,
            )
            .await?;
            if has_owner {
                execute_on_server(
                    &server,
                    format!("DROP ROLE IF EXISTS {name}"),
                    REMOVAL_TIMEOUT,
                )
                .await?;
            }
            Ok(())
        });
    }
}

/// A connection to the database at `url`, within the connect timeout.
async fn connect(url: &str) -> Result<PgConnection, Box<dyn Error + Send + Sync>> {
    Ok(timeout(CONNECT_TIMEOUT, options(url)?.connect()).await??)
}

/// The options of connections to the database at `url`, whose statements
/// run for at most [`TOTAL_TIMEOUT`].
fn options(url: &str) -> Result<PgConnectOptions, sqlx::Error> {
    Ok(PgConnectOptions::from_str(url)?.options([(
        "statement_timeout",
        format!("{}ms", TOTAL_TIMEOUT.as_millis()),
    )]))
}

/// Runs `statement` on a connection of its own to the database at `server`,
/// for at most `limit`.
async fn execute_on_server(
    server: &str,
    statement: String,
    limit: Duration,
) -> Result<(), Box<dyn Error + Send + Sync>> {
    let mut connection = connect_without_limit(server).await?;
    timeout(
        limit,
        sqlx::query(AssertSqlSafe(statement)).execute(&mut connection),
    )
    .await??;
    Ok(())
}

/// A connection to the database at `url`, within the connect timeout, whose
/// statements run for as long as they take.
pub(crate) async fn connect_without_limit(
    url: &str,
) -> Result<PgConnection, Box<dyn Error + Send + Sync>> {
    let options = PgConnectOptions::from_str(url)?;
    Ok(timeout(CONNECT_TIMEOUT, options.connect()).await??)
}

/// The time by the clock of the database of `pool`, with which a test
/// compares a time that the database's `now()` stored. A time that a service
/// stored by its own clock is compared with that of the test, which runs on
/// the same machine: the two clocks differ, by hours once a virtual machine
/// has slept.
///
/// # Panics
///
/// Panics if the database does not answer.
pub async fn database_now(pool: &PgPool) -> OffsetDateTime {
    sqlx::query_scalar("SELECT now()")
        .fetch_one(pool)
        .await
        .expect("the database tells the time")
}

/// Lets `by` pass at once by the clock of `database`, which
/// [`TestDatabase::create_with_clock_off`] gave one of its own: for every
/// session, those that are open and a statement that waits included, while
/// `now()` of a transaction that is open stays when that began. What a
/// service times by its own computer's clock, such as how long a request
/// waits, does not pass with it.
///
/// # Panics
///
/// Panics if the database has no clock of its own.
pub async fn pass_time(database: impl PgExecutor<'_>, by: Duration) {
    let moved = sqlx::query(
        "INSERT INTO test.clock
         SELECT pg_catalog.clock_timestamp(), shift + $1 FROM test.clock ORDER BY since DESC LIMIT 1",
    )
    .bind(by)
    .execute(database)
    .await
    .expect("the database has a clock of its own");
    assert_eq!(moved.rows_affected(), 1);
}

/// Waits until `count` connections to the database of `pool` wait for a lock
/// another holds, for up to a minute, since a machine of CI has logged next to
/// nothing for 8 s of such a wait.
///
/// # Panics
///
/// Panics if they do not within [`TOTAL_TIMEOUT`].
pub async fn wait_for_locks(pool: &PgPool, count: i64) {
    timeout(TOTAL_TIMEOUT, async {
        loop {
            let waiting: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM pg_stat_activity
                 WHERE datname = current_database() AND wait_event_type = 'Lock'",
            )
            .fetch_one(pool)
            .await
            .expect("the activity is read");
            if waiting >= count {
                break;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the connections wait for a lock");
}

/// Once `count` connections to the database of `pool` wait for a lock another
/// holds, has the server end them, as it ends every connection when it stops.
///
/// # Panics
///
/// Panics if they do not wait within [`TOTAL_TIMEOUT`], or the server ends
/// another number of them.
pub async fn end_waiting_connections(pool: &PgPool, count: i64) {
    wait_for_locks(pool, count).await;
    let ended: i64 = sqlx::query_scalar(
        "SELECT count(*) FILTER (WHERE pg_terminate_backend(pid)) FROM pg_stat_activity
         WHERE datname = current_database() AND wait_event_type = 'Lock'",
    )
    .fetch_one(pool)
    .await
    .expect("the connections are ended");
    assert_eq!(ended, count);
}

#[cfg(test)]
mod tests {
    use sqlx::{Connection, Row};

    use super::*;

    /// As it has when a test waits: `clock_timestamp()` tells it, and
    /// `now()` tells when the transaction began.
    #[tokio::test]
    async fn time_that_passes_has_passed_for_a_statement_that_waits() {
        let database = TestDatabase::create_with_clock_off("0 s").await;
        let pool = database.pool();
        sqlx::raw_sql("CREATE TABLE held (id int); INSERT INTO held VALUES (1)")
            .execute(&pool)
            .await
            .expect("the table is created");
        let mut holder = pool.begin().await.expect("a transaction begins");
        sqlx::query("UPDATE held SET id = 2")
            .execute(&mut *holder)
            .await
            .expect("the row is held");

        let mut waiting = pool.begin().await.expect("a transaction begins");
        let ((off, begun), ()) = tokio::join!(
            async {
                sqlx::query("SELECT id FROM held FOR UPDATE")
                    .execute(&mut *waiting)
                    .await
                    .expect("the row is held in its turn");
                sqlx::query_as::<_, (f64, f64)>(
                    "SELECT extract(epoch FROM clock_timestamp() - pg_catalog.clock_timestamp())::float8,
                            extract(epoch FROM now() - pg_catalog.now())::float8",
                )
                .fetch_one(&mut *waiting)
                .await
                .expect("the time is read")
            },
            async {
                wait_for_locks(&pool, 1).await;
                pass_time(&pool, Duration::from_hours(1)).await;
                holder.commit().await.expect("the row is released");
            }
        );

        assert!((off - 3_600.0).abs() < 0.5, "{off}");
        assert!(begun.abs() < 0.5, "{begun}");
    }

    #[tokio::test]
    async fn a_shifted_clock_is_that_of_statements_and_of_defaults() {
        for (shift, seconds) in [("60 s", 60.0), ("-2 s", -2.0)] {
            let database = TestDatabase::create_with_clock_off(shift).await;
            let mut connection = database.connect().await;
            sqlx::query("CREATE TABLE made (at timestamptz NOT NULL DEFAULT now())")
                .execute(&mut connection)
                .await
                .expect("the table is created");
            let mut transaction = connection.begin().await.expect("a transaction begins");

            let off = sqlx::query(
                "INSERT INTO made DEFAULT VALUES
                 RETURNING extract(epoch FROM at - pg_catalog.now())::float8,
                           extract(epoch FROM now() - pg_catalog.now())::float8,
                           extract(epoch FROM clock_timestamp() - pg_catalog.clock_timestamp())::float8",
            )
            .fetch_one(&mut *transaction)
            .await
            .expect("the times are read");

            let off: [f64; 3] = std::array::from_fn(|column| off.get(column));
            assert!(
                off.iter().all(|read| (read - seconds).abs() < 0.5),
                "{shift}: {off:?}"
            );
        }
    }
}
