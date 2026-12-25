//! Candidate session tokens: what one authorises and until when, and its
//! revocation.

use reqwest::StatusCode;
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::support::{CandidateAttempt, Checked};

/// The seconds a candidate's request waits for the attempt's state in the
/// tests of a revocation during the wait, shorter than the other tests wait, so
/// that the wait elapses within the test.
const REVOKED_WAIT_SECONDS: u64 = 3;

/// The token of a candidate session token the response `issued` carries.
fn issued_token(issued: &Checked) -> String {
    issued.json()["token"]
        .as_str()
        .expect("the candidate session token is a string")
        .to_owned()
}

/// kernel/access#Candidate session token used on another attempt
#[tokio::test]
async fn a_candidate_session_token_is_refused_on_another_attempt() {
    let attempt = CandidateAttempt::start().await;
    let (other, _) = attempt
        .tenant
        .client
        .start_attempt(&attempt.delivery, "candidate-9b21")
        .await;
    let refused = attempt
        .get(&format!("/v1/attempts/{other}/item"), &attempt.token)
        .await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::NOT_FOUND, json!("not_found"))
    );
    let unauthenticated = attempt
        .get(&format!("/v1/attempts/{}/item", attempt.id), "not-a-token")
        .await;
    assert_eq!(
        (unauthenticated.status, unauthenticated.code()),
        (StatusCode::UNAUTHORIZED, json!("unauthenticated"))
    );
}

/// kernel/access#Candidate session token used on a management endpoint
#[tokio::test]
async fn a_candidate_session_token_is_refused_on_a_management_endpoint() {
    let attempt = CandidateAttempt::start().await;
    let refused = attempt.get("/v1/deliveries", &attempt.token).await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::UNAUTHORIZED, json!("unauthenticated"))
    );
}

/// kernel/access#Expired candidate session token
#[tokio::test]
async fn an_expired_candidate_session_token_is_refused_as_unauthenticated() {
    let attempt = CandidateAttempt::start().await;
    let age = async |interval: &str| {
        sqlx::query(
            "UPDATE candidate_session_tokens SET expires_at = expires_at - $1::text::interval",
        )
        .bind(interval)
        .execute(&attempt.tenant.database())
        .await
        .expect("the candidate session token is aged");
    };
    // As if the token were used 5 seconds before 12 hours after its issue,
    // when it still authorises, and then 12 hours and 1 second after it.
    age("11 hours 59 minutes 55 seconds").await;
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    age("6 seconds").await;
    let refused = attempt.item().await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::UNAUTHORIZED, json!("unauthenticated"))
    );
}

/// kernel/access#Player given a candidate session token
///
/// The candidate session endpoint names the attempt of the token it is
/// given, and refuses any other value.
#[tokio::test]
async fn the_candidate_session_names_the_attempt_of_the_token() {
    let attempt = CandidateAttempt::start().await;
    let session = attempt.get("/v1/candidate-session", &attempt.token).await;
    assert_eq!(session.status, StatusCode::OK);
    let body = session.json();
    assert_eq!(body["attempt"], json!(attempt.id));
    let unauthenticated = attempt.get("/v1/candidate-session", "not-a-token").await;
    assert_eq!(
        (unauthenticated.status, unauthenticated.code()),
        (StatusCode::UNAUTHORIZED, json!("unauthenticated"))
    );
}

/// kernel/attempts#Earlier candidate session token after a new one
#[tokio::test]
async fn an_earlier_token_stays_valid_after_a_new_one_is_issued() {
    let attempt = CandidateAttempt::start().await;
    let issued = attempt.tenant.client.issue_token(&attempt.id).await;
    assert_eq!(issued.status, StatusCode::CREATED);
    attempt.item().await;
    let saved = attempt.save("I1", "save-1", 0, "ChoiceB").await;
    assert_eq!(saved.status, StatusCode::OK);
    assert_eq!(saved.json()["revision"], 1);
}

/// kernel/attempts#Earlier candidate session token after a new one that revokes
#[tokio::test]
async fn an_earlier_token_is_refused_once_a_new_one_revokes_it() {
    let first = CandidateAttempt::start().await;
    let before = first.view().await;
    let issued = first.tenant.client.issue_token_revoking(&first.id).await;
    assert_eq!(issued.status, StatusCode::CREATED);
    let refused = first.save("I1", "save-1", 0, "ChoiceB").await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::UNAUTHORIZED, json!("unauthenticated"))
    );
    let second = first.with_token(issued_token(&issued));
    let after = second.view().await;
    assert_eq!(
        (&after["revision"], &after["responses"]),
        (&before["revision"], &before["responses"])
    );
    let saved = second.save("I1", "save-2", 0, "ChoiceC").await;
    assert_eq!(saved.status, StatusCode::OK);
    assert_eq!(saved.json()["revision"], 1);
}

/// kernel/attempts#Request after revocation
#[tokio::test]
async fn a_request_with_a_revoked_token_is_refused_and_the_attempt_is_unchanged() {
    let attempt = CandidateAttempt::start().await;
    attempt.view().await;
    let client = &attempt.tenant.client;
    let path = format!("/v1/attempts/{}", attempt.id);
    let before = client.get(&path).await.json();
    let revoked = client.revoke_tokens(&attempt.id).await;
    assert_eq!(revoked.status, StatusCode::NO_CONTENT);
    let refused = attempt.item().await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::UNAUTHORIZED, json!("unauthenticated"))
    );
    let after = client.get(&path).await.json();
    assert_eq!(
        (
            &after["state"],
            &after["position"],
            &after["remaining_times"]
        ),
        (
            &before["state"],
            &before["position"],
            &before["remaining_times"]
        )
    );
    assert_eq!(after["state"], "in_progress");
}

/// kernel/attempts#Request waiting at the revocation
#[tokio::test]
async fn a_request_waiting_at_the_revocation_returns_and_the_next_is_refused() {
    let attempt = CandidateAttempt::start_logging_statements().await;
    let seen = attempt.follow(None, 0).await["version"]
        .as_i64()
        .expect("the state has a version");
    let (waited, revoked) = tokio::join!(attempt.follow(Some(seen), REVOKED_WAIT_SECONDS), async {
        attempt.state_read(2).await;
        attempt.tenant.client.revoke_tokens(&attempt.id).await
    });
    assert_eq!(revoked.status, StatusCode::NO_CONTENT);
    assert_eq!(
        (&waited["state"], &waited["version"]),
        (&json!("in_progress"), &json!(seen))
    );
    let refused = attempt.item().await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::UNAUTHORIZED, json!("unauthenticated"))
    );
}

/// kernel/attempts#Review held back
#[tokio::test]
async fn a_review_with_a_token_issued_before_the_revocation_is_refused() {
    let attempt = CandidateAttempt::start().await;
    attempt.view().await;
    assert_eq!(attempt.end().await.status, StatusCode::OK);
    let client = &attempt.tenant.client;
    let policy = client
        .merge_patch(
            &format!("/v1/deliveries/{}", attempt.delivery),
            &json!({ "review_policy": "responses" }),
        )
        .await;
    assert_eq!(policy.status, StatusCode::OK);
    let review = format!("/v1/attempts/{}/review", attempt.id);
    assert_eq!(
        attempt.get(&review, &attempt.token).await.status,
        StatusCode::OK
    );
    assert_eq!(
        client.revoke_tokens(&attempt.id).await.status,
        StatusCode::NO_CONTENT
    );
    let refused = attempt.get(&review, &attempt.token).await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::UNAUTHORIZED, json!("unauthenticated"))
    );
}

/// kernel/attempts#Revocation repeated
#[tokio::test]
async fn revoking_the_tokens_of_an_attempt_twice_succeeds_both_times() {
    let attempt = CandidateAttempt::start().await;
    let client = &attempt.tenant.client;
    assert_eq!(
        client.revoke_tokens(&attempt.id).await.status,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        client.revoke_tokens(&attempt.id).await.status,
        StatusCode::NO_CONTENT
    );
}

/// kernel/attempts#Candidate session token issued after a revocation
#[tokio::test]
async fn a_token_issued_after_a_revocation_is_accepted() {
    let attempt = CandidateAttempt::start().await;
    let client = &attempt.tenant.client;
    assert_eq!(
        client.revoke_tokens(&attempt.id).await.status,
        StatusCode::NO_CONTENT
    );
    let issued = client.issue_token(&attempt.id).await;
    assert_eq!(issued.status, StatusCode::CREATED);
    let item = attempt.with_token(issued_token(&issued)).item().await;
    assert_eq!(item.status, StatusCode::OK);
}

/// kernel/access#Copy of the database
#[tokio::test]
async fn a_candidate_session_token_is_stored_as_its_digest_alone() {
    let attempt = CandidateAttempt::start().await;
    let (digest, row): (Vec<u8>, String) = sqlx::query_as(
        "SELECT token_digest, candidate_session_tokens::text FROM candidate_session_tokens",
    )
    .fetch_one(&attempt.tenant.database())
    .await
    .expect("the stored token is read");
    assert_eq!(digest, Sha256::digest(&attempt.token).to_vec());
    let random = attempt.token.rsplit('_').next().expect("a random part");
    assert!(!row.contains(random), "{row}");
}
