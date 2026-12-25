//! Starting attempts, listing a candidate's, issuing candidate session
//! tokens, and terminating an attempt.

use provatia_kernel_client::{
    AttemptQuery, AttemptState, CreateDelivery, EarlierTokens, ProblemCode, QtiIdentifier,
    RequestError, ReviewPolicy, StartAttempt, SuspensionReason, TrailActor, TrailKind,
};
use provatia_kernel_testing::candidate_status;
use reqwest::{Method, StatusCode};

use crate::support::{candidate, client, deliver_planets, planets_test};

#[tokio::test]
async fn starting_an_attempt_again_returns_the_open_one_with_a_new_token() {
    let client = client();
    let delivery = deliver_planets().await;
    let candidate = candidate("resumer");
    let first = client
        .start_attempt(&delivery, &StartAttempt::of(&candidate))
        .await
        .expect("an attempt");
    let second = client
        .start_attempt(&delivery, &StartAttempt::of(&candidate))
        .await
        .expect("the open attempt");
    assert_eq!(second.attempt.id, first.attempt.id);
    assert_ne!(
        second.candidate_session_token.token,
        first.candidate_session_token.token
    );
}

#[tokio::test]
async fn a_candidates_attempt_is_listed_in_its_state_and_given_a_new_token() {
    let client = client();
    let delivery = deliver_planets().await;
    let candidate = candidate("listed");
    let started = client
        .start_attempt(&delivery, &StartAttempt::of(&candidate))
        .await
        .expect("an attempt");
    let in_progress = AttemptQuery {
        candidate: Some(&candidate),
        state: Some(AttemptState::InProgress),
        cursor: None,
    };
    let listed = client
        .list_attempts(&delivery, &in_progress)
        .await
        .expect("the candidate's attempts");
    assert_eq!(listed.data, std::slice::from_ref(&started.attempt));
    let completed = AttemptQuery {
        state: Some(AttemptState::Completed),
        ..in_progress
    };
    let none = client
        .list_attempts(&delivery, &completed)
        .await
        .expect("the candidate's attempts");
    assert_eq!(none.data, []);
    let token = client
        .issue_candidate_session_token(&started.attempt.id, EarlierTokens::Kept)
        .await
        .expect("a token");
    assert_ne!(token.token, started.candidate_session_token.token);
}

#[tokio::test]
async fn a_token_issued_with_revocation_is_the_only_one_the_kernel_accepts() {
    let client = client();
    let delivery = deliver_planets().await;
    let started = client
        .start_attempt(&delivery, &StartAttempt::of(&candidate("readmitted")))
        .await
        .expect("an attempt");
    let attempt = started.attempt.id.as_str();
    let reissued = client
        .issue_candidate_session_token(&started.attempt.id, EarlierTokens::Revoked)
        .await
        .expect("a token");
    let state = ["v1", "attempts", attempt, "state"];
    assert_eq!(
        candidate_status(&started.candidate_session_token.token, &state).await,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        candidate_status(&reissued.token, &state).await,
        StatusCode::OK
    );
    client
        .revoke_candidate_session_tokens(&started.attempt.id)
        .await
        .expect("the tokens are revoked");
    assert_eq!(
        candidate_status(&reissued.token, &state).await,
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn a_terminated_attempt_is_completed_once_for_its_key() {
    let client = client();
    let delivery = deliver_planets().await;
    let started = client
        .start_attempt(&delivery, &StartAttempt::of(&candidate("terminated")))
        .await
        .expect("an attempt");
    let key = candidate("terminate").as_str().to_owned();

    let terminated = client
        .terminate_attempt(&started.attempt.id, &key)
        .await
        .expect("a termination");
    let again = client
        .terminate_attempt(&started.attempt.id, &key)
        .await
        .expect("the termination again");

    assert_eq!(terminated.state, AttemptState::Completed);
    assert_eq!(again, terminated);
}

#[tokio::test]
async fn only_a_completed_attempt_is_given_a_review_policy_of_its_own() {
    let client = client();
    let delivery = deliver_planets().await;
    let started = client
        .start_attempt(&delivery, &StartAttempt::of(&candidate("reviewed")))
        .await
        .expect("an attempt");
    let refused = client
        .set_attempt_review_policy(&started.attempt.id, ReviewPolicy::ResponsesAndSolutions)
        .await;
    assert!(
        matches!(&refused, Err(error) if error.is_refused_with(&ProblemCode::Other("attempt_not_completed".to_owned()))),
        "{refused:?}"
    );
    client
        .terminate_attempt(&started.attempt.id, candidate("reviewed-end").as_str())
        .await
        .expect("a termination");
    client
        .set_attempt_review_policy(&started.attempt.id, ReviewPolicy::ResponsesAndSolutions)
        .await
        .expect("the policy is set");
}

#[tokio::test]
async fn an_attempt_holds_the_items_presented_and_responded_to_and_the_time_left() {
    let client = client();
    let delivery = deliver_planets().await;
    let started = client
        .start_attempt(&delivery, &StartAttempt::of(&candidate("observed")))
        .await
        .expect("an attempt");
    let before = client
        .get_attempt(&started.attempt.id)
        .await
        .expect("the attempt");
    provatia_kernel_testing::send_as_candidate(
        &started.candidate_session_token.token,
        Method::GET,
        &["v1", "attempts", started.attempt.id.as_str(), "item"],
        None,
    )
    .await;

    let observed = client
        .get_attempt(&started.attempt.id)
        .await
        .expect("the attempt");

    assert_eq!(before.items_presented, 0);
    assert_eq!(observed.items_presented, 1);
    assert_eq!(observed.items_responded, 0);
}

#[tokio::test]
async fn an_attempt_is_suspended_and_resumed_its_trail_says_so_and_an_untimed_unit_gets_no_time() {
    let client = client();
    let delivery = deliver_planets().await;
    let started = client
        .start_attempt(&delivery, &StartAttempt::of(&candidate("intervened")))
        .await
        .expect("an attempt");
    let attempt = &started.attempt.id;
    let key = |step: &str| format!("{}-{step}", attempt.as_str());

    let suspended = client
        .suspend_attempt(attempt, None, &key("suspend"))
        .await
        .expect("a suspension");
    let suspended_again = client
        .suspend_attempt(attempt, None, &key("suspend-again"))
        .await
        .expect_err("a refusal");
    let resumed = client
        .resume_attempt(attempt, &key("resume"))
        .await
        .expect("a resumption");
    let untimed = client
        .grant_time(
            attempt,
            &QtiIdentifier::from("S9".to_owned()),
            300,
            &key("time"),
        )
        .await
        .expect_err("a refusal");
    let trail = client.list_trail(attempt, None).await.expect("the trail");

    assert_eq!(suspended.state, AttemptState::Suspended);
    assert_eq!(resumed.state, AttemptState::InProgress);
    let problem = |error: &RequestError| match error {
        RequestError::Problem(problem) => problem.code.clone(),
        failure => panic!("{failure:?}"),
    };
    assert_eq!(problem(&suspended_again), ProblemCode::AttemptSuspended);
    assert_eq!(problem(&untimed), ProblemCode::InvalidRequest);
    let kinds: Vec<TrailKind> = trail.data.iter().map(|entry| entry.kind).collect();
    assert_eq!(kinds, [TrailKind::Suspended, TrailKind::Resumed]);
    assert!(
        trail
            .data
            .iter()
            .all(|entry| matches!(entry.actor, TrailActor::Credential { .. }))
    );
}

#[tokio::test]
async fn a_break_of_a_candidate_is_observed_with_its_time_and_named_in_the_trail() {
    let client = client();
    let test = planets_test().await;
    let request = CreateDelivery {
        test: &test,
        test_version: 1,
        title: None,
        review_policy: ReviewPolicy::None,
        ends_at: None,
        end_waits_for_answers: false,
        answers_final_when_chosen: false,
        exposure_limit_percent: None,
        break_seconds: Some(600),
        part_schedule: &[],
        time_warning_minutes: None,
        safe_exam_browser: None,
        cat_engine_credentials: &[],
    };
    let candidate = candidate("rested");
    let delivery = client
        .create_delivery(&request, candidate.as_str())
        .await
        .expect("a delivery");
    let pnp_document = r#"<access-for-all-pnp xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0"><environment><breaks>true</breaks></environment></access-for-all-pnp>"#;
    let start = StartAttempt {
        pnp_document: Some(pnp_document),
        ..StartAttempt::of(&candidate)
    };
    let started = client
        .start_attempt(&delivery.id, &start)
        .await
        .expect("an attempt");
    let attempt = &started.attempt.id;
    provatia_kernel_testing::send_as_candidate(
        &started.candidate_session_token.token,
        Method::POST,
        &["v1", "attempts", attempt.as_str(), "break"],
        Some(serde_json::json!({ "save": "break-1" })),
    )
    .await;

    let on_break = client.get_attempt(attempt).await.expect("the attempt");
    let resumed = client
        .resume_attempt(attempt, &format!("{}-resume", attempt.as_str()))
        .await
        .expect("a resumption");
    let trail = client.list_trail(attempt, None).await.expect("the trail");

    assert_eq!(delivery.break_seconds, Some(600));
    assert_eq!(on_break.suspension_reason, Some(SuspensionReason::Break));
    let seconds_left = on_break
        .current_break
        .expect("the break")
        .seconds_left
        .expect("a limit");
    assert!((500.0..=600.0).contains(&seconds_left), "{seconds_left}");
    assert_eq!(resumed.current_break, None);
    let reasons: Vec<_> = trail.data.iter().map(|entry| entry.reason).collect();
    assert_eq!(reasons, [Some(SuspensionReason::Break); 2]);
}
