//! The repeats of a request whose repeat has the effect of one request (RFC
//! 9110, section 9.2.2): after an answer of 503 Service Unavailable, which
//! says that the kernel, or a proxy before it, is overloaded for now and that
//! the request may be sent again (section 15.6.4), and once after an answer
//! that was lost on its way. Each begins only while its answer can still come
//! within the time a request has.

use std::mem;
use std::time::Duration;

use reqwest::header::RETRY_AFTER;
use reqwest::{Request, Response, StatusCode};
use tokio::time::Instant;

use super::{HttpClient, IDEMPOTENCY_KEY};
use crate::error::RequestError;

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
    /// Whether an answer was lost already.
    lost: bool,
}

impl Repeats {
    /// The repeats of a request sent now.
    pub(super) fn new() -> Self {
        Self {
            first_sent: Instant::now(),
            ceiling: FIRST_CEILING,
            lost: false,
        }
    }

    /// The pause before the request is sent again after `response`, or
    /// `None` when it is not sent again: the answer is no 503, or no repeat
    /// may begin after the pause.
    pub(super) fn after_busy(&mut self, response: &Response) -> Option<Duration> {
        if response.status() != StatusCode::SERVICE_UNAVAILABLE {
            return None;
        }
        self.pause(retry_after(response))
    }

    /// The pause before the request is sent again after `error`, or `None`
    /// when it is not sent again: its answer was not lost, one was before, or
    /// no repeat may begin after the pause.
    pub(super) fn after_loss(&mut self, error: &RequestError) -> Option<Duration> {
        if !error.is_lost() || mem::replace(&mut self.lost, true) {
            return None;
        }
        self.pause(Duration::ZERO)
    }

    /// The time `asked`, and then a time drawn from above half the ceiling up
    /// to it, so that the clients told the same time send apart; or `None`
    /// where the repeat would begin past [`REPEATS_WITHIN`].
    fn pause(&mut self, asked: Duration) -> Option<Duration> {
        let drawn = self.ceiling.mul_f64(1.0 - random_fraction() / 2.0);
        self.ceiling = (self.ceiling * 2).min(MAX_CEILING);
        let pause = asked.saturating_add(drawn);
        let left = REPEATS_WITHIN.saturating_sub(self.first_sent.elapsed());
        (pause < left).then_some(pause)
    }
}

/// Whether `request` has the effect of one when it is sent again, as its
/// method (RFC 9110, section 9.2.2) or its `Idempotency-Key` says.
pub(super) fn is_idempotent(request: &Request) -> bool {
    request.method().is_idempotent() || request.headers().contains_key(IDEMPOTENCY_KEY)
}

/// The time the `Retry-After` of `response` asks the client to wait, in the
/// seconds that the kernel writes; none when it holds no such number.
fn retry_after(response: &Response) -> Duration {
    response
        .headers()
        .get(RETRY_AFTER)
        .and_then(|value| value.to_str().ok()?.parse().ok())
        .map_or(Duration::ZERO, Duration::from_secs)
}

/// A number drawn from 0 to below 1.
fn random_fraction() -> f64 {
    let mut bytes = [0; 4];
    getrandom::fill(&mut bytes).expect("the operating system supplies random bytes");
    f64::from(u32::from_le_bytes(bytes)) / 2_f64.powi(32)
}

#[cfg(test)]
mod tests {
    use reqwest::header::HeaderValue;
    use reqwest::{Method, Url};

    use super::*;

    /// An answer of 503 that asks to wait `seconds`, or for no time.
    fn busy(seconds: Option<u32>) -> Response {
        let mut busy = axum::http::Response::new("");
        *busy.status_mut() = StatusCode::SERVICE_UNAVAILABLE;
        if let Some(seconds) = seconds {
            busy.headers_mut().insert(RETRY_AFTER, seconds.into());
        }
        busy.into()
    }

    /// The answer of a proxy that lost the connection to the kernel.
    fn lost() -> RequestError {
        RequestError::UnexpectedResponse {
            status: StatusCode::BAD_GATEWAY,
            excerpt: String::new(),
        }
    }

    /// platform/api-conventions#Time the kernel asks to wait
    #[tokio::test(start_paused = true)]
    async fn a_pause_is_the_time_asked_for_and_a_share_of_a_ceiling_that_doubles_to_8_seconds() {
        let mut repeats = Repeats::new();
        for (asked, ceiling) in [
            (Some(1), 1.0),
            (None, 2.0),
            (None, 4.0),
            (None, 8.0),
            (None, 8.0),
        ] {
            let pause = repeats.after_busy(&busy(asked)).expect("a repeat");
            let drawn = pause.as_secs_f64() - asked.map_or(0.0, f64::from);
            assert!(
                drawn > ceiling / 2.0 && drawn <= ceiling,
                "{pause:?} under a ceiling of {ceiling} s"
            );
        }
    }

    /// platform/api-conventions#Kernel busy past the time of a request
    #[tokio::test(start_paused = true)]
    async fn no_repeat_begins_past_the_time_of_a_request() {
        let mut repeats = Repeats::new();
        assert_eq!(repeats.after_busy(&busy(Some(30))), None);
        tokio::time::advance(REPEATS_WITHIN).await;
        assert_eq!(repeats.after_busy(&busy(None)), None);
        assert_eq!(repeats.after_loss(&lost()), None);
    }

    #[tokio::test(start_paused = true)]
    async fn an_answer_is_lost_once_whatever_the_kernel_answers_between() {
        let mut repeats = Repeats::new();
        assert!(repeats.after_loss(&lost()).is_some());
        assert!(repeats.after_busy(&busy(None)).is_some());
        assert_eq!(repeats.after_loss(&lost()), None);
    }

    #[test]
    fn a_post_has_the_effect_of_one_with_a_key() {
        let url = Url::parse("https://kernel.example/v1/deliveries").expect("a URL");
        assert!(is_idempotent(&Request::new(Method::GET, url.clone())));
        let mut post = Request::new(Method::POST, url);
        assert!(!is_idempotent(&post));
        post.headers_mut()
            .insert(IDEMPOTENCY_KEY, HeaderValue::from_static("delivery-1"));
        assert!(is_idempotent(&post));
    }
}
