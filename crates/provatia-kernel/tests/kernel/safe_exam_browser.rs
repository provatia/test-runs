//! A delivery taken in Safe Exam Browser: its keys, the check of each
//! candidate request of its open attempts, and the suspension of an attempt
//! that a request from another browser reaches.

use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::deliveries::members_named;
use crate::support::documents::timed_planets;
use crate::support::{CandidateAttempt, Checked, ORIGIN, choice, intervene, seconds_left};

/// The Config Key of the tests: the SHA-256 of `config`.
const CONFIG_KEY: &str = "b79606fb3afea5bd1609ed40b622142f1c98125abcfe89a76a661b0e8e343910";
/// A Browser Exam Key of the tests: the SHA-256 of `browser`.
const BROWSER_EXAM_KEY: &str = "d4c3e8a11256ab82a4fc72560eb4a2b0e87bad820c290dd9b03616de240aa6db";
/// The Browser Exam Key of a version of the browser the delivery does not
/// list: the SHA-256 of `other`.
const OTHER_KEY: &str = "d9298a10d1b0735837dc4bd85dac641b0f3cef27a47e5d53a54f2f3f5b2fcffa";

/// The page of another origin the candidate's browser shows.
const PAGE: &str = "https://school.example/candidate/";

/// The SHA-256, in lower-case hexadecimal, of `address` followed by `key`,
/// as the developer page "Config Key" of Safe Exam Browser defines the
/// hash a request carries.
fn hash(address: &str, key: &str) -> String {
    base16ct::lower::encode_string(&Sha256::digest(format!("{address}{key}")))
}

/// How a request is made, as to the hashes of Safe Exam Browser.
#[derive(Clone, Copy)]
enum Browser<'a> {
    /// Safe Exam Browser for Windows, which sends the hashes of the keys for
    /// the address of the request, the second its Browser Exam Key.
    Headers(&'a str, &'a str),
    /// Safe Exam Browser for macOS, which sends no header: the page sends
    /// what the browser's JavaScript API gives it for the page's address.
    JavaScript(&'a str, &'a str),
    /// The headers of Safe Exam Browser sent with the hashes computed for
    /// the address of another request.
    HeadersOf(&'a str),
    /// An ordinary browser.
    Ordinary,
}

/// An attempt of a delivery of the planets test with the keys of Safe Exam
/// Browser, whose test allows 30 minutes.
async fn taken_in_safe_exam_browser() -> CandidateAttempt {
    CandidateAttempt::start_of_package_delivered_with(
        &timed_planets(r#"<qti-time-limits max-time="1800"/>"#, ""),
        &json!({ "safe_exam_browser": {
            "config_key": CONFIG_KEY,
            "browser_exam_keys": [OTHER_KEY.to_ascii_uppercase(), BROWSER_EXAM_KEY],
        } }),
    )
    .await
}

/// The candidate's request for `path` of `attempt`, made as `browser` does,
/// with the JSON body `body` when given.
async fn request(
    attempt: &CandidateAttempt,
    browser: Browser<'_>,
    (method, path): (Method, &str),
    body: Option<&Value>,
) -> Checked {
    let api = &attempt.tenant.client.api;
    let address = api.address(path);
    let mut request = api
        .request(method, path)
        .bearer_auth(&attempt.token)
        .header("origin", ORIGIN);
    request = match browser {
        Browser::Headers(config_key, browser_exam_key) => request
            .header(
                "X-SafeExamBrowser-ConfigKeyHash",
                hash(address.as_str(), config_key),
            )
            .header(
                "X-SafeExamBrowser-RequestHash",
                hash(address.as_str(), browser_exam_key),
            ),
        Browser::JavaScript(config_key, browser_exam_key) => request
            .header("Safe-Exam-Browser-Page", PAGE)
            .header("Safe-Exam-Browser-Config-Key-Hash", hash(PAGE, config_key))
            .header(
                "Safe-Exam-Browser-Request-Hash",
                hash(PAGE, browser_exam_key),
            ),
        Browser::HeadersOf(other) => {
            let other = api.address(other);
            request
                .header(
                    "X-SafeExamBrowser-ConfigKeyHash",
                    hash(other.as_str(), CONFIG_KEY),
                )
                .header(
                    "X-SafeExamBrowser-RequestHash",
                    hash(other.as_str(), BROWSER_EXAM_KEY),
                )
        }
        Browser::Ordinary => request,
    };
    if let Some(body) = body {
        request = request.json(body);
    }
    api.send(request).await
}

/// The candidate's save of `identifier` as the choice of `I1`, based on
/// `revision`, made as `browser` does.
async fn save(
    attempt: &CandidateAttempt,
    browser: Browser<'_>,
    revision: i64,
    identifier: &str,
) -> Checked {
    let body = json!({
        "save": format!("save-{revision}"),
        "revision": revision,
        "responses": choice(identifier),
    });
    let path = format!("/v1/attempts/{}/items/I1/responses", attempt.id);
    request(attempt, browser, (Method::POST, &path), Some(&body)).await
}

/// The current item of `attempt`, retrieved as `browser` does.
async fn item(attempt: &CandidateAttempt, browser: Browser<'_>) -> Checked {
    let path = format!("/v1/attempts/{}/item", attempt.id);
    request(attempt, browser, (Method::GET, &path), None).await
}

/// The browser of the candidate on Windows.
const WINDOWS: Browser<'static> = Browser::Headers(CONFIG_KEY, BROWSER_EXAM_KEY);

/// kernel/safe-exam-browser#Delivery with keys
#[tokio::test]
async fn a_delivery_holds_the_keys_given_in_lower_case() {
    let attempt = taken_in_safe_exam_browser().await;
    let delivery = attempt
        .tenant
        .client
        .get(&format!("/v1/deliveries/{}", attempt.delivery))
        .await;
    assert_eq!(
        delivery.json()["safe_exam_browser"],
        json!({ "config_key": CONFIG_KEY, "browser_exam_keys": [OTHER_KEY, BROWSER_EXAM_KEY] })
    );
}

/// kernel/safe-exam-browser#Key that is not a hash
#[tokio::test]
async fn a_key_that_is_not_a_hash_is_refused_and_no_delivery_created() {
    let attempt = taken_in_safe_exam_browser().await;
    let client = &attempt.tenant.client;
    let test = client
        .get(&format!("/v1/deliveries/{}", attempt.delivery))
        .await
        .json()["test"]
        .clone();
    for (keys, pointer) in [
        (
            json!({ "config_key": &CONFIG_KEY[1..], "browser_exam_keys": [BROWSER_EXAM_KEY] }),
            "/safe_exam_browser/config_key",
        ),
        (
            json!({ "config_key": CONFIG_KEY, "browser_exam_keys": [] }),
            "/safe_exam_browser/browser_exam_keys",
        ),
    ] {
        let body = json!({ "test": test, "test_version": 1, "safe_exam_browser": keys });
        let refused = client.post_json("/v1/deliveries", &body, None).await;
        assert_eq!(
            (
                refused.status,
                refused.code(),
                &refused.json()["errors"][0]["field"]
            ),
            (
                StatusCode::UNPROCESSABLE_ENTITY,
                json!("invalid_request"),
                &json!(pointer)
            ),
            "{}",
            refused.text()
        );
    }
    let deliveries = client.get("/v1/deliveries").await.json();
    assert_eq!(deliveries["data"].as_array().map(Vec::len), Some(1));
}

/// kernel/safe-exam-browser#Save from Safe Exam Browser
/// kernel/safe-exam-browser#Browser on macOS without headers
/// kernel/safe-exam-browser#Keys asked for with a candidate session token
#[tokio::test]
async fn safe_exam_browser_on_either_system_saves_and_is_given_no_key() {
    let attempt = taken_in_safe_exam_browser().await;
    let viewed = item(&attempt, WINDOWS).await;
    assert_eq!(viewed.status, StatusCode::OK, "{}", viewed.text());
    let saved = save(&attempt, WINDOWS, 0, "ChoiceA").await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
    let mac = Browser::JavaScript(CONFIG_KEY, OTHER_KEY);
    let saved = save(&attempt, mac, 1, "ChoiceB").await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
    let state = request(
        &attempt,
        mac,
        (Method::GET, &format!("/v1/attempts/{}/state", attempt.id)),
        None,
    )
    .await;
    assert_eq!(state.status, StatusCode::OK, "{}", state.text());
    for answer in [state.text(), item(&attempt, mac).await.text()] {
        assert!(
            !answer.contains(CONFIG_KEY) && !answer.contains(BROWSER_EXAM_KEY),
            "{answer}"
        );
    }
}

/// kernel/safe-exam-browser#Hash of another address
#[tokio::test]
async fn hashes_of_another_address_a_wrong_key_or_another_page_are_refused() {
    for browser in [
        // Headers a browser sent with an earlier request, replayed.
        Browser::HeadersOf("/v1/attempts"),
        Browser::Headers(CONFIG_KEY, CONFIG_KEY),
        Browser::Headers(BROWSER_EXAM_KEY, BROWSER_EXAM_KEY),
        Browser::JavaScript(OTHER_KEY, BROWSER_EXAM_KEY),
    ] {
        let attempt = taken_in_safe_exam_browser().await;
        let refused = item(&attempt, browser).await;
        assert_eq!(
            (refused.status, refused.code()),
            (StatusCode::FORBIDDEN, json!("safe_exam_browser_required")),
            "{}",
            refused.text()
        );
    }
}

/// kernel/safe-exam-browser#Save without the headers
/// kernel/safe-exam-browser#Candidate session token taken to another browser
/// kernel/safe-exam-browser#Reason of the suspension observed
/// kernel/attempts#Suspended by a request from another browser
#[tokio::test]
async fn a_save_from_another_browser_is_refused_and_suspends_the_attempt_until_resumed() {
    let attempt = taken_in_safe_exam_browser().await;
    item(&attempt, WINDOWS).await;
    assert_eq!(
        save(&attempt, WINDOWS, 0, "ChoiceA").await.status,
        StatusCode::OK
    );

    let refused = save(&attempt, Browser::Ordinary, 1, "ChoiceB").await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::FORBIDDEN, json!("safe_exam_browser_required")),
        "{}",
        refused.text()
    );
    let client = &attempt.tenant.client;
    let suspended = client
        .get(&format!("/v1/attempts/{}", attempt.id))
        .await
        .json();
    assert_eq!(
        (&suspended["state"], &suspended["suspension_reason"]),
        (&json!("suspended"), &json!("safe_exam_browser_required"))
    );
    let left = seconds_left(&suspended, "planets");
    assert!((1_700.0..1_800.0).contains(&left), "{suspended}");
    let trail = attempt.trail(50).await;
    assert_eq!(
        trail
            .last()
            .map(|entry| (&entry["kind"], &entry["actor"], &entry["reason"])),
        Some((
            &json!("suspended"),
            &json!({ "kind": "kernel" }),
            &json!("safe_exam_browser_required")
        )),
        "{trail:?}"
    );
    let events = client
        .events("attempt.suspended", |events| !events.is_empty())
        .await;
    assert_eq!(events[0]["state"]["reason"], "safe_exam_browser_required");
    let again = save(&attempt, WINDOWS, 1, "ChoiceB").await;
    assert_eq!(
        (again.status, again.code()),
        (StatusCode::CONFLICT, json!("attempt_suspended"))
    );

    let resumed = intervene(client, &attempt.id, "resumption", None).await;
    assert_eq!(resumed.status, StatusCode::OK, "{}", resumed.text());
    assert_eq!(resumed.json().get("suspension_reason"), None);
    let kept = item(&attempt, WINDOWS).await.json();
    assert_eq!(
        (&kept["responses"], &kept["revision"]),
        (&choice("ChoiceA"), &json!(1)),
        "the response saved before the refusal stays"
    );
    assert_eq!(
        save(&attempt, WINDOWS, 1, "ChoiceB").await.status,
        StatusCode::OK
    );
}

/// kernel/safe-exam-browser#Review after the attempt
#[tokio::test]
async fn a_completed_attempt_is_reviewed_in_any_browser() {
    let attempt = taken_in_safe_exam_browser().await;
    attempt.set_review_policy("responses").await;
    item(&attempt, WINDOWS).await;
    let ended = request(
        &attempt,
        WINDOWS,
        (Method::POST, &format!("/v1/attempts/{}/end", attempt.id)),
        Some(&json!({})),
    )
    .await;
    assert_eq!(ended.status, StatusCode::OK, "{}", ended.text());
    let review = request(
        &attempt,
        Browser::Ordinary,
        (Method::GET, &format!("/v1/attempts/{}/review", attempt.id)),
        None,
    )
    .await;
    assert_eq!(review.status, StatusCode::OK, "{}", review.text());
}

#[tokio::test]
async fn the_keys_of_an_open_delivery_change_and_those_of_a_closed_one_do_not() {
    let attempt = taken_in_safe_exam_browser().await;
    let client = &attempt.tenant.client;
    let path = format!("/v1/deliveries/{}", attempt.delivery);
    let keys = json!({ "config_key": CONFIG_KEY, "browser_exam_keys": [CONFIG_KEY] });
    let changed = client
        .merge_patch(&path, &json!({ "safe_exam_browser": keys }))
        .await;
    assert_eq!(changed.status, StatusCode::OK, "{}", changed.text());
    let refused = item(&attempt, WINDOWS).await;
    assert_eq!(
        refused.status,
        StatusCode::FORBIDDEN,
        "the old key is no longer listed"
    );
    intervene(client, &attempt.id, "resumption", None).await;
    let accepted = item(&attempt, Browser::Headers(CONFIG_KEY, CONFIG_KEY)).await;
    assert_eq!(accepted.status, StatusCode::OK, "{}", accepted.text());

    assert_eq!(
        client.close_delivery(&attempt.delivery, None).await.status,
        StatusCode::OK
    );
    let closed = client
        .merge_patch(&path, &json!({ "safe_exam_browser": keys }))
        .await;
    assert_eq!(
        (closed.status, closed.code()),
        (StatusCode::CONFLICT, json!("delivery_closed"))
    );
}

/// services/api-conventions#Null for a member that stays
/// services/api-conventions#Faults within an object and beside it
#[tokio::test]
async fn a_change_that_removes_the_keys_or_is_at_fault_beside_them_too_is_refused_and_keeps_them() {
    let attempt = taken_in_safe_exam_browser().await;
    let client = &attempt.tenant.client;
    let path = format!("/v1/deliveries/{}", attempt.delivery);
    let before = client.get(&path).await.json();
    for (change, fields) in [
        (
            json!({ "safe_exam_browser": null }),
            vec!["/safe_exam_browser"],
        ),
        (
            json!({ "title": "", "safe_exam_browser": { "config_key": "none" } }),
            vec!["/title", "/safe_exam_browser/config_key"],
        ),
    ] {
        let refused = client.merge_patch(&path, &change).await;
        assert_eq!(members_named(&refused), fields, "{change}");
    }
    assert_eq!(client.get(&path).await.json(), before);
}

/// services/api-conventions#One member of an object
/// services/api-conventions#Object without a member it needs
#[tokio::test]
async fn a_change_of_one_key_keeps_the_other_and_a_delivery_without_keys_takes_both() {
    let attempt = taken_in_safe_exam_browser().await;
    let client = &attempt.tenant.client;
    let path = format!("/v1/deliveries/{}", attempt.delivery);
    let listed = client.get(&path).await.json()["safe_exam_browser"]["browser_exam_keys"].clone();
    let config_key = json!({ "safe_exam_browser": { "config_key": "e".repeat(64) } });

    let changed = client.merge_patch(&path, &config_key).await;
    let refused = client
        .merge_patch(
            &path,
            &json!({ "safe_exam_browser": { "config_key": null } }),
        )
        .await;

    assert_eq!(changed.status, StatusCode::OK, "{}", changed.text());
    let both = json!({ "config_key": "e".repeat(64), "browser_exam_keys": listed });
    assert_eq!(changed.json()["safe_exam_browser"], both);
    assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        refused.json()["errors"][0]["field"],
        "/safe_exam_browser/config_key"
    );
    assert_eq!(client.get(&path).await.json()["safe_exam_browser"], both);

    let (_, without) = client.deliver_planets().await;
    let path = format!("/v1/deliveries/{without}");
    let refused = client.merge_patch(&path, &config_key).await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_request"))
    );
    assert_eq!(
        refused.json()["errors"][0]["field"],
        "/safe_exam_browser/browser_exam_keys"
    );
    let delivery = client.get(&path).await.json();
    assert_eq!(delivery.get("safe_exam_browser"), None, "{delivery}");
}

#[tokio::test]
async fn a_page_of_any_origin_may_send_the_hashes_of_its_page() {
    let attempt = taken_in_safe_exam_browser().await;
    let api = &attempt.tenant.client.api;
    let preflight = api
        .send(
            api.request(Method::OPTIONS, &format!("/v1/attempts/{}/item", attempt.id))
                .header("origin", ORIGIN)
                .header("access-control-request-method", "GET")
                .header(
                    "access-control-request-headers",
                    "authorization, safe-exam-browser-page, safe-exam-browser-config-key-hash, safe-exam-browser-request-hash",
                ),
        )
        .await;
    let allowed = preflight.header("access-control-allow-headers");
    for name in [
        "safe-exam-browser-page",
        "safe-exam-browser-config-key-hash",
        "safe-exam-browser-request-hash",
    ] {
        assert!(allowed.contains(name), "{allowed}");
    }
}

#[tokio::test]
async fn a_client_suspends_an_attempt_for_a_request_from_outside_safe_exam_browser() {
    let attempt = taken_in_safe_exam_browser().await;
    let client = &attempt.tenant.client;
    let suspended = client
        .post_json(
            &format!("/v1/attempts/{}/suspension", attempt.id),
            &json!({ "reason": "safe_exam_browser_required" }),
            None,
        )
        .await;
    assert_eq!(suspended.status, StatusCode::OK, "{}", suspended.text());
    assert_eq!(
        suspended.json()["suspension_reason"],
        "safe_exam_browser_required"
    );
    let trail = attempt.trail(50).await;
    assert_eq!(
        trail
            .last()
            .map(|entry| (&entry["actor"]["kind"], &entry["reason"])),
        Some((&json!("credential"), &json!("safe_exam_browser_required")))
    );
    let listed = client
        .get(&format!("/v1/deliveries/{}/attempts", attempt.delivery))
        .await
        .json();
    assert_eq!(
        listed["data"][0]["suspension_reason"],
        "safe_exam_browser_required"
    );
    let refused = client
        .post_json(
            &format!("/v1/attempts/{}/suspension", attempt.id),
            &json!({ "reason": "tired" }),
            None,
        )
        .await;
    assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY);
}
