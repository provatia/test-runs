//! An installation whose key is lost, and which goes on under another: what
//! the operator and an administrator replace, and an admission after it.

use provatia_platform::access::Role;
use provatia_platform::configuration;
use provatia_service_testing::http_client;
use reqwest::header::{COOKIE, ORIGIN};
use reqwest::{Method, StatusCode, Url};
use serde_json::{Value, json};

use crate::instance::{
    Instance, PASSWORD, PUBLIC_URL, PlatformDatabase, SendChecked, Served, code_now, disclosed,
    session_of,
};
use crate::support::{
    EXECUTABLE, OTHER_KEY, examination_with_entries, open_window, publish, signed_in, written,
};

/// What the command `arguments` prints when it runs on `database` under
/// [`OTHER_KEY`], with `input` on its standard input.
pub(crate) fn run(database: &PlatformDatabase, arguments: &[&str], input: &str) -> String {
    let output = provatia_service_testing::output_with_input(
        database
            .command(EXECUTABLE, provatia_kernel_testing::kernel_url().as_str())
            .env(configuration::SECRET_KEY, OTHER_KEY)
            .args(arguments),
        format!("{input}\n").into_bytes(),
    )
    .expect("the assessment platform runs and exits");
    let (stdout, stderr) = written(&output);
    assert!(output.status.success(), "{arguments:?}: {stderr}");
    stdout.trim().to_owned()
}

/// The JSON answer of the assessment platform at `url` to a `POST` to
/// `path` with `body`, with `secret`, if any, as a bearer token.
async fn post(url: &Url, path: &str, secret: Option<&str>, body: &Value) -> Value {
    let request = http_client()
        .post(url.join(path).expect("a path"))
        .json(body);
    let answer = match secret {
        Some(secret) => request.bearer_auth(secret),
        None => request,
    }
    .send_checked()
    .await;
    assert!(answer.status().is_success(), "{path}: {}", answer.text());
    if answer.text().is_empty() {
        Value::Null
    } else {
        answer.json()
    }
}

/// The path of the quit password, and the answer that gives it to `session`,
/// of a draft and of a published examination, both taken in Safe Exam
/// Browser.
async fn quit_passwords(instance: &Instance, session: &str) -> [(String, String); 2] {
    let files = provatia_service_testing::content::files();
    let mut members = open_window();
    members["safe_exam_browser"] = json!(true);
    members["browser_exam_keys"] = json!(["0".repeat(64)]);
    let draft = examination_with_entries(instance, session, (&files, 1), &members).await;
    let published = examination_with_entries(instance, session, (&files, 1), &members).await;
    let answer = publish(instance, session, &published).await;
    assert_eq!(answer.status(), StatusCode::OK, "{}", answer.text());
    let read = async |examination: String| {
        let path = format!("/v1/examinations/{examination}/safe-exam-browser-quit-password");
        let answer = instance
            .with_session(Method::GET, &path, session)
            .send_checked()
            .await;
        assert_eq!(answer.status(), StatusCode::OK, "{}", answer.text());
        (path, answer.text().to_owned())
    };
    [read(draft).await, read(published).await]
}

/// platform/operations#Installation that goes on under another key
/// platform/operations#Start code after the loss of the key
/// platform/operations#Quit passwords sealed under a lost key
#[tokio::test]
async fn an_installation_whose_key_is_lost_admits_a_candidate_under_another() {
    let (instance, session, credential) = signed_in(&[Role::Administrator]).await;
    let files = provatia_service_testing::content::files();
    let mut window = open_window();
    window["start_code_minutes"] = json!(15);
    let examination = examination_with_entries(&instance, &session, (&files, 1), &window).await;
    let published = publish(&instance, &session, &examination).await;
    assert_eq!(published.status(), StatusCode::OK);
    let released = instance
        .with_session(
            Method::POST,
            &format!("/v1/examinations/{examination}/start-code"),
            &session,
        )
        .send_checked()
        .await;
    assert_eq!(released.status(), StatusCode::OK, "{}", released.text());
    let [(of_draft, before), (of_published, _)] = quit_passwords(&instance, &session).await;
    let organization: String = {
        let listed = instance
            .database
            .command(EXECUTABLE, provatia_kernel_testing::kernel_url().as_str())
            .args(["organization", "list"])
            .output()
            .expect("the organisations are listed");
        let listed: Value = serde_json::from_slice(&listed.stdout).expect("an organisation");
        listed["id"].as_str().expect("an identifier").to_owned()
    };
    let database = instance.into_database();

    run(&database, &["replace-lost-key"], "");
    run(
        &database,
        &[
            "organization",
            "replace-credential",
            "--organization",
            &organization,
        ],
        &credential.secret,
    );
    let link = run(
        &database,
        &["staff", "reset", "--email-address", "rina@example.org"],
        "",
    );
    let served = Served::start(
        &database,
        EXECUTABLE,
        provatia_kernel_testing::kernel_url().as_str(),
        &[(configuration::SECRET_KEY, OTHER_KEY)],
    )
    .await;

    let url = served.url();
    let session = signed_in_with(url, &link, &database).await;
    let ask = async |method: Method, path: &str| {
        http_client()
            .request(method, url.join(path).expect("a path"))
            .header(COOKIE, format!("__Host-provatia-staff-session={session}"))
            .header(ORIGIN, PUBLIC_URL.trim_end_matches('/'))
            .send_checked()
            .await
    };
    let act = async |method: Method, path: &str| -> Value {
        let answer = ask(method, &format!("/v1/examinations/{examination}/{path}")).await;
        assert_eq!(answer.status(), StatusCode::OK, "{path}: {}", answer.text());
        answer.json()
    };
    let entries = act(Method::GET, "entries").await;
    let entry = entries["data"][0]["id"].as_str().expect("the entry");
    let replaced = act(Method::POST, &format!("entries/{entry}/access-code")).await;
    let code = json!({ "access_code": replaced["access_code"] });
    let entered = post(url, "/v1/entry", None, &code).await;
    let admitted = act(Method::POST, &format!("entries/{entry}/admission")).await;
    let start_code = act(Method::POST, "start-code").await;
    let token = entered["entry_token"].as_str().expect("an entry token");
    let started = post(
        url,
        "/v1/entry/attempts",
        Some(token),
        &json!({ "start_code": start_code["code"] }),
    )
    .await;

    assert_eq!(entered["candidate_entry"]["state"], "waiting");
    assert_eq!(admitted["state"], "admitted", "{admitted}");
    assert!(started["attempt"].is_string(), "{started}");
    let drawn = ask(Method::GET, &of_draft).await;
    assert_eq!(drawn.status(), StatusCode::OK, "{}", drawn.text());
    assert_ne!(drawn.text(), before);
    let refused = ask(Method::GET, &of_published).await;
    assert_eq!(refused.status(), StatusCode::CONFLICT, "{}", refused.text());
    assert_eq!(refused.json::<Value>()["code"], "no_quit_password");
}

/// The staff session of the administrator rina@example.org, who sets a
/// password and enrols with the reset link `link` of the platform at
/// `url`, on `database`, and signs in.
async fn signed_in_with(url: &Url, link: &str, database: &PlatformDatabase) -> String {
    let (_, reset) = link.split_once('#').expect("a reset link");
    let password = json!({ "password": PASSWORD });
    post(url, "/v1/sign-in-link/password", Some(reset), &password).await;
    let enrollment = post(url, "/v1/sign-in-link/enrollment", Some(reset), &json!({})).await;
    let totp_secret = disclosed(&enrollment);
    let confirmation = json!({ "code": code_now(&totp_secret) });
    post(
        url,
        "/v1/sign-in-link/enrollment/confirmation",
        Some(reset),
        &confirmation,
    )
    .await;
    // The sign-in may then use the code that confirmed the enrolment, as 5
    // minutes passing would, which no test may wait for.
    sqlx::query("UPDATE staff_members SET totp_last_step = totp_last_step - 10")
        .execute(&database.pool)
        .await
        .expect("the enrolment moved back");
    let signed_in = http_client()
        .post(url.join("/v1/sign-in").expect("a path"))
        .json(&json!({
            "email_address": "rina@example.org",
            "password": PASSWORD,
            "code": code_now(&totp_secret),
        }))
        .send_checked()
        .await;
    assert_eq!(signed_in.status(), StatusCode::NO_CONTENT);
    session_of(&signed_in)
}
