//! The HTTP clients of tests.

use crate::{CONNECT_TIMEOUT, TOTAL_TIMEOUT};

/// A builder of an HTTP client whose timeouts make a service that stops
/// answering fail the test instead of hanging it. A client's connections
/// belong to the runtime that opened them, so a client serves one test.
///
/// It trusts no certificate, since a test speaks plain HTTP to servers of
/// its own machine: `reqwest` otherwise reads the machine's root
/// certificates again for each client, which takes 10 ms in a debug build,
/// and five times that on a busy machine.
pub fn http_client_builder() -> reqwest::ClientBuilder {
    reqwest::Client::builder()
        .tls_certs_only([])
        .connect_timeout(CONNECT_TIMEOUT)
        .timeout(TOTAL_TIMEOUT)
}

/// An HTTP client built by [`http_client_builder`] with nothing added.
///
/// # Panics
///
/// Panics if the client cannot be built.
#[must_use]
pub fn http_client() -> reqwest::Client {
    http_client_builder()
        .build()
        .expect("the HTTP client builds")
}
