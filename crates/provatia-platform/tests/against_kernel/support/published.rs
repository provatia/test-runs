//! The published examination the tests conduct, and the requests of its
//! staff and its candidates.

use std::time::Duration;

use provatia_kernel_client::{AttemptQuery, AttemptState, CandidateId, Client, DeliveryId};
use provatia_kernel_testing::IssuedCredential;
use provatia_platform::access::Role;
use provatia_platform::id::{EntryId, OrganizationId};
use provatia_platform::kernel::Tenant;
use provatia_platform::results::ranks;
use provatia_service_testing::database_now;
use reqwest::header::{AUTHORIZATION, IF_MATCH};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use super::{
    Unserved, access_codes, examination_members, examination_with_entries, from_now, kernel,
    open_window, organization_of, publish, signed_in_to, timed_package, within,
};
use crate::instance::{Answer, Instance, SendChecked};

/// Why an attempt is terminated.
pub(crate) const MISCONDUCT: &str = "A second telephone on the desk";

/// A published examination, open now, with `entries` entries, as an
/// invigilator who also imports content sees it: the instance, the staff
/// session, the examination, its delivery, each entry's access code, and a
/// client of the kernel with the organisation's credential.
pub(crate) struct Published {
    pub(crate) instance: Instance,
    pub(crate) session: String,
    pub(crate) examination: String,
    pub(crate) delivery: DeliveryId,
    pub(crate) codes: Vec<(EntryId, String)>,
    pub(crate) kernel: Client,
    /// The organisation's API credential of its tenant.
    pub(crate) api_credential: String,
}

impl Published {
    /// An examination of the planets test with `entries` entries, published.
    pub(crate) async fn with_entries(entries: usize) -> Self {
        Self::of_package(&provatia_service_testing::content::files(), entries).await
    }

    /// An examination of the planets test with one entry, which may make
    /// two attempts, published.
    pub(crate) async fn with_two_attempts() -> Self {
        let mut members = open_window();
        members["attempt_limit"] = json!(2);
        Self::of_members((&provatia_service_testing::content::files(), 1), &members).await
    }

    /// An examination of the test of the package of `files` with `entries`
    /// entries, published.
    pub(crate) async fn of_package(files: &[(String, Vec<u8>)], entries: usize) -> Self {
        Self::of_members((files, entries), &open_window()).await
    }

    /// As [`Self::of_package`], on an instance that reaches the kernel at
    /// `kernel_url`, as through a proxy.
    pub(crate) async fn through(
        kernel_url: &str,
        files: &[(String, Vec<u8>)],
        entries: usize,
    ) -> Self {
        let instance = Unserved::new(kernel_url).await;
        Self::on(instance, (files, entries), &open_window()).await
    }

    /// An examination of the test of the package of `files` with `entries`
    /// entries, published, whose creation gives it `members`, its window
    /// among them.
    pub(crate) async fn of_members(
        content: (&[(String, Vec<u8>)], usize),
        members: &Value,
    ) -> Self {
        let kernel_url = provatia_kernel_testing::kernel_url();
        Self::on(Unserved::new(kernel_url.as_str()).await, content, members).await
    }

    /// As [`Self::of_members`], created and conducted by an administrator,
    /// who may set what releases results.
    pub(crate) async fn by_administrator(
        content: (&[(String, Vec<u8>)], usize),
        members: &Value,
    ) -> Self {
        let kernel_url = provatia_kernel_testing::kernel_url();
        let instance = Unserved::new(kernel_url.as_str()).await;
        Self::as_staff(instance, content, members, &[Role::Administrator]).await
    }

    /// An examination that is open for 4 hours, with an entry in each of
    /// `rooms`, or in none for "", conducted by an administrator. It names the
    /// rooms of `hours`, which have their own, from the first to the second, in
    /// hours from now, and "Lab 4", which has none.
    pub(crate) async fn in_rooms(rooms: &[&str], hours: &[(&str, i64, i64)]) -> Self {
        let files = timed_package(1..=1, 3_000);
        let published = Self::by_administrator((&files, rooms.len()), &open_window()).await;
        for ((entry, _), room) in published.codes.iter().zip(rooms) {
            sqlx::query("UPDATE entries SET room = nullif($2, '') WHERE entry_id = $1")
                .bind(entry.uuid())
                .bind(room)
                .execute(&published.instance.database.pool)
                .await
                .expect("the room");
        }
        let mut named = vec![json!({ "name": "Lab 4" })];
        named.extend(hours.iter().map(|&(room, from, to)| {
            let [opens_at, closes_at] =
                [from, to].map(|after| from_now(time::Duration::hours(after)));
            json!({ "name": room, "opens_at": opens_at, "closes_at": closes_at })
        }));
        let given = published.change(&json!({ "rooms": named })).await;
        assert_eq!(given.status(), StatusCode::OK, "{}", given.text());
        published
    }

    /// The examination [`Self::of_members`] describes, on `instance`.
    pub(crate) async fn on(
        instance: Unserved,
        content: (&[(String, Vec<u8>)], usize),
        members: &Value,
    ) -> Self {
        Self::as_staff(
            instance,
            content,
            members,
            &[Role::Author, Role::Invigilator],
        )
        .await
    }

    /// The examination [`Self::of_members`] describes, on `instance`, as a
    /// staff member with `roles`.
    pub(crate) async fn as_staff(
        instance: Unserved,
        (files, entries): (&[(String, Vec<u8>)], usize),
        members: &Value,
        roles: &[Role],
    ) -> Self {
        let (instance, session, credential) = signed_in_to(instance, roles).await;
        let examination =
            examination_with_entries(&instance, &session, (files, entries), members).await;
        let published = publish(&instance, &session, &examination).await;
        Self::conducted((instance, session, credential), examination, &published).await
    }

    /// The examination `examination`, whose publication, by the staff member
    /// of `signed_in`, was answered with `published`.
    pub(crate) async fn conducted(
        (instance, session, credential): (Instance, String, IssuedCredential),
        examination: String,
        published: &Answer,
    ) -> Self {
        assert_eq!(published.status(), StatusCode::OK, "{}", published.text());
        let published: Value = published.json();
        let delivery = DeliveryId::from(
            published["delivery"]
                .as_str()
                .expect("a delivery")
                .to_owned(),
        );
        let codes = access_codes(&instance, &session, &examination).await;
        Self {
            instance,
            session,
            examination,
            delivery,
            codes,
            kernel: kernel(&credential),
            api_credential: credential.secret.clone(),
        }
    }

    /// The entry of the access code of `entry` as the candidate, who enters
    /// it, reads it, and the entry token.
    pub(crate) async fn entered(&self, entry: EntryId) -> (Value, String) {
        let (_, code) = self
            .codes
            .iter()
            .find(|(coded, _)| *coded == entry)
            .expect("the entry has a code");
        let entered = self.instance.enter(&code).await;
        assert_eq!(entered.status(), StatusCode::CREATED);
        let entered: Value = entered.json();
        let token = entered["entry_token"].as_str().expect("an entry token");
        (entered["candidate_entry"].clone(), token.to_owned())
    }

    /// The entry token of the access code of `entry`, entered.
    pub(crate) async fn enter(&self, entry: EntryId) -> String {
        self.entered(entry).await.1
    }

    /// Replaces the access code of `entry`, and returns the new one.
    pub(crate) async fn replace_code(&self, entry: EntryId) -> String {
        let answer = self.act(&format!("entries/{entry}/access-code")).await;
        let replaced = answer.json_with(StatusCode::OK);
        let code = replaced["access_code"].as_str();
        code.expect("the new access code").to_owned()
    }

    /// The answer to the close of the examination.
    pub(crate) async fn close(&self) -> Answer {
        self.instance
            .post(
                &format!("/v1/examinations/{}/close", self.examination),
                &self.session,
                None,
            )
            .await
    }

    /// The answer to the release of results with the administrator's staff
    /// session `administrator`, of the entries `entries`, or of every entry
    /// whose results are final.
    pub(crate) async fn release(&self, administrator: &str, entries: Option<&[EntryId]>) -> Answer {
        let request = self.instance.with_session(
            Method::POST,
            &format!("/v1/examinations/{}/release", self.examination),
            administrator,
        );
        match entries {
            Some(entries) => request.json(&json!({ "entries": entries })),
            None => request,
        }
        .send_checked()
        .await
    }

    /// Waits until the assessment platform has learnt that the attempts of
    /// `count` entries are completed.
    pub(crate) async fn completed(&self, count: i64) {
        within(Duration::from_secs(30), || async {
            let completed: i64 =
                sqlx::query_scalar("SELECT count(*) FROM entries WHERE state = 'completed'")
                    .fetch_one(&self.instance.database.pool)
                    .await
                    .expect("the entries");
            completed == count
        })
        .await;
    }

    /// Waits until the results of `count` attempts are final in the
    /// assessment platform.
    pub(crate) async fn final_results(&self, count: i64) {
        within(Duration::from_secs(30), || async {
            let held: i64 = sqlx::query_scalar("SELECT count(finalized_at) FROM entry_attempts")
                .fetch_one(&self.instance.database.pool)
                .await
                .expect("the attempts");
            held == count
        })
        .await;
    }

    /// What the event log says of the results of attempts, in order: of each
    /// event its type, the number of the entry, counted from 1 as `codes` holds
    /// them, and the revision.
    pub(crate) async fn told_of_results(&self) -> Vec<Value> {
        let told: Vec<(String, String, Option<i32>)> = sqlx::query_as(
            "SELECT type, state ->> 'entry', (state ->> 'revision')::integer FROM events
             WHERE type IN ('result.finalized', 'result.revised') ORDER BY sequence",
        )
        .fetch_all(&self.instance.database.pool)
        .await
        .expect("the events");
        let number = |entry: &str| {
            let place = self
                .codes
                .iter()
                .position(|(held, _)| held.to_string() == entry);
            place.map(|place| place + 1)
        };
        told.iter()
            .map(|(kind, entry, revision)| json!([kind, number(entry), revision]))
            .collect()
    }

    /// Computes the ranks a change made due, as the queue's worker does
    /// within 30 seconds of it, which no test may wait for.
    pub(crate) async fn compute_ranks(&self) {
        let pool = &self.instance.database.pool;
        let later = database_now(pool).await + time::Duration::minutes(1);
        Box::pin(ranks::compute_due(pool, self.organization().await, later))
            .await
            .expect("the ranks are computed");
    }

    /// Marks 4 for the essay of `count` responses, as a marker, once the
    /// assessment platform has learnt of as many.
    pub(crate) async fn mark_essays(&self, count: i64) {
        within(Duration::from_secs(30), || async {
            self.responses().await >= count
        })
        .await;
        let marker = self
            .staff_session("budi@example.org", &[Role::Marker])
            .await;
        for _ in 0..count {
            let taken: Value = self.take(&marker).await.json();
            let response = taken["id"].as_str().expect("an identifier");
            let recorded = self.mark(&marker, response, &json!({ "SCORE": 4 })).await;
            assert_eq!(recorded.status(), StatusCode::CREATED);
        }
    }

    /// The answer to the admission of `entry`.
    pub(crate) async fn admit(&self, entry: EntryId) -> Answer {
        self.instance
            .post(
                &format!(
                    "/v1/examinations/{}/entries/{entry}/admission",
                    self.examination
                ),
                &self.session,
                None,
            )
            .await
    }

    /// The answer to the invigilator's request that acts on the
    /// examination, at `path` below it, with the reason that a termination
    /// asks for.
    pub(crate) async fn act(&self, path: &str) -> Answer {
        let reason = path
            .ends_with("/termination")
            .then(|| json!({ "reason": MISCONDUCT }));
        self.instance
            .post(
                &format!("/v1/examinations/{}/{path}", self.examination),
                &self.session,
                reason.as_ref(),
            )
            .await
    }

    /// The answer to a change of the examination by `patch`.
    pub(crate) async fn change(&self, patch: &Value) -> Answer {
        self.instance
            .patch(
                &format!("/v1/examinations/{}", self.examination),
                &self.session,
                patch,
            )
            .await
    }

    /// The examination, as an invigilator reads it.
    pub(crate) async fn read(&self) -> Value {
        self.instance
            .read(
                &format!("/v1/examinations/{}", self.examination),
                &self.session,
            )
            .await
    }

    /// The organisation.
    pub(crate) async fn organization(&self) -> OrganizationId {
        organization_of(&self.instance).await
    }

    /// The organisation with its tenant in the kernel under test, as the
    /// worker of another instance reaches both.
    pub(crate) async fn tenant(&self) -> Tenant {
        let kernel = provatia_kernel_testing::kernel_url();
        let organization = self.organization().await;
        (self.instance.database)
            .tenant(organization, kernel.as_str())
            .await
    }

    /// The entry token of `entry`, entered and admitted, whose candidate has
    /// started its attempt.
    pub(crate) async fn started(&self, entry: EntryId) -> String {
        let token = self.enter(entry).await;
        let admitted = self.admit(entry).await;
        assert_eq!(admitted.status(), StatusCode::OK, "{}", admitted.text());
        let started = self.start(&token).await;
        assert_eq!(started.status(), StatusCode::OK, "{}", started.text());
        token
    }

    /// How the last attempt ended that the entry token `token` reads, once it
    /// reads that it is completed.
    pub(crate) async fn attempt_end(&self, token: &str) -> Value {
        let read = async || -> Value {
            self.as_candidate(Method::GET, "/v1/entry", token)
                .await
                .json()
        };
        within(Duration::from_secs(60), || async {
            let read = read().await;
            read["state"] == "completed" || read["ended"] == "completed"
        })
        .await;
        read().await["attempt_end"].clone()
    }

    /// The answer to the start of the attempt of the admitted entry of the
    /// entry token `token`, as its candidate presses Start.
    pub(crate) async fn start(&self, token: &str) -> Answer {
        self.as_candidate(Method::POST, "/v1/entry/attempts", token)
            .await
    }

    /// The answer to a candidate's request with `token` to `path`.
    pub(crate) async fn as_candidate(&self, method: Method, path: &str, token: &str) -> Answer {
        self.instance
            .request(method, path)
            .header(AUTHORIZATION, format!("Bearer {token}"))
            .send_checked()
            .await
    }

    /// The answer to the choice `choice`, `kept` or `cancelled`, of the result
    /// of `attempt`, made with the entry token `token` on the result as its
    /// candidate reads it now, where they do.
    pub(crate) async fn choose(&self, token: &str, attempt: &str, choice: &str) -> Answer {
        let read = self
            .as_candidate(Method::GET, "/v1/entry/choice", token)
            .await;
        self.choose_tagged((token, attempt), read.tag(), choice)
            .await
    }

    /// As [`Self::choose`], made with `If-Match: tag` when `tag` is given.
    pub(crate) async fn choose_tagged(
        &self,
        (token, attempt): (&str, &str),
        tag: Option<&str>,
        choice: &str,
    ) -> Answer {
        let path = format!("/v1/entry/attempts/{attempt}/choice");
        let mut request = self
            .instance
            .request(Method::POST, &path)
            .bearer_auth(token)
            .json(&json!({ "choice": choice }));
        if let Some(tag) = tag {
            request = request.header(IF_MATCH, tag);
        }
        request.send_checked().await
    }

    /// The state of each attempt the kernel holds in the delivery, of
    /// `candidate` when it is given, every page read.
    pub(crate) async fn attempts(&self, candidate: Option<&CandidateId>) -> Vec<AttemptState> {
        let mut states = Vec::new();
        let mut cursor = None;
        loop {
            let page = self
                .kernel
                .list_attempts(
                    &self.delivery,
                    &AttemptQuery {
                        candidate,
                        state: None,
                        cursor: cursor.as_ref(),
                    },
                )
                .await
                .expect("the delivery's attempts");
            states.extend(page.data.into_iter().map(|attempt| attempt.state));
            match page.next_cursor {
                Some(next) => cursor = Some(next),
                None => return states,
            }
        }
    }

    /// The first entry.
    pub(crate) fn entry(&self) -> EntryId {
        self.codes[0].0
    }

    /// A staff session of a staff member with `email_address` and `roles`
    /// in the organisation.
    pub(crate) async fn staff_session(&self, email_address: &str, roles: &[Role]) -> String {
        self.instance
            .staff_session(self.organization().await, email_address, roles)
            .await
    }

    /// The answer to `marker` taking the next response of the essay.
    pub(crate) async fn take(&self, marker: &str) -> Answer {
        self.take_item(marker, "ESSAY").await
    }

    /// The answer to `marker` taking the next response of `item`.
    pub(crate) async fn take_item(&self, marker: &str, item: &str) -> Answer {
        self.instance
            .post(
                &format!(
                    "/v1/examinations/{}/items/{item}/next-response",
                    self.examination
                ),
                marker,
                None,
            )
            .await
    }

    /// The answer to `marker` recording `values` for `response`.
    pub(crate) async fn mark(&self, marker: &str, response: &str, values: &Value) -> Answer {
        self.instance
            .post(
                &format!("/v1/responses/{response}/marks"),
                marker,
                &json!({ "values": values }),
            )
            .await
    }

    /// The answer to `marker` changing their mark for `response` to `values`,
    /// made on it as they read it now.
    pub(crate) async fn change_mark(&self, marker: &str, response: &str, values: &Value) -> Answer {
        let path = format!("/v1/responses/{response}");
        let tag = self.instance.tag_of(&path, marker).await;
        self.change_mark_tagged(marker, response, tag.as_deref(), values)
            .await
    }

    /// As [`Self::change_mark`], made on the mark that `tag` names.
    pub(crate) async fn change_mark_tagged(
        &self,
        marker: &str,
        response: &str,
        tag: Option<&str>,
        values: &Value,
    ) -> Answer {
        let path = format!("/v1/responses/{response}/own-mark");
        let body = json!({ "values": values });
        self.instance
            .replace((Method::PUT, &path), marker, tag, &body)
            .await
    }

    /// The responses to mark the follower has created.
    pub(crate) async fn responses(&self) -> i64 {
        sqlx::query_scalar("SELECT count(*) FROM responses")
            .fetch_one(&self.instance.database.pool)
            .await
            .expect("the responses to mark")
    }

    /// The entries of the examination, as an invigilator lists them.
    pub(crate) async fn entries(&self) -> Vec<Value> {
        let listed = self
            .instance
            .get(
                &format!("/v1/examinations/{}/entries", self.examination),
                &self.session,
            )
            .await
            .json_with(StatusCode::OK);
        listed["data"].as_array().expect("the entries").clone()
    }

    /// The examination as its invigilator observes it.
    pub(crate) async fn observe(&self) -> Value {
        self.instance
            .read(
                &format!("/v1/examinations/{}/observation", self.examination),
                &self.session,
            )
            .await
    }

    /// The identifier of another examination, a draft titled `title`, of
    /// the test of this one, open now, in which each of the candidate
    /// records `records` is entered.
    pub(crate) async fn another_examination(&self, title: &str, records: &[&Value]) -> String {
        let (instance, session) = (&self.instance, &self.session);
        let path = format!("/v1/examinations/{}", self.examination);
        let this = instance.read(&path, session).await;
        let test = json!({ "id": this["test"], "version": this["test_version"] });
        let mut members = examination_members(&test, &open_window());
        members["title"] = json!(title);
        let created = instance
            .post("/v1/examinations", session, &members)
            .await
            .json_with(StatusCode::CREATED);
        let examination = created["id"].as_str().expect("an identifier");
        instance
            .post(
                &format!("/v1/examinations/{examination}/entries"),
                session,
                &json!({ "candidate_records": records }),
            )
            .await
            .json_with(StatusCode::OK);
        examination.to_owned()
    }
}
