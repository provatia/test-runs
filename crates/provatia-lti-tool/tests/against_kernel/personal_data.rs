//! What the tool keeps of a learner, in its database and its log, from a
//! launch that carries name and email claims and an attempt whose score it
//! publishes.

use std::collections::BTreeMap;

use provatia_kernel_client::CandidateId;
use provatia_lti_tool::score_publication;
use provatia_lti_tool::state::ToolState;
use provatia_lti_tool_testing::Installation;
use provatia_service::Background;
use provatia_test_learning_platform::{Browser, LaunchRequest, USER_EMAIL, USER_NAME};
use reqwest::StatusCode;
use serde_json::Value;

use crate::support::{
    answer_and_end, bind_link, bound_tool, complete_attempt, kernel, learner, player_attribute,
    recorded_scores,
};

/// The subject claim of the learner the tests launch.
const SUBJECT: &str = "a6d5c443";

/// Every row of every table of the tool's database, as JSON, one per line.
async fn database_contents(tool: &Installation) -> String {
    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT table_name::text FROM information_schema.tables
         WHERE table_schema = 'public' AND table_type = 'BASE TABLE'",
    )
    .fetch_all(&tool.database.pool)
    .await
    .expect("the tables");
    let mut contents = String::new();
    for table in tables {
        let rows: Vec<String> = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "SELECT row_to_json(t)::text FROM \"{table}\" t"
        )))
        .fetch_all(&tool.database.pool)
        .await
        .expect("the table's rows");
        for row in rows {
            contents.push_str(&row);
            contents.push('\n');
        }
    }
    contents
}

/// lti/personal-data#Launch carrying a name and email
#[tokio::test]
async fn neither_the_name_nor_the_email_of_a_launch_is_stored() {
    let tool = bound_tool().await;
    complete_attempt(&tool.platform, SUBJECT).await;
    let contents = database_contents(&tool).await;
    assert!(contents.contains(SUBJECT), "{contents}");
    for claim in [USER_NAME, USER_EMAIL] {
        assert!(!contents.contains(claim), "{claim} in {contents}");
    }
}

/// lti/personal-data#Learner who asks to be erased
#[tokio::test]
async fn a_learner_is_erased_by_the_candidate_that_an_export_names() {
    let tool = bound_tool().await;
    let state = ToolState::load(tool.database.pool.clone(), tool.configuration.clone())
        .await
        .expect("the signing key");
    let _publishing = Background::start(score_publication::follow_each(state));
    complete_attempt(&tool.platform, SUBJECT).await;
    complete_attempt(&tool.platform, "learner-2").await;
    recorded_scores(&tool.platform, 2).await;
    let learners = || -> BTreeMap<String, String> {
        let issuer = tool.platform.issuer();
        let output = tool.run(
            env!("CARGO_BIN_EXE_provatia-lti-tool"),
            &["platform", "export", "--issuer", &issuer],
        );
        assert!(output.status.success(), "{output:?}");
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .map(|line| serde_json::from_str(line).expect("a JSON object on a line"))
            .filter(|line: &Value| line["attempt"].is_string())
            .map(|line| {
                ["subject", "candidate"].map(|name| line[name].as_str().expect("a text").to_owned())
            })
            .map(Into::into)
            .collect()
    };
    let exported = learners();
    assert!(exported.keys().eq([SUBJECT, "learner-2"]), "{exported:?}");

    kernel()
        .erase_candidate(&CandidateId::from(exported[SUBJECT].clone()), "erasure-1")
        .await
        .expect("the erasure");

    // The score of a later attempt shows that the erasure is read.
    complete_attempt(&tool.platform, "learner-3").await;
    recorded_scores(&tool.platform, 3).await;
    let left = learners();
    assert!(left.keys().eq(["learner-2", "learner-3"]), "{left:?}");
}

/// lti/operations#Launch and publication logged
#[tokio::test]
async fn no_log_record_holds_a_token_an_assertion_the_credential_or_the_learners_claims() {
    let credential = provatia_kernel_testing::credential();
    let (tool, registration) = Installation::serve_executable(
        provatia_kernel_testing::kernel_url().as_str(),
        &credential,
        env!("CARGO_BIN_EXE_provatia-lti-tool"),
        &[],
    )
    .await;
    bind_link(&tool, registration).await;
    let launch = LaunchRequest {
        user: SUBJECT.to_owned(),
        line_item: true,
        ..learner()
    };

    // A launch whose ID token is changed is rejected, and the rejection
    // logged.
    let rejected = Browser::new();
    let mut forged = rejected
        .submission(tool.platform.launch_url(&launch))
        .await
        .expect("the learning platform's form");
    let forged_token = forged
        .fields
        .iter_mut()
        .find(|(name, _)| name == "id_token")
        .map(|(_, token)| {
            token.push('x');
            token.clone()
        })
        .expect("an ID token");
    let page = rejected.submit(&forged).await.expect("a page");
    assert_eq!(page.status, StatusCode::UNAUTHORIZED, "{}", page.body);

    let browser = Browser::new();
    let submission = browser
        .submission(tool.platform.launch_url(&launch))
        .await
        .expect("the learning platform's form");
    let id_token = submission
        .field("id_token")
        .expect("an ID token")
        .to_owned();
    let page = browser.submit(&submission).await.expect("a page");
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    let candidate_session_token = player_attribute(&page.body, "token").to_owned();
    answer_and_end(&candidate_session_token).await;
    recorded_scores(&tool.platform, 1).await;

    let logs = tool.logs();
    assert!(logs.contains("\"level\":\"info\""), "{logs}");
    let mut secrets = vec![
        id_token,
        forged_token,
        candidate_session_token,
        credential,
        SUBJECT.to_owned(),
        USER_NAME.to_owned(),
        USER_EMAIL.to_owned(),
    ];
    let granted = tool.platform.granted();
    assert_eq!(granted.len(), 2, "an access token and its client assertion");
    secrets.extend(granted);
    for secret in &secrets {
        assert!(!logs.contains(secret.as_str()), "{secret} in {logs}");
    }
}
