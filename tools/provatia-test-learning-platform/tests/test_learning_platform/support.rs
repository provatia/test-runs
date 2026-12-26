//! A stub tool built on `provatia-lti`, registered with a test learning
//! platform, and the requests the tests make of the learning platform.

use std::collections::HashMap;
use std::future;
use std::sync::{Arc, Mutex};

use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::Redirect;
use axum::routing::{get, post};
use axum::{Form, Json, Router};
use provatia_lti::{
    AuthenticationResponse, DeepLinkingResponse, DeepLinkingSettings, GradeServices,
    JWT_BEARER_ASSERTION, KeySet, KeySetCache, Launch, LoginInitiation, Message, PendingLogin,
    Platform, RESPONSE_PARAMETER, SCORE_SCOPE, SigningKey,
};
use provatia_service_testing::{LocalServer, http_client, seconds_since_epoch};
use provatia_test_learning_platform::{
    Browser, DeepLinkingRequest, LaunchRequest, Role, TestLearningPlatform, Tool,
};
use reqwest::Url;
use serde_json::{Value, json};
use tokio::net::TcpListener;

pub(crate) const CLIENT_ID: &str = "stub-tool";
pub(crate) const DEPLOYMENT_ID: &str = "deployment-1";
pub(crate) const LEARNER: &str = "http://purl.imsglobal.org/vocab/lis/v2/membership#Learner";
pub(crate) const INSTRUCTOR: &str = "http://purl.imsglobal.org/vocab/lis/v2/membership#Instructor";

/// A tool that accepts launches from one learning platform and keeps them.
pub(crate) struct StubTool {
    pub(crate) key: SigningKey,
    pub(crate) platform: Platform,
    launch_url: Url,
    key_sets: KeySetCache,
    logins: Mutex<HashMap<String, PendingLogin>>,
    pub(crate) launches: Mutex<Vec<Launch>>,
}

/// A test learning platform and a stub tool, each registered with the other.
/// The stub tool stops serving when this is dropped.
pub(crate) struct Installation {
    pub(crate) platform: TestLearningPlatform,
    pub(crate) tool: Arc<StubTool>,
    _server: LocalServer,
}

/// Starts a learning platform and a stub tool registered with each other.
pub(crate) async fn start() -> Installation {
    let platform_listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let tool_listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let tool_base = Url::parse(&format!(
        "http://{}/",
        tool_listener.local_addr().expect("an address")
    ))
    .expect("a URL");
    let launch_url = tool_base.join("launch").expect("a URL");
    let platform = TestLearningPlatform::start(
        platform_listener,
        Tool {
            client_id: CLIENT_ID.to_owned(),
            deployment_id: DEPLOYMENT_ID.to_owned(),
            login_url: tool_base.join("login").expect("a URL"),
            launch_url: launch_url.clone(),
            key_set_url: tool_base.join("jwks").expect("a URL"),
        },
    )
    .await
    .expect("a learning platform");
    let tool = Arc::new(StubTool {
        key: SigningKey::generate().expect("a key"),
        platform: Platform {
            issuer: platform.issuer(),
            client_id: CLIENT_ID.to_owned(),
            key_set_url: platform.key_set_url(),
            authorization_url: platform.authorization_url(),
            token_url: platform.token_url(),
            token_audience: None,
        },
        launch_url,
        key_sets: KeySetCache::new(http_client()),
        logins: Mutex::default(),
        launches: Mutex::default(),
    });
    let app = Router::new()
        .route("/login", get(login))
        .route("/launch", post(launch))
        .route("/jwks", get(key_set))
        .with_state(Arc::clone(&tool));
    Installation {
        platform,
        tool,
        _server: LocalServer::serve(tool_listener, future::ready(app))
            .await
            .expect("the stub tool's address"),
    }
}

pub(crate) fn learner_launch(line_item: bool) -> LaunchRequest {
    LaunchRequest {
        line_item,
        ..LaunchRequest::of("learner-1", "link-1", Role::Learner)
    }
}

/// The grade services of `launch`, a resource link launch of `link`.
pub(crate) fn grade_services<'a>(launch: &'a Launch, link: &str) -> Option<&'a GradeServices> {
    let Message::ResourceLink {
        resource_link,
        grade_services,
        ..
    } = &launch.message
    else {
        panic!("a resource link launch, not {launch:?}");
    };
    assert_eq!(resource_link.id, link);
    grade_services.as_ref()
}

/// The deep linking request an instructor's browser carries from the
/// learning platform to the stub tool, accepting files alone when
/// `files_only`.
pub(crate) async fn deep_linking_launch(installation: &Installation, files_only: bool) -> Launch {
    let request = DeepLinkingRequest {
        user: "instructor-1".to_owned(),
        role: Role::Instructor,
        locale: None,
        files_only,
    };
    let page = Browser::new()
        .open(installation.platform.deep_linking_url(&request))
        .await
        .expect("a deep linking request");
    assert_eq!(
        (page.status, page.body.as_str()),
        (StatusCode::OK, "launched")
    );
    let mut launches =
        std::mem::take(&mut *installation.tool.launches.lock().expect("the launches"));
    assert_eq!(launches.len(), 1, "{launches:?}");
    launches.remove(0)
}

/// The settings of a deep linking request the stub tool received.
pub(crate) async fn deep_linking_settings(installation: &Installation) -> DeepLinkingSettings {
    let launch = deep_linking_launch(installation, false).await;
    let Message::DeepLinking(settings) = launch.message else {
        panic!("a deep linking request, not {:?}", launch.message);
    };
    settings
}

/// Posts `response` to the learning platform as the browser does, and
/// returns the status and body of its answer.
pub(crate) async fn post_deep_linking_response(
    response: &DeepLinkingResponse,
) -> (StatusCode, String) {
    let answer = http_client()
        .post(response.return_url.clone())
        .form(&[(RESPONSE_PARAMETER, &response.jwt)])
        .send()
        .await
        .expect("an answer");
    let status = answer.status();
    (status, answer.text().await.expect("a body"))
}

/// The claims of a client assertion of the stub tool for `platform`'s
/// token endpoint.
pub(crate) fn assertion_claims(platform: &TestLearningPlatform) -> Value {
    let now = seconds_since_epoch();
    json!({
        "iss": CLIENT_ID,
        "sub": CLIENT_ID,
        "aud": platform.token_url().as_str(),
        "iat": now,
        "exp": now + 300,
        "jti": format!("assertion-{now}"),
        "https://purl.imsglobal.org/spec/lti/claim/deployment_id": DEPLOYMENT_ID,
    })
}

/// A client assertion of the Security Framework, section 4.1.1, signed
/// with `key`.
pub(crate) fn assertion(platform: &TestLearningPlatform, key: &SigningKey) -> String {
    key.sign(&assertion_claims(platform))
        .expect("a signed assertion")
}

/// Requests an access token for `scope` with `assertion`.
pub(crate) async fn request_token(
    platform: &TestLearningPlatform,
    assertion: &str,
    scope: &str,
) -> reqwest::Response {
    http_client()
        .post(platform.token_url())
        .form(&[
            ("grant_type", "client_credentials"),
            ("client_assertion_type", JWT_BEARER_ASSERTION),
            ("client_assertion", assertion),
            ("scope", scope),
        ])
        .send()
        .await
        .expect("a token response")
}

/// An access token for the score service, granted for an assertion signed
/// with `key`.
pub(crate) async fn access_token(platform: &TestLearningPlatform, key: &SigningKey) -> String {
    let granted: Value = request_token(platform, &assertion(platform, key), SCORE_SCOPE)
        .await
        .error_for_status()
        .expect("a granted token")
        .json()
        .await
        .expect("a JSON token response");
    granted["access_token"]
        .as_str()
        .expect("an access token")
        .to_owned()
}

/// The score service of the line item of `link`, Assignment and Grade
/// Services, section 3.4.1.
pub(crate) fn scores_url(platform: &TestLearningPlatform, link: &str) -> Url {
    let mut url = platform.line_item_url(link);
    url.path_segments_mut().expect("an HTTP URL").push("scores");
    url
}

pub(crate) fn score() -> Value {
    json!({
        "timestamp": "2026-12-05T10:00:00.000Z",
        "scoreGiven": 8,
        "scoreMaximum": 10,
        "activityProgress": "Completed",
        "gradingProgress": "FullyGraded",
        "userId": "learner-1",
    })
}

async fn login(
    State(tool): State<Arc<StubTool>>,
    Query(initiation): Query<LoginInitiation>,
) -> Redirect {
    let (request, login) = PendingLogin::begin(&tool.platform, &initiation, &tool.launch_url);
    tool.logins
        .lock()
        .expect("the logins")
        .insert(login.state.clone(), login);
    Redirect::to(request.as_str())
}

async fn launch(
    State(tool): State<Arc<StubTool>>,
    Form(response): Form<AuthenticationResponse>,
) -> (StatusCode, String) {
    let login = tool
        .logins
        .lock()
        .expect("the logins")
        .remove(&response.state);
    let Some(login) = login else {
        return (StatusCode::BAD_REQUEST, "no such login".to_owned());
    };
    let launch = login
        .complete(&tool.platform, &response, &tool.key_sets)
        .await
        .and_then(|pending| {
            let is_registered = pending.deployment_id() == DEPLOYMENT_ID;
            pending.complete(is_registered)
        });
    match launch {
        Ok(launch) => {
            tool.launches.lock().expect("the launches").push(launch);
            (StatusCode::OK, "launched".to_owned())
        }
        Err(error) => (StatusCode::UNAUTHORIZED, error.to_string()),
    }
}

async fn key_set(State(tool): State<Arc<StubTool>>) -> Json<KeySet> {
    Json([&tool.key].into_iter().collect())
}
