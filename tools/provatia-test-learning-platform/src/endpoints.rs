//! The learning platform's HTTP endpoints.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::time::Duration;

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use axum::{Form, Json, Router};
use jsonwebtoken::jwk::JwkSet;
use jsonwebtoken::{Algorithm, DecodingKey, TokenData, Validation};
use provatia_lti::KeySet;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::form_post::FormPost;
use crate::platform::{
    CreatedLink, DeepLinkingRequest, LaunchRequest, PendingMessage, PlatformState, lock,
};

/// The scope of the score publish service, Assignment and Grade Services,
/// section 3.4.2. Written here rather than taken from `provatia-lti`, so
/// that a fault in the tool's value is not repeated in the check.
pub(crate) const SCORE_SCOPE: &str = "https://purl.imsglobal.org/spec/lti-ags/scope/score";

/// The media type of a score, Assignment and Grade Services, section 3.4.3.
const SCORE_MEDIA_TYPE: &str = "application/vnd.ims.lis.v1.score+json";

/// The client assertion type of a JSON Web Token, RFC 7523, section 2.2,
/// which the Security Framework, section 4.1.1, requires.
const JWT_BEARER_ASSERTION: &str = "urn:ietf:params:oauth:client-assertion-type:jwt-bearer";

/// How long an access token is valid: the hour the Security Framework,
/// section 4.1, recommends.
const ACCESS_TOKEN_LIFETIME: Duration = Duration::from_hours(1);
/// The number of random bytes in a message hint or an access token: 256
/// bits.
const RANDOM_BYTES: usize = 32;

/// The script of the page `/framed-launch` serves, which keeps the values
/// each origin stores and answers its messages at once.
const STORAGE_SCRIPT: &str = r#"
const stored = new Map();
addEventListener("message", (event) => {
  const message = event.data;
  if (typeof message !== "object" || message === null) {
    return;
  }
  const values = stored.get(event.origin) ?? new Map();
  stored.set(event.origin, values);
  const answer = { subject: `${message.subject}.response`, message_id: message.message_id };
  if (message.subject === "lti.put_data") {
    if (message.value === undefined || message.value === "") {
      values.delete(message.key);
    } else {
      values.set(message.key, message.value);
    }
    Object.assign(answer, { key: message.key, value: message.value });
  } else if (message.subject === "lti.get_data") {
    if (values.has(message.key)) {
      Object.assign(answer, { key: message.key, value: values.get(message.key) });
    } else {
      answer.error = { code: "key_not_found", message: "No value is stored for the key" };
    }
  } else {
    return;
  }
  event.source.postMessage(answer, event.origin);
});
"#;

/// The learning platform's endpoints, at the root of its base URL.
pub(crate) fn router(state: Arc<PlatformState>) -> Router {
    Router::new()
        .route("/launch", get(launch))
        .route("/framed-launch", get(framed_launch))
        .route("/deep-linking", get(deep_linking))
        .route("/deep-linking/return", post(create_links))
        .route("/authorize", get(authorize))
        .route("/jwks", get(key_set))
        .route("/token", post(grant_access_token))
        .route("/lineitems/{link}/scores", post(record_score))
        .route("/recorded-scores/{link}", get(recorded_scores))
        .with_state(state)
}

/// Sends the browser to the tool's login initiation endpoint for `request`.
async fn launch(
    State(platform): State<Arc<PlatformState>>,
    Query(request): Query<LaunchRequest>,
) -> Redirect {
    if request.line_item {
        lock(&platform.line_items).insert(request.link.clone());
    }
    let storage_target = request.storage_target.clone();
    begin(
        &platform,
        PendingMessage::ResourceLink(request),
        storage_target.as_deref(),
    )
}

/// A page that frames the launch of `request`, whose login initiation names
/// the page itself, `_parent`, as the frame of its postMessage storage, and
/// whose script answers `lti.put_data` and `lti.get_data` as LTI
/// postMessage Storage, section 2, defines them, keeping each origin's
/// keys apart (section 1.1.1.2).
async fn framed_launch(
    State(platform): State<Arc<PlatformState>>,
    Query(mut request): Query<LaunchRequest>,
) -> Html<String> {
    request.storage_target = Some("_parent".to_owned());
    let launch = platform.launch_url(&request);
    Html(format!(
        concat!(
            r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8">"#,
            r#"<title>Course</title><script>{}</script></head>"#,
            r#"<body><iframe name="tool" title="Tool" src="{}"></iframe></body></html>"#,
        ),
        STORAGE_SCRIPT,
        launch.as_str().replace('&', "&amp;")
    ))
}

/// Sends the browser to the tool's login initiation endpoint for the deep
/// linking request `request`.
async fn deep_linking(
    State(platform): State<Arc<PlatformState>>,
    Query(request): Query<DeepLinkingRequest>,
) -> Redirect {
    begin(&platform, PendingMessage::DeepLinking(request), None)
}

/// Keeps `message` under a new message hint, and sends the browser to the
/// tool's login initiation endpoint with it, offering the postMessage
/// storage of `storage_target` when given.
fn begin(
    platform: &PlatformState,
    message: PendingMessage,
    storage_target: Option<&str>,
) -> Redirect {
    let hint = random_hex();
    let tool = &platform.tool;
    let mut login = tool.login_url.clone();
    login
        .query_pairs_mut()
        .append_pair("iss", &platform.issuer())
        .append_pair("login_hint", message.user())
        .append_pair("target_link_uri", tool.launch_url.as_str())
        .append_pair("lti_message_hint", &hint)
        .append_pair("lti_deployment_id", &tool.deployment_id)
        .append_pair("client_id", &tool.client_id);
    if let Some(target) = storage_target {
        login
            .query_pairs_mut()
            .append_pair("lti_storage_target", target);
    }
    lock(&platform.messages).insert(hint, message);
    Redirect::to(login.as_str())
}

/// Answers the tool's authentication request (Security Framework, section
/// 5.1.1.2) with a page that posts the ID token to the tool.
async fn authorize(
    State(platform): State<Arc<PlatformState>>,
    Query(parameters): Query<HashMap<String, String>>,
) -> Response {
    let tool = &platform.tool;
    let parameter = |name: &str| parameters.get(name).map(String::as_str);
    let expected = [
        ("scope", "openid"),
        ("response_type", "id_token"),
        ("response_mode", "form_post"),
        ("prompt", "none"),
        ("client_id", tool.client_id.as_str()),
        ("redirect_uri", tool.launch_url.as_str()),
    ];
    if let Some((name, _)) = expected
        .iter()
        .find(|(name, value)| parameter(name) != Some(value))
    {
        return refuse(&format!("{name} is not as registered or required"));
    }
    let (Some(login_hint), Some(nonce), Some(state)) = (
        parameter("login_hint"),
        parameter("nonce"),
        parameter("state"),
    ) else {
        return refuse("login_hint, nonce, and state are required");
    };
    let message = parameter("lti_message_hint")
        .and_then(|hint| lock(&platform.messages).remove(hint))
        .filter(|message| message.user() == login_hint);
    let Some(message) = message else {
        return refuse("the message hint names no launch for this user");
    };
    let id_token = platform
        .key
        .sign(&platform.claims(&message, nonce))
        .expect("the claims are JSON");
    let form = FormPost {
        action: tool.launch_url.to_string(),
        fields: vec![
            ("id_token".to_owned(), id_token),
            ("state".to_owned(), state.to_owned()),
        ],
    };
    Html(form.to_html()).into_response()
}

/// The learning platform's key set.
async fn key_set(State(platform): State<Arc<PlatformState>>) -> Json<KeySet> {
    Json([&platform.key].into_iter().collect())
}

/// The claims of a client assertion that the learning platform reads
/// beyond those the validation checks.
#[derive(Deserialize)]
struct ClientAssertion {
    jti: String,
    #[serde(rename = "https://purl.imsglobal.org/spec/lti/claim/deployment_id")]
    deployment_id: Option<String>,
}

/// Grants an access token for the client credentials grant with a JSON Web
/// Token client assertion (Security Framework, section 4.1.1).
async fn grant_access_token(
    State(platform): State<Arc<PlatformState>>,
    Form(form): Form<HashMap<String, String>>,
) -> Response {
    let field = |name: &str| form.get(name).map(String::as_str);
    if field("grant_type") != Some("client_credentials")
        || field("client_assertion_type") != Some(JWT_BEARER_ASSERTION)
    {
        return oauth_error(
            "unsupported_grant_type",
            "the grant is not a client assertion",
        );
    }
    let Some(assertion) = field("client_assertion") else {
        return oauth_error("invalid_request", "client_assertion is required");
    };
    if let Err(reason) = verify_client_assertion(&platform, assertion).await {
        return oauth_error("invalid_client", reason);
    }
    let scope = field("scope").unwrap_or_default();
    if scope.split(' ').any(|requested| requested != SCORE_SCOPE) {
        return oauth_error("invalid_scope", "the score scope is the only one granted");
    }
    let access_token = random_hex();
    let expires_at = platform.clock.seconds_since_epoch() + ACCESS_TOKEN_LIFETIME.as_secs();
    lock(&platform.access_tokens).insert(access_token.clone(), expires_at);
    lock(&platform.assertions).push(assertion.to_owned());
    Json(json!({
        "access_token": access_token,
        "token_type": "bearer",
        "expires_in": ACCESS_TOKEN_LIFETIME.as_secs(),
        "scope": scope,
    }))
    .into_response()
}

/// Checks that `assertion` is a client assertion of the registered tool
/// (Security Framework, section 4.1.1): signed with a key of the tool's key
/// set, issued by the tool's client id about itself, for the token
/// endpoint, unexpired, and identified, and that it names the tool's
/// deployment, as LTI Core 1.3, section 6.2.1, lets a learning platform
/// require. A failure is returned as the reason the token endpoint states,
/// which a failing test then shows.
async fn verify_client_assertion(
    platform: &PlatformState,
    assertion: &str,
) -> Result<(), &'static str> {
    let client_id = platform.tool.client_id.as_str();
    let mut validation = Validation::new(Algorithm::RS256);
    validation.set_audience(&[platform.url("token").as_str()]);
    validation.set_issuer(&[client_id]);
    validation.sub = Some(client_id.to_owned());
    validation.set_required_spec_claims(&["exp", "iss", "sub", "aud"]);
    let token: TokenData<ClientAssertion> =
        verify_tool_token(platform, assertion, &validation).await?;
    if token.claims.jti.is_empty() {
        return Err("the client assertion has no jti");
    }
    if token.claims.deployment_id.as_ref() != Some(&platform.tool.deployment_id) {
        return Err("the client assertion does not name the tool's deployment");
    }
    Ok(())
}

/// Verifies `token`, a JSON Web Token the tool signed with a key of its key
/// set, as `validation` asks. It is verified with `jsonwebtoken` alone, so
/// that a fault in `provatia-lti`'s verification, which the tool uses, is
/// not repeated here. A failure is returned as the reason the learning
/// platform states; the reason names the step, so the dependency's error is
/// dropped.
async fn verify_tool_token<C: DeserializeOwned>(
    platform: &PlatformState,
    token: &str,
    validation: &Validation,
) -> Result<TokenData<C>, &'static str> {
    let kid = jsonwebtoken::decode_header(token)
        .map_err(|_| "the token is not a JSON Web Token")?
        .kid
        .ok_or("the token's header names no key")?;
    let key_set = platform
        .http
        .get(platform.tool.key_set_url.clone())
        .send()
        .await
        .map_err(|_| "the tool's key set cannot be fetched")?
        .json::<JwkSet>()
        .await
        .map_err(|_| "the tool's key set is not a JSON Web Key Set")?;
    let jwk = key_set
        .find(&kid)
        .ok_or("the tool's key set lacks the token's key")?;
    let key = DecodingKey::from_jwk(jwk).map_err(|_| "the tool's key is not usable")?;
    jsonwebtoken::decode::<C>(token, &key, validation)
        .map_err(|_| "the token's signature or claims are not valid")
}

/// The form of a deep linking response, Deep Linking 2.0, section 2.3.
#[derive(Deserialize)]
struct DeepLinkingForm {
    #[serde(rename = "JWT")]
    jwt: String,
}

/// The claims of a deep linking response that the learning platform reads
/// beyond those the validation checks, written from Deep Linking 2.0,
/// section 4.5.
#[derive(Deserialize)]
struct DeepLinkingResponseClaims {
    nonce: String,
    #[serde(rename = "https://purl.imsglobal.org/spec/lti/claim/message_type")]
    message_type: String,
    #[serde(rename = "https://purl.imsglobal.org/spec/lti/claim/version")]
    version: String,
    #[serde(rename = "https://purl.imsglobal.org/spec/lti/claim/deployment_id")]
    deployment_id: String,
    #[serde(rename = "https://purl.imsglobal.org/spec/lti-dl/claim/data")]
    data: Option<String>,
    #[serde(
        rename = "https://purl.imsglobal.org/spec/lti-dl/claim/content_items",
        default
    )]
    content_items: Vec<ContentItem>,
}

/// A content item of a deep linking response, of the one type the learning
/// platform accepts, `ltiResourceLink` (Deep Linking 2.0, section 3.2).
#[derive(Deserialize)]
#[serde(tag = "type", rename = "ltiResourceLink")]
struct ContentItem {
    title: Option<String>,
    #[serde(default)]
    custom: BTreeMap<String, String>,
    #[serde(rename = "lineItem")]
    line_item: Option<ContentLineItem>,
}

/// The line item of a content item, Deep Linking 2.0, section 3.2.
#[derive(Deserialize)]
struct ContentLineItem {
    #[serde(rename = "scoreMaximum")]
    score_maximum: f64,
}

/// Creates a resource link for each content item of a deep linking response
/// (Deep Linking 2.0, section 4.5), and a line item for each that asks for
/// one, once the response passes the checks of the Security Framework,
/// section 5.2.3: signed with a key of the tool's key set, issued by the
/// tool's client id, for this learning platform, and unexpired, returning
/// the `data` of a request this learning platform made.
async fn create_links(
    State(platform): State<Arc<PlatformState>>,
    Form(form): Form<DeepLinkingForm>,
) -> Response {
    let mut validation = Validation::new(Algorithm::RS256);
    validation.set_audience(&[platform.issuer()]);
    validation.set_issuer(&[platform.tool.client_id.as_str()]);
    validation.set_required_spec_claims(&["exp", "iss", "aud"]);
    let claims =
        match verify_tool_token::<DeepLinkingResponseClaims>(&platform, &form.jwt, &validation)
            .await
        {
            Ok(token) => token.claims,
            Err(reason) => return refuse(reason),
        };
    if claims.message_type != "LtiDeepLinkingResponse" || claims.version != "1.3.0" {
        return refuse("the message is not an LTI 1.3.0 deep linking response");
    }
    if claims.deployment_id != platform.tool.deployment_id {
        return refuse("the deployment is not the tool's");
    }
    if claims.nonce.is_empty() {
        return refuse("the response has no nonce");
    }
    let requested = claims
        .data
        .is_some_and(|data| lock(&platform.deep_linking_data).remove(&data));
    if !requested {
        return refuse("the response returns the data of no request");
    }
    if claims
        .content_items
        .iter()
        .filter_map(|item| item.line_item.as_ref())
        .any(|line_item| line_item.score_maximum <= 0.0)
    {
        return refuse("a line item's scoreMaximum is not a positive decimal value");
    }
    let created: Vec<CreatedLink> = claims
        .content_items
        .into_iter()
        .map(|item| CreatedLink {
            id: random_hex(),
            title: item.title,
            custom: item.custom,
            score_maximum: item.line_item.map(|line_item| line_item.score_maximum),
        })
        .collect();
    for link in created.iter().filter(|link| link.score_maximum.is_some()) {
        lock(&platform.line_items).insert(link.id.clone());
    }
    let count = created.len();
    lock(&platform.created_links).extend(created);
    Html(format!("<!DOCTYPE html><p>{count} links created</p>")).into_response()
}

/// Records a score posted to the line item of `link` (Assignment and Grade
/// Services, section 3.4).
async fn record_score(
    State(platform): State<Arc<PlatformState>>,
    Path(link): Path<String>,
    headers: HeaderMap,
    body: String,
) -> Response {
    // A header that is not visible ASCII counts as absent, which refuses
    // the request. The scheme is matched without regard to case (RFC 9110,
    // section 11.1).
    let authorized = header_text(&headers, header::AUTHORIZATION)
        .and_then(|value| value.split_once(' '))
        .filter(|(scheme, _)| scheme.eq_ignore_ascii_case("bearer"))
        .and_then(|(_, token)| {
            lock(&platform.access_tokens)
                .get(token.trim_start_matches(' '))
                .copied()
        })
        .is_some_and(|expires_at| platform.clock.seconds_since_epoch() < expires_at);
    if !authorized {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    if !lock(&platform.line_items).contains(&link) {
        return StatusCode::NOT_FOUND.into_response();
    }
    // The media type is compared without regard to case, and its
    // parameters ignored (RFC 9110, section 8.3.1).
    let media_type = header_text(&headers, header::CONTENT_TYPE)
        .and_then(|value| value.split(';').next())
        .map(str::trim);
    if !media_type.is_some_and(|media_type| media_type.eq_ignore_ascii_case(SCORE_MEDIA_TYPE)) {
        return StatusCode::UNSUPPORTED_MEDIA_TYPE.into_response();
    }
    let Ok(score) = serde_json::from_str::<Value>(&body) else {
        return refuse("the score is not JSON");
    };
    if let Err(problem) = check_score(&score) {
        return refuse(problem);
    }
    {
        let mut scores = lock(&platform.scores);
        let recorded = scores.entry(link).or_default();
        let is_latest = recorded
            .iter()
            .filter(|earlier| earlier["userId"] == score["userId"])
            .all(|earlier| second(earlier) < second(&score));
        if !is_latest {
            return StatusCode::CONFLICT.into_response();
        }
        recorded.push(score);
    }
    platform.recorded.send_modify(|recorded| *recorded += 1);
    StatusCode::NO_CONTENT.into_response()
}

/// The whole second of `score`'s timestamp, by which Moodle compares two of
/// one user, if it is one of section 3.4.9: with a fraction of a second and a
/// time zone.
fn second(score: &Value) -> Option<i64> {
    let timestamp = score["timestamp"]
        .as_str()
        .filter(|time| time.contains('.'))?;
    OffsetDateTime::parse(timestamp, &Rfc3339)
        .ok()
        .map(OffsetDateTime::unix_timestamp)
}

/// Checks `score` against the rules of Assignment and Grade Services,
/// sections 3.4.4 to 3.4.9.
fn check_score(score: &Value) -> Result<(), &'static str> {
    let text = |name: &str| score.get(name).and_then(Value::as_str);
    if text("userId").is_none_or(str::is_empty) {
        return Err("userId is required");
    }
    if second(score).is_none() {
        return Err("timestamp is not a time of section 3.4.9");
    }
    let activity = [
        "Initialized",
        "Started",
        "InProgress",
        "Submitted",
        "Completed",
    ];
    if !text("activityProgress").is_some_and(|value| activity.contains(&value)) {
        return Err("activityProgress is not a value of section 3.4.7");
    }
    let grading = [
        "FullyGraded",
        "Pending",
        "PendingManual",
        "Failed",
        "NotReady",
    ];
    if !text("gradingProgress").is_some_and(|value| grading.contains(&value)) {
        return Err("gradingProgress is not a value of section 3.4.8");
    }
    match score.get("scoreGiven").filter(|given| !given.is_null()) {
        Some(given) if !given.as_f64().is_some_and(|given| given >= 0.0) => {
            Err("scoreGiven is not a number of 0 or more")
        }
        Some(_) if !score.get("scoreMaximum").is_some_and(Value::is_number) => {
            Err("scoreMaximum is required with scoreGiven")
        }
        _ => Ok(()),
    }
}

/// The scores recorded for the line item of `link`, for tests that run in
/// another process.
async fn recorded_scores(
    State(platform): State<Arc<PlatformState>>,
    Path(link): Path<String>,
) -> Json<Vec<Value>> {
    Json(platform.scores(&link))
}

/// A random value of [`RANDOM_BYTES`] bytes, in lower-case hexadecimal. Not
/// shared with `provatia-lti`'s: this learning platform stands in for an
/// independent one.
pub(crate) fn random_hex() -> String {
    let mut bytes = [0; RANDOM_BYTES];
    getrandom::fill(&mut bytes).expect("the operating system supplies random bytes");
    base16ct::lower::encode_string(&bytes)
}

/// The value of the header `name`, when it is visible ASCII.
fn header_text(headers: &HeaderMap, name: header::HeaderName) -> Option<&str> {
    headers.get(name).and_then(|value| value.to_str().ok())
}

/// A 400 response stating `problem` as text.
fn refuse(problem: &str) -> Response {
    (StatusCode::BAD_REQUEST, problem.to_owned()).into_response()
}

/// An error response of RFC 6749, section 5.2.
fn oauth_error(error: &str, description: &str) -> Response {
    (
        StatusCode::BAD_REQUEST,
        Json(json!({ "error": error, "error_description": description })),
    )
        .into_response()
}
