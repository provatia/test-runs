//! Staff members of the tests: invited, enrolled through their sign-in
//! link, and signed in, with the requests a test makes for them.

use std::fmt::Display;
use std::time::Duration;

use data_encoding::BASE32_NOPAD;
use provatia_platform::access::Role;
use provatia_platform::database::organization_transaction;
use provatia_platform::id::OrganizationId;
use provatia_platform::records::{self, Actor, AuditRecord};
use provatia_platform::staff::totp::{self, DIGITS, STEP_SECONDS, TotpSecret};
use provatia_platform::staff::{self, NewStaffMember};
use provatia_service_testing::{database_now, http_client};
use reqwest::header::{COOKIE, ETAG, IF_MATCH, ORIGIN, SET_COOKIE};
use reqwest::{Method, RequestBuilder, StatusCode};
use serde::Serialize;
use serde_json::{Value, json};

use super::Answer;
use super::Instance;
use super::PUBLIC_URL;
use super::SendChecked;
use super::staff_operations::with_body;

/// The password every staff member of the tests sets.
pub(crate) const PASSWORD: &str = "lima belas huruf saja";

/// The name of the staff session cookie.
pub(crate) const SESSION_COOKIE: &str = "__Host-provatia-staff-session";

/// The name of the device cookie.
pub(crate) const DEVICE_COOKIE: &str = "__Host-provatia-device";

/// A staff member enrolled in two-step verification.
#[derive(Debug)]
pub(crate) struct Enrolled {
    /// The email address they sign in with.
    pub(crate) email_address: String,
    /// Their two-step verification secret.
    pub(crate) totp_secret: TotpSecret,
    /// The staff session that their enrolment started.
    pub(crate) session: String,
}

impl Enrolled {
    /// The code of the time step `steps_back` steps before the current one.
    pub(crate) fn code(&self, steps_back: u64) -> String {
        let step = totp::step_at(provatia_service_testing::seconds_since_epoch()) - steps_back;
        format!("{:06}", self.totp_secret.code(step, DIGITS))
    }
}

impl Instance {
    /// Creates a staff member with `email_address` and `roles` in
    /// `organization`, as the operator's command creates one, and returns
    /// their invitation's secret.
    pub(crate) async fn invite(
        &self,
        organization: OrganizationId,
        email_address: &str,
        roles: &[Role],
    ) -> String {
        let email_address = email_address.parse().expect("an email address");
        let display_name = "Rina Halim".parse().expect("a display name");
        let member = NewStaffMember {
            email_address: &email_address,
            display_name: &display_name,
            roles,
        };
        let mut transaction = organization_transaction(&self.database.pool, organization)
            .await
            .expect("a transaction of the organisation");
        let (staff_member, secret) = staff::invite(&mut transaction, organization, &member)
            .await
            .expect("the staff member is created");
        records::write(
            &mut transaction,
            organization,
            Actor::Operator,
            &[AuditRecord::new("staff.create", &staff_member.id)],
            &[],
        )
        .await
        .expect("the creation is recorded");
        transaction
            .commit()
            .await
            .expect("the staff member is stored");
        secret
    }

    /// Enrols the staff member with `email_address`, invited with the
    /// sign-in link `secret`, as if 5 minutes ago: the time step of the
    /// code that confirmed the enrolment is moved back, so that a sign-in
    /// may use the code of the current step or of the one before.
    pub(crate) async fn enroll(&self, secret: &str, email_address: &str) -> Enrolled {
        assert_eq!(
            self.set_password(secret, PASSWORD).await.status(),
            StatusCode::NO_CONTENT
        );
        let enrollment: Value = self.start_enrollment(secret).await.json();
        let totp_secret = disclosed(&enrollment);
        // The instance counts time steps by its database's clock.
        let now = database_now(&self.database.pool).await.unix_timestamp();
        let code = code_at(
            &totp_secret,
            now.try_into().expect("a time after the epoch"),
        );
        let confirmed = self.confirm_enrollment(secret, &code).await;
        assert_eq!(confirmed.status(), StatusCode::NO_CONTENT);
        sqlx::query(
            "UPDATE staff_members SET totp_last_step = totp_last_step - 10 WHERE email_address = $1",
        )
        .bind(email_address)
        .execute(&self.database.pool)
        .await
        .expect("the enrolment moved back");
        Enrolled {
            email_address: email_address.to_owned(),
            totp_secret,
            session: session_of(&confirmed),
        }
    }

    /// A staff session of a staff member with `email_address` and `roles`
    /// in `organization`, invited and enrolled for the test.
    pub(crate) async fn staff_session(
        &self,
        organization: OrganizationId,
        email_address: &str,
        roles: &[Role],
    ) -> String {
        let secret = self.invite(organization, email_address, roles).await;
        self.enroll(&secret, email_address).await.session
    }

    /// The answer to a request with the sign-in link `secret` to the
    /// endpoint `path`, with `body`.
    pub(crate) async fn use_link(&self, secret: &str, path: &str, body: &Value) -> Answer {
        http_client()
            .post(self.url().join(path).expect("a path"))
            .bearer_auth(secret)
            .json(body)
            .send_checked()
            .await
    }

    /// The answer to setting `password` with the sign-in link `secret`.
    pub(crate) async fn set_password(&self, secret: &str, password: &str) -> Answer {
        self.use_link(
            secret,
            "/v1/sign-in-link/password",
            &json!({ "password": password }),
        )
        .await
    }

    /// The answer to starting an enrolment with the sign-in link `secret`.
    pub(crate) async fn start_enrollment(&self, secret: &str) -> Answer {
        self.use_link(secret, "/v1/sign-in-link/enrollment", &json!({}))
            .await
    }

    /// The answer to confirming an enrolment with the sign-in link `secret`
    /// and `code`.
    pub(crate) async fn confirm_enrollment(&self, secret: &str, code: &str) -> Answer {
        self.use_link(
            secret,
            "/v1/sign-in-link/enrollment/confirmation",
            &json!({ "code": code }),
        )
        .await
    }

    /// The answer to a sign-in with `email_address`, `password`, and `code`.
    pub(crate) async fn sign_in(&self, email_address: &str, password: &str, code: &str) -> Answer {
        http_client()
            .post(self.url().join("/v1/sign-in").expect("a path"))
            .json(&json!({ "email_address": email_address, "password": password, "code": code }))
            .send_checked()
            .await
    }

    /// A staff session of `enrolled`, signed in with the code of the
    /// current time step.
    pub(crate) async fn signed_in(&self, enrolled: &Enrolled) -> String {
        let answer = self
            .sign_in(&enrolled.email_address, PASSWORD, &enrolled.code(0))
            .await;
        assert_eq!(answer.status(), StatusCode::NO_CONTENT);
        session_of(&answer)
    }

    /// A request with `method` to `path`, with no credential.
    pub(crate) fn request(&self, method: Method, path: &str) -> RequestBuilder {
        http_client().request(method, self.url().join(path).expect("a path"))
    }

    /// A request with `method` to `path` with the staff session `session`,
    /// from the assessment platform's own origin.
    pub(crate) fn with_session(&self, method: Method, path: &str, session: &str) -> RequestBuilder {
        self.request_from_origin(method, path, session, PUBLIC_URL.trim_end_matches('/'))
    }

    /// The answer to a `GET` of `path` with the staff session `session`.
    pub(crate) async fn get(&self, path: &str, session: &str) -> Answer {
        self.with_session(Method::GET, path, session)
            .send_checked()
            .await
    }

    /// What a `GET` of `path` with the staff session `session` returns,
    /// which succeeds. An examination is read again while it leaves out what the
    /// kernel tells of its test, which it does when the kernel takes more than a
    /// second, as on a busy machine.
    pub(crate) async fn read(&self, path: &str, session: &str) -> Value {
        let is_examination = (path.strip_prefix("/v1/examinations/"))
            .is_some_and(|examination| !examination.contains(['/', '?']));
        let mut left = if is_examination { 5 } else { 1 };
        loop {
            let answer = self.get(path, session).await;
            assert_eq!(answer.status(), StatusCode::OK, "{path}: {}", answer.text());
            let read: Value = answer.json();
            left -= 1;
            if left == 0 || read.get("test_title").is_some() {
                return read;
            }
        }
    }

    /// The answer to a `POST` of `body`, or of none, to `path` with the staff
    /// session `session`.
    pub(crate) async fn post(
        &self,
        path: &str,
        session: &str,
        body: impl Into<Option<&Value>>,
    ) -> Answer {
        let request = self.with_session(Method::POST, path, session);
        match body.into() {
            Some(body) => request.json(body),
            None => request,
        }
        .send_checked()
        .await
    }

    /// The answer to a `DELETE` of `path` with the staff session `session`.
    pub(crate) async fn delete(&self, path: &str, session: &str) -> Answer {
        self.with_session(Method::DELETE, path, session)
            .send_checked()
            .await
    }

    /// The answer to a candidate's access code `code`.
    pub(crate) async fn enter(&self, code: &(impl Serialize + ?Sized)) -> Answer {
        self.request(Method::POST, "/v1/entry")
            .json(&json!({ "access_code": code }))
            .send_checked()
            .await
    }

    /// The answer to the change of the resource at `path` by the merge patch
    /// `change` with the staff session `session`, made on the resource as a
    /// `GET` of it with the session reads it now.
    pub(crate) async fn patch(&self, path: &str, session: &str, change: &Value) -> Answer {
        let tag = self.tag_of(path, session).await;
        self.patch_tagged(path, session, tag.as_deref(), change)
            .await
    }

    /// The entity tag of the resource at `path` as a `GET` of it with the
    /// staff session `session` reads it, if it is read.
    pub(crate) async fn tag_of(&self, path: &str, session: &str) -> Option<String> {
        let read = self
            .with_session(Method::GET, path, session)
            .send_checked()
            .await;
        read.headers()
            .get(ETAG)
            .map(|tag| tag.to_str().expect("a tag is ASCII").to_owned())
    }

    /// The answer to the change of the resource at `path` by the merge patch
    /// `change` with the staff session `session`, with `If-Match: tag` when
    /// `tag` is given.
    pub(crate) async fn patch_tagged(
        &self,
        path: &str,
        session: &str,
        tag: Option<&str>,
        change: &Value,
    ) -> Answer {
        let request = self.with_session(Method::PATCH, path, session);
        let request = match tag {
            Some(tag) => request.header(IF_MATCH, tag),
            None => request,
        };
        with_body(request, &Method::PATCH, Some(change))
            .send_checked()
            .await
    }

    /// The answer to a request of `method`, which replaces what `path` holds,
    /// such as a score, with the staff session `session` and the JSON `body`,
    /// with `If-Match: tag` when `tag` is given.
    pub(crate) async fn replace(
        &self,
        (method, path): (Method, &str),
        session: &str,
        tag: Option<&str>,
        body: &Value,
    ) -> Answer {
        let mut request = self.with_session(method, path, session).json(body);
        if let Some(tag) = tag {
            request = request.header(IF_MATCH, tag);
        }
        request.send_checked().await
    }

    /// The answer to the correction `body` of a score of `response` with the
    /// staff session `session`, made on its marks as they are read now.
    pub(crate) async fn correct(&self, response: &str, session: &str, body: &Value) -> Answer {
        let response = format!("/v1/responses/{response}");
        let tag = self.tag_of(&format!("{response}/marks"), session).await;
        let corrections = format!("{response}/corrections");
        self.replace((Method::POST, &corrections), session, tag.as_deref(), body)
            .await
    }

    /// The answer to the change of rooms `body` of the examination at `path`
    /// with the staff session `session`, made on it as it is read now.
    pub(crate) async fn change_rooms(&self, path: &str, session: &str, body: &Value) -> Answer {
        let change = format!("{path}/room-change");
        let mut request = self.with_session(Method::POST, &change, session).json(body);
        if let Some(tag) = self.tag_of(path, session).await {
            request = request.header(IF_MATCH, tag);
        }
        request.send_checked().await
    }

    /// The answer to the signature of the report of `examination`, or of its
    /// room `room`, with the staff session `session`, as a `GET` of it with
    /// the session reads it now.
    pub(crate) async fn sign_report(
        &self,
        examination: impl Display,
        session: &str,
        room: Option<&str>,
    ) -> Answer {
        let report = format!("/v1/examinations/{examination}/report");
        let of_room = room.map(|room| format!("?room={}", room.replace(' ', "%20")));
        let read = format!("{report}{}", of_room.unwrap_or_default());
        let mut request = self.with_session(Method::POST, &format!("{report}/signatures"), session);
        if let Some(tag) = self.tag_of(&read, session).await {
            request = request.header(IF_MATCH, tag);
        }
        let stated = room.map(|room| json!({ "room": room }));
        with_body(request, &Method::POST, stated.as_ref())
            .send_checked()
            .await
    }

    /// The answer to the issue of a platform credential with `scopes` by the
    /// administrator's staff session `administrator`: its `secret`, and the
    /// `platform_credential`.
    pub(crate) async fn platform_credential(&self, administrator: &str, scopes: &[&str]) -> Value {
        let issued = self
            .with_session(Method::POST, "/v1/platform-credentials", administrator)
            .json(&json!({ "name": "Proctoring", "scopes": scopes }))
            .send_checked()
            .await;
        assert_eq!(issued.status(), StatusCode::CREATED, "{}", issued.text());
        issued.json()
    }

    /// A request with `method` to `path` with the staff session `session`,
    /// whose `Origin` header is `origin`.
    pub(crate) fn request_from_origin(
        &self,
        method: Method,
        path: &str,
        session: &str,
        origin: &str,
    ) -> RequestBuilder {
        self.request(method, path)
            .header(COOKIE, format!("{SESSION_COOKIE}={session}"))
            .header(ORIGIN, origin)
    }
}

/// The two-step verification secret an enrolment disclosed, in Base32
/// without padding (RFC 4648, section 6).
pub(crate) fn disclosed(enrollment: &Value) -> TotpSecret {
    let secret = enrollment["secret"].as_str().expect("the secret");
    let bytes = BASE32_NOPAD
        .decode(secret.as_bytes())
        .expect("the secret is in Base32");
    TotpSecret::from_bytes(&bytes).expect("a secret of 160 bits")
}

/// The code `secret` gives now.
pub(crate) fn code_now(secret: &TotpSecret) -> String {
    code_at(secret, provatia_service_testing::seconds_since_epoch())
}

/// The code `secret` gives at `time`, in seconds since the epoch.
fn code_at(secret: &TotpSecret, time: u64) -> String {
    format!("{:06}", secret.code(totp::step_at(time), DIGITS))
}

/// The value of the cookie `name` an answer sets.
pub(crate) fn cookie_of(answer: &Answer, name: &str) -> String {
    let cookies = answer.headers().get_all(SET_COOKIE).iter();
    cookies
        .filter_map(|cookie| cookie.to_str().ok()?.split(';').next()?.split_once('='))
        .find_map(|(given, value)| (given == name).then(|| value.to_owned()))
        .expect("the cookie")
}

/// The secret of the staff session a sign-in's answer sets in its cookie.
pub(crate) fn session_of(answer: &Answer) -> String {
    cookie_of(answer, SESSION_COOKIE)
}

/// Waits for the next time step when fewer than 3 seconds of the current
/// one remain, so that a code a test computes for a step before the current
/// one is checked by the instance against the same current step.
pub(crate) async fn clear_of_step_end() {
    let into = provatia_service_testing::seconds_since_epoch() % STEP_SECONDS;
    if into + 3 >= STEP_SECONDS {
        tokio::time::sleep(Duration::from_secs(STEP_SECONDS - into)).await;
    }
}
