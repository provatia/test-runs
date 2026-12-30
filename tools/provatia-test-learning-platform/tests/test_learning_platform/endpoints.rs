//! The learning platform's endpoints: launches, its key set, access tokens,
//! and the score service.

use std::collections::BTreeMap;
use std::time::Duration;

use provatia_lti::{
    DeepLinkingResponse, LineItem, Message, ResourceLinkItem, SCORE_MEDIA_TYPE, SCORE_SCOPE,
    SigningKey,
};
use provatia_service_testing::{http_client, http_client_builder};
use provatia_test_learning_platform::{Browser, CreatedLink, LaunchRequest};
use reqwest::header::LOCATION;
use reqwest::redirect::Policy;
use reqwest::{StatusCode, Url};
use serde_json::{Value, json};

use crate::support::{
    DEPLOYMENT_ID, INSTRUCTOR, Installation, LEARNER, access_token, assertion, assertion_claims,
    deep_linking_launch, deep_linking_settings, grade_services, learner_launch,
    post_deep_linking_response, request_token, score, scores_url, start,
};

/// The content item the stub tool returns: a resource link with a custom
/// parameter and a line item out of 3.
fn planets() -> ResourceLinkItem {
    ResourceLinkItem {
        title: Some("Planets".to_owned()),
        custom: BTreeMap::from([("assessment".to_owned(), "planets".to_owned())]),
        line_item: LineItem::new(3.0),
    }
}

/// Signs, with `key`, the stub tool's response to a deep linking request
/// it received from the learning platform, returning `items`.
async fn sign_response(
    installation: &Installation,
    key: &SigningKey,
    items: &[ResourceLinkItem],
) -> DeepLinkingResponse {
    let settings = deep_linking_settings(installation).await;
    DeepLinkingResponse::sign(
        key,
        &installation.tool.platform,
        DEPLOYMENT_ID,
        &settings.deep_link_return_url,
        settings.data.as_deref(),
        items,
    )
    .expect("a signed response")
}

#[tokio::test]
async fn a_launch_from_the_learning_platform_completes_at_a_stub_tool_with_its_line_item() {
    let installation = start().await;
    let (platform, tool) = (&installation.platform, &installation.tool);
    let page = Browser::new()
        .open(platform.launch_url(&learner_launch(true)))
        .await
        .expect("a launch");
    assert_eq!(
        (page.status, page.body.as_str()),
        (StatusCode::OK, "launched")
    );
    let launches = std::mem::take(&mut *tool.launches.lock().expect("the launches"));
    let [launch] = launches.as_slice() else {
        panic!("one launch, not {launches:?}");
    };
    assert_eq!(launch.issuer, platform.issuer());
    assert_eq!(launch.deployment_id, DEPLOYMENT_ID);
    assert_eq!(launch.subject.as_deref(), Some("learner-1"));
    assert_eq!(launch.roles, [LEARNER]);
    let services = grade_services(launch, "link-1").expect("grade services");
    assert_eq!(services.scope, [SCORE_SCOPE]);
    assert_eq!(services.line_item, Some(platform.line_item_url("link-1")));
}

#[tokio::test]
async fn a_launch_of_a_link_without_a_line_item_offers_no_grade_services() {
    let installation = start().await;
    let (platform, tool) = (&installation.platform, &installation.tool);
    Browser::new()
        .open(platform.launch_url(&learner_launch(false)))
        .await
        .expect("a launch");
    let launches = std::mem::take(&mut *tool.launches.lock().expect("the launches"));
    let [launch] = launches.as_slice() else {
        panic!("one launch, not {launches:?}");
    };
    assert_eq!(grade_services(launch, "link-1"), None);
}

#[tokio::test]
async fn a_signed_deep_linking_response_creates_a_link_whose_launches_name_its_line_item() {
    let installation = start().await;
    let response = sign_response(&installation, &installation.tool.key, &[planets()]).await;
    let (status, body) = post_deep_linking_response(&response).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let platform = &installation.platform;
    let created = platform.created_links();
    let [link] = created.as_slice() else {
        panic!("one link, not {created:?}");
    };
    assert_eq!(
        link,
        &CreatedLink {
            id: link.id.clone(),
            title: Some("Planets".to_owned()),
            custom: BTreeMap::from([("assessment".to_owned(), "planets".to_owned())]),
            score_maximum: Some(3.0),
        }
    );

    let launch = LaunchRequest {
        link: link.id.clone(),
        ..learner_launch(false)
    };
    Browser::new()
        .open(platform.launch_url(&launch))
        .await
        .expect("a launch");
    let launches = std::mem::take(&mut *installation.tool.launches.lock().expect("the launches"));
    let [link_launch] = launches.as_slice() else {
        panic!("one launch, not {launches:?}");
    };
    let services = grade_services(link_launch, &link.id).expect("grade services");
    assert_eq!(services.line_item, Some(platform.line_item_url(&link.id)));
}

#[tokio::test]
async fn a_deep_linking_response_signed_with_a_key_the_tools_key_set_lacks_creates_nothing() {
    let installation = start().await;
    let other = SigningKey::generate().expect("a key");
    let response = sign_response(&installation, &other, &[planets()]).await;
    let (status, body) = post_deep_linking_response(&response).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(body.contains("key set lacks"), "{body}");
    assert_eq!(installation.platform.created_links(), []);
}

#[tokio::test]
async fn a_deep_linking_response_posted_a_second_time_creates_nothing_more() {
    let installation = start().await;
    let response = sign_response(&installation, &installation.tool.key, &[planets()]).await;
    let (first, _) = post_deep_linking_response(&response).await;
    assert_eq!(first, StatusCode::OK);
    let created = installation.platform.created_links();
    assert_eq!(created.len(), 1);
    let (second, body) = post_deep_linking_response(&response).await;
    assert_eq!(second, StatusCode::BAD_REQUEST);
    assert!(body.contains("data of no request"), "{body}");
    assert_eq!(installation.platform.created_links(), created);
}

#[tokio::test]
async fn a_deep_linking_request_names_the_users_role_and_offers_resource_links() {
    let installation = start().await;
    let launch = deep_linking_launch(&installation, false).await;
    assert_eq!(launch.roles, [INSTRUCTOR]);
    let Message::DeepLinking(settings) = launch.message else {
        panic!("a deep linking request, not {:?}", launch.message);
    };
    assert!(settings.accepts_resource_links());
    assert!(settings.data.is_some_and(|data| data.len() == 64));
    let issuer = Url::parse(&installation.platform.issuer()).expect("a URL");
    assert_eq!(settings.deep_link_return_url.origin(), issuer.origin());
}

#[tokio::test]
async fn a_deep_linking_request_for_files_alone_accepts_no_resource_link() {
    let installation = start().await;
    let launch = deep_linking_launch(&installation, true).await;
    let Message::DeepLinking(settings) = launch.message else {
        panic!("a deep linking request, not {:?}", launch.message);
    };
    assert_eq!(settings.accept_types, ["file"]);
}

#[tokio::test]
async fn a_score_posted_with_an_access_token_is_recorded() {
    let installation = start().await;
    let (platform, tool) = (&installation.platform, &installation.tool);
    Browser::new()
        .open(platform.launch_url(&learner_launch(true)))
        .await
        .expect("a launch");
    let status = http_client()
        .post(scores_url(platform, "link-1"))
        .bearer_auth(access_token(platform, &tool.key).await)
        .header("content-type", SCORE_MEDIA_TYPE)
        .body(score().to_string())
        .send()
        .await
        .expect("a response")
        .status();
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(platform.scores("link-1"), [score()]);
}

#[tokio::test]
async fn a_score_posted_with_an_expired_access_token_is_refused() {
    let installation = start().await;
    let (platform, tool) = (&installation.platform, &installation.tool);
    Browser::new()
        .open(platform.launch_url(&learner_launch(true)))
        .await
        .expect("a launch");
    let token = access_token(platform, &tool.key).await;
    platform.clock().advance(Duration::from_hours(1));
    let status = http_client()
        .post(scores_url(platform, "link-1"))
        .bearer_auth(token)
        .header("content-type", SCORE_MEDIA_TYPE)
        .body(score().to_string())
        .send()
        .await
        .expect("a response")
        .status();
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(platform.scores("link-1"), Vec::<Value>::new());
}

#[tokio::test]
async fn a_score_posted_without_an_access_token_is_refused() {
    let installation = start().await;
    let platform = &installation.platform;
    Browser::new()
        .open(platform.launch_url(&learner_launch(true)))
        .await
        .expect("a launch");
    let status = http_client()
        .post(scores_url(platform, "link-1"))
        .header("content-type", SCORE_MEDIA_TYPE)
        .body(score().to_string())
        .send()
        .await
        .expect("a response")
        .status();
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(platform.scores("link-1"), Vec::<Value>::new());
}

#[tokio::test]
async fn an_access_token_is_refused_for_an_assertion_signed_with_another_key() {
    let installation = start().await;
    let platform = &installation.platform;
    let impostor = SigningKey::generate().expect("a key");
    let response = request_token(platform, &assertion(platform, &impostor), SCORE_SCOPE).await;
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    let body: Value = response.json().await.expect("a JSON error");
    assert_eq!(
        body,
        json!({ "error": "invalid_client", "error_description": "the tool's key set lacks the token's key" })
    );
}

#[tokio::test]
async fn an_access_token_is_refused_for_an_assertion_another_client_issued() {
    let installation = start().await;
    let (platform, tool) = (&installation.platform, &installation.tool);
    let mut claims = assertion_claims(platform);
    claims["iss"] = json!("another-tool");
    let assertion = tool.key.sign(&claims).expect("a signed assertion");
    let response = request_token(platform, &assertion, SCORE_SCOPE).await;
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    let body: Value = response.json().await.expect("a JSON error");
    assert_eq!(
        body,
        json!({ "error": "invalid_client", "error_description": "the token's signature or claims are not valid" })
    );
}

#[tokio::test]
async fn an_access_token_is_refused_for_an_assertion_that_names_no_deployment_of_the_tool() {
    let installation = start().await;
    let (platform, tool) = (&installation.platform, &installation.tool);
    for deployment in [Value::Null, json!("deployment-2")] {
        let mut claims = assertion_claims(platform);
        claims["https://purl.imsglobal.org/spec/lti/claim/deployment_id"] = deployment.clone();
        let assertion = tool.key.sign(&claims).expect("a signed assertion");
        let response = request_token(platform, &assertion, SCORE_SCOPE).await;
        assert_eq!(response.status(), StatusCode::BAD_REQUEST, "{deployment}");
        let body: Value = response.json().await.expect("a JSON error");
        assert_eq!(
            body,
            json!({ "error": "invalid_client", "error_description": "the client assertion does not name the tool's deployment" })
        );
    }
}

#[tokio::test]
async fn an_anonymous_launch_carries_no_subject() {
    let installation = start().await;
    let (platform, tool) = (&installation.platform, &installation.tool);
    let launch = LaunchRequest {
        anonymous: true,
        ..learner_launch(false)
    };
    Browser::new()
        .open(platform.launch_url(&launch))
        .await
        .expect("a launch");
    let launches = std::mem::take(&mut *tool.launches.lock().expect("the launches"));
    assert_eq!(launches.len(), 1);
    assert_eq!(launches[0].subject, None);
}

#[tokio::test]
async fn an_access_token_is_refused_for_a_scope_other_than_the_score_scope() {
    let installation = start().await;
    let (platform, tool) = (&installation.platform, &installation.tool);
    let scope = "https://purl.imsglobal.org/spec/lti-ags/scope/lineitem";
    let response = request_token(platform, &assertion(platform, &tool.key), scope).await;
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    let body: Value = response.json().await.expect("a JSON error");
    assert_eq!(
        body,
        json!({ "error": "invalid_scope", "error_description": "the score scope is the only one granted" })
    );
}

#[tokio::test]
async fn a_score_without_a_user_is_refused_and_not_recorded() {
    let installation = start().await;
    let (platform, tool) = (&installation.platform, &installation.tool);
    Browser::new()
        .open(platform.launch_url(&learner_launch(true)))
        .await
        .expect("a launch");
    let mut anonymous = score();
    anonymous["userId"] = json!("");
    let response = http_client()
        .post(scores_url(platform, "link-1"))
        .bearer_auth(access_token(platform, &tool.key).await)
        .header("content-type", SCORE_MEDIA_TYPE)
        .body(anonymous.to_string())
        .send()
        .await
        .expect("a response");
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    assert_eq!(response.text().await.expect("a body"), "userId is required");
    assert_eq!(platform.scores("link-1"), Vec::<Value>::new());
}

#[tokio::test]
async fn the_scores_of_a_link_are_served_in_the_order_they_arrived_and_none_is_older_than_the_last()
{
    let installation = start().await;
    let (platform, tool) = (&installation.platform, &installation.tool);
    Browser::new()
        .open(platform.launch_url(&learner_launch(true)))
        .await
        .expect("a launch");
    let token = access_token(platform, &tool.key).await;
    let mut second = score();
    second["scoreGiven"] = json!(9);
    second["timestamp"] = json!("2026-12-05T10:00:01.000Z");
    let mut within_the_second = second.clone();
    within_the_second["timestamp"] = json!("2026-12-05T10:00:01.900Z");
    for (posted, expected) in [
        (score(), StatusCode::NO_CONTENT),
        (second.clone(), StatusCode::NO_CONTENT),
        (within_the_second, StatusCode::CONFLICT),
        (score(), StatusCode::CONFLICT),
    ] {
        let status = http_client()
            .post(scores_url(platform, "link-1"))
            .bearer_auth(&token)
            .header("content-type", SCORE_MEDIA_TYPE)
            .body(posted.to_string())
            .send()
            .await
            .expect("a response")
            .status();
        assert_eq!(status, expected);
    }
    let url = Url::parse(&platform.issuer())
        .expect("the issuer is a URL")
        .join("recorded-scores/link-1")
        .expect("a URL");
    let recorded: Value = http_client()
        .get(url)
        .send()
        .await
        .expect("a response")
        .json()
        .await
        .expect("a JSON array");
    assert_eq!(recorded, json!([score(), second]));
}

#[tokio::test]
async fn a_launch_offering_postmessage_storage_names_its_frame_in_the_login_initiation() {
    let installation = start().await;
    let launch = LaunchRequest {
        storage_target: Some("_parent".to_owned()),
        ..learner_launch(false)
    };
    let not_following = http_client_builder()
        .redirect(Policy::none())
        .build()
        .expect("the HTTP client builds");
    let answer = not_following
        .get(installation.platform.launch_url(&launch))
        .send()
        .await
        .expect("a redirect");
    let login = answer
        .headers()
        .get(LOCATION)
        .and_then(|location| location.to_str().ok())
        .and_then(|location| Url::parse(location).ok())
        .expect("the tool's login initiation");
    assert!(
        login
            .query_pairs()
            .any(|(name, value)| name == "lti_storage_target" && value == "_parent"),
        "{login}"
    );
}

#[tokio::test]
async fn the_framed_launch_frames_a_launch_offering_its_own_storage() {
    let installation = start().await;
    let mut framed = installation.platform.launch_url(&learner_launch(false));
    framed.set_path("/framed-launch");
    let page = http_client()
        .get(framed)
        .send()
        .await
        .expect("a page")
        .text()
        .await
        .expect("its HTML");
    let frame = page
        .split_once("<iframe name=\"tool\" title=\"Tool\" src=\"")
        .and_then(|(_, rest)| rest.split_once('"'))
        .map(|(source, _)| source.replace("&amp;", "&"))
        .expect("a frame");
    let frame = Url::parse(&frame).expect("the launch's URL");
    assert_eq!(frame.path(), "/launch");
    assert!(
        frame
            .query_pairs()
            .any(|(name, value)| name == "storage_target" && value == "_parent"),
        "{frame}"
    );
    assert!(page.contains("lti.get_data"), "{page}");
}
