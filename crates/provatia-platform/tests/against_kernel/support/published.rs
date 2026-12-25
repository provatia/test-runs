//! The published examination the tests conduct, and the requests of its
//! staff and its candidates.

use std::time::Duration;

use provatia_kernel_client::{AttemptQuery, AttemptState, CandidateId, Client, DeliveryId};
use provatia_kernel_testing::IssuedCredential;
use provatia_platform::access::Role;
use provatia_platform::id::{EntryId, OrganizationId};
use provatia_platform::results::ranks;
use reqwest::header::AUTHORIZATION;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use time::OffsetDateTime;

use super::{
    Unserved, access_codes, examination_members, examination_with_entries, kernel, open_window,
    organization_of, publish, read, send, signed_in_to, within,
};
use crate::instance::{Answer, Instance, SendChecked};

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
        let entered = self
            .instance
            .request(Method::POST, "/v1/entry")
            .json(&json!({ "access_code": code }))
            .send_checked()
            .await;
        assert_eq!(entered.status(), StatusCode::CREATED);
        let entered: Value = entered.json();
        let token = entered["entry_token"].as_str().expect("an entry token");
        (entered["candidate_entry"].clone(), token.to_owned())
    }

    /// The entry token of the access code of `entry`, entered.
    pub(crate) async fn enter(&self, entry: EntryId) -> String {
        self.entered(entry).await.1
    }

    /// The answer to the close of the examination.
    pub(crate) async fn close(&self) -> Answer {
        self.instance
            .with_session(
                Method::POST,
                &format!("/v1/examinations/{}/close", self.examination),
                &self.session,
            )
            .send_checked()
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

    /// Computes the ranks a change made due, as the queue's worker does
    /// within 30 seconds of it, which no test may wait for.
    pub(crate) async fn compute_ranks(&self) {
        let later = OffsetDateTime::now_utc() + time::Duration::minutes(1);
        Box::pin(ranks::compute_due(
            &self.instance.database.pool,
            self.organization().await,
            later,
        ))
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
            .with_session(
                Method::POST,
                &format!(
                    "/v1/examinations/{}/entries/{entry}/admission",
                    self.examination
                ),
                &self.session,
            )
            .send_checked()
            .await
    }

    /// The answer to the invigilator's request that acts on the
    /// examination, at `path` below it.
    pub(crate) async fn act(&self, path: &str) -> Answer {
        self.instance
            .with_session(
                Method::POST,
                &format!("/v1/examinations/{}/{path}", self.examination),
                &self.session,
            )
            .send_checked()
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
        read(
            &self.instance,
            &self.session,
            &format!("/v1/examinations/{}", self.examination),
        )
        .await
    }

    /// The organisation.
    pub(crate) async fn organization(&self) -> OrganizationId {
        organization_of(&self.instance).await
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
            .with_session(
                Method::POST,
                &format!(
                    "/v1/examinations/{}/items/{item}/next-response",
                    self.examination
                ),
                marker,
            )
            .send_checked()
            .await
    }

    /// The answer to `marker` recording `values` for `response`.
    pub(crate) async fn mark(&self, marker: &str, response: &str, values: &Value) -> Answer {
        self.instance
            .with_session(
                Method::POST,
                &format!("/v1/responses/{response}/marks"),
                marker,
            )
            .json(&json!({ "values": values }))
            .send_checked()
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
        let listed = send(
            &self.instance,
            &self.session,
            (
                Method::GET,
                &format!("/v1/examinations/{}/entries", self.examination),
            ),
            None,
            StatusCode::OK,
        )
        .await;
        listed["data"].as_array().expect("the entries").clone()
    }

    /// The examination as its invigilator observes it.
    pub(crate) async fn observe(&self) -> Value {
        read(
            &self.instance,
            &self.session,
            &format!("/v1/examinations/{}/observation", self.examination),
        )
        .await
    }

    /// The identifier of another examination, a draft titled `title`, of
    /// the test of this one, open now, in which each of the candidate
    /// records `records` is entered.
    pub(crate) async fn another_examination(&self, title: &str, records: &[&Value]) -> String {
        let (instance, session) = (&self.instance, &self.session);
        let path = format!("/v1/examinations/{}", self.examination);
        let this = read(instance, session, &path).await;
        let test = json!({ "id": this["test"], "version": this["test_version"] });
        let mut members = examination_members(&test, &open_window());
        members["title"] = json!(title);
        let created = send(
            instance,
            session,
            (Method::POST, "/v1/examinations"),
            Some(&members),
            StatusCode::CREATED,
        )
        .await;
        let examination = created["id"].as_str().expect("an identifier");
        send(
            instance,
            session,
            (
                Method::POST,
                &format!("/v1/examinations/{examination}/entries"),
            ),
            Some(&json!({ "candidate_records": records })),
            StatusCode::OK,
        )
        .await;
        examination.to_owned()
    }
}
