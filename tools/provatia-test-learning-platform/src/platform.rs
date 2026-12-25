//! The learning platform, and the tool it has registered.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::future;
use std::io;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use provatia_lti::SigningKey;
use provatia_service_testing::{LocalServer, http_client};
use reqwest::Url;
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::net::TcpListener;
use tokio::sync::watch;

use crate::clock::Clock;
use crate::endpoints::{self, SCORE_SCOPE, random_hex};

/// How long an ID token the learning platform signs is valid.
const ID_TOKEN_LIFETIME: Duration = Duration::from_mins(5);

/// The name claim of every user's messages, which a tool may not store.
pub const USER_NAME: &str = "Ana Learner";

/// The email claim of every user's messages, which a tool may not store.
pub const USER_EMAIL: &str = "ana.learner@platform.example";

/// The tool as the learning platform has registered it.
#[derive(Debug)]
pub struct Tool {
    /// The client identifier the learning platform assigned to the tool.
    pub client_id: String,
    /// The deployment of the tool on the learning platform.
    pub deployment_id: String,
    /// The tool's login initiation endpoint.
    pub login_url: Url,
    /// The tool's launch endpoint: the target link URI of every launch, and
    /// the only redirect URI the learning platform accepts.
    pub launch_url: Url,
    /// The URL of the tool's key set.
    pub key_set_url: Url,
}

/// A role of the LIS vocabulary, LTI 1.3 Core, appendix A.2, as a launch
/// request names it: a context role of appendix A.2.3, or an institution
/// role of appendix A.2.2.
#[derive(Debug, Clone, Copy, Deserialize)]
pub enum Role {
    /// The context role `Learner`.
    Learner,
    /// The context role `Instructor`.
    Instructor,
    /// The institution role `Learner`, which is not a role in the launch's
    /// context.
    InstitutionLearner,
}

impl Role {
    /// The role's name in the query of a launch request.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Learner => "Learner",
            Self::Instructor => "Instructor",
            Self::InstitutionLearner => "InstitutionLearner",
        }
    }

    /// The role's URI, as a roles claim carries it.
    #[must_use]
    pub fn uri(self) -> &'static str {
        match self {
            Self::Learner => "http://purl.imsglobal.org/vocab/lis/v2/membership#Learner",
            Self::Instructor => "http://purl.imsglobal.org/vocab/lis/v2/membership#Instructor",
            Self::InstitutionLearner => {
                "http://purl.imsglobal.org/vocab/lis/v2/institution/person#Learner"
            }
        }
    }
}

/// A launch the learning platform is asked to make: `user` follows the resource
/// link `link` in the role `role`. With `line_item`, the link has a line item
/// that the launch declares. With `anonymous`, the launch carries no subject
/// claim, as LTI 1.3 Core, section 5.3.6.1, allows; with `numeric_subject`,
/// it carries `user` as a JSON number, where OpenID Connect Core 1.0,
/// section 2, requires a string. With `locale`, it names the language of the
/// user's pages. With `storage_target`, the login initiation offers the tool
/// the postMessage storage of that frame.
#[derive(Debug, Deserialize)]
pub struct LaunchRequest {
    /// The user's subject identifier, which is also the login hint.
    pub user: String,
    /// The resource link's identifier.
    pub link: String,
    /// The user's context role.
    pub role: Role,
    /// Whether the link has a line item.
    #[serde(default)]
    pub line_item: bool,
    /// Whether the launch leaves out the subject claim.
    #[serde(default)]
    pub anonymous: bool,
    /// Whether the subject claim is `user` as a number.
    #[serde(default)]
    pub numeric_subject: bool,
    /// The language tag of the launch presentation claim (LTI 1.3 Core,
    /// section 5.4.4).
    #[serde(default)]
    pub locale: Option<String>,
    /// The frame the login initiation names as `lti_storage_target`, whose
    /// postMessage storage keeps the tool's values (LTI OIDC Login with LTI
    /// Client Side postMessages, section 2.1): `_parent` for the page
    /// `/framed-launch` serves, which frames the tool.
    #[serde(default)]
    pub storage_target: Option<String>,
}

impl LaunchRequest {
    /// `user` follows `link` in `role`: a launch with a subject claim and
    /// without a line item, whose state a cookie keeps.
    #[must_use]
    pub fn of(user: &str, link: &str, role: Role) -> Self {
        Self {
            user: user.to_owned(),
            link: link.to_owned(),
            role,
            line_item: false,
            anonymous: false,
            numeric_subject: false,
            locale: None,
            storage_target: None,
        }
    }
}

/// A deep linking request the learning platform is asked to make: `user`, in
/// the role `role`, chooses content of the tool for a new resource link, or,
/// with `files_only`, for a place that accepts files alone.
#[derive(Debug, Deserialize)]
pub struct DeepLinkingRequest {
    /// The user's subject identifier, which is also the login hint.
    pub user: String,
    /// The user's context role.
    pub role: Role,
    /// The language tag of the launch presentation claim.
    #[serde(default)]
    pub locale: Option<String>,
    /// Whether the request accepts the content item type `file` alone, and
    /// no resource link.
    #[serde(default)]
    pub files_only: bool,
}

/// A resource link the learning platform created from a deep linking
/// response, as the response's content item described it.
#[derive(Debug, Clone, PartialEq)]
pub struct CreatedLink {
    /// The identifier the learning platform gave the link.
    pub id: String,
    /// The content item's title.
    pub title: Option<String>,
    /// The custom parameters every launch of the link carries.
    pub custom: BTreeMap<String, String>,
    /// The maximum score of the line item created for the link, when the
    /// content item asked for one.
    pub score_maximum: Option<f64>,
}

/// A message the learning platform has begun and the tool's authentication
/// request has not answered.
#[derive(Debug)]
pub(crate) enum PendingMessage {
    /// A resource link launch request.
    ResourceLink(LaunchRequest),
    /// A deep linking request.
    DeepLinking(DeepLinkingRequest),
}

impl PendingMessage {
    /// The user the message is for.
    pub(crate) fn user(&self) -> &str {
        match self {
            Self::ResourceLink(request) => &request.user,
            Self::DeepLinking(request) => &request.user,
        }
    }
}

/// A learning platform that has registered one tool, running on a local
/// port.
///
/// A launch begins when a browser opens [`TestLearningPlatform::launch_url`]: the
/// learning platform sends the browser to the tool's login initiation endpoint,
/// answers the tool's authentication request with a signed resource link launch
/// request, and posts it to the tool's launch endpoint. The learning platform
/// grants the tool access tokens for the score service, and records the scores
/// the tool posts to a line item. A deep linking request begins at
/// [`TestLearningPlatform::deep_linking_url`], and the learning platform creates a
/// resource link, and a line item when asked, for each content item of the
/// tool's response. Its tokens are issued and expire by its [`Clock`],
/// which a test moves forward. It stops serving when dropped.
#[derive(Debug)]
pub struct TestLearningPlatform {
    state: Arc<PlatformState>,
    _server: LocalServer,
}

impl TestLearningPlatform {
    /// Starts the learning platform on `listener`, with `tool` registered.
    ///
    /// # Errors
    ///
    /// Returns an error when the listener's address cannot be read, or the
    /// error [`LocalServer::serve`] returns.
    ///
    /// # Panics
    ///
    /// Panics if the learning platform's signing key or HTTP client cannot
    /// be made.
    pub async fn start(listener: TcpListener, tool: Tool) -> io::Result<Self> {
        let address = listener.local_addr()?;
        let base = Url::parse(&format!("http://{address}/")).expect("a local URL");
        let state = Arc::new(PlatformState {
            base,
            key: SigningKey::generate().expect("a generated key"),
            tool,
            clock: Clock::default(),
            http: http_client(),
            messages: Mutex::default(),
            deep_linking_data: Mutex::default(),
            created_links: Mutex::default(),
            line_items: Mutex::default(),
            access_tokens: Mutex::default(),
            assertions: Mutex::default(),
            scores: Mutex::default(),
            recorded: watch::Sender::new(0),
        });
        let app = endpoints::router(Arc::clone(&state));
        let server = LocalServer::serve(listener, future::ready(app)).await?;
        Ok(Self {
            state,
            _server: server,
        })
    }

    /// The learning platform's issuer identifier.
    #[must_use]
    pub fn issuer(&self) -> String {
        self.state.issuer()
    }

    /// The clock the learning platform issues and expires its tokens by.
    #[must_use]
    pub fn clock(&self) -> &Clock {
        &self.state.clock
    }

    /// The URL of the learning platform's key set.
    #[must_use]
    pub fn key_set_url(&self) -> Url {
        self.state.url("jwks")
    }

    /// The learning platform's OpenID Connect authorisation endpoint.
    #[must_use]
    pub fn authorization_url(&self) -> Url {
        self.state.url("authorize")
    }

    /// The learning platform's OAuth 2.0 token endpoint.
    #[must_use]
    pub fn token_url(&self) -> Url {
        self.state.url("token")
    }

    /// The URL at which a browser begins `request`.
    #[must_use]
    pub fn launch_url(&self, request: &LaunchRequest) -> Url {
        self.state.launch_url(request)
    }

    /// The URL at which a browser begins the deep linking request
    /// `request`.
    #[must_use]
    pub fn deep_linking_url(&self, request: &DeepLinkingRequest) -> Url {
        let mut url = self.state.url("deep-linking");
        url.query_pairs_mut()
            .append_pair("user", &request.user)
            .append_pair("role", request.role.name())
            .append_pair("files_only", &request.files_only.to_string())
            .extend_pairs(request.locale.iter().map(|locale| ("locale", locale)));
        url
    }

    /// The resource links created from deep linking responses, in the
    /// order they were created.
    #[must_use]
    pub fn created_links(&self) -> Vec<CreatedLink> {
        lock(&self.state.created_links).clone()
    }

    /// The URL of the line item of `link`.
    #[must_use]
    pub fn line_item_url(&self, link: &str) -> Url {
        self.state.line_item_url(link)
    }

    /// Gives `link` a line item, as a launch with `line_item` does, and
    /// returns its URL.
    #[must_use]
    pub fn declare_line_item(&self, link: &str) -> Url {
        lock(&self.state.line_items).insert(link.to_owned());
        self.state.line_item_url(link)
    }

    /// The access tokens the learning platform granted, and the client
    /// assertions it granted them for: the secrets the tool holds of it.
    #[must_use]
    pub fn granted(&self) -> Vec<String> {
        let tokens = lock(&self.state.access_tokens)
            .keys()
            .cloned()
            .collect::<Vec<_>>();
        let assertions = lock(&self.state.assertions).clone();
        tokens.into_iter().chain(assertions).collect()
    }

    /// The scores recorded for the line item of `link`, in the order they
    /// arrived.
    #[must_use]
    pub fn scores(&self, link: &str) -> Vec<Value> {
        self.state.scores(link)
    }

    /// The scores recorded for the line item of `link`, once there are at
    /// least `count`.
    ///
    /// # Panics
    ///
    /// Panics if the record of scores is dropped while waiting, which the
    /// learning platform's holding it prevents.
    pub async fn wait_for_scores(&self, link: &str, count: usize) -> Vec<Value> {
        let mut recorded = self.state.recorded.subscribe();
        recorded
            .wait_for(|_| self.state.scores(link).len() >= count)
            .await
            .expect("the learning platform's state is held");
        self.state.scores(link)
    }
}

/// What the learning platform's endpoints share.
#[derive(Debug)]
pub(crate) struct PlatformState {
    base: Url,
    pub(crate) key: SigningKey,
    pub(crate) tool: Tool,
    pub(crate) clock: Clock,
    /// The client of the learning platform's requests to the tool.
    pub(crate) http: reqwest::Client,
    /// The messages begun and unanswered, by their message hint.
    pub(crate) messages: Mutex<HashMap<String, PendingMessage>>,
    /// The `data` of each deep linking request whose response has not
    /// arrived, which the response returns.
    pub(crate) deep_linking_data: Mutex<HashSet<String>>,
    /// The resource links created from deep linking responses.
    pub(crate) created_links: Mutex<Vec<CreatedLink>>,
    /// The links that have a line item.
    pub(crate) line_items: Mutex<HashSet<String>>,
    /// The access tokens granted, with when each expires, in seconds since
    /// the Unix epoch by the learning platform's clock.
    pub(crate) access_tokens: Mutex<HashMap<String, u64>>,
    /// The client assertions access tokens were granted for.
    pub(crate) assertions: Mutex<Vec<String>>,
    /// The scores recorded, by link, in the order they arrived.
    pub(crate) scores: Mutex<HashMap<String, Vec<Value>>>,
    /// The number of scores recorded, which changes with each.
    pub(crate) recorded: watch::Sender<usize>,
}

impl PlatformState {
    /// The issuer identifier: the base URL without its final `/`.
    pub(crate) fn issuer(&self) -> String {
        self.base.as_str().trim_end_matches('/').to_owned()
    }

    /// The URL of `path`, relative to the base URL.
    pub(crate) fn url(&self, path: &str) -> Url {
        self.base
            .join(path)
            .expect("a path on the learning platform")
    }

    /// The URL at which a browser begins `request`.
    pub(crate) fn launch_url(&self, request: &LaunchRequest) -> Url {
        let mut url = self.url("launch");
        url.query_pairs_mut()
            .append_pair("user", &request.user)
            .append_pair("link", &request.link)
            .append_pair("role", request.role.name())
            .append_pair("line_item", &request.line_item.to_string())
            .append_pair("anonymous", &request.anonymous.to_string())
            .append_pair("numeric_subject", &request.numeric_subject.to_string())
            .extend_pairs(request.locale.iter().map(|locale| ("locale", locale)));
        if let Some(target) = &request.storage_target {
            url.query_pairs_mut().append_pair("storage_target", target);
        }
        url
    }

    /// The URL of the line item of `link`, with `link` as one
    /// percent-encoded segment.
    pub(crate) fn line_item_url(&self, link: &str) -> Url {
        let mut url = self.base.clone();
        url.path_segments_mut()
            .expect("an HTTP URL")
            .pop_if_empty()
            .extend(["lineitems", link]);
        url
    }

    /// The scores recorded for `link`, none when it has no line item.
    pub(crate) fn scores(&self, link: &str) -> Vec<Value> {
        lock(&self.scores).get(link).cloned().unwrap_or_default()
    }

    /// The claims of the ID token answering `message`, with `nonce`.
    pub(crate) fn claims(&self, message: &PendingMessage, nonce: &str) -> Value {
        let (mut claims, locale) = match message {
            PendingMessage::ResourceLink(launch) => {
                (self.launch_claims(launch, nonce), &launch.locale)
            }
            PendingMessage::DeepLinking(request) => {
                (self.deep_linking_claims(request, nonce), &request.locale)
            }
        };
        if let Some(locale) = locale {
            claims["https://purl.imsglobal.org/spec/lti/claim/launch_presentation"] =
                json!({ "document_target": "iframe", "locale": locale });
        }
        claims
    }

    /// The claims every message carries, for `user` with `nonce`, of the
    /// message type `message_type`.
    fn common_claims(&self, user: &str, nonce: &str, message_type: &str) -> Value {
        let issued = self.clock.seconds_since_epoch();
        json!({
            "iss": self.issuer(),
            "aud": self.tool.client_id,
            "sub": user,
            "name": USER_NAME,
            "email": USER_EMAIL,
            "iat": issued,
            "exp": issued + ID_TOKEN_LIFETIME.as_secs(),
            "nonce": nonce,
            "https://purl.imsglobal.org/spec/lti/claim/message_type": message_type,
            "https://purl.imsglobal.org/spec/lti/claim/version": "1.3.0",
            "https://purl.imsglobal.org/spec/lti/claim/deployment_id": self.tool.deployment_id,
        })
    }

    /// The claims of the resource link launch request for `launch`, with
    /// the custom parameters and line item of a link created by deep
    /// linking (LTI 1.3 Core, section 5.4.6, and Assignment and Grade
    /// Services, section 3.1).
    fn launch_claims(&self, launch: &LaunchRequest, nonce: &str) -> Value {
        let mut claims = self.common_claims(&launch.user, nonce, "LtiResourceLinkRequest");
        claims["https://purl.imsglobal.org/spec/lti/claim/target_link_uri"] =
            json!(self.tool.launch_url.as_str());
        claims["https://purl.imsglobal.org/spec/lti/claim/resource_link"] =
            json!({ "id": launch.link });
        claims["https://purl.imsglobal.org/spec/lti/claim/roles"] = json!([launch.role.uri()]);
        if launch.anonymous {
            claims.as_object_mut().expect("claims").remove("sub");
        }
        if launch.numeric_subject {
            let subject: u64 = launch.user.parse().expect("a user that is a number");
            claims["sub"] = json!(subject);
        }
        let created = lock(&self.created_links)
            .iter()
            .find(|link| link.id == launch.link)
            .cloned();
        if let Some(created) = &created
            && !created.custom.is_empty()
        {
            claims["https://purl.imsglobal.org/spec/lti/claim/custom"] = json!(created.custom);
        }
        let has_created_line_item = created.is_some_and(|link| link.score_maximum.is_some());
        if launch.line_item || has_created_line_item {
            claims["https://purl.imsglobal.org/spec/lti-ags/claim/endpoint"] = json!({
                "scope": [SCORE_SCOPE],
                "lineitem": self.line_item_url(&launch.link).as_str(),
            });
        }
        claims
    }

    /// The claims of the deep linking request `request` (Deep Linking 2.0,
    /// section 4.4), whose `data` the response must return.
    fn deep_linking_claims(&self, request: &DeepLinkingRequest, nonce: &str) -> Value {
        let data = random_hex();
        lock(&self.deep_linking_data).insert(data.clone());
        let mut claims = self.common_claims(&request.user, nonce, "LtiDeepLinkingRequest");
        claims["https://purl.imsglobal.org/spec/lti/claim/roles"] = json!([request.role.uri()]);
        claims["https://purl.imsglobal.org/spec/lti-dl/claim/deep_linking_settings"] = json!({
            "deep_link_return_url": self.url("deep-linking/return").as_str(),
            "accept_types": [if request.files_only { "file" } else { "ltiResourceLink" }],
            "accept_presentation_document_targets": ["iframe", "window"],
            "accept_multiple": false,
            "accept_lineitem": true,
            "data": data,
        });
        claims
    }
}

/// `mutex`'s guard, whether or not a holder panicked: each critical section
/// leaves the learning platform's state whole.
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
