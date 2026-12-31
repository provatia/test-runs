//! The statements a request sends to the assessment platform's database,
//! told from those of the work the instance does beside it, and their plans.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use provatia_platform::database::organization_transaction;
use provatia_platform::id::OrganizationId;
use provatia_service_testing::LoggedStatement;
use sqlx::postgres::PgRow;
use sqlx::{AssertSqlSafe, PgConnection, Row};
use time::OffsetDateTime;
use time::macros::datetime;

use super::PlatformDatabase;

/// How often PostgreSQL is asked for the plan of a statement: it makes one
/// for the values of each of the first five times, and may keep one made
/// without them from then on (PREPARE, "Notes").
const TIMES_PLANNED: usize = 7;

/// Until when a count holds the rows of the queue, which no worker's claim
/// does.
const HELD_UNTIL: OffsetDateTime = datetime!(2100-01-01 00:00 UTC);

/// What a transaction of an organisation holds that a request does not
/// answer for: the follower's reading of its position and of the examinations
/// its events are of.
const BESIDE_REQUESTS: [&str; 2] = [
    "kernel_positions",
    "FROM examinations WHERE delivery_id = ANY",
];

/// The reading of the API credential, which the follower does in a
/// transaction of its own, as does a request that reads nothing before it
/// asks the kernel, once whatever it asks.
const CREDENTIAL: &str = "SELECT api_credential";

/// Whether `transaction` reads the API credential and nothing else.
fn reads_the_credential_alone(transaction: &[String]) -> bool {
    matches!(transaction, [_, read, _] if read.contains(CREDENTIAL))
}

impl PlatformDatabase {
    /// What `operation` returns, and the statements its requests send in
    /// transactions of an organisation, sorted, each without its parameters
    /// and the organisation it names, so that those of two operations
    /// compare.
    pub(crate) async fn statements_of<T>(
        &self,
        operation: impl Future<Output = T>,
    ) -> (T, Vec<String>) {
        let (returned, mut transactions) = self.transactions_of(operation).await;
        transactions.retain(|transaction| {
            let beside = transaction
                .iter()
                .any(|sql| BESIDE_REQUESTS.iter().any(|beside| sql.contains(beside)));
            !beside && !reads_the_credential_alone(transaction)
        });
        let mut statements: Vec<String> = transactions.into_iter().flatten().collect();
        statements.sort_unstable();
        (returned, statements)
    }

    /// What `operation` returns, and the number of statements its requests
    /// send in transactions, an organisation's or the directory's, but
    /// those of the work the instance does beside them: the follower's,
    /// the listing of organisations, the claims of the queue, and the note
    /// that it serves, which it does every few seconds, and the reading of
    /// the API credential alone.
    pub(crate) async fn count_of<T>(&self, operation: impl Future<Output = T>) -> (T, usize) {
        const BESIDE: [&str; 5] = [
            BESIDE_REQUESTS[0],
            BESIDE_REQUESTS[1],
            "SELECT organization_id, name, tenant_id, created_at FROM organization_directory",
            "UPDATE queued_work SET claimed_until",
            "UPDATE serving SET serves_until",
        ];
        let (returned, logged) = self.logged_by(operation).await;
        let mut open: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut count = 0;
        for statement in logged {
            let sql = sql_of(&statement.message);
            if sql.starts_with("BEGIN") {
                open.insert(statement.session.clone(), Vec::new());
            }
            let Some(sent) = open.get_mut(&statement.session) else {
                continue;
            };
            let ends = matches!(sql.as_str(), "COMMIT" | "ROLLBACK");
            sent.push(sql);
            if ends {
                let sent = open.remove(&statement.session).unwrap_or_default();
                let beside = sent
                    .iter()
                    .any(|sql| BESIDE.iter().any(|beside| sql.contains(beside)));
                if !beside && !reads_the_credential_alone(&sent) {
                    eprintln!("COUNTED {} {:?}", sent.len(), sent.iter().map(|sql| sql.chars().take(90).collect::<String>()).collect::<Vec<_>>());
                    count += sent.len();
                }
            }
        }
        for sent in open.values() {
            eprintln!("LEFT OPEN {} {:?}", sent.len(), sent.iter().map(|sql| sql.chars().take(90).collect::<String>()).collect::<Vec<_>>());
        }
        eprintln!("TOTAL {count}");
        (returned, count)
    }

    /// What `operation` returns, and the transactions of an organisation the
    /// instance ended while it ran, its requests' and the follower's, each as
    /// its statements without their parameters. The queue's work is put off
    /// for a day, so that no worker adds to them.
    pub(crate) async fn transactions_of<T>(
        &self,
        operation: impl Future<Output = T>,
    ) -> (T, Vec<Vec<String>>) {
        let (returned, logged) = self.logged_by(operation).await;
        let transactions = of_organizations(logged)
            .into_iter()
            .map(|transaction| {
                transaction
                    .iter()
                    .map(|statement| sql_of(&statement.message))
                    .map(|sql| {
                        if opens(&sql) {
                            "BEGIN as an organisation".to_owned()
                        } else {
                            sql
                        }
                    })
                    .collect()
            })
            .collect();
        (returned, transactions)
    }

    /// What `operation` returns, and the plan of each statement that names
    /// `table` which its requests send in transactions of `organization`:
    /// the one its role has once a connection has sent the statement seven
    /// times, with the values sent. It is the role's, since row-level
    /// security keeps a role from an index for an operator that may reveal a
    /// row.
    pub(crate) async fn plans_of<T>(
        &self,
        organization: OrganizationId,
        table: &str,
        operation: impl Future<Output = T>,
    ) -> (T, Vec<String>) {
        let (returned, plans) = self.explained(organization, table, "", operation).await;
        let plans = plans
            .into_iter()
            .map(|lines| {
                lines
                    .iter()
                    .map(|line| line.get::<String, _>(0))
                    .collect::<Vec<_>>()
                    .join("\n")
            })
            .collect();
        (returned, plans)
    }

    /// What `operation` returns, and the rows the statements that name
    /// `table` which its requests send in transactions of `organization`
    /// read, as their plans run with the values sent: those each scan
    /// returns and those it passes over, as `EXPLAIN ANALYZE` counts them.
    pub(crate) async fn rows_read_of<T>(
        &self,
        organization: OrganizationId,
        table: &str,
        operation: impl Future<Output = T>,
    ) -> (T, u64) {
        let (returned, plans) = self
            .explained(organization, table, "(ANALYZE, FORMAT JSON) ", operation)
            .await;
        let read = plans
            .iter()
            .map(|plan| {
                let sqlx::types::Json(plan): sqlx::types::Json<serde_json::Value> = plan[0].get(0);
                scanned(&plan[0]["Plan"])
            })
            .sum();
        (returned, read)
    }

    /// The rows that `statement`, sent in `transaction` of an organisation,
    /// reads, and those that the triggers it fires read, as their plans count
    /// them.
    pub(crate) async fn rows_read_with_triggers(
        &self,
        transaction: &mut PgConnection,
        statement: &'static str,
    ) -> u64 {
        let mut send = async |sql: &'static str| {
            sqlx::raw_sql(sql)
                .execute(&mut *transaction)
                .await
                .unwrap_or_else(|error| panic!("{sql}: {error}"));
        };
        // The organisation's role may not load the module.
        send(
            "RESET ROLE;
             LOAD 'auto_explain';
             SET LOCAL auto_explain.log_min_duration = 0;
             SET LOCAL auto_explain.log_nested_statements = on;
             SET LOCAL auto_explain.log_analyze = on;
             SET LOCAL auto_explain.log_timing = off;
             SET LOCAL auto_explain.log_format = json;
             SET LOCAL ROLE provatia_platform_organization",
        )
        .await;
        let ((), logged) = self.logged_by(send(statement)).await;
        logged
            .iter()
            .filter_map(|logged| logged.message.split_once("plan:"))
            .map(|(_, plan)| {
                let plan: serde_json::Value = serde_json::from_str(plan).expect("a plan as JSON");
                scanned(&plan["Plan"])
            })
            .sum()
    }

    /// What `operation` returns, and the answer of `EXPLAIN {options}` to
    /// each statement that names `table` which its requests send in
    /// transactions of `organization`, with the values sent: the plan its
    /// role has once a connection has sent the statement seven times. It is
    /// the role's, since row-level security keeps a role from an index for
    /// an operator that may reveal a row.
    async fn explained<T>(
        &self,
        organization: OrganizationId,
        table: &str,
        options: &str,
        operation: impl Future<Output = T>,
    ) -> (T, Vec<Vec<PgRow>>) {
        let (returned, logged) = self.logged_by(operation).await;
        let mut plans = Vec::new();
        for statement in of_organizations(logged).into_iter().flatten() {
            let sql = sql_of(&statement.message);
            if !sql.contains(table) {
                continue;
            }
            let mut transaction = organization_transaction(&self.pool, organization)
                .await
                .expect("a transaction of the organisation");
            sqlx::raw_sql(AssertSqlSafe(format!("PREPARE explained AS {sql}")))
                .execute(&mut *transaction)
                .await
                .unwrap_or_else(|error| panic!("{sql} is prepared: {error}"));
            let explain = format!(
                "EXPLAIN {options}EXECUTE explained{}",
                values_of(&statement.detail)
            );
            let mut plan = Vec::new();
            for _ in 0..TIMES_PLANNED {
                plan = sqlx::raw_sql(AssertSqlSafe(explain.clone()))
                    .fetch_all(&mut *transaction)
                    .await
                    .unwrap_or_else(|error| panic!("{sql} is planned: {error}"));
            }
            // A prepared statement outlives its transaction, on a connection
            // that the pool gives the next.
            sqlx::raw_sql("DEALLOCATE explained")
                .execute(&mut *transaction)
                .await
                .expect("the statement is forgotten");
            plans.push(plan);
        }
        (returned, plans)
    }

    /// What `operation` returns, and the statements of every session while it
    /// runs. The queue does no work meanwhile: what is at work ends first,
    /// and each row is held as a claim holds it, so that no worker takes one
    /// that the operation makes due. What was queued before is due in a day.
    async fn logged_by<T>(&self, operation: impl Future<Output = T>) -> (T, Vec<LoggedStatement>) {
        let deadline = Instant::now() + Duration::from_secs(60);
        while !self.hold_queue().await {
            assert!(Instant::now() < deadline, "the queue's work does not end");
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        let logged = self
            .log
            .as_ref()
            .expect("the database's statements are logged")
            .statements_of(&self.database, operation)
            .await;
        sqlx::query("UPDATE queued_work SET claimed_until = NULL WHERE claimed_until = $1")
            .bind(HELD_UNTIL)
            .execute(&self.pool)
            .await
            .expect("the queue goes on");
        logged
    }

    /// Holds each row of the queue that no worker does, one of each
    /// organisation at least, and returns whether it now holds all.
    async fn hold_queue(&self) -> bool {
        sqlx::query(
            "INSERT INTO queued_work (organization_id, kind, due_at)
             SELECT organization_id, 'expired_records', now() + interval '1 day'
             FROM organizations
             ON CONFLICT DO NOTHING",
        )
        .execute(&self.pool)
        .await
        .expect("each organisation has a row");
        sqlx::query_scalar(
            "WITH held AS (
                 UPDATE queued_work SET due_at = now() + interval '1 day', claimed_until = $1
                 WHERE claimed_until IS NULL OR claimed_until <= now() OR claimed_until = $1
                 RETURNING kind)
             SELECT (SELECT count(*) FROM held) = (SELECT count(*) FROM queued_work)",
        )
        .bind(HELD_UNTIL)
        .fetch_one(&self.pool)
        .await
        .expect("the queue is held")
    }
}

/// The transactions of an organisation among `logged`, each as its
/// statements.
fn of_organizations(logged: Vec<LoggedStatement>) -> Vec<Vec<LoggedStatement>> {
    let mut open: BTreeMap<String, Vec<LoggedStatement>> = BTreeMap::new();
    let mut ended = Vec::new();
    for statement in logged {
        let sql = sql_of(&statement.message);
        let session = statement.session.clone();
        if opens(&sql) {
            open.insert(session, vec![statement]);
        } else if let Some(transaction) = open.get_mut(&session) {
            transaction.push(statement);
            if matches!(sql.as_str(), "COMMIT" | "ROLLBACK") {
                ended.extend(open.remove(&session));
            }
        }
    }
    ended
}

/// Whether `sql` opens a transaction of an organisation.
fn opens(sql: &str) -> bool {
    sql.starts_with("BEGIN") && sql.contains("; SET LOCAL ROLE provatia_platform_organization")
}

/// The SQL of `message`, `statement: <SQL>` or `execute <name>: <SQL>`, on
/// one line.
fn sql_of(message: &str) -> String {
    let (_, sql) = message
        .split_once(": ")
        .expect("a statement of the log has its SQL");
    sql.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The values of a statement's parameters as `EXECUTE` takes them,
/// `('<value>', NULL)`, from what the log gives of them in `detail`,
/// `Parameters: $1 = '<value>', $2 = NULL`; empty for a statement without
/// one.
fn values_of(detail: &str) -> String {
    let mut given = Vec::new();
    for number in 1.. {
        let Some((_, value)) = detail.split_once(&format!("${number} = ")) else {
            break;
        };
        let next = format!(", ${} = ", number + 1);
        given.push(value.split_once(&next).map_or(value, |(value, _)| value));
    }
    if given.is_empty() {
        String::new()
    } else {
        format!("({})", given.join(", "))
    }
}

/// The rows the scans of the plan `node` and of the plans under it read:
/// those each returns and those its conditions pass over, in every loop.
fn scanned(node: &serde_json::Value) -> u64 {
    let count = |name: &str| node[name].as_f64().unwrap_or(0.0);
    let own = if node["Node Type"]
        .as_str()
        .is_some_and(|kind| kind.ends_with("Scan"))
    {
        let rows = count("Actual Rows")
            + count("Rows Removed by Filter")
            + count("Rows Removed by Index Recheck");
        // Whole rows, so the product is exact.
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a count of rows, whole and not negative"
        )]
        let read = (rows * count("Actual Loops")).round() as u64;
        read
    } else {
        0
    };
    own + node["Plans"]
        .as_array()
        .into_iter()
        .flatten()
        .map(scanned)
        .sum::<u64>()
}
