//! Serving the endpoints until a termination signal, and stopping after it.

use std::time::Duration;

use provatia_lti_tool_testing::Installation;

use crate::support::{KERNEL, UNUSED_CREDENTIAL};

/// services/operations#Termination while idle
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
