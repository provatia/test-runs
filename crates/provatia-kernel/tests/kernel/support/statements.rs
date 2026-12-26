//! What the statements PostgreSQL logs for a test's database show of the
//! kernel.

use std::collections::{BTreeMap, BTreeSet};

use provatia_service_testing::LoggedStatement;
use serde_json::Value;

/// Whether `statement` reads an attempt's state, as a candidate's request
/// for the state does, a following request each time it reads it: once
/// before it waits, and again when it is woken.
pub(crate) fn reads_attempt_state(statement: &LoggedStatement) -> bool {
    statement
        .message
        .contains("SELECT attempt.state, attempt.awaiting_stage, attempt.version")
}

/// Whether `statement` reads the plan of an attempt, as a request does that
/// may need an item the candidate is not at.
pub(crate) fn reads_plan(statement: &LoggedStatement) -> bool {
    statement
        .message
        .contains("FROM attempt_plans WHERE attempt_id = $1")
}

/// Whether `statement` reads item sessions of an attempt to restore them.
pub(crate) fn reads_item_sessions(statement: &LoggedStatement) -> bool {
    statement.message.contains("revision, interaction_states")
        && statement.message.contains("FROM item_sessions")
}

/// The places in the plan at which each read of item sessions among
/// `statements` looks, as `0 299`, or, where it reads the others, as
/// `all but 0 299`.
pub(crate) fn item_sessions_read(statements: &[LoggedStatement]) -> Vec<String> {
    let reads = statements.iter().filter(|read| reads_item_sessions(read));
    reads
        .map(|read| {
            let places: BTreeSet<i32> = values_bound(read)
                .iter()
                .skip(1)
                .flat_map(|value| value.trim_matches(['{', '}']).split(','))
                .map(|place| place.parse().expect("a place in the plan is bound"))
                .collect();
            let places: Vec<String> = places.iter().map(ToString::to_string).collect();
            let others = if read.message.contains("<> ALL") {
                "all but "
            } else {
                ""
            };
            format!("{others}{}", places.join(" "))
        })
        .collect()
}

/// The values that `statement` binds, none of which holds a quotation mark, in
/// order.
pub(crate) fn values_bound(statement: &LoggedStatement) -> Vec<&str> {
    statement.detail.split('\'').skip(1).step_by(2).collect()
}

/// The statements of `statements` that transactions acting for a tenant
/// sent, their opening and their end included, in order: those of requests
/// and of the work on a tenant's rows, without what an instance reads while
/// nothing is asked of it, such as the claims of its queues, and without
/// the types sqlx looks up once for each connection.
pub(crate) fn in_tenant_transactions(statements: Vec<LoggedStatement>) -> Vec<LoggedStatement> {
    let mut acting: BTreeMap<String, bool> = BTreeMap::new();
    statements
        .into_iter()
        .filter(|statement| {
            if statement.message.starts_with("statement: BEGIN") {
                let acts = statement.message.contains("SET LOCAL ROLE provatia_tenant");
                acting.insert(statement.session.clone(), acts);
                return acts;
            }
            let ends = ["statement: COMMIT", "statement: ROLLBACK"]
                .iter()
                .any(|end| statement.message.starts_with(end));
            if ends {
                acting.remove(&statement.session).unwrap_or(false)
            } else {
                acting.get(&statement.session).copied().unwrap_or(false)
                    && !statement.message.contains("pg_catalog.pg_type")
            }
        })
        .collect()
}

/// The pages that the statements whose plans are among `statements` read to
/// find rows, in memory or from disk. Those a row is written to are left
/// out: they vary with the room that the last page of the table has left.
pub(crate) fn pages_read(statements: &[LoggedStatement]) -> i64 {
    statements
        .iter()
        .filter_map(|statement| statement.message.strip_prefix("duration: "))
        .map(|logged| {
            let (_, plan) = logged.split_once("plan:").expect("the plan is logged");
            let plan: Value = serde_json::from_str(plan).expect("the plan is JSON");
            read_by(&plan["Plan"])
        })
        .sum()
}

/// Each statement of `statements`, logged with its plan, that read more than
/// `most` rows of a table, those it passed over included, with each such
/// read.
pub(crate) fn rows_passed_over(statements: &[LoggedStatement], most: i32) -> Vec<String> {
    fn find(node: &Value, most: f64, found: &mut Vec<String>) {
        let count = |name: &str| node[name].as_f64().unwrap_or_default();
        let rows = (count("Actual Rows")
            + count("Rows Removed by Filter")
            + count("Rows Removed by Index Recheck"))
            * count("Actual Loops");
        if node["Relation Name"].is_string() && rows > most {
            found.push(format!(
                "{rows} rows by a {} of {} through {}",
                node["Node Type"], node["Relation Name"], node["Index Name"]
            ));
        }
        for below in node["Plans"].as_array().into_iter().flatten() {
            find(below, most, found);
        }
    }
    statements
        .iter()
        .filter_map(|statement| statement.message.split_once("plan:"))
        .filter_map(|(_, plan)| {
            let plan: Value = serde_json::from_str(plan).expect("the plan is JSON");
            let mut found = Vec::new();
            find(&plan["Plan"], f64::from(most), &mut found);
            (!found.is_empty()).then(|| format!("{}\n{}", found.join("\n"), plan["Query Text"]))
        })
        .collect()
}

/// Asserts that `operation` sent no more statements on a large collection,
/// `large`, than on a small one, `small`, naming each sent more often.
pub(crate) fn assert_constant(
    operation: &str,
    small: &[LoggedStatement],
    large: &[LoggedStatement],
) {
    assert!(!small.is_empty(), "{operation} sent no statement");
    let counted = |statements: &[LoggedStatement]| {
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        // A plan that `auto_explain` logs follows its statement's duration.
        let executed = statements
            .iter()
            .filter(|statement| !statement.message.starts_with("duration: "));
        for statement in executed {
            // The name of a prepared statement is its connection's.
            let (_, text) = statement
                .message
                .split_once(": ")
                .expect("a statement is logged after its name");
            // Both may be of tenants of their own.
            let text = text
                .split_once("provatia.tenant = ")
                .map_or(text, |(opening, _)| opening);
            *counts.entry(text.to_owned()).or_default() += 1;
        }
        counts
    };
    let before = counted(small);
    let grown: Vec<String> = counted(large)
        .into_iter()
        .filter_map(|(text, count)| {
            let sent = before.get(&text).copied().unwrap_or(0);
            (count > sent).then(|| format!("{sent} -> {count}: {text}"))
        })
        .collect();
    assert!(grown.is_empty(), "{operation} grows:\n{}", grown.join("\n"));
}

/// Asserts that every statement of `statements` that names an attempt of
/// `tenants`, the UUID of each attempt with that of its tenant, runs in a
/// transaction acting for that tenant: one that set the tenant and has not
/// since ended.
pub(crate) fn assert_acting_for(
    statements: &[LoggedStatement],
    tenants: &BTreeMap<String, String>,
) {
    let mut acting_for: BTreeMap<&str, &str> = BTreeMap::new();
    for statement in statements {
        if let Some((_, tenant)) = statement.message.split_once("provatia.tenant = ") {
            acting_for.insert(&statement.session, tenant);
        } else if ["BEGIN", "COMMIT", "ROLLBACK"]
            .iter()
            .any(|word| statement.message.contains(word))
        {
            acting_for.remove(statement.session.as_str());
        }
        // A notification of a change, sent after its commit, names the
        // attempt and reads no row.
        if statement.message.contains("pg_notify") {
            continue;
        }
        for (attempt, tenant) in tenants {
            if statement.detail.contains(attempt.as_str()) {
                let acted_for = acting_for.get(statement.session.as_str()).copied();
                assert!(
                    acted_for.is_some_and(|named| named.contains(tenant.as_str())),
                    "{} names {attempt} acting for {acted_for:?}",
                    statement.message
                );
            }
        }
    }
}

/// The pages that `node` of a plan and those below it read to find rows. The
/// pages of a node include those of the nodes below it ("Using EXPLAIN" in
/// the PostgreSQL documentation). Only a node that reads a table or an index,
/// or locks the rows found, finds rows: one that computes values, such as the
/// defaults of a row inserted, reads the system catalogs, some 50 pages, once
/// the server has told its session to forget what it knew of them, as it does
/// to every session when tests beside this one create and drop many tables.
fn read_by(node: &Value) -> i64 {
    let pages = |node: &Value| -> i64 {
        ["Shared Hit Blocks", "Shared Read Blocks"]
            .iter()
            .filter_map(|pages| node[pages].as_i64())
            .sum()
    };
    let below = node["Plans"].as_array().map_or(&[][..], Vec::as_slice);
    let finds = match node["Node Type"].as_str() {
        Some("ModifyTable") => false,
        Some("LockRows") => true,
        _ => ["Relation Name", "Index Name"]
            .iter()
            .any(|name| node[name].is_string()),
    };
    let own = if finds {
        pages(node) - below.iter().map(pages).sum::<i64>()
    } else {
        0
    };
    own + below.iter().map(read_by).sum::<i64>()
}
