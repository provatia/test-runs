//! Resource links bound by the command and by deep linking, the later
//! binding replacing the earlier.

use std::num::NonZeroU32;
use std::time::Duration;

use provatia_kernel_client::DeliveryId;
use provatia_lti_tool::binding::Binding;
use provatia_lti_tool::deep_links;
use provatia_lti_tool::id::DeepLinkId;
use provatia_lti_tool::links::{self, BindingError, Link};
use provatia_lti_tool_testing::{DEPLOYMENT_ID, Installation, ToolDatabase};
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;

use crate::support::{KERNEL, UNUSED_CREDENTIAL};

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

/// An administrator corrects the command after the first, and waits for the
/// database after the second, as when it has become a standby server.
#[tokio::test]
async fn a_link_not_bound_says_whether_the_deployment_or_the_database_is_at_fault() {
    let tool = Installation::start(KERNEL).await;
    let registration_id = tool.register_platform(UNUSED_CREDENTIAL).await;
    let link = |deployment_id| Link {
        registration_id,
        deployment_id,
        resource_link_id: "link-1",
    };
    let binding = Binding {
        delivery: delivery("aa"),
        attempt_limit: None,
    };
    let pool = &tool.database.pool;
    let unknown = links::insert(pool, &link("deployment-unknown"), &binding, None).await;
    assert!(
        matches!(unknown, Err(BindingError::UnknownDeployment)),
        "{unknown:?}"
    );

    let options = PgPool::connect_options(pool)
        .as_ref()
        .clone()
        .options([("default_transaction_read_only", "on")]);
    let read_only = PgPoolOptions::new().connect_lazy_with(options);
    let unwritten = links::insert(&read_only, &link(DEPLOYMENT_ID), &binding, None).await;
    assert!(
        matches!(unwritten, Err(BindingError::Database(_))),
        "{unwritten:?}"
    );
}
