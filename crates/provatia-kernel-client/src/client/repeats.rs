//! The repeats of a request answered with 503 Service Unavailable, which
//! says that the kernel, or a proxy before it, is overloaded for now and that
//! the request may be sent again (RFC 9110, section 15.6.4): only one whose
//! repeat has the effect of one request (section 9.2.2), and only while the
//! answer can still come within the time a request has.

use std::time::{Duration, SystemTime};

use reqwest::header::RETRY_AFTER;
use reqwest::{Method, Request, Response, StatusCode};
use tokio::time::Instant;

use super::{HttpClient, IDEMPOTENCY_KEY};

/// The ceiling of the pause before the first repeat.
const FIRST_CEILING: Duration = Duration::from_secs(1);

/// The greatest ceiling of a pause: the ceiling doubles with each repeat.
const MAX_CEILING: Duration = Duration::from_secs(8);

/// How long after a request was first sent a repeat of it may begin: a
/// caller waits no longer for a busy kernel than for one that does not
/// answer.
const REPEATS_WITHIN: Duration = HttpClient::REQUEST_TIMEOUT;

/// The repeats of one request.
#[derive(Debug)]
pub(super) struct Repeats {
    first_sent: Instant,
    ceiling: Duration,
}

impl Repeats {
    /// The repeats of a request sent now.
    pub(super) fn new() -> Self {
        Self {
            first_sent: Instant::now(),
            ceiling: FIRST_CEILING,
        }
    }

    /// The pause before the request is sent again after `response`, or
    /// `None` when it is not sent again: the answer is no 503, or the repeat
    /// would begin past [`REPEATS_WITHIN`]. The pause is the time the
    /// answer's `Retry-After` asks for, and then a time drawn from above half
    /// the ceiling up to it, so that the clients told the same time send
    /// apart.
    pub(super) fn pause(&mut self, response: &Response) -> Option<Duration> {
        if response.status() != StatusCode::SERVICE_UNAVAILABLE {
            return None;
        }
        let drawn = self.ceiling.mul_f64(1.0 - random_fraction() / 2.0);
        self.ceiling = (self.ceiling * 2).min(MAX_CEILING);
        let pause = retry_after(response).saturating_add(drawn);
        let left = REPEATS_WITHIN.saturating_sub(self.first_sent.elapsed());
        (pause < left).then_some(pause)
    }
}

/// The time the `Retry-After` of `response` asks the client to wait (RFC
/// 9110, section 10.2.3): its delay in seconds, or the time until its
/// HTTP-date, in any of the three formats a recipient accepts (section
/// 5.6.7); none when it has neither.
fn retry_after(response: &Response) -> Duration {
    let Some(value) = response
        .headers()
        .get(RETRY_AFTER)
        .and_then(|value| value.to_str().ok())
        .map(str::trim)
    else {
        return Duration::ZERO;
    };
    if !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit()) {
        // A delay past what a `u64` holds is one no request outlasts.
        return value.parse().map_or(Duration::MAX, Duration::from_secs);
    }
    httpdate::parse_http_date(value)
        .ok()
        .and_then(|date| date.duration_since(SystemTime::now()).ok())
        .unwrap_or(Duration::ZERO)
}

/// Whether `request` has the effect of one when it is sent again, as its
/// method (RFC 9110, section 9.2.2) or its `Idempotency-Key` says.
pub(super) fn is_idempotent(request: &Request) -> bool {
    matches!(
        *request.method(),
        Method::GET | Method::HEAD | Method::PUT | Method::DELETE | Method::OPTIONS
    ) || request.headers().contains_key(IDEMPOTENCY_KEY)
}

/// A number drawn from 0 up to 1.
fn random_fraction() -> f64 {
    let mut bytes = [0; 4];
    getrandom::fill(&mut bytes).expect("the operating system supplies random bytes");
    f64::from(u32::from_le_bytes(bytes)) / f64::from(u32::MAX)
}
