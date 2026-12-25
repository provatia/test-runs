//! A client of the test CAT engine, and the section its tests create.

use std::collections::BTreeMap;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use provatia_service_testing::http_client;
use provatia_test_cat_engine::{CLIENT_ID, CLIENT_SECRET, SectionSettings, TestCatEngine};
use reqwest::{Method, StatusCode, Url};
use serde_json::{Value, json};

/// The root path of the binding's endpoints, CAT 1.0 REST binding, section
/// 2.2.
const ROOT: &str = "ims/cat/v1p0";

/// A section of three items, scripted to answer with a stage of one item
/// and then a stage of two, reporting `THETA` with each Submit Results.
pub(crate) fn settings() -> SectionSettings {
    SectionSettings {
        pool: vec!["Q1".to_owned(), "Q2".to_owned(), "Q3".to_owned()],
        stages: vec![
            vec!["Q1".to_owned()],
            vec!["Q2".to_owned(), "Q3".to_owned()],
        ],
        outcomes: vec![json!({
            "identifier": "THETA",
            "cardinality": "single",
            "baseType": "float",
            "value": [{ "value": "0.4" }],
        })],
        item_outcomes: BTreeMap::new(),
        held: false,
    }
}

/// The HTTP Basic credentials of `id` and `secret`, each encoded as RFC
/// 6749, section 2.3.1, requires.
pub(crate) fn basic(id: &str, secret: &str) -> String {
    let encode = |part: &str| form_urlencoded::byte_serialize(part.as_bytes()).collect::<String>();
    format!(
        "Basic {}",
        BASE64.encode(format!("{}:{}", encode(id), encode(secret)))
    )
}

/// A client of the engine holding an access token.
pub(crate) struct Client {
    pub(crate) http: reqwest::Client,
    pub(crate) base: Url,
    pub(crate) token: String,
}

impl Client {
    /// A client that obtains an access token from `engine`.
    pub(crate) async fn of(engine: &TestCatEngine) -> Self {
        let http = http_client();
        let response = http
            .post(engine.token_url())
            .header("Authorization", basic(CLIENT_ID, CLIENT_SECRET))
            .header("Content-Type", "application/x-www-form-urlencoded")
            .body("grant_type=client_credentials&scope=https%3A%2F%2Fpurl.imsglobal.org%2Fcat%2Fv1p0%2Fscope%2Fapi")
            .send()
            .await
            .expect("the token endpoint answers");
        assert_eq!(response.status(), StatusCode::OK);
        let granted: Value = response.json().await.expect("a token response");
        assert_eq!(granted["token_type"], "bearer");
        Self {
            http,
            base: engine
                .url()
                .join(&format!("{ROOT}/"))
                .expect("the root joins"),
            token: granted["access_token"]
                .as_str()
                .expect("an access token")
                .to_owned(),
        }
    }

    /// Sends `method` to `path` under the binding's root, with `body` when
    /// it is given, and returns the status and the JSON body, or
    /// `Value::Null` for none.
    pub(crate) async fn send(
        &self,
        method: Method,
        path: &str,
        body: Option<Value>,
    ) -> (StatusCode, Value) {
        let mut request = self
            .http
            .request(method, self.base.join(path).expect("the path joins"))
            .bearer_auth(&self.token);
        if let Some(body) = body {
            request = request.json(&body);
        }
        let response = request.send().await.expect("the engine answers");
        let status = response.status();
        let text = response.text().await.expect("the body is read");
        (status, serde_json::from_str(&text).unwrap_or(Value::Null))
    }
}

/// The identifier the engine created a section with, for the settings
/// `settings`.
pub(crate) async fn create_section(client: &Client, settings: &SectionSettings) -> String {
    let (status, created) = client
        .send(
            Method::POST,
            "sections",
            Some(json!({ "sectionConfiguration": BASE64.encode(settings.to_json()) })),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    created["sectionIdentifier"]
        .as_str()
        .expect("a section identifier")
        .to_owned()
}

/// The session the engine creates in `section`, and its first state.
pub(crate) async fn create_session(client: &Client, section: &str) -> (String, Value) {
    let path = format!("sections/{section}/sessions");
    let (status, mut created) = client.send(Method::POST, &path, Some(json!({}))).await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    let session = created["sessionIdentifier"]
        .as_str()
        .expect("a session")
        .to_owned();
    (session, created["sessionState"].take())
}
