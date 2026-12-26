//! What a client's requests read of a delivery that thousands of candidates
//! took: the attempts and results they ask for, and no other candidate's.

use reqwest::StatusCode;
use serde_json::json;

use crate::support::documents::item_package;
use crate::support::operations::EVERY_SCOPE;
use crate::support::{CANDIDATE, CandidateAttempt, Tenant, intervene, rows_passed_over};

/// The declarations of an item answered with a file, which a person scores.
const SCORED_FILE: &str = r#"<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="file"/>
<qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float" external-scored="human"/>"#;

/// 3,000 attempts in progress, and 3,000 completed, each with a file and a
/// final result, cost nothing to who looks for the attempts suspended, for the
/// results that await a score or are one candidate's, or erases a candidate.
#[tokio::test]
async fn a_search_of_a_delivery_and_an_erasure_read_no_other_candidates() {
    let upload = r#"<qti-upload-interaction response-identifier="RESPONSE"/>"#;
    let tenant = Tenant::logging_plans(&EVERY_SCOPE).await;
    let attempt = CandidateAttempt::start_of(tenant, &item_package(SCORED_FILE, upload)).await;
    attempt.view().await;
    let file = ("mars.txt", "text/plain");
    let uploaded = attempt
        .upload("I1", ("upload-1", 0), file, b"Mars is red.".to_vec())
        .await;
    assert_eq!(uploaded.status, StatusCode::OK, "{}", uploaded.text());
    assert_eq!(attempt.end().await.status, StatusCode::OK);
    let (tenant, delivery) = (&attempt.tenant, &attempt.delivery);
    let (client, database) = (&tenant.client, tenant.database());
    let other = attempt.start_for("candidate-c41d").await;
    for statement in [
        "CREATE TABLE copies AS
         SELECT attempt_id, jsonb_build_object('attempt_id', gen_random_uuid(),
                    'result_id', gen_random_uuid(), 'file_id', gen_random_uuid(),
                    'candidate', 'copy-' || number, 'status', 'final') AS members
         FROM attempts CROSS JOIN generate_series(1, 3000) AS number",
        "INSERT INTO attempts SELECT copy.* FROM attempts AS copied JOIN copies USING (attempt_id)
         CROSS JOIN LATERAL jsonb_populate_record(copied, members) AS copy",
        "INSERT INTO results SELECT copy.* FROM results AS copied JOIN copies USING (attempt_id)
         CROSS JOIN LATERAL jsonb_populate_record(copied, members) AS copy",
        "INSERT INTO result_revisions SELECT copy.* FROM result_revisions AS copied
         JOIN results USING (result_id) JOIN copies USING (attempt_id)
         CROSS JOIN LATERAL jsonb_populate_record(copied, members) AS copy",
        "INSERT INTO candidate_files SELECT copy.* FROM candidate_files AS copied
         JOIN copies USING (attempt_id)
         CROSS JOIN LATERAL jsonb_populate_record(copied, members) AS copy",
        "ANALYZE attempts, results, result_revisions, candidate_files",
    ] {
        sqlx::query(statement)
            .execute(&database)
            .await
            .unwrap_or_else(|error| panic!("{statement}: {error}"));
    }
    let suspended = intervene(client, &other.id, "suspension", None).await;
    assert_eq!(suspended.status, StatusCode::OK, "{}", suspended.text());

    for query in [
        "attempts?state=suspended".to_owned(),
        "results?status=pending_external_scoring".to_owned(),
        format!("results?candidate={CANDIDATE}"),
    ] {
        let path = format!("/v1/deliveries/{delivery}/{query}");
        let (page, statements) = tenant.statements_of(client.get(&path)).await;
        let found = page.json()["data"].as_array().map(Vec::len);
        assert_eq!(found, Some(1), "{path}: {}", page.text());
        let passed = rows_passed_over(&statements, 50);
        assert!(passed.is_empty(), "{path}: {}", passed.join("\n\n"));
    }
    let erasure = async {
        let candidate = json!({ "candidate": CANDIDATE });
        let erased = client.post_json("/v1/erasures", &candidate, None).await;
        assert_eq!(erased.status, StatusCode::ACCEPTED, "{}", erased.text());
        client.removals(1).await
    };
    let (_, statements) = tenant.statements_of(erasure).await;
    let removes_files = "DELETE FROM candidate_files";
    assert!(
        statements
            .iter()
            .any(|statement| statement.message.contains(removes_files)),
        "the files were removed while the statements were logged"
    );
    let passed = rows_passed_over(&statements, 50);
    assert!(passed.is_empty(), "an erasure: {}", passed.join("\n\n"));
}
