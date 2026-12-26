//! Deep linking into the tenant of `PROVATIA_CREDENTIAL`, and launches of
//! the links it creates.

use provatia_kernel_client::{
    ContentObject, DeliveryId, DeliveryQuery, ItemId, ReviewPolicy, RootId, TestId,
};
use provatia_lti_tool_testing::{DeepLinking, Installation};
use provatia_service_testing::http_client;
use provatia_test_learning_platform::{CreatedLink, LaunchRequest};
use reqwest::header::CONTENT_TYPE;
use reqwest::{Method, StatusCode};
use sqlx::types::Uuid;

use crate::support::{
    answer_and_end, attempt_of, deep_link, kernel, launch_again, launch_learner, launch_of, open,
    registered_tool,
};

/// The delivery and attempt limit the tool bound `link` to at its first
/// launch.
async fn binding(tool: &Installation, link: &CreatedLink) -> (DeliveryId, Option<i32>) {
    let (delivery, limit): (String, Option<i32>) =
        sqlx::query_as("SELECT delivery_id, attempt_limit FROM links WHERE resource_link_id = $1")
            .bind(&link.id)
            .fetch_one(&tool.database.pool)
            .await
            .expect("a bound link");
    (DeliveryId::from(delivery), limit)
}

/// lti/deep-linking#Delivery created from a test by an instructor
#[tokio::test]
async fn a_delivery_created_from_a_test_is_returned_as_a_link_learners_launch() {
    let (tool, _) = registered_tool().await;
    let test = provatia_kernel_testing::planets_test().await;
    let link = deep_link(
        &tool,
        &[
            ("test", &test),
            ("review_policy", "responses"),
            ("attempt_limit", "2"),
        ],
    )
    .await;
    assert_eq!(
        (link.title.as_deref(), link.score_maximum),
        (Some("Planets"), Some(3.0))
    );
    let token = launch_learner(&tool.platform, &launch_of(&link, "learner-1")).await;
    let (_, state) = attempt_of(&token).await;
    assert_eq!(state, "in_progress");
    let (delivery, limit) = binding(&tool, &link).await;
    assert_eq!(limit, Some(2));
    let delivery = kernel()
        .get_delivery(&delivery)
        .await
        .expect("the delivery");
    assert_eq!(delivery.test.as_str(), test);
    assert_eq!(delivery.review_policy, ReviewPolicy::Responses);
}

/// A document of a test of the item at `item.xml`, both named `name`, with a
/// maximum score, and the item, whose `SCORE` a person gives when `scorer`
/// says so.
fn essay_documents(name: &str, scorer: &str) -> [String; 2] {
    let named = format!(
        r#"xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="{name}" title="{name}""#
    );
    [
        format!(
            r#"<qti-assessment-item {named} time-dependent="false"><qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/><qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"{scorer}/><qti-item-body><qti-extended-text-interaction response-identifier="RESPONSE"/></qti-item-body></qti-assessment-item>"#
        ),
        format!(
            r#"<qti-assessment-test {named}><qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float" normal-maximum="5"/><qti-test-part identifier="P1" navigation-mode="linear" submission-mode="individual"><qti-assessment-section identifier="S1" title="Essays" visible="true"><qti-assessment-item-ref identifier="I1" href="item.xml"/></qti-assessment-section></qti-test-part></qti-assessment-test>"#
        ),
    ]
}

/// The test of [`essay_documents`] and its item, stored in a new root.
async fn store_essay(
    name: &str,
    scorer: &str,
) -> (RootId, ContentObject<ItemId>, ContentObject<TestId>) {
    let kernel = kernel();
    let key = |purpose: &str| format!("{name}-{purpose}");
    let root = kernel.create_root(&[], &[], &key("root")).await;
    let root = root.expect("a root").id;
    let [item, test] = essay_documents(name, scorer);
    let item = kernel
        .create_content((&root, "item.xml"), item, &key("item"))
        .await
        .expect("an item");
    let test = kernel
        .create_content((&root, "test.xml"), test, &key("test"))
        .await
        .expect("a test");
    (root, item, test)
}

/// lti/launches#Latest attempt not yet marked
#[tokio::test]
async fn a_learner_whose_answers_await_a_mark_reads_which_score_the_gradebook_gets() {
    let (tool, _) = registered_tool().await;
    let name = format!("essay-{}", Uuid::now_v7());
    let (_, _, test) = store_essay(&name, r#" external-scored="human""#).await;
    let credential = provatia_kernel_testing::credential();
    let delivery = provatia_kernel_testing::deliver(&credential, test.id.as_str()).await;
    let link = deep_link(&tool, &[("delivery", &delivery), ("attempt_limit", "")]).await;
    let launch = LaunchRequest {
        line_item: true,
        ..launch_of(&link, "learner-1")
    };
    let token = launch_learner(&tool.platform, &launch).await;
    let (attempt, _) = attempt_of(&token).await;
    // An essay that was never shown awaits no mark.
    for (method, step) in [(Method::GET, "item"), (Method::POST, "end")] {
        let path = ["v1", "attempts", &attempt, step];
        provatia_kernel_testing::send_as_candidate(&token, method, &path, None).await;
    }
    let page = open(&tool.platform, &launch).await.body;
    let awaited = "Your answers are still being marked. If you take it again, only the new score goes to the gradebook.";
    assert!(page.contains(awaited), "{page}");
}

/// lti/deep-linking#Essay added after the picker was opened
/// lti/deep-linking#Open delivery of a test with an essay
#[tokio::test]
async fn a_test_that_gained_an_essay_is_refused_and_its_open_delivery_is_linked() {
    let (tool, _) = registered_tool().await;
    let kernel = kernel();
    let name = format!("essay-{}", Uuid::now_v7());
    let key = |purpose: &str| format!("{name}-{purpose}");
    let (root, item, test) = store_essay(&name, "").await;
    let deep_linking = DeepLinking::open(&tool.platform).await;
    let mut searched = deep_linking.picker.url.clone();
    searched.query_pairs_mut().append_pair("title", &name);
    let row = async |state: &str| {
        let answer = http_client().get(searched.clone()).send().await;
        let picker = answer.expect("an answer").text().await.expect("a page");
        let shown = format!("name=\"test\" value=\"{}\" {state}", test.id);
        assert!(picker.contains(&shown), "{shown}: {picker}");
    };
    row("required").await;

    let [essay, again] = essay_documents(&name, r#" external-scored="human""#);
    kernel
        .create_content_version((&item.id, None), (&root, "item.xml"), essay, &key("essay"))
        .await
        .expect("the essay");
    kernel
        .create_content_version((&test.id, None), (&root, "test.xml"), again, &key("again"))
        .await
        .expect("the test of the essay");
    row("disabled").await;
    let choice = [("test", test.id.as_str()), ("review_policy", "none")];
    let refused = deep_linking.choose(&choice).await;
    assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY);
    let of_test = DeliveryQuery {
        test: Some(&test.id),
        ..DeliveryQuery::default()
    };
    let deliveries = kernel.list_deliveries(&of_test).await;
    assert_eq!(deliveries.expect("a page").data.len(), 0);

    let credential = provatia_kernel_testing::credential();
    let delivery = provatia_kernel_testing::deliver(&credential, test.id.as_str()).await;
    let link = deep_link(&tool, &[("delivery", &delivery), ("attempt_limit", "")]).await;
    assert_eq!(link.title.as_deref(), Some(name.as_str()));
}

/// The tool stops after the kernel created the delivery and before it stored
/// the choice, which is then posted again.
///
/// lti/deep-linking#Choice posted twice
#[tokio::test]
async fn a_choice_of_a_test_posted_again_after_a_stop_creates_no_other_delivery() {
    let (tool, _) = registered_tool().await;
    let pool = &tool.database.pool;
    let test = provatia_kernel_testing::planets_test().await;
    let deep_linking = DeepLinking::open(&tool.platform).await;
    for _ in 0..2 {
        // No request stops the tool between the kernel's answer and the store.
        sqlx::query("UPDATE deep_linking_sessions SET deep_link_id = NULL")
            .execute(pool)
            .await
            .expect("the choice is not stored");
        let answer = deep_linking
            .choose(&[("test", &test), ("review_policy", "none")])
            .await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
    }
    let deliveries: i64 = sqlx::query_scalar("SELECT count(DISTINCT delivery_id) FROM deep_links")
        .fetch_one(pool)
        .await
        .expect("the deliveries");
    assert_eq!(deliveries, 1);
}

/// The kernel's answer to the first choice is lost, and the instructor
/// chooses otherwise.
///
/// lti/deep-linking#Delivery created from a test by an instructor
#[tokio::test]
async fn another_choice_after_one_that_was_not_stored_is_taken() {
    let (tool, _) = registered_tool().await;
    let test = provatia_kernel_testing::planets_test().await;
    let deep_linking = DeepLinking::open(&tool.platform).await;
    for policy in ["none", "responses"] {
        // No request loses the kernel's answer to the tool.
        sqlx::query("UPDATE deep_linking_sessions SET deep_link_id = NULL")
            .execute(&tool.database.pool)
            .await
            .expect("no choice is stored");
        let answer = deep_linking
            .choose(&[("test", &test), ("review_policy", policy)])
            .await;
        assert_eq!(answer.status, StatusCode::OK, "{policy}: {}", answer.body);
    }
}

/// lti/deep-linking#No attempt limit chosen
#[tokio::test]
async fn a_learner_of_a_link_without_an_attempt_limit_starts_a_fourth_attempt() {
    let (tool, _) = registered_tool().await;
    let delivery = provatia_kernel_testing::deliver_planets().await;
    let link = deep_link(&tool, &[("delivery", &delivery), ("attempt_limit", "")]).await;
    let launch = launch_of(&link, "learner-1");
    let mut attempts = Vec::new();
    let mut token = launch_learner(&tool.platform, &launch).await;
    for _ in 0..3 {
        attempts.push(attempt_of(&token).await.0);
        answer_and_end(&token).await;
        token = launch_again(&tool.platform, &launch).await;
    }
    let (fourth, state) = attempt_of(&token).await;
    assert_eq!(state, "in_progress");
    assert_eq!(binding(&tool, &link).await.1, None);
    assert!(!attempts.contains(&fourth), "{fourth} in {attempts:?}");
}

#[tokio::test]
async fn the_pickers_stylesheets_are_served_from_the_player_bundle_and_the_tool() {
    let (tool, _) = registered_tool().await;
    let picker = DeepLinking::open(&tool.platform).await.picker.body;
    let stylesheets: Vec<&str> = picker
        .split("<link rel=\"stylesheet\" href=\"")
        .skip(1)
        .filter_map(|rest| rest.split_once('"').map(|(href, _)| href))
        .collect();
    assert_eq!(stylesheets.len(), 2, "{picker}");
    for stylesheet in stylesheets {
        let answer = http_client()
            .get(stylesheet)
            .send()
            .await
            .expect("a stylesheet");
        assert_eq!(answer.status(), StatusCode::OK, "{stylesheet}");
        let media_type = answer
            .headers()
            .get(CONTENT_TYPE)
            .and_then(|value| value.to_str().ok());
        assert!(
            media_type.is_some_and(|media_type| media_type.starts_with("text/css")),
            "{stylesheet}: {media_type:?}"
        );
    }
}
