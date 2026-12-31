//! Logins and launches that the tool refuses, before it reaches the kernel or
//! since the kernel refuses it, and launches by users who take no attempt.

use std::future;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use axum::response::IntoResponse;
use axum::{Json, Router};
use provatia_kernel_client::DeliveryId;
use provatia_lti_tool::binding::Binding;
use provatia_lti_tool::links::{self, Link};
use provatia_lti_tool_testing::{DEPLOYMENT_ID, Installation, served_delivery};
use provatia_service_testing::{LocalServer, LogCapture, StandIn, free_address, http_client};
use provatia_test_learning_platform::{Browser, LaunchRequest, Page, Role, Submission};
use reqwest::header::{COOKIE, ORIGIN, RETRY_AFTER, SET_COOKIE, WWW_AUTHENTICATE};
use reqwest::{StatusCode, Url};
use serde_json::{Value, json};
use tokio::net::TcpListener;

use crate::support::{KERNEL, UNUSED_CREDENTIAL, command, update_registration};

/// A tool whose learning platform is registered and whose link `link-1` is
/// bound to a delivery of the kernel at `kernel_url`.
pub(crate) async fn bound_tool(kernel_url: &str) -> Installation {
    let tool = Installation::start(kernel_url).await;
    let registration = tool.register_platform(UNUSED_CREDENTIAL).await;
    let link = Link {
        registration_id: registration,
        deployment_id: DEPLOYMENT_ID,
        resource_link_id: "link-1",
    };
    let binding = Binding {
        delivery: DeliveryId::from("dlv_01m92q79rwft48nwwxbdjt2j29".to_owned()),
        attempt_limit: None,
    };
    links::insert(&tool.database.pool, &link, &binding, None)
        .await
        .expect("a bound link");
    tool
}

pub(crate) fn launch_request(role: Role) -> LaunchRequest {
    LaunchRequest::of("learner-1", "link-1", role)
}

async fn pending_logins(tool: &Installation) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM pending_logins")
        .fetch_one(&tool.database.pool)
        .await
        .expect("the pending logins")
}

/// The attempts the tool has recorded as started by a launch.
async fn recorded_attempts(tool: &Installation) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM attempts")
        .fetch_one(&tool.database.pool)
        .await
        .expect("the attempts")
}

/// The value of the attribute `name` on `page`, unescaped.
fn attribute(page: &str, name: &str) -> String {
    page.split_once(&format!(" {name}=\""))
        .and_then(|(_, rest)| rest.split_once('"'))
        .map_or_else(
            || panic!("no {name} on {page}"),
            |(value, _)| value.replace("&amp;", "&"),
        )
}

/// A login of `tool`'s learning platform begun with its state kept in the
/// postMessage storage of the frame `_parent`, completed by the learning
/// platform as far as its post of the launch, which a browser without the
/// tool's cookie has sent: the tool's page at the login, its page at the
/// launch, and the learning platform's post.
async fn launch_through_storage(tool: &Installation) -> (Page, Page, Submission) {
    let (_, storing, submission) = login_with_storage(tool).await;
    let reading = Browser::new()
        .submit(&submission)
        .await
        .expect("the tool's page at the launch");
    (storing, reading, submission)
}

/// A login of `tool`'s learning platform that offers the postMessage storage
/// of the frame `_parent`: the browser that began it, the tool's page at the
/// login, and the learning platform's post of the launch, not sent.
async fn login_with_storage(tool: &Installation) -> (Browser, Page, Submission) {
    let browser = Browser::new();
    let request = LaunchRequest {
        storage_target: Some("_parent".to_owned()),
        ..launch_request(Role::Learner)
    };
    let storing = browser
        .open(tool.platform.launch_url(&request))
        .await
        .expect("the tool's page at the login");
    let authentication_request =
        Url::parse(&attribute(&storing.body, "data-next")).expect("an authentication request");
    let submission = browser
        .submission(authentication_request)
        .await
        .expect("the learning platform's form");
    (browser, storing, submission)
}

/// Posts `submission` to the tool as its page at a launch does, with the
/// state it read from the learning platform's postMessage storage,
/// `stored_state`, from a page of `origin`.
async fn post_stored_state(submission: &Submission, stored_state: &str, origin: &str) -> Page {
    let mut fields = submission.fields.clone();
    fields.push(("stored_state".to_owned(), stored_state.to_owned()));
    let response = http_client()
        .post(submission.action.clone())
        .header(ORIGIN, origin)
        .form(&fields)
        .send()
        .await
        .expect("a response");
    Page {
        url: response.url().clone(),
        status: response.status(),
        body: response.text().await.expect("a page"),
    }
}

/// The language of `page`, and whether it says what a page in it says of a
/// link bound to no delivery.
fn refuses_unbound_link_in(page: &Page) -> &'static str {
    assert_eq!(page.status, StatusCode::NOT_FOUND, "{}", page.body);
    let [english, indonesian] = [
        ("<html lang=\"en\">", "This link leads to no assessment yet"),
        ("<html lang=\"id\">", "Tautan ini belum terhubung"),
    ]
    .map(|(lang, text)| page.body.contains(lang) && page.body.contains(text));
    match (english, indonesian) {
        (true, false) => "en",
        (false, true) => "id",
        _ => panic!("a page in one language, not {}", page.body),
    }
}

/// lti/launches#Language of the launch
/// lti/launches#Language of the browser
/// lti/launches#Language the tool does not speak
#[tokio::test]
async fn a_page_is_in_the_language_of_the_launch_or_else_of_the_browser_or_else_english() {
    let tool = Installation::start(KERNEL).await;
    tool.register_platform(UNUSED_CREDENTIAL).await;
    for (named, preferred, shown) in [
        (Some("id-ID"), "en", "id"),
        (Some("en"), "id", "en"),
        (None, "fr,id;q=0.9,en;q=0.8", "id"),
        (Some("fr"), "id", "id"),
        (Some("fr"), "fr", "en"),
    ] {
        let request = LaunchRequest {
            locale: named.map(str::to_owned),
            ..launch_request(Role::Learner)
        };
        let page = Browser::preferring(preferred)
            .open(tool.platform.launch_url(&request))
            .await
            .expect("a page");
        assert_eq!(
            refuses_unbound_link_in(&page),
            shown,
            "{named:?}, {preferred}"
        );
    }
}

/// lti/registrations#Launch from an unregistered learning platform
#[tokio::test]
async fn a_login_from_an_unregistered_learning_platform_is_refused() {
    let tool = Installation::start(KERNEL).await;
    let page = Browser::new()
        .open(tool.platform.launch_url(&launch_request(Role::Learner)))
        .await
        .expect("a page");
    assert_eq!(page.status, StatusCode::FORBIDDEN);
    assert!(page.body.contains("not registered"), "{}", page.body);
    assert_eq!(pending_logins(&tool).await, 0);
}

/// lti/registrations#Login without a client identifier of an issuer registered twice
#[tokio::test]
async fn a_login_naming_no_client_identifier_of_an_issuer_registered_twice_is_refused() {
    let tool = Installation::start(KERNEL).await;
    tool.register_platform(UNUSED_CREDENTIAL).await;
    tool.register_platform_again(UNUSED_CREDENTIAL).await;
    let response = http_client()
        .post(tool.configuration.public_urls.login.clone())
        .form(&[
            ("iss", tool.platform.issuer().as_str()),
            ("login_hint", "learner-1"),
            (
                "target_link_uri",
                tool.configuration.public_urls.launch.as_str(),
            ),
        ])
        .send()
        .await
        .expect("a response");
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    let body = response.text().await.expect("a body");
    assert!(body.contains("client identifier"), "{body}");
    assert_eq!(pending_logins(&tool).await, 0);
}

/// lti/launches#Link never bound
/// lti/launches#Unbound link launched by an instructor
/// lti/launches#Link that leads to no assessment
#[tokio::test]
async fn a_launch_of_a_link_bound_to_no_delivery_is_refused_whatever_the_role() {
    // The tool's kernel is an unresolvable address, so a request reaching
    // it would fail the launch with another status.
    let tool = Installation::start(KERNEL).await;
    tool.register_platform(UNUSED_CREDENTIAL).await;
    for role in [Role::Learner, Role::Instructor] {
        let page = Browser::new()
            .open(tool.platform.launch_url(&launch_request(role)))
            .await
            .expect("a page");
        assert_eq!(page.status, StatusCode::NOT_FOUND, "{role:?}");
        assert!(
            page.body
                .contains("A teacher can choose one in the learning platform."),
            "{role:?}: {}",
            page.body
        );
    }
    assert_eq!(recorded_attempts(&tool).await, 0);
}

/// lti/messages#Replayed launch
#[tokio::test]
async fn a_launch_posted_twice_at_once_is_accepted_once() {
    let tool = Installation::start(KERNEL).await;
    tool.register_platform(UNUSED_CREDENTIAL).await;
    let browser = Browser::new();
    let submission = browser
        .submission(tool.platform.launch_url(&launch_request(Role::Learner)))
        .await
        .expect("the learning platform's form");
    let cookie = format!(
        "provatia_lti_state_{}=1",
        submission.field("state").expect("a state")
    );
    let post = async || {
        let request = http_client()
            .post(submission.action.clone())
            .header(COOKIE, &cookie)
            .form(&submission.fields);
        let answer = request.send().await.expect("an answer");
        (answer.status(), answer.text().await.expect("a page"))
    };
    let (first, second) = tokio::join!(post(), post());
    let mut answers = [first, second];
    answers.sort();
    let [(refused, page), (accepted, _)] = answers;
    // The accepted launch is of a link bound to no delivery.
    assert_eq!(
        (refused, accepted),
        (StatusCode::UNAUTHORIZED, StatusCode::NOT_FOUND)
    );
    assert!(page.contains("No login is waiting"), "{page}");
}

/// lti/messages#Launch posted from another browser
/// lti/operations#Browser that keeps no cookie of the tool
#[tokio::test]
async fn a_launch_posted_from_another_browser_is_refused_and_leaves_the_login_waiting() {
    let logs = LogCapture::start();
    let tool = Installation::start(KERNEL).await;
    tool.register_platform(UNUSED_CREDENTIAL).await;
    let browser = Browser::new();
    let submission = browser
        .submission(tool.platform.launch_url(&launch_request(Role::Learner)))
        .await
        .expect("the learning platform's form");
    let elsewhere = Browser::new().submit(&submission).await.expect("a page");
    assert_eq!(elsewhere.status, StatusCode::UNAUTHORIZED);
    assert!(
        elsewhere.body.contains("holds no record of the launch"),
        "{}",
        elsewhere.body
    );
    let issuer = tool.platform.issuer();
    let record = logs
        .record(|record| record["issuer"] == issuer.as_str())
        .await;
    assert_eq!(
        (&record["message"], &record["error"]),
        (
            &json!("a launch was rejected"),
            &json!("the browser does not hold the state of the login")
        )
    );
    let here = browser.submit(&submission).await.expect("a page");
    assert_eq!(here.status, StatusCode::NOT_FOUND, "{}", here.body);
}

/// lti/messages#Unknown state
/// lti/messages#Launch refused for its state
#[tokio::test]
async fn a_launch_whose_state_the_tool_did_not_issue_is_refused_and_sets_no_cookie() {
    let tool = Installation::start(KERNEL).await;
    for state in ["a\nb", "a; Domain=example.org; Max-Age=31536000"] {
        let response = http_client()
            .post(tool.configuration.public_urls.launch.clone())
            .form(&[("state", state), ("id_token", "a.b.c")])
            .send()
            .await
            .expect("a response");
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED, "{state:?}");
        assert_eq!(
            response.headers()[WWW_AUTHENTICATE],
            r#"Bearer realm="id_token""#
        );
        assert!(
            response.headers().get(SET_COOKIE).is_none(),
            "{state:?}: {:?}",
            response.headers()
        );
    }
}

#[tokio::test]
async fn an_invalid_id_token_is_refused_without_saying_why() {
    let tool = Installation::start(KERNEL).await;
    tool.register_platform(UNUSED_CREDENTIAL).await;
    let browser = Browser::new();
    let mut submission = browser
        .submission(tool.platform.launch_url(&launch_request(Role::Learner)))
        .await
        .expect("the learning platform's form");
    for (name, value) in &mut submission.fields {
        if name == "id_token" {
            "a.b.c".clone_into(value);
        }
    }
    let page = browser.submit(&submission).await.expect("a page");
    assert_eq!(page.status, StatusCode::UNAUTHORIZED);
    assert!(
        page.body
            .contains("The launch is not valid. Launch again from the learning platform."),
        "{}",
        page.body
    );
    assert!(!page.body.contains("JSON Web Token"), "{}", page.body);
}

/// lti/operations#Key set that cannot be fetched
#[tokio::test]
async fn a_launch_whose_key_set_cannot_be_fetched_is_answered_as_a_bad_gateway() {
    let logs = LogCapture::start();
    let tool = Installation::start(KERNEL).await;
    tool.register_platform(UNUSED_CREDENTIAL).await;
    let missing = tool.platform.key_set_url().join("missing").expect("a URL");
    update_registration(&tool, "--key-set-url", missing.as_str());
    let page = Browser::new()
        .open(tool.platform.launch_url(&launch_request(Role::Learner)))
        .await
        .expect("a page");
    assert_eq!(page.status, StatusCode::BAD_GATEWAY);
    assert!(
        page.body
            .contains("The learning platform cannot be reached"),
        "{}",
        page.body
    );
    assert!(!page.body.contains(missing.as_str()), "{}", page.body);
    let issuer = tool.platform.issuer();
    let told = logs.records(|record| record["issuer"] == issuer.as_str());
    let levels: Vec<_> = told.iter().map(|record| &record["level"]).collect();
    assert_eq!(levels, ["warning"], "{told:?}");
}

/// services/operations#Key set URL that never answers
#[tokio::test]
async fn a_launch_whose_key_set_url_never_answers_is_refused_after_30_seconds() {
    let tool = Installation::start_with_test_clock(KERNEL).await;
    tool.register_platform(UNUSED_CREDENTIAL).await;
    let silent = TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let address = silent.local_addr().expect("the listener's address");
    let key_set_url = format!("http://{address}/jwks");
    update_registration(&tool, "--key-set-url", &key_set_url);
    let launch = tool.platform.launch_url(&launch_request(Role::Learner));
    let mut launch = tokio::spawn(async move { Browser::new().open(launch).await });
    let (request, _) = silent.accept().await.expect("a connection");
    request.readable().await.expect("a request for the key set");

    tool.advance(Duration::from_secs(29)).await;
    let early = tokio::time::timeout(Duration::from_millis(100), &mut launch).await;
    assert!(early.is_err(), "{early:?}");
    tool.advance(Duration::from_secs(1)).await;

    let page = launch.await.expect("a launch").expect("a page");
    assert_eq!(page.status, StatusCode::BAD_GATEWAY, "{}", page.body);
}

/// lti/launches#Launch by an instructor
/// lti/launches#Launch with only the institution learner role
/// lti/launches#Instructor launch without a subject
/// lti/deep-linking#Titles of deliveries and tests
#[tokio::test]
async fn a_launch_by_a_user_who_is_no_learner_shows_the_link_and_starts_no_attempt() {
    let mut delivery = served_delivery("dlv_01m92q79rwft48nwwxbdjt2j29");
    delivery["title"] = json!("Planets, resit");
    delivery["review_policy"] = json!("responses");
    let kernel = StandIn::start(StatusCode::OK, "application/json", delivery.to_string()).await;
    let tool = Installation::start(kernel.url().as_str()).await;
    tool.register_platform(UNUSED_CREDENTIAL).await;
    let issuer = tool.platform.issuer();
    command(
        &tool,
        &[
            "link",
            "bind",
            "--issuer",
            &issuer,
            "--deployment-id",
            DEPLOYMENT_ID,
            "--resource-link-id",
            "link-1",
            "--delivery-id",
            "dlv_01m92q79rwft48nwwxbdjt2j29",
            "--attempt-limit",
            "3",
        ],
    );
    let launches = [
        launch_request(Role::Instructor),
        launch_request(Role::InstitutionLearner),
        LaunchRequest {
            anonymous: true,
            ..launch_request(Role::Instructor)
        },
    ];
    for launch in &launches {
        let page = Browser::new()
            .open(tool.platform.launch_url(launch))
            .await
            .expect("a page");
        assert_eq!(page.status, StatusCode::OK, "{}", page.body);
        for shown in [
            "<h1 lang=\"\">Planets, resit</h1>",
            "<dd>The questions and their responses</dd>",
            "<dd>3</dd>",
        ] {
            assert!(page.body.contains(shown), "{launch:?}: {}", page.body);
        }
    }
    // The command's read of the delivery, and one of each launch.
    assert_eq!(
        kernel.requests(),
        ["/v1/deliveries/dlv_01m92q79rwft48nwwxbdjt2j29"; 4]
    );
    assert_eq!(recorded_attempts(&tool).await, 0);
}

/// lti/launches#Launch without a subject
#[tokio::test]
async fn a_launch_without_a_subject_starts_no_attempt() {
    let kernel = StandIn::start(StatusCode::NOT_FOUND, "text/plain", "").await;
    let tool = bound_tool(kernel.url().as_str()).await;
    let anonymous = LaunchRequest {
        anonymous: true,
        ..launch_request(Role::Learner)
    };
    let page = Browser::new()
        .open(tool.platform.launch_url(&anonymous))
        .await
        .expect("a page");
    assert_eq!(page.status, StatusCode::FORBIDDEN);
    assert!(
        page.body
            .contains("An anonymous launch cannot take the assessment."),
        "{}",
        page.body
    );
    assert_eq!(kernel.requests().len(), 0);
    assert_eq!(recorded_attempts(&tool).await, 0);
}

/// Only what the tool's operator has to mend is logged.
///
/// lti/launches#Credential revoked
/// lti/launches#Assessment closed before the first attempt
/// lti/launches#Assessment whose every part is chosen
/// lti/launches#Assessment deleted
#[tokio::test]
async fn a_launch_the_kernel_refuses_says_whom_to_ask() {
    let detail = "the stand-in refuses this launch";
    let administrator = "Tell your school's administrator.";
    for (refused, code, answered, said, errors) in [
        (401, "unauthenticated", 502, administrator, 1),
        (403, "tenant_suspended", 502, administrator, 0),
        (409, "delivery_closed", 409, "Ask your teacher if", 0),
        (409, "nothing_presented", 409, "Tell your teacher", 0),
        (404, "not_found", 404, "A teacher can choose it again", 0),
    ] {
        let problem = json!({ "status": refused, "code": code, "detail": detail });
        let status = StatusCode::from_u16(refused).expect("a status");
        let body = problem.to_string();
        let kernel = StandIn::start(status, "application/problem+json", body).await;
        let tool = bound_tool(kernel.url().as_str()).await;
        for role in [Role::Learner, Role::Instructor] {
            let logs = LogCapture::start();
            let page = Browser::new()
                .open(tool.platform.launch_url(&launch_request(role)))
                .await
                .expect("a page");
            assert_eq!(page.status.as_u16(), answered, "{code}: {}", page.body);
            for shown in ["<h1>The assessment cannot be opened</h1>", said] {
                assert!(page.body.contains(shown), "{code}: {}", page.body);
            }
            let logged = logs.records(|record| {
                record["message"] == "the kernel refused a request, or failed"
                    && record["level"] == "warning"
                    && record["error"].to_string().contains(detail)
            });
            assert_eq!(logged.len(), errors, "{code}: {logged:?}");
        }
        assert_eq!(recorded_attempts(&tool).await, 0);
    }
}

/// lti/launches#Kernel out of reach
#[tokio::test]
async fn a_launch_while_the_kernel_is_gone_says_to_launch_again() {
    let gone = format!("http://{}", free_address());
    let tool = bound_tool(&gone).await;
    let page = Browser::new()
        .open(tool.platform.launch_url(&launch_request(Role::Learner)))
        .await
        .expect("a page");
    assert_eq!(page.status, StatusCode::BAD_GATEWAY, "{}", page.body);
    assert!(
        page.body.contains("Launch again in a moment."),
        "{}",
        page.body
    );
    let under_way: i64 = sqlx::query_scalar("SELECT count(*) FROM launch_starts")
        .fetch_one(&tool.database.pool)
        .await
        .expect("the launches under way");
    assert_eq!(under_way, 0, "the kernel started no attempt");
}

/// lti/operations#Kernel busy for a moment
#[tokio::test]
async fn a_launch_is_answered_by_a_kernel_that_was_busy_at_first() {
    let mut delivery = served_delivery("dlv_01m92q79rwft48nwwxbdjt2j29");
    delivery["title"] = json!("Planets");
    let asked = Arc::new(AtomicBool::new(false));
    let answer = move || {
        future::ready(if asked.swap(true, Ordering::Relaxed) {
            Json(delivery.clone()).into_response()
        } else {
            StatusCode::SERVICE_UNAVAILABLE.into_response()
        })
    };
    let kernel = LocalServer::start(future::ready(Router::new().fallback(answer))).await;
    let tool = bound_tool(kernel.url().as_str()).await;
    let page = Browser::new()
        .open(tool.platform.launch_url(&launch_request(Role::Instructor)))
        .await
        .expect("a page");
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    assert!(page.body.contains("Planets"), "{}", page.body);
}

/// lti/messages#Too many logins waiting
#[tokio::test]
async fn a_login_is_refused_while_100000_logins_of_its_learning_platform_wait() {
    let tool = Installation::start(KERNEL).await;
    tool.register_platform(UNUSED_CREDENTIAL).await;
    // 100,000 logins through the learning platform take longer than a test may.
    sqlx::query(
        "INSERT INTO pending_logins (state, nonce, registration_id)
         SELECT 'state-' || n, 'nonce-' || n, registration_id
         FROM registrations, generate_series(1, 100000) AS n",
    )
    .execute(&tool.database.pool)
    .await
    .expect("the waiting logins");
    let response = http_client()
        .get(tool.platform.launch_url(&launch_request(Role::Learner)))
        .send()
        .await
        .expect("a response");
    assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(response.headers()[RETRY_AFTER], "600");
    assert_eq!(pending_logins(&tool).await, 100_000);
    // Logins that no launch completes any more keep no other out.
    // A login waits 10 minutes, longer than a test may.
    sqlx::query("UPDATE pending_logins SET created_at = now() - interval '11 minutes'")
        .execute(&tool.database.pool)
        .await
        .expect("11 minutes pass");
    let page = Browser::new()
        .submission(tool.platform.launch_url(&launch_request(Role::Learner)))
        .await;
    page.expect("the learning platform's form");
}

/// lti/messages#Login completed late
#[tokio::test]
async fn a_launch_11_minutes_after_its_login_is_refused() {
    let tool = Installation::start(KERNEL).await;
    tool.register_platform(UNUSED_CREDENTIAL).await;
    let browser = Browser::new();
    let submission = browser
        .submission(tool.platform.launch_url(&launch_request(Role::Learner)))
        .await
        .expect("the learning platform's form");
    // A login waits 10 minutes, longer than a test may.
    sqlx::query("UPDATE pending_logins SET created_at = now() - interval '11 minutes'")
        .execute(&tool.database.pool)
        .await
        .expect("11 minutes pass");
    let late = browser.submit(&submission).await.expect("a page");
    assert_eq!(late.status, StatusCode::UNAUTHORIZED);
    assert!(late.body.contains("No login is waiting"), "{}", late.body);
}

/// lti/messages#Oversized launch request
#[tokio::test]
async fn a_login_or_launch_body_over_64_kib_is_refused_before_it_is_read() {
    let tool = Installation::start(KERNEL).await;
    tool.register_platform(UNUSED_CREDENTIAL).await;
    let browser = Browser::new();
    let mut launch = browser
        .submission(tool.platform.launch_url(&launch_request(Role::Learner)))
        .await
        .expect("the learning platform's form");
    let padding = ("padding".to_owned(), "x".repeat(65 * 1024));
    launch.fields.push(padding.clone());
    let refused = browser.submit(&launch).await.expect("a page");
    assert_eq!(refused.status, StatusCode::PAYLOAD_TOO_LARGE);
    let login = Submission {
        action: tool.configuration.public_urls.login.clone(),
        fields: vec![
            ("iss".to_owned(), tool.platform.issuer()),
            ("login_hint".to_owned(), "learner-1".to_owned()),
            (
                "target_link_uri".to_owned(),
                tool.configuration.public_urls.launch.to_string(),
            ),
            padding,
        ],
    };
    let refused = browser.submit(&login).await.expect("a page");
    assert_eq!(refused.status, StatusCode::PAYLOAD_TOO_LARGE);
    // The launch's state is not taken out, and the login starts none.
    let states: Vec<String> = sqlx::query_scalar("SELECT state FROM pending_logins")
        .fetch_all(&tool.database.pool)
        .await
        .expect("the pending logins");
    assert_eq!(states, [launch.field("state").expect("a state").to_owned()]);
}

/// lti/operations#Subject claim of the wrong type
#[tokio::test]
async fn a_launch_whose_subject_claim_is_a_number_is_refused_and_logged_without_it() {
    let logs = LogCapture::start();
    let tool = Installation::start(KERNEL).await;
    tool.register_platform(UNUSED_CREDENTIAL).await;
    let browser = Browser::new();
    let request = LaunchRequest {
        user: "73510294".to_owned(),
        numeric_subject: true,
        ..launch_request(Role::Learner)
    };
    let submission = browser
        .submission(tool.platform.launch_url(&request))
        .await
        .expect("the learning platform's form");
    let refused = browser.submit(&submission).await.expect("a page");
    assert_eq!(refused.status, StatusCode::UNAUTHORIZED, "{}", refused.body);
    let issuer = tool.platform.issuer();
    let record = logs
        .record(|record| record["issuer"] == issuer.as_str())
        .await;
    assert_eq!(
        (&record["level"], &record["message"]),
        (&json!("info"), &json!("a launch was rejected"))
    );
    assert!(
        record["error"]
            .as_str()
            .is_some_and(|error| error.contains("the claims do not have the form")),
        "{record}"
    );
    let naming = logs.records(|record| record.to_string().contains("73510294"));
    assert_eq!(naming, Vec::<Value>::new());
}

/// lti/messages#Storage frame of a long name
#[tokio::test]
async fn a_login_naming_a_storage_frame_of_more_than_255_bytes_is_refused() {
    let tool = Installation::start(KERNEL).await;
    tool.register_platform(UNUSED_CREDENTIAL).await;
    let login = |frame: String| Submission {
        action: tool.configuration.public_urls.login.clone(),
        fields: vec![
            ("iss".to_owned(), tool.platform.issuer()),
            ("login_hint".to_owned(), "learner-1".to_owned()),
            (
                "target_link_uri".to_owned(),
                tool.configuration.public_urls.launch.to_string(),
            ),
            ("lti_storage_target".to_owned(), frame),
        ],
    };
    let browser = Browser::new();
    let refused = browser
        .submit(&login("f".repeat(256)))
        .await
        .expect("a page");
    assert_eq!(
        refused.status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "{}",
        refused.body
    );
    assert_eq!(pending_logins(&tool).await, 0);
    let kept = browser
        .submit(&login("f".repeat(255)))
        .await
        .expect("a page");
    assert_eq!(kept.status, StatusCode::OK, "{}", kept.body);
    assert_eq!(pending_logins(&tool).await, 1);
}

#[tokio::test]
async fn a_login_offering_postmessage_storage_keeps_its_state_there_and_the_launch_reads_it() {
    let tool = Installation::start(KERNEL).await;
    tool.register_platform(UNUSED_CREDENTIAL).await;
    let (storing, reading, submission) = launch_through_storage(&tool).await;
    let state = submission.field("state").expect("a state");
    assert_eq!(storing.status, StatusCode::OK, "{}", storing.body);
    assert_eq!(attribute(&storing.body, "data-target"), "_parent");
    assert_eq!(
        attribute(&storing.body, "data-origin"),
        tool.platform.issuer()
    );
    assert_eq!(
        attribute(&storing.body, "data-key"),
        format!("state_{state}")
    );
    assert_eq!(attribute(&storing.body, "data-value"), state);
    assert_eq!(reading.status, StatusCode::OK, "{}", reading.body);
    // The refusal the script shows, when the storage does not answer, is
    // announced as it appears (WCAG 2.2, 4.1.3), with the title and the
    // heading of every other refusal of a launch (2.4.2).
    let refusal = "<div id=\"refusal\" role=\"alert\" data-title=\"The assessment cannot be opened\" hidden>\n<h1>";
    assert!(reading.body.contains(refusal), "{}", reading.body);
    assert_eq!(
        attribute(&reading.body, "data-key"),
        format!("state_{state}")
    );
    assert_eq!(pending_logins(&tool).await, 1);
    let tool_origin = tool
        .configuration
        .public_urls
        .launch
        .origin()
        .ascii_serialization();
    let accepted = post_stored_state(&submission, state, &tool_origin).await;
    assert_eq!(accepted.status, StatusCode::NOT_FOUND, "{}", accepted.body);
    assert!(
        accepted.body.contains("leads to no assessment"),
        "{}",
        accepted.body
    );
}

/// lti/messages#Launch in a tab of its own
#[tokio::test]
async fn a_login_offering_postmessage_storage_is_completed_by_the_browser_holding_its_cookie() {
    let tool = Installation::start(KERNEL).await;
    tool.register_platform(UNUSED_CREDENTIAL).await;
    let (browser, _, submission) = login_with_storage(&tool).await;
    let accepted = browser.submit(&submission).await.expect("a page");
    assert_eq!(accepted.status, StatusCode::NOT_FOUND, "{}", accepted.body);
    assert!(
        accepted.body.contains("leads to no assessment"),
        "{}",
        accepted.body
    );
}

/// lti/messages#Stored state posted from another site
#[tokio::test]
async fn a_stored_state_posted_from_another_site_is_refused_and_leaves_the_login_waiting() {
    let tool = Installation::start(KERNEL).await;
    tool.register_platform(UNUSED_CREDENTIAL).await;
    let (_, _, submission) = launch_through_storage(&tool).await;
    let state = submission.field("state").expect("a state");
    let elsewhere = post_stored_state(&submission, state, "https://attacker.example").await;
    assert_eq!(
        elsewhere.status,
        StatusCode::UNAUTHORIZED,
        "{}",
        elsewhere.body
    );
    assert_eq!(pending_logins(&tool).await, 1);
    let tool_origin = tool
        .configuration
        .public_urls
        .launch
        .origin()
        .ascii_serialization();
    let another_state = post_stored_state(&submission, "0a1b", &tool_origin).await;
    assert_eq!(
        another_state.status,
        StatusCode::UNAUTHORIZED,
        "{}",
        another_state.body
    );
    let here = post_stored_state(&submission, state, &tool_origin).await;
    assert_eq!(here.status, StatusCode::NOT_FOUND, "{}", here.body);
}
