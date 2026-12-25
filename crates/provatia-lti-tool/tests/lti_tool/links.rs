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
use sqlx::PgPool;
use time::OffsetDateTime;

use crate::support::{KERNEL, UNUSED_CREDENTIAL, kernel};

fn delivery(suffix: &str) -> DeliveryId {
    DeliveryId::from(format!("dlv_01m92q79rwft48nwwxbdjt2j{suffix}"))
}

/// What `link` is bound to at a launch of a link naming `id`.
async fn at_launch(pool: &PgPool, link: &Link<'_>, id: DeepLinkId) -> Option<Binding> {
    links::binding_at_launch(pool, link, Some(id))
        .await
        .expect("a binding")
}

#[tokio::test]
async fn a_link_is_bound_by_the_latest_of_the_command_and_deep_linking() {
    let tool = Installation::start(KERNEL).await;
    let registration_id = tool.register_platform(UNUSED_CREDENTIAL).await;
    let pool = &tool.database.pool;
    let link = Link {
        registration_id,
        deployment_id: DEPLOYMENT_ID,
        resource_link_id: "link-1",
    };
    let chosen = Binding {
        delivery: delivery("aa"),
        attempt_limit: NonZeroU32::new(2),
    };
    let first = deep_links::insert(pool, registration_id, &chosen)
        .await
        .expect("a deep link");
    assert_eq!(at_launch(pool, &link, first).await, Some(chosen));

    let bound = Binding {
        delivery: delivery("bb"),
        attempt_limit: None,
    };
    links::insert(pool, &link, &bound, None)
        .await
        .expect("a binding");
    assert_eq!(at_launch(pool, &link, first).await, Some(bound));

    let rechosen = Binding {
        delivery: delivery("cc"),
        attempt_limit: None,
    };
    let second = deep_links::insert(pool, registration_id, &rechosen)
        .await
        .expect("a deep link");
    let launched = at_launch(pool, &link, second).await;
    assert_eq!(launched.as_ref(), Some(&rechosen));
    assert_eq!(
        links::load(pool, &link).await.expect("a binding"),
        Some(rechosen),
        "the launch binds the link"
    );
}

/// The clock of the machine that answered the launch is ahead of the one that
/// runs the command.
///
/// lti/registrations#Link bound from a machine whose clock is behind
#[tokio::test]
async fn the_command_replaces_a_binding_that_a_clock_ahead_has_timed() {
    let tool = Installation::start(KERNEL).await;
    let link = Link {
        registration_id: tool.register_platform(UNUSED_CREDENTIAL).await,
        deployment_id: DEPLOYMENT_ID,
        resource_link_id: "link-1",
    };
    let pool = &tool.database.pool;
    let ahead = OffsetDateTime::now_utc() + Duration::from_mins(1);
    for (suffix, chosen_at) in [("aa", Some(ahead)), ("bb", None)] {
        let binding = Binding {
            delivery: delivery(suffix),
            attempt_limit: None,
        };
        links::insert(pool, &link, &binding, chosen_at)
            .await
            .expect("a binding");
        let bound = links::load(pool, &link).await.expect("a binding");
        assert_eq!(bound, Some(binding));
    }
}

/// The tool that a backup restores knows the choices made before it alone.
///
/// lti/launches#Link chosen after the backup
/// lti/launches#Link chosen again after the backup
/// lti/launches#Link bound by command after the restoration
#[tokio::test]
async fn a_link_of_a_restored_tool_opens_what_was_chosen_for_it_or_is_refused() {
    let tool = Installation::start(KERNEL).await;
    let registration_id = tool.register_platform(UNUSED_CREDENTIAL).await;
    let pool = &tool.database.pool;
    let chosen = |suffix| Binding {
        delivery: delivery(suffix),
        attempt_limit: None,
    };
    let link = |resource_link_id| Link {
        registration_id,
        deployment_id: DEPLOYMENT_ID,
        resource_link_id,
    };
    let kept = deep_links::insert(pool, registration_id, &chosen("aa"))
        .await
        .expect("a deep link before the backup");
    assert_eq!(
        at_launch(pool, &link("link-1"), kept).await,
        Some(chosen("aa"))
    );
    let restored = tool.database.test_database().restored().await;
    let lost = deep_links::insert(pool, registration_id, &chosen("bb"))
        .await
        .expect("a deep link after the backup");

    let pool = &restored.pool();
    deep_links::insert(pool, registration_id, &chosen("cc"))
        .await
        .expect("a deep link of the restored tool");
    assert_eq!(
        at_launch(pool, &link("link-1"), kept).await,
        Some(chosen("aa"))
    );
    // A new link, and the one that was bound before the backup, chosen again.
    for resource_link_id in ["link-2", "link-1"] {
        let launched = links::binding_at_launch(pool, &link(resource_link_id), Some(lost)).await;
        assert!(
            matches!(launched, Err(BindingError::UnknownDeepLink)),
            "{resource_link_id}: {launched:?}"
        );
    }
    links::insert(pool, &link("link-1"), &chosen("dd"), None)
        .await
        .expect("a binding by command");
    assert_eq!(
        at_launch(pool, &link("link-1"), lost).await,
        Some(chosen("dd"))
    );
}

/// The tool orders a choice it does not hold and the binding before or after
/// it, though the clock of its database is a minute off its own.
///
/// lti/launches#Link chosen again after the backup
/// lti/launches#Link bound by command after the restoration
#[tokio::test]
async fn a_choice_not_held_is_ordered_by_the_clock_that_timed_the_bindings() {
    for shift in ["60 s", "-60 s"] {
        let database = ToolDatabase::create_with_clock_off(shift).await;
        let tool = Installation::on(database, KERNEL).await;
        let registration_id = tool.register_platform(UNUSED_CREDENTIAL).await;
        let pool = &tool.database.pool;
        let link = Link {
            registration_id,
            deployment_id: DEPLOYMENT_ID,
            resource_link_id: "link-1",
        };
        let chosen = |suffix| Binding {
            delivery: delivery(suffix),
            attempt_limit: None,
        };
        let held = deep_links::insert(pool, registration_id, &chosen("aa"))
            .await
            .expect("a deep link");
        assert_eq!(at_launch(pool, &link, held).await, Some(chosen("aa")));
        // An identifier holds its time to the millisecond.
        tokio::time::sleep(Duration::from_millis(2)).await;
        let lost = DeepLinkId::generate();

        let launched = links::binding_at_launch(pool, &link, Some(lost)).await;

        assert!(
            matches!(launched, Err(BindingError::UnknownDeepLink)),
            "{shift}: {launched:?}"
        );
        links::insert(pool, &link, &chosen("bb"), None)
            .await
            .expect("a binding by command");
        assert_eq!(
            at_launch(pool, &link, lost).await,
            Some(chosen("bb")),
            "{shift}"
        );
    }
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
