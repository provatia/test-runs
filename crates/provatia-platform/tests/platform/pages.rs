//! The pages of the two interfaces: the staff interface at every path
//! outside the API, the health endpoints, `candidate/`, and `reports/`, the
//! candidate interface under `candidate/`, and its lookup page of score
//! reports at `reports/` and under it, each with its content security
//! policy.

use provatia_platform::configuration;
use provatia_service_testing::http_client;
use reqwest::header::{CACHE_CONTROL, CONTENT_SECURITY_POLICY};
use reqwest::{Response, StatusCode};

use crate::instance::{Instance, PlatformDatabase};
use crate::support::KERNEL;

/// The content security policy of the pages, with the hash source of the
/// tests' bundles and the kernel the instance is a client of.
const POLICY: &str = "default-src 'none'; \
    script-src 'self' 'sha256-MTNVHnvhlTK7xn5Qnw/i4+ADAoIGxB/RUqyE7FXDPZw=' http://kernel.invalid/v1/assets/; \
    connect-src 'self' http://kernel.invalid; img-src 'self' data: http://kernel.invalid; \
    media-src 'self' blob: http://kernel.invalid; font-src 'self' http://kernel.invalid; \
    style-src 'self' 'unsafe-inline' http://kernel.invalid; base-uri 'self' http://kernel.invalid; \
    form-action 'none'; frame-ancestors 'self'";

/// The answer of `instance` to `GET path`.
async fn get(instance: &Instance, path: &str) -> Response {
    http_client()
        .get(instance.url().join(path).expect("a path"))
        .send()
        .await
        .expect("the instance answers")
}

/// Whether `response` is the page of the interface named `interface`, with
/// the pages' policy, validated before each use.
async fn is_page_of(response: Response, interface: &str) -> bool {
    response.status() == StatusCode::OK
        && response.headers()[CONTENT_SECURITY_POLICY] == POLICY
        && response.headers()[CACHE_CONTROL] == "no-cache"
        && response
            .text()
            .await
            .expect("a page")
            .contains(&format!("The {interface} interface of the tests"))
}

#[tokio::test]
async fn the_staff_interfaces_page_is_served_at_its_paths_with_the_pages_policy() {
    let instance = Instance::start(KERNEL).await;
    for path in ["/", "/examinations/exm_1", "/invitation"] {
        assert!(
            is_page_of(get(&instance, path).await, "staff").await,
            "{path}"
        );
    }
}

/// platform/candidate-interface#Recording interaction
/// platform/candidate-interface#Other content
/// platform/candidate-interface#Microphone limited by the pages
/// platform/candidate-interface#Camera of no page
#[tokio::test]
async fn the_candidate_interface_is_served_under_candidate_with_the_pages_policy_the_microphone_for_its_origin_alone_and_no_camera()
 {
    let instance = Instance::start(KERNEL).await;

    let response = get(&instance, "/candidate/").await;
    assert_eq!(
        response.headers()["permissions-policy"],
        "microphone=(self), camera=()"
    );
    assert!(is_page_of(response, "candidate").await);
    let staff = get(&instance, "/").await;
    assert!(staff.headers().get("permissions-policy").is_none());
}

/// platform/candidate-interface#Address typed without its last slash
#[tokio::test]
async fn the_address_of_the_candidate_interface_without_its_last_slash_leads_to_the_one_with_it() {
    let instance = Instance::start(KERNEL).await;
    let response = get(&instance, "/candidate").await;
    assert_eq!(response.url().path(), "/candidate/");
    assert!(is_page_of(response, "candidate").await);
}

/// platform/score-reports#Lookup page without a number
/// platform/score-reports#Report looked up by its number
#[tokio::test]
async fn the_lookup_page_of_score_reports_is_served_at_reports_and_under_it_with_the_pages_policy()
{
    let instance = Instance::start(KERNEL).await;
    for path in [
        "/reports",
        "/reports/",
        "/reports/index.html",
        "/reports/ABCD2345EFGH6789",
    ] {
        let response = get(&instance, path).await;
        assert_eq!(
            response.headers()["permissions-policy"],
            "microphone=(self), camera=()",
            "{path}"
        );
        assert!(is_page_of(response, "report lookup").await, "{path}");
    }
}

#[tokio::test]
async fn a_script_neither_interface_holds_is_not_found_with_the_pages_policy() {
    let instance = Instance::start(KERNEL).await;
    for path in [
        "/assets/index-A0.js",
        "/candidate/assets/index-A0.js",
        "/candidate/examinations",
    ] {
        let response = get(&instance, path).await;
        assert_eq!(response.status(), StatusCode::NOT_FOUND, "{path}");
        assert_eq!(
            response.headers()[CONTENT_SECURITY_POLICY],
            POLICY,
            "{path}"
        );
    }
}

#[tokio::test]
async fn the_health_endpoints_are_no_page() {
    let instance = Instance::start(KERNEL).await;
    let live = get(&instance, "/health/live").await;
    assert_eq!(live.status(), StatusCode::OK);
    assert_eq!(
        live.headers()[CONTENT_SECURITY_POLICY],
        "default-src 'none'; base-uri 'none'; frame-ancestors 'none'; sandbox"
    );
}

#[tokio::test]
async fn a_bundle_without_its_frame_script_hashes_is_refused_with_status_2_naming_the_file() {
    let database = PlatformDatabase::create().await;

    let output = provatia_service_testing::output(
        database
            .command(env!("CARGO_BIN_EXE_provatia-platform"), KERNEL)
            .env(
                configuration::CANDIDATE_INTERFACE_DIRECTORY,
                env!("CARGO_MANIFEST_DIR"),
            )
            .arg("serve"),
    )
    .expect("the assessment platform runs and exits");

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(2), "{stderr}");
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/frame-script-hashes.json");
    assert!(stderr.contains(file), "{stderr}");
}

/// platform/operations#Health asked at a mistyped path
#[tokio::test]
async fn a_path_of_no_endpoint_is_not_found_and_shows_no_page() {
    let instance = Instance::start(KERNEL).await;
    for path in [
        "/v1",
        "/v1/",
        "/v1/none",
        "/health",
        "/health/",
        "/health/none",
    ] {
        let answer = get(&instance, path).await;
        assert_eq!(answer.status(), StatusCode::NOT_FOUND, "{path}");
    }
}
