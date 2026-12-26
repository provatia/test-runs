//! The stylesheet and the scripts the tool's pages load from the tool, so
//! that no page runs an inline script or style.

use axum::http::header;
use axum::response::IntoResponse;

/// The styles of the tool's pages: the parts every interface of Provatia
/// wears, and the layout of these pages.
const PAGES_STYLESHEET: &str = concat!(
    include_str!("../../../../packages/tokens/src/parts/page.css"),
    include_str!("../../../../packages/tokens/src/parts/focus.css"),
    include_str!("../../../../packages/tokens/src/parts/button.css"),
    include_str!("../../../../packages/tokens/src/parts/field.css"),
    include_str!("../../../../packages/tokens/src/parts/select.css"),
    include_str!("../../../../packages/tokens/src/parts/check.css"),
    include_str!("pages.css"),
);

/// The stylesheet of the tool's pages.
pub(crate) async fn pages_stylesheet() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
        PAGES_STYLESHEET,
    )
}

/// The script that submits a deep linking response's form.
pub(crate) async fn submit_script() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
        include_str!("submit.js"),
    )
}

/// The script that keeps a login's state in the learning platform's
/// postMessage storage and reads it back.
pub(crate) async fn platform_storage_script() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
        include_str!("platform-storage.js"),
    )
}

/// The script that says on the player's page that the learner's session has
/// ended.
pub(crate) async fn session_end_script() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
        include_str!("session-end.js"),
    )
}
