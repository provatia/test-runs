//! Resource links bound to deliveries by the `link bind` command of the
//! tool's executable.

use provatia_kernel_client::{AttemptQuery, DeliveryId};
use provatia_lti_tool_testing::{DEPLOYMENT_ID, Installation};

use crate::support::{LINK, attempt_of, kernel, launch_learner, learner, registered_tool};

/// Binds [`LINK`] to `delivery` with the command, and returns its exit
/// status, with its standard error.
fn bind(tool: &Installation, delivery: &str) -> (Option<i32>, String) {
    bind_with(tool, delivery, &[])
}

/// [`bind`], with the further arguments `arguments`.
fn bind_with(tool: &Installation, delivery: &str, arguments: &[&str]) -> (Option<i32>, String) {
    let issuer = tool.platform.issuer();
    let mut command = vec![
        "link",
        "bind",
        "--issuer",
        &issuer,
        "--deployment-id",
        DEPLOYMENT_ID,
        "--resource-link-id",
        LINK,
        "--delivery-id",
        delivery,
    ];
    command.extend_from_slice(arguments);
    let output = tool.run(env!("CARGO_BIN_EXE_provatia-lti-tool"), &command);
    (
        output.status.code(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

/// The delivery of the attempt a learner's launch of [`LINK`] shows: the one
/// among `deliveries` whose attempts include it.
async fn launched_delivery(tool: &Installation, deliveries: &[&str]) -> String {
    let token = launch_learner(&tool.platform, &learner()).await;
    let (attempt, _) = attempt_of(&token).await;
    for delivery in deliveries {
        let attempts = kernel()
            .list_attempts(
                &DeliveryId::from((*delivery).to_owned()),
                &AttemptQuery::default(),
            )
            .await
            .expect("the attempts");
        if attempts
            .data
            .iter()
            .any(|listed| listed.id.as_str() == attempt)
        {
            return (*delivery).to_owned();
        }
    }
    panic!("attempt {attempt} is in none of {deliveries:?}");
}

/// lti/registrations#Link bound by command
#[tokio::test]
async fn a_link_bound_by_the_command_starts_its_attempts_in_the_delivery() {
    let (tool, _) = registered_tool().await;
    let delivery = provatia_kernel_testing::deliver_planets().await;
    let (bound, error) = bind(&tool, &delivery);
    assert_eq!(bound, Some(0), "{error}");
    assert_eq!(launched_delivery(&tool, &[&delivery]).await, delivery);
}

/// lti/registrations#Delivery the tenant does not have
#[tokio::test]
async fn binding_a_delivery_the_tenant_does_not_have_fails_naming_it_and_binds_nothing() {
    let (tool, _) = registered_tool().await;
    let unknown = "dlv_01m92q79rwft48nwwxbdjt2j29";
    let (bound, error) = bind(&tool, unknown);
    assert_eq!(bound, Some(2));
    assert!(error.contains(unknown), "{error}");
    let links: i64 = sqlx::query_scalar("SELECT count(*) FROM links")
        .fetch_one(&tool.database.pool)
        .await
        .expect("the links");
    assert_eq!(links, 0);
}

/// lti/registrations#Link bound again
#[tokio::test]
async fn a_link_bound_again_starts_its_attempts_in_the_new_delivery() {
    let (tool, _) = registered_tool().await;
    let first = provatia_kernel_testing::deliver_planets().await;
    let second = provatia_kernel_testing::deliver_planets().await;
    for delivery in [&first, &second] {
        let (bound, error) = bind(&tool, delivery);
        assert_eq!(bound, Some(0), "{error}");
    }
    assert_eq!(launched_delivery(&tool, &[&first, &second]).await, second);
}

/// lti/registrations#Attempt limit kept when bound again
#[tokio::test]
async fn a_link_bound_again_without_an_attempt_limit_keeps_its_limit() {
    let (tool, _) = registered_tool().await;
    let first = provatia_kernel_testing::deliver_planets().await;
    let second = provatia_kernel_testing::deliver_planets().await;
    let (bound, error) = bind_with(&tool, &first, &["--attempt-limit", "2"]);
    assert_eq!(bound, Some(0), "{error}");
    let (bound, error) = bind(&tool, &second);
    assert_eq!(bound, Some(0), "{error}");
    let stored: (String, Option<i32>) =
        sqlx::query_as("SELECT delivery_id, attempt_limit FROM links")
            .fetch_one(&tool.database.pool)
            .await
            .expect("the link");
    assert_eq!(stored, (second, Some(2)));
}
