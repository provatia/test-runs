//! The run of a test process on the database server: what tells the test
//! databases of a run that goes on from those that a killed one left.

use std::error::Error;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc;

use provatia_service::log;
use sqlx::{AssertSqlSafe, PgConnection};
use uuid::Uuid;

use crate::CONNECT_TIMEOUT;
use crate::test_database::connect_without_limit;

/// The part of the name of a test database, and of its owner, that names its
/// run, as a regular expression of PostgreSQL.
const RUN: &str = "^(provatia_test_[0-9a-f]{32})_[0-9]+$";

/// The run of this process, which names its databases. The server keeps an
/// advisory lock on the run's name for as long as the process lives, however
/// it ends.
#[derive(Debug)]
pub(crate) struct TestRun {
    name: String,
    databases: AtomicU32,
}

impl TestRun {
    /// The run of this process on the server that `server` names a database
    /// of, begun with its first database: from then on the databases that
    /// earlier runs left are removed beside the tests.
    ///
    /// # Panics
    ///
    /// Panics if the server does not give the run its lock.
    pub(crate) fn of(server: &str) -> &'static Self {
        static RUN: OnceLock<TestRun> = OnceLock::new();
        RUN.get_or_init(|| {
            let name = format!("provatia_test_{}", Uuid::now_v7().simple());
            let (server, held) = (server.to_owned(), name.clone());
            let (locked, is_locked) = mpsc::channel();
            // The connection outlives the runtime of the test that begins
            // the run.
            std::thread::spawn(move || {
                tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .expect("a runtime starts")
                    .block_on(hold(&server, &held, &locked));
            });
            is_locked
                .recv_timeout(2 * CONNECT_TIMEOUT)
                .unwrap_or_else(|error| panic!("the test run {name} has no lock: {error}"));
            Self {
                name,
                databases: AtomicU32::new(0),
            }
        })
    }

    /// A name no other test database has.
    pub(crate) fn new_name(&self) -> String {
        let number = self.databases.fetch_add(1, Ordering::Relaxed);
        format!("{}_{number}", self.name)
    }
}

/// Takes the lock of `run`, says so to `locked`, removes what earlier runs
/// left, and holds the lock to the end of the process.
async fn hold(server: &str, run: &str, locked: &mpsc::Sender<()>) {
    let _connection = match lock(server, run).await {
        Ok(connection) => connection,
        Err(error) => {
            eprintln!("the test run {run} has no lock: {}", log::chain(&*error));
            return;
        }
    };
    // A test that ended has dropped the receiver.
    let _ = locked.send(());
    if let Err(error) = remove_left(server).await {
        eprintln!(
            "the databases of earlier test runs were not removed: {}",
            log::chain(&*error)
        );
    }
    std::future::pending::<()>().await;
}

/// A connection to the database at `server` that holds the lock of `run`.
async fn lock(server: &str, run: &str) -> Result<PgConnection, Box<dyn Error + Send + Sync>> {
    let mut connection = connect_without_limit(server).await?;
    sqlx::query("SELECT pg_advisory_lock(hashtextextended($1, 0))")
        .bind(run)
        .execute(&mut connection)
        .await?;
    Ok(connection)
}

/// Removes the test databases, and their owners, of each run whose lock no
/// connection holds.
async fn remove_left(server: &str) -> Result<(), Box<dyn Error + Send + Sync>> {
    // A connection of its own: the one that holds this run's lock would be
    // given it again.
    let mut connection = connect_without_limit(server).await?;
    // A run whose lock this takes has ended, and no other run removes the
    // same databases meanwhile.
    let left: Vec<String> = sqlx::query_scalar(
        "WITH names AS MATERIALIZED (
             SELECT datname AS name FROM pg_database WHERE datname ~ $1
             UNION SELECT rolname FROM pg_roles WHERE rolname ~ $1
         ), runs AS MATERIALIZED (
             SELECT DISTINCT substring(name FROM $1) AS run FROM names
         ), ended AS MATERIALIZED (
             SELECT run FROM runs WHERE pg_try_advisory_lock(hashtextextended(run, 0))
         )
         SELECT name::text FROM names
         WHERE substring(name FROM $1) IN (SELECT run FROM ended)",
    )
    .bind(RUN)
    .fetch_all(&mut connection)
    .await?;
    for name in left {
        // The name matches RUN.
        for statement in [
            format!("DROP DATABASE IF EXISTS {name} WITH (FORCE)"),
            format!("DROP ROLE IF EXISTS {name}"),
        ] {
            sqlx::query(AssertSqlSafe(statement))
                .execute(&mut connection)
                .await?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TestDatabase;
    use crate::test_database::SERVER;

    /// The databases and the roles of the names `names` that the server has.
    async fn present(connection: &mut PgConnection, names: &[&str]) -> Vec<String> {
        sqlx::query_scalar(
            "SELECT datname::text FROM pg_database WHERE datname = ANY ($1)
             UNION ALL SELECT rolname::text FROM pg_roles WHERE rolname = ANY ($1)",
        )
        .bind(names)
        .fetch_all(connection)
        .await
        .expect("the databases and the roles are read")
    }

    #[tokio::test]
    async fn the_databases_of_an_ended_run_are_removed_and_those_of_a_run_that_goes_on_stay() {
        let own = TestDatabase::create().await;
        let server = std::env::var(SERVER).expect("the own database was created on it");
        let runs = [(); 2].map(|()| format!("provatia_test_{}", Uuid::now_v7().simple()));
        let [ended, going_on] = runs.clone().map(|run| format!("{run}_0"));
        let mut holder = lock(&server, &runs[1]).await.expect("the lock is taken");
        // The names are built above.
        for statement in [
            format!("CREATE DATABASE {going_on}"),
            format!("CREATE ROLE {ended}"),
            format!("CREATE DATABASE {ended} OWNER {ended}"),
        ] {
            sqlx::query(AssertSqlSafe(statement))
                .execute(&mut holder)
                .await
                .expect("the databases and the owner are created");
        }

        remove_left(&server).await.expect("what is left is removed");

        let names = [ended.as_str(), going_on.as_str(), own.name()];
        let stay = present(&mut holder, &names).await;
        // What the test leaves when it fails is of a run that ended.
        sqlx::query(AssertSqlSafe(format!("DROP DATABASE {going_on}")))
            .execute(&mut holder)
            .await
            .expect("the database is removed");
        assert_eq!(stay.len(), 2, "{stay:?}");
        assert!(!stay.contains(&ended), "{stay:?}");
    }
}
