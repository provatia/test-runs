//! The assessment platform's HTTP endpoints: the router of every endpoint
//! under `/v1`, its OpenAPI description, and a problem document with
//! `not_found` for every other path under it and under `/health`.
//!
//! The router and the description are built from one list of handlers, so
//! an endpoint under `/v1` is served exactly when it is described.

use std::sync::LazyLock;

use axum::extract::Request;
use axum::http::{HeaderValue, Uri, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::routing::any;
use axum::{Router, middleware};
use provatia_api::{cors, read_short, refuse_invalid_query, refuse_method};
use provatia_service::transactions::end_silent;
use provatia_service::{headers, telemetry};
use utoipa::openapi::OpenApi as Description;
use utoipa::openapi::security::{ApiKey, ApiKeyValue, Http, HttpAuthScheme, SecurityScheme};
use utoipa::{Modify, OpenApi};
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::api::problem::{ApiError, Problem, describe_problems};
use crate::api::{completion, session};
use crate::id::{FileId, OrganizationId};
use crate::state::ApiState;
use crate::{
    admission, candidates, cohort_scoring, content, examinations, invigilation, marking,
    organization_settings, platform_credentials, records, results, staff,
};

/// The name of the security scheme of a staff session.
const STAFF_SESSION_SCHEME: &str = "staff_session";
/// The name of the security scheme of a platform credential.
const PLATFORM_CREDENTIAL_SCHEME: &str = "platform_credential";
/// The name of the security scheme of a sign-in link.
const SIGN_IN_LINK_SCHEME: &str = "sign_in_link";
/// The name of the security scheme of an entry token.
const ENTRY_TOKEN_SCHEME: &str = "entry_token";

/// The longest body of an endpoint that takes one from whoever has no account
/// and no entry, in bytes: 16 KiB, five times the longest email address,
/// password, and code together, each character escaped. Chosen, not measured.
const MAX_STRANGER_BODY_BYTES: usize = 16 * 1024;

/// The OpenAPI description of the HTTP API, as pretty-printed JSON.
pub static DESCRIPTION: LazyLock<String> = LazyLock::new(|| {
    router_and_description()
        .1
        .to_pretty_json()
        .expect("the description serialises to JSON")
});

/// The paths at which there is no endpoint, unless another route has them:
/// the staff interface's page, which every other path shows with 200, would
/// have a client or a monitor that asks a mistyped one believe it answered.
const WITHOUT_ENDPOINT: [&str; 6] = [
    "/v1",
    "/v1/",
    "/v1/{*path}",
    "/health",
    "/health/",
    "/health/{*path}",
];

/// The HTTP API, with `state`: its endpoints under `/v1`, and a problem
/// document at every other path there and under `/health`.
pub(crate) fn router(state: ApiState) -> Router {
    let mut router = router_and_description().0;
    for path in WITHOUT_ENDPOINT {
        router = router.route(
            path,
            any(|uri: Uri| async move {
                ApiError::not_found(format!("no endpoint is at {}", uri.path()))
            }),
        );
    }
    let router = router
        .layer(middleware::from_fn(refuse_method::<ApiError>))
        .route_layer(middleware::from_fn(telemetry::record_route))
        .layer(middleware::from_fn(|request, next| {
            end_silent(request, next, ApiError::of_silence)
        }))
        .layer(middleware::from_fn(completion::complete))
        .with_state(state);
    headers::with_answer_headers(router)
}

/// The router of every endpoint under `/v1`, and the description of the
/// API.
fn router_and_description() -> (Router<ApiState>, Description) {
    let (router, mut description) = provatia_api::router_and_description(
        OpenApiRouter::with_openapi(Api::openapi()).nest("/v1", endpoints()),
    );
    describe_problems(&mut description);
    (router, description)
}

#[derive(OpenApi)]
#[openapi(
    info(
        title = "Provatia assessment platform",
        // As the paths have it. The release's, which utoipa takes otherwise,
        // would change the committed description with each release.
        version = "1",
        description = "The assessment platform's HTTP API. `docs/platform-api/` in the repository is its guide."
    ),
    modifiers(&SecuritySchemes),
    // The problem responses of every endpoint, and the path of a file, refer
    // to the schemas by name.
    components(schemas(Problem, FileId, OrganizationId)),
    tags(
        (name = "sign-in", description = "Signing in and out, and the sign-in links with which a staff member sets a password and enrols in two-step verification"),
        (name = "staff", description = "A staff member's own operations"),
        (name = "staff-members", description = "The organisation's staff members, which an administrator creates, retrieves, changes, resets, deactivates, and activates"),
        (name = "platform-credentials", description = "The organisation's platform credentials, which an administrator issues, retrieves, and revokes, and which clients send to the staff endpoints"),
        (name = "audit", description = "The audit trail: who changed what in the organisation, and when"),
        (name = "events", description = "The event log: the changes of state a client of the organisation follows, in the order they were recorded"),
        (name = "content", description = "The item bank: the content of the organisation's tenant in the kernel"),
        (name = "candidates", description = "Candidate records, with their groups, access needs, and photos"),
        (name = "examinations", description = "Examinations, their entries, and their publication, which creates each examination's delivery in the kernel"),
        (name = "invigilation", description = "Following the attempts of an examination, intervening in them, and recording incidents"),
        (name = "results", description = "The results of an examination, as the kernel holds them, and their release. An instance answers 2 lists or exports of an organisation's results at once, so a client reads those of many examinations one after another"),
        (name = "marking", description = "Marking the responses no machine scores, blind to the candidate, once their attempt is completed"),
        (name = "candidate", description = "A candidate's entry: entering with an access code, and following the entry with its entry token"),
        (name = "description", description = "This description of the API")
    )
)]
struct Api;

/// Adds the security schemes of a staff session, carried in its cookie, and
/// of the secrets sent as bearer tokens.
struct SecuritySchemes;

impl Modify for SecuritySchemes {
    fn modify(&self, description: &mut Description) {
        let components = description.components.get_or_insert_default();
        components.add_security_scheme(
            STAFF_SESSION_SCHEME,
            SecurityScheme::ApiKey(ApiKey::Cookie(ApiKeyValue::new(session::COOKIE_NAME))),
        );
        components.add_security_scheme(
            PLATFORM_CREDENTIAL_SCHEME,
            SecurityScheme::Http(Http::new(HttpAuthScheme::Bearer)),
        );
        components.add_security_scheme(
            SIGN_IN_LINK_SCHEME,
            SecurityScheme::Http(Http::new(HttpAuthScheme::Bearer)),
        );
        components.add_security_scheme(
            ENTRY_TOKEN_SCHEME,
            SecurityScheme::Http(Http::new(HttpAuthScheme::Bearer)),
        );
    }
}

/// The endpoints under `/v1`, with their description.
fn endpoints() -> OpenApiRouter<ApiState> {
    OpenApiRouter::new()
        .merge(sign_in_endpoints())
        .merge(staff_endpoints())
        .merge(content_endpoints())
        .merge(examination_endpoints())
        .merge(marking_endpoints())
        .routes(routes!(openapi_document))
        .route_layer(middleware::from_fn(refuse_invalid_query::<ApiError>))
        .merge(candidate_endpoints())
}

/// The endpoints that take a body from whoever has no staff session yet.
fn sign_in_endpoints() -> OpenApiRouter<ApiState> {
    OpenApiRouter::new()
        .routes(routes!(staff::sign_in::sign_in))
        .routes(routes!(staff::sign_in::set_password))
        .routes(routes!(staff::sign_in::confirm_enrollment))
        .route_layer(middleware::from_fn(limit_stranger))
}

/// The endpoints of staff, platform credentials, and records.
fn staff_endpoints() -> OpenApiRouter<ApiState> {
    OpenApiRouter::new()
        .routes(routes!(staff::sign_in::sign_out))
        .routes(routes!(staff::sign_in::start_enrollment))
        .routes(routes!(staff::own::read, staff::own::update))
        .routes(routes!(staff::own::change_password))
        .routes(routes!(staff::own::confirm))
        .routes(routes!(staff::own::list_sessions))
        .routes(routes!(staff::own::end_session))
        .routes(routes!(staff::own::end_other_sessions))
        .routes(routes!(staff::members::list, staff::members::create))
        .routes(routes!(staff::import::import))
        .routes(routes!(staff::members::get, staff::members::update))
        .routes(routes!(staff::members::reset))
        .routes(routes!(staff::members::deactivate))
        .routes(routes!(staff::members::activate))
        .routes(routes!(staff::members::remove_name))
        .routes(routes!(
            platform_credentials::list_platform_credentials,
            platform_credentials::issue
        ))
        .routes(routes!(platform_credentials::get))
        .routes(routes!(platform_credentials::revoke))
        .routes(routes!(
            organization_settings::get_organization,
            organization_settings::update_organization
        ))
        .routes(routes!(records::audit::list))
        .routes(routes!(records::events::list))
}

/// The endpoints of the item bank.
fn content_endpoints() -> OpenApiRouter<ApiState> {
    OpenApiRouter::new()
        .routes(routes!(content::endpoints::list))
        .routes(routes!(
            content::endpoints::get,
            content::topics::update,
            content::deletion::delete_content
        ))
        .routes(routes!(content::endpoints::get_version))
        .routes(routes!(content::references::list))
        .routes(routes!(content::examinations::list))
        .routes(routes!(content::topics::list))
        .routes(routes!(content::endpoints::describe_version))
        .routes(routes!(content::packages::export))
        .routes(routes!(
            content::test_assembly::endpoints::list,
            content::test_assembly::endpoints::create
        ))
        .routes(routes!(content::test_assembly::endpoints::get))
        .routes(routes!(content::test_assembly::endpoints::get_assembly))
        .routes(routes!(content::test_assembly::endpoints::revise))
        .routes(routes!(content::exchange::list))
        .routes(routes!(content::exchange::exchange))
        .routes(routes!(content::test_templates::endpoints::list))
        .routes(routes!(content::test_templates::endpoints::get))
        .routes(routes!(content::test_templates::endpoints::make_test))
        .routes(routes!(content::previews::start))
        .routes(routes!(content::previews::end))
        .routes(routes!(content::packages::import))
        .routes(routes!(content::question_sets::endpoints::create))
        .routes(routes!(content::question_sets::endpoints::get))
        .routes(routes!(content::question_sets::endpoints::change))
        .routes(routes!(content::questions::endpoints::create))
        .routes(routes!(content::questions::endpoints::get))
        .routes(routes!(content::questions::endpoints::change))
        .routes(routes!(content::questions::passages::create))
        .routes(routes!(content::questions::passages::get))
        .routes(routes!(content::questions::passages::change))
        .routes(routes!(content::questions::files::store))
        .routes(routes!(content::questions::files::get))
}

/// The endpoints of candidate records, examinations, admission, and
/// invigilation.
fn examination_endpoints() -> OpenApiRouter<ApiState> {
    OpenApiRouter::new()
        .routes(routes!(
            candidates::endpoints::list,
            candidates::endpoints::create
        ))
        .routes(routes!(
            candidates::endpoints::get,
            candidates::endpoints::update,
            candidates::erasures::erase
        ))
        .routes(routes!(candidates::import::import))
        .routes(routes!(candidates::export::export))
        .routes(routes!(
            candidates::photos::store,
            candidates::photos::remove
        ))
        .routes(routes!(candidates::photos::get_photo))
        .routes(routes!(
            candidates::groups::list_groups,
            candidates::groups::create
        ))
        .routes(routes!(
            candidates::groups::get,
            candidates::groups::update,
            candidates::groups::delete_group
        ))
        .routes(routes!(candidates::groups::add_members))
        .routes(routes!(candidates::groups::remove_member))
        .routes(routes!(
            examinations::endpoints::list,
            examinations::endpoints::create
        ))
        .routes(routes!(
            examinations::endpoints::get,
            examinations::changes::update,
            examinations::deletion::delete
        ))
        .routes(routes!(crate::safe_exam_browser::endpoints::download))
        .routes(routes!(examinations::publication::publish))
        .routes(routes!(examinations::access_codes::disclose))
        .routes(routes!(examinations::access_codes::replace))
        .routes(routes!(examinations::closing::close))
        .routes(routes!(
            examinations::entries::endpoints::list,
            examinations::entries::endpoints::add
        ))
        .routes(routes!(examinations::entries::import::import))
        .routes(routes!(admission::endpoints::admit_entry))
        .routes(routes!(admission::endpoints::admit_every))
        .routes(routes!(admission::endpoints::refuse))
        .routes(routes!(
            examinations::entries::endpoints::get,
            examinations::entries::endpoints::delete,
            examinations::entries::endpoints::update
        ))
        .routes(routes!(examinations::entries::additional_times::list))
        .routes(routes!(examinations::entries::given_scores::give))
        .routes(routes!(examinations::room_change::change_rooms))
        .routes(routes!(examinations::withdrawals::withdraw))
        .routes(routes!(examinations::withdrawals::reinstate))
        .routes(routes!(examinations::moves::move_entry))
        .routes(routes!(invigilation::observation::observe))
        .routes(routes!(invigilation::observation::count))
        .routes(routes!(invigilation::observation::observe_entry))
        .routes(routes!(invigilation::interventions::endpoints::suspend))
        .routes(routes!(invigilation::interventions::endpoints::resume))
        .routes(routes!(invigilation::interventions::endpoints::grant_time))
        .routes(routes!(invigilation::interventions::endpoints::terminate))
        .routes(routes!(invigilation::interventions::liftings::lift))
        .routes(routes!(
            invigilation::interventions::endpoints::suspend_each
        ))
        .routes(routes!(invigilation::interventions::endpoints::resume_each))
        .routes(routes!(
            invigilation::interventions::endpoints::grant_time_to_each
        ))
        .routes(routes!(invigilation::incidents::record))
        .routes(routes!(
            invigilation::incidents::list_incidents,
            invigilation::incidents::record_shared
        ))
        .routes(routes!(invigilation::entry_record::get))
        .routes(routes!(invigilation::report::get))
        .routes(routes!(invigilation::report::sign))
        .routes(routes!(
            admission::start_codes::release,
            admission::start_codes::get
        ))
        .routes(routes!(crate::safe_exam_browser::quit_passwords::disclose))
}

/// The endpoints of results and marking.
fn marking_endpoints() -> OpenApiRouter<ApiState> {
    OpenApiRouter::new()
        .routes(routes!(results::endpoints::list))
        .routes(routes!(results::export::export))
        .routes(routes!(results::answers::export))
        .routes(routes!(crate::score_reports::downloads::download_all))
        .routes(routes!(
            results::releases::count,
            results::releases::release
        ))
        .routes(routes!(results::corrected_content::list))
        .routes(routes!(results::rescorings::rescore))
        .routes(routes!(results::rescoring_changes::list))
        .routes(routes!(results::annulments::get))
        .routes(routes!(results::key_confirmations::confirm))
        .routes(routes!(results::holds::hold))
        .routes(routes!(cohort_scoring::endpoints::compute))
        .routes(routes!(results::endpoints::list_of_candidate_record))
        .routes(routes!(results::of_attempt::get))
        .routes(routes!(results::of_attempt::get_item))
        .routes(routes!(crate::score_reports::downloads::download))
        .routes(routes!(results::outcomes::give))
        .routes(routes!(results::of_attempt::get_file))
        .routes(routes!(marking::progress::examinations_to_mark))
        .routes(routes!(marking::progress::examinations_marked))
        .routes(routes!(marking::progress::marking_progress))
        .routes(routes!(marking::markers::get, marking::markers::put))
        .routes(routes!(marking::comparison::compare))
        .routes(routes!(marking::taking::take))
        .routes(routes!(marking::taking::take_adjudication))
        .routes(routes!(marking::taking::get))
        .routes(routes!(marking::taking::get_file))
        .routes(routes!(marking::taking::return_taken))
        .routes(routes!(marking::marks::own::list))
        .routes(routes!(marking::marks::own::put))
        .routes(routes!(
            marking::marks::endpoints::list,
            marking::marks::endpoints::record
        ))
        .routes(routes!(marking::corrections::correct))
}

/// The candidate endpoints, callable from a page of any origin; the staff
/// and sign-in endpoints grant no cross-origin access.
fn candidate_endpoints() -> OpenApiRouter<ApiState> {
    OpenApiRouter::new()
        .routes(routes!(
            admission::candidate::follow,
            admission::candidate::enter
        ))
        .routes(routes!(admission::candidate::start))
        .routes(routes!(admission::candidate::candidate_session_token))
        .routes(routes!(results::candidate::results))
        .routes(routes!(results::candidate::review))
        .routes(routes!(results::choices::read))
        .routes(routes!(results::choices::choose))
        .routes(routes!(crate::score_board::read))
        .routes(routes!(crate::score_reports::endpoints::look_up))
        .routes(routes!(crate::score_reports::endpoints::read_keys))
        .routes(routes!(
            crate::score_reports::downloads::download_as_candidate
        ))
        .routes(routes!(crate::safe_exam_browser::endpoints::read))
        .route_layer(middleware::from_fn(limit_stranger))
        .route_layer(middleware::from_fn(refuse_invalid_query::<ApiError>))
        // A candidate endpoint may take a JSON body, an entry token, and the
        // hashes of Safe Exam Browser a page read.
        .route_layer(middleware::from_fn_with_state(
            HeaderValue::from_static(concat!(
                "authorization, content-type, ",
                "safe-exam-browser-page, safe-exam-browser-config-key-hash, safe-exam-browser-request-hash"
            )),
            cors::answer_preflight,
        ))
        .route_layer(middleware::from_fn(cors::allow_any_origin))
}

/// Handles `request` with `next` once its whole body has arrived, and refuses
/// one of more than [`MAX_STRANGER_BODY_BYTES`]: anybody may send it.
async fn limit_stranger(request: Request, next: Next) -> Response {
    let (head, body) = request.into_parts();
    match read_short(body, MAX_STRANGER_BODY_BYTES).await {
        Ok(body) => next.run(Request::from_parts(head, body.into())).await,
        Err(refused) => ApiError::from(refused).into_response(),
    }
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
