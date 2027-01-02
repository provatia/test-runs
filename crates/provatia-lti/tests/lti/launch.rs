//! The OpenID Connect login and the validation of the launch it carries.

use std::collections::BTreeMap;

use provatia_lti::{
    AuthenticationResponse, DeepLinkingResponse, DeepLinkingSettings, GradeServices, KeySetCache,
    Launch, LaunchError, LoginInitiation, Message, PendingLogin, Platform, ResourceLink,
    SCORE_SCOPE, VerificationError,
};
use provatia_service_testing::{http_client, seconds_since_epoch};
use reqwest::Url;
use serde_json::{Value, json};

use crate::support::{KEYS, key_set_server};

const ISSUER: &str = "https://platform.example";
const CLIENT_ID: &str = "provatia-tool";
const DEPLOYMENT_ID: &str = "deployment-1";
const LEARNER: &str = "http://purl.imsglobal.org/vocab/lis/v2/membership#Learner";
/// The claim of a launch's Assignment and Grade Services.
const GRADE_SERVICES: &str = "https://purl.imsglobal.org/spec/lti-ags/claim/endpoint";
/// The claim of a deep linking request's settings.
const DEEP_LINKING_SETTINGS: &str =
    "https://purl.imsglobal.org/spec/lti-dl/claim/deep_linking_settings";

/// The learning platform [`ISSUER`] that has registered the tool, with its
/// key set at `key_set_url`.
fn platform(key_set_url: &Url) -> Platform {
    Platform {
        issuer: ISSUER.to_owned(),
        client_id: CLIENT_ID.to_owned(),
        key_set_url: key_set_url.clone(),
        authorization_url: Url::parse("https://platform.example/authorize?realm=one")
            .expect("a URL"),
        token_url: Url::parse("https://platform.example/token").expect("a URL"),
        token_audience: None,
    }
}

/// A key set URL nothing is fetched from.
fn unused_key_set_url() -> Url {
    Url::parse("https://platform.example/jwks").expect("a URL")
}

fn initiation() -> LoginInitiation {
    LoginInitiation {
        issuer: ISSUER.to_owned(),
        login_hint: "user-7".to_owned(),
        target_link_uri: "https://tool.example/launch".to_owned(),
        lti_message_hint: Some("link-42".to_owned()),
        client_id: Some(CLIENT_ID.to_owned()),
        lti_storage_target: None,
    }
}

fn redirect_uri() -> Url {
    Url::parse("https://tool.example/launch").expect("a URL")
}

/// The claims of a valid resource link launch request for `login`.
fn claims(login: &PendingLogin) -> Value {
    json!({
        "iss": ISSUER,
        "aud": CLIENT_ID,
        "sub": "user-7",
        "exp": seconds_since_epoch() + 300,
        "iat": seconds_since_epoch(),
        "nonce": login.nonce,
        "name": "Ana Learner",
        "email": "ana@platform.example",
        "https://purl.imsglobal.org/spec/lti/claim/message_type": "LtiResourceLinkRequest",
        "https://purl.imsglobal.org/spec/lti/claim/version": "1.3.0",
        "https://purl.imsglobal.org/spec/lti/claim/deployment_id": DEPLOYMENT_ID,
        "https://purl.imsglobal.org/spec/lti/claim/target_link_uri": "https://tool.example/launch",
        "https://purl.imsglobal.org/spec/lti/claim/resource_link": { "id": "link-42", "title": "Paper 1" },
        "https://purl.imsglobal.org/spec/lti/claim/custom": { "deep_link": "7" },
        "https://purl.imsglobal.org/spec/lti/claim/roles": [LEARNER],
        "https://purl.imsglobal.org/spec/lti/claim/launch_presentation": {
            "document_target": "iframe",
            "return_url": "https://platform.example/courses/7",
            "locale": "id-ID",
        },
        "https://purl.imsglobal.org/spec/lti-ags/claim/endpoint": {
            "scope": [SCORE_SCOPE],
            "lineitem": "https://platform.example/lineitems/7/lineitem",
        },
    })
}

/// The learning platform's response to `login`, carrying `claims` signed
/// with the published key.
fn response(login: &PendingLogin, claims: &Value) -> AuthenticationResponse {
    let [key, _] = &*KEYS;
    AuthenticationResponse {
        state: login.state.clone(),
        id_token: Some(key.sign(claims).expect("a signed ID token")),
        error: None,
        error_description: None,
    }
}

/// What `response` to `login` gives at a tool that has registered
/// [`DEPLOYMENT_ID`] alone.
async fn complete(
    login: PendingLogin,
    platform: &Platform,
    response: &AuthenticationResponse,
    key_sets: &KeySetCache,
) -> Result<Launch, LaunchError> {
    let pending = login.complete(platform, response, key_sets).await?;
    let is_registered = pending.deployment_id() == DEPLOYMENT_ID;
    pending.complete(is_registered)
}

/// Begins a login and completes it with the claims the learning platform
/// would sign, changed by `change`.
async fn launch_with(change: impl FnOnce(&mut Value)) -> Result<Launch, LaunchError> {
    let [key, _] = &*KEYS;
    let server = key_set_server(&[key]).await;
    let platform = platform(server.url());
    let (_, login) = PendingLogin::begin(&platform, &initiation(), &redirect_uri());
    let mut claims = claims(&login);
    change(&mut claims);
    let response = response(&login, &claims);
    complete(
        login,
        &platform,
        &response,
        &KeySetCache::new(http_client()),
    )
    .await
}

#[test]
fn the_authentication_request_carries_the_parameters_of_the_security_framework() {
    let platform = platform(&unused_key_set_url());
    let (request, login) = PendingLogin::begin(&platform, &initiation(), &redirect_uri());
    assert_eq!(request.path(), "/authorize");
    let parameters: Vec<(String, String)> = request.query_pairs().into_owned().collect();
    let expected = [
        ("realm", "one"),
        ("scope", "openid"),
        ("response_type", "id_token"),
        ("response_mode", "form_post"),
        ("prompt", "none"),
        ("client_id", CLIENT_ID),
        ("redirect_uri", "https://tool.example/launch"),
        ("login_hint", "user-7"),
        ("state", &login.state),
        ("nonce", &login.nonce),
        ("lti_message_hint", "link-42"),
    ]
    .map(|(name, value)| (name.to_owned(), value.to_owned()));
    assert_eq!(parameters, expected);
}

#[test]
fn each_login_has_its_own_state_and_nonce() {
    let platform = platform(&unused_key_set_url());
    let (_, first) = PendingLogin::begin(&platform, &initiation(), &redirect_uri());
    let (_, second) = PendingLogin::begin(&platform, &initiation(), &redirect_uri());
    assert_ne!(first.state, second.state);
    assert_ne!(first.nonce, second.nonce);
    assert_ne!(first.state, first.nonce);
    assert_eq!(first.nonce.len(), 64);
}

/// lti/messages#Valid launch
#[tokio::test]
async fn a_launch_whose_id_token_passes_every_check_is_accepted() {
    let launch = launch_with(|_| {}).await.expect("an accepted launch");
    assert_eq!(
        launch,
        Launch {
            issuer: ISSUER.to_owned(),
            deployment_id: DEPLOYMENT_ID.to_owned(),
            subject: Some("user-7".to_owned()),
            roles: vec![LEARNER.to_owned()],
            locale: Some("id-ID".to_owned()),
            message: Message::ResourceLink {
                resource_link: ResourceLink {
                    id: "link-42".to_owned(),
                },
                grade_services: Some(GradeServices {
                    scope: vec![SCORE_SCOPE.to_owned()],
                    line_item: Some(
                        Url::parse("https://platform.example/lineitems/7/lineitem").expect("a URL"),
                    ),
                }),
                custom: BTreeMap::from([("deep_link".to_owned(), "7".to_owned())]),
            },
        }
    );
}

/// The name of the LTI claim `name`.
fn lti(name: &str) -> String {
    format!("https://purl.imsglobal.org/spec/lti/claim/{name}")
}

/// Takes the claim `name` out of `claims`.
fn remove(claims: &mut Value, name: &str) {
    claims.as_object_mut().expect("claims").remove(name);
}

/// The claims of a deep linking request in place of the resource link
/// launch of `claims`.
fn into_deep_linking_request(claims: &mut Value) {
    for claim in ["resource_link", "target_link_uri", "roles"] {
        remove(claims, &lti(claim));
    }
    remove(claims, GRADE_SERVICES);
    claims["https://purl.imsglobal.org/spec/lti/claim/message_type"] =
        json!("LtiDeepLinkingRequest");
    claims[DEEP_LINKING_SETTINGS] = json!({
        "deep_link_return_url": "https://platform.example/deep-linking/return?course=3",
        "accept_types": ["link", "ltiResourceLink"],
        "accept_presentation_document_targets": ["iframe", "window"],
        "accept_multiple": false,
        "accept_lineitem": true,
        "data": "csrf-7",
    });
}

#[tokio::test]
async fn a_deep_linking_request_is_accepted_with_its_settings_and_without_roles() {
    let launch = launch_with(into_deep_linking_request)
        .await
        .expect("an accepted request");
    assert_eq!(launch.roles, Vec::<String>::new());
    assert_eq!(
        launch.message,
        Message::DeepLinking(DeepLinkingSettings {
            deep_link_return_url: Url::parse(
                "https://platform.example/deep-linking/return?course=3"
            )
            .expect("a URL"),
            accept_types: vec!["link".to_owned(), "ltiResourceLink".to_owned()],
            data: Some("csrf-7".to_owned()),
        })
    );
}

/// The URL of a line item, `length` bytes long.
fn line_item_of(length: usize) -> String {
    format!("{:7<length$}", "https://platform.example/lineitems/")
}

/// A change to the claims of a valid launch.
type Change = fn(&mut Value);

/// What a change makes of a launch, the change, and the failure it is rejected
/// with.
type Rejected = (&'static str, Change, fn(&LaunchError) -> bool);

/// lti/messages#Wrong issuer
/// lti/messages#Wrong audience
/// lti/messages#Wrong nonce
/// lti/messages#Unregistered deployment
/// lti/messages#Expired ID token
/// lti/messages#ID token without a time of issue
/// lti/messages#ID token issued ahead of its launch
#[tokio::test]
async fn an_id_token_that_breaks_a_rule_is_rejected_for_it() {
    use LaunchError as Launch;
    let unread = |error: &Launch| matches!(error, Launch::Token(VerificationError::InvalidClaims));
    let cases: [Rejected; 19] = [
        (
            "another issuer",
            |claims| claims["iss"] = json!("https://other.example"),
            |error| matches!(error, Launch::WrongIssuer),
        ),
        (
            "another audience",
            |claims| claims["aud"] = json!("another-tool"),
            |error| matches!(error, Launch::WrongAudience),
        ),
        (
            "an audience beside the tool",
            |claims| claims["aud"] = json!([CLIENT_ID, "another-tool"]),
            |error| matches!(error, Launch::WrongAudience),
        ),
        (
            "an empty list of audiences",
            |claims| claims["aud"] = json!([]),
            |error| matches!(error, Launch::WrongAudience),
        ),
        (
            "another authorised party",
            |claims| claims["azp"] = json!("another-tool"),
            |error| matches!(error, Launch::WrongAuthorizedParty),
        ),
        (
            "expired beyond the leeway",
            |claims| claims["exp"] = json!(seconds_since_epoch() - 61),
            |error| matches!(error, Launch::Token(VerificationError::Expired)),
        ),
        ("no time of issue", |claims| remove(claims, "iat"), unread),
        (
            "a time of issue that is no number",
            |claims| claims["iat"] = json!(seconds_since_epoch().to_string()),
            unread,
        ),
        (
            "issued further ahead than the leeway",
            |claims| claims["iat"] = json!(seconds_since_epoch() + 90),
            |error| matches!(error, Launch::IssuedAhead),
        ),
        (
            "another nonce",
            |claims| claims["nonce"] = json!("another-nonce"),
            |error| matches!(error, Launch::NonceMismatch),
        ),
        ("no nonce", |claims| remove(claims, "nonce"), unread),
        (
            "another deployment",
            |claims| claims[lti("deployment_id")] = json!("deployment-2"),
            |error| matches!(error, Launch::UnknownDeployment(id) if id == "deployment-2"),
        ),
        (
            "another LTI version",
            |claims| claims[lti("version")] = json!("1.1"),
            |error| matches!(error, Launch::UnsupportedVersion(version) if version == "1.1"),
        ),
        (
            "another message type",
            |claims| claims[lti("message_type")] = json!("LtiSubmissionReviewRequest"),
            |error| matches!(error, Launch::UnsupportedMessageType(kind) if kind == "LtiSubmissionReviewRequest"),
        ),
        (
            "no resource link",
            |claims| remove(claims, &lti("resource_link")),
            |error| matches!(error, Launch::MissingClaim(claim) if *claim == lti("resource_link")),
        ),
        (
            "no target link",
            |claims| remove(claims, &lti("target_link_uri")),
            |error| matches!(error, Launch::MissingClaim(claim) if *claim == lti("target_link_uri")),
        ),
        (
            "no roles",
            |claims| remove(claims, &lti("roles")),
            |error| matches!(error, Launch::MissingClaim(claim) if *claim == lti("roles")),
        ),
        (
            "a deep linking request without its settings",
            |claims| {
                into_deep_linking_request(claims);
                remove(claims, DEEP_LINKING_SETTINGS);
            },
            |error| matches!(error, Launch::MissingClaim(DEEP_LINKING_SETTINGS)),
        ),
        (
            "a custom parameter that is no text",
            |claims| claims[lti("custom")] = json!({ "deep_link": 7 }),
            unread,
        ),
    ];
    for (case, change, is_expected) in cases {
        let error = launch_with(change).await.expect_err(case);
        assert!(is_expected(&error), "{case}: {error:?}");
    }
}

/// lti/messages#Line item without a path
/// lti/messages#Line item over plain HTTP
/// lti/messages#Return URL over plain HTTP
/// lti/messages#Identifiers beyond their length
/// lti/registrations#Password in a URL of a message
#[tokio::test]
async fn a_launch_naming_a_url_or_an_identifier_the_tool_cannot_take_is_rejected() {
    let cases: [(&str, Change); 9] = [
        ("a line item that is no URL", |claims| {
            claims[GRADE_SERVICES]["lineitem"] = json!("lineitems/7");
        }),
        ("a line item without a path", |claims| {
            claims[GRADE_SERVICES]["lineitem"] = json!("urn:lineitem:7");
        }),
        ("a line item over plain HTTP", |claims| {
            claims[GRADE_SERVICES]["lineitem"] = json!("http://platform.example/lineitems/7");
        }),
        ("a return URL over plain HTTP", |claims| {
            into_deep_linking_request(claims);
            claims[DEEP_LINKING_SETTINGS]["deep_link_return_url"] =
                json!("http://platform.example/return");
        }),
        ("a line item with a password", |claims| {
            claims[GRADE_SERVICES]["lineitem"] =
                json!("https://:secret@platform.example/lineitems/7");
        }),
        ("a return URL with a user name", |claims| {
            into_deep_linking_request(claims);
            claims[DEEP_LINKING_SETTINGS]["deep_link_return_url"] =
                json!("https://tool@platform.example/return");
        }),
        ("a line item of 2,049 bytes", |claims| {
            claims[GRADE_SERVICES]["lineitem"] = json!(line_item_of(2_049));
        }),
        ("a subject of 256 bytes", |claims| {
            claims["sub"] = json!("s".repeat(256));
        }),
        ("a resource link of 256 bytes", |claims| {
            claims[lti("resource_link")]["id"] = json!("l".repeat(256));
        }),
    ];
    for (case, change) in cases {
        let error = launch_with(change).await.expect_err(case);
        assert!(
            matches!(error, LaunchError::Token(VerificationError::InvalidClaims)),
            "{case}: {error:?}"
        );
    }
}

/// lti/launches#Launch with a blank subject
#[tokio::test]
async fn a_launch_with_a_blank_subject_is_of_no_user() {
    for blank in ["", " "] {
        let launch = launch_with(|claims| claims["sub"] = json!(blank))
            .await
            .expect("an accepted launch");
        assert_eq!(launch.subject, None, "{blank:?}");
    }
}

/// lti/messages#Identifiers of the longest length
#[tokio::test]
async fn a_launch_with_the_longest_identifiers_is_accepted() {
    let (subject, link) = ("s".repeat(255), "l".repeat(255));
    let launch = launch_with(|claims| {
        claims["sub"] = json!(subject);
        claims[lti("resource_link")]["id"] = json!(link);
        claims[GRADE_SERVICES]["lineitem"] = json!(line_item_of(2_048));
    })
    .await
    .expect("an accepted launch");
    assert_eq!(launch.subject, Some(subject));
    let Message::ResourceLink {
        resource_link,
        grade_services,
        ..
    } = launch.message
    else {
        panic!("a deep linking request");
    };
    assert_eq!(resource_link.id, link);
    let line_item = grade_services.and_then(|services| services.line_item);
    assert_eq!(line_item.map(String::from), Some(line_item_of(2_048)));
}

/// lti/messages#ID token expired within the leeway
/// lti/messages#ID token issued ahead within the leeway
#[tokio::test]
async fn an_id_token_is_accepted_at_the_edge_of_a_rule() {
    let cases: [(&str, Change); 3] = [
        ("expired within the leeway", |claims| {
            claims["exp"] = json!(seconds_since_epoch() - 30);
        }),
        ("issued ahead within the leeway", |claims| {
            claims["iat"] = json!(seconds_since_epoch() + 30);
        }),
        (
            "the tool as listed audience and authorised party",
            |claims| {
                claims["aud"] = json!([CLIENT_ID]);
                claims["azp"] = json!(CLIENT_ID);
            },
        ),
    ];
    for (case, change) in cases {
        let launch = launch_with(change).await.expect(case);
        assert_eq!(
            (launch.issuer.as_str(), launch.subject.as_deref()),
            (ISSUER, Some("user-7")),
            "{case}"
        );
    }
}

/// The tool knows both learning platforms, and has fetched the key set of
/// each.
///
/// lti/messages#Signature by another key
#[tokio::test]
async fn an_id_token_signed_with_the_key_of_another_learning_platform_is_rejected() {
    let [key, others] = &*KEYS;
    let (server, other_server) = (
        key_set_server(&[key]).await,
        key_set_server(&[others]).await,
    );
    let key_sets = KeySetCache::new(http_client());
    let own = others.sign(&json!({ "exp": seconds_since_epoch() + 300 }));
    key_sets
        .verify::<Value>(other_server.url(), &own.expect("a signed token"))
        .await
        .expect("the other learning platform's token");
    let platform = platform(server.url());
    let (_, login) = PendingLogin::begin(&platform, &initiation(), &redirect_uri());
    let forged = AuthenticationResponse {
        id_token: Some(others.sign(&claims(&login)).expect("a signed ID token")),
        ..response(&login, &claims(&login))
    };
    let error = complete(login, &platform, &forged, &key_sets).await;
    assert!(
        matches!(&error, Err(LaunchError::Token(VerificationError::UnknownKey(key_id))) if key_id == others.key_id()),
        "{error:?}"
    );
}

/// lti/messages#Replayed launch
#[tokio::test]
async fn an_id_token_submitted_a_second_time_is_rejected() {
    let [key, _] = &*KEYS;
    let server = key_set_server(&[key]).await;
    let platform = platform(server.url());
    let key_sets = KeySetCache::new(http_client());
    let (_, first) = PendingLogin::begin(&platform, &initiation(), &redirect_uri());
    let (_, second) = PendingLogin::begin(&platform, &initiation(), &redirect_uri());
    let replayed = response(&first, &claims(&first));
    complete(first, &platform, &replayed, &key_sets)
        .await
        .expect("the first submission is accepted");

    // The first login is consumed; the same response cannot complete another.
    let (_, third) = PendingLogin::begin(&platform, &initiation(), &redirect_uri());
    let error = complete(second, &platform, &replayed, &key_sets).await;
    assert!(
        matches!(error, Err(LaunchError::StateMismatch)),
        "{error:?}"
    );

    // Nor can the ID token, under the state of a login begun to receive it.
    let resubmitted = AuthenticationResponse {
        state: third.state.clone(),
        ..replayed
    };
    let error = complete(third, &platform, &resubmitted, &key_sets).await;
    assert!(
        matches!(error, Err(LaunchError::NonceMismatch)),
        "{error:?}"
    );
}

/// lti/operations#Subject claim of the wrong type
#[tokio::test]
async fn a_subject_claim_of_the_wrong_type_is_rejected_without_its_value_in_the_error() {
    let error = launch_with(|claims| claims["sub"] = json!(73_510_294)).await;
    let Err(rejected) = error else {
        panic!("a rejected launch, not {error:?}");
    };
    assert!(
        matches!(
            rejected,
            LaunchError::Token(VerificationError::InvalidClaims)
        ),
        "{rejected:?}"
    );
    let mut chain = rejected.to_string();
    let mut cause = std::error::Error::source(&rejected);
    while let Some(error) = cause {
        chain.push_str(&error.to_string());
        cause = error.source();
    }
    assert!(!chain.contains("73510294"), "{chain}");
    assert!(
        !format!("{rejected:?}").contains("73510294"),
        "{rejected:?}"
    );
}

#[tokio::test]
async fn a_blank_line_item_is_read_as_none() {
    let launch = launch_with(|claims| {
        claims[GRADE_SERVICES]["lineitem"] = json!("");
    })
    .await
    .expect("an accepted launch");
    let Message::ResourceLink { grade_services, .. } = launch.message else {
        panic!("a resource link launch, not {:?}", launch.message);
    };
    let services = grade_services.expect("grade services");
    assert_eq!(services.line_item, None);
}

#[tokio::test]
async fn an_anonymous_launch_is_accepted_without_a_subject() {
    let launch = launch_with(|claims| {
        let claims = claims.as_object_mut().expect("claims");
        for claim in ["sub", "name", "email"] {
            claims.remove(claim);
        }
    })
    .await
    .expect("an accepted launch");
    assert_eq!(launch.subject, None);
}

#[tokio::test]
async fn an_error_response_from_the_learning_platform_rejects_the_launch() {
    let [key, _] = &*KEYS;
    let server = key_set_server(&[key]).await;
    let platform = platform(server.url());
    let (_, login) = PendingLogin::begin(&platform, &initiation(), &redirect_uri());
    let response = AuthenticationResponse {
        state: login.state.clone(),
        id_token: None,
        error: Some("login_required".to_owned()),
        error_description: Some("no session".to_owned()),
    };
    let key_sets = KeySetCache::new(http_client());
    let error = complete(login, &platform, &response, &key_sets).await;
    assert!(
        matches!(
            &error,
            Err(LaunchError::ErrorResponse { error, description })
                if error == "login_required" && description.as_deref() == Some("no session")
        ),
        "{error:?}"
    );
    assert_eq!(server.requests(), Vec::<String>::new());
}

#[test]
fn the_secrets_of_a_login_and_its_responses_are_not_written_for_debugging() {
    let secret = "3f9c0a7e";
    let login = PendingLogin {
        state: secret.to_owned(),
        nonce: secret.to_owned(),
    };
    let authentication = AuthenticationResponse {
        state: secret.to_owned(),
        id_token: Some(secret.to_owned()),
        error: Some("login_required".to_owned()),
        error_description: None,
    };
    let deep_linking = DeepLinkingResponse {
        return_url: redirect_uri(),
        jwt: secret.to_owned(),
    };
    let written = format!("{login:?} {authentication:?} {deep_linking:?}");
    assert!(!written.contains(secret), "{written}");
    assert!(written.contains("login_required"), "{written}");
}
