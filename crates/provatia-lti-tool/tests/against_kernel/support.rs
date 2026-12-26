//! A tool bound to the planets test on the kernel under test, and the
//! launches and attempts the tests make through it.

use std::time::Duration;

use provatia_kernel_client::{ApiCredential, Client, DeliveryId, KernelUrl};
use provatia_lti_tool::binding::Binding;
use provatia_lti_tool::id::RegistrationId;
use provatia_lti_tool::links::{self, Link};
use provatia_lti_tool_testing::{DEPLOYMENT_ID, DeepLinking, Installation};
use provatia_test_learning_platform::{
    Browser, CreatedLink, LaunchRequest, Page, Role, Submission, TestLearningPlatform,
};
use reqwest::{Method, StatusCode, Url};
use serde_json::{Value, json};

/// The resource link the tests launch.
pub(crate) const LINK: &str = "link-1";

/// A client of the kernel under test.
pub(crate) fn kernel() -> Client {
    Client::new(
        KernelUrl::new(provatia_kernel_testing::kernel_url()).expect("a kernel's URL"),
        ApiCredential::new(provatia_kernel_testing::credential()).expect("an API credential"),
    )
}

/// A tool with the learning platform registered, bound to the tenant of
/// `PROVATIA_CREDENTIAL`.
pub(crate) async fn registered_tool() -> (Installation, RegistrationId) {
    let tool = Installation::start(provatia_kernel_testing::kernel_url().as_str()).await;
    let registration = tool
        .register_platform(&provatia_kernel_testing::credential())
        .await;
    (tool, registration)
}

/// A tool with the learning platform registered, bound to the tenant of
/// `PROVATIA_CREDENTIAL`, and the link [`LINK`] bound to a new delivery of
/// the planets test.
pub(crate) async fn bound_tool() -> Installation {
    let (tool, registration) = registered_tool().await;
    bind_link(&tool, registration).await;
    tool
}

/// Binds the link [`LINK`] of the learning platform of `registration` with
/// `tool` to a new delivery of the planets test, with no attempt limit.
pub(crate) async fn bind_link(tool: &Installation, registration: RegistrationId) {
    let link = Link {
        registration_id: registration,
        deployment_id: DEPLOYMENT_ID,
        resource_link_id: LINK,
    };
    let binding = Binding {
        delivery: DeliveryId::from(provatia_kernel_testing::deliver_planets().await),
        attempt_limit: None,
    };
    links::insert(&tool.database.pool, &link, &binding, None)
        .await
        .expect("a bound link");
}

/// Deep links as an instructor choosing `choice` in the picker, and
/// returns the link the learning platform created from the response.
pub(crate) async fn deep_link(tool: &Installation, choice: &[(&str, &str)]) -> CreatedLink {
    let deep_linking = DeepLinking::open(&tool.platform).await;
    let answer = deep_linking.choose(choice).await;
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
    let returned = deep_linking.return_response(&answer).await;
    assert_eq!(returned.status, StatusCode::OK, "{}", returned.body);
    let created = tool.platform.created_links();
    let link = created.last().expect("a created link");
    link.clone()
}

/// A learner's launch of `link`.
pub(crate) fn launch_of(link: &CreatedLink, user: &str) -> LaunchRequest {
    LaunchRequest::of(user, &link.id, Role::Learner)
}

/// A launch of [`LINK`] by a learner.
pub(crate) fn learner() -> LaunchRequest {
    LaunchRequest::of("learner-1", LINK, Role::Learner)
}

/// Launches `user` into the link with its line item, answers the first item
/// of the planets test correctly, and ends the attempt.
pub(crate) async fn complete_attempt(platform: &TestLearningPlatform, user: &str) {
    let launch = LaunchRequest {
        user: user.to_owned(),
        line_item: true,
        ..learner()
    };
    let token = launch_learner(platform, &launch).await;
    answer_and_end(&token).await;
}

/// The candidate session token of the player, on the kernel's base URL,
/// of the page the tool shows for `launch`, a learner's.
pub(crate) async fn launch_learner(
    platform: &TestLearningPlatform,
    launch: &LaunchRequest,
) -> String {
    launch_learner_on(
        platform,
        launch,
        provatia_kernel_testing::kernel_url().as_str(),
    )
    .await
}

/// [`launch_learner`], for a tool that reaches the kernel at `kernel_url`.
pub(crate) async fn launch_learner_on(
    platform: &TestLearningPlatform,
    launch: &LaunchRequest,
    kernel_url: &str,
) -> String {
    let page = open(platform, launch).await;
    assert_eq!(player_attribute(&page.body, "base-url"), kernel_url);
    player_attribute(&page.body, "token").to_owned()
}

/// The page the tool shows for `launch`.
pub(crate) async fn open(platform: &TestLearningPlatform, launch: &LaunchRequest) -> Page {
    let page = Browser::new()
        .open(platform.launch_url(launch))
        .await
        .expect("a page");
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    page
}

/// The page that follows the button `name` of `asking`, the page of a learner
/// who has completed an attempt.
pub(crate) async fn press(asking: &Page, name: &str) -> Page {
    assert!(
        asking.body.contains(&format!(" name=\"{name}\">")),
        "no {name} on {}",
        asking.body
    );
    let action = asking
        .body
        .split_once("<form method=\"post\" action=\"")
        .and_then(|(_, form)| form.split_once('"'))
        .expect("a form")
        .0;
    let submission = Submission {
        action: Url::parse(action).expect("an address"),
        fields: vec![(name.to_owned(), String::new())],
    };
    Browser::new().submit(&submission).await.expect("a page")
}

/// The candidate session token of the further attempt that the learner of
/// `launch`, who has completed one, chooses.
pub(crate) async fn launch_again(
    platform: &TestLearningPlatform,
    launch: &LaunchRequest,
) -> String {
    let player = press(&open(platform, launch).await, "again").await;
    assert_eq!(player.status, StatusCode::OK, "{}", player.body);
    player_attribute(&player.body, "token").to_owned()
}

/// The attempt the candidate session token `token` is for, and its state.
pub(crate) async fn attempt_of(token: &str) -> (String, String) {
    let session = provatia_kernel_testing::send_as_candidate(
        token,
        Method::GET,
        &["v1", "candidate-session"],
        None,
    )
    .await;
    let attempt = session["attempt"].as_str().expect("an attempt").to_owned();
    let state = session["state"].as_str().expect("a state").to_owned();
    (attempt, state)
}

/// Answers the first item of the planets test correctly in the attempt of the
/// candidate session token `token`, and ends the attempt.
pub(crate) async fn answer_and_end(token: &str) {
    answer_with_and_end(token, "ChoiceB").await;
}

/// Answers the first item of the planets test with `choice` in the attempt
/// of the candidate session token `token`, and ends the attempt.
pub(crate) async fn answer_with_and_end(token: &str, choice: &str) {
    let (attempt, _) = attempt_of(token).await;
    let attempt = attempt.as_str();
    let item = provatia_kernel_testing::send_as_candidate(
        token,
        Method::GET,
        &["v1", "attempts", attempt, "item"],
        None,
    )
    .await;
    let reference = item["item"].as_str().expect("an item reference");
    provatia_kernel_testing::send_as_candidate(
        token,
        Method::POST,
        &["v1", "attempts", attempt, "items", reference, "responses"],
        Some(json!({
            "save": "save-1",
            "revision": item["revision"],
            "responses": { "RESPONSE": { "base": { "identifier": choice } } },
        })),
    )
    .await;
    provatia_kernel_testing::send_as_candidate(
        token,
        Method::POST,
        &["v1", "attempts", attempt, "end"],
        None,
    )
    .await;
}

/// The scores the learning platform records for [`LINK`], once it holds
/// `count`.
pub(crate) async fn recorded_scores(platform: &TestLearningPlatform, count: usize) -> Vec<Value> {
    recorded_scores_of(platform, LINK, count).await
}

/// The scores the learning platform records for `link`, once it holds
/// `count`. Publication follows the event log with reads that wait for an
/// event, so a score arrives within seconds of its attempt's end; 30 seconds
/// leaves room for a loaded machine.
pub(crate) async fn recorded_scores_of(
    platform: &TestLearningPlatform,
    link: &str,
    count: usize,
) -> Vec<Value> {
    tokio::time::timeout(
        Duration::from_secs(30),
        platform.wait_for_scores(link, count),
    )
    .await
    .unwrap_or_else(|_| {
        panic!(
            "the learning platform recorded {:?}, not {count} scores",
            platform.scores(link)
        )
    })
}

/// The value of the attribute `name` of the player element on `page`.
pub(crate) fn player_attribute<'a>(page: &'a str, name: &str) -> &'a str {
    let player = page
        .split_once("<provatia-player ")
        .unwrap_or_else(|| panic!("a player on {page}"))
        .1;
    player
        .split_once(&format!("{name}=\""))
        .and_then(|(_, rest)| rest.split_once('"'))
        .unwrap_or_else(|| panic!("the attribute {name} of the player on {page}"))
        .0
}
