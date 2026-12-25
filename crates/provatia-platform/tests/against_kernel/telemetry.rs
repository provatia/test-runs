//! The assessment platform's telemetry, exported to a stand-in collector,
//! the trace context it carries to the kernel, and what its log records
//! hold.

use provatia_kernel_testing::recording::RecordingProxy;
use provatia_platform::access::Role;
use provatia_platform::id::EntryId;
use provatia_service_testing::http_client;
use reqwest::header::{AUTHORIZATION, COOKIE, ORIGIN};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::instance::exports::{EXPORT_DEADLINE, collector, latest, latest_once};
use crate::instance::{PUBLIC_URL, SendChecked, Served};
use crate::support::{EXECUTABLE, Published, access_codes, end, send, within};

/// The trace context of the admission, `specs/platform/operations`'s.
const TRACEPARENT: &str = "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01";

/// The entry token of each of `codes`, entered at the instance at `url`.
async fn entered(url: &reqwest::Url, codes: &[(EntryId, String)]) -> Vec<String> {
    let mut entry_tokens = Vec::new();
    for (_, access_code) in codes {
        let entered = http_client()
            .post(url.join("/v1/entry").expect("a path"))
            .json(&json!({ "access_code": access_code }))
            .send_checked()
            .await;
        assert_eq!(entered.status(), StatusCode::CREATED);
        let entered: Value = entered.json();
        let token = entered["entry_token"].as_str().expect("an entry token");
        entry_tokens.push(token.to_owned());
    }
    entry_tokens
}

/// platform/operations#Telemetry exported
/// platform/operations#Trace reaches the kernel
#[tokio::test]
async fn a_failed_sign_in_and_the_entries_waiting_are_exported_and_the_trace_of_a_start_reaches_the_kernel()
 {
    let published = Published::with_entries(3).await;
    let proxy = RecordingProxy::start().await;
    let collector = collector().await;
    let served = Served::exporting(
        &published.instance.database,
        EXECUTABLE,
        proxy.url().as_str(),
        &collector,
    )
    .await;
    let url = served.url();
    let entry_tokens = entered(url, &published.codes).await;
    let refused = http_client()
        .post(url.join("/v1/sign-in").expect("a path"))
        .json(&json!({
            "email_address": "rina@example.org",
            "password": "not the password set",
            "code": "000000",
        }))
        .send_checked()
        .await;
    assert_eq!(refused.status(), StatusCode::UNAUTHORIZED);

    let admitted = http_client()
        .request(
            Method::POST,
            url.join(&format!(
                "/v1/examinations/{}/entries/{}/admission",
                published.examination,
                published.entry()
            ))
            .expect("a path"),
        )
        .header(
            COOKIE,
            format!("__Host-provatia-staff-session={}", published.session),
        )
        .header(ORIGIN, PUBLIC_URL.trim_end_matches('/'))
        .header("traceparent", TRACEPARENT)
        .send_checked()
        .await;

    assert_eq!(admitted.status(), StatusCode::OK);
    let started = http_client()
        .post(url.join("/v1/entry/attempts").expect("a path"))
        .header(AUTHORIZATION, format!("Bearer {}", entry_tokens[0]))
        .header("traceparent", TRACEPARENT)
        .send_checked()
        .await;
    assert_eq!(started.status(), StatusCode::OK, "{}", started.text());
    let start = proxy
        .recorded()
        .into_iter()
        .find(|recorded| {
            recorded.method == Method::POST
                && recorded.path == format!("/v1/deliveries/{}/attempts", published.delivery)
        })
        .expect("the attempt is started through the proxy");
    assert!(
        start
            .traceparent
            .as_deref()
            .is_some_and(|context| context.contains("4bf92f3577b34da6a3ce929d0e0e4736")),
        "{start:?}"
    );
    assert_eq!(
        latest_once(
            &collector,
            "provatia.platform.sign_ins",
            Some(("outcome", "refused")),
            1.0
        )
        .await,
        Some(1.0)
    );
    assert_eq!(
        latest_once(&collector, "provatia.platform.entries.waiting", None, 2.0).await,
        Some(2.0)
    );
    // How far the follower has read is known once a read returns an event,
    // or nothing after its 55 seconds.
    let started: Value = started.json();
    let of_start = |member: &str| started[member].as_str().expect("a member");
    end(of_start("candidate_session_token"), of_start("attempt")).await;
    within(EXPORT_DEADLINE, async || {
        latest(&collector, "provatia.platform.event_log.lag", None)
            .is_some_and(|seconds| (0.0..60.0).contains(&seconds))
    })
    .await;
}

/// The entry, and its access code, of the candidate of the scenario, Budi
/// Santoso, `2027-0042`, entered in `published`.
async fn entry_of_budi_santoso(published: &Published) -> (EntryId, String) {
    let (instance, session) = (&published.instance, &published.session);
    let budi = send(
        instance,
        session,
        (Method::POST, "/v1/candidate-records"),
        Some(&json!({ "name": "Budi Santoso", "reference": "2027-0042" })),
        StatusCode::CREATED,
    )
    .await;
    let path = format!("/v1/examinations/{}/entries", published.examination);
    let entered = json!({ "candidate_records": [budi["id"]] });
    send(
        instance,
        session,
        (Method::POST, &path),
        Some(&entered),
        StatusCode::OK,
    )
    .await;
    // Budi's reference is the last.
    access_codes(instance, session, &published.examination)
        .await
        .pop()
        .expect("the access code of Budi Santoso's entry")
}

/// platform/operations#Examination logged at every level
#[tokio::test]
async fn a_candidates_examination_leaves_no_code_token_name_or_reference_in_the_log() {
    let published = Published::with_entries(1).await;
    let (entry, access_code) = entry_of_budi_santoso(&published).await;
    let administrator = published
        .staff_session("ani@example.org", &[Role::Administrator])
        .await;
    let issued = send(
        &published.instance,
        &administrator,
        (Method::POST, "/v1/platform-credentials"),
        Some(&json!({ "name": "Proctoring", "scopes": ["admission:write"] })),
        StatusCode::CREATED,
    )
    .await;
    let platform_credential = issued["secret"].as_str().expect("a secret");
    let mut served = Served::start(
        &published.instance.database,
        EXECUTABLE,
        provatia_kernel_testing::kernel_url().as_str(),
        &[],
    )
    .await;
    let url = served.url().clone();
    let entered: Value = http_client()
        .post(url.join("/v1/entry").expect("a path"))
        .json(&json!({ "access_code": access_code }))
        .send_checked()
        .await
        .json();
    let entry_token = entered["entry_token"].as_str().expect("a token").to_owned();
    let admitted = http_client()
        .post(
            url.join(&format!(
                "/v1/examinations/{}/entries/{entry}/admission",
                published.examination
            ))
            .expect("a path"),
        )
        .header(AUTHORIZATION, format!("Bearer {platform_credential}"))
        .send_checked()
        .await;
    assert_eq!(admitted.status(), StatusCode::OK);
    let access: Value = http_client()
        .post(url.join("/v1/entry/attempts").expect("a path"))
        .header(AUTHORIZATION, format!("Bearer {entry_token}"))
        .send_checked()
        .await
        .json();
    let candidate_token = access["candidate_session_token"].as_str().expect("a token");
    let attempt = access["attempt"].as_str().expect("an attempt");
    provatia_kernel_testing::send_as_candidate(
        candidate_token,
        Method::POST,
        &["v1", "attempts", attempt, "end"],
        None,
    )
    .await;
    let completed: Value = http_client()
        .get(url.join("/v1/entry?seen=admitted&wait=55").expect("a path"))
        .header(AUTHORIZATION, format!("Bearer {entry_token}"))
        .send_checked()
        .await
        .json();
    assert_eq!(completed["state"], "completed");

    served.terminate();
    let (status, _) = served.exited().await.expect("the instance exits");

    assert!(status.success(), "{status:?}");
    let log = served.log();
    assert!(!log.is_empty(), "the instance logged its steps");
    for secret in [
        access_code.as_str(),
        platform_credential,
        &published.api_credential,
        &entry_token,
        candidate_token,
        "Budi Santoso",
        "2027-0042",
    ] {
        assert!(
            log.iter().all(|record| !record.contains(secret)),
            "a log record holds what it may not"
        );
    }
}
