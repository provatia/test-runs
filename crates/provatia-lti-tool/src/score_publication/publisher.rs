//! The publication of the scores that wait for one learning platform, and
//! what becomes of one that fails.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use provatia_kernel_client::{
    AttemptId, Client, DeliveryId, HttpClient, ProblemCode, QtiValue, RequestError, ResultStatus,
};
use provatia_lti::{AccessTokenError, GradingProgress, Points, Score, ScoreError, publish_score};
use provatia_service::log;
use provatia_service::transactions::unless_server_gone;
use reqwest::StatusCode;
use serde_json::json;
use thiserror::Error;
use tokio::sync::OnceCell;
use tokio::task::JoinSet;

use super::queue::{self, ClaimedScore, RETRIES};
use super::{REQUESTS_AT_ONCE, timestamps};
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

/// How long an instance holds its claim on a pending score: what the
/// publication's requests take at the request timeout, twice, since one to
/// the kernel is sent again for as long.
const PUBLICATION_LEASE: Duration =
    HttpClient::REQUEST_TIMEOUT.saturating_mul(2 * PUBLICATION_REQUESTS);

/// Seconds per day: a log record states the retry period in days.
const SECONDS_PER_DAY: u64 = 24 * 60 * 60;

/// Publishes the pending scores of `registration_id` that no other instance
/// has claimed and no failure holds back. They are published one at a time
/// until the learning platform answers one, so that one that does not answer
/// is asked once, and then [`REQUESTS_AT_ONCE`] at once.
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
                        unless_server_gone(publisher.try_to_publish(&claimed)).await
                    });
                }
                Ok(None) => break,
                Err(error) => failed = Some(error),
            }
        }
        match publications.join_next().await {
            None => return failed.map_or(Ok(()), Err),
            Some(Ok(Ok(Tried::Answered))) => at_once = REQUESTS_AT_ONCE,
            Some(Ok(Ok(Tried::NotAsked))) => {}
            Some(Ok(Ok(Tried::Held))) => at_once = 1,
            // The next read of the event log tries again.
            Some(Ok(Ok(Tried::Suspended))) => at_once = 0,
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
enum Tried {
    /// It answers.
    Answered,
    /// Nothing: the score needed no request to it, or failed before one, for
    /// a cause of its own.
    NotAsked,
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
    /// By a delivery's identifier and a version of its test, the maximum the
    /// version declares for [`SCORE_OUTCOME`], if it declares one above 0,
    /// which never changes: each read once, the publications that need it
    /// meanwhile waiting for the one that reads it.
    maximums: Mutex<HashMap<(String, u32), Maximum>>,
}

/// A maximum read once, for every publication that needs it.
type Maximum = Arc<OnceCell<Option<f64>>>;

impl Publisher {
    /// Publishes `claimed`. A score published, refused for good, or not to be
    /// sent is deleted; one whose publication failed otherwise is retried on
    /// [`RETRIES`], alone or, when every score of its deployment or of the
    /// learning platform fails for the same cause, with them, and deleted
    /// once its period ends. While the tenant is suspended, none fails.
    async fn try_to_publish(&self, claimed: &ClaimedScore) -> Result<Tried, sqlx::Error> {
        let pool = &self.state.pool;
        let published = self.publish(claimed).await;
        if let Err(error) = &published {
            if error.is_suspension() {
                queue::update_suspended(pool, self.registration_id, claimed).await?;
                return Ok(Tried::Suspended);
            }
            if error.is_of_deployment() {
                let message =
                    "the scores of a deployment cannot be published now; they are retried";
                self.hold(claimed, Some(&claimed.deployment_id), message, error)
                    .await?;
                return Ok(Tried::Answered);
            }
            if error.is_shared() {
                let message =
                    "the scores of a learning platform cannot be published now; they are retried";
                self.hold(claimed, None, message, error).await?;
                return Ok(Tried::Held);
            }
        }
        let is_answered = matches!(
            published,
            Ok(true) | Err(PublicationError::Score(ScoreError::Refused(_)))
        );
        if is_answered && claimed.after_hold {
            queue::delete_holds(pool, claimed).await?;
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
                    "a score cannot be published now; it was replaced or deleted meanwhile",
                    claimed,
                    &error,
                ),
            },
        }
        Ok(if is_answered {
            Tried::Answered
        } else {
            Tried::NotAsked
        })
    }

    /// Holds the scores of `deployment`, or of the learning platform for
    /// `None`, together, as `message` states, since the publication of
    /// `claimed` failed with `error`, which they share.
    async fn hold(
        &self,
        claimed: &ClaimedScore,
        deployment: Option<&str>,
        message: &str,
        error: &PublicationError,
    ) -> Result<(), sqlx::Error> {
        let expired = queue::update_hold(&self.state.pool, claimed, deployment, &RETRIES).await?;
        match expired {
            Some(expired) => {
                self.log_retried(message, claimed, error);
                for attempt in &expired {
                    self.log_expired(attempt, error);
                }
            }
            // The publication that held them logged the failure.
            None => metrics::record_publication(PublicationOutcome::Retried),
        }
        Ok(())
    }

    /// Records that `claimed` is retried after `error`, as `message` states.
    fn log_retried(&self, message: &str, claimed: &ClaimedScore, error: &PublicationError) {
        metrics::record_publication(PublicationOutcome::Retried);
        let deployment = [("deployment", json!(claimed.deployment_id))];
        let fields = self.fields(&claimed.score.attempt, error);
        log::warning(message, fields.into_iter().chain(deployment));
    }

    /// Records that the score of `attempt` is given up, its publication
    /// having failed for the period of [`RETRIES`], the last time with
    /// `error`.
    fn log_expired(&self, attempt: &AttemptId, error: &PublicationError) {
        metrics::record_publication(PublicationOutcome::Expired);
        let days = RETRIES.period.as_secs() / SECONDS_PER_DAY;
        log::warning(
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
    /// not allow. A score without points, which by that section clears the one
    /// before, follows one sent when the test declares no such maximum. None
    /// is published once the tool no longer holds the attempt, which an
    /// erasure of its candidate may delete meanwhile. Returns whether it
    /// published one.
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
        let maximum = self
            .maximum(&result.delivery, result.scored_test_version)
            .await?;
        let signing_key = self
            .state
            .signing_key()
            .await
            .map_err(PublicationError::SigningKey)?;
        let timestamp = timestamps::update(
            &self.state.pool,
            self.registration_id,
            claimed,
            maximum.is_some(),
        )
        .await?;
        let Some(timestamp) = timestamp else {
            return Ok(false);
        };
        let score = Score {
            user_id: claimed.subject.clone(),
            timestamp,
            submitted_at: result.completed_at,
            points: result
                .test_outcomes
                .get(SCORE_OUTCOME)
                .and_then(QtiValue::number)
                .zip(maximum)
                .and_then(|(given, maximum)| Points::new(given.max(0.0), maximum)),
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

    /// The maximum above 0 that `version` of the test of `delivery` declares
    /// for [`SCORE_OUTCOME`], if it declares one.
    async fn maximum(
        &self,
        delivery: &DeliveryId,
        version: u32,
    ) -> Result<Option<f64>, RequestError> {
        let maximum = Arc::clone(
            self.maximums
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .entry((delivery.as_str().to_owned(), version))
                .or_default(),
        );
        maximum
            .get_or_try_init(async || {
                let delivery = self.kernel.get_delivery(delivery).await?;
                published_score::load_maximum(&self.kernel, &delivery.test, version).await
            })
            .await
            .copied()
    }
}

/// The grading progress of a score of a result in `status`: final, or
/// awaiting a score that a person gives.
fn grading_progress(status: ResultStatus) -> GradingProgress {
    match status {
        ResultStatus::Final => GradingProgress::FullyGraded,
        ResultStatus::PendingExternalScoring => GradingProgress::PendingManual,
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
    /// attempt, or the score service refused the score, and not its access
    /// token, a refusal that the learning platform's administrator can end.
    fn is_permanent(&self) -> bool {
        match self {
            PublicationError::NoResult => true,
            PublicationError::Score(ScoreError::Refused(status)) => {
                is_refusal(*status) && !refuses_access(*status)
            }
            _ => false,
        }
    }

    /// Whether the kernel refused the request since the tenant is suspended.
    fn is_suspension(&self) -> bool {
        matches!(self, PublicationError::Kernel(error) if error.is_suspension())
    }

    /// Whether every score of the deployment fails for the same cause: the
    /// token endpoint refused it an access token.
    fn is_of_deployment(&self) -> bool {
        matches!(
            self,
            PublicationError::Score(ScoreError::AccessToken(AccessTokenError::Refused { status, .. }))
                if is_refusal(*status)
        )
    }

    /// Whether every score of the learning platform fails for the same
    /// cause: the learning platform or the kernel does not answer, the token
    /// endpoint fails, the client assertion cannot be signed, or the kernel
    /// refuses the API credential. An answer of the score service, or another
    /// one of the kernel, concerns the one score.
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
}

/// Whether `status` refuses a request until something else changes: a client
/// error that is neither a timeout nor a rate limit (RFC 9110, section 15.5).
fn is_refusal(status: StatusCode) -> bool {
    status.is_client_error()
        && status != StatusCode::REQUEST_TIMEOUT
        && status != StatusCode::TOO_MANY_REQUESTS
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
