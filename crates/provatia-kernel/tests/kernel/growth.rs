//! What a candidate's requests cost the database, in a small collection and
//! in a large one, once an earlier attempt has filled the instance's caches:
//! the statements they send and the pages those read, from the server's log,
//! and the rows they write. Counts are compared and no time, which other
//! work on the machine changes.

use provatia_service_testing::LoggedStatement;
use reqwest::StatusCode;
use serde_json::{Value, json};

use crate::support::documents::{
    ESSAY, ITEM_TYPE, SECTION_TYPE, STIMULUS_TYPE, TEST_TYPE, essays, item, item_ref, package,
    section, section_ref, stimulus, test,
};
use crate::support::{
    CANDIDATE, CandidateAttempt, Checked, SCOPES, Tenant, assert_constant, attempt_uuid, float,
    pages_read,
};

/// The lengths of the tests whose requests are compared.
const ITEMS: [usize; 2] = [10, 100];

/// The statements of a request, by what the request is.
type Requests = Vec<(&'static str, Vec<LoggedStatement>)>;

/// A package of a test of `items` references, `I1` on, to one item.
fn long_test(items: usize) -> Vec<(String, Vec<u8>)> {
    let references: Vec<String> = (1..=items)
        .map(|n| item_ref(&format!("I{n}"), "items/item.xml"))
        .collect();
    package(&[
        (
            TEST_TYPE,
            "test.xml".to_owned(),
            test("planets", &references.concat()),
        ),
        (
            ITEM_TYPE,
            "items/item.xml".to_owned(),
            item("item", "Red planet", None),
        ),
    ])
}

/// [`long_test`], navigated in linear mode, its third item with a
/// pre-condition, so that each move reads every item.
fn conditioned_test(items: usize) -> Vec<(String, Vec<u8>)> {
    long_test(items)
        .into_iter()
        .map(|(path, bytes)| {
            let text = String::from_utf8(bytes)
                .expect("each file is UTF-8")
                .replace(
                    r#"navigation-mode="nonlinear""#,
                    r#"navigation-mode="linear""#,
                )
                .replace(
                    r#"identifier="I3" href="items/item.xml"/>"#,
                    r#"identifier="I3" href="items/item.xml"><qti-pre-condition><qti-base-value base-type="boolean">true</qti-base-value></qti-pre-condition></qti-assessment-item-ref>"#,
                );
            (path, text.into_bytes())
        })
        .collect()
}

/// A package of a test of ten items, `I1` on, in `documents` section
/// documents, each document with a rubric block for the candidate and each
/// item with a stimulus and a portable custom interaction of its own.
fn sectioned_test(documents: usize) -> Vec<(String, Vec<u8>)> {
    let sections: Vec<String> = (1..=documents)
        .map(|n| section_ref(&format!("D{n}"), &format!("sections/{n}.xml")))
        .collect();
    let mut resources = vec![
        (
            TEST_TYPE,
            "test.xml".to_owned(),
            test("planets", &sections.concat()),
        ),
        (
            "webcontent",
            "modules/graph.js".to_owned(),
            "define([], function () { return {}; });".to_owned(),
        ),
        ("webcontent", "images/mars.png".to_owned(), String::new()),
    ];
    for n in 1..=documents {
        let items: Vec<String> = (1..=10)
            .filter(|item| item % documents == n % documents)
            .map(|item| item_ref(&format!("I{item}"), &format!("../items/{item}.xml")))
            .collect();
        let rubric = r#"<qti-rubric-block use="instructions" view="candidate"><qti-content-body><p>Choose one planet.</p></qti-content-body></qti-rubric-block>"#;
        resources.push((
            SECTION_TYPE,
            format!("sections/{n}.xml"),
            section(
                &format!("D{n}"),
                "Planets",
                &format!("{rubric}{}", items.concat()),
            ),
        ));
    }
    for n in 1..=10 {
        let graph = item(
            &format!("item-{n}"),
            "Red planet",
            Some(&format!("../stimuli/{n}.xml")),
        )
        .replace(
            "<qti-outcome-declaration",
            r#"<qti-response-declaration identifier="GRAPH" cardinality="single" base-type="integer"/><qti-outcome-declaration"#,
        )
        .replace(
            "</qti-item-body>",
            r#"<qti-portable-custom-interaction response-identifier="GRAPH" custom-interaction-type-identifier="urn:fdc:example.org:pci:graph" module="graph">
                 <qti-interaction-modules><qti-interaction-module id="graph" primary-path="modules/graph"/></qti-interaction-modules>
                 <qti-interaction-markup/>
               </qti-portable-custom-interaction></qti-item-body>"#,
        );
        resources.push((ITEM_TYPE, format!("items/{n}.xml"), graph));
        resources.push((
            STIMULUS_TYPE,
            format!("stimuli/{n}.xml"),
            stimulus(&format!("stimulus-{n}"), "The red planet"),
        ));
    }
    package(&resources)
}

/// Whether `statement` reads the document of a content version, which a
/// request then parses.
fn reads_a_document(statement: &LoggedStatement) -> bool {
    statement.message.contains("FROM content_versions") && statement.message.contains("document")
}

/// The statements of each request of an attempt of the test of `files`,
/// which a candidate starts, answers at its first two items, ends, and
/// reviews, after another candidate has done the same.
async fn requests_of(tenant: &Tenant, files: &[(String, Vec<u8>)]) -> Requests {
    let (_, delivery) = tenant.client.deliver(files).await;
    let earlier = "candidate-of-an-earlier-attempt";
    requests(tenant, &delivery, earlier).await;
    requests(tenant, &delivery, CANDIDATE).await
}

/// The statements of each request of the attempt of `delivery` that
/// `candidate` starts, answers at its first two items, ends, and reviews.
async fn requests(tenant: &Tenant, delivery: &str, candidate: &str) -> Requests {
    let (attempt, start) = tenant
        .statements_of(CandidateAttempt::start_through(
            &tenant.client,
            delivery,
            candidate,
        ))
        .await;
    attempt.set_review_policy("responses_and_solutions").await;
    vec![
        ("start", start),
        (
            "first retrieval",
            statements_of(tenant, attempt.item()).await,
        ),
        ("retrieval", statements_of(tenant, attempt.item()).await),
        (
            "save",
            statements_of(tenant, attempt.save("I1", "save-1", 0, "ChoiceB")).await,
        ),
        (
            "submission",
            statements_of(tenant, attempt.submit("I1", 1)).await,
        ),
        (
            "move",
            statements_of(tenant, attempt.move_from("I1", "next")).await,
        ),
        ("end", statements_of(tenant, attempt.end()).await),
        (
            "review",
            statements_of(
                tenant,
                attempt.get(
                    &format!("/v1/attempts/{}/review", attempt.id),
                    &attempt.token,
                ),
            )
            .await,
        ),
    ]
}

/// The statements of `request`, which the kernel accepts.
async fn statements_of(
    tenant: &Tenant,
    request: impl Future<Output = Checked>,
) -> Vec<LoggedStatement> {
    let (answer, statements) = tenant.statements_of(request).await;
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.text());
    statements
}

/// A candidate's request verifies its candidate session token in the
/// transaction of its work, opened, with its role and its tenant, by one
/// statement, and writes the attempt's row, and its events, in one statement
/// at most; a client's start reads its credential in a transaction of its
/// own. No request sends more statements in a long test than in a short
/// one.
#[tokio::test]
async fn a_candidates_requests_send_as_many_statements_in_a_long_test_as_in_a_short_one() {
    let tenant = Tenant::logging_statements(&SCOPES).await;
    let [short, long] = ITEMS.map(long_test);
    let short = requests_of(&tenant, &short).await;
    let long = requests_of(&tenant, &long).await;
    for ((request, few), (_, many)) in short.iter().zip(&long) {
        assert_constant(request, few, many);
        let opened = many
            .iter()
            .filter(|statement| {
                statement.message.starts_with("statement: BEGIN")
                    && statement.message.contains("; SET LOCAL ROLE")
            })
            .count();
        let transactions = if *request == "start" { 2 } else { 1 };
        assert_eq!(
            opened, transactions,
            "the transactions of a {request}: {many:#?}"
        );
        for (written, what) in [
            ("UPDATE attempts", "its attempt"),
            ("INSERT INTO events", "events"),
        ] {
            let times = many
                .iter()
                .filter(|statement| statement.message.contains(written))
                .count();
            assert!(
                times <= 1,
                "a {request} writes {what} in {times} statements"
            );
        }
    }
    let counts: Vec<(&str, usize)> = long
        .iter()
        .map(|(request, statements)| (*request, statements.len()))
        .collect();
    assert_eq!(
        counts,
        [
            ("start", 15),
            ("first retrieval", 10),
            ("retrieval", 8),
            ("save", 9),
            ("submission", 11),
            ("move", 12),
            ("end", 13),
            ("review", 7),
        ]
    );
}

/// What a test is presented with, its section documents, stimuli, modules,
/// and their places, is read once and kept, so no request of a later
/// attempt reads a document, however many the test has.
#[tokio::test]
async fn a_candidates_requests_read_no_document_whatever_the_section_documents_of_the_test() {
    let tenant = Tenant::logging_statements(&SCOPES).await;
    let one = requests_of(&tenant, &sectioned_test(1)).await;
    let ten = requests_of(&tenant, &sectioned_test(10)).await;
    for ((request, few), (_, many)) in one.iter().zip(&ten) {
        assert_constant(request, few, many);
        assert!(!many.iter().any(reads_a_document), "a {request}: {many:#?}");
    }
}

/// A review of ten items sends the statements of a review of one.
#[tokio::test]
async fn a_review_sends_as_many_statements_for_many_items_as_for_one() {
    let tenant = Tenant::logging_statements(&SCOPES).await;
    let (_, delivery) = tenant.client.deliver(&sectioned_test(1)).await;
    let reviewed = async |candidate: &str, items: usize| {
        let attempt = CandidateAttempt::start_through(&tenant.client, &delivery, candidate).await;
        attempt.set_review_policy("responses_and_solutions").await;
        attempt.view().await;
        for n in 1..items {
            let moved = attempt.move_from(&format!("I{n}"), "next").await;
            assert_eq!(moved.status, StatusCode::OK, "{}", moved.text());
        }
        assert_eq!(attempt.end().await.status, StatusCode::OK);
        let (review, statements) = tenant.statements_of(attempt.review()).await;
        assert_eq!(review["items"].as_array().map(Vec::len), Some(items));
        statements
    };
    reviewed("candidate-of-an-earlier-attempt", 10).await;
    let one = reviewed("candidate-a1", 1).await;
    let ten = reviewed("candidate-a2", 10).await;
    assert_constant("review", &one, &ten);
}

/// A second test of items another test holds takes them as they are kept,
/// and its first attempt reads the document of the test alone.
#[tokio::test]
async fn a_test_takes_the_items_another_test_holds_without_reading_them() {
    let tenant = Tenant::logging_statements(&SCOPES).await;
    let files = long_test(3);
    let (import, delivery) = tenant.client.deliver(&files).await;
    let _first = CandidateAttempt::start_through(&tenant.client, &delivery, CANDIDATE).await;
    let root = import["root"].as_str().expect("the import names its root");
    let document = String::from_utf8(files[1].1.clone())
        .expect("the test is UTF-8")
        .replace(r#"identifier="planets""#, r#"identifier="planets-again""#);
    let created = tenant
        .client
        .create_content(root, "again.xml", &document, None)
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.text());
    let again = created.json()["id"]
        .as_str()
        .expect("the test has an identifier")
        .to_owned();
    let (delivery, statements) = tenant
        .statements_of(tenant.client.deliver_test(&again))
        .await;
    let read: Vec<&LoggedStatement> = statements
        .iter()
        .filter(|statement| reads_a_document(statement))
        .collect();
    assert!(
        read.iter()
            .all(|statement| !statement.message.contains("AS planned")),
        "{read:#?}"
    );
    let attempt = CandidateAttempt::start_through(&tenant.client, &delivery, CANDIDATE).await;
    let markup = attempt.view().await["markup"].to_string();
    assert!(markup.contains("Mars"), "{markup}");
}

/// A move in a linear test with a pre-condition reads every item, in as
/// many statements in a long test as in a short one, and each row once.
#[tokio::test]
async fn a_move_that_needs_every_item_reads_each_row_once() {
    let tenant = Tenant::logging_statements(&SCOPES).await;
    let [short, long] = ITEMS.map(conditioned_test);
    let short = requests_of(&tenant, &short).await;
    let long = requests_of(&tenant, &long).await;
    for ((request, few), (_, many)) in short.iter().zip(&long) {
        assert_constant(request, few, many);
    }
    let (_, moved) = long
        .iter()
        .find(|(request, _)| *request == "move")
        .expect("the candidate moves");
    for table in ["attempt_plans", "item_sessions"] {
        let reads: Vec<&str> = moved
            .iter()
            .filter(|statement| {
                statement.message.contains("SELECT plan_index")
                    && statement.message.contains(&format!("FROM {table}"))
            })
            .map(|statement| {
                let (_, indexes) = statement
                    .message
                    .rsplit_once("AND ")
                    .expect("the read names the indexes it takes or leaves");
                indexes
            })
            .collect();
        assert_eq!(
            reads,
            ["plan_index = ANY ($2)", "plan_index <> ALL ($2)"],
            "the reads of {table}"
        );
    }
}

/// What a request costs the database.
#[derive(Debug, Clone, Copy)]
struct Cost {
    /// The pages its statements read to find rows.
    pages: i64,
    /// The rows it writes, each version of a row counted.
    rows: i64,
    /// Their stored size, in bytes.
    bytes: i64,
}

impl Cost {
    /// Asserts that `operation` costs no more than in a small collection,
    /// `small`: it writes as many rows, of less than 10 % more bytes, and
    /// reads less than half as many pages more, as each index of a larger
    /// table may be a page deeper.
    fn assert_constant(self, operation: &str, small: Self) {
        assert!(small.pages > 0, "{operation} reads no page");
        assert!(
            self.rows == small.rows
                && self.bytes * 10 < small.bytes * 11
                && self.pages * 2 < small.pages * 3,
            "{operation} grows: {small:?} -> {self:?}"
        );
    }
}

/// What `request` returns, and what it costs the database.
async fn cost_of<T>(tenant: &Tenant, request: impl Future<Output = T>) -> (T, Cost) {
    let database = tenant.database();
    let before: i64 = sqlx::query_scalar(
        "SELECT pg_snapshot_xmax(pg_current_snapshot())::text::bigint % 4294967296",
    )
    .fetch_one(&database)
    .await
    .expect("the server counts its transactions");
    let (answer, statements) = tenant.statements_of(request).await;
    let pages = pages_read(&statements);
    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT tables.relname::text FROM pg_class AS tables
         JOIN pg_attribute AS columns
              ON columns.attrelid = tables.oid AND columns.attname = 'tenant_id'
         WHERE tables.relkind = 'r' AND tables.relnamespace = 'public'::regnamespace",
    )
    .fetch_all(&database)
    .await
    .expect("the tables are listed");
    let written: Vec<String> = tables
        .iter()
        .map(|table| {
            format!("SELECT pg_column_size({table}.*) AS bytes FROM {table} WHERE xmin::text::bigint >= {before}")
        })
        .collect();
    // The tables are the kernel's, and the number is one the server gave.
    let (rows, bytes) = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT count(*), coalesce(sum(bytes), 0)::bigint FROM ({}) AS written",
        written.join(" UNION ALL ")
    )))
    .fetch_one(&database)
    .await
    .expect("the rows written are counted");
    (answer, Cost { pages, rows, bytes })
}

/// What each request of the attempt of `delivery` that `candidate` starts
/// costs, after the statistics were gathered.
async fn costs(tenant: &Tenant, delivery: &str, candidate: &str) -> Vec<(&'static str, Cost)> {
    gather_statistics(tenant).await;
    let (attempt, start) = cost_of(
        tenant,
        CandidateAttempt::start_through(&tenant.client, delivery, candidate),
    )
    .await;
    attempt.view().await;
    vec![
        ("start", start),
        ("retrieval", accepted_cost(tenant, attempt.item()).await),
        (
            "save",
            accepted_cost(tenant, attempt.save("I1", "save-1", 0, "ChoiceB")).await,
        ),
        (
            "submission",
            accepted_cost(tenant, attempt.submit("I1", 1)).await,
        ),
        (
            "move",
            accepted_cost(tenant, attempt.move_from("I1", "next")).await,
        ),
        ("end", accepted_cost(tenant, attempt.end()).await),
    ]
}

/// What `request`, which the kernel accepts, costs the database.
async fn accepted_cost(tenant: &Tenant, request: impl Future<Output = Checked>) -> Cost {
    let (answer, cost) = cost_of(tenant, request).await;
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.text());
    cost
}

/// Gathers the statistics of `tenant`'s database, from which PostgreSQL
/// plans the statements that follow.
async fn gather_statistics(tenant: &Tenant) {
    sqlx::query("ANALYZE")
        .execute(&tenant.database())
        .await
        .expect("the statistics are gathered");
}

/// Copies the completed attempt `attempt` `count` times within its delivery,
/// with its plan, item sessions, trail, result, and the result's revision,
/// which the API would take longer than a test may to make.
async fn copy_attempt(tenant: &Tenant, attempt: &str, count: i32) {
    let mut transaction = tenant.database().begin().await.expect("a transaction");
    sqlx::query(
        "CREATE TEMPORARY TABLE copies ON COMMIT DROP AS
         SELECT jsonb_build_object('attempt_id', gen_random_uuid(), 'result_id', gen_random_uuid(),
                                   'candidate', 'copy-' || number) AS members
         FROM generate_series(1, $1) AS number",
    )
    .bind(count)
    .execute(&mut *transaction)
    .await
    .expect("the copies are named");
    for (table, belongs) in [
        ("attempts", "attempt_id = $1"),
        ("attempt_plans", "attempt_id = $1"),
        ("item_sessions", "attempt_id = $1"),
        ("attempt_trail", "attempt_id = $1"),
        ("results", "attempt_id = $1"),
        (
            "result_revisions",
            "result_id = (SELECT result_id FROM results WHERE attempt_id = $1)",
        ),
    ] {
        // The tables and conditions are those above.
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "INSERT INTO {table} SELECT copy.* FROM {table} AS copied CROSS JOIN copies
             CROSS JOIN LATERAL jsonb_populate_record(copied, copies.members) AS copy
             WHERE copied.{belongs}"
        )))
        .bind(attempt_uuid(attempt))
        .execute(&mut *transaction)
        .await
        .unwrap_or_else(|error| panic!("the rows of {table} are copied: {error}"));
    }
    transaction
        .commit()
        .await
        .expect("the copies are committed");
}

/// kernel/performance#Large delivery
#[tokio::test]
async fn a_candidates_requests_cost_as_much_in_a_large_delivery_as_in_a_small_one() {
    let tenant = Tenant::logging_plans(&SCOPES).await;
    let (_, delivery) = tenant.client.deliver(&long_test(10)).await;
    let template = CandidateAttempt::start_through(&tenant.client, &delivery, CANDIDATE).await;
    assert_eq!(template.end().await.status, StatusCode::OK);
    costs(&tenant, &delivery, "candidate-of-an-earlier-attempt").await;
    copy_attempt(&tenant, &template.id, 500).await;
    let small = costs(&tenant, &delivery, "candidate-of-the-small").await;
    copy_attempt(&tenant, &template.id, 4_500).await;
    let large = costs(&tenant, &delivery, "candidate-of-the-large").await;
    for ((operation, small), (_, large)) in small.into_iter().zip(large) {
        large.assert_constant(operation, small);
    }
}

/// kernel/performance#Short and long tests
#[tokio::test]
async fn a_request_for_one_item_reads_and_writes_no_other_in_a_long_test() {
    let tenant = Tenant::logging_plans(&SCOPES).await;
    let mut tests = Vec::new();
    for items in [10, 300] {
        let (_, delivery) = tenant.client.deliver(&long_test(items)).await;
        let earlier =
            CandidateAttempt::start_through(&tenant.client, &delivery, "candidate-a1").await;
        assert_eq!(earlier.end().await.status, StatusCode::OK);
        if tests.is_empty() {
            // With attempts of other candidates, no table is so small that
            // PostgreSQL reads it whole.
            copy_attempt(&tenant, &earlier.id, 2_000).await;
        }
        costs(&tenant, &delivery, "candidate-a2").await;
        tests.push(costs(&tenant, &delivery, CANDIDATE).await);
    }
    for ((operation, short), (_, long)) in tests[0].iter().zip(&tests[1]) {
        match *operation {
            "save" => long.assert_constant(operation, *short),
            // They also read the key of every item, from the index that holds
            // the keys: fewer than a page for ten more.
            "retrieval" | "submission" | "move" => {
                let pages = long.pages - (300 - 10) / 10;
                Cost { pages, ..*long }.assert_constant(operation, *short);
            }
            // A start and an end write what they record of every item.
            _ => {}
        }
    }
}

/// What each request of a candidate writes, in a test of ten items beside
/// 2,000 attempts of others, is held at what was measured (design decision
/// "Budgets are chosen before they are measured, and measured from the first
/// item on"): its rows at their number, and their bytes at their size and 1 %,
/// rounded up to 10 bytes, by which the seeds and times a stored session
/// holds, numbers of varying digits, may change it. The pages read are left
/// to the comparisons above: they vary by a quarter between runs with the
/// row versions an earlier write left.
#[tokio::test]
async fn a_candidates_requests_write_no_more_than_was_measured() {
    let tenant = Tenant::logging_plans(&SCOPES).await;
    let (_, delivery) = tenant.client.deliver(&long_test(10)).await;
    let earlier = CandidateAttempt::start_through(&tenant.client, &delivery, "candidate-a1").await;
    assert_eq!(earlier.end().await.status, StatusCode::OK);
    copy_attempt(&tenant, &earlier.id, 2_000).await;
    costs(&tenant, &delivery, "candidate-a2").await;
    let written: Vec<(&str, i64, i64)> = costs(&tenant, &delivery, CANDIDATE)
        .await
        .into_iter()
        .map(|(operation, cost)| (operation, cost.rows, cost.bytes))
        .collect();
    let most = [
        ("start", 13, 2_980),
        ("retrieval", 1, 120),
        ("save", 3, 1_880),
        ("submission", 3, 1_920),
        ("move", 4, 1_950),
        // 47 bytes of it say in the event when the attempt completed.
        ("end", 9, 5_200),
    ];
    for ((operation, rows, bytes), (_, budget_rows, budget_bytes)) in written.iter().zip(most) {
        assert!(
            *rows == budget_rows && *bytes <= budget_bytes,
            "a {operation} writes {rows} rows of {bytes} bytes, where {budget_rows} of at most \
             {budget_bytes} were measured"
        );
    }
}

/// A view also names the items answered, in a test part where the candidate
/// may move to any of them.
///
/// kernel/performance#Long test
#[tokio::test]
async fn a_save_and_a_view_cost_as_much_after_every_item_has_a_response_as_before() {
    const ITEMS: i32 = 300;
    let tenant = Tenant::logging_plans(&SCOPES).await;
    let (_, delivery) = tenant.client.deliver(&long_test(300)).await;
    let attempt = CandidateAttempt::start_through(&tenant.client, &delivery, CANDIDATE).await;
    attempt.view().await;
    let saved = attempt.save("I1", "save-1", 0, "ChoiceB").await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
    gather_statistics(&tenant).await;
    let first = accepted_cost(&tenant, attempt.save("I1", "save-2", 1, "ChoiceA")).await;
    let first_view = accepted_cost(&tenant, attempt.item()).await;
    // Every item of the test is the first one, under a key of its own: 298
    // saves and moves through the API would take longer than a test may.
    sqlx::query(
        "WITH answered AS (
             UPDATE attempts SET responded = decode(repeat('ff', ($2 - 1) / 8), 'hex') || '\\x07'
             WHERE attempt_id = $1)
         INSERT INTO item_sessions SELECT copy.* FROM item_sessions AS copied
         CROSS JOIN generate_series(1, $2 - 2) AS number
         CROSS JOIN LATERAL jsonb_populate_record(copied, jsonb_build_object('plan_index', number)) AS copy
         WHERE copied.attempt_id = $1",
    )
    .bind(attempt_uuid(&attempt.id))
    .bind(ITEMS)
    .execute(&tenant.database())
    .await
    .expect("each item between has a response");
    let last = format!("I{ITEMS}");
    let moved = attempt.move_to("I1", &last).await;
    assert_eq!(moved.status, StatusCode::OK, "{}", moved.text());
    let saved = attempt.save(&last, "save-3", 0, "ChoiceB").await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
    gather_statistics(&tenant).await;
    let later = accepted_cost(&tenant, attempt.save(&last, "save-4", 1, "ChoiceA")).await;
    later.assert_constant("a save", first);
    let (view, later) = cost_of(&tenant, attempt.item()).await;
    assert_eq!(
        view.json()["moves"]["answered"].as_array().map(Vec::len),
        Some(300)
    );
    later.assert_constant("a view", first_view);
}

/// What makes each text of the elements of the lists of a tenant with one
/// delivery, of 100 attempts, as long as it may be, in characters of 4
/// bytes where it is text, and each attempt's PNP document 64 KiB.
const AT_BOUNDS: [&str; 4] = [
    "UPDATE attempts
     SET candidate = rpad(candidate, 255, '𝄞'), pnp_document = repeat('a', 65536)",
    "UPDATE deliveries SET title = rpad(title, 200, '𝄞')",
    "UPDATE content_objects SET title = rpad(title, 200, '𝄞')",
    "UPDATE tenant_directory SET name = rpad(name, 255, '𝄞')",
];

/// A page of a list carries what its clients read: an element takes its
/// texts, as [`AT_BOUNDS`] makes them, and 512 bytes for its identifiers,
/// numbers, and times. The results of a delivery, as long as their
/// outcomes, are paged by bytes instead.
#[tokio::test]
async fn a_page_of_a_list_carries_its_texts_and_512_bytes_an_element() {
    let tenant = Tenant::new(&SCOPES).await;
    let client = &tenant.client;
    let (_, delivery) = client.deliver(&long_test(10)).await;
    let template = CandidateAttempt::start_through(client, &delivery, CANDIDATE).await;
    assert_eq!(template.end().await.status, StatusCode::OK);
    copy_attempt(&tenant, &template.id, 99).await;
    for statement in AT_BOUNDS {
        sqlx::query(statement)
            .execute(&tenant.database())
            .await
            .unwrap_or_else(|error| panic!("{statement}: {error}"));
    }
    let reader = tenant
        .client_with(&["attempts:read", "content:read", "deliveries:read"])
        .await;
    let operator = tenant.operator().await;
    let attempt = &template.id;
    let tenant_id = client.tenant();
    let (title, candidate) = (800, 1_020);
    for (name, listed, texts) in [
        (
            "attempts",
            client
                .get(&format!("/v1/deliveries/{delivery}/attempts"))
                .await,
            candidate,
        ),
        ("deliveries", reader.get("/v1/deliveries").await, title),
        ("content", reader.get("/v1/content").await, title),
        (
            "the activity trail",
            reader.get(&format!("/v1/attempts/{attempt}/trail")).await,
            0,
        ),
        ("tenants", operator.get("/v1/tenants").await, 1_020 + 63),
        (
            "credentials",
            operator
                .get(&format!("/v1/tenants/{tenant_id}/credentials"))
                .await,
            0,
        ),
    ] {
        assert_eq!(listed.status, StatusCode::OK, "{name}: {}", listed.text());
        let elements = listed.json()["data"].as_array().map_or(0, Vec::len);
        assert!(elements > 0, "{name}: {}", listed.text());
        let each = listed.body().len() / elements;
        assert!(each <= texts + 512, "{name}: {each} bytes an element");
    }
}

/// The package of [`long_test`] with 10 items, whose test declares the
/// outcomes `S1` to `S{outcomes}`, each scored outside the kernel.
fn externally_scored(outcomes: usize) -> Vec<(String, Vec<u8>)> {
    let declarations: Vec<String> = (1..=outcomes)
        .map(|n| {
            format!(
                r#"<qti-outcome-declaration identifier="S{n}" cardinality="single" base-type="float" external-scored="externalMachine"/>"#
            )
        })
        .collect();
    let declarations = declarations.concat();
    let part = r#"<qti-test-part identifier="P1""#;
    long_test(10)
        .into_iter()
        .map(|(path, bytes)| {
            let text = String::from_utf8(bytes).expect("each file is UTF-8");
            let text = text.replace(part, &format!("{declarations}{part}"));
            (path, text.into_bytes())
        })
        .collect()
}

/// The scores of one request are written by one version of each row, one
/// revision, and one event. The bytes of 23 scores, as many as TKA states,
/// are held at what was measured, as those of a candidate's requests are, in a
/// result of 10 items of which 9 were never opened.
///
/// kernel/results#Two scores in one request
#[tokio::test]
async fn a_request_of_23_scores_writes_the_rows_of_one_score() {
    let tenant = Tenant::logging_plans(&SCOPES).await;
    let (_, delivery) = tenant.client.deliver(&externally_scored(23)).await;
    let client = tenant.client_with(&["results:read", "results:score"]).await;
    let scored = async |candidate: &str, count: u32| {
        let attempt = CandidateAttempt::start_through(&tenant.client, &delivery, candidate).await;
        assert_eq!(attempt.end().await.status, StatusCode::OK);
        let scores: Vec<Value> = (1..=count)
            .map(|n| {
                let value = 541.29 + f64::from(n);
                json!({ "outcome": format!("S{n}"), "value": { "base": { "float": value } } })
            })
            .collect();
        let path = format!("/v1/attempts/{}/result/scores", attempt.id);
        let body = json!({ "scorer": "cohort-scoring", "scores": scores });
        accepted_cost(&tenant, client.post_json(&path, &body, Some(candidate))).await
    };
    scored("candidate-a1", 1).await;
    let one = scored("candidate-a2", 1).await;
    let several = scored(CANDIDATE, 23).await;
    assert!(
        several.rows == one.rows && several.bytes <= 2_400,
        "23 scores write {several:?}, where one writes {one:?}"
    );
}

/// What the last essay marked of an attempt writes. The revision it makes is
/// also compared as text, since PostgreSQL compresses a row above 2 kB, by which
/// one that held every essay's score would take no more for 40 than for 10.
///
/// kernel/performance#Essays marked one by one
#[tokio::test]
async fn the_last_essay_marked_writes_no_more_of_a_long_paper_than_of_a_short_one() {
    let tenant = Tenant::logging_plans(&SCOPES).await;
    let client = tenant.client_with(&["results:read", "results:score"]).await;
    let last_mark = async |count: usize| {
        let (_, delivery) = tenant.client.deliver(&essays(ESSAY, count)).await;
        let attempt = CandidateAttempt::start_through(&tenant.client, &delivery, CANDIDATE).await;
        attempt.write_essays(&vec![2_000; count]).await;
        assert_eq!(attempt.end().await.status, StatusCode::OK);
        let path = format!("/v1/attempts/{}/result/scores", attempt.id);
        let mark = |place: usize| {
            let score =
                json!({ "key": format!("I{place}"), "outcome": "SCORE", "value": float(3.0) });
            let body = json!({ "scorer": "rater-12", "scores": [score] });
            let (client, path) = (&client, &path);
            async move { client.post_json(path, &body, None).await }
        };
        for place in 1..count {
            let marked = mark(place).await;
            assert_eq!(marked.status, StatusCode::OK, "{}", marked.text());
        }
        let cost = accepted_cost(&tenant, mark(count)).await;
        let revision: i32 = sqlx::query_scalar(
            "SELECT octet_length(made::text) FROM result_revisions AS made
             ORDER BY created_at DESC LIMIT 1",
        )
        .fetch_one(&tenant.database())
        .await
        .expect("the revision the score made");
        (cost, revision)
    };
    let (short, of_10) = last_mark(10).await;
    let (long, of_40) = last_mark(40).await;
    assert!(
        long.rows == short.rows && long.bytes * 10 < short.bytes * 11 && of_40 * 10 < of_10 * 11,
        "a mark writes more of a longer paper: {short:?} -> {long:?}, \
         a revision of {of_10} -> {of_40} characters"
    );
}
