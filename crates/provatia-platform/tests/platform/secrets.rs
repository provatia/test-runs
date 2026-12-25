//! The secrets of a staff member's life, from their invitation to their
//! reset and after: no answer but the one that discloses a secret, no log
//! record, and no row of the database holds it.

use std::fmt::Write as _;

use provatia_api::secret_digest;
use provatia_platform::access::Role;
use provatia_platform::staff::totp::TotpSecret;
use provatia_service_testing::http_client;
use reqwest::header::{AUTHORIZATION, CONTENT_TYPE, COOKIE, ORIGIN, SET_COOKIE};
use reqwest::{Method, RequestBuilder, StatusCode, Url};
use serde_json::{Value, json};

use crate::instance::{Answer, Instance, PUBLIC_URL, SendChecked, Served, code_now, disclosed};
use crate::support::{KERNEL, move_codes_back, published_entries};

/// The name of the staff session cookie.
const SESSION_COOKIE: &str = "__Host-provatia-staff-session";

/// The name of the device cookie.
const DEVICE_COOKIE: &str = "__Host-provatia-device";

/// The email address of the staff member whose life the test follows.
const ANI: &str = "ani@example.org";

/// A staff member's life on a served instance: every answer they and
/// their administrator received, each with the secrets it discloses, and
/// every secret of theirs.
struct Life<'a> {
    instance: &'a Instance,
    url: Url,
    /// The administrator's staff session.
    administrator: String,
    answers: Vec<Received>,
    secrets: Vec<Secret>,
}

/// An answer, as text, with the secrets it discloses.
struct Received {
    what: &'static str,
    text: String,
    discloses: Vec<String>,
}

/// A secret of the staff member, and what it is.
struct Secret {
    what: &'static str,
    value: String,
    /// Whether it is a one-time password, 6 digits, which is found only
    /// where no digit, letter, or point is beside it.
    code: bool,
}

impl Life<'_> {
    /// A request with `method` to `path` on the served instance.
    fn request(&self, method: Method, path: &str) -> RequestBuilder {
        http_client().request(method, self.url.join(path).expect("a path"))
    }

    /// A request with `method` to `path` with the staff session `session`,
    /// from the assessment platform's own origin.
    fn with_session(&self, method: Method, path: &str, session: &str) -> RequestBuilder {
        self.request(method, path)
            .header(COOKIE, format!("{SESSION_COOKIE}={session}"))
            .header(ORIGIN, PUBLIC_URL.trim_end_matches('/'))
    }

    /// A request of the administrator with `method` to `path`.
    fn as_administrator(&self, method: Method, path: &str) -> RequestBuilder {
        self.with_session(method, path, &self.administrator)
    }

    /// A request to `path` with the sign-in link of the secret `link`.
    fn with_link(&self, path: &str, link: &str) -> RequestBuilder {
        self.request(Method::POST, path)
            .header(AUTHORIZATION, format!("Bearer {link}"))
    }

    /// Sends `request`, keeps its answer, which discloses no secret, and
    /// returns it.
    async fn send(&mut self, what: &'static str, request: RequestBuilder) -> Answer {
        let answer = request.send_checked().await;
        let mut text = format!("{}\n", answer.status());
        for (name, value) in answer.headers() {
            // Writing to a String does not fail.
            let _ = writeln!(
                text,
                "{name}: {}",
                String::from_utf8_lossy(value.as_bytes())
            );
        }
        text.push_str(answer.text());
        self.answers.push(Received {
            what,
            text,
            discloses: Vec::new(),
        });
        answer
    }

    /// Records `value` as a secret of the staff member that the last answer
    /// disclosed.
    fn disclosed(&mut self, what: &'static str, value: &str) {
        self.secret(what, value);
        self.answers
            .last_mut()
            .expect("an answer")
            .discloses
            .push(value.to_owned());
    }

    /// Records `value` as a secret of the staff member.
    fn secret(&mut self, what: &'static str, value: &str) {
        self.secrets.push(Secret {
            what,
            value: value.to_owned(),
            code: false,
        });
    }

    /// The code `totp_secret` gives now, recorded as a secret, once the
    /// codes of the last steps may be accepted again.
    async fn code(&mut self, totp_secret: &TotpSecret) -> String {
        move_codes_back(self.instance, ANI).await;
        let code = code_now(totp_secret);
        self.secrets.push(Secret {
            what: "a one-time password",
            value: code.clone(),
            code: true,
        });
        code
    }

    /// Sets `password` and enrols through the sign-in link of the secret
    /// `link`, and returns the two-step verification secret and the device
    /// cookie the enrolment gives.
    async fn enroll(&mut self, link: &str, password: &str) -> (TotpSecret, String) {
        let set = self
            .send(
                "setting a password",
                self.with_link("/v1/sign-in-link/password", link)
                    .json(&json!({ "password": password })),
            )
            .await;
        assert_eq!(set.status(), StatusCode::NO_CONTENT);
        let enrollment: Value = self
            .send(
                "starting an enrolment",
                self.with_link("/v1/sign-in-link/enrollment", link),
            )
            .await
            .json();
        let totp_secret = disclosed(&enrollment);
        self.disclosed(
            "a two-step verification secret",
            enrollment["secret"].as_str().expect("a secret"),
        );
        self.disclosed(
            "a two-step verification key URI",
            enrollment["key_uri"].as_str().expect("a key URI"),
        );
        let code = code_now(&totp_secret);
        self.secrets.push(Secret {
            what: "a one-time password",
            value: code.clone(),
            code: true,
        });
        let confirmed = self
            .send(
                "confirming an enrolment",
                self.with_link("/v1/sign-in-link/enrollment/confirmation", link)
                    .json(&json!({ "code": code })),
            )
            .await;
        assert_eq!(confirmed.status(), StatusCode::NO_CONTENT);
        let device = cookie_of(&confirmed, DEVICE_COOKIE);
        self.disclosed("a device cookie", &device);
        (totp_secret, device)
    }

    /// Signs in with `password` and the code `totp_secret` gives, from the
    /// browser of the device cookie `device`, and returns the staff session.
    async fn sign_in(&mut self, password: &str, totp_secret: &TotpSecret, device: &str) -> String {
        let code = self.code(totp_secret).await;
        let signed_in = self
            .send(
                "signing in",
                self.request(Method::POST, "/v1/sign-in")
                    .header(COOKIE, format!("{DEVICE_COOKIE}={device}"))
                    .json(&json!({ "email_address": ANI, "password": password, "code": code })),
            )
            .await;
        assert_eq!(signed_in.status(), StatusCode::NO_CONTENT);
        let session = cookie_of(&signed_in, SESSION_COOKIE);
        self.disclosed("a staff session", &session);
        self.disclosed("a device cookie", &cookie_of(&signed_in, DEVICE_COOKIE));
        session
    }

    /// The staff member's life from their invitation to their first
    /// sign-out: created and retrieved, enrolled, a failed sign-in and a
    /// sign-in, and a change of password. Returns their identifier.
    async fn invitation_to_sign_out(&mut self) -> String {
        let created: Value = self
            .send(
                "creating the staff member",
                self.as_administrator(Method::POST, "/v1/staff-members")
                    .json(&json!({
                        "email_address": ANI,
                        "display_name": "Ani Wijaya",
                        "roles": ["marker"],
                    })),
            )
            .await
            .json();
        let ani = created["staff_member"]["id"]
            .as_str()
            .expect("an identifier")
            .to_owned();
        let invitation = created["invitation_link"]
            .as_str()
            .expect("a link")
            .to_owned();
        self.disclosed("an invitation link", &invitation);
        self.disclosed("an invitation link's secret", fragment(&invitation));
        let retrieved: Value = self
            .send(
                "retrieving the staff member invited",
                self.as_administrator(Method::GET, &format!("/v1/staff-members/{ani}")),
            )
            .await
            .json();
        assert_eq!(retrieved["sign_in_link"]["kind"], "invitation");
        assert_eq!(retrieved["enrolled"], false);

        let imported = self
            .send(
                "importing a staff member",
                self.as_administrator(Method::POST, "/v1/staff-members/import")
                    .header(CONTENT_TYPE, "text/csv")
                    .body(
                        "name,email_address,roles,examination,room\n\
                         Budi Santoso,budi@example.org,marker,,\n",
                    ),
            )
            .await;
        let [[link]] = &imported.columns(["invitation_link"])[..] else {
            panic!("the file holds one link: {}", imported.text());
        };
        self.disclosed("an imported staff member's link", link);
        self.disclosed("an imported staff member's secret", fragment(link));

        let (totp_secret, device) = self
            .enroll(fragment(&invitation), "pertama lima belas huruf")
            .await;
        self.secrets.push(Secret {
            what: "a one-time password",
            value: "000000".to_owned(),
            code: true,
        });
        let failed = self
            .send(
                "a sign-in with a wrong code",
                self.request(Method::POST, "/v1/sign-in").json(&json!({
                    "email_address": ANI, "password": "pertama lima belas huruf", "code": "000000",
                })),
            )
            .await;
        assert_eq!(failed.status(), StatusCode::UNAUTHORIZED);
        let session = self
            .sign_in("pertama lima belas huruf", &totp_secret, &device)
            .await;
        self.send(
            "reading her own staff member",
            self.with_session(Method::GET, "/v1/me", &session),
        )
        .await;
        let code = self.code(&totp_secret).await;
        let changed = self
            .send(
                "changing her password",
                self.with_session(Method::POST, "/v1/me/password", &session)
                    .json(&json!({
                        "current_password": "pertama lima belas huruf",
                        "password": "kedua tujuh belas huruf",
                        "code": code,
                    })),
            )
            .await;
        assert_eq!(changed.status(), StatusCode::NO_CONTENT);
        self.send(
            "signing out",
            self.with_session(Method::POST, "/v1/sign-out", &session),
        )
        .await;

        ani
    }

    /// The staff member's life from the reset of their sign-in: enrolled
    /// again, signed in, deactivated, and activated.
    async fn reset_and_after(&mut self, ani: &str) {
        let reset_link = self
            .send(
                "resetting her sign-in",
                self.as_administrator(Method::POST, &format!("/v1/staff-members/{ani}/reset")),
            )
            .await
            .json::<Value>()["reset_link"]
            .as_str()
            .expect("a reset link")
            .to_owned();
        self.disclosed("a reset link", &reset_link);
        self.disclosed("a reset link's secret", fragment(&reset_link));
        let (totp_secret, device) = self
            .enroll(fragment(&reset_link), "ketiga delapan belas huruf")
            .await;
        self.sign_in("ketiga delapan belas huruf", &totp_secret, &device)
            .await;
        for (what, action) in [
            ("deactivating her", "deactivation"),
            ("activating her", "activation"),
        ] {
            self.send(
                what,
                self.as_administrator(Method::POST, &format!("/v1/staff-members/{ani}/{action}")),
            )
            .await;
        }
        self.send(
            "listing the staff members",
            self.as_administrator(Method::GET, "/v1/staff-members"),
        )
        .await;
    }

    /// Fails unless no answer but the one that disclosed a secret, no log
    /// record of `served`, and no row of the database holds it.
    async fn assert_disclosed_alone(&self, served: &Served) {
        for received in &self.answers {
            for secret in &self.secrets {
                assert!(
                    received.discloses.contains(&secret.value) || !holds(&received.text, secret),
                    "the answer to {} holds {}",
                    received.what,
                    secret.what
                );
            }
        }
        let log = served.log();
        assert!(
            log.iter().any(|line| line.contains("/v1/sign-in")),
            "the log records the sign-ins: {log:?}"
        );
        for line in &log {
            for secret in &self.secrets {
                assert!(
                    !holds(line, secret),
                    "a log record holds {}: {line}",
                    secret.what
                );
            }
        }
        for rows in every_table(self.instance).await {
            for secret in &self.secrets {
                assert!(!holds(&rows, secret), "a row holds {}", secret.what);
            }
        }
    }
}

/// Whether `text` holds `secret`, as it is or, as a column of bytes is
/// written, in hexadecimal, in which a code would be found by chance.
fn holds(text: &str, secret: &Secret) -> bool {
    if !secret.code {
        return text.contains(&secret.value)
            || text.contains(&base16ct::lower::encode_string(secret.value.as_bytes()));
    }
    text.match_indices(&secret.value).any(|(at, found)| {
        let before = text[..at].chars().next_back();
        let after = text[at + found.len()..].chars().next();
        [before, after]
            .into_iter()
            .flatten()
            .all(|beside| !beside.is_ascii_alphanumeric() && beside != '.')
    })
}

/// The value of the cookie `name` an answer sets.
fn cookie_of(answer: &Answer, name: &str) -> String {
    let prefix = format!("{name}=");
    answer
        .headers()
        .get_all(SET_COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .find_map(|value| value.strip_prefix(&prefix))
        .and_then(|rest| rest.split(';').next())
        .expect("the cookie")
        .to_owned()
}

/// The secret of a link, its fragment.
fn fragment(link: &str) -> &str {
    link.split_once('#').expect("a link's secret").1
}

/// The text of the rows of each table of the database of `instance`, in
/// which a column of bytes is written in hexadecimal.
async fn every_table(instance: &Instance) -> Vec<String> {
    sqlx::query_scalar(
        "SELECT query_to_xml(
                  format('SELECT row_to_json(rows) FROM %I.%I AS rows', table_schema, table_name),
                  true, false, ''
                )::text
         FROM information_schema.tables
         WHERE table_schema = 'public' AND table_type = 'BASE TABLE'",
    )
    .fetch_all(&instance.database.pool)
    .await
    .expect("the rows")
}

/// platform/staff#Staff member listed after an invitation
#[tokio::test]
async fn no_answer_log_record_or_row_holds_a_staff_members_secret_but_the_answer_that_discloses_it()
{
    let instance = Instance::start(KERNEL).await;
    let organization = instance.database.store_organization("Northfield").await;
    let administrator = instance
        .staff_session(organization, "rina@example.org", &[Role::Administrator])
        .await;
    let served = Served::start(
        &instance.database,
        env!("CARGO_BIN_EXE_provatia-platform"),
        KERNEL,
        &[],
    )
    .await;
    let mut life = Life {
        instance: &instance,
        url: served.url().clone(),
        administrator,
        answers: Vec::new(),
        secrets: Vec::new(),
    };
    for password in [
        "pertama lima belas huruf",
        "kedua tujuh belas huruf",
        "ketiga delapan belas huruf",
    ] {
        life.secret("a password", password);
    }

    let ani = life.invitation_to_sign_out().await;
    life.reset_and_after(&ani).await;
    life.assert_disclosed_alone(&served).await;
}

/// platform/operations#Copy of the database without its secrets
#[tokio::test]
async fn no_row_holds_the_secret_of_a_platform_credential_or_an_entry_token() {
    let (instance, organization, _, entries) = published_entries(KERNEL, 1).await;
    let administrator = instance
        .staff_session(organization, "rina@example.org", &[Role::Administrator])
        .await;
    let issued: Value = instance
        .platform_credential(&administrator, &["examinations:read"])
        .await;
    let entered: Value = instance
        .request(Method::POST, "/v1/entry")
        .json(&json!({ "access_code": entries[0].1 }))
        .send_checked()
        .await
        .json();

    let tables = every_table(&instance).await;

    for (secret, stored) in [
        (&issued["secret"], "platform_credentials"),
        (&entered["entry_token"], "entry_tokens"),
    ] {
        let secret = secret.as_str().expect("a secret");
        // What the secret is after the identifier of its organisation.
        let random = secret.rsplit('_').next().expect("the secret's end");
        let digest = base16ct::lower::encode_string(&secret_digest(secret));
        assert!(
            tables.iter().any(|rows| rows.contains(&digest)),
            "{stored} holds the digest"
        );
        for held in [random, &base16ct::lower::encode_string(random.as_bytes())] {
            assert!(
                tables.iter().all(|rows| !rows.contains(held)),
                "a row holds the secret of {stored}"
            );
        }
    }
}
