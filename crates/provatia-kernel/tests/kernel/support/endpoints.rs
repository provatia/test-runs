//! Every endpoint the description lists, called against the conventions of
//! `specs/services/api-conventions`: its kind of credential, its versioned
//! path, its typed identifiers, its problem documents, the limits of its
//! body, and the pages of its list, as the test of the conventions and the
//! scan of the event log call them.

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};

use provatia_service_testing::content::{archive, files};
use reqwest::{Method, RequestBuilder, StatusCode, Url};
use serde_json::{Value, json};
use sqlx::PgPool;

use super::documents::{self, IMAGE, item, item_ref, section};
use super::operations::{Body, EVERY_SCOPE, Kind, OPERATIONS};
use super::{
    Api, CANDIDATE, CONFIGURED_OPERATOR_CREDENTIAL, Checked, OperatorClient, TenantClient,
    image_source,
};

/// A secret a request may carry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Secret {
    ApiCredential,
    CandidateSessionToken,
    OperatorCredential,
}

impl Secret {
    /// The secret an operation of `kind` takes, or `None` for an open one.
    fn of(kind: Kind) -> Option<Self> {
        match kind {
            Kind::Management(_) | Kind::Credential => Some(Self::ApiCredential),
            Kind::Candidate => Some(Self::CandidateSessionToken),
            Kind::Operator => Some(Self::OperatorCredential),
            Kind::Open => None,
        }
    }
}

/// The longest JSON body or QTI document, 2 MiB (`specs/kernel/api-
/// conventions` "Request size").
const MAX_BODY_BYTES: usize = 2 * 1024 * 1024;
/// The deepest nesting of a JSON body's arrays and objects
/// (`specs/services/api-conventions` "JSON nesting").
const MAX_NESTING: usize = 32;
/// The most values of a JSON body, those of its arrays and objects included
/// (`specs/services/api-conventions` "JSON nesting").
const MAX_VALUES: usize = 30_000;
/// The most results on a page (`specs/services/api-conventions` "Page
/// size").
const MAX_LIMIT: usize = 100;
/// The QTI identifier of the item of [`root_with_an_item`], which no other
/// content holds.
pub(crate) const ROOT_ITEM_QTI_IDENTIFIER: &str = "moons-of-mars";

/// An operation of the description.
pub(crate) struct Operation {
    pub(crate) method: Method,
    /// Its path template, such as `/v1/content/{content}`.
    pub(crate) path: String,
    /// The prefixes that each of its path parameters that is an identifier
    /// may have, by the parameter's name, read from its schema's pattern.
    identifiers: BTreeMap<String, Vec<String>>,
    /// Its query parameters, by name.
    query: BTreeSet<String>,
    /// The media types of its request body.
    body: BTreeSet<String>,
    /// Whether it takes an idempotency key.
    takes_key: bool,
}

/// The installation the endpoints are called on, and what a call needs of
/// it: a credential of every scope, a candidate session token, the
/// operator credential, and a resource of each kind a path names.
struct Setup {
    api: Api,
    client: TenantClient,
    operator: OperatorClient,
    credential: String,
    token: String,
    /// The identifier of a resource of each type, by its prefix.
    resources: BTreeMap<&'static str, String>,
    /// The test that presents the item of `resources`.
    of_item: String,
    /// The grant, root, and path of an asset URL.
    asset: (String, String, String),
    /// How many resources [`Setup::add`] has added, which numbers the next.
    added: Cell<usize>,
}

impl Setup {
    /// The value of `secret`.
    fn secret(&self, secret: Secret) -> &str {
        match secret {
            Secret::ApiCredential => &self.credential,
            Secret::CandidateSessionToken => &self.token,
            Secret::OperatorCredential => CONFIGURED_OPERATOR_CREDENTIAL,
        }
    }

    /// `operation`'s path with each parameter named by its value: a
    /// resource of the parameter's type, or `replaced` for the parameter it
    /// names.
    fn path(&self, operation: &Operation, replaced: Option<(&str, &str)>) -> String {
        operation
            .path
            .split('/')
            .map(|segment| {
                let Some(name) = segment
                    .strip_prefix('{')
                    .and_then(|rest| rest.strip_suffix('}'))
                else {
                    return segment.to_owned();
                };
                if let Some((_, value)) = replaced.filter(|(replaced, _)| *replaced == name) {
                    return value.to_owned();
                }
                if let Some(prefixes) = operation.identifiers.get(name) {
                    let prefix = prefixes[0].as_str();
                    return self
                        .resources
                        .get(prefix)
                        .cloned()
                        .unwrap_or_else(|| format!("{prefix}_01m92px12tetsrnqd61a3davm3"));
                }
                match name {
                    "item_key" => "I1".to_owned(),
                    "version" | "revision" => "1".to_owned(),
                    "grant" => self.asset.0.clone(),
                    "root" => self.asset.1.clone(),
                    "path" => self.asset.2.clone(),
                    _ => panic!("{name} is a parameter the test has no value for"),
                }
            })
            .collect::<Vec<_>>()
            .join("/")
    }

    /// Adds one resource to what the list endpoint `list` lists: for the
    /// event log, a delivery, whose creation is an event; for the topics, an
    /// item that has a new one; for an attempt's
    /// activity trail, a save of a response by the attempt's candidate; for
    /// a delivery's results, an attempt started and terminated.
    async fn add(&self, list: &str) {
        let number = self.added.get();
        self.added.set(number + 1);
        let added = match list {
            "list_content" => self.add_item(number).await,
            "list_content_references" => {
                let name = format!("added-{number}");
                self.client
                    .create_content(
                        &self.resources["rot"],
                        &format!("added/{number}.xml"),
                        &section(&name, "Added", &item_ref("M1", "../items/moons.xml")),
                        None,
                    )
                    .await
            }
            "list_topics" => {
                let item = self.add_item(number).await.created_id();
                self.client
                    .merge_patch(
                        &format!("/v1/content/{item}"),
                        &json!({ "topic": format!("Topic {number}") }),
                    )
                    .await
            }
            "list_deliveries" | "list_events" => self.deliver(&self.resources["tst"]).await,
            "list_item_deliveries" => self.deliver(&self.of_item).await,
            "list_attempts" => {
                self.client
                    .post_attempt(
                        &self.resources["dlv"],
                        &format!("candidate-{number:04}"),
                        None,
                    )
                    .await
            }
            "get_attempt_trail" => self.save_response(number).await,
            "list_results" => {
                let started = self
                    .client
                    .post_attempt(
                        &self.resources["dlv"],
                        &format!("candidate-r{number:04}"),
                        None,
                    )
                    .await;
                let attempt = started.json()["attempt"]["id"].clone();
                let attempt = attempt.as_str().expect("the attempt has an identifier");
                self.client
                    .send(
                        self.client
                            .request(Method::POST, &format!("/v1/attempts/{attempt}/termination")),
                    )
                    .await
            }
            "list_tenants" => {
                self.operator
                    .post_json(
                        "/v1/tenants",
                        &json!({ "name": format!("Tenant {number}"), "database": "main" }),
                        None,
                    )
                    .await
            }
            "list_credentials" => {
                self.operator
                    .post_json(
                        &format!("/v1/tenants/{}/credentials", self.resources["ten"]),
                        &json!({ "scopes": ["content:read"] }),
                        None,
                    )
                    .await
            }
            _ => panic!("{list} is a list the test adds nothing to"),
        };
        assert!(added.status.is_success(), "{list}: {}", added.text());
    }

    /// Creates a delivery of `test`.
    async fn deliver(&self, test: &str) -> Checked {
        let delivery = json!({ "test": test, "test_version": 1 });
        self.client
            .post_json("/v1/deliveries", &delivery, None)
            .await
    }

    /// Creates an item, the `number`th resource added.
    async fn add_item(&self, number: usize) -> Checked {
        self.client
            .create_content(
                &self.resources["rot"],
                &format!("added/{number}.xml"),
                &item(&format!("added-{number}"), "Added", None),
                None,
            )
            .await
    }

    /// Saves a response of the candidate of the attempt, the `number`th
    /// saved, which the attempt's activity trail records.
    async fn save_response(&self, number: usize) -> Checked {
        let attempt = &self.resources["att"];
        let current = self
            .api
            .send(
                self.api
                    .get(&format!("/v1/attempts/{attempt}/item"), &self.token),
            )
            .await
            .json()["revision"]
            .clone();
        let choice = if number.is_multiple_of(2) {
            "ChoiceA"
        } else {
            "ChoiceB"
        };
        self.api
            .send(
                self.api
                    .request(
                        Method::POST,
                        &format!("/v1/attempts/{attempt}/items/I1/responses"),
                    )
                    .bearer_auth(&self.token)
                    .json(&json!({
                        "save": format!("save-{number:04}"),
                        "revision": current,
                        "responses": { "RESPONSE": { "base": { "identifier": choice } } },
                    })),
            )
            .await
    }

    /// A request of `operation` to `path`, with `secret` when given.
    fn request(&self, operation: &Operation, path: &str, secret: Option<Secret>) -> RequestBuilder {
        let request = self.api.request(operation.method.clone(), path);
        match secret {
            Some(secret) => request.bearer_auth(self.secret(secret)),
            None => request,
        }
    }
}

/// Each operation of `description`, by its `operationId`.
pub(crate) fn operations(description: &Value) -> BTreeMap<String, Operation> {
    let mut operations = BTreeMap::new();
    for (path, item) in description["paths"]
        .as_object()
        .expect("the description has paths")
    {
        for (method, operation) in item.as_object().expect("a path item is an object") {
            let identifiers = operation["parameters"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|parameter| parameter["in"] == "path")
                .filter_map(|parameter| {
                    let schema = match parameter["schema"]["$ref"].as_str() {
                        Some(reference) => description
                            .pointer(reference.strip_prefix('#')?)
                            .expect("a reference names a schema of the description"),
                        None => &parameter["schema"],
                    };
                    let pattern = schema["pattern"].as_str()?;
                    let (prefixes, _) = pattern.strip_prefix('^')?.split_once('_')?;
                    let prefixes = prefixes.trim_matches(['(', ')']).split('|');
                    Some((
                        parameter["name"].as_str()?.to_owned(),
                        prefixes.map(str::to_owned).collect(),
                    ))
                })
                .collect();
            let query = operation["parameters"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|parameter| parameter["in"] == "query")
                .filter_map(|parameter| parameter["name"].as_str())
                .map(str::to_owned)
                .collect();
            let body = operation["requestBody"]["content"]
                .as_object()
                .map_or_else(BTreeSet::new, |content| content.keys().cloned().collect());
            let takes_key = operation["parameters"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|parameter| parameter["name"] == "Idempotency-Key");
            operations.insert(
                operation["operationId"]
                    .as_str()
                    .expect("an operation has an operationId")
                    .to_owned(),
                Operation {
                    method: Method::from_bytes(method.to_ascii_uppercase().as_bytes())
                        .expect("a method"),
                    path: path.clone(),
                    identifiers,
                    query,
                    body,
                    takes_key,
                },
            );
        }
    }
    operations
}

/// The installation of the calls: a tenant holding the planets test, a
/// delivery of it, an attempt, and a root holding an item and a test of it.
async fn set_up(url: &Url) -> Setup {
    let operator = OperatorClient::new(url).await;
    let tenant = operator.create_tenant("Northfield", "main").await["id"]
        .as_str()
        .expect("the tenant has an identifier")
        .to_owned();
    let credential = operator.issue_credential(&tenant, &EVERY_SCOPE).await;
    let client = TenantClient::new(url, credential.clone()).await;
    let (import, delivery) = client.deliver_planets().await;
    let test = import["tests"][0]["id"]
        .as_str()
        .expect("a test")
        .to_owned();
    let (attempt, token) = client.start_attempt(&delivery, CANDIDATE).await;
    let view = client
        .api
        .send(
            client
                .api
                .get(&format!("/v1/attempts/{attempt}/item"), &token),
        )
        .await
        .json();
    let asset = image_source(view["markup"].as_str().expect("the view holds markup")).to_owned();
    let segments: Vec<&str> = asset.split('/').collect();
    let [_, "v1", "assets", grant, asset_root, path @ ..] = segments.as_slice() else {
        panic!("an asset URL is /v1/assets/<grant>/<root>/<path>: {asset}")
    };

    let (root, item) = root_with_an_item(&client).await;
    let of_item = documents::test("of-item", &item_ref("M1", "items/moons.xml"));
    let of_item = client
        .create_content(&root, "test.xml", &of_item, None)
        .await
        .created_id();
    let credentials = operator
        .get(&format!("/v1/tenants/{tenant}/credentials"))
        .await
        .json();
    let resources = BTreeMap::from([
        ("ten", tenant),
        (
            "crd",
            credentials["data"][0]["id"]
                .as_str()
                .expect("a credential")
                .to_owned(),
        ),
        ("rot", root),
        ("itm", item),
        ("tst", test),
        ("dlv", delivery),
        ("att", attempt),
    ]);
    Setup {
        api: Api::new(url).await,
        client,
        operator,
        credential,
        token,
        resources,
        of_item,
        asset: (
            (*grant).to_owned(),
            (*asset_root).to_owned(),
            path.join("/"),
        ),
        added: Cell::new(0),
    }
}

/// Adds more tenants, API credentials, items, deliveries, attempts, saved
/// responses, and results than a page holds; the event log records each
/// delivery and attempt created.
async fn fill_lists(setup: &Setup) {
    for list in [
        "list_content",
        "list_content_references",
        "list_topics",
        "list_deliveries",
        "list_item_deliveries",
        "list_attempts",
        "get_attempt_trail",
        "list_results",
        "list_tenants",
        "list_credentials",
    ] {
        for _ in 0..=MAX_LIMIT {
            setup.add(list).await;
        }
    }
}

/// The identifiers of a new root of `client`'s tenant that holds an image,
/// and of the item in it, whose QTI identifier is
/// [`ROOT_ITEM_QTI_IDENTIFIER`].
pub(crate) async fn root_with_an_item(client: &TenantClient) -> (String, String) {
    let root = client.create_root().await;
    let image = client
        .upload(
            &root,
            IMAGE,
            "image/png",
            &provatia_service_testing::content::file(IMAGE),
            None,
        )
        .await;
    assert_eq!(image.status, StatusCode::CREATED);
    let item = item(ROOT_ITEM_QTI_IDENTIFIER, "Moons", None);
    let item = client
        .create_content(&root, "items/moons.xml", &item, None)
        .await
        .created_id();
    (root, item)
}

/// Fails unless `response` is a problem document with `status` and `code`,
/// listing at most [`MAX_LIMIT`] entries in `errors`.
fn assert_problem(response: &Checked, status: StatusCode, code: &str, context: &str) {
    assert_eq!(
        (response.status, response.content_type(), response.code()),
        (status, "application/problem+json", json!(code)),
        "{context}: {}",
        response.text()
    );
    let problem = response.json();
    assert_eq!(problem["status"], status.as_u16(), "{context}");
    let listed = problem["errors"].as_array().map_or(0, Vec::len);
    assert!(listed <= MAX_LIMIT, "{context} lists {listed} problems");
}

/// The resources of each page of the list endpoint `list` at `path`, read
/// `limit` at a time by following its cursor, or the event log's position,
/// to the end; after the first page, one resource is added to the list
/// when `adding` holds.
async fn pages(
    setup: &Setup,
    (list, operation): (&str, &Operation),
    (path, secret): (&str, Option<Secret>),
    limit: usize,
    adding: bool,
) -> Vec<Vec<Value>> {
    let events = operation.path == "/v1/events";
    let mut pages = Vec::new();
    let mut next: Option<String> = None;
    loop {
        let mut query = vec![("limit", limit.to_string())];
        if let Some(next) = next.take() {
            query.push((if events { "after" } else { "cursor" }, next));
        }
        let page = setup
            .api
            .send(setup.request(operation, path, secret).query(&query))
            .await;
        assert_eq!(page.status, StatusCode::OK, "{path}: {}", page.text());
        let page = page.json();
        let data = page["data"].as_array().expect("a page has data").clone();
        if events && data.is_empty() {
            return pages;
        }
        next = page[if events { "position" } else { "next_cursor" }]
            .as_str()
            .map(str::to_owned);
        pages.push(data);
        if adding && pages.len() == 1 {
            setup.add(list).await;
        }
        if next.is_none() {
            return pages;
        }
    }
}

/// What identifies a resource of a list: its identifier, its place in an
/// activity trail or the event log, or the topic or the delivery it is.
fn key(resource: &Value) -> String {
    ["id", "sequence", "position", "topic", "delivery"]
        .into_iter()
        .find_map(|member| resource.get(member))
        .unwrap_or_else(|| panic!("a listed resource is identified: {resource}"))
        .to_string()
}

/// An endpoint being checked: its name, its operation, the secret it takes,
/// and its path with each parameter named.
struct Endpoint<'a> {
    name: &'a str,
    operation: &'a Operation,
    secret: Option<Secret>,
    path: String,
}

/// Kinds of endpoint: the endpoint refuses the secret of each other kind.
async fn check_credentials(setup: &Setup, endpoint: &Endpoint<'_>) {
    let Some(own) = endpoint.secret else {
        return;
    };
    for other in [
        Secret::ApiCredential,
        Secret::CandidateSessionToken,
        Secret::OperatorCredential,
    ] {
        if other == own {
            continue;
        }
        let refused = setup
            .api
            .send(setup.request(endpoint.operation, &endpoint.path, Some(other)))
            .await;
        assert_problem(
            &refused,
            StatusCode::UNAUTHORIZED,
            "unauthenticated",
            &format!("{} with the {other:?}", endpoint.name),
        );
    }
}

/// Versioned paths: the endpoint's path without `/v1` names no endpoint.
async fn check_versioned_path(setup: &Setup, endpoint: &Endpoint<'_>) {
    let unversioned = endpoint
        .path
        .strip_prefix("/v1")
        .expect("every endpoint is under /v1");
    let response = setup
        .api
        .send(setup.request(endpoint.operation, unversioned, endpoint.secret))
        .await;
    assert_problem(&response, StatusCode::NOT_FOUND, "not_found", unversioned);
}

/// Typed identifiers: an identifier of another type in the endpoint's path
/// is not found, with the type expected stated.
async fn check_typed_identifiers(setup: &Setup, endpoint: &Endpoint<'_>) {
    for (parameter, prefixes) in &endpoint.operation.identifiers {
        let last = prefixes.last().expect("an identifier has a prefix");
        let other = if last == "att" { "dlv" } else { "att" };
        let wrong = format!("{other}_01m92px12tetsrnqd61a3davm3");
        let path = setup.path(endpoint.operation, Some((parameter, &wrong)));
        let response = setup
            .api
            .send(setup.request(endpoint.operation, &path, endpoint.secret))
            .await;
        let context = format!("{} with {wrong} as {parameter}", endpoint.name);
        assert_problem(&response, StatusCode::NOT_FOUND, "not_found", &context);
        let detail = response.json()["detail"].clone();
        assert!(
            detail.as_str().is_some_and(|detail| {
                detail.starts_with("expected the identifier of")
                    && detail.ends_with(&format!("{last}_"))
            }),
            "{context} states the type expected: {detail}"
        );
    }
}

/// Undecodable path: a parameter that is not UTF-8 once it is decoded is
/// malformed.
async fn check_undecodable_path(setup: &Setup, endpoint: &Endpoint<'_>) {
    let template = &endpoint.operation.path;
    let Some((_, rest)) = template.split_once('{') else {
        return;
    };
    let (parameter, _) = rest.split_once('}').expect("a parameter ends");
    let path = setup.path(endpoint.operation, Some((parameter, "%FF")));
    let response = setup
        .api
        .send(setup.request(endpoint.operation, &path, endpoint.secret))
        .await;
    assert_problem(
        &response,
        StatusCode::BAD_REQUEST,
        "malformed_request",
        endpoint.name,
    );
}

/// Undecodable query: a parameter given twice is malformed.
async fn check_undecodable_query(setup: &Setup, endpoint: &Endpoint<'_>) {
    let Some(parameter) = endpoint.operation.query.first() else {
        return;
    };
    let path = format!("{}?{parameter}=1&{parameter}=2", endpoint.path);
    let response = setup
        .api
        .send(setup.request(endpoint.operation, &path, endpoint.secret))
        .await;
    assert_problem(
        &response,
        StatusCode::BAD_REQUEST,
        "malformed_request",
        &path,
    );
}

/// Parameter an endpoint does not take: it is refused, naming it, but by the
/// endpoint of an asset, to which a stylesheet may refer with a query.
async fn check_unknown_parameter(setup: &Setup, endpoint: &Endpoint<'_>) {
    if endpoint.name == "get_asset" {
        return;
    }
    let path = format!("{}?titel=Mars", endpoint.path);
    let request = setup.request(endpoint.operation, &path, endpoint.secret);
    let response = setup.api.send(request).await;
    assert_problem(
        &response,
        StatusCode::UNPROCESSABLE_ENTITY,
        "invalid_request",
        endpoint.name,
    );
    assert_eq!(
        response.json()["errors"],
        json!([{ "field": "titel", "detail": "is not a parameter of this endpoint" }]),
        "{}",
        endpoint.name
    );
}

/// The path `endpoint` is sent `body` at: a document is placed at a path of
/// a root, which its query names.
fn target(setup: &Setup, endpoint: &Endpoint<'_>, body: Body) -> String {
    if body == Body::Document {
        format!(
            "{}?root={}&path=documents/large.xml",
            endpoint.path, setup.resources["rot"]
        )
    } else {
        endpoint.path.clone()
    }
}

/// Media type of a body: another than the endpoint takes is refused.
async fn check_media_type(setup: &Setup, endpoint: &Endpoint<'_>, body: Body) {
    if matches!(body, Body::Empty | Body::Binary(&["*/*"])) {
        return;
    }
    let response = setup
        .api
        .send(
            setup
                .request(
                    endpoint.operation,
                    &target(setup, endpoint, body),
                    endpoint.secret,
                )
                .header("content-type", "text/plain")
                .body("Mars"),
        )
        .await;
    assert_problem(
        &response,
        StatusCode::UNSUPPORTED_MEDIA_TYPE,
        "unsupported_media_type",
        endpoint.name,
    );
}

/// Request size and JSON nesting: a body longer than 2 MiB is refused as
/// too large, and a JSON body nested deeper than 32 levels as malformed.
async fn check_body_limits(setup: &Setup, endpoint: &Endpoint<'_>, body: Body, media_type: &str) {
    if !matches!(body, Body::Json | Body::MergePatch | Body::Document) {
        return;
    }
    let mut fields = format!(
        "Content-Type: {media_type}\r\nContent-Length: {}\r\n",
        3 * 1024 * 1024
    );
    if let Some(secret) = endpoint.secret.map(|secret| setup.secret(secret)) {
        fields = format!("Authorization: Bearer {secret}\r\n{fields}");
    }
    let target = target(setup, endpoint, body);
    let too_large = setup
        .api
        .send_raw(
            &endpoint.operation.method,
            &target,
            &fields,
            vec![b' '; MAX_BODY_BYTES + 1],
        )
        .await;
    assert_problem(
        &too_large,
        StatusCode::PAYLOAD_TOO_LARGE,
        "body_too_large",
        endpoint.name,
    );
    if body == Body::Document {
        return;
    }
    let nested = "[".repeat(MAX_NESTING + 1) + &"]".repeat(MAX_NESTING + 1);
    // The list itself is one of the values.
    let many = format!("[{}0]", "0,".repeat(MAX_VALUES - 1));
    for body in [nested, many] {
        let request = setup
            .request(endpoint.operation, &endpoint.path, endpoint.secret)
            .header("content-type", media_type)
            .body(body);
        assert_problem(
            &setup.api.send(request).await,
            StatusCode::BAD_REQUEST,
            "malformed_request",
            endpoint.name,
        );
    }
}

/// Null characters: a query parameter whose value holds U+0000 is refused,
/// naming it, and so is a JSON body with a string that does, naming the
/// member.
async fn check_null_characters(
    setup: &Setup,
    endpoint: &Endpoint<'_>,
    body: Body,
    media_type: &str,
) {
    let mut requests = Vec::new();
    if let Some(parameter) = endpoint.operation.query.first() {
        let path = format!("{}?{parameter}=Mars%00", endpoint.path);
        let request = setup.request(endpoint.operation, &path, endpoint.secret);
        requests.push((request, parameter.clone()));
    }
    if matches!(body, Body::Json | Body::MergePatch) {
        let request = setup
            .request(endpoint.operation, &endpoint.path, endpoint.secret)
            .header("content-type", media_type)
            .body(r#"{"names": ["Mars\u0000"]}"#);
        requests.push((request, "/names/0".to_owned()));
    }
    for (request, field) in requests {
        let response = setup.api.send(request).await;
        assert_problem(
            &response,
            StatusCode::UNPROCESSABLE_ENTITY,
            "invalid_request",
            endpoint.name,
        );
        assert_eq!(
            response.json()["errors"][0]["field"],
            field,
            "{}",
            endpoint.name
        );
    }
}

/// Page size and cursor pagination: a limit outside 1 to 100 is refused,
/// naming `limit`; a page holds 100 resources when no limit is given, and
/// says where the next begins; and iterated to the end while a resource is
/// added, the list returns each resource it held once.
async fn check_pages(setup: &Setup, endpoint: &Endpoint<'_>) {
    let (name, operation, secret, path) = (
        endpoint.name,
        endpoint.operation,
        endpoint.secret,
        endpoint.path.as_str(),
    );
    for limit in ["0", "101"] {
        let response = setup
            .api
            .send(
                setup
                    .request(operation, path, secret)
                    .query(&[("limit", limit)]),
            )
            .await;
        let context = format!("{name} with the limit {limit}");
        assert_problem(
            &response,
            StatusCode::UNPROCESSABLE_ENTITY,
            "invalid_request",
            &context,
        );
        assert_eq!(response.json()["errors"][0]["field"], "limit", "{context}");
    }
    let first = setup
        .api
        .send(setup.request(operation, path, secret))
        .await
        .json();
    assert_eq!(
        first["data"].as_array().map(Vec::len),
        Some(MAX_LIMIT),
        "{name}"
    );
    assert!(
        first["next_cursor"].is_string() || first["position"].is_string(),
        "{name}: the first page says where the next begins"
    );
    let before: Vec<String> = pages(setup, (name, operation), (path, secret), MAX_LIMIT, false)
        .await
        .iter()
        .flatten()
        .map(key)
        .collect();
    let during = pages(setup, (name, operation), (path, secret), 40, true).await;
    assert!(during.iter().all(|page| page.len() <= 40), "{name}");
    let during: Vec<String> = during.iter().flatten().map(key).collect();
    let distinct: BTreeSet<&String> = during.iter().collect();
    assert_eq!(
        distinct.len(),
        during.len(),
        "{name} returns no resource twice"
    );
    assert!(
        before.iter().all(|resource| distinct.contains(resource)),
        "{name} skips no resource"
    );
}

/// Calls every endpoint the description of the kernel at `url` lists,
/// asserting that each follows the conventions: its kind of credential, its
/// versioned path, its typed identifiers, its refusal of a parameter it does
/// not take, the limits of its body, its refusal of U+0000, and the pages of
/// its list.
pub(crate) async fn call_every_endpoint(url: &Url) {
    let setup = set_up(url).await;
    fill_lists(&setup).await;
    let operations = operations(setup.api.description());
    let table: BTreeMap<&str, _> = OPERATIONS
        .iter()
        .map(|operation| (operation.id, operation))
        .collect();
    for (name, operation) in &operations {
        let entry = table[name.as_str()];
        let described: Vec<&str> = operation.body.iter().map(String::as_str).collect();
        let expected: &[&str] = match entry.body {
            Body::Empty => &[],
            Body::Json => &["application/json"],
            Body::MergePatch => &["application/merge-patch+json"],
            Body::Document => &["application/xml"],
            Body::Binary(media_types) => media_types,
        };
        assert_eq!(
            described, expected,
            "{name} takes the body OPERATIONS gives"
        );
        let endpoint = Endpoint {
            name,
            operation,
            secret: Secret::of(entry.kind),
            path: setup.path(operation, None),
        };
        check_credentials(&setup, &endpoint).await;
        check_versioned_path(&setup, &endpoint).await;
        check_typed_identifiers(&setup, &endpoint).await;
        check_undecodable_path(&setup, &endpoint).await;
        check_undecodable_query(&setup, &endpoint).await;
        check_unknown_parameter(&setup, &endpoint).await;
        check_media_type(&setup, &endpoint, entry.body).await;
        check_body_limits(
            &setup,
            &endpoint,
            entry.body,
            expected.first().copied().unwrap_or_default(),
        )
        .await;
        check_null_characters(
            &setup,
            &endpoint,
            entry.body,
            expected.first().copied().unwrap_or_default(),
        )
        .await;
        if entry.list {
            check_pages(&setup, &endpoint).await;
        }
    }
}

/// Every endpoint of a kernel, ready to be asked in a state in which it can
/// serve none of them.
pub(crate) struct EveryEndpoint {
    setup: Setup,
    operations: BTreeMap<String, Operation>,
}

impl EveryEndpoint {
    /// The endpoints of the kernel at `url`.
    pub(crate) async fn new(url: &Url) -> Self {
        let setup = set_up(url).await;
        let operations = operations(setup.api.description());
        Self { setup, operations }
    }

    /// The tenant whose resources the requests name.
    pub(crate) fn tenant(&self) -> &str {
        &self.setup.resources["ten"]
    }

    /// The client of the operator.
    pub(crate) fn operator(&self) -> &OperatorClient {
        &self.setup.operator
    }

    /// Changes the delivery of the attempt the requests name by `change`.
    pub(crate) async fn change_delivery(&self, change: &Value) {
        let path = format!("/v1/deliveries/{}", self.setup.resources["dlv"]);
        let changed = self.setup.client.merge_patch(&path, change).await;
        assert_eq!(changed.status, StatusCode::OK, "{}", changed.text());
    }

    /// Asks each endpoint whose kind `asked` holds of, with the secret it
    /// takes, all at once, and fails unless each refuses with `status` and
    /// `code`.
    pub(crate) async fn all_refuse(
        &self,
        asked: impl Fn(&str, Kind) -> bool,
        status: StatusCode,
        code: &str,
    ) {
        let requests = OPERATIONS
            .iter()
            .filter(|operation| asked(operation.id, operation.kind))
            .map(|asked| async {
                let operation = &self.operations[asked.id];
                let path = self.setup.path(operation, None);
                let request = self.setup.request(operation, &path, Secret::of(asked.kind));
                // The operator's credential is checked without the database,
                // which a request that lacks a body or a month never reaches.
                let request = match asked.id {
                    "create_tenant" => {
                        request.json(&json!({ "name": "Northfield", "database": "main" }))
                    }
                    "issue_credential" => request.json(&json!({ "scopes": ["content:read"] })),
                    "get_tenant_usage" => request.query(&[("month", "2026-11")]),
                    _ => request,
                };
                (asked.id, self.setup.api.send(request).await)
            });
        for (name, response) in futures_util::future::join_all(requests).await {
            assert_problem(&response, status, code, name);
        }
    }

    /// Asks each endpoint that takes an idempotency key what it can serve,
    /// once with a key that is not one and once with the key of another
    /// request, and fails unless each is refused.
    pub(crate) async fn all_check_idempotency_keys(&self) {
        let used = "of-another-request";
        let root = self.setup.client.request(Method::POST, "/v1/roots");
        let root = root.header("idempotency-key", used);
        assert_eq!(
            self.setup.client.send(root).await.status,
            StatusCode::CREATED
        );
        let tenant = json!({ "name": "Southfield", "database": "main" });
        let tenant = self
            .setup
            .operator
            .post_json("/v1/tenants", &tenant, Some(used))
            .await;
        assert_eq!(tenant.status, StatusCode::CREATED);
        // The score of a result is supplied once its attempt is completed.
        let end = self.setup.path(&self.operations["end_attempt"], None);
        let end = self.setup.api.request(Method::POST, &end);
        let ended = self
            .setup
            .api
            .send(end.bearer_auth(&self.setup.token))
            .await;
        assert_eq!(ended.status, StatusCode::OK, "{}", ended.text());
        for (key, code) in [
            ("another request", "invalid_request"),
            (used, "idempotency_key_reused"),
        ] {
            for (name, operation) in &self.operations {
                if !operation.takes_key {
                    continue;
                }
                let kind = OPERATIONS
                    .iter()
                    .find(|listed| listed.id == name)
                    .expect("the operation is listed")
                    .kind;
                let path = self.setup.path(operation, None);
                let request = self
                    .served(name, self.setup.request(operation, &path, Secret::of(kind)))
                    .header("idempotency-key", key);
                assert_problem(
                    &self.setup.api.send(request).await,
                    StatusCode::UNPROCESSABLE_ENTITY,
                    code,
                    name,
                );
            }
        }
    }

    /// The operations that take an idempotency key, by name.
    pub(crate) fn taking_a_key(&self) -> Vec<String> {
        let taking = self.operations.iter();
        taking
            .filter(|(_, operation)| operation.takes_key)
            .map(|(name, _)| name.clone())
            .collect()
    }

    /// Asks the endpoint of the operation `name` twice with one idempotency
    /// key, and fails unless both are served, the second says nothing but
    /// what the first did, and it leaves no event.
    pub(crate) async fn acts_once(&self, database: &PgPool, name: &str) {
        let before = match name {
            "reinstate_tenant" => Some(("suspend_tenant", Secret::OperatorCredential)),
            "resume_attempt" => Some(("suspend_attempt", Secret::ApiCredential)),
            _ => None,
        };
        if let Some((before, secret)) = before {
            let operation = &self.operations[before];
            let path = self.setup.path(operation, None);
            let request = self.setup.request(operation, &path, Some(secret));
            let answer = self.setup.api.send(self.served(before, request)).await;
            assert_eq!(answer.status, StatusCode::OK, "{before}: {}", answer.text());
        }
        let kind = OPERATIONS
            .iter()
            .find(|listed| listed.id == name)
            .expect("the operation is listed")
            .kind;
        let operation = &self.operations[name];
        let path = self.setup.path(operation, None);
        // What the kernel does later, by itself, is no act of the request.
        let recorded = async || -> i64 {
            sqlx::query_scalar("SELECT count(*) FROM events WHERE actor <> 'kernel'")
                .fetch_one(database)
                .await
                .expect("the events are counted")
        };
        let ask = async || {
            let request = self.setup.request(operation, &path, Secret::of(kind));
            let request = self.served(name, request).header("idempotency-key", name);
            let answer = self.setup.api.send(request).await;
            assert!(answer.status.is_success(), "{name}: {}", answer.text());
            answer.json()
        };
        let first = ask().await;
        let acts = recorded().await;
        let second = ask().await;
        for (member, value) in second.as_object().expect("an object") {
            // A candidate session token is issued anew.
            let anew = ["token", "candidate_session_token"].contains(&member.as_str());
            let same = first.get(member) == Some(value);
            assert_ne!(same, anew, "{member} of {name}: {value}");
        }
        assert_eq!(recorded().await, acts, "{name} acts once");
    }

    /// `request` of the operation `name`, with a body and a query that it
    /// accepts.
    fn served(&self, name: &str, request: RequestBuilder) -> RequestBuilder {
        let placed = |request: RequestBuilder, path: &str| {
            let root = self.setup.resources["rot"].as_str();
            request.query(&[("root", root), ("path", path)])
        };
        let document = |request, identifier: &str| {
            placed(request, "new.xml")
                .header("content-type", "application/xml")
                .body(item(identifier, "New", None))
        };
        match name {
            "create_asset" => placed(request, "new.png")
                .header("content-type", "image/png")
                .body(provatia_service_testing::content::file(IMAGE)),
            "import_package" => request
                .header("content-type", "application/zip")
                .body(archive(&files())),
            // New content has a QTI identifier of its own, and a new version
            // that of the content.
            "create_content" => document(request, "new"),
            "create_content_version" => document(request, ROOT_ITEM_QTI_IDENTIFIER),
            _ => match self.members(name) {
                Value::Null => request,
                members => request.json(&members),
            },
        }
    }

    /// The members the operation `name` accepts, or null where it takes no
    /// body.
    fn members(&self, name: &str) -> Value {
        let resources = &self.setup.resources;
        match name {
            "create_root" => json!({ "items": [{ "item": resources["itm"] }] }),
            "create_tenant" => json!({ "name": "Northfield", "database": "main" }),
            "issue_credential" => json!({ "scopes": ["content:read"] }),
            "create_delivery" => json!({ "test": resources["tst"], "test_version": 1 }),
            "start_attempt" | "erase_candidate" => json!({ "candidate": "cand-other" }),
            "issue_candidate_session_token" | "suspend_attempt" => json!({}),
            "grant_time" => json!({ "unit": "test", "seconds": 60 }),
            "rescore_delivery" => json!({ "item": resources["itm"], "version": 1 }),
            "supply_external_scores" => {
                json!({ "scorer": "rina", "scores": [{ "outcome": "SCORE", "value": 1 }] })
            }
            _ => Value::Null,
        }
    }
}
