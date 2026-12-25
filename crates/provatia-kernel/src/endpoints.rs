//! The kernel's HTTP endpoints: every endpoint under `/v1`, its OpenAPI
//! description, and the answer to any other path, beside the health
//! endpoints.
//!
//! The router and the description are built from one list of handlers, so
//! an endpoint under `/v1` is served exactly when it is described.

use std::sync::LazyLock;

use axum::extract::Request;
use axum::http::{HeaderValue, Uri, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::{Router, middleware};
use provatia_api::{cors, described, refuse_method, refuse_null_characters};
use provatia_service::transactions::end_silent;
use provatia_service::{headers, telemetry};
use utoipa::openapi::OpenApi as Description;
use utoipa::openapi::security::{Http, HttpAuthScheme, SecurityScheme};
use utoipa::{Modify, OpenApi};
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::api::authentication::{
    API_CREDENTIAL_SCHEME, CANDIDATE_SESSION_TOKEN_SCHEME, OPERATOR_CREDENTIAL_SCHEME,
};
use crate::api::problem::{ApiError, Problem};
use crate::id::FileId;
use crate::instance::Instance;
use crate::{asset_urls, attempts, content, deliveries, events, health, tenancy};

/// The OpenAPI description of the HTTP API, as pretty-printed JSON.
pub static DESCRIPTION: LazyLock<String> = LazyLock::new(|| {
    router_and_description()
        .1
        .to_pretty_json()
        .expect("the description serialises to JSON")
});

/// The HTTP API.
pub fn router(instance: Instance) -> Router {
    let router = router_and_description()
        .0
        .merge(health::router())
        .fallback(|uri: Uri| async move {
            ApiError::not_found(format!(
                "no endpoint of the API is at {}; every endpoint begins with /v1",
                uri.path()
            ))
        })
        .layer(middleware::from_fn(refuse_method::<ApiError>))
        .layer(middleware::from_fn(telemetry::observe))
        .with_state(instance);
    headers::with_security_headers(headers::with_answer_headers(router))
}

/// The router of every endpoint, and the description of the API.
fn router_and_description() -> (Router<Instance>, Description) {
    described(OpenApiRouter::with_openapi(Api::openapi()).nest("/v1", endpoints()))
}

#[derive(OpenApi)]
#[openapi(
    info(
        title = "Provatia kernel",
        description = "The kernel's HTTP API. `docs/kernel-api/` in the repository describes its conventions."
    ),
    modifiers(&SecuritySchemes),
    // The shared problem responses refer to the schema by name, and so do the
    // paths that name a candidate file, which no body holds.
    components(schemas(Problem, FileId)),
    tags(
        (name = "content", description = "Roots, and the content documents at paths within them"),
        (name = "deliveries", description = "Test versions made available to candidates"),
        (name = "attempts", description = "Candidates' attempts of deliveries, and their candidate session tokens"),
        (name = "assets", description = "Assets of a delivery, loaded by candidates' browsers"),
        (name = "results", description = "The results of completed attempts"),
        (name = "events", description = "The ordered log of what changed"),
        (name = "candidate", description = "A candidate's requests in an attempt, authenticated by a candidate session token"),
        (name = "operator", description = "Tenants and their API credentials, managed with the operator credential"),
        (name = "credential", description = "The API credential of a request, as its client reads it"),
        (name = "description", description = "This description of the API")
    )
)]
struct Api;

/// Adds the security schemes of API credentials, of candidate session
/// tokens, and of the operator credential.
struct SecuritySchemes;

impl Modify for SecuritySchemes {
    fn modify(&self, description: &mut Description) {
        description
            .components
            .get_or_insert_default()
            .add_security_scheme(
                API_CREDENTIAL_SCHEME,
                SecurityScheme::Http(Http::new(HttpAuthScheme::Bearer)),
            );
        description
            .components
            .get_or_insert_default()
            .add_security_scheme(
                CANDIDATE_SESSION_TOKEN_SCHEME,
                SecurityScheme::Http(Http::new(HttpAuthScheme::Bearer)),
            );
        description
            .components
            .get_or_insert_default()
            .add_security_scheme(
                OPERATOR_CREDENTIAL_SCHEME,
                SecurityScheme::Http(Http::new(HttpAuthScheme::Bearer)),
            );
    }
}

/// The endpoints under `/v1`, with their description.
fn endpoints() -> OpenApiRouter<Instance> {
    OpenApiRouter::new()
        .routes(routes!(content::list))
        .routes(routes!(content::referrers::list))
        .routes(routes!(content::topics::list))
        .routes(routes!(content::roots::create))
        .routes(routes!(content::roots::file))
        .routes(routes!(content::packages::import))
        .routes(routes!(content::assets::create))
        .routes(routes!(content::assessment_items::create))
        .routes(routes!(content::assessment_items::create_version))
        .routes(routes!(content::assessment_tests::create))
        .routes(routes!(content::assessment_tests::create_version))
        .routes(routes!(content::assessment_sections::create))
        .routes(routes!(content::assessment_sections::create_version))
        .routes(routes!(content::assessment_stimuli::create))
        .routes(routes!(content::assessment_stimuli::create_version))
        .routes(routes!(content::exports::export))
        .routes(routes!(deliveries::list, deliveries::creation::create))
        .routes(routes!(
            deliveries::get,
            deliveries::changes::update,
            deliveries::deletion::delete
        ))
        .routes(routes!(
            attempts::observation::list,
            attempts::starting::start
        ))
        .routes(routes!(attempts::interventions::grant_time))
        .routes(routes!(attempts::result::scoring::supply))
        .routes(routes!(attempts::rescoring::rescore))
        .routes(routes!(attempts::erasure::erase))
        .routes(routes!(
            tenancy::tenants::list_tenants,
            tenancy::tenants::create_tenant
        ))
        .routes(routes!(
            tenancy::credentials::list_credentials,
            tenancy::credentials::issue_credential
        ))
        .routes(routes!(
            content::assessment_items::get,
            content::assessment_items::update,
            content::assessment_items::delete
        ))
        .routes(routes!(content::assessment_items::version))
        .routes(routes!(content::assessment_items::describe))
        .routes(routes!(
            content::assessment_tests::get,
            content::assessment_tests::delete
        ))
        .routes(routes!(content::assessment_tests::version))
        .routes(routes!(content::assessment_tests::describe))
        .routes(routes!(
            content::assessment_sections::get,
            content::assessment_sections::delete
        ))
        .routes(routes!(content::assessment_sections::version))
        .routes(routes!(content::assessment_sections::describe))
        .routes(routes!(
            content::assessment_stimuli::get,
            content::assessment_stimuli::delete
        ))
        .routes(routes!(content::assessment_stimuli::version))
        .routes(routes!(content::assessment_stimuli::describe))
        .routes(routes!(deliveries::close))
        .routes(routes!(attempts::observation::get))
        .routes(routes!(attempts::interventions::suspend))
        .routes(routes!(attempts::interventions::resume))
        .routes(routes!(attempts::interventions::terminate))
        .routes(routes!(
            attempts::candidate_session_tokens::issue,
            attempts::candidate_session_tokens::revoke
        ))
        .routes(routes!(attempts::review::set_review_policy))
        .routes(routes!(attempts::trail::get))
        .routes(routes!(attempts::result::get))
        .routes(routes!(attempts::result::get_revision))
        .routes(routes!(attempts::result::listing::list))
        .routes(routes!(attempts::result::views::get_item))
        .routes(routes!(attempts::files::download))
        .routes(routes!(events::list))
        .routes(routes!(tenancy::tenants::get_tenant))
        .routes(routes!(tenancy::tenants::suspend_tenant))
        .routes(routes!(tenancy::tenants::reinstate_tenant))
        .routes(routes!(tenancy::usage::get_tenant_usage))
        .routes(routes!(tenancy::credentials::get_credential))
        .routes(routes!(tenancy::credentials::get_request_credential))
        .routes(routes!(tenancy::credentials::revoke_credential))
        .routes(routes!(openapi_document))
        .route_layer(middleware::from_fn(end_silence))
        .route_layer(middleware::from_fn(refuse_null_characters::<ApiError>))
        .merge(asset_endpoint())
        .merge(candidate_endpoints())
        .route_layer(middleware::from_fn(telemetry::record_route))
}

#[utoipa::path(
    get,
    path = "/openapi.json",
    operation_id = "get_openapi_description",
    tag = "description",
    summary = "Retrieve this description",
    description = "The OpenAPI 3.1 description of the API, which needs no credential.",
    responses((status = 200, description = "The OpenAPI 3.1 description of the API", body = serde_json::Value))
)]
async fn openapi_document() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "application/json")],
        DESCRIPTION.as_str(),
    )
}

/// Handles `request` with `next`, and answers 503 once its database server has
/// fallen silent. It runs within what lets a page of any origin read the
/// answer.
async fn end_silence(request: Request, next: Next) -> Response {
    end_silent(request, next, || {
        ApiError::database_unavailable().into_response()
    })
    .await
}

/// The asset endpoint, loaded by a candidate's browser from a page on any
/// origin.
fn asset_endpoint() -> OpenApiRouter<Instance> {
    OpenApiRouter::new()
        .routes(routes!(asset_urls::serve))
        .route_layer(middleware::from_fn(end_silence))
        .route_layer(middleware::from_fn(cors::allow_any_origin))
}

/// The request headers a page of any origin may send to a candidate
/// endpoint.
const CANDIDATE_REQUEST_HEADERS: &str = concat!(
    "authorization, content-type, idempotency-key, ",
    "safe-exam-browser-page, safe-exam-browser-config-key-hash, safe-exam-browser-request-hash"
);

/// The candidate endpoints, callable from a browser on any origin.
fn candidate_endpoints() -> OpenApiRouter<Instance> {
    OpenApiRouter::new()
        .routes(routes!(attempts::candidate::session))
        .routes(routes!(attempts::candidate::item))
        .routes(routes!(attempts::responses::save))
        .routes(routes!(attempts::responses::play))
        .routes(routes!(attempts::comments::comment))
        .routes(routes!(attempts::files::upload))
        .routes(routes!(attempts::files::download_by_candidate))
        .routes(routes!(attempts::moves::move_candidate))
        .routes(routes!(attempts::submission::submit))
        .routes(routes!(attempts::breaks::take))
        .routes(routes!(attempts::breaks::end))
        .routes(routes!(attempts::completion::end))
        .routes(routes!(attempts::review::review))
        .routes(routes!(attempts::following::state))
        .route_layer(middleware::from_fn(end_silence))
        .route_layer(middleware::from_fn(refuse_null_characters::<ApiError>))
        // A candidate endpoint may take a JSON body, an idempotency key, and
        // the hashes of Safe Exam Browser a page read.
        .route_layer(middleware::from_fn_with_state(
            HeaderValue::from_static(CANDIDATE_REQUEST_HEADERS),
            cors::answer_preflight,
        ))
        .route_layer(middleware::from_fn(cors::allow_any_origin))
}

#[cfg(test)]
mod tests {
    use super::*;

    use provatia_api::parameter::{MAX_LIMIT, MAX_WAIT_SECONDS};
    use serde_json::Value;

    /// The parameters named `name` of every operation the description holds.
    fn described(name: &str) -> Vec<Value> {
        let description: Value =
            serde_json::from_str(&DESCRIPTION).expect("the description is JSON");
        description["paths"]
            .as_object()
            .expect("the description has paths")
            .values()
            .filter_map(Value::as_object)
            .flat_map(|item| item.values())
            .filter_map(|operation| operation["parameters"].as_array())
            .flatten()
            .filter(|parameter| parameter["name"] == name)
            .cloned()
            .collect()
    }

    /// The description of `parameter`, its lines joined as prose.
    fn prose(parameter: &Value) -> String {
        parameter["description"]
            .as_str()
            .expect("a description")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }

    #[test]
    fn every_described_503_gives_a_retry_after() {
        let description: Value =
            serde_json::from_str(&DESCRIPTION).expect("the description is JSON");
        let unavailable: Vec<&Value> = description["paths"]
            .as_object()
            .expect("the description has paths")
            .values()
            .filter_map(Value::as_object)
            .flat_map(|item| item.values())
            .filter_map(|operation| operation["responses"].get("503"))
            .collect();
        assert!(!unavailable.is_empty(), "an operation answers 503");
        for response in unavailable {
            assert!(
                response["headers"].get("Retry-After").is_some(),
                "{response}"
            );
        }
    }

    #[test]
    fn the_described_bounds_of_limit_and_wait_are_the_constants() {
        let limits = described("limit");
        assert!(!limits.is_empty(), "an operation takes a limit");
        for limit in limits {
            assert_eq!(
                (&limit["schema"]["minimum"], &limit["schema"]["maximum"]),
                (&Value::from(1), &Value::from(MAX_LIMIT)),
                "{limit}"
            );
            let text = prose(&limit);
            assert!(
                text.contains(&format!("from 1 to {MAX_LIMIT}; {MAX_LIMIT} when omitted")),
                "{text}"
            );
        }
        let waits = described("wait");
        assert!(!waits.is_empty(), "an operation takes a wait");
        for wait in waits {
            assert_eq!(
                wait["schema"]["maximum"],
                Value::from(MAX_WAIT_SECONDS),
                "{wait}"
            );
            let text = prose(&wait);
            assert!(
                text.contains(&format!("up to {MAX_WAIT_SECONDS}")),
                "{text}"
            );
        }
    }
}
