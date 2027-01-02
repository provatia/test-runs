//! An attempt, with the requests its candidate's browser makes and those of
//! the client that started it, and what the tests read from their answers.

use std::ops::Deref;
use std::sync::Arc;

use reqwest::{Body, Method, RequestBuilder, StatusCode, Url};
use serde_json::{Value, json};
use sqlx::PgPool;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpStream;
use uuid::Uuid;

use super::api::with_idempotency_key;
use super::documents::item_package;
use super::operations::EVERY_SCOPE;
use super::{Checked, Tenant, TenantClient, attempt_uuid, pass_time, poll, reads_attempt_state};

/// The candidate of every attempt started by [`CandidateAttempt::start`].
pub(crate) const CANDIDATE: &str = "candidate-7f3a";

/// The origin of the page that embeds the player, which differs from the
/// kernel's.
pub(crate) const ORIGIN: &str = "https://school.example";

/// The scopes of the client that starts an attempt.
pub(crate) const SCOPES: [&str; 6] = [
    "content:read",
    "content:write",
    "deliveries:write",
    "attempts:read",
    "attempts:write",
    "results:read",
];

/// What starts attempts and holds the client their candidates' requests
/// are sent through: a [`Tenant`] of an installation the test serves, or a
/// [`TenantClient`] of any kernel.
pub(crate) trait Starter {
    /// The client authenticated as the tenant.
    fn client(&self) -> &TenantClient;
}

impl Starter for Tenant {
    fn client(&self) -> &TenantClient {
        &self.client
    }
}

impl Starter for TenantClient {
    fn client(&self) -> &TenantClient {
        self
    }
}

/// An attempt, of the planets test unless its start names another, with its
/// candidate session token, started by the tenant `S` holds.
pub(crate) struct CandidateAttempt<S = Arc<Tenant>> {
    /// The tenant that started the attempt, which the attempts
    /// [`CandidateAttempt::start_for`] starts share.
    pub(crate) tenant: S,
    /// The identifier of the attempt's delivery.
    pub(crate) delivery: String,
    /// The attempt's identifier.
    pub(crate) id: String,
    /// The candidate session token issued when the attempt started.
    pub(crate) token: String,
}

impl CandidateAttempt {
    /// Starts an attempt of a delivery of the planets test, for [`CANDIDATE`].
    pub(crate) async fn start() -> Self {
        Self::start_with(Tenant::new(&SCOPES).await).await
    }

    /// [`Self::start`], with every statement of the kernel logged.
    pub(crate) async fn start_logging_statements() -> Self {
        Self::start_logging_statements_of(&provatia_service_testing::content::files()).await
    }

    /// [`Self::start_logging_statements`], of the test of the package of
    /// `files` in place of the planets test.
    pub(crate) async fn start_logging_statements_of(files: &[(String, Vec<u8>)]) -> Self {
        Self::start_of(Tenant::logging_statements(&SCOPES).await, files).await
    }

    /// [`Self::start`], of the test of the package of `files` in place of the
    /// planets test.
    pub(crate) async fn start_of_package(files: &[(String, Vec<u8>)]) -> Self {
        Self::start_of(Tenant::new(&SCOPES).await, files).await
    }

    /// [`Self::start_of_package`], of a kernel whose clock [`Self::pass`]
    /// moves, as a tenant whose client has every scope.
    pub(crate) async fn start_with_own_clock(files: &[(String, Vec<u8>)]) -> Self {
        Self::start_of(Tenant::with_clock_off(&EVERY_SCOPE, "0 s").await, files).await
    }

    /// Lets `by` pass at once by the kernel's clock, that of its database,
    /// for an attempt of a [`Tenant::with_clock_off`] or
    /// [`Tenant::with_own_clock`].
    pub(crate) async fn pass(&self, by: std::time::Duration) {
        pass_time(&self.tenant.database(), by).await;
    }

    /// [`Self::start_of_package`], with the PNP document `document`.
    pub(crate) async fn start_of_package_with_pnp_document(
        files: &[(String, Vec<u8>)],
        document: &str,
    ) -> Self {
        let tenant = Tenant::new(&SCOPES).await;
        let (_, delivery) = tenant.client.deliver(files).await;
        let body = json!({ "candidate": CANDIDATE, "pnp_document": document });
        let (id, token) = tenant.client.start_attempt_with(&delivery, &body).await;
        Self {
            tenant: Arc::new(tenant),
            delivery,
            id,
            token,
        }
    }

    /// [`Self::start`], of the test of [`item_package`] of the item whose
    /// declarations are the XML `declarations` and whose body is the XML
    /// `body`, whose item `I1` is then retrieved, which presents it.
    pub(crate) async fn presenting(declarations: &str, body: &str) -> Self {
        let attempt = Self::start_of_package(&item_package(declarations, body)).await;
        assert_eq!(attempt.item().await.status, StatusCode::OK);
        attempt
    }

    /// [`Self::start`] as `tenant`.
    pub(crate) async fn start_with(tenant: Tenant) -> Self {
        Self::start_of(tenant, &provatia_service_testing::content::files()).await
    }

    /// [`Self::start`], of a delivery that ends at `ends_at`, an RFC 3339
    /// time, as a tenant whose client has every scope.
    pub(crate) async fn start_ending(ends_at: &str) -> Self {
        Self::start_ending_as(Tenant::new(&EVERY_SCOPE).await, ends_at).await
    }

    /// [`Self::start_ending`] as `tenant`.
    pub(crate) async fn start_ending_as(tenant: Tenant, ends_at: &str) -> Self {
        let (_, delivery) = tenant
            .client
            .deliver_with(
                &provatia_service_testing::content::files(),
                &json!({ "ends_at": ends_at }),
            )
            .await;
        Self::start_of_delivery(tenant, delivery).await
    }

    /// [`Self::start_of_package`], of a delivery created with the members of
    /// `members` besides its test, as a tenant whose client has every scope.
    pub(crate) async fn start_of_package_delivered_with(
        files: &[(String, Vec<u8>)],
        members: &Value,
    ) -> Self {
        let tenant = Tenant::new(&EVERY_SCOPE).await;
        let (_, delivery) = tenant.client.deliver_with(files, members).await;
        Self::start_of_delivery(tenant, delivery).await
    }

    /// [`Self::start`] as `tenant`, of the test of the package of `files`.
    pub(crate) async fn start_of(tenant: Tenant, files: &[(String, Vec<u8>)]) -> Self {
        let (_, delivery) = tenant.client.deliver(files).await;
        Self::start_of_delivery(tenant, delivery).await
    }

    /// [`Self::start`] as `tenant`, of the test `create` creates as the
    /// tenant, returning its identifier, in place of the planets test.
    pub(crate) async fn start_of_test(
        tenant: Tenant,
        create: impl AsyncFnOnce(&Tenant) -> String,
    ) -> Self {
        let test = create(&tenant).await;
        let delivery = tenant.client.deliver_test(&test).await;
        Self::start_of_delivery(tenant, delivery).await
    }

    /// [`Self::start`] as `tenant`, of `delivery`.
    async fn start_of_delivery(tenant: Tenant, delivery: String) -> Self {
        Self::start_through(Arc::new(tenant), &delivery, CANDIDATE).await
    }

    /// Returns once the kernel has read the attempt's state `count` times,
    /// with its statements logged, as [`Tenant::logging_statements`] logs
    /// them. A following request is waiting once its read is logged, since
    /// it sets up its wait before reading.
    pub(crate) async fn state_read(&self, count: usize) {
        self.tenant
            .statements_once(|statements| {
                statements
                    .iter()
                    .filter(|statement| reads_attempt_state(statement))
                    .count()
                    >= count
            })
            .await;
    }
}

impl<S: Clone + Deref<Target: Starter>> CandidateAttempt<S> {
    /// Starts an attempt of `delivery` for `candidate`, as `tenant`.
    pub(crate) async fn start_through(tenant: S, delivery: &str, candidate: &str) -> Self {
        let (id, token) = tenant.client().start_attempt(delivery, candidate).await;
        Self {
            tenant,
            delivery: delivery.to_owned(),
            id,
            token,
        }
    }

    /// An attempt of the attempt's delivery that its tenant starts for
    /// `candidate`.
    pub(crate) async fn start_for(&self, candidate: &str) -> Self {
        Self::start_through(self.tenant.clone(), &self.delivery, candidate).await
    }

    /// The attempt, its candidate's requests made with `token`, as from
    /// another browser.
    pub(crate) fn with_token(&self, token: String) -> Self {
        Self {
            tenant: self.tenant.clone(),
            delivery: self.delivery.clone(),
            id: self.id.clone(),
            token,
        }
    }

    /// The attempt, its candidate's requests sent through `client`, as to
    /// another kernel instance.
    pub(crate) fn through<'c>(
        &self,
        client: &'c TenantClient,
    ) -> CandidateAttempt<&'c TenantClient> {
        CandidateAttempt {
            tenant: client,
            delivery: self.delivery.clone(),
            id: self.id.clone(),
            token: self.token.clone(),
        }
    }

    /// GETs `path` with `token` as the candidate's browser on another
    /// origin does.
    pub(crate) async fn get(&self, path: &str, token: &str) -> Checked {
        let api = &self.tenant.client().api;
        let request = api
            .request(Method::GET, path)
            .bearer_auth(token)
            .header("origin", ORIGIN);
        api.send(request).await
    }

    /// The attempt's state, following it from `seen` for up to `wait`
    /// seconds.
    pub(crate) async fn follow(&self, seen: Option<i64>, wait: u64) -> Value {
        let seen = seen.map_or_else(String::new, |seen| format!("&seen={seen}"));
        let path = format!("/v1/attempts/{}/state?wait={wait}{seen}", self.id);
        let response = self.get(&path, &self.token).await;
        assert_eq!(response.status, StatusCode::OK);
        response.json()
    }

    /// GETs the current item.
    pub(crate) async fn item(&self) -> Checked {
        self.get(&format!("/v1/attempts/{}/item", self.id), &self.token)
            .await
    }

    /// The view of the current item, which retrieving it presents.
    pub(crate) async fn view(&self) -> Value {
        let view = self.item().await;
        assert_eq!(view.status, StatusCode::OK, "{}", view.text());
        view.json()
    }

    /// POSTs `body` as the candidate's browser does.
    async fn post(&self, path: &str, body: &Value) -> Checked {
        let api = &self.tenant.client().api;
        let request = api
            .request(Method::POST, path)
            .bearer_auth(&self.token)
            .header("origin", ORIGIN)
            .json(body);
        api.send(request).await
    }

    /// Saves `identifier` as the choice responding to `item`, based on
    /// `revision`.
    pub(crate) async fn save(
        &self,
        item: &str,
        save: &str,
        revision: i64,
        identifier: &str,
    ) -> Checked {
        self.save_responses(item, save, revision, &choice(identifier))
            .await
    }

    /// Saves `responses`, by response identifier, to `item`, based on
    /// `revision`.
    pub(crate) async fn save_responses(
        &self,
        item: &str,
        save: &str,
        revision: i64,
        responses: &Value,
    ) -> Checked {
        let body = json!({ "save": save, "revision": revision, "responses": responses });
        self.post(
            &format!("/v1/attempts/{}/items/{item}/responses", self.id),
            &body,
        )
        .await
    }

    /// Saves a text of each of `lengths` characters to `I1` and on, essays,
    /// and stays at the last.
    pub(crate) async fn write_essays(&self, lengths: &[usize]) {
        self.view().await;
        for (place, length) in (1..).zip(lengths) {
            if place > 1 {
                let moved = self.move_from(&format!("I{}", place - 1), "next").await;
                assert_eq!(moved.status, StatusCode::OK, "{}", moved.text());
            }
            let saved = self.write_essay(&format!("I{place}"), 0, *length).await;
            assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
        }
    }

    /// Saves `count` texts of one letter to `item`, an essay of texts.
    pub(crate) async fn write_texts(&self, item: &str, count: usize) -> Checked {
        let texts = json!({ "RESPONSE": { "list": { "string": vec!["a"; count] } } });
        self.save_responses(item, &format!("save-{item}"), 0, &texts)
            .await
    }

    /// Saves a text of `length` characters to `item`, an essay, based on
    /// `revision`.
    pub(crate) async fn write_essay(&self, item: &str, revision: i64, length: usize) -> Checked {
        let text = json!({ "RESPONSE": { "base": { "string": "a".repeat(length) } } });
        let save = format!("save-{item}-{revision}");
        self.save_responses(item, &save, revision, &text).await
    }

    /// Saves `responses` and `states`, the states of portable custom
    /// interactions, each by response identifier, to `item`, based on
    /// `revision`.
    pub(crate) async fn save_with_states(
        &self,
        item: &str,
        (save, revision): (&str, i64),
        responses: &Value,
        states: &Value,
    ) -> Checked {
        let body = json!({
            "save": save,
            "revision": revision,
            "responses": responses,
            "states": states,
        });
        self.post(
            &format!("/v1/attempts/{}/items/{item}/responses", self.id),
            &body,
        )
        .await
    }

    /// Uploads `file`, the bytes of a file named `name` declared as
    /// `media_type`, as the response `RESPONSE` of `item`, with the save
    /// identifier `save`, based on `revision`.
    pub(crate) async fn upload(
        &self,
        item: &str,
        (save, revision): (&str, i64),
        (name, media_type): (&str, &str),
        file: impl Into<Body>,
    ) -> Checked {
        let request = self
            .upload_request(item, (save, revision), name)
            .header("origin", ORIGIN)
            .header("content-type", media_type)
            .body(file);
        self.tenant.client().api.send(request).await
    }

    /// Uploads `file`, a recording, as [`Self::upload`] does, with the `state`
    /// that its interaction reports.
    pub(crate) async fn upload_with_state(
        &self,
        item: &str,
        (save, revision): (&str, i64),
        state: &str,
        file: impl Into<Body>,
    ) -> Checked {
        let request = self
            .upload_request(item, (save, revision), "recording.webm")
            .query(&[("state", state)])
            .header("origin", ORIGIN)
            .header("content-type", "audio/webm")
            .body(file);
        self.tenant.client().api.send(request).await
    }

    /// Uploads `file` as [`Self::upload`] does, in chunks of 1 MiB with no
    /// declared length (RFC 9112, section 7.1), so that the kernel learns
    /// its length only as it reads it.
    pub(crate) async fn upload_streamed(
        &self,
        item: &str,
        (save, revision): (&str, i64),
        (name, media_type): (&str, &str),
        file: &[u8],
    ) -> Checked {
        let (url, fields) = self.streamed(item, (save, revision), (name, media_type));
        let path = format!("{}?{}", url.path(), url.query().unwrap_or_default());
        let mut body: Vec<u8> = file.chunks(1024 * 1024).flat_map(chunk).collect();
        body.extend(chunk(b""));
        self.tenant
            .client()
            .api
            .send_raw(&Method::POST, &path, &fields, body)
            .await
    }

    /// Begins to upload a file as [`Self::upload_streamed`] does, of which
    /// `begun` is the first chunk, and returns once the kernel has marked
    /// the attempt in `database`, its last write there before it stores the
    /// file.
    pub(crate) async fn begin_upload(
        &self,
        database: &PgPool,
        item: &str,
        (save, revision): (&str, i64),
        (name, media_type): (&str, &str),
        begun: &[u8],
    ) -> OpenUpload {
        let (url, fields) = self.streamed(item, (save, revision), (name, media_type));
        let address = url.socket_addrs(|| None).expect("the kernel's address")[0];
        let mut upload = TcpStream::connect(address)
            .await
            .expect("the kernel accepts the connection");
        let mut sent = format!(
            "POST {}?{} HTTP/1.1\r\nHost: {address}\r\n{fields}Connection: close\r\n\r\n",
            url.path(),
            url.query().unwrap_or_default()
        )
        .into_bytes();
        sent.extend(chunk(begun));
        upload.write_all(&sent).await.expect("the upload begins");
        let marked = poll(
            async || {
                sqlx::query_scalar("SELECT uploaded FROM attempts WHERE attempt_id = $1")
                    .bind(attempt_uuid(&self.id))
                    .fetch_one(database)
                    .await
                    .expect("the attempt is read")
            },
            |uploaded| *uploaded,
        )
        .await;
        assert!(marked, "the upload is under way");
        OpenUpload(upload)
    }

    /// The URL and the header lines of an upload whose body is sent in
    /// chunks.
    fn streamed(
        &self,
        item: &str,
        save: (&str, i64),
        (name, media_type): (&str, &str),
    ) -> (Url, String) {
        let request = self
            .upload_request(item, save, name)
            .build()
            .expect("the request is valid");
        let fields = format!(
            "Authorization: Bearer {}\r\nContent-Type: {media_type}\r\nTransfer-Encoding: chunked\r\n",
            self.token
        );
        (request.url().clone(), fields)
    }

    /// The request that uploads a file named `name` as the response
    /// `RESPONSE` of `item`, with the save identifier `save`, based on
    /// `revision`, without its body.
    fn upload_request(
        &self,
        item: &str,
        (save, revision): (&str, i64),
        name: &str,
    ) -> RequestBuilder {
        let revision = revision.to_string();
        self.tenant
            .client()
            .api
            .request(
                Method::POST,
                &format!("/v1/attempts/{}/items/{item}/files", self.id),
            )
            .bearer_auth(&self.token)
            .query(&[
                ("response", "RESPONSE"),
                ("save", save),
                ("revision", &revision),
                ("name", name),
            ])
    }

    /// Saves `comment` as the candidate's comment on `item`, based on
    /// `revision`.
    pub(crate) async fn comment(
        &self,
        item: &str,
        save: &str,
        revision: i64,
        comment: &str,
    ) -> Checked {
        let body = json!({ "save": save, "revision": revision, "comment": comment });
        self.post(
            &format!("/v1/attempts/{}/items/{item}/comment", self.id),
            &body,
        )
        .await
    }

    /// Plays the media of `item`'s media interaction bound to `response`,
    /// based on `revision`.
    pub(crate) async fn play(
        &self,
        item: &str,
        save: &str,
        revision: i64,
        response: &str,
    ) -> Checked {
        let body = json!({ "save": save, "revision": revision, "response": response });
        self.post(
            &format!("/v1/attempts/{}/items/{item}/plays", self.id),
            &body,
        )
        .await
    }

    /// Submits `item`, based on `revision`.
    pub(crate) async fn submit(&self, item: &str, revision: i64) -> Checked {
        self.submit_as(&unused_save(), item, revision).await
    }

    /// Submits `item` based on `revision`, the request identified by `save`.
    pub(crate) async fn submit_as(&self, save: &str, item: &str, revision: i64) -> Checked {
        self.post(
            &format!("/v1/attempts/{}/items/{item}/submission", self.id),
            &json!({ "save": save, "revision": revision }),
        )
        .await
    }

    /// Submits `item` based on `revision` through its end-attempt interaction
    /// bound to `interaction`.
    pub(crate) async fn submit_through(
        &self,
        item: &str,
        revision: i64,
        interaction: &str,
    ) -> Checked {
        self.post(
            &format!("/v1/attempts/{}/items/{item}/submission", self.id),
            &json!({ "save": unused_save(), "revision": revision, "interaction": interaction }),
        )
        .await
    }

    /// Moves `direction` from the item reference `from`.
    pub(crate) async fn move_from(&self, from: &str, direction: &str) -> Checked {
        self.move_as(&unused_save(), from, direction, None).await
    }

    /// Moves `direction`, to `item` where it is `item`, from the item
    /// reference `from`, the request identified by `save`.
    pub(crate) async fn move_as(
        &self,
        save: &str,
        from: &str,
        direction: &str,
        item: Option<&str>,
    ) -> Checked {
        let mut body = json!({ "save": save, "from": from, "move": direction });
        if let Some(item) = item {
            body["item"] = json!(item);
        }
        self.post(&format!("/v1/attempts/{}/moves", self.id), &body)
            .await
    }

    /// Moves from the item reference `from` directly to the item reference
    /// `item`.
    pub(crate) async fn move_to(&self, from: &str, item: &str) -> Checked {
        self.move_as(&unused_save(), from, "item", Some(item)).await
    }

    /// Asks for a break by the request identified by `save`.
    pub(crate) async fn take_break(&self, save: &str) -> Checked {
        let path = format!("/v1/attempts/{}/break", self.id);
        self.post(&path, &json!({ "save": save })).await
    }

    /// Returns from the break that the request identified by `save` started.
    pub(crate) async fn return_from(&self, save: &str) -> Checked {
        let path = format!("/v1/attempts/{}/return", self.id);
        self.post(&path, &json!({ "break": save })).await
    }

    /// Ends the attempt.
    pub(crate) async fn end(&self) -> Checked {
        self.post(&format!("/v1/attempts/{}/end", self.id), &json!({}))
            .await
    }

    /// Sets the review policy of the attempt's delivery to `policy`.
    pub(crate) async fn set_review_policy(&self, policy: &str) {
        let updated = self
            .tenant
            .client()
            .merge_patch(
                &format!("/v1/deliveries/{}", self.delivery),
                &json!({ "review_policy": policy }),
            )
            .await;
        assert_eq!(updated.status, StatusCode::OK, "{}", updated.text());
    }

    /// Gives the attempt the review policy `policy` of its own.
    pub(crate) async fn give_review_policy(&self, policy: &str) -> Checked {
        let client = self.tenant.client();
        let request = client
            .request(
                Method::PUT,
                &format!("/v1/attempts/{}/review-policy", self.id),
            )
            .json(&json!({ "review_policy": policy }));
        client.send(request).await
    }

    /// The attempt's review.
    pub(crate) async fn review(&self) -> Value {
        let reviewed = self
            .get(&format!("/v1/attempts/{}/review", self.id), &self.token)
            .await;
        assert_eq!(reviewed.status, StatusCode::OK, "{}", reviewed.text());
        reviewed.json()
    }

    /// The trail entries of the attempt, following the trail's cursors
    /// with `limit`.
    pub(crate) async fn trail(&self, limit: usize) -> Vec<Value> {
        self.tenant
            .client()
            .follow_cursors(
                &format!("/v1/attempts/{}/trail", self.id),
                limit,
                async || {},
            )
            .await
    }
}

/// An upload whose file has not all been sent.
pub(crate) struct OpenUpload(TcpStream);

impl OpenUpload {
    /// Sends `bytes`, a further part of the file or, without any, its end, in a
    /// packet of its own.
    pub(crate) async fn send(&mut self, bytes: &[u8]) {
        self.0.set_nodelay(true).expect("the option is set");
        self.0.write_all(&chunk(bytes)).await.expect("it is sent");
    }

    /// Sends `rest`, the rest of the file, and returns the answer as it is
    /// received.
    pub(crate) async fn finish(mut self, rest: &[u8]) -> String {
        self.send(rest).await;
        self.send(b"").await;
        let mut answer = String::new();
        self.0
            .read_to_string(&mut answer)
            .await
            .expect("the kernel answers");
        answer
    }
}

/// `bytes` as a chunk of a body (RFC 9112, section 7.1), which without any
/// is the last.
fn chunk(bytes: &[u8]) -> Vec<u8> {
    [format!("{:x}\r\n", bytes.len()).as_bytes(), bytes, b"\r\n"].concat()
}

/// The answer to the intervention `action`, such as `suspension`, in the
/// attempt `attempt`, asked by `client` with the idempotency key `key` when
/// given.
pub(crate) async fn intervene(
    client: &TenantClient,
    attempt: &str,
    action: &str,
    key: Option<&str>,
) -> Checked {
    let request = client.request(Method::POST, &format!("/v1/attempts/{attempt}/{action}"));
    client.send(with_idempotency_key(request, key)).await
}

/// `body`, a JSON response to the candidate, without the members every
/// such response carries of the attempt as the candidate follows it.
pub(crate) fn without_status(mut body: Value) -> Value {
    if let Some(members) = body.as_object_mut() {
        for status in [
            "attempt",
            "state",
            "version",
            "position",
            "position_change",
            "awaiting_stage",
            "remaining_times",
            "time_warning_minutes",
            "breaks",
        ] {
            members.remove(status);
        }
    }
    body
}

/// The seconds left in the timed unit `unit` that `body`, an attempt or a
/// JSON response to the candidate, reports, or `None` when it reports no
/// time left in the unit.
pub(crate) fn time_left(body: &Value, unit: &str) -> Option<f64> {
    body["remaining_times"]
        .as_array()?
        .iter()
        .find(|time| time["identifier"] == unit)?["seconds"]
        .as_f64()
}

/// The seconds left in the timed unit `unit` that `body` reports, as
/// [`time_left`] reads them, which `body` must report.
pub(crate) fn seconds_left(body: &Value, unit: &str) -> f64 {
    time_left(body, unit).unwrap_or_else(|| panic!("{body} reports the time left in {unit}"))
}

/// The numbers of the questions that `refused`, the refusal of an end that
/// waits for every answer, names as unanswered.
pub(crate) fn unanswered(refused: &Checked) -> Vec<usize> {
    let refusal = refused.json();
    let detail = refusal["detail"].as_str().expect("why it is refused");
    detail
        .split(|other: char| !other.is_ascii_digit())
        .filter_map(|number| number.parse().ok())
        .collect()
}

/// The response of an item of the planets test choosing `identifier`.
pub(crate) fn choice(identifier: &str) -> Value {
    json!({ "RESPONSE": { "base": { "identifier": identifier } } })
}

/// The float `value` in the JSON binding of QTI values.
pub(crate) fn float(value: f64) -> Value {
    json!({ "base": { "float": value } })
}

/// The URL of the first image of an item's `markup`.
pub(crate) fn image_source(markup: &str) -> &str {
    markup
        .split("src=\"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .expect("the item has an image")
}

/// An item's `markup` without the grants of its asset URLs, of which a later
/// view holds others once an hour has turned.
pub(crate) fn without_grants(markup: &Value) -> String {
    let mut parts = markup
        .as_str()
        .expect("the view holds markup")
        .split("/v1/assets/");
    let mut text = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let (_, path) = part.split_once('/').expect("a grant precedes the path");
        text.push_str("/v1/assets/");
        text.push_str(path);
    }
    text
}

/// An identifier no other request of a candidate carries.
fn unused_save() -> String {
    Uuid::now_v7().to_string()
}
