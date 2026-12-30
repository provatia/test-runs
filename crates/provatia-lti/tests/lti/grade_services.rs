//! Publishing scores to the test learning platform's score service.

use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use provatia_lti::{
    AccessTokenCache, AccessTokenError, GradingProgress, OAuthError, Platform, Points, Score,
    ScoreError, SigningKey, publish_score,
};
use provatia_service_testing::{StandIn, http_client};
use provatia_test_learning_platform::{TestLearningPlatform, Tool};
use reqwest::{StatusCode, Url};
use serde_json::{Value, json};
use time::macros::datetime;
use tokio::net::TcpListener;

use crate::support::{KEYS, key_set_server};

const CLIENT_ID: &str = "provatia-tool";

/// A test learning platform that has registered a tool whose key set
/// `server` publishes, and the learning platform as the tool has registered
/// it.
async fn platform(server: &StandIn) -> (TestLearningPlatform, Platform) {
    let unused = Url::parse("http://tool.invalid/").expect("a URL");
    let platform = TestLearningPlatform::start(
        TcpListener::bind("127.0.0.1:0").await.expect("a port"),
        Tool {
            client_id: CLIENT_ID.to_owned(),
            deployment_id: "deployment-1".to_owned(),
            login_url: unused.clone(),
            launch_url: unused,
            key_set_url: server.url().clone(),
        },
    )
    .await
    .expect("a learning platform");
    let registered = Platform {
        issuer: platform.issuer(),
        client_id: CLIENT_ID.to_owned(),
        key_set_url: platform.key_set_url(),
        authorization_url: platform.authorization_url(),
        token_url: platform.token_url(),
        token_audience: None,
    };
    (platform, registered)
}

fn score() -> Score {
    Score {
        user_id: "learner-1".to_owned(),
        timestamp: datetime!(2026-12-05 10:00:00.250 UTC),
        submitted_at: datetime!(2026-12-05 09:40:00 UTC),
        points: Points::new(8.0, 10.0),
        grading_progress: GradingProgress::FullyGraded,
    }
}

/// Publishes [`score`], of another learner each time, to `line_item` of
/// `platform`, with an access token that `tokens` keeps or that is granted for
/// an assertion signed with `key`.
async fn publish(
    tokens: &AccessTokenCache,
    platform: &Platform,
    key: &SigningKey,
    line_item: &Url,
) -> Result<(), ScoreError> {
    static LEARNERS: AtomicU32 = AtomicU32::new(1);
    let learner = LEARNERS.fetch_add(1, Ordering::Relaxed);
    let score = Score {
        user_id: format!("learner-{learner}"),
        ..score()
    };
    publish_score(
        &http_client(),
        tokens,
        platform,
        "deployment-1",
        key,
        line_item,
        &score,
    )
    .await
}

/// What [`publish`] gives for three scores at once.
async fn publish_three_at_once(
    tokens: &AccessTokenCache,
    platform: &Platform,
    key: &SigningKey,
    line_item: &Url,
) -> [Result<(), ScoreError>; 3] {
    let publish = || publish(tokens, platform, key, line_item);
    tokio::join!(publish(), publish(), publish()).into()
}

#[tokio::test]
async fn a_score_published_to_a_line_item_is_recorded_with_its_points_and_progress() {
    let [key, _] = &*KEYS;
    let server = key_set_server(&[key]).await;
    let (test_learning_platform, platform) = platform(&server).await;
    let line_item = test_learning_platform.declare_line_item("link-1");
    publish(&AccessTokenCache::new(), &platform, key, &line_item)
        .await
        .expect("a published score");
    let recorded = test_learning_platform.scores("link-1");
    assert_eq!(
        recorded,
        [json!({
            "userId": recorded[0]["userId"],
            "timestamp": "2026-12-05T10:00:00.250Z",
            "submission": { "submittedAt": "2026-12-05T09:40:00.000Z" },
            "scoreGiven": 8.0,
            "scoreMaximum": 10.0,
            "activityProgress": "Completed",
            "gradingProgress": "FullyGraded",
        })]
    );
}

#[tokio::test]
async fn a_score_is_not_published_with_a_key_the_tools_key_set_lacks() {
    let [published, other] = &*KEYS;
    let server = key_set_server(&[published]).await;
    let (test_learning_platform, platform) = platform(&server).await;
    let line_item = test_learning_platform.declare_line_item("link-1");
    let error = publish(&AccessTokenCache::new(), &platform, other, &line_item)
        .await
        .expect_err("a refused token");
    assert!(
        matches!(
            error,
            ScoreError::AccessToken(AccessTokenError::Refused {
                status: StatusCode::BAD_REQUEST,
                error: Some(OAuthError::InvalidClient),
            })
        ),
        "{error}"
    );
    assert_eq!(test_learning_platform.scores("link-1"), Vec::<Value>::new());
}

#[tokio::test]
async fn a_score_for_a_line_item_the_learning_platform_lacks_is_refused() {
    let [key, _] = &*KEYS;
    let server = key_set_server(&[key]).await;
    let (test_learning_platform, platform) = platform(&server).await;
    let error = publish(
        &AccessTokenCache::new(),
        &platform,
        key,
        &test_learning_platform.line_item_url("link-2"),
    )
    .await
    .expect_err("a refused score");
    assert!(
        matches!(error, ScoreError::Refused(StatusCode::NOT_FOUND)),
        "{error}"
    );
}

#[tokio::test]
async fn a_refused_token_keeps_its_status_and_oauth_error_only() {
    let [key, _] = &*KEYS;
    let server = key_set_server(&[key]).await;
    let (test_learning_platform, mut platform) = platform(&server).await;
    let description = "the assertion of learner-1 is not valid";
    let endpoint = StandIn::start(
        StatusCode::UNAUTHORIZED,
        "application/json",
        json!({ "error": "invalid_client", "error_description": description }).to_string(),
    )
    .await;
    platform.token_url = endpoint.url().join("token").expect("a URL");
    let error = publish(
        &AccessTokenCache::new(),
        &platform,
        key,
        &test_learning_platform.declare_line_item("link-1"),
    )
    .await
    .expect_err("a refused token");
    assert!(
        matches!(
            &error,
            ScoreError::AccessToken(AccessTokenError::Refused {
                status: StatusCode::UNAUTHORIZED,
                error: Some(OAuthError::InvalidClient),
            })
        ),
        "{error}"
    );
    assert!(!format!("{error:?}").contains(description), "{error:?}");
}

#[tokio::test]
async fn a_success_that_is_no_bearer_token_response_keeps_none_of_its_body() {
    let [key, _] = &*KEYS;
    let server = key_set_server(&[key]).await;
    let (test_learning_platform, mut platform) = platform(&server).await;
    let access_token = "a".repeat(32);
    let other_type = json!({ "access_token": access_token, "token_type": "mac" }).to_string();
    let truncated = json!({
        "access_token": format!("{access_token}{}", "0".repeat(16 * 1024)),
        "token_type": "bearer",
    })
    .to_string();
    for body in [other_type, truncated] {
        let endpoint = StandIn::start(StatusCode::OK, "application/json", body).await;
        platform.token_url = endpoint.url().join("token").expect("a URL");
        let error = publish(
            &AccessTokenCache::new(),
            &platform,
            key,
            &test_learning_platform.declare_line_item("link-1"),
        )
        .await
        .expect_err("no bearer token");
        assert!(
            matches!(
                &error,
                ScoreError::AccessToken(AccessTokenError::NotBearerToken(StatusCode::OK))
            ),
            "{error}"
        );
        assert!(!format!("{error:?}").contains(&access_token), "{error:?}");
    }
}

/// Learning platforms issue JSON Web Tokens of several kilobytes, and
/// refusing them would publish no score. The stand-in answers the token
/// endpoint and the score service alike.
#[tokio::test]
async fn an_access_token_of_several_kilobytes_publishes_a_score() {
    let [key, _] = &*KEYS;
    let server = key_set_server(&[key]).await;
    let (_test_learning_platform, mut platform) = platform(&server).await;
    let granted = json!({ "access_token": "a".repeat(8 * 1024), "token_type": "bearer" });
    let answering = StandIn::start(StatusCode::OK, "application/json", granted.to_string()).await;
    platform.token_url = answering.url().join("token").expect("a URL");
    let line_item = answering.url().join("lineitems/7").expect("a URL");
    publish(&AccessTokenCache::new(), &platform, key, &line_item)
        .await
        .expect("a published score");
    assert_eq!(answering.requests(), ["/token", "/lineitems/7/scores"]);
}

#[tokio::test]
async fn a_refused_score_keeps_its_status_only() {
    let [key, _] = &*KEYS;
    let server = key_set_server(&[key]).await;
    let (_test_learning_platform, platform) = platform(&server).await;
    let echo = json!({ "error": "the score of learner-1 is not valid" }).to_string();
    let score_service = StandIn::start(StatusCode::BAD_REQUEST, "application/json", echo).await;
    let line_item = score_service
        .url()
        .join("lineitems/7/lineitem")
        .expect("a URL");
    let error = publish(&AccessTokenCache::new(), &platform, key, &line_item)
        .await
        .expect_err("a refused score");
    assert!(
        matches!(error, ScoreError::Refused(StatusCode::BAD_REQUEST)),
        "{error}"
    );
    assert!(!format!("{error:?}").contains("learner-1"), "{error:?}");
}

/// lti/score-publication#Access token reused
#[tokio::test]
async fn one_access_token_serves_the_scores_published_within_its_lifetime() {
    let [key, _] = &*KEYS;
    let server = key_set_server(&[key]).await;
    let (test_learning_platform, platform) = platform(&server).await;
    let line_item = test_learning_platform.declare_line_item("link-1");
    let tokens = AccessTokenCache::new();
    for _ in 0..3 {
        publish(&tokens, &platform, key, &line_item)
            .await
            .expect("a published score");
    }
    assert_eq!(test_learning_platform.scores("link-1").len(), 3);
    // One access token and the one client assertion it was granted for.
    assert_eq!(test_learning_platform.granted().len(), 2);
}

/// The stand-in answers the token endpoint and the score service alike.
///
/// lti/registrations#Audience of a learning platform's own
#[tokio::test]
async fn a_client_assertion_is_for_the_audience_the_learning_platform_names() {
    let [key, _] = &*KEYS;
    let server = key_set_server(&[key]).await;
    let (_test_learning_platform, mut platform) = platform(&server).await;
    let granted = json!({ "access_token": "a".repeat(32), "token_type": "bearer" });
    let answering = StandIn::start(StatusCode::OK, "application/json", granted.to_string()).await;
    platform.token_url = answering.url().join("token").expect("a URL");
    platform.token_audience = Some("https://api.platform.example/token".to_owned());
    let line_item = answering.url().join("lineitems/7").expect("a URL");
    publish(&AccessTokenCache::new(), &platform, key, &line_item)
        .await
        .expect("a published score");
    let requests = answering.bodies("/token");
    let form = String::from_utf8_lossy(&requests[0]);
    let request = Url::parse(&format!("http://token.invalid/?{form}")).expect("a form");
    let (_, assertion) = request
        .query_pairs()
        .find(|(name, _)| name == "client_assertion")
        .expect("a client assertion");
    let claims: Value = jsonwebtoken::dangerous::insecure_decode_claims(assertion.as_ref())
        .expect("a JSON Web Token");
    assert_eq!(claims["aud"], "https://api.platform.example/token");
}

/// The learning platform grants a token for an assertion that names its
/// deployment alone.
///
/// lti/score-publication#Scores of two deployments
#[tokio::test]
async fn an_access_token_is_asked_for_each_deployment_and_names_it() {
    let [key, _] = &*KEYS;
    let server = key_set_server(&[key]).await;
    let (test_learning_platform, platform) = platform(&server).await;
    let line_item = test_learning_platform.declare_line_item("link-1");
    let tokens = AccessTokenCache::new();
    publish(&tokens, &platform, key, &line_item)
        .await
        .expect("a published score");
    let other = publish_score(
        &http_client(),
        &tokens,
        &platform,
        "deployment-2",
        key,
        &line_item,
        &score(),
    )
    .await
    .expect_err("a deployment the learning platform does not have");
    assert!(
        matches!(
            other,
            ScoreError::AccessToken(AccessTokenError::Refused {
                error: Some(OAuthError::InvalidClient),
                ..
            })
        ),
        "{other:?}"
    );
}

/// The stand-in answers the token endpoint and the score service alike. A
/// lifetime that is not stated, or that no clock reaches, serves one score.
///
/// lti/score-publication#Access token near its expiry
#[tokio::test]
async fn an_access_token_is_used_until_a_minute_before_its_stated_expiry() {
    let [key, _] = &*KEYS;
    let server = key_set_server(&[key]).await;
    let (_test_learning_platform, mut platform) = platform(&server).await;
    for (expires_in, is_used_again) in [
        (json!(60), false),
        (json!(90), true),
        (Value::Null, false),
        (json!(u64::MAX), false),
    ] {
        let granted = json!({
            "access_token": "a".repeat(32),
            "token_type": "bearer",
            "expires_in": expires_in,
        });
        let answering =
            StandIn::start(StatusCode::OK, "application/json", granted.to_string()).await;
        platform.token_url = answering.url().join("token").expect("a URL");
        let line_item = answering.url().join("lineitems/7").expect("a URL");
        let tokens = AccessTokenCache::new();
        for _ in 0..2 {
            publish(&tokens, &platform, key, &line_item)
                .await
                .expect("a published score");
        }
        let expected: &[&str] = if is_used_again {
            &["/token", "/lineitems/7/scores", "/lineitems/7/scores"]
        } else {
            &["/token", "/lineitems/7/scores"].repeat(2)
        };
        assert_eq!(answering.requests(), expected, "granted for {expires_in}");
    }
}

/// The stand-in answers the token endpoint and the score service alike, and
/// states no lifetime for the token of the first deployment.
#[tokio::test]
async fn an_answer_that_serves_no_further_score_is_not_kept() {
    let [key, _] = &*KEYS;
    let server = key_set_server(&[key]).await;
    let (_test_learning_platform, mut platform) = platform(&server).await;
    let tokens = AccessTokenCache::new();
    for (deployment, expires_in) in [
        ("deployment-1", Value::Null),
        ("deployment-2", json!(3600)),
        ("deployment-3", json!(3600)),
    ] {
        let granted = json!({
            "access_token": "a".repeat(32),
            "token_type": "bearer",
            "expires_in": expires_in,
        });
        let answering =
            StandIn::start(StatusCode::OK, "application/json", granted.to_string()).await;
        platform.token_url = answering.url().join("token").expect("a URL");
        let line_item = answering.url().join("lineitems/7").expect("a URL");
        let http = http_client();
        publish_score(
            &http,
            &tokens,
            &platform,
            deployment,
            key,
            &line_item,
            &score(),
        )
        .await
        .expect("a published score");
    }
    let kept = format!("{tokens:?}");
    let is_kept = ["deployment-1", "deployment-2", "deployment-3"].map(|name| kept.contains(name));
    assert_eq!(is_kept, [false, true, true], "{kept}");
}

/// lti/score-publication#Token endpoint that fails while several scores need a token
#[tokio::test]
async fn scores_that_wait_for_one_access_token_share_the_failure_of_its_request() {
    let [key, _] = &*KEYS;
    let server = key_set_server(&[key]).await;
    let (_test_learning_platform, mut platform) = platform(&server).await;
    let failing = StandIn::start(StatusCode::SERVICE_UNAVAILABLE, "text/plain", "").await;
    platform.token_url = failing.url().join("token").expect("a URL");
    let line_item = failing.url().join("lineitems/7").expect("a URL");
    let tokens = AccessTokenCache::new();
    for published in publish_three_at_once(&tokens, &platform, key, &line_item).await {
        let error = published.expect_err("no access token");
        assert!(matches!(error, ScoreError::AccessToken(_)), "{error}");
    }
    assert_eq!(failing.requests(), ["/token"]);
    // The next score asks again.
    publish(&tokens, &platform, key, &line_item)
        .await
        .expect_err("no access token");
    assert_eq!(failing.requests(), ["/token", "/token"]);
}

/// lti/score-publication#Access token expired
#[tokio::test]
async fn a_kept_access_token_the_score_service_refuses_is_replaced_once() {
    let [key, _] = &*KEYS;
    let server = key_set_server(&[key]).await;
    let (test_learning_platform, platform) = platform(&server).await;
    let line_item = test_learning_platform.declare_line_item("link-1");
    let tokens = AccessTokenCache::new();
    publish(&tokens, &platform, key, &line_item)
        .await
        .expect("a published score");
    test_learning_platform
        .clock()
        .advance(Duration::from_hours(2));
    for published in publish_three_at_once(&tokens, &platform, key, &line_item).await {
        published.expect("a score published with the new token");
    }
    assert_eq!(test_learning_platform.scores("link-1").len(), 4);
    // Two access tokens, and the client assertion of each.
    assert_eq!(test_learning_platform.granted().len(), 4);
}
