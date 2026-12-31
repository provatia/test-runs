//! The statements the PostgreSQL server logs for a test's database, which
//! it writes as JSON lines through its logging collector, as
//! `local-services/compose.yaml` sets it to.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use sqlx::AssertSqlSafe;
use time::OffsetDateTime;

use crate::TestDatabase;

/// How long the statements awaited are read for again: the logging
/// collector writes them asynchronously.
const LOG_DEADLINE: Duration = Duration::from_secs(10);

/// The pause between two reads of the log.
const READ_INTERVAL: Duration = Duration::from_millis(100);

/// How many bytes of a log file tell it from another of its name: its first
/// line begins with the time and the process that wrote it.
const HEAD_BYTES: i64 = 200;

/// The number of the next operation whose statements
/// [`StatementLog::statements_of`] returns.
static NEXT_OPERATION: AtomicU64 = AtomicU64::new(0);

/// Where the server's log stood when a test began logging statements, so
/// that a read takes only what was written after it: the size and the first
/// bytes of each of its files. The server writes its files in turn, and
/// empties one before it writes it again, so a file that begins otherwise
/// than it did holds nothing older.
#[derive(Debug)]
pub struct StatementLog {
    directory: String,
    names: Vec<String>,
    sizes: Vec<i64>,
    heads: Vec<Vec<u8>>,
}

impl StatementLog {
    /// Logs every statement of the sessions opened on `database` from now
    /// on; the log returned reads only what the server writes from now on.
    ///
    /// # Panics
    ///
    /// Panics if the server keeps no log as JSON, or its user may not list
    /// the log files or change the database's settings.
    pub async fn start(database: &TestDatabase) -> Self {
        let (collector, destination, directory): (String, String, String) = sqlx::query_as(
            "SELECT current_setting('logging_collector'), current_setting('log_destination'),
                    current_setting('log_directory')",
        )
        .fetch_one(&mut database.connect_to_server().await)
        .await
        .expect("the server names its settings");
        assert!(
            collector == "on" && destination.contains("jsonlog"),
            "the PostgreSQL server of this test keeps no log to count statements in, having \
             logging_collector={collector} and log_destination={destination}: start the one of \
             local-services/compose.yaml, or give yours logging_collector=on and \
             log_destination=jsonlog"
        );
        let from_now = Self::from_now(database, directory).await;
        // The name is built from fixed text and a UUID.
        sqlx::query(AssertSqlSafe(format!(
            "ALTER DATABASE {} SET log_statement = 'all'",
            database.name()
        )))
        .execute(&mut database.connect_to_server().await)
        .await
        .expect("statement logging is enabled");
        from_now
    }

    /// Where the log in the server's `directory` stands.
    async fn from_now(database: &TestDatabase, directory: String) -> Self {
        let files = sqlx::query_as::<_, (String, i64, Vec<u8>)>(
            "SELECT name, size, head
             FROM pg_ls_dir($1) AS name,
                  pg_stat_file($1 || '/' || name, true),
                  pg_read_binary_file($1 || '/' || name, 0, least(size, $2), true) AS head
             WHERE name LIKE '%.json' AND head IS NOT NULL",
        )
        .bind(&directory)
        .bind(HEAD_BYTES)
        .fetch_all(&mut database.connect_to_server().await)
        .await
        .expect("the test user may read the server's log files");
        let mut log = Self {
            directory,
            names: Vec::new(),
            sizes: Vec::new(),
            heads: Vec::new(),
        };
        for (name, size, head) in files {
            log.names.push(name);
            log.sizes.push(size);
            log.heads.push(head);
        }
        log
    }

    /// The statements logged for `database` since the log began once
    /// `ready` holds for them.
    ///
    /// # Panics
    ///
    /// Panics if `ready` holds for none within 10 s, or the server's log
    /// cannot be read.
    pub async fn statements_once(
        &self,
        database: &TestDatabase,
        ready: impl Fn(&[LoggedStatement]) -> bool,
    ) -> Vec<LoggedStatement> {
        let deadline = Instant::now() + LOG_DEADLINE;
        loop {
            let statements = self.statements(database).await;
            if ready(&statements) {
                return statements;
            }
            assert!(
                Instant::now() < deadline,
                "the log of {} lacks the statements awaited after {LOG_DEADLINE:?}",
                database.name()
            );
            tokio::time::sleep(READ_INTERVAL).await;
        }
    }

    /// What `operation` returns, and the statements the server logs for
    /// `database` until it has ended, and every transaction begun meanwhile,
    /// those of every session, in order: a transaction that a request drops is
    /// rolled back beside the answer.
    ///
    /// # Panics
    ///
    /// Panics if such a transaction does not end within 10 s, the server does
    /// not log the statements within as long, or its log cannot be read.
    pub async fn statements_of<T>(
        &self,
        database: &TestDatabase,
        operation: impl Future<Output = T>,
    ) -> (T, Vec<LoggedStatement>) {
        // A session writes a statement to the collector before it runs it, so
        // a mark sent once the operation has ended follows its statements.
        let number = NEXT_OPERATION.fetch_add(1, Ordering::Relaxed);
        let marks = [
            format!("SELECT 'operation {number} begins'"),
            format!("SELECT 'operation {number} has ended'"),
        ];
        // What earlier operations logged, tens of megabytes after many with
        // their plans, is not read again.
        let of_operation = Self::from_now(database, self.directory.clone()).await;
        let mut connection = database.connect().await;
        let mut send = async |mark: &String| {
            sqlx::raw_sql(AssertSqlSafe(mark.clone()))
                .execute(&mut connection)
                .await
                .expect("the server answers a mark");
        };
        send(&marks[0]).await;
        let mut server = database.connect_to_server().await;
        let begins: OffsetDateTime = sqlx::query_scalar("SELECT clock_timestamp()")
            .fetch_one(&mut server)
            .await
            .expect("the server has a clock");
        let returned = operation.await;
        let deadline = Instant::now() + LOG_DEADLINE;
        while sqlx::query_scalar(
            "SELECT EXISTS (SELECT FROM pg_stat_activity WHERE datname = $1 AND xact_start >= $2)",
        )
        .bind(database.name())
        .bind(begins)
        .fetch_one(&mut server)
        .await
        .expect("the server tells what its sessions do")
        {
            assert!(
                Instant::now() < deadline,
                "a transaction begun in the operation has not ended after {LOG_DEADLINE:?}"
            );
            tokio::time::sleep(READ_INTERVAL).await;
        }
        send(&marks[1]).await;
        let marked = |statements: &[LoggedStatement], mark: &String| {
            statements
                .iter()
                .position(|statement| statement.message.ends_with(mark.as_str()))
        };
        let mut statements = of_operation
            .statements_once(database, |statements| {
                marked(statements, &marks[1]).is_some()
            })
            .await;
        let (begins, ended) = (
            marked(&statements, &marks[0]).expect("the mark before the operation is logged first"),
            marked(&statements, &marks[1]).expect("the mark after the operation was awaited"),
        );
        statements.truncate(ended);
        (returned, statements.split_off(begins + 1))
    }

    /// The statements the server has logged for `database` since the log
    /// began, in order. The server picks the lines of `database` out of those
    /// of the tests beside this one. It handles them as LATIN1, in which every
    /// byte is a character, since a file may end within one of UTF-8 while
    /// the collector writes it.
    async fn statements(&self, database: &TestDatabase) -> Vec<LoggedStatement> {
        let lines: Vec<Vec<u8>> = sqlx::query_scalar(
            "WITH files AS (
                 SELECT name, size, head,
                        CASE WHEN substring(head FOR length(begun.head_then)) = begun.head_then
                             THEN begun.size_then ELSE 0 END AS start
                 FROM pg_ls_dir($1) AS name
                 CROSS JOIN LATERAL pg_stat_file($1 || '/' || name, true)
                 CROSS JOIN LATERAL pg_read_binary_file($1 || '/' || name, 0, least(size, $2), true) AS head
                 LEFT JOIN unnest($3::text[], $4::bigint[], $5::bytea[])
                     AS begun (name, size_then, head_then) USING (name)
                 WHERE name LIKE '%.json' AND head IS NOT NULL
             )
             SELECT convert_to(line, 'LATIN1')
             FROM files CROSS JOIN LATERAL string_to_table(
                 convert_from(pg_read_binary_file($1 || '/' || name, start, size - start, true), 'LATIN1'),
                 E'\\n') WITH ORDINALITY AS lines (line, place)
             WHERE size > start AND strpos(line, '\"dbname\":\"' || $6 || '\"') > 0
             ORDER BY head, place",
        )
        .bind(&self.directory)
        .bind(HEAD_BYTES)
        .bind(&self.names)
        .bind(&self.sizes)
        .bind(&self.heads)
        .bind(database.name())
        .fetch_all(&mut database.connect_to_server().await)
        .await
        .expect("the server writes its log as JSON lines that the test user may read");
        lines
            .iter()
            // Only the line the collector is still writing fails to parse; a
            // later read has it whole.
            .filter_map(|line| serde_json::from_slice::<serde_json::Value>(line).ok())
            .filter_map(|entry| {
                let message = entry["message"].as_str()?;
                // The plan follows "duration: <time> ms", as `auto_explain`
                // writes it for a database that loads the module.
                let logged = ["execute ", "statement: ", "duration: "];
                logged
                    .iter()
                    .any(|start| message.starts_with(start))
                    .then(|| LoggedStatement {
                        message: message.to_owned(),
                        detail: entry["detail"].as_str().unwrap_or_default().to_owned(),
                        session: entry["session_id"].as_str().unwrap_or_default().to_owned(),
                    })
            })
            .collect()
    }
}

/// A statement in the server's log.
#[derive(Debug)]
pub struct LoggedStatement {
    /// The statement, as `execute <name>: <SQL>` or `statement: <SQL>`, or
    /// the plan of one that has run, as `duration: <time> ms  plan: <plan>`,
    /// when the database loads `auto_explain`.
    pub message: String,
    /// Its parameters, as `Parameters: $1 = '<value>', ...`.
    pub detail: String,
    /// The session that sent it, whose statements the log holds in the
    /// order they ran.
    pub session: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs `command` in the shell of the server.
    async fn on_the_server(database: &TestDatabase, command: &str) {
        // The command is built from fixed text and the database's name. The
        // server fails to write its row to a shell that ends without
        // reading it.
        sqlx::raw_sql(AssertSqlSafe(format!(
            "COPY (SELECT) TO PROGRAM 'cat >/dev/null; {command}'"
        )))
        .execute(&mut database.connect().await)
        .await
        .expect("the test user may run a program on the server");
    }

    /// The command that writes the statements `numbers`, each sent at the
    /// second of its number, to the log file `name`: to its end where `to` is
    /// `>>`, and in place of what it held where it is `>`.
    fn write(database: &TestDatabase, to: &str, name: &str, numbers: &[u32]) -> String {
        let lines: Vec<String> = numbers
            .iter()
            .map(|number| {
                format!(
                    r#"{{"timestamp":"2026-01-01 00:00:{number:02}.000 UTC","dbname":"{}","message":"statement: SELECT {number}"}}\n"#,
                    database.name()
                )
            })
            .collect();
        format!(
            r#"printf "%b" "{}" {to} {name}"#,
            lines.concat().replace('"', r#"\""#)
        )
    }

    #[tokio::test]
    async fn a_rotation_and_a_file_written_again_lose_and_double_no_statement() {
        let database = TestDatabase::create().await;
        let directory = format!("/tmp/{}", database.name());
        let run = async |commands: &[String]| {
            let commands = commands.join(" && ");
            on_the_server(&database, &format!("cd {directory} && {commands}")).await;
        };
        on_the_server(&database, &format!("mkdir {directory}")).await;
        // 59.json is being written. 00.json and 01.json are an hour old, and
        // come next: one is written longer than it was, the other shorter.
        run(&[
            write(&database, ">", "00.json", &[1]),
            write(&database, ">", "01.json", &[2, 3, 4]),
            write(&database, ">", "59.json", &[10]),
        ])
        .await;
        let log = StatementLog::from_now(&database, directory.clone()).await;

        run(&[
            write(&database, ">>", "59.json", &[11, 12]),
            write(&database, ">", "00.json", &[13, 14, 15]),
            write(&database, ">", "01.json", &[16]),
        ])
        .await;
        let statements = log.statements(&database).await;
        on_the_server(&database, &format!("rm -r {directory}")).await;

        let messages: Vec<_> = statements.iter().map(|one| one.message.as_str()).collect();
        let sent: Vec<_> = (11..=16)
            .map(|number| format!("statement: SELECT {number}"))
            .collect();
        assert_eq!(messages, sent);
    }
}
