//! The kernel's HTTP endpoints: every endpoint under `/v1`, its OpenAPI
//! description, and the answer to any other path.
//!
//! The router and the description are built from one list of handlers, so
//! an endpoint under `/v1` is served exactly when it is described.

use std::sync::LazyLock;

use axum::extract::Request;
use axum::http::{HeaderValue, Uri, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::{Router, middleware};
use provatia_api::{cors, refuse_invalid_query, refuse_method};
use provatia_service::transactions::end_silent;
use provatia_service::{headers, telemetry};
use utoipa::openapi::OpenApi as Description;
use utoipa::openapi::security::{Http, HttpAuthScheme, SecurityScheme};
use utoipa::{Modify, OpenApi};
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::api::problem::{ApiError, Problem};
use crate::attempts::candidate::authentication::CANDIDATE_SESSION_TOKEN_SCHEME;
use crate::id::FileId;
use crate::instance::Instance;
use crate::tenancy::authentication::{API_CREDENTIAL_SCHEME, OPERATOR_CREDENTIAL_SCHEME};
use crate::{asset_urls, attempts, content, deliveries, events, tenancy};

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
        .fallback(|uri: Uri| async move {
            ApiError::not_found(format!(
                "no endpoint of the API is at {}; every endpoint begins with /v1",
                uri.path()
            ))
        })
        .layer(middleware::from_fn(refuse_method::<ApiError>))
        .with_state(instance);
    headers::with_answer_headers(router)
}

/// The router of every endpoint, and the description of the API.
fn router_and_description() -> (Router<Instance>, Description) {
    provatia_api::router_and_description(
        OpenApiRouter::with_openapi(Api::openapi()).nest("/v1", endpoints()),
    )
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
        let components = description.components.get_or_insert_default();
        for scheme in [
            API_CREDENTIAL_SCHEME,
            CANDIDATE_SESSION_TOKEN_SCHEME,
            OPERATOR_CREDENTIAL_SCHEME,
        ] {
            let bearer = Http::new(HttpAuthScheme::Bearer);
            components.add_security_scheme(scheme, SecurityScheme::Http(bearer));
        }
    }
}

/// The endpoints under `/v1`, with their description.
fn endpoints() -> OpenApiRouter<Instance> {
    OpenApiRouter::new()
        .routes(routes!(content::listing::list, content::creation::create))
        .routes(routes!(
            content::objects::get,
            content::objects::update,
            content::deletion::delete
        ))
        .routes(routes!(content::creation::create_version))
        .routes(routes!(content::versions::get))
        .routes(routes!(content::description::describe))
        .routes(routes!(content::referrers::list))
        .routes(routes!(content::deliveries::list))
        .routes(routes!(content::topics::list))
        .routes(routes!(content::roots::create))
        .routes(routes!(content::roots::file))
        .routes(routes!(content::packages::import))
        .routes(routes!(content::assets::create))
        .routes(routes!(content::exports::export))
        .routes(routes!(deliveries::list, deliveries::creation::create))
        .routes(routes!(
            deliveries::get,
            deliveries::changes::update,
            deliveries::deletion::delete
        ))
        .routes(routes!(
            attempts::management::observation::list,
            attempts::management::starting::start
        ))
        .routes(routes!(attempts::management::interventions::grant_time))
        .routes(routes!(attempts::management::result::scoring::supply))
        .routes(routes!(attempts::management::rescoring::rescore))
        .routes(routes!(attempts::management::corrected_content::list))
        .routes(routes!(attempts::management::annulment::get))
        .routes(routes!(attempts::management::erasure::erase))
        .routes(routes!(
            tenancy::tenants::list_tenants,
            tenancy::tenants::create_tenant
        ))
        .routes(routes!(
            tenancy::credentials::list_credentials,
            tenancy::credentials::issue_credential
        ))
        .routes(routes!(deliveries::close))
        .routes(routes!(attempts::management::observation::get))
        .routes(routes!(attempts::management::interventions::suspend))
        .routes(routes!(attempts::management::interventions::resume))
        .routes(routes!(attempts::management::interventions::terminate))
        .routes(routes!(
            attempts::management::candidate_session_tokens::issue,
            attempts::management::candidate_session_tokens::revoke
        ))
        .routes(routes!(
            attempts::management::review_policy::set_review_policy
        ))
        .routes(routes!(attempts::management::trail::get))
        .routes(routes!(attempts::management::result::get))
        .routes(routes!(attempts::management::result::get_revision))
        .routes(routes!(attempts::management::result::listing::list))
        .routes(routes!(attempts::management::result::views::get_item))
        .routes(routes!(attempts::management::result::answers::get))
        .routes(routes!(attempts::management::files::download))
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
        .route_layer(middleware::from_fn(refuse_invalid_query::<ApiError>))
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
        ApiError::unavailable("database").into_response()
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
    "authorization, content-type, ",
    "safe-exam-browser-page, safe-exam-browser-config-key-hash, safe-exam-browser-request-hash"
);

/// The candidate endpoints, callable from a browser on any origin.
fn candidate_endpoints() -> OpenApiRouter<Instance> {
    OpenApiRouter::new()
        .routes(routes!(attempts::candidate::view::session))
        .routes(routes!(attempts::candidate::view::item))
        .routes(routes!(attempts::candidate::responses::save))
        .routes(routes!(attempts::candidate::responses::play))
        .routes(routes!(attempts::candidate::comments::comment))
        .routes(routes!(attempts::candidate::files::upload))
        .routes(routes!(attempts::candidate::files::download_by_candidate))
        .routes(routes!(attempts::candidate::moves::move_candidate))
        .routes(routes!(attempts::candidate::submission::submit))
        .routes(routes!(attempts::candidate::breaks::take))
        .routes(routes!(attempts::candidate::breaks::end))
        .routes(routes!(attempts::candidate::completion::end))
        .routes(routes!(attempts::candidate::review::review))
        .routes(routes!(attempts::candidate::following::state))
        .route_layer(middleware::from_fn(end_silence))
        .route_layer(middleware::from_fn(refuse_invalid_query::<ApiError>))
        // A candidate endpoint may take a JSON body, and the hashes of Safe
        // Exam Browser a page read.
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
