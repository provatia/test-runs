//! The headers every response of a service carries, whatever its API, and
//! those of an API's answers.

use axum::Router;
use axum::http::{HeaderValue, header};
use tower_http::set_header::SetResponseHeaderLayer;

/// HTTP Strict Transport Security for a year, of the host and its
/// subdomains, as OWASP ASVS 5.0.0 requirement 3.4.1 asks at level 2. A
/// browser keeps it only from a response it received over HTTPS (RFC 6797,
/// section 8.1), so a service published over HTTPS, behind the proxy of
/// docs/kernel.md "In front of the services", is reached over HTTPS alone,
/// and one reached over HTTP, such as on a developer's computer, is not
/// affected.
const STRICT_TRANSPORT: HeaderValue =
    HeaderValue::from_static("max-age=31536000; includeSubDomains");

/// `router`, each of whose responses carries `Strict-Transport-Security`;
/// `X-Content-Type-Options: nosniff` (OWASP ASVS 5.0.0 requirement 3.4.4),
/// so that a browser takes a body for the type its response states and none
/// other; and, unless it states another, `Referrer-Policy: same-origin`
/// (requirement 3.4.5), so that a browser tells no other site its address,
/// which may hold a grant or the number of a score report.
pub fn with_security_headers<S: Clone + Send + Sync + 'static>(router: Router<S>) -> Router<S> {
    router
        .layer(SetResponseHeaderLayer::overriding(
            header::STRICT_TRANSPORT_SECURITY,
            STRICT_TRANSPORT,
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ))
        .layer(SetResponseHeaderLayer::if_not_present(
            header::REFERRER_POLICY,
            HeaderValue::from_static("same-origin"),
        ))
}

/// `router`, of an API, each of whose answers may hold what another
/// uploaded, such as the document of an item, and a person's data or a
/// secret: a browser that opens its address runs nothing of it, shows it in
/// no frame, and stores no copy (OWASP ASVS 5.0.0 requirements 3.2.1, 3.4.6,
/// and 14.3.2). An answer that states either header itself keeps its own,
/// such as an asset, which browsers store.
pub fn with_answer_headers<S: Clone + Send + Sync + 'static>(router: Router<S>) -> Router<S> {
    router
        .layer(SetResponseHeaderLayer::if_not_present(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static(
                "default-src 'none'; base-uri 'none'; frame-ancestors 'none'; sandbox",
            ),
        ))
        .layer(SetResponseHeaderLayer::if_not_present(
            header::CACHE_CONTROL,
            HeaderValue::from_static("no-store"),
        ))
}
