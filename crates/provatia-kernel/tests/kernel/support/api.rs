//! A client of the API that checks every response against the description
//! the kernel serves, as [`Description`] checks one.

use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::time::Duration;

use provatia_service_testing::{
    CONNECT_TIMEOUT, Description, Exchange, TOTAL_TIMEOUT, http_client_builder,
};
use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use reqwest::redirect::Policy;
use reqwest::{Body, Method, RequestBuilder, StatusCode, Url};
use serde_json::{Value, json};

use super::sensitive::{register, register_body};
use super::{ORIGIN, poll, tenant_of};

/// The path of the description, which is public.
const DESCRIPTION_PATH: &str = "/v1/openapi.json";

/// A client of one kernel's API.
pub(crate) struct Api {
    base: Url,
    http: reqwest::Client,
    description: Description,
}

impl Api {
    /// A client of the kernel at `base`, which reads the description the
    /// kernel serves, and follows no redirect, so that each is checked too.
    pub(crate) async fn new(base: &Url) -> Self {
        let http = http_client_builder()
            .redirect(Policy::none())
            .build()
            .expect("the HTTP client builds");
        let description = http
            .get(base.join(DESCRIPTION_PATH).expect("a path"))
            .send()
            .await
            .expect("the kernel answers")
            .json()
            .await
            .expect("the description is JSON");
        Self {
            base: base.clone(),
            http,
            description: Description::new(description),
        }
    }

    /// The description the kernel serves.
    pub(crate) fn description(&self) -> &Value {
        self.description.document()
    }

    /// The absolute address of `path`, which begins with `/`.
    pub(crate) fn address(&self, path: &str) -> Url {
        self.base.join(path).expect("a path")
    }

    /// A request for `path`, which begins with `/`.
    pub(crate) fn request(&self, method: Method, path: &str) -> RequestBuilder {
        self.http
            .request(method, self.base.join(path).expect("a path"))
    }

    /// A GET request for `path`, authenticated with `credential`.
    pub(crate) fn get(&self, path: &str, credential: &str) -> RequestBuilder {
        self.request(Method::GET, path).bearer_auth(credential)
    }

    /// GETs `path` as a browser on the player's origin, [`ORIGIN`], does
    /// for an asset: with no credentials.
    pub(crate) async fn load(&self, path: &str) -> Checked {
        self.send(self.request(Method::GET, path).header("origin", ORIGIN))
            .await
    }

    /// Sends `request` and checks its response.
    pub(crate) async fn send(&self, request: RequestBuilder) -> Checked {
        let request = request.build().expect("the request is valid");
        let (method, url) = (request.method().clone(), request.url().clone());
        let path = url.path();
        self.register_request(
            path,
            request
                .headers()
                .get("authorization")
                .and_then(|value| value.to_str().ok()),
            request.body().and_then(Body::as_bytes),
        );
        let response = self
            .http
            .execute(request)
            .await
            .expect("the kernel answers");
        let checked = Checked {
            status: response.status(),
            headers: response.headers().clone(),
            body: response.bytes().await.expect("the body is read").to_vec(),
        };
        self.check(&method, path, &checked);
        self.register_response(path, &checked);
        checked
    }

    /// Sends to `path`, which begins with `/` and may hold a query, a
    /// request of `method` whose head holds `fields`, header lines each
    /// ending in CRLF, and then `body`, written as it is, on a connection of
    /// its own that the request asks to close, and reads and checks the
    /// answer. Each read and write has its own timeout, and the exchange as
    /// a whole [`TOTAL_TIMEOUT`].
    pub(crate) async fn send_raw(
        &self,
        method: &Method,
        path: &str,
        fields: &str,
        body: Vec<u8>,
    ) -> Checked {
        let url = self.base.join(path).expect("a path");
        let target = url.query().map_or_else(
            || url.path().to_owned(),
            |query| format!("{}?{query}", url.path()),
        );
        let address = *url
            .socket_addrs(|| None)
            .expect("the kernel's address")
            .first()
            .expect("the kernel has an address");
        let head = format!(
            "{method} {target} HTTP/1.1\r\nHost: {address}\r\n{fields}Connection: close\r\n\r\n"
        );
        let authorization = fields.split("\r\n").find_map(|field| {
            let (name, value) = field.split_once(':')?;
            name.eq_ignore_ascii_case("authorization")
                .then_some(value.trim())
        });
        self.register_request(url.path(), authorization, Some(&body));
        let exchange = tokio::task::spawn_blocking(move || -> io::Result<Vec<u8>> {
            let mut stream = TcpStream::connect_timeout(&address, CONNECT_TIMEOUT)?;
            stream.set_read_timeout(Some(TOTAL_TIMEOUT))?;
            stream.set_write_timeout(Some(TOTAL_TIMEOUT))?;
            stream.write_all(head.as_bytes())?;
            stream.write_all(&body)?;
            let mut answer = Vec::new();
            stream.read_to_end(&mut answer)?;
            Ok(answer)
        });
        let answer = tokio::time::timeout(TOTAL_TIMEOUT, exchange)
            .await
            .expect("the kernel answers within the total timeout")
            .expect("the request is sent")
            .expect("the kernel answers");
        let checked = Checked::parse(&answer);
        self.check(method, url.path(), &checked);
        self.register_response(url.path(), &checked);
        checked
    }

    /// Registers what a request to `path` carries that the kernel's logs
    /// and telemetry may not hold: the bearer secret of its `authorization`,
    /// its path when the path fills the parameters of an endpoint's, since
    /// a parameter can hold a grant, and the sensitive texts of its `body`.
    /// A path without parameters is its own route, which records hold, and
    /// one that is no endpoint's holds nothing the kernel reads.
    fn register_request(&self, path: &str, authorization: Option<&str>, body: Option<&[u8]>) {
        if let Some(secret) = authorization.and_then(|value| value.strip_prefix("Bearer ")) {
            register(&self.base, secret);
        }
        if self.description.fills_parameters(path) {
            register(&self.base, path);
        }
        if let Some(body) = body {
            register_body(&self.base, body);
        }
    }

    /// Registers the sensitive texts of `response`, an answer for `path`,
    /// unless it is the description, which is public.
    fn register_response(&self, path: &str, response: &Checked) {
        if path != DESCRIPTION_PATH {
            register_body(&self.base, &response.body);
        }
    }

    /// Fails unless the description describes `response` to a request of
    /// `method` to `path`.
    fn check(&self, method: &Method, path: &str, response: &Checked) {
        self.description.check(&Exchange {
            method,
            path,
            status: response.status,
            headers: &response.headers,
            body: &response.body,
        });
    }
}

/// `request`, with the idempotency key `key` when given.
pub(crate) fn with_idempotency_key(request: RequestBuilder, key: Option<&str>) -> RequestBuilder {
    match key {
        Some(key) => request.header("idempotency-key", key),
        None => request,
    }
}

/// A response, read whole and checked against the description.
pub(crate) struct Checked {
    pub(crate) status: StatusCode,
    headers: HeaderMap,
    body: Vec<u8>,
}

impl Checked {
    /// The value of the header `name`, empty when it is absent or not
    /// visible ASCII.
    pub(crate) fn header(&self, name: &str) -> &str {
        self.headers
            .get(name)
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default()
    }

    /// The media type, without parameters.
    pub(crate) fn content_type(&self) -> &str {
        self.header("content-type")
            .split(';')
            .next()
            .unwrap_or_default()
            .trim()
    }

    /// The `code` of the problem the body holds.
    pub(crate) fn code(&self) -> Value {
        self.json()["code"].clone()
    }

    pub(crate) fn json(&self) -> Value {
        serde_json::from_slice(&self.body).expect("the body is JSON")
    }

    pub(crate) fn body(&self) -> &[u8] {
        &self.body
    }

    pub(crate) fn text(&self) -> &str {
        std::str::from_utf8(&self.body).expect("the body is UTF-8")
    }

    /// The `id` of the resource a creation answered 201 (Created) with.
    pub(crate) fn created_id(&self) -> String {
        assert_eq!(self.status, StatusCode::CREATED, "{}", self.text());
        self.json()["id"]
            .as_str()
            .expect("a created resource has an identifier")
            .to_owned()
    }

    /// The response an HTTP/1.1 server wrote, read to its end.
    fn parse(answer: &[u8]) -> Self {
        let split = answer
            .windows(4)
            .position(|window| window == b"\r\n\r\n")
            .expect("the answer has a head");
        let head = std::str::from_utf8(&answer[..split]).expect("the head is text");
        let mut lines = head.split("\r\n");
        let status = lines
            .next()
            .and_then(|line| line.split(' ').nth(1))
            .and_then(|code| code.parse().ok())
            .expect("the answer has a status");
        let mut headers = HeaderMap::new();
        for line in lines {
            let (name, value) = line.split_once(':').expect("a header has a name");
            headers.append(
                HeaderName::try_from(name).expect("a header name"),
                HeaderValue::try_from(value.trim()).expect("a header value"),
            );
        }
        Self {
            status,
            headers,
            body: answer[split + 4..].to_vec(),
        }
    }
}

/// A client of a kernel's API authenticated with an API credential of one
/// tenant.
pub(crate) struct TenantClient {
    /// The client of the kernel's API.
    pub(crate) api: Api,
    credential: String,
}

impl TenantClient {
    /// A client of the kernel at `base`, authenticated with `credential`.
    pub(crate) async fn new(base: &Url, credential: String) -> Self {
        Self {
            api: Api::new(base).await,
            credential,
        }
    }

    pub(crate) fn credential(&self) -> &str {
        &self.credential
    }

    /// The identifier of the credential's tenant.
    pub(crate) fn tenant(&self) -> &str {
        tenant_of(&self.credential)
    }

    /// A request for `path`, authenticated with the credential.
    pub(crate) fn request(&self, method: Method, path: &str) -> RequestBuilder {
        self.api.request(method, path).bearer_auth(&self.credential)
    }

    /// Sends `request` and checks its response.
    pub(crate) async fn send(&self, request: RequestBuilder) -> Checked {
        self.api.send(request).await
    }

    pub(crate) async fn get(&self, path: &str) -> Checked {
        self.send(self.request(Method::GET, path)).await
    }

    pub(crate) async fn delete(&self, path: &str) -> Checked {
        self.send(self.request(Method::DELETE, path)).await
    }

    /// The tenant's content, which a refused request leaves as it was.
    pub(crate) async fn content(&self) -> Value {
        let response = self.get("/v1/content").await;
        assert_eq!(response.status, StatusCode::OK, "{}", response.text());
        response.json()
    }

    /// The tenant's events of `types`, a comma-separated list, read again
    /// until `ready` holds for them or [`POLL_DEADLINE`] passes.
    pub(crate) async fn events(&self, types: &str, ready: impl Fn(&[Value]) -> bool) -> Vec<Value> {
        let path = format!("/v1/events?types={types}");
        poll(
            async || {
                let page = self.get(&path).await;
                assert_eq!(page.status, StatusCode::OK, "{}", page.text());
                page.json()["data"]
                    .as_array()
                    .expect("a page of events")
                    .clone()
            },
            |events| ready(events),
        )
        .await
    }

    /// The tenant's `candidate.removed` events, once there are `count`.
    pub(crate) async fn removals(&self, count: usize) -> Vec<Value> {
        self.events("candidate.removed", |events| events.len() == count)
            .await
    }

    /// POSTs to `path` a body declared as `declared` bytes of `media_type`,
    /// of which only the first `sent` are sent, with the idempotency key
    /// `key` when given, and reads the answer the kernel gives without the
    /// rest.
    pub(crate) async fn post_partly(
        &self,
        path: &str,
        media_type: &str,
        declared: usize,
        sent: usize,
        key: Option<&str>,
    ) -> Checked {
        let key = key.map_or_else(String::new, |key| format!("Idempotency-Key: {key}\r\n"));
        let fields = format!(
            "Authorization: Bearer {}\r\nContent-Type: {media_type}\r\nContent-Length: {declared}\r\n{key}",
            self.credential
        );
        self.api
            .send_raw(&Method::POST, path, &fields, vec![0; sent])
            .await
    }

    /// Creates a root, returning its identifier.
    pub(crate) async fn create_root(&self) -> String {
        self.send(self.request(Method::POST, "/v1/roots"))
            .await
            .created_id()
    }

    /// Creates a content object from the QTI document `document` at `path` of
    /// `root`, with the idempotency key `key` when given.
    pub(crate) async fn create_content(
        &self,
        root: &str,
        path: &str,
        document: &str,
        key: Option<&str>,
    ) -> Checked {
        self.post_document("/v1/content", (root, path), document, key)
            .await
    }

    /// Creates a content object from each of `documents`, a path of `root` and
    /// the QTI document placed there, in their order, and returns the
    /// identifier of each.
    pub(crate) async fn create_each(
        &self,
        root: &str,
        documents: impl IntoIterator<Item = (&str, String)>,
    ) -> Vec<String> {
        let mut created = Vec::new();
        for (path, document) in documents {
            let answer = self.create_content(root, path, &document, None).await;
            created.push(answer.created_id());
        }
        created
    }

    /// Stores the QTI document `document` as the next version of the content
    /// object `content`, at `path` of `root`, with the idempotency key `key`
    /// when given.
    pub(crate) async fn create_version(
        &self,
        content: &str,
        root: &str,
        path: &str,
        document: &str,
        key: Option<&str>,
    ) -> Checked {
        let versions = format!("/v1/content/{content}/versions");
        self.post_document(&versions, (root, path), document, key)
            .await
    }

    /// Uploads `bytes` declared as `media_type` as the asset at `path` of
    /// `root`, with the idempotency key `key` when given.
    pub(crate) async fn upload(
        &self,
        root: &str,
        path: &str,
        media_type: &str,
        bytes: &[u8],
        key: Option<&str>,
    ) -> Checked {
        let request = self
            .request(Method::POST, "/v1/assets")
            .query(&[("root", root), ("path", path)])
            .header("content-type", media_type)
            .body(bytes.to_vec());
        self.send(with_idempotency_key(request, key)).await
    }

    /// Issues a new candidate session token for `attempt`.
    pub(crate) async fn issue_token(&self, attempt: &str) -> Checked {
        self.send(self.request(
            Method::POST,
            &format!("/v1/attempts/{attempt}/candidate-session-tokens"),
        ))
        .await
    }

    /// Revokes every candidate session token of `attempt`.
    pub(crate) async fn revoke_tokens(&self, attempt: &str) -> Checked {
        self.delete(&format!("/v1/attempts/{attempt}/candidate-session-tokens"))
            .await
    }

    /// Issues a candidate session token for `attempt` that revokes the
    /// earlier ones.
    pub(crate) async fn issue_token_revoking(&self, attempt: &str) -> Checked {
        self.post_json(
            &format!("/v1/attempts/{attempt}/candidate-session-tokens"),
            &json!({ "revoke_earlier": true }),
            None,
        )
        .await
    }

    /// POSTs `body` as JSON to `path`, with an idempotency key when given.
    pub(crate) async fn post_json(&self, path: &str, body: &Value, key: Option<&str>) -> Checked {
        let request = self.request(Method::POST, path).json(body);
        self.send(with_idempotency_key(request, key)).await
    }

    /// Sends `body` to `path` as a JSON merge patch (RFC 7396) in a `PATCH`
    /// request, made on the resource whatever it holds now: `If-Match: *`.
    pub(crate) async fn merge_patch(&self, path: &str, body: &Value) -> Checked {
        self.merge_patch_tagged(path, Some("*"), body).await
    }

    /// Sends `body` to `path` as a JSON merge patch in a `PATCH` request,
    /// with `If-Match: tag` when `tag` is given.
    pub(crate) async fn merge_patch_tagged(
        &self,
        path: &str,
        tag: Option<&str>,
        body: &Value,
    ) -> Checked {
        let request = self
            .request(Method::PATCH, path)
            .header("content-type", "application/merge-patch+json")
            .body(body.to_string());
        let request = match tag {
            Some(tag) => request.header("if-match", tag),
            None => request,
        };
        self.send(request).await
    }

    /// The entries of the list at `path`, following its cursors with
    /// `limit`; `between` runs after the first page.
    pub(crate) async fn follow_cursors(
        &self,
        path: &str,
        limit: usize,
        between: impl AsyncFnOnce(),
    ) -> Vec<Value> {
        let mut between = Some(between);
        let mut entries = Vec::new();
        let mut cursor: Option<String> = None;
        loop {
            let mut query = vec![("limit", limit.to_string())];
            query.extend(cursor.take().map(|cursor| ("cursor", cursor)));
            let page = self
                .send(self.request(Method::GET, path).query(&query))
                .await;
            assert_eq!(page.status, StatusCode::OK);
            let page = page.json();
            let data = page["data"].as_array().expect("a page has data");
            assert!(data.len() <= limit, "a page holds at most {limit} entries");
            entries.extend(data.iter().cloned());
            if let Some(between) = between.take() {
                between().await;
            }
            match page["next_cursor"].as_str() {
                Some(next) => cursor = Some(next.to_owned()),
                None => return entries,
            }
        }
    }

    /// Imports a content package of `files`, whose documents are new versions
    /// of the content that has their QTI identifiers.
    pub(crate) async fn import(&self, files: &[(String, Vec<u8>)]) -> Checked {
        self.import_archive(provatia_service_testing::content::archive(files))
            .await
    }

    /// Imports a content package of `files`, which the query `relation` says
    /// what it is to the content that has its QTI identifiers.
    pub(crate) async fn import_as(
        &self,
        relation: &[(&str, &str)],
        files: &[(String, Vec<u8>)],
    ) -> Checked {
        let request = self
            .request(Method::POST, "/v1/packages")
            .query(relation)
            .header("content-type", "application/zip")
            .body(provatia_service_testing::content::archive(files));
        self.send(request).await
    }

    /// Imports the content package whose ZIP archive is `archive`. One near
    /// the memory allowed takes 35 s without optimisation, more than half of
    /// the timeout of the other requests, and passed it beside other tests.
    pub(crate) async fn import_archive(&self, archive: Vec<u8>) -> Checked {
        let request = self
            .request(Method::POST, "/v1/packages?new_versions=true")
            .header("content-type", "application/zip")
            .timeout(Duration::from_mins(5))
            .body(archive);
        self.send(request).await
    }

    pub(crate) async fn root_file(&self, root: &str, path: &str) -> Checked {
        let request = self
            .request(Method::GET, &format!("/v1/roots/{root}/file"))
            .query(&[("path", path)]);
        self.send(request).await
    }

    /// Imports the planets package, `content/planets`, and delivers the version
    /// of its test that the import stored, returning what the import created
    /// and the delivery's identifier.
    pub(crate) async fn deliver_planets(&self) -> (Value, String) {
        self.deliver(&provatia_service_testing::content::files())
            .await
    }

    /// [`Self::deliver_planets`], with the package of `files`.
    pub(crate) async fn deliver(&self, files: &[(String, Vec<u8>)]) -> (Value, String) {
        self.deliver_with(files, &json!({})).await
    }

    /// [`Self::deliver`], the delivery created with the members of
    /// `members` besides its test.
    pub(crate) async fn deliver_with(
        &self,
        files: &[(String, Vec<u8>)],
        members: &Value,
    ) -> (Value, String) {
        let import = self.import(files).await;
        assert_eq!(import.status, StatusCode::CREATED, "{}", import.text());
        let import = import.json();
        let test = import["tests"][0]["id"]
            .as_str()
            .expect("the import holds a test");
        // A later import of a test with the same QTI identifier stores the
        // next version of one test.
        let mut delivered = json!({ "test_version": import["tests"][0]["version"] });
        delivered.as_object_mut().expect("an object").extend(
            members
                .as_object()
                .expect("the members are an object")
                .clone(),
        );
        let delivery = self.deliver_test_with(test, &delivered).await;
        (import, delivery)
    }

    /// Delivers version 1 of `test`, returning the delivery's identifier.
    pub(crate) async fn deliver_test(&self, test: &str) -> String {
        self.deliver_test_with(test, &json!({})).await
    }

    /// [`Self::deliver_test`], the delivery created with the members of
    /// `members` besides its test, or in the place of its version.
    pub(crate) async fn deliver_test_with(&self, test: &str, members: &Value) -> String {
        let mut body = json!({ "test": test, "test_version": 1 });
        body.as_object_mut().expect("the body is an object").extend(
            members
                .as_object()
                .expect("the members are an object")
                .clone(),
        );
        self.post_json("/v1/deliveries", &body, None)
            .await
            .created_id()
    }

    /// Closes `delivery`, with the idempotency key `key` when given.
    pub(crate) async fn close_delivery(&self, delivery: &str, key: Option<&str>) -> Checked {
        let request = self.request(Method::POST, &format!("/v1/deliveries/{delivery}/close"));
        self.send(with_idempotency_key(request, key)).await
    }

    /// Asks to start an attempt of `delivery` for `candidate`, with the
    /// idempotency key `key` when given.
    pub(crate) async fn post_attempt(
        &self,
        delivery: &str,
        candidate: &str,
        key: Option<&str>,
    ) -> Checked {
        self.post_attempt_with(delivery, &json!({ "candidate": candidate }), key)
            .await
    }

    /// Asks to start an attempt of `delivery` with the start's body `body`,
    /// with the idempotency key `key` when given.
    pub(crate) async fn post_attempt_with(
        &self,
        delivery: &str,
        body: &Value,
        key: Option<&str>,
    ) -> Checked {
        self.post_json(&format!("/v1/deliveries/{delivery}/attempts"), body, key)
            .await
    }

    /// Starts a new attempt of `delivery` for `candidate`, returning its
    /// identifier and candidate session token.
    pub(crate) async fn start_attempt(&self, delivery: &str, candidate: &str) -> (String, String) {
        self.start_attempt_with(delivery, &json!({ "candidate": candidate }))
            .await
    }

    /// Starts a new attempt of `delivery` with the start's body `body`,
    /// returning its identifier and candidate session token.
    pub(crate) async fn start_attempt_with(
        &self,
        delivery: &str,
        body: &Value,
    ) -> (String, String) {
        let started = self.post_attempt_with(delivery, body, None).await;
        assert_eq!(started.status, StatusCode::CREATED, "{}", started.text());
        let started = started.json();
        (
            started["attempt"]["id"]
                .as_str()
                .expect("the attempt has an identifier")
                .to_owned(),
            started["candidate_session_token"]["token"]
                .as_str()
                .expect("a candidate session token is issued")
                .to_owned(),
        )
    }

    async fn post_document(
        &self,
        endpoint: &str,
        (root, path): (&str, &str),
        document: &str,
        key: Option<&str>,
    ) -> Checked {
        let request = self
            .request(Method::POST, endpoint)
            .query(&[("root", root), ("path", path)])
            .header("content-type", "application/xml")
            .body(document.to_owned());
        self.send(with_idempotency_key(request, key)).await
    }
}
