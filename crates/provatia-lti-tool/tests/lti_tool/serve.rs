//! Serving the endpoints until a termination signal, and stopping after it.

use std::process::Command;
use std::time::Duration;

use provatia_lti_tool_testing::Installation;
use serde_json::Value;

use crate::support::{KERNEL, UNUSED_CREDENTIAL};

/// lti/tool#Termination while idle
#[tokio::test]
async fn a_terminated_instance_serving_no_request_exits_with_status_0() {
    let (mut tool, _) = Installation::serve_executable(
        KERNEL,
        UNUSED_CREDENTIAL,
        env!("CARGO_BIN_EXE_provatia-lti-tool"),
        &[],
    )
    .await;
    tool.terminate();
    let status = tool.exit_status_within(Duration::from_secs(25));
    assert_eq!(status.code(), Some(0), "{}", tool.logs());
}

/// lti/tool#Version of a running instance
#[tokio::test]
async fn an_instance_names_in_its_log_the_version_its_executable_prints() {
    let executable = env!("CARGO_BIN_EXE_provatia-lti-tool");
    let printed = provatia_service_testing::output(Command::new(executable).arg("--version"))
        .expect("the tool runs and exits");
    let (tool, _) =
        Installation::serve_executable(KERNEL, UNUSED_CREDENTIAL, executable, &[]).await;
    let logs = tool.logs();
    let started: Value = logs
        .lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .find(|record: &Value| record["message"] == "listening")
        .expect("the tool logs that it listens");
    let version = started["version"].as_str().expect("a version");
    assert_eq!(printed.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&printed.stdout).trim_end(),
        format!("provatia-lti-tool {version}")
    );
}
