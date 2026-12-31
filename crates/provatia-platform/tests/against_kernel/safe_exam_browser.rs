//! Examinations taken in Safe Exam Browser: their keys and configuration,
//! the check of each request of their entries, and the suspension of an
//! attempt that a request from another browser reaches. No test runs the
//! browser itself: each computes the hashes the browser sends, as its
//! developer page "Config Key" defines them.

use std::io::Read;

use flate2::read::GzDecoder;
use provatia_kernel_client::{AttemptId, AttemptState};
use provatia_kernel_testing::recording::RecordingProxy;
use provatia_platform::id::EntryId;
use provatia_service_testing::http_client;
use reqwest::{Method, RequestBuilder, StatusCode};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::support::{
    Published, Unserved, access_codes, download_configuration, examination_package,
    examination_with_entries, from_now, list_keys, open_window, pass, publish, run_queue,
    signed_in, timed_package,
};
use provatia_platform::access::Role;

use crate::blind_marking::spoken_package;
use crate::context::invalid_fields;
use crate::instance::{Answer, Instance, SendChecked};

/// A Browser Exam Key of the tests: the SHA-256 of `browser`.
const BROWSER_EXAM_KEY: &str = "d4c3e8a11256ab82a4fc72560eb4a2b0e87bad820c290dd9b03616de240aa6db";
/// The Browser Exam Key of another version of the browser: the SHA-256 of
/// `other`.
const OTHER_KEY: &str = "d9298a10d1b0735837dc4bd85dac641b0f3cef27a47e5d53a54f2f3f5b2fcffa";
/// The Browser Exam Key of a version added during the window: the SHA-256
/// of `config`.
const NEW_KEY: &str = "b79606fb3afea5bd1609ed40b622142f1c98125abcfe89a76a661b0e8e343910";

/// The page of the candidate interface the browser shows.
const PAGE: &str = "https://platform.example/candidate/";

/// The SHA-256, in lower-case hexadecimal, of `address` followed by `key`.
fn hash(address: &str, key: &str) -> String {
    base16ct::lower::encode_string(&Sha256::digest(format!("{address}{key}")))
}

/// `request`, to `address`, as Safe Exam Browser for Windows sends it, with
/// the Config Key `config_key` and the Browser Exam Key `key`; or as an
/// ordinary browser sends it, without `key`.
fn from_browser(
    request: RequestBuilder,
    address: &str,
    keys: Option<(&str, &str)>,
) -> RequestBuilder {
    match keys {
        Some((config_key, key)) => request
            .header("X-SafeExamBrowser-ConfigKeyHash", hash(address, config_key))
            .header("X-SafeExamBrowser-RequestHash", hash(address, key)),
        None => request,
    }
}

/// An examination of a test of 50 minutes taken in Safe Exam Browser, its
/// window open, with `entries` entries, published, and its Config Key.
async fn published(entries: usize, members: &Value) -> (Published, String) {
    published_of((&timed_package(1..=2, 3_000), entries), members).await
}

/// As [`published`], of the test and with the entries of `content`.
async fn published_of(
    content: (&[(String, Vec<u8>)], usize),
    members: &Value,
) -> (Published, String) {
    let mut given = open_window();
    given["safe_exam_browser"] = json!(true);
    given["browser_exam_keys"] = json!([BROWSER_EXAM_KEY, OTHER_KEY]);
    for (name, value) in members.as_object().into_iter().flatten() {
        given[name] = value.clone();
    }
    let published = Published::of_members(content, &given).await;
    let config_key = published.read().await["config_key"]
        .as_str()
        .expect("a Config Key")
        .to_owned();
    (published, config_key)
}

impl Published {
    /// The answer to the access code of `entry` entered in a browser that
    /// sends the hashes of `keys`, or none.
    async fn enter_from(&self, entry: EntryId, keys: Option<(&str, &str)>) -> Answer {
        let (_, code) = self
            .codes
            .iter()
            .find(|(coded, _)| *coded == entry)
            .expect("the entry has a code");
        self.candidate_request(Method::POST, "/v1/entry", None, keys)
            .json(&json!({ "access_code": code }))
            .send_checked()
            .await
    }

    /// A request of the candidate to `path`, with the entry token `token`
    /// when given, from a browser that sends the hashes of `keys`, or none.
    fn candidate_request(
        &self,
        method: Method,
        path: &str,
        token: Option<&str>,
        keys: Option<(&str, &str)>,
    ) -> RequestBuilder {
        let address = self.instance.url().join(path).expect("a path");
        let mut request = self.instance.request(method, path);
        if let Some(token) = token {
            request = request.bearer_auth(token);
        }
        from_browser(request, address.as_str(), keys)
    }
}

/// The JSON of `answer`, with its status checked against `status`.
fn answered(answer: &Answer, status: StatusCode) -> Value {
    assert_eq!(answer.status(), status, "{}", answer.text());
    answer.json()
}

/// The entry token of `entry`, entered from Safe Exam Browser and admitted,
/// the candidate session token of its attempt, which its candidate starts
/// there, and the attempt.
async fn taking(
    published: &Published,
    entry: EntryId,
    config_key: &str,
) -> (String, String, String) {
    let keys = Some((config_key, BROWSER_EXAM_KEY));
    let entered = answered(
        &published.enter_from(entry, keys).await,
        StatusCode::CREATED,
    );
    let token = entered["entry_token"]
        .as_str()
        .expect("an entry token")
        .to_owned();
    assert_eq!(published.admit(entry).await.status(), StatusCode::OK);
    let started = published
        .candidate_request(Method::POST, "/v1/entry/attempts", Some(&token), keys)
        .send_checked()
        .await;
    let access = answered(&started, StatusCode::OK);
    let text = |member: &str| access[member].as_str().expect("a member").to_owned();
    (token, text("candidate_session_token"), text("attempt"))
}

/// The kernel's answer to a request of the candidate of `token` to the
/// path of `segments`, from the page of Safe Exam Browser whose JavaScript
/// API gives the hashes of `config_key` and `key`.
async fn to_kernel(
    token: &str,
    (method, segments): (Method, &[&str]),
    (config_key, key): (&str, &str),
    body: Option<Value>,
) -> Value {
    let mut url = provatia_kernel_testing::kernel_url();
    url.path_segments_mut()
        .expect("a base URL")
        .pop_if_empty()
        .extend(segments);
    let mut request = http_client()
        .request(method, url)
        .bearer_auth(token)
        .header("Safe-Exam-Browser-Page", PAGE)
        .header("Safe-Exam-Browser-Config-Key-Hash", hash(PAGE, config_key))
        .header("Safe-Exam-Browser-Request-Hash", hash(PAGE, key));
    if let Some(body) = body {
        request = request.json(&body);
    }
    let answer = request.send().await.expect("an answer from the kernel");
    assert_eq!(answer.status(), StatusCode::OK);
    answer.json().await.expect("a JSON answer")
}

/// The entry of `entry`, as the observation of the examination gives it.
async fn observed(published: &Published, entry: EntryId) -> Value {
    let page = published
        .instance
        .get(
            &format!("/v1/examinations/{}/observation", published.examination),
            &published.session,
        )
        .await;
    assert_eq!(page.status(), StatusCode::OK, "{}", page.text());
    let page: Value = page.json();
    page["data"]
        .as_array()
        .expect("the entries")
        .iter()
        .find(|observed| observed["id"] == entry.to_string())
        .cloned()
        .expect("the entry is observed")
}

/// platform/safe-exam-browser#Examination taken in Safe Exam Browser
/// platform/safe-exam-browser#Config Key computed by the assessment platform
#[tokio::test]
async fn a_publication_gives_the_delivery_the_config_key_and_the_browser_exam_keys() {
    let (published, config_key) = published(1, &json!({})).await;
    let delivery = published
        .kernel
        .get_delivery(&published.delivery)
        .await
        .expect("the delivery");
    let keys = delivery
        .safe_exam_browser
        .expect("the keys of the delivery");
    assert_eq!(
        (keys.config_key.as_str(), keys.browser_exam_keys.as_slice()),
        (
            config_key.as_str(),
            [BROWSER_EXAM_KEY, OTHER_KEY].map(str::to_owned).as_slice()
        )
    );
    let xml = configuration(&published).await;
    assert!(
        xml.contains("<key>startURL</key><string>https://platform.example/candidate/</string>"),
        "{xml}"
    );
    assert!(
        !xml.contains("Candidate 1") && !xml.contains("2027-"),
        "{xml}"
    );
}

/// platform/safe-exam-browser#Examination with a device check of the microphone
#[tokio::test]
async fn the_configuration_allows_the_microphone_where_the_device_check_records_the_voice() {
    let (sound, _) = published(1, &json!({ "device_check": "sound" })).await;
    let (voice, _) = published(1, &json!({ "device_check": "sound_and_microphone" })).await;

    assert_microphone(&sound, false).await;
    assert_microphone(&voice, true).await;
}

/// platform/safe-exam-browser#Examination with a spoken answer
/// platform/safe-exam-browser#Examination with another custom interaction
#[tokio::test]
async fn the_configuration_allows_the_microphone_where_a_question_records_an_answer() {
    let recording = spoken_package();
    let of_another_type: Vec<_> = recording
        .iter()
        .map(|(path, bytes)| {
            let text = str::from_utf8(bytes).expect("the package holds text alone");
            let dial = text.replace(
                "urn:provatia:interaction:recording",
                "urn:fdc:example.org:dial",
            );
            (path.clone(), dial.into_bytes())
        })
        .collect();

    let (spoken, _) = published_of((&recording, 1), &json!({})).await;
    let (dial, _) = published_of((&of_another_type, 1), &json!({})).await;

    assert_microphone(&spoken, true).await;
    assert_microphone(&dial, false).await;
}

/// Asserts that the configuration of the examination of `published` allows
/// the microphone when `is_allowed`, and never the camera.
async fn assert_microphone(published: &Published, is_allowed: bool) {
    let xml = configuration(published).await;
    let microphone = format!("<key>browserMediaCaptureMicrophone</key><{is_allowed}/>");
    let camera = "<key>browserMediaCaptureCamera</key><false/>";
    assert!(xml.contains(&microphone) && xml.contains(camera), "{xml}");
}

/// platform/safe-exam-browser#Examination with a file to hand in
/// platform/safe-exam-browser#Examination without a file to hand in
#[tokio::test]
async fn the_configuration_lets_candidates_choose_a_file_where_a_question_asks_for_one() {
    let (with_upload, _) = published_of((&examination_package(&[]), 1), &json!({})).await;
    let (without, _) = published(1, &json!({})).await;

    for (published, is_allowed) in [(&with_upload, true), (&without, false)] {
        let xml = configuration(published).await;
        for key in ["allowUploads", "allowCustomDownUploadLocation"] {
            let setting = format!("<key>{key}</key><{is_allowed}/>");
            assert!(xml.contains(&setting), "{setting}: {xml}");
        }
    }
}

/// The configuration of the examination of `published`, as staff download
/// it, in XML.
async fn configuration(published: &Published) -> String {
    let file = published
        .instance
        .get(
            &format!(
                "/v1/examinations/{}/safe-exam-browser-configuration",
                published.examination
            ),
            &published.session,
        )
        .await;
    settings(&file)
}

/// The settings of the configuration file `file`, in XML.
fn settings(file: &Answer) -> String {
    assert_eq!(
        (file.status(), file.content_type()),
        (StatusCode::OK, "application/seb")
    );
    let mut plain = Vec::new();
    GzDecoder::new(file.body())
        .read_to_end(&mut plain)
        .expect("the file is gzip");
    let mut xml = String::new();
    GzDecoder::new(plain.strip_prefix(b"plnd").expect("plain data"))
        .read_to_string(&mut xml)
        .expect("the plain data is gzip");
    xml
}

/// The quit password of `examination`, as `session` reads it.
async fn quit_password(instance: &Instance, session: &str, examination: &str) -> String {
    let read = instance
        .get(
            &format!("/v1/examinations/{examination}/safe-exam-browser-quit-password"),
            session,
        )
        .await;
    answered(&read, StatusCode::OK)["quit_password"]
        .as_str()
        .expect("a quit password")
        .to_owned()
}

/// platform/safe-exam-browser#Request from Safe Exam Browser
/// platform/safe-exam-browser#Browser of another version
/// platform/safe-exam-browser#Code entered in an ordinary browser
/// platform/safe-exam-browser#Browser open for another examination
/// platform/safe-exam-browser#Neighbour's code typed in an ordinary browser
#[tokio::test]
async fn an_access_code_is_accepted_from_the_browser_and_refused_from_any_other() {
    let (published, config_key) = published(2, &json!({})).await;
    let entry = published.entry();
    // The Config Key of another examination, and the key of another version.
    for (keys, is_given) in [
        (None, true),
        (Some((NEW_KEY, BROWSER_EXAM_KEY)), true),
        (Some((config_key.as_str(), NEW_KEY)), false),
    ] {
        let refused = answered(
            &published.enter_from(entry, keys).await,
            StatusCode::FORBIDDEN,
        );
        assert_eq!(refused["code"], "safe_exam_browser_required");
        let address = refused["configuration"].as_str();
        assert_eq!(address.is_some(), is_given, "{refused}");
        assert!(address.is_none_or(|address| {
            address.starts_with("https://platform.example/v1/safe-exam-browser-configurations/")
        }));
    }
    assert_eq!(observed(&published, entry).await["state"], "absent");
    let (_, session_token, attempt) = taking(&published, entry, &config_key).await;
    let neighbour = answered(
        &published.enter_from(entry, None).await,
        StatusCode::FORBIDDEN,
    );
    assert_eq!(neighbour["code"], "safe_exam_browser_required");
    let state = to_kernel(
        &session_token,
        (Method::GET, &["v1", "attempts", &attempt, "state"]),
        (&config_key, BROWSER_EXAM_KEY),
        None,
    )
    .await;
    assert_eq!(state["state"], "in_progress");
}

/// platform/safe-exam-browser#Configuration served within its time
/// platform/safe-exam-browser#Address guessed
#[tokio::test]
async fn the_configuration_is_served_at_the_address_a_refusal_gives() {
    let (published, _) = published(1, &json!({})).await;
    let refused = answered(
        &published.enter_from(published.entry(), None).await,
        StatusCode::FORBIDDEN,
    );
    let address = refused["configuration"].as_str().expect("an address");
    let path = address
        .strip_prefix("https://platform.example")
        .expect("an address of the platform");
    let served = published
        .instance
        .request(Method::GET, path)
        .send_checked()
        .await;
    assert_eq!(
        (served.status(), served.content_type()),
        (StatusCode::OK, "application/seb")
    );
    let (signed, last) = path.split_at(path.len() - 1);
    let guessed = format!("{signed}{}", if last == "0" { "1" } else { "0" });
    let refused = published
        .instance
        .request(Method::GET, &guessed)
        .send_checked()
        .await;
    assert_eq!(refused.status(), StatusCode::NOT_FOUND);
}

/// platform/safe-exam-browser#Draft without a key
/// platform/safe-exam-browser#Keys computed before the publication
/// platform/safe-exam-browser#No Browser Exam Key
/// platform/safe-exam-browser#Password of the configuration
/// platform/safe-exam-browser#Candidate taken ill
#[tokio::test]
async fn a_draft_listing_no_key_is_downloaded_keyed_and_published_with_the_configuration_downloaded()
 {
    let (instance, session, _) = signed_in(&[Role::Author, Role::Invigilator]).await;
    let mut members = open_window();
    members["safe_exam_browser"] = json!(true);
    let examination = examination_with_entries(
        &instance,
        &session,
        (&timed_package(1..=2, 3_000), 1),
        &members,
    )
    .await;
    let downloaded = download_configuration(&instance, &session, &examination).await;
    // Drawn for the download, which nobody read it before.
    let password = quit_password(&instance, &session, &examination).await;
    let xml = settings(&downloaded);
    for setting in [
        "<key>allowQuit</key><true/>".to_owned(),
        format!(
            "<key>hashedQuitPassword</key><string>{}</string>",
            hash(&password, "")
        ),
        "<key>quitURLConfirm</key><false/>".to_owned(),
    ] {
        assert!(xml.contains(&setting), "{setting}: {xml}");
    }
    assert!(!xml.contains(&password), "{xml}");
    let refused = publish(&instance, &session, &examination).await;
    assert_eq!(invalid_fields(&refused), ["/browser_exam_keys"]);
    let keys = json!([BROWSER_EXAM_KEY]);
    let keyed = list_keys(&instance, &session, &examination, &keys).await;
    assert_eq!(keyed.status(), StatusCode::OK, "{}", keyed.text());
    let published = publish(&instance, &session, &examination).await;
    assert_eq!(published.status(), StatusCode::OK, "{}", published.text());
    let served = download_configuration(&instance, &session, &examination).await;
    assert_eq!(
        served.body(),
        downloaded.body(),
        "the configuration published is the one downloaded"
    );
    assert_eq!(
        quit_password(&instance, &session, &examination).await,
        password
    );
    let config_key = published.json::<Value>()["config_key"]
        .as_str()
        .expect("a Config Key")
        .to_owned();
    let (_, code) = access_codes(&instance, &session, &examination)
        .await
        .pop()
        .expect("a code");
    let address = instance.url().join("/v1/entry").expect("a path");
    let entered = from_browser(
        instance.request(Method::POST, "/v1/entry"),
        address.as_str(),
        Some((&config_key, BROWSER_EXAM_KEY)),
    )
    .json(&json!({ "access_code": code }))
    .send_checked()
    .await;
    assert_eq!(
        answered(&entered, StatusCode::CREATED)["candidate_entry"]["state"],
        "waiting"
    );
}

/// A draft that lists two Browser Exam Keys computed from its configuration.
async fn draft_with_keys(instance: &Instance, session: &str) -> String {
    let mut members = open_window();
    members["safe_exam_browser"] = json!(true);
    members["browser_exam_keys"] = json!([BROWSER_EXAM_KEY, OTHER_KEY]);
    let content = (&timed_package(1..=2, 3_000)[..], 1);
    examination_with_entries(instance, session, content, &members).await
}

/// Gives `examination` the device check `check`.
async fn check_devices(instance: &Instance, session: &str, examination: &str, check: &str) {
    instance
        .patch(
            &format!("/v1/examinations/{examination}"),
            session,
            &json!({ "device_check": check }),
        )
        .await
        .json_with(StatusCode::OK);
}

/// platform/safe-exam-browser#Device check turned on after the key
/// platform/safe-exam-browser#Device check turned on before the key was listed
#[tokio::test]
async fn an_examination_is_published_with_the_configuration_its_keys_were_computed_from_alone() {
    let (instance, session, _) = signed_in(&[Role::Author, Role::Invigilator]).await;
    let examination = draft_with_keys(&instance, &session).await;

    check_devices(&instance, &session, &examination, "sound_and_microphone").await;
    let refused = publish(&instance, &session, &examination).await;
    assert_eq!(invalid_fields(&refused), ["/browser_exam_keys"]);
    list_keys(&instance, &session, &examination, &json!([NEW_KEY]))
        .await
        .json_with(StatusCode::OK);
    let refused = publish(&instance, &session, &examination).await;
    assert_eq!(invalid_fields(&refused), ["/browser_exam_keys"]);

    check_devices(&instance, &session, &examination, "none").await;
    let published = publish(&instance, &session, &examination).await;
    assert_eq!(published.status(), StatusCode::OK, "{}", published.text());
}

/// platform/safe-exam-browser#Old key beside a new one
#[tokio::test]
async fn a_key_of_an_earlier_configuration_is_not_listed_again_once_another_is_downloaded() {
    let (instance, session, _) = signed_in(&[Role::Author, Role::Invigilator]).await;
    let examination = draft_with_keys(&instance, &session).await;
    check_devices(&instance, &session, &examination, "sound_and_microphone").await;
    download_configuration(&instance, &session, &examination).await;
    let path = format!("/v1/examinations/{examination}");
    let before = instance.read(&path, &session).await;

    let both = json!([NEW_KEY, OTHER_KEY]);
    let refused = list_keys(&instance, &session, &examination, &both).await;

    assert_eq!(invalid_fields(&refused), ["/browser_exam_keys/1"]);
    assert_eq!(instance.read(&path, &session).await, before);
    list_keys(&instance, &session, &examination, &json!([NEW_KEY]))
        .await
        .json_with(StatusCode::OK);
    let published = publish(&instance, &session, &examination).await;
    assert_eq!(published.status(), StatusCode::OK, "{}", published.text());
}

/// platform/safe-exam-browser#Configuration asked for the day before
/// platform/safe-exam-browser#Computers of a laboratory prepared
#[tokio::test]
async fn others_than_its_writers_are_served_the_configuration_from_30_minutes_before_the_opening() {
    let mut members = open_window();
    members["opens_at"] = json!(from_now(time::Duration::minutes(25)));
    members["safe_exam_browser"] = json!(true);
    members["browser_exam_keys"] = json!([BROWSER_EXAM_KEY]);
    let published = Published::by_administrator((&timed_package(1..=2, 3_000), 1), &members).await;
    let config_key = published.read().await["config_key"]
        .as_str()
        .expect("a Config Key")
        .to_owned();
    let issued = published
        .instance
        .post(
            "/v1/platform-credentials",
            &published.session,
            &json!({ "name": "Laboratory", "scopes": ["examinations:read"] }),
        )
        .await
        .json_with(StatusCode::CREATED);
    let reader = issued["secret"].as_str().expect("a secret").to_owned();
    let path = format!(
        "/v1/examinations/{}/safe-exam-browser-configuration",
        published.examination
    );
    let download = || {
        published
            .instance
            .request(Method::GET, &path)
            .bearer_auth(&reader)
            .send_checked()
    };
    assert_eq!(download().await.status(), StatusCode::OK);
    // 35 minutes before the opening: the window 10 minutes later, as no test
    // may wait for it.
    sqlx::query(
        "UPDATE examinations
         SET opens_at = opens_at + interval '10 minutes', closes_at = closes_at + interval '10 minutes'",
    )
    .execute(&published.instance.database.pool)
    .await
    .expect("the window 10 minutes later");
    let refused = download().await;
    assert_eq!(refused.status(), StatusCode::CONFLICT);
    assert_eq!(refused.json::<Value>()["code"], "configuration_not_served");
    pass(&published.instance, time::Duration::minutes(36)).await;
    let entered = published
        .enter_from(published.entry(), Some((&config_key, BROWSER_EXAM_KEY)))
        .await;
    assert_eq!(
        answered(&entered, StatusCode::CREATED)["candidate_entry"]["state"],
        "waiting"
    );
}

/// platform/safe-exam-browser#No Browser Exam Key
/// platform/safe-exam-browser#Key of a new version added during the window
#[tokio::test]
async fn a_key_added_during_the_window_is_accepted_by_both_services_and_the_last_one_stays() {
    let (published, config_key) = published(1, &json!({})).await;
    let removed = published.change(&json!({ "browser_exam_keys": [] })).await;
    assert_eq!(removed.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let refused: Value = removed.json();
    assert_eq!(refused["errors"][0]["field"], "/browser_exam_keys");
    let changed = published
        .change(&json!({ "browser_exam_keys": [BROWSER_EXAM_KEY, OTHER_KEY, NEW_KEY] }))
        .await;
    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
    let entry = published.entry();
    let keys = Some((config_key.as_str(), NEW_KEY));
    let entered = answered(
        &published.enter_from(entry, keys).await,
        StatusCode::CREATED,
    );
    let token = entered["entry_token"].as_str().expect("an entry token");
    assert_eq!(published.admit(entry).await.status(), StatusCode::OK);
    let started = published
        .candidate_request(Method::POST, "/v1/entry/attempts", Some(token), keys)
        .send_checked()
        .await;
    let access = answered(&started, StatusCode::OK);
    to_kernel(
        access["candidate_session_token"].as_str().expect("a token"),
        (
            Method::GET,
            &[
                "v1",
                "attempts",
                access["attempt"].as_str().expect("an attempt"),
                "state",
            ],
        ),
        (&config_key, NEW_KEY),
        None,
    )
    .await;
}

/// platform/safe-exam-browser#Change of the keys whose answer was lost
#[tokio::test]
async fn keys_the_delivery_took_whose_commit_was_lost_are_listed_with_who_gave_them() {
    let (published, _) = published(1, &json!({})).await;
    let database = &published.instance.database;
    let recorded = async || -> i64 {
        sqlx::query_scalar(
            "SELECT count(*) FROM audit_records
             WHERE action = 'examination.update' AND actor = 'staff_member'",
        )
        .fetch_one(&database.pool)
        .await
        .expect("the audit records")
    };
    let before = recorded().await;
    database.fail_commits_writing("examinations").await;
    let failed = published
        .change(&json!({ "browser_exam_keys": [NEW_KEY] }))
        .await;
    database.allow_commits_writing("examinations").await;
    assert_eq!(failed.status(), StatusCode::INTERNAL_SERVER_ERROR);

    // Once the request can no longer be at work, which no test may wait for.
    sqlx::query("UPDATE kernel_requests SET due_at = due_at - interval '5 minutes'")
        .execute(&database.pool)
        .await
        .expect("the request made earlier");
    run_queue(&published).await;

    assert_eq!(
        published.read().await["browser_exam_keys"],
        json!([NEW_KEY])
    );
    assert_eq!(recorded().await, before + 1);
}

/// platform/safe-exam-browser#Attempt continued in an ordinary browser
/// platform/safe-exam-browser#Resumed by the invigilator
#[tokio::test]
async fn an_entry_token_taken_to_another_browser_suspends_the_attempt_until_resumed() {
    let (published, config_key) = published(1, &json!({})).await;
    let entry = published.entry();
    let (token, _, attempt) = taking(&published, entry, &config_key).await;

    let refused = published
        .candidate_request(
            Method::POST,
            "/v1/entry/candidate-session-tokens",
            Some(&token),
            None,
        )
        .send_checked()
        .await;

    assert_eq!(
        answered(&refused, StatusCode::FORBIDDEN)["code"],
        "safe_exam_browser_required"
    );
    let suspended = observed(&published, entry).await;
    assert_eq!(
        (
            &suspended["attempt"]["state"],
            &suspended["attempt"]["suspension_reason"]
        ),
        (&json!("suspended"), &json!("safe_exam_browser_required"))
    );
    let recorded: (i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM interventions WHERE recorded_at IS NOT NULL),
                (SELECT count(*) FROM events WHERE type = 'attempt.suspended')",
    )
    .fetch_one(&published.instance.database.pool)
    .await
    .expect("the records of the suspension");
    assert_eq!(
        recorded,
        (1, 1),
        "the suspension and its event are recorded"
    );
    let left = suspended["attempt"]["remaining_times"][0]["seconds"]
        .as_f64()
        .expect("the seconds left");
    let resumed = published.act(&format!("entries/{entry}/resumption")).await;
    assert_eq!(resumed.status(), StatusCode::OK, "{}", resumed.text());
    let reissued = published
        .candidate_request(
            Method::POST,
            "/v1/entry/candidate-session-tokens",
            Some(&token),
            Some((&config_key, BROWSER_EXAM_KEY)),
        )
        .send_checked()
        .await;
    let access = answered(&reissued, StatusCode::OK);
    let state = to_kernel(
        access["candidate_session_token"].as_str().expect("a token"),
        (Method::GET, &["v1", "attempts", &attempt, "state"]),
        (&config_key, BROWSER_EXAM_KEY),
        None,
    )
    .await;
    assert_eq!(state["state"], "in_progress");
    let now_left = state["remaining_times"][0]["seconds"]
        .as_f64()
        .expect("the seconds left");
    assert!(
        (0.0..60.0).contains(&(left - now_left)),
        "{left} {now_left}"
    );
}

/// platform/invigilation#Attempt the assessment platform suspended
#[tokio::test]
async fn a_report_names_the_assessment_platform_for_a_suspension_it_made() {
    let (published, config_key) = published(1, &json!({})).await;
    let (token, _, _) = taking(&published, published.entry(), &config_key).await;
    let refused = published
        .candidate_request(
            Method::POST,
            "/v1/entry/candidate-session-tokens",
            Some(&token),
            None,
        )
        .send_checked()
        .await;
    assert_eq!(refused.status(), StatusCode::FORBIDDEN);
    assert_eq!(published.close().await.status(), StatusCode::OK);
    published.completed(1).await;

    let report = published
        .instance
        .read(
            &format!("/v1/examinations/{}/report", published.examination),
            &published.session,
        )
        .await;

    let happenings = report["happenings"].as_array().expect("happenings");
    let kinds: Vec<&Value> = happenings.iter().map(|each| &each["type"]).collect();
    assert_eq!(
        kinds,
        [
            "attempt.suspended",
            "examination.closed",
            "examination.closed"
        ]
    );
    assert_eq!(happenings[0]["actor"], "assessment_platform");
}

/// platform/safe-exam-browser#Kernel unreachable at the refusal
#[tokio::test]
async fn a_suspension_the_kernel_could_not_make_is_asked_for_again() {
    let proxy = RecordingProxy::start().await;
    let mut members = open_window();
    members["safe_exam_browser"] = json!(true);
    members["browser_exam_keys"] = json!([BROWSER_EXAM_KEY]);
    let instance = Unserved::new(proxy.url().as_str()).await;
    let published = Published::on(instance, (&timed_package(1..=2, 3_000), 1), &members).await;
    let config_key = published.read().await["config_key"]
        .as_str()
        .expect("a Config Key")
        .to_owned();
    let entry = published.entry();
    let (token, _, attempt) = taking(&published, entry, &config_key).await;
    proxy.stop_after("/never", 0);

    let refused = published
        .candidate_request(
            Method::POST,
            "/v1/entry/candidate-session-tokens",
            Some(&token),
            None,
        )
        .send_checked()
        .await;

    assert_eq!(refused.status(), StatusCode::FORBIDDEN);
    proxy.restart();
    assert_eq!(published.attempts(None).await, [AttemptState::InProgress]);
    sqlx::query("UPDATE interventions SET asked_at = now() - interval '121 seconds'")
        .execute(&published.instance.database.pool)
        .await
        .expect("the suspension asked for earlier");
    run_queue(&published).await;
    let attempt = published
        .kernel
        .get_attempt(&AttemptId::from(attempt))
        .await
        .expect("the attempt");
    assert_eq!(attempt.state, AttemptState::Suspended);
    let recorded: (i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM interventions WHERE recorded_at IS NOT NULL),
                (SELECT count(*) FROM events WHERE type = 'attempt.suspended')",
    )
    .fetch_one(&published.instance.database.pool)
    .await
    .expect("the records of the suspension");
    assert_eq!(
        recorded,
        (1, 1),
        "the suspension and its event are recorded"
    );
}

/// platform/safe-exam-browser#Result read in another browser
#[tokio::test]
async fn a_released_result_is_read_in_any_browser_after_the_close() {
    let mut members = open_window();
    members["safe_exam_browser"] = json!(true);
    members["browser_exam_keys"] = json!([BROWSER_EXAM_KEY]);
    members["candidates_read"] = json!("score");
    let published = Published::by_administrator((&timed_package(1..=2, 3_000), 1), &members).await;
    let config_key = published.read().await["config_key"]
        .as_str()
        .expect("a Config Key")
        .to_owned();
    let entry = published.entry();
    let (_, session_token, attempt) = taking(&published, entry, &config_key).await;
    to_kernel(
        &session_token,
        (Method::POST, &["v1", "attempts", &attempt, "end"]),
        (&config_key, BROWSER_EXAM_KEY),
        Some(json!({})),
    )
    .await;
    published.completed(1).await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let released = published.release(&published.session, None).await;
    assert_eq!(released.status(), StatusCode::OK, "{}", released.text());
    let entered = answered(
        &published.enter_from(entry, None).await,
        StatusCode::CREATED,
    );
    let token = entered["entry_token"].as_str().expect("an entry token");
    let results = published
        .candidate_request(Method::GET, "/v1/entry/results", Some(token), None)
        .send_checked()
        .await;
    assert_eq!(results.status(), StatusCode::OK);
}
