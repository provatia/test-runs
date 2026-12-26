//! Resource links bound by the command and by deep linking, the later
//! binding replacing the earlier.

use std::num::NonZeroU32;
use std::time::Duration;

use axum::http::StatusCode;
use provatia_kernel_client::DeliveryId;
use provatia_lti_tool::binding::Binding;
use provatia_lti_tool::deep_links;
use provatia_lti_tool::id::DeepLinkId;
use provatia_lti_tool::links::{self, BindingError, Link};
use provatia_lti_tool_testing::{DEPLOYMENT_ID, Installation, ToolDatabase};
use provatia_service_testing::pass_time;
use sqlx::PgPool;

use crate::support::{KERNEL, UNUSED_CREDENTIAL, kernel};

/// The choice of a delivery whose identifier ends with `suffix`, without an
/// attempt limit.
fn choice(suffix: &str) -> Binding {
    Binding {
        delivery: DeliveryId::from(format!("dlv_01m92q79rwft48nwwxbdjt2j{suffix}")),
        attempt_limit: None,
    }
}

/// What `link` is bound to at a launch of a link naming `id`.
async fn at_launch(pool: &PgPool, link: &Link<'_>, id: DeepLinkId) -> Option<Binding> {
    links::binding_at_launch(pool, link, Some(id))
        .await
        .expect("a binding")
}

/// The clock of the database is an hour off that of the computer the tool
/// runs on, as another instance's may be.
///
/// lti/launches#Assessment chosen again
/// lti/launches#Computers whose clocks differ
/// lti/launches#Link chosen again after the backup
/// lti/launches#Link bound by command after the restoration
#[tokio::test]
async fn a_link_leads_to_what_was_chosen_last_by_the_clock_of_the_database() {
    for shift in ["1 hour", "-1 hour"] {
        let database = ToolDatabase::create_with_clock_off(shift).await;
        let tool = Installation::on(database, KERNEL).await;
        let registration_id = tool.register_platform(UNUSED_CREDENTIAL).await;
        let pool = &tool.database.pool;
        let link = Link {
            registration_id,
            deployment_id: DEPLOYMENT_ID,
            resource_link_id: "link-1",
        };
        let limited = Binding {
            attempt_limit: NonZeroU32::new(2),
            ..choice("aa")
        };
        let first = deep_links::insert(pool, registration_id, &limited)
            .await
            .expect("a deep link");
        assert_eq!(at_launch(pool, &link, first).await, Some(limited));
        let is_bound_by_that_clock: bool = sqlx::query_scalar(
            "SELECT bound_at BETWEEN now() - interval '1 minute' AND now() FROM links",
        )
        .fetch_one(pool)
        .await
        .expect("the binding");
        assert!(is_bound_by_that_clock, "{shift}");

        let a_second = Duration::from_secs(1);
        pass_time(pool, a_second).await;
        links::insert(pool, &link, &choice("bb"), None)
            .await
            .expect("a binding by command");
        assert_eq!(at_launch(pool, &link, first).await, Some(choice("bb")));

        pass_time(pool, a_second).await;
        let second = deep_links::insert(pool, registration_id, &choice("cc"))
            .await
            .expect("a deep link");
        assert_eq!(at_launch(pool, &link, second).await, Some(choice("cc")));
        let bound = links::load(pool, &link).await.expect("a binding");
        assert_eq!(bound, Some(choice("cc")), "the launch binds the link");

        // Stored and undone, as one that the backup the tool is restored from
        // lacks.
        pass_time(pool, a_second).await;
        let mut undone = pool.begin().await.expect("a transaction");
        let lost = deep_links::insert(&mut *undone, registration_id, &choice("dd"))
            .await
            .expect("a deep link");
        undone.rollback().await.expect("the choice undone");
        let launched = links::binding_at_launch(pool, &link, Some(lost)).await;
        assert!(
            matches!(launched, Err(BindingError::UnknownDeepLink)),
            "{shift}: {launched:?}"
        );

        pass_time(pool, a_second).await;
        links::insert(pool, &link, &choice("ee"), None)
            .await
            .expect("a binding by command");
        let launched = at_launch(pool, &link, lost).await;
        assert_eq!(launched, Some(choice("ee")), "{shift}");

        // As a launch does that read the binding before the command made it.
        let earlier = deep_links::load(pool, registration_id, second)
            .await
            .expect("the database answers")
            .expect("the deep link");
        links::insert(pool, &link, &earlier.binding, Some(earlier.created_at))
            .await
            .expect("a binding by deep linking");
        let bound = links::load(pool, &link).await.expect("a binding");
        assert_eq!(bound, Some(choice("ee")), "{shift}");
    }
}

/// The tool that a backup restores knows the choices made before it alone,
/// and gives none after it the identifier of one it lacks.
///
/// lti/launches#Link chosen after the backup
#[tokio::test]
async fn a_restored_tool_opens_what_was_chosen_before_the_backup_and_refuses_the_rest() {
    let tool = Installation::start(KERNEL).await;
    let registration_id = tool.register_platform(UNUSED_CREDENTIAL).await;
    let link = Link {
        registration_id,
        deployment_id: DEPLOYMENT_ID,
        resource_link_id: "link-1",
    };
    let choose = async |pool: &PgPool, suffix| {
        deep_links::insert(pool, registration_id, &choice(suffix))
            .await
            .expect("a deep link")
    };
    let kept = choose(&tool.database.pool, "aa").await;
    let restored = tool.database.test_database().restored().await;
    let lost = choose(&tool.database.pool, "bb").await;

    let pool = &restored.pool();
    choose(pool, "cc").await;
    let launched = links::binding_at_launch(pool, &link, Some(lost)).await;
    assert!(
        matches!(launched, Err(BindingError::UnknownDeepLink)),
        "{launched:?}"
    );
    assert_eq!(at_launch(pool, &link, kept).await, Some(choice("aa")));
}

/// A learning platform's administrator may write the parameter by hand. The
/// first of these holds a time after the year 9999, and the second none.
#[tokio::test]
async fn a_deep_link_the_tool_never_gave_is_refused() {
    let tool = Installation::start(KERNEL).await;
    let registration_id = tool.register_platform(UNUSED_CREDENTIAL).await;
    let link = Link {
        registration_id,
        deployment_id: DEPLOYMENT_ID,
        resource_link_id: "link-1",
    };
    for written in [
        "dpl_7zzzzzzzzzfzzvzzzzzzzzzzzz",
        "dpl_00000000000000000000000000",
    ] {
        let id = written
            .parse()
            .expect("the form of a deep link's identifier");
        let launched = links::binding_at_launch(&tool.database.pool, &link, Some(id)).await;
        assert!(
            matches!(launched, Err(BindingError::UnknownDeepLink)),
            "{written}: {launched:?}"
        );
    }
}

/// An operator corrects the command after the first, and waits for the
/// database after the second, as when it has become a standby server.
///
/// lti/registrations#Link of a deployment that is not registered
#[tokio::test]
async fn a_link_not_bound_says_whether_the_deployment_or_the_database_is_at_fault() {
    let kernel = kernel(StatusCode::OK, 1.0, 1.0).await;
    let tool = Installation::start(kernel.url().as_str()).await;
    tool.register_platform(UNUSED_CREDENTIAL).await;
    let issuer = tool.platform.issuer();
    let bind = |deployment_id| {
        let command = [
            "link",
            "bind",
            "--issuer",
            &issuer,
            "--deployment-id",
            deployment_id,
            "--resource-link-id",
            "link-1",
            "--delivery-id",
            "dlv_01m92q79rwft48nwwxbdjt2j29",
        ];
        let output = tool.run(env!("CARGO_BIN_EXE_provatia-lti-tool"), &command);
        let error = String::from_utf8_lossy(&output.stderr).into_owned();
        (output.status.code(), error)
    };
    let (status, error) = bind("deployment-unknown");
    assert_eq!(status, Some(2), "{error}");
    assert!(
        error.contains("the deployment is not registered"),
        "{error}"
    );

    sqlx::query("REVOKE INSERT ON links FROM provatia_lti_registration")
        .execute(&tool.database.pool)
        .await
        .expect("a database that takes no link");
    let (status, error) = bind(DEPLOYMENT_ID);
    assert_eq!(status, Some(1), "{error}");
    assert!(error.contains("the database failed"), "{error}");
}
