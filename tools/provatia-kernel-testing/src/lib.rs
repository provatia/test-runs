//! Helpers for the Rust tests against a running kernel: its base URL is
//! read from `PROVATIA_URL`, an API credential from `PROVATIA_CREDENTIAL`,
//! and the operator credential from `PROVATIA_OPERATOR_CREDENTIAL`, as
//! `docs/testing.md` describes.

pub mod documented;
pub mod recording;

use std::time::Duration;

use provatia_service_testing::http_client;
use reqwest::{Method, RequestBuilder, StatusCode, Url};
use serde_json::{Value, json};

/// The QTI identifier of the planets package's test.
const PLANETS_TEST: &str = "planets";

/// The idempotency key of the import of the planets package.
const PLANETS_IMPORT_KEY: &str = "provatia-kernel-testing-planets";

/// The scopes the credential in `PROVATIA_CREDENTIAL` needs.
const SCOPES: &str = "content:read, content:write, deliveries:read, deliveries:write, \
                      attempts:read, attempts:write, events:read, and results:read";

/// The base URL of the kernel under test.
///
/// # Panics
///
/// Panics if `PROVATIA_URL` is not set to a URL.
#[must_use]
pub fn kernel_url() -> Url {
    Url::parse(&variable(
        "PROVATIA_URL",
        "the base URL of a running kernel",
    ))
    .expect("PROVATIA_URL is a URL")
}

/// The API credential of the tenant the tests use.
///
/// # Panics
///
/// Panics if `PROVATIA_CREDENTIAL` is not set.
#[must_use]
pub fn credential() -> String {
    variable(
        "PROVATIA_CREDENTIAL",
        &format!("an API credential with the scopes {SCOPES}"),
    )
}

/// An API credential the operator issued to a tenant.
#[derive(Debug, Clone)]
pub struct IssuedCredential {
    /// The credential's identifier.
    pub id: String,
    /// The tenant it was issued to.
    pub tenant: String,
    /// The credential, its secret included.
    pub secret: String,
}

impl IssuedCredential {
    /// Issues an API credential with `scopes` to a tenant created for it on
    /// the database `main`, named `name`.
    ///
    /// # Panics
    ///
    /// Panics if the kernel cannot be reached or refuses a request.
    pub async fn for_new_tenant(name: &str, scopes: &[&str]) -> Self {
        let tenant = json(
            operate(Method::POST, &["v1", "tenants"])
                .json(&json!({ "name": name, "database": "main" })),
        )
        .await["id"]
            .as_str()
            .expect("the tenant's identifier")
            .to_owned();
        Self::for_tenant(&tenant, scopes).await
    }

    /// Issues an API credential with `scopes` to `tenant`, whether or not
    /// another starts attempts already.
    ///
    /// # Panics
    ///
    /// Panics if the kernel cannot be reached or refuses the request.
    pub async fn for_tenant(tenant: &str, scopes: &[&str]) -> Self {
        let issued = json(
            operate(Method::POST, &["v1", "tenants", tenant, "credentials"])
                .json(&json!({ "scopes": scopes, "even_if_another_starts_attempts": true })),
        )
        .await;
        let field = |name: &str| {
            issued[name]
                .as_str()
                .unwrap_or_else(|| panic!("the credential's {name}"))
                .to_owned()
        };
        Self {
            id: field("id"),
            tenant: tenant.to_owned(),
            secret: field("secret"),
        }
    }

    /// Revokes the credential.
    ///
    /// # Panics
    ///
    /// Panics if the kernel cannot be reached or refuses the request.
    pub async fn revoke(&self) {
        json(operate(
            Method::POST,
            &[
                "v1",
                "tenants",
                &self.tenant,
                "credentials",
                &self.id,
                "revocation",
            ],
        ))
        .await;
    }
}

/// Suspends `tenant` as the operator does, whose requests the kernel refuses
/// from then on until [`reinstate`].
///
/// # Panics
///
/// Panics if the kernel cannot be reached or refuses the request.
pub async fn suspend(tenant: &str) {
    json(operate(
        Method::POST,
        &["v1", "tenants", tenant, "suspension"],
    ))
    .await;
}

/// Reinstates `tenant`, whose requests the kernel serves again.
///
/// # Panics
///
/// Panics if the kernel cannot be reached or refuses the request.
pub async fn reinstate(tenant: &str) {
    json(operate(
        Method::POST,
        &["v1", "tenants", tenant, "reinstatement"],
    ))
    .await;
}

/// The identifier of the planets test the tenant holds, importing the planets
/// package when it holds none. The import carries one idempotency key, so
/// that tests of one run importing it at once store one version.
///
/// # Panics
///
/// Panics if the kernel cannot be reached or refuses a request.
pub async fn planets_test() -> String {
    match held_planets_test().await {
        Some(test) => test,
        None => import_planets(&credential()).await,
    }
}

/// Delivers the latest version of the planets test, importing the planets
/// package when the tenant does not hold it, and returns the delivery's
/// identifier.
///
/// # Panics
///
/// Panics if the kernel cannot be reached or refuses a request.
pub async fn deliver_planets() -> String {
    deliver(&credential(), &planets_test().await).await
}

/// As [`deliver_planets`], in the tenant of the API credential `credential`,
/// which does not hold the planets test yet.
///
/// # Panics
///
/// Panics if the kernel cannot be reached or refuses a request.
pub async fn deliver_planets_in(credential: &str) -> String {
    deliver(credential, &import_planets(credential).await).await
}

/// Rescores `delivery`, a delivery of the planets test, with a new version of
/// the test's item `I1` whose correct response is `correct` in the place of
/// `ChoiceB`, stored at the item's path in the root of the planets test's
/// latest version.
///
/// # Panics
///
/// Panics if the kernel cannot be reached or refuses a request.
pub async fn rescore_planets(delivery: &str, correct: &str) {
    let delivered = json(manage(Method::GET, &["v1", "deliveries", delivery])).await;
    let test_id = delivered["test"].as_str().expect("the delivery's test");
    let test = json(manage(Method::GET, &["v1", "content", test_id])).await;
    let item = test["items"]
        .as_array()
        .expect("the test's pinned items")
        .iter()
        .find(|pinned| pinned["reference"] == "I1")
        .and_then(|pinned| pinned["item"].as_str())
        .expect("the test pins an item for I1");
    let root = test["root"].as_str().expect("the test's root");
    let document = String::from_utf8(provatia_service_testing::content::file("items/item-1.xml"))
        .expect("the item is UTF-8")
        .replace(
            "<qti-value>ChoiceB</qti-value>",
            &format!("<qti-value>{correct}</qti-value>"),
        );
    let version = json(
        manage(Method::POST, &["v1", "content", item, "versions"])
            .query(&[("root", root), ("path", "items/item-1.xml")])
            .header("content-type", "application/xml")
            .body(document),
    )
    .await["version"]
        .clone();
    json(
        manage(Method::POST, &["v1", "deliveries", delivery, "rescoring"])
            .json(&json!({ "item": item, "version": version })),
    )
    .await;
}

/// Waits until a rescoring has revised the result of `attempt`.
///
/// # Panics
///
/// Panics if the kernel cannot be reached or refuses a request, or has not
/// revised the result within 30 seconds.
pub async fn wait_for_revision(attempt: &str) {
    let segments = ["v1", "attempts", attempt, "result"];
    for _ in 0..300 {
        if json(manage(Method::GET, &segments)).await["revision"] != 1 {
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("the result of {attempt} is not revised");
}

/// Sends a candidate request for the path `segments`, with `body` as JSON
/// when given, authenticated with the candidate session token `token`, and
/// returns the JSON answer, or `Null` for an answer without content.
///
/// # Panics
///
/// Panics if the kernel cannot be reached or refuses the request.
pub async fn send_as_candidate(
    token: &str,
    method: Method,
    segments: &[&str],
    body: Option<Value>,
) -> Value {
    let mut request = candidate_request(token, method, segments);
    if let Some(body) = body {
        request = request.json(&body);
    }
    let response = request
        .send()
        .await
        .expect("a response from the kernel")
        .error_for_status()
        .expect("a request the kernel accepts");
    if response.status() == StatusCode::NO_CONTENT {
        return Value::Null;
    }
    response.json().await.expect("a JSON answer")
}

/// The view of the item `key` of the attempt `attempt`, in a test part
/// navigated in nonlinear mode, once its candidate, who holds the
/// candidate session token `token`, has moved there.
///
/// # Panics
///
/// Panics if the kernel cannot be reached or refuses a request.
pub async fn move_to_item(token: &str, attempt: &str, key: &str) -> Value {
    let item = ["v1", "attempts", attempt, "item"];
    let current = send_as_candidate(token, Method::GET, &item, None).await;
    if current["item"] != key {
        send_as_candidate(
            token,
            Method::POST,
            &["v1", "attempts", attempt, "moves"],
            Some(json!({
                "save": format!("move-{}", current["version"]), "from": current["item"], "move": "item", "item": key,
            })),
        )
        .await;
    }
    send_as_candidate(token, Method::GET, &item, None).await
}

/// Uploads `content`, a file named `name` of the media type `media_type`,
/// as the response `response` of the item `key` of the attempt `attempt`,
/// whose session is at `revision`, as its candidate, who holds the
/// candidate session token `token`, does; returns the kernel's answer.
///
/// # Panics
///
/// Panics if the kernel cannot be reached or refuses the request.
pub async fn upload_as_candidate(
    token: &str,
    attempt: &str,
    (key, revision, response): (&str, &Value, &str),
    (name, media_type, content): (&str, &str, Vec<u8>),
) -> Value {
    let save = format!("{key}-{name}");
    candidate_request(
        token,
        Method::POST,
        &["v1", "attempts", attempt, "items", key, "files"],
    )
    .query(&[("response", response), ("save", &save), ("name", name)])
    .query(&[("revision", revision)])
    .header("content-type", media_type)
    .body(content)
    .send()
    .await
    .expect("a response from the kernel")
    .error_for_status()
    .expect("an upload the kernel accepts")
    .json()
    .await
    .expect("a JSON answer")
}

/// The status and the JSON body the kernel answers a candidate's `POST` of
/// the path `segments` with, with `body` as JSON when given, authenticated
/// with the candidate session token `token`, as a test of a refusal reads
/// them.
///
/// # Panics
///
/// Panics if the kernel cannot be reached or answers without JSON.
pub async fn post_as_candidate(
    token: &str,
    segments: &[&str],
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut request = candidate_request(token, Method::POST, segments);
    if let Some(body) = body {
        request = request.json(&body);
    }
    let response = request.send().await.expect("a response from the kernel");
    let status = response.status();
    (status, response.json().await.expect("a JSON answer"))
}

/// The status the kernel answers a candidate's `GET` of the path
/// `segments` with, authenticated with the candidate session token
/// `token`, as a test of a refusal reads it.
///
/// # Panics
///
/// Panics if the kernel cannot be reached.
pub async fn candidate_status(token: &str, segments: &[&str]) -> StatusCode {
    candidate_request(token, Method::GET, segments)
        .send()
        .await
        .expect("a response from the kernel")
        .status()
}

/// A candidate's request of the path `segments` with `method`,
/// authenticated with the candidate session token `token`.
pub fn candidate_request(token: &str, method: Method, segments: &[&str]) -> RequestBuilder {
    http_client()
        .request(method, kernel_endpoint(segments))
        .bearer_auth(token)
}

/// The value of the environment variable `name`, which holds `purpose`.
fn variable(name: &str, purpose: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("set {name} to {purpose}"))
}

/// The URL of the path `segments` under the kernel's base URL, each segment
/// percent-encoded as one.
///
/// # Panics
///
/// Panics if `PROVATIA_URL` is not set to an `http://` or `https://` URL.
fn kernel_endpoint(segments: &[&str]) -> Url {
    let mut url = kernel_url();
    url.path_segments_mut()
        .expect("PROVATIA_URL is an http:// or https:// URL")
        .pop_if_empty()
        .extend(segments);
    url
}

/// The identifier of the planets test the tenant holds, if it holds one.
async fn held_planets_test() -> Option<String> {
    let request = manage(Method::GET, &["v1", "content"])
        .query(&[("kind", "test"), ("qti_identifier", PLANETS_TEST)]);
    json(request).await["data"][0]["id"]
        .as_str()
        .map(str::to_owned)
}

/// Imports the planets package into the tenant of the API credential
/// `credential`, and returns its test's identifier.
async fn import_planets(credential: &str) -> String {
    let request = manage_with(credential, Method::POST, &["v1", "packages"])
        .header("content-type", "application/zip")
        .header("idempotency-key", PLANETS_IMPORT_KEY)
        .body(provatia_service_testing::content::archive(
            &provatia_service_testing::content::files(),
        ));
    json(request).await["tests"][0]["id"]
        .as_str()
        .expect("the package's test")
        .to_owned()
}

/// Delivers the latest version of `test` in the tenant of the API credential
/// `credential`, and returns the delivery's identifier.
///
/// # Panics
///
/// Panics if the kernel cannot be reached or refuses a request.
pub async fn deliver(credential: &str, test: &str) -> String {
    let read = manage_with(credential, Method::GET, &["v1", "content", test]);
    let version = json(read).await["version"].clone();
    let delivery = json(
        manage_with(credential, Method::POST, &["v1", "deliveries"])
            .json(&json!({ "test": test, "test_version": version })),
    )
    .await;
    delivery["id"].as_str().expect("an identifier").to_owned()
}

/// A management request for the path `segments`, authenticated with the
/// API credential of `PROVATIA_CREDENTIAL`.
fn manage(method: Method, segments: &[&str]) -> RequestBuilder {
    manage_with(&credential(), method, segments)
}

/// A management request for the path `segments`, authenticated with the
/// API credential `credential`.
fn manage_with(credential: &str, method: Method, segments: &[&str]) -> RequestBuilder {
    http_client()
        .request(method, kernel_endpoint(segments))
        .bearer_auth(credential)
}

/// The kernel's operator credential, which creates tenants and issues
/// their API credentials.
fn operator_credential() -> String {
    variable(
        "PROVATIA_OPERATOR_CREDENTIAL",
        "the operator credential of the kernel at PROVATIA_URL",
    )
}

/// An operator's request for the path `segments`, authenticated with the
/// operator credential.
fn operate(method: Method, segments: &[&str]) -> RequestBuilder {
    http_client()
        .request(method, kernel_endpoint(segments))
        .bearer_auth(operator_credential())
}

/// The JSON answer to `request`.
async fn json(request: RequestBuilder) -> Value {
    request
        .send()
        .await
        .expect("a response from the kernel")
        .error_for_status()
        .expect("a request the kernel accepts")
        .json()
        .await
        .expect("a JSON answer")
}
