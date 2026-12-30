//! Serving the endpoints until a termination signal, and stopping after it.

use std::time::Duration;

use provatia_lti_tool::configuration;
use provatia_lti_tool_testing::Installation;
use provatia_service_testing::stops_while_it_starts;

use crate::support::{KERNEL, UNUSED_CREDENTIAL};

const EXECUTABLE: &str = env!("CARGO_BIN_EXE_provatia-lti-tool");

/// services/operations#Termination while it starts
#[tokio::test]
async fn a_tool_told_to_stop_while_it_starts_ends_at_once() {
    let tool = Installation::start(KERNEL).await;
    let mut serve = tool.command(EXECUTABLE, &["serve"]);
    stops_while_it_starts(&mut serve, configuration::DATABASE_URL);
}

/// services/operations#Termination while idle
#[tokio::test]
async fn a_terminated_instance_serving_no_request_exits_with_status_0() {
    let (mut tool, _) =
        Installation::serve_executable(KERNEL, UNUSED_CREDENTIAL, EXECUTABLE, &[]).await;
    tool.terminate();
    let status = tool.exit_status_within(Duration::from_secs(25));
    assert_eq!(status.code(), Some(0), "{}", tool.logs());
}

/// Nothing announces that a row is deleted, so the rows are counted every
/// 100 ms.
#[tokio::test]
async fn a_tool_that_starts_deletes_the_logins_choices_and_sessions_that_have_expired() {
    let (mut tool, _) =
        Installation::serve_executable(KERNEL, UNUSED_CREDENTIAL, EXECUTABLE, &[]).await;
    sqlx::raw_sql(
        "INSERT INTO pending_logins (state, nonce, registration_id, created_at)
             SELECT 'state-1', 'nonce-1', registration_id, now() - interval '1 day' FROM registrations;
         INSERT INTO attempts (attempt_id, registration_id, delivery_id, subject, created_at)
             SELECT 'att_1', registration_id, 'dlv_1', 'learner-1', now() - interval '1 day'
             FROM registrations;
         INSERT INTO launch_choices
                 (choice_id, registration_id, attempt_id, deployment_id, locale, created_at)
             SELECT 'choice-1', registration_id, 'att_1', 'deployment-1', 'en',
                    now() - interval '1 day'
             FROM registrations;
         INSERT INTO deep_linking_sessions
                 (session_id, registration_id, deployment_id, return_url, locale, created_at)
             SELECT 'session-1', registration_id, 'deployment-1', 'https://platform.example/return',
                    'en', now() - interval '1 day'
             FROM registrations;",
    )
    .execute(&tool.database.pool)
    .await
    .expect("what has expired");

    tool.serve_again(EXECUTABLE, &[]).await;

    tokio::time::timeout(Duration::from_secs(30), async {
        loop {
            let left: i64 = sqlx::query_scalar(
                "SELECT (SELECT count(*) FROM pending_logins) + (SELECT count(*) FROM launch_choices)
                      + (SELECT count(*) FROM deep_linking_sessions)",
            )
            .fetch_one(&tool.database.pool)
            .await
            .expect("the rows");
            if left == 0 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    })
    .await
    .expect("what has expired is deleted within 30 seconds");
}
