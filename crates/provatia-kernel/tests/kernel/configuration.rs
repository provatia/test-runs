//! Starting the kernel with missing or invalid configuration.

use std::process::Output;

use provatia_kernel::configuration::DatabaseName;
use provatia_service_testing::output;

use crate::support::{Installation, kernel_binary_command};

/// The output of the kernel's binary run with `arguments` and only
/// `variables` set.
fn run(arguments: &[&str], variables: &[(&str, &str)]) -> Output {
    output(kernel_binary_command(arguments).envs(variables.iter().copied()))
        .expect("the kernel binary runs")
}

/// services/operations#Required variable missing
#[test]
fn starting_without_the_database_url_exits_naming_the_variable() {
    for command in ["serve", "migrate"] {
        let output = run(&[command], &[]);
        assert_eq!(output.status.code(), Some(2), "{command}");
        let message = String::from_utf8_lossy(&output.stderr);
        assert!(
            message.contains("PROVATIA_DATABASE_URL: is not set"),
            "{command}: {message}"
        );
    }
}

/// services/operations#Invalid value
/// kernel/candidate-session#Validity window too short
/// kernel/access#Short operator credential
#[test]
fn an_invalid_value_exits_naming_the_variable() {
    for (variable, value, requirement) in [
        (
            "PROVATIA_DATABASE_POOL_SIZE",
            "many",
            "must be a number of connections",
        ),
        (
            "PROVATIA_LISTEN_ADDRESS",
            "everywhere",
            "must be an address and port",
        ),
        (
            "PROVATIA_ASSET_URL_WINDOW",
            "599",
            "must be a whole number of seconds from 600",
        ),
        (
            "PROVATIA_OPERATOR_CREDENTIAL",
            "abcdefghijklmnopqrstuvwxyz0123456789ABCDEF",
            "must be at least 43 letters, digits,",
        ),
    ] {
        let output = run(
            &["serve"],
            &[
                (
                    "PROVATIA_DATABASE_URL",
                    "postgres://user@localhost/provatia",
                ),
                ("PROVATIA_OBJECT_STORE_URL", "file:///var/lib/provatia"),
                (variable, value),
            ],
        );
        assert_eq!(output.status.code(), Some(2), "{variable}");
        let message = String::from_utf8_lossy(&output.stderr);
        assert!(
            message.contains(&format!("{variable}: {requirement}")),
            "{message}"
        );
    }
}

/// services/operations#Command given the database URLs alone
#[tokio::test]
async fn the_commands_on_the_databases_run_without_an_object_store() {
    // Each command of the installation runs with its database URL variables
    // alone: the migration that creates it, then a tenant and a credential
    // command.
    let installation = Installation::new().await;
    let tenant = installation.create_tenant(&DatabaseName::main());
    installation.issue_credential(&tenant, &["content:read"]);
    let listed = installation.run(&["credential", "list", "--tenant", &tenant]);
    assert_eq!(listed.lines().count(), 1, "{listed}");
}

/// services/operations#Refusal and failure of a command
///
/// Nothing listens on port 1 of the test's host.
#[tokio::test]
async fn a_command_exits_with_2_when_it_refuses_and_with_1_when_the_database_does_not_answer() {
    let installation = Installation::new().await;
    let tenant = installation.create_tenant(&DatabaseName::main());
    let unknown = "ten_00000000000000000000000000";
    let credential = "crd_00000000000000000000000000";
    for refused in [
        &["tenant", "get", "--tenant", unknown][..],
        &["tenant", "suspend", "--tenant", unknown],
        &["tenant", "reinstate", "--tenant", unknown],
        &["tenant", "delete", "--tenant", unknown],
        &["tenant", "create", "--name", "Example", "--database", "eu9"],
        &["credential", "list", "--tenant", unknown],
        &[
            "credential",
            "issue",
            "--tenant",
            unknown,
            "--scope",
            "content:read",
        ],
        &[
            "credential",
            "get",
            "--tenant",
            &tenant,
            "--credential",
            credential,
        ],
        &[
            "credential",
            "revoke",
            "--tenant",
            &tenant,
            "--credential",
            credential,
        ],
    ] {
        installation.run_refused(refused);
    }

    let unanswered = [(
        "PROVATIA_DATABASE_URL",
        "postgres://kernel@127.0.0.1:1/kernel",
    )];
    let failed = run(&["tenant", "list"], &unanswered);
    assert_eq!(failed.status.code(), Some(1), "{failed:?}");
}
