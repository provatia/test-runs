
/// A measurement: how long the kernel takes to say whom annulling an item reaches.
#[tokio::test]
async fn measured_reach() {
    let references: Vec<String> = (1..=100)
        .map(|n| item_ref(&format!("I{n}"), "items/item.xml"))
        .collect();
    let package = package(&[
        (TEST_TYPE, "test.xml".to_owned(), test("planets", &references.concat())),
        (ITEM_TYPE, "items/item.xml".to_owned(), item("item", "Red planet", None)),
    ]);
    let first = CandidateAttempt::start_of_package(&package).await;
    let reader = reader(&first).await;
    let item = item_at(&first, &reader, "I50").await;
    assert_eq!(first.item().await.status, StatusCode::OK);
    let database = first.tenant.database();
    let copies = async |of: &str, count: usize| {
        let attempt = crate::support::attempt_uuid(of);
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
            "BEGIN; SET LOCAL session_replication_role = replica;
             WITH made AS (
                 INSERT INTO attempts SELECT copy.* FROM attempts AS copied
                 CROSS JOIN generate_series(1, {count}) AS number
                 CROSS JOIN LATERAL jsonb_populate_record(copied, jsonb_build_object(
                     'attempt_id', gen_random_uuid(), 'candidate', '{of}' || number)) AS copy
                 WHERE copied.attempt_id = '{attempt}' RETURNING attempt_id)
             INSERT INTO attempt_plans SELECT copy.* FROM attempt_plans AS copied CROSS JOIN made
             CROSS JOIN LATERAL jsonb_populate_record(copied, jsonb_build_object(
                 'attempt_id', made.attempt_id)) AS copy
             WHERE copied.attempt_id = '{attempt}';
             COMMIT; VACUUM (ANALYZE) attempts, attempt_plans;"
        )))
        .execute(&database)
        .await
        .expect("the copies are stored");
    };
    let asked = async |of: &str| {
        for _ in 0..6 {
            let begun = std::time::Instant::now();
            let answer = reach(&first, &reader, &item).await;
            let took = begun.elapsed();
            assert_eq!(answer.status, StatusCode::OK, "{}", answer.text());
            println!("MEASURED {of}: {took:?} {}", answer.json());
        }
    };
    copies(&first.id, 10_000).await;
    asked("10,000 attempts").await;
    let sizes: Vec<(String, i64, i64)> = sqlx::query_as(
        "SELECT relname::text, pg_total_relation_size(oid), reltuples::bigint FROM pg_class
         WHERE relname IN ('attempts', 'attempt_plans')",
    )
    .fetch_all(&database)
    .await
    .expect("the sizes are read");
    println!("MEASURED sizes: {sizes:?}");
    let (_, other) = first.tenant.client.deliver(&package).await;
    let (id, _) = first.tenant.client.start_attempt(&other, "other").await;
    copies(&id, 30_000).await;
    asked("10,000 attempts beside 30,000 of another delivery").await;
}
