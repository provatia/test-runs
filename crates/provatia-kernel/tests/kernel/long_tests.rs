//! What a candidate's requests read and write of a test of 300 items.

use provatia_kernel::id::TenantId;
use reqwest::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

use provatia_service_testing::LoggedStatement;

use crate::support::documents::{item_package, item_ref};
use crate::support::{CandidateAttempt, SCOPES, Tenant, attempt_uuid, float};

/// The rows of its table that `statement`, a read of plan rows or item
/// sessions at the plan indexes it binds as `$2`, and of the plan row of
/// the item key it binds as `$3` if it binds one, logged with its
/// parameters, reads when it runs again in a transaction of `tenant` with a
/// generic plan, the one PostgreSQL keeps for a statement whatever values
/// are bound: each row the plan's scans return or filter out, from
/// `EXPLAIN (ANALYZE)`. The planner chooses among the indexes by the
/// statistics [`gather_statistics`] left; it is kept from reading a whole
/// table, which costs less than any index in a table of a test's few rows
/// and more in one of a running kernel's.
async fn rows_read_generically(
    database: &PgPool,
    tenant: &str,
    statement: &LoggedStatement,
) -> u64 {
    let (_, sql) = statement
        .message
        .split_once(": ")
        .expect("a statement is logged after its name");
    let (_, parameters) = statement
        .detail
        .split_once("$1 = ")
        .expect("the statement is logged with its parameters");
    let (attempt, bound) = parameters
        .split_once(", $2 = ")
        .expect("the statement binds the plan indexes as $2");
    let (types, arguments) = match bound.split_once(", $3 = ") {
        Some((indexes, key)) => (
            "uuid, integer[], text",
            format!("{attempt}, {indexes}, {key}"),
        ),
        None => ("uuid, integer[]", format!("{attempt}, {bound}")),
    };
    let tenant = tenant
        .parse::<TenantId>()
        .expect("a tenant identifier")
        .uuid();
    let mut transaction = database.begin().await.expect("a transaction begins");
    for setting in [
        "SET LOCAL ROLE provatia_tenant",
        "SET LOCAL plan_cache_mode = force_generic_plan",
        "SET LOCAL enable_seqscan = off",
    ] {
        sqlx::query(setting)
            .execute(&mut *transaction)
            .await
            .expect("the transaction is set as the kernel's");
    }
    sqlx::query("SELECT set_config('provatia.tenant', $1, true)")
        .bind(tenant.to_string())
        .execute(&mut *transaction)
        .await
        .expect("the tenant is set");
    // The statement and its parameters come from the server's log of the
    // kernel's own statements.
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "PREPARE generic ({types}) AS {sql}"
    )))
    .execute(&mut *transaction)
    .await
    .expect("the logged statement is prepared");
    let plan: Value = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "EXPLAIN (ANALYZE, FORMAT JSON) EXECUTE generic ({arguments})"
    )))
    .fetch_one(&mut *transaction)
    .await
    .expect("the logged statement is explained");
    sqlx::query("DEALLOCATE generic")
        .execute(&mut *transaction)
        .await
        .expect("the statement is deallocated");
    transaction.rollback().await.expect("the transaction ends");
    rows_scanned(&plan[0]["Plan"])
}

/// Gathers the statistics of the tables of plans and item sessions from the
/// rows they hold, as autovacuum does on a running kernel's database.
async fn gather_statistics(database: &PgPool) {
    sqlx::query("ANALYZE attempt_plans, item_sessions")
        .execute(database)
        .await
        .expect("the tables are analysed");
}

/// The rows the scans of `node`, a plan node of `EXPLAIN (ANALYZE, FORMAT
/// JSON)`, and of the nodes below it return or filter out.
fn rows_scanned(node: &Value) -> u64 {
    let count = |name: &str| node[name].as_f64().unwrap_or(0.0);
    let own = if node.get("Relation Name").is_some() {
        count("Actual Rows") * count("Actual Loops")
            + count("Rows Removed by Filter")
            + count("Rows Removed by Index Recheck")
    } else {
        0.0
    };
    let below: u64 = node["Plans"]
        .as_array()
        .map_or(0, |plans| plans.iter().map(rows_scanned).sum());
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a count of rows, whole and not negative"
    )]
    let own = own as u64;
    own + below
}

/// The planets package with its test's third item repeated, so that the test
/// has 300 items.
fn long_planets() -> Vec<(String, Vec<u8>)> {
    let third = r#"<qti-assessment-item-ref identifier="I3" href="items/item-3.xml"/>"#;
    let references: Vec<String> = (3..=300)
        .map(|n| third.replace("I3", &format!("I{n}")))
        .collect();
    provatia_service_testing::content::edited("test.xml", third, &references.concat())
}

/// A request restores only the items it reads or changes, so in a test of
/// 300 items each request reads the plan rows and item sessions of the item
/// it reads or changes, and a move of the two it leaves and reaches, at the
/// first item as at the 300th, and each of those reads reads only those
/// rows even with the generic plan PostgreSQL may keep for it. A save reads
/// the row of the item it names by its key, and no other key of the plan.
#[tokio::test]
async fn a_request_in_a_long_test_reads_the_rows_of_the_items_it_changes() {
    let attempt = CandidateAttempt::start_logging_statements_of(&long_planets()).await;
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    let saved = attempt.save("I1", "save-1", 0, "ChoiceA").await;
    assert_eq!(saved.status, StatusCode::OK);
    let moved = attempt.move_to("I1", "I300").await;
    assert_eq!(moved.status, StatusCode::OK);
    let saved = attempt.save("I300", "save-300", 0, "ChoiceA").await;
    assert_eq!(saved.status, StatusCode::OK);
    let saved = attempt.save("I1", "save-1-again", 1, "ChoiceB").await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());

    // The plan indexes each read of `table` binds, as `$2`.
    let indexes = |statements: &[LoggedStatement], table: &str| -> Vec<String> {
        statements
            .iter()
            .filter(|statement| statement.message.contains(&format!("FROM {table}")))
            .filter_map(|statement| {
                let (_, indexes) = statement.detail.split_once("$2 = '")?;
                Some(indexes.split('\'').next()?.to_owned())
            })
            .collect()
    };
    let statements = attempt
        .tenant
        .statements_once(|statements| indexes(statements, "attempt_plans").len() == 5)
        .await;
    // The item view and the save at I1, then the move to I300, which leaves
    // I1, the save at I300, and the save at I1 from I300, which reads I1's
    // row by its key.
    assert_eq!(
        indexes(&statements, "attempt_plans"),
        ["{0}", "{0}", "{0,299}", "{299}", "{299}"]
    );
    assert_eq!(
        indexes(&statements, "item_sessions"),
        ["{0}", "{0}", "{0,299}", "{299}", "{0,299}"]
    );
    let keys_read = statements
        .iter()
        .filter(|statement| {
            statement
                .message
                .contains("SELECT item_key FROM attempt_plans")
        })
        .count();
    assert_eq!(keys_read, 2, "the item view and the move read every key");
    let database = attempt.tenant.database();
    // Every item presented, as late in a long attempt: the first item's
    // session copied, for this check alone, to each plan index without one.
    sqlx::query(
        "INSERT INTO item_sessions
         SELECT tenant_id, attempt_id, copy, session, revision, interaction_states
         FROM item_sessions, generate_series(1, 298) AS copy
         WHERE attempt_id = $1 AND plan_index = 0",
    )
    .bind(attempt_uuid(&attempt.id))
    .execute(&database)
    .await
    .expect("the first item's session is copied");
    gather_statistics(&database).await;
    let tenant = attempt.tenant.client.tenant();
    // A save reads the plan row at the current index and the row of the
    // key it names, which is the same row when it names the current item.
    for (table, read) in [
        ("attempt_plans", [1, 2, 2, 2, 2]),
        ("item_sessions", [1, 1, 2, 1, 2]),
    ] {
        let mut rows = Vec::new();
        for statement in statements.iter().filter(|statement| {
            statement.message.contains(&format!("FROM {table}"))
                && statement.detail.contains("$2 = '")
        }) {
            rows.push(rows_read_generically(&database, tenant, statement).await);
        }
        assert_eq!(rows, read, "the rows of {table} read");
    }
}

/// A tenant that starts its attempts after the statistics were gathered is
/// in none of them. A planner that looks the tenant up in them expects it
/// to have no rows, and so takes an index that finds every row of the
/// tenant, or of the attempt, for as cheap as the one that finds the item's.
///
/// kernel/performance#Tenant absent from the statistics
#[tokio::test]
async fn a_tenant_absent_from_the_statistics_reads_only_the_rows_of_its_attempt() {
    let tenant = Tenant::logging_statements(&SCOPES).await;
    let database = tenant.database();
    let files = long_planets();
    let known = tenant.other_tenant(&SCOPES).await;
    let (_, delivery) = known.deliver(&files).await;
    // Its attempt gives the tables rows, and so statistics.
    known.start_attempt(&delivery, "candidate-1").await;
    gather_statistics(&database).await;

    let attempt = CandidateAttempt::start_of(tenant, &files).await;
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    let saved = attempt.save("I1", "save-1", 0, "ChoiceA").await;
    assert_eq!(saved.status, StatusCode::OK);

    let uuid = attempt_uuid(&attempt.id).to_string();
    let reads_the_plan = |statement: &&LoggedStatement| {
        statement.message.contains("FROM attempt_plans")
            && statement.detail.contains(&uuid)
            && statement.detail.contains("$2 = '")
    };
    let statements = attempt
        .tenant
        .statements_once(|statements| statements.iter().filter(reads_the_plan).count() == 2)
        .await;
    let mut rows = Vec::new();
    for statement in statements.iter().filter(reads_the_plan) {
        rows.push(
            rows_read_generically(&database, attempt.tenant.client.tenant(), statement).await,
        );
    }
    assert_eq!(rows, [1, 2], "the item view's rows and the save's");
}

/// Ending an attempt writes the session of every item presented, in one
/// statement, so that the round trips to the database do not grow with the
/// length of the test, and none of an item the candidate was never at.
#[tokio::test]
async fn the_end_of_a_long_test_writes_the_items_presented_in_one_statement() {
    let attempt = CandidateAttempt::start_logging_statements_of(&long_planets()).await;
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    for (from, to) in [("I1", "I2"), ("I2", "I300")] {
        let moved = attempt.move_to(from, to).await;
        assert_eq!(moved.status, StatusCode::OK, "{}", moved.text());
    }
    assert_eq!(attempt.end().await.status, StatusCode::OK);

    let count = |statements: &[LoggedStatement], text: &str| {
        statements
            .iter()
            .filter(|statement| statement.message.contains(text))
            .count()
    };
    let statements = attempt
        .tenant
        .statements_once(|statements| count(statements, "INSERT INTO results") == 1)
        .await;
    assert_eq!(
        count(&statements, "INSERT INTO item_sessions"),
        4,
        "the first item's as it was presented, one for the item left and the item presented by \
         each move, and one for the 3 of the end"
    );
    let written: Vec<i32> = sqlx::query_scalar(
        "SELECT plan_index FROM item_sessions WHERE attempt_id = $1 ORDER BY plan_index",
    )
    .bind(attempt_uuid(&attempt.id))
    .fetch_all(&attempt.tenant.database())
    .await
    .expect("the item sessions are read");
    assert_eq!(written, [0, 1, 299]);
}

/// In a linear test that reads no outcome before its end, a move submits
/// the item left and needs no other but the one it reaches, and neither
/// does a submission: a move in a test of 300 items reads the plan rows and
/// item sessions of those two, and stores no session of an item the
/// candidate has not reached. The outcomes of the ended test count the
/// items the moves submitted.
///
/// kernel/performance#Move in a linear test
#[tokio::test]
async fn a_move_in_a_long_linear_test_reads_only_the_items_it_leaves_and_reaches() {
    let files: Vec<(String, Vec<u8>)> = long_planets()
        .into_iter()
        .map(|(path, bytes)| {
            let bytes = if path == "test.xml" {
                String::from_utf8(bytes)
                    .expect("the test is UTF-8")
                    .replace(
                        r#"navigation-mode="nonlinear""#,
                        r#"navigation-mode="linear""#,
                    )
                    .into_bytes()
            } else {
                bytes
            };
            (path, bytes)
        })
        .collect();
    let attempt = CandidateAttempt::start_logging_statements_of(&files).await;
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    let saved = attempt.save("I1", "save-1", 0, "ChoiceB").await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
    let moved = attempt.move_from("I1", "next").await;
    assert_eq!(moved.status, StatusCode::OK, "{}", moved.text());
    let submitted = attempt.submit("I2", 0).await;
    assert_eq!(submitted.status, StatusCode::OK, "{}", submitted.text());
    let moved = attempt.move_from("I2", "next").await;
    assert_eq!(moved.status, StatusCode::OK, "{}", moved.text());

    // The plan indexes each read of `table` binds, or `every` for a read
    // of every row.
    let indexes = |statements: &[LoggedStatement], table: &str| -> Vec<String> {
        statements
            .iter()
            .filter(|statement| {
                statement.message.contains(&format!("FROM {table}"))
                    && statement.message.contains("SELECT plan_index")
            })
            .map(|statement| match statement.detail.split_once("$2 = '") {
                Some((_, bound)) => bound.split('\'').next().unwrap_or_default().to_owned(),
                None => "every".to_owned(),
            })
            .collect()
    };
    let statements = attempt
        .tenant
        .statements_once(|statements| indexes(statements, "item_sessions").len() == 5)
        .await;
    for table in ["attempt_plans", "item_sessions"] {
        assert_eq!(
            indexes(&statements, table),
            ["{0}", "{0}", "{0,1}", "{1}", "{1,2}"],
            "the reads of {table}"
        );
    }
    let stored: i64 =
        sqlx::query_scalar("SELECT count(*) FROM item_sessions WHERE attempt_id = $1")
            .bind(attempt_uuid(&attempt.id))
            .fetch_one(&attempt.tenant.database())
            .await
            .expect("the item sessions are counted");
    assert_eq!(stored, 3, "the items the candidate reached");
    assert_eq!(attempt.end().await.status, StatusCode::OK);
    let result = attempt
        .tenant
        .client
        .get(&format!("/v1/attempts/{}/result", attempt.id))
        .await;
    assert_eq!(result.json()["test_outcomes"]["SCORE"], float(1.0));
}

/// A play, an upload, and a save in a test of 300 items read the plan rows
/// of the current item and of the item they change, the latter by its key,
/// and no other key of the plan, at the first item as at the 300th and for
/// an item left.
#[tokio::test]
async fn a_change_to_one_item_of_a_long_test_reads_no_other_key_of_the_plan() {
    let one = item_ref("I1", "items/item.xml");
    let references: Vec<String> = (1..=300)
        .map(|n| item_ref(&format!("I{n}"), "items/item.xml"))
        .collect();
    let files: Vec<(String, Vec<u8>)> = item_package(
        r#"<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="file"/>
           <qti-response-declaration identifier="PLAYS" cardinality="single" base-type="integer"/>
           <qti-response-declaration identifier="ANSWER" cardinality="single" base-type="string"/>"#,
        r#"<qti-upload-interaction response-identifier="RESPONSE"/>
           <qti-media-interaction response-identifier="PLAYS" autostart="false" max-plays="3">
             <audio src="../media/briefing.mp3"/>
           </qti-media-interaction>
           <p><qti-text-entry-interaction response-identifier="ANSWER"/></p>"#,
    )
    .into_iter()
    .map(|(path, bytes)| {
        let bytes = if path == "test.xml" {
            String::from_utf8(bytes)
                .expect("the test is UTF-8")
                .replace(&one, &references.concat())
                .into_bytes()
        } else {
            bytes
        };
        (path, bytes)
    })
    .collect();
    let attempt = CandidateAttempt::start_logging_statements_of(&files).await;
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    let answer = json!({ "ANSWER": { "base": { "string": "Olympus Mons" } } });
    let changes = async |item: &str, revision: i64| {
        let played = attempt
            .play(item, &format!("play-{item}"), revision, "PLAYS")
            .await;
        assert_eq!(played.status, StatusCode::OK, "{}", played.text());
        let uploaded = attempt
            .upload(
                item,
                (&format!("upload-{item}"), revision + 1),
                ("report.pdf", "application/pdf"),
                b"%PDF-1.7\n".to_vec(),
            )
            .await;
        assert_eq!(uploaded.status, StatusCode::OK, "{}", uploaded.text());
        let saved = attempt
            .save_responses(item, &format!("save-{item}"), revision + 2, &answer)
            .await;
        assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
    };
    changes("I1", 0).await;
    assert_eq!(attempt.move_to("I1", "I300").await.status, StatusCode::OK);
    changes("I300", 0).await;
    changes("I1", 3).await;

    // The plan index and the item key each read of a change binds, as `$2`
    // and `$3`.
    let reads = |statements: &[LoggedStatement]| -> Vec<(String, String)> {
        statements
            .iter()
            .filter(|statement| statement.message.contains("FROM attempt_plans"))
            .filter_map(|statement| {
                let (_, bound) = statement.detail.split_once("$2 = '")?;
                let (indexes, key) = bound.split_once("', $3 = '")?;
                Some((indexes.to_owned(), key.trim_end_matches('\'').to_owned()))
            })
            .collect()
    };
    let statements = attempt
        .tenant
        .statements_once(|statements| reads(statements).len() == 12)
        .await;
    // A play, an upload, which reads the item once to check the upload and
    // again to record it, and a save of each item in turn.
    let at = |indexes: &str, key: &str| vec![(indexes.to_owned(), key.to_owned()); 4];
    assert_eq!(
        reads(&statements),
        [at("{0}", "I1"), at("{299}", "I300"), at("{299}", "I1")].concat()
    );
    let keys_read = statements
        .iter()
        .filter(|statement| {
            statement
                .message
                .contains("SELECT item_key FROM attempt_plans")
        })
        .count();
    assert_eq!(keys_read, 2, "the item view and the move read every key");
    let database = attempt.tenant.database();
    gather_statistics(&database).await;
    let tenant = attempt.tenant.client.tenant();
    let mut rows = Vec::new();
    for statement in statements.iter().filter(|statement| {
        statement.message.contains("FROM attempt_plans") && statement.detail.contains("$3 = '")
    }) {
        rows.push(rows_read_generically(&database, tenant, statement).await);
    }
    assert_eq!(
        rows, [2; 12],
        "the row at the current index and the row of the key"
    );
}

/// A move in a linear part with simultaneous submission restores the item
/// it leaves and the next, and every item only when it can end the test
/// part, as the runtime reports.
#[tokio::test]
async fn a_move_restores_every_item_only_when_it_can_end_the_test_part() {
    let files = provatia_service_testing::content::edited(
        "test.xml",
        r#"navigation-mode="nonlinear" submission-mode="individual""#,
        r#"navigation-mode="linear" submission-mode="simultaneous""#,
    );
    let attempt = CandidateAttempt::start_logging_statements_of(&files).await;
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    for from in ["I1", "I2", "I3"] {
        let moved = attempt.move_from(from, "next").await;
        assert_eq!(moved.status, StatusCode::OK, "{}", moved.text());
    }
    // The plan indexes each read of the plan's rows binds as `$2`, or
    // `every other` for a read of the rows not at them.
    let indexes = |statements: &[LoggedStatement]| -> Vec<String> {
        statements
            .iter()
            .filter(|statement| statement.message.contains("SELECT plan_index, item_key"))
            .map(|statement| match statement.detail.split_once("$2 = '") {
                Some((_, bound)) if statement.message.contains("= ANY") => {
                    bound.split('\'').next().unwrap_or_default().to_owned()
                }
                _ => "every other".to_owned(),
            })
            .collect()
    };
    let statements = attempt
        .tenant
        .statements_once(|statements| indexes(statements).len() == 5)
        .await;
    assert_eq!(
        indexes(&statements),
        ["{0}", "{0,1}", "{1,2}", "{2,3}", "every other"],
        "the item view, two ordinary moves, and the move from the last item"
    );
}
