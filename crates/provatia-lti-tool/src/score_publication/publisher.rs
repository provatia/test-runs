//! The publication of the scores that wait for one learning platform, and
//! what becomes of one that fails.

use std::collections::HashMap;
use std::io;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use provatia_kernel_client::{
    AttemptId, Client, DeliveryId, HttpClient, ProblemCode, QtiValue, RequestError, ResultStatus,
};
use provatia_lti::{
    AccessTokenError, ActivityProgress, GradingProgress, Points, Score, ScoreError, publish_score,
};
use provatia_service::log;
use provatia_service::transactions::{LONGEST_SILENCE, unless_silent};
use reqwest::StatusCode;
use serde_json::json;
use thiserror::Error;
use tokio::sync::OnceCell;
use tokio::task::JoinSet;

use super::queue::{self, ClaimedScore, RETRIES};
use super::timestamps;
use crate::id::RegistrationId;
use crate::metrics::{self, PublicationOutcome};
use crate::published_score::{self, SCORE_OUTCOME};
use crate::registrations::Registration;
use crate::signing_keys::SigningKeyError;
use crate::state::ToolState;

/// The number of requests a publication makes at most: the result, the
/// delivery, and the test's description from the kernel; the access token
/// and the score from the learning platform, and both again when the score
/// service refuses a kept token.
const PUBLICATION_REQUESTS: u32 = 7;

/// How long an instance holds its claim on a pending score: twice what the
/// publication's requests take at the request timeout.
const PUBLICATION_LEASE: Duration =
    HttpClient::REQUEST_TIMEOUT.saturating_mul(2 * PUBLICATION_REQUESTS);

/// The scores of a learning platform published at once, once it has
/// answered the first.
const PUBLICATIONS_AT_ONCE: usize = 8;

/// Seconds per day: a log record states the retry period in days.
const SECONDS_PER_DAY: u64 = 24 * 60 * 60;

/// Publishes the pending scores of `registration_id` that no other instance
/// has claimed and no failure holds back. The first is published alone, so
/// that a learning platform that does not answer is asked once, and that the
/// others find the access token it was granted; once it is answered,
/// [`PUBLICATIONS_AT_ONCE`] are published at once.
///
/// # Errors
///
/// Returns the first failure of the database, once the publications in
/// flight have ended.
pub(super) async fn publish_pending(
    state: &ToolState,
    registration_id: RegistrationId,
    registration: Arc<Registration>,
) -> Result<(), sqlx::Error> {
    let publisher = Arc::new(Publisher {
        kernel: state.kernel(registration.api_credential.clone()),
        state: state.clone(),
        registration_id,
        registration,
        maximums: Mutex::default(),
    });
    let mut publications = JoinSet::new();
    let mut at_once = 1;
    let mut failed = None;
    loop {
        while failed.is_none() && publications.len() < at_once {
            match queue::update_claim(&state.pool, registration_id, PUBLICATION_LEASE).await {
                Ok(Some(claimed)) => {
                    let publisher = Arc::clone(&publisher);
                    publications.spawn(async move {
                        unless_silent(LONGEST_SILENCE, publisher.attempt(&claimed))
                            .await
                            .unwrap_or_else(|| Err(io::Error::from(io::ErrorKind::TimedOut).into()))
                    });
                }
                Ok(None) => break,
                Err(error) => failed = Some(error),
            }
        }
        match publications.join_next().await {
            None => return failed.map_or(Ok(()), Err),
            Some(Ok(Ok(Attempted::Answered))) => at_once = PUBLICATIONS_AT_ONCE,
            Some(Ok(Ok(Attempted::Held))) => at_once = 1,
            // The next read of the event log tries again.
            Some(Ok(Ok(Attempted::Suspended))) => at_once = 0,
            Some(Ok(Err(error))) => {
                failed.get_or_insert(error);
            }
            // The score stays claimed until its lease ends, and is then
            // published again.
            Some(Err(error)) => log::error(
                "a publication failed",
                [
                    ("registration", json!(registration_id.0)),
                    ("error", json!(log::chain(&error))),
                ],
            ),
        }
    }
}

/// What a publication found of its learning platform.
enum Attempted {
    /// It answered, or the publication failed for a cause of its one score.
    Answered,
    /// The scores of the learning platform are held together.
    Held,
    /// Nothing: the kernel refuses every request of the tenant, which is
    /// suspended.
    Suspended,
}

/// What the publications of one learning platform's scores share.
struct Publisher {
    state: ToolState,
    kernel: Client,
    registration_id: RegistrationId,
    registration: Arc<Registration>,
    /// By a delivery's identifier, the maximum its test declares for
    /// [`SCORE_OUTCOME`], if it declares one above 0, which never changes:
    /// each read once, the publications that need it meanwhile waiting for
    /// the one that reads it.
    maximums: Mutex<HashMap<String, Arc<OnceCell<Option<f64>>>>>,
}

impl Publisher {
    /// Publishes `claimed`. A score published or refused for good is
    /// deleted; one whose publication failed otherwise is retried on
    /// [`RETRIES`], alone or, when every score of the learning platform
    /// fails for the same cause, with them all, and deleted once its period
    /// ends. While the tenant is suspended, none fails.
    async fn attempt(&self, claimed: &ClaimedScore) -> Result<Attempted, sqlx::Error> {
        let pool = &self.state.pool;
        let published = self.publish(claimed).await;
        if let Err(error) = &published {
            if error.is_suspension() {
                queue::update_suspended(pool, self.registration_id, claimed).await?;
                return Ok(Attempted::Suspended);
            }
            if error.is_shared() {
                self.hold(claimed, error).await?;
                return Ok(Attempted::Held);
            }
        }
        if claimed.after_hold {
            queue::delete_hold(pool, self.registration_id).await?;
        }
        match published {
            Ok(published) => {
                metrics::record_publication(if published {
                    PublicationOutcome::Published
                } else {
                    PublicationOutcome::NotScored
                });
                queue::delete(pool, claimed).await?;
            }
            Err(error) if error.is_permanent() => {
                metrics::record_publication(PublicationOutcome::Refused);
                log::warning(
                    "a score is refused and not published",
                    self.fields(&claimed.score.attempt, &error),
                );
                queue::delete(pool, claimed).await?;
            }
            Err(error) => match queue::update_failure(pool, claimed, &RETRIES).await? {
                queue::Retry::Expired => self.log_expired(&claimed.score.attempt, &error),
                queue::Retry::Scheduled => self.log_retried(
                    "a score cannot be published now; it is retried",
                    claimed,
                    &error,
                ),
                queue::Retry::Replaced => self.log_retried(
                    "a score cannot be published now; a later score replaces it",
                    claimed,
                    &error,
                ),
            },
        }
        Ok(Attempted::Answered)
    }

    /// Holds the scores of the learning platform together, since the
    /// publication of `claimed` failed with `error`, which they share.
    async fn hold(
        &self,
        claimed: &ClaimedScore,
        error: &PublicationError,
    ) -> Result<(), sqlx::Error> {
        let pool = &self.state.pool;
        let expired = queue::update_hold(pool, self.registration_id, claimed, &RETRIES).await?;
        match expired {
            Some(expired) => {
                self.log_retried(
                    "the scores of a learning platform cannot be published now; they are retried",
                    claimed,
                    error,
                );
                for attempt in &expired {
                    self.log_expired(attempt, error);
                }
            }
            // The publication that held them logged the failure.
            None => metrics::record_publication(PublicationOutcome::Retried),
        }
        Ok(())
    }

    /// Records that `claimed` is retried after `error`, as `message` states:
    /// as an error when only an operator or the learning platform's
    /// administrator can correct it.
    fn log_retried(&self, message: &str, claimed: &ClaimedScore, error: &PublicationError) {
        metrics::record_publication(PublicationOutcome::Retried);
        let fields = self.fields(&claimed.score.attempt, error);
        if error.needs_correction() {
            log::error(message, fields);
        } else {
            log::warning(message, fields);
        }
    }

    /// Records that the score of `attempt` is given up, its publication
    /// having failed for the period of [`RETRIES`], the last time with
    /// `error`.
    fn log_expired(&self, attempt: &AttemptId, error: &PublicationError) {
        metrics::record_publication(PublicationOutcome::Expired);
        let days = RETRIES.period.as_secs() / SECONDS_PER_DAY;
        log::error(
            &format!("a score is not published: its publication failed for {days} days"),
            self.fields(attempt, error),
        );
    }

    /// The fields of a log record of the score of `attempt`, whose
    /// publication failed with `error`.
    fn fields(
        &self,
        attempt: &AttemptId,
        error: &PublicationError,
    ) -> [(&'static str, serde_json::Value); 4] {
        [
            ("registration", json!(self.registration_id.0)),
            ("issuer", json!(self.registration.platform.issuer)),
            ("attempt", json!(attempt)),
            ("error", json!(log::chain(error))),
        ]
    }

    /// Publishes the score of `claimed` when the test declares a maximum
    /// above 0 for [`SCORE_OUTCOME`]: the outcome's value, or 0 for a
    /// negative one, which Assignment and Grade Services, section 3.4.4, does
    /// not allow, and while the tool still holds its attempt, which an
    /// erasure of its candidate may delete while the score is being
    /// published. Returns whether it published one.
    async fn publish(&self, claimed: &ClaimedScore) -> Result<bool, PublicationError> {
        let result = self
            .kernel
            .get_result_scores(&claimed.score.attempt)
            .await
            .map_err(|error| match error {
                RequestError::Problem(problem) if problem.code == ProblemCode::NotFound => {
                    PublicationError::NoResult
                }
                failure => PublicationError::from(failure),
            })?;
        let Some(maximum) = self.maximum(&result.delivery).await? else {
            return Ok(false);
        };
        let signing_key = self
            .state
            .signing_key()
            .await
            .map_err(PublicationError::SigningKey)?;
        let timestamp = timestamps::update(&self.state.pool, self.registration_id, claimed).await?;
        let Some(timestamp) = timestamp else {
            return Ok(false);
        };
        let score = Score {
            user_id: claimed.subject.clone(),
            timestamp,
            points: result
                .test_outcomes
                .get(SCORE_OUTCOME)
                .and_then(QtiValue::number)
                .and_then(|given| Points::new(given.max(0.0), maximum)),
            activity_progress: ActivityProgress::Completed,
            grading_progress: grading_progress(result.status),
        };
        publish_score(
            self.state.http.reqwest(),
            &self.state.access_tokens,
            &self.registration.platform,
            &claimed.deployment_id,
            &signing_key,
            &claimed.line_item,
            &score,
        )
        .await?;
        Ok(true)
    }

    /// The maximum above 0 that the test of `delivery` declares for
    /// [`SCORE_OUTCOME`], if it declares one.
    async fn maximum(&self, delivery: &DeliveryId) -> Result<Option<f64>, RequestError> {
        let maximum = Arc::clone(
            self.maximums
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .entry(delivery.as_str().to_owned())
                .or_default(),
        );
        maximum
            .get_or_try_init(async || {
                let delivery = self.kernel.get_delivery(delivery).await?;
                let description = self
                    .kernel
                    .describe_content_version(&delivery.test, delivery.test_version)
                    .await?;
                Ok(published_score::maximum(&description))
            })
            .await
            .copied()
    }
}

/// The grading progress of a score of a result in `status`: final, or
/// awaiting a score that a person gives. A status the client of the kernel
/// gains later is a grade still pending until this function names it.
fn grading_progress(status: ResultStatus) -> GradingProgress {
    match status {
        ResultStatus::Final => GradingProgress::FullyGraded,
        ResultStatus::PendingExternalScoring => GradingProgress::PendingManual,
        _ => GradingProgress::Pending,
    }
}

/// A score that cannot be published now; [`PublicationError::is_permanent`]
/// says whether retrying can succeed.
#[derive(Debug, Error)]
enum PublicationError {
    /// The kernel has no result of the attempt.
    #[error("the kernel has no result of the attempt")]
    NoResult,
    /// The tool's database failed.
    #[error("the database failed")]
    Database(#[from] sqlx::Error),
    /// The kernel refused a request for the result, the delivery, or the
    /// test's description, or the request failed.
    #[error("a request to the kernel failed")]
    Kernel(#[from] RequestError),
    /// No signing key signs the client assertion now.
    #[error("no signing key signs the client assertion")]
    SigningKey(#[source] SigningKeyError),
    /// The learning platform did not accept the score.
    #[error("the score was not published")]
    Score(#[from] ScoreError),
}

impl PublicationError {
    /// Whether retrying cannot succeed: the kernel has no result of the
    /// attempt, or the score service refused the score with a client error
    /// that is neither a timeout nor a rate limit (RFC 9110, section 15.5)
    /// nor a refusal of the access token, which the learning platform's
    /// administrator can end.
    fn is_permanent(&self) -> bool {
        match self {
            PublicationError::NoResult => true,
            PublicationError::Score(ScoreError::Refused(status)) => {
                status.is_client_error()
                    && !refuses_access(*status)
                    && *status != StatusCode::REQUEST_TIMEOUT
                    && *status != StatusCode::TOO_MANY_REQUESTS
            }
            _ => false,
        }
    }

    /// Whether the kernel refused the request since the tenant is suspended.
    fn is_suspension(&self) -> bool {
        matches!(self, PublicationError::Kernel(error) if error.is_suspension())
    }

    /// Whether every score of the learning platform fails for the same
    /// cause, so that they are held together: the learning platform or the
    /// kernel does not answer, the token endpoint grants no access token, the
    /// client assertion cannot be signed, or the kernel refuses the API
    /// credential. An answer of the score service, or another one of the
    /// kernel, concerns the one score.
    fn is_shared(&self) -> bool {
        match self {
            PublicationError::SigningKey(_)
            | PublicationError::Score(ScoreError::AccessToken(_) | ScoreError::Transport(_)) => {
                true
            }
            PublicationError::Kernel(error) => match kernel_status(error) {
                None => true,
                Some(status) => refuses_access(status),
            },
            _ => false,
        }
    }

    /// Whether only an operator or the learning platform's administrator
    /// can correct the failure, so that it is logged as an error: the token
    /// endpoint or the kernel answered with a 4xx status, the score service
    /// refused the access token, or the client assertion could not be signed,
    /// with the key or without one.
    fn needs_correction(&self) -> bool {
        match self {
            PublicationError::SigningKey(_) => true,
            PublicationError::Kernel(error) => {
                kernel_status(error).is_some_and(|status| status.is_client_error())
            }
            PublicationError::Score(ScoreError::Refused(status)) => {
                refuses_access(*status) || status.is_redirection()
            }
            PublicationError::Score(ScoreError::AccessToken(failure)) => match failure {
                AccessTokenError::Refused { status, .. } => {
                    status.is_client_error() || status.is_redirection()
                }
                AccessTokenError::Signing(_) => true,
                _ => false,
            },
            _ => false,
        }
    }
}

/// Whether `status` refuses the credential of a request rather than what it
/// asks (RFC 9110, sections 15.5.2 and 15.5.4).
fn refuses_access(status: StatusCode) -> bool {
    status == StatusCode::UNAUTHORIZED || status == StatusCode::FORBIDDEN
}

/// The status the kernel answered `error` with, if it answered.
fn kernel_status(error: &RequestError) -> Option<StatusCode> {
    match error {
        RequestError::Problem(problem) => Some(problem.status),
        RequestError::UnexpectedResponse { status, .. }
        | RequestError::OversizedBody { status }
        | RequestError::MalformedBody { status, .. } => Some(*status),
        RequestError::Transport(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use provatia_kernel_client::Problem;

    use super::*;

    /// A failure of the token endpoint answering with `status`.
    fn token_refused(status: StatusCode) -> PublicationError {
        PublicationError::Score(ScoreError::AccessToken(AccessTokenError::Refused {
            status,
            error: None,
        }))
    }

    /// A failure of the kernel answering with `status`.
    fn kernel_refused(status: StatusCode, code: ProblemCode) -> PublicationError {
        PublicationError::Kernel(RequestError::Problem(Problem {
            status,
            code,
            detail: "a stand-in".to_owned(),
            errors: Vec::new(),
            position: None,
            referenced_by: None,
        }))
    }

    /// lti/score-publication#Access token refused
    /// lti/score-publication#API credential revoked
    #[test]
    fn a_4xx_from_the_token_endpoint_or_the_kernel_is_logged_as_an_error() {
        assert!(token_refused(StatusCode::UNAUTHORIZED).needs_correction());
        assert!(
            kernel_refused(StatusCode::UNAUTHORIZED, ProblemCode::Unauthenticated)
                .needs_correction()
        );
    }

    /// lti/score-publication#Token endpoint unavailable
    /// lti/score-publication#Score service unavailable
    #[test]
    fn a_5xx_from_the_token_endpoint_the_kernel_or_the_score_service_is_logged_as_a_warning() {
        let score_refused: PublicationError =
            PublicationError::Score(ScoreError::Refused(StatusCode::SERVICE_UNAVAILABLE));
        for error in [
            token_refused(StatusCode::SERVICE_UNAVAILABLE),
            kernel_refused(StatusCode::SERVICE_UNAVAILABLE, ProblemCode::InternalError),
            score_refused,
        ] {
            assert!(!error.needs_correction(), "{error:?}");
        }
    }
}
