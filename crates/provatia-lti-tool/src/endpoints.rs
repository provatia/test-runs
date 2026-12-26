//! The tool's HTTP endpoints.

use std::time::Duration;

use axum::body::{Body, Bytes};
use axum::extract::{DefaultBodyLimit, FromRequest, Request, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router, middleware};
use provatia_service::transactions::end_silent;
use provatia_service::{bundle, headers, telemetry};
use serde_json::{Value, json};

use crate::pages::{Pages, Step, files};
use crate::paths::{
    CONFIGURATION, DEEP_LINKING, KEY_SET, LAUNCH, LOGIN, PAGES_STYLESHEET, PLATFORM_STORAGE_SCRIPT,
    PLAYER, SESSION_END_SCRIPT, SUBMIT_SCRIPT,
};
use crate::signing_keys::ACTIVATION_DELAY;
use crate::state::ToolState;
use crate::{deep_linking, launch};

/// Maximum request body, in bytes. A login initiation is a few
/// parameters, and a launch an ID token whose claims are a few kilobytes,
/// so 64 KiB serves every learning platform and keeps an unauthenticated
/// request from holding more of the tool's memory.
const MAX_BODY_BYTES: usize = 64 * 1024;

/// How long a learning platform may keep the key set, the `max-age` of its
/// response: half the delay between publishing a rotated key and signing
/// with it, so that a learning platform that keeps the set for its
/// `max-age` fetches it again before the new key signs, with the other
/// half left for the clocks of the instances and the learning platform to
/// differ.
const KEY_SET_MAX_AGE: Duration = Duration::from_secs(ACTIVATION_DELAY.as_secs() / 2);

/// The tool's endpoints, at the root of its public URL.
pub(crate) fn router(state: ToolState) -> Router {
    let player = bundle::router::<()>(&state.configuration.player_directory, None);
    let router = Router::new()
        .route(
            &format!("/{LOGIN}"),
            get(launch::login_by_get).post(launch::login_by_post),
        )
        .route(&format!("/{LAUNCH}"), post(launch::launch))
        .route(&format!("/{LAUNCH}/{{choice}}"), post(launch::choose))
        .route(
            &format!("/{DEEP_LINKING}/{{session}}"),
            get(deep_linking::picker).post(deep_linking::choose),
        )
        .route(
            &format!("/{PAGES_STYLESHEET}"),
            get(files::pages_stylesheet),
        )
        .route(&format!("/{SUBMIT_SCRIPT}"), get(files::submit_script))
        .route(
            &format!("/{PLATFORM_STORAGE_SCRIPT}"),
            get(files::platform_storage_script),
        )
        .route(
            &format!("/{SESSION_END_SCRIPT}"),
            get(files::session_end_script),
        )
        .route(&format!("/{KEY_SET}"), get(key_set))
        .route(&format!("/{CONFIGURATION}"), get(configuration))
        .nest_service(&format!("/{PLAYER}"), player)
        .route_layer(middleware::from_fn(refuse_null_characters))
        .route_layer(middleware::from_fn(telemetry::record_route))
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
        .layer(middleware::from_fn_with_state(state.clone(), end_silence))
        .with_state(state);
    headers::with_answer_headers(router)
}

/// Handles `request` with `next`, and answers with the page of a failure,
/// and 503, once the database's server fell silent.
async fn end_silence(State(state): State<ToolState>, request: Request, next: Next) -> Response {
    let urls = &state.configuration.public_urls;
    let pages = Pages::new(urls, request.headers());
    let step = if request
        .uri()
        .path()
        .starts_with(&format!("/{DEEP_LINKING}/"))
    {
        Step::Choice
    } else {
        Step::Launch
    };
    end_silent(request, next, || pages.unavailable(step)).await
}

/// Refuses a request whose address or form holds the character U+0000, which
/// PostgreSQL takes in no text. Anyone may send one, and what fails in the
/// database is logged for the operator.
async fn refuse_null_characters(request: Request, next: Next) -> Response {
    let (parts, body) = request.into_parts();
    let form = match Bytes::from_request(Request::from_parts(parts.clone(), body), &()).await {
        Ok(form) => form,
        Err(refusal) => return refusal.into_response(),
    };
    let holds_null = |text: &[u8]| text.contains(&0) || text.windows(3).any(|code| code == b"%00");
    if holds_null(parts.uri.to_string().as_bytes()) || holds_null(&form) {
        let reason = "the request holds the character U+0000";
        return (StatusCode::BAD_REQUEST, reason).into_response();
    }
    next.run(Request::from_parts(parts, Body::from(form))).await
}

/// The tool's key set: the public keys of the signing keys it publishes
/// now, read for each request so that a rotation is published at once, and
/// kept by a learning platform for at most [`KEY_SET_MAX_AGE`].
async fn key_set(State(state): State<ToolState>, headers: HeaderMap) -> Response {
    match state.key_set().await {
        Ok(key_set) => (
            [(
                header::CACHE_CONTROL,
                format!("max-age={}", KEY_SET_MAX_AGE.as_secs()),
            )],
            Json(key_set),
        )
            .into_response(),
        Err(error) => Pages::new(&state.configuration.public_urls, &headers).failure(
            Step::Launch,
            "the key set cannot be read",
            &error,
        ),
    }
}

/// The values a learning platform registers the tool with, named as in the
/// client metadata of OpenID Connect Dynamic Client Registration 1.0,
/// section 2, with the target link URI of LTI 1.3 Core, section 5.3.4.
async fn configuration(State(state): State<ToolState>) -> Json<Value> {
    let urls = &state.configuration.public_urls;
    Json(json!({
        "initiate_login_uri": urls.login.as_str(),
        "redirect_uris": [urls.launch.as_str()],
        "target_link_uri": urls.launch.as_str(),
        "jwks_uri": urls.key_set.as_str(),
    }))
}
