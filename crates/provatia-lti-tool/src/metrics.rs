//! The tool's metrics: its launches and its score publications by outcome,
//! and the scores waiting to be published, which every instance reads from
//! the tool's database every [`GAUGES_READ_INTERVAL`] and reports as last
//! read.

use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::time::Duration;

use opentelemetry::metrics::Counter;
use opentelemetry::{KeyValue, global};
use provatia_lti::LaunchError;
use provatia_service::telemetry::SCOPE;
use provatia_service::transactions::LONGEST_SILENCE;
use provatia_service::{log, within};
use serde_json::json;
use sqlx::PgPool;

use crate::database::directory_transaction;

/// How often each instance reads the scores waiting, so that an export
/// carries values at most this old; the kernel reads its gauges as often.
const GAUGES_READ_INTERVAL: Duration = Duration::from_secs(5);

/// The launches and deep linking requests whose ID token the tool
/// validated, by outcome.
static LAUNCHES: LazyLock<Counter<u64>> = LazyLock::new(|| {
    global::meter(SCOPE)
        .u64_counter("provatia.lti.launches")
        .with_unit("{launch}")
        .with_description("Launches and deep linking requests validated, by outcome")
        .build()
});

/// The attempts to publish a score, by outcome.
static PUBLICATIONS: LazyLock<Counter<u64>> = LazyLock::new(|| {
    global::meter(SCOPE)
        .u64_counter("provatia.lti.score.publications")
        .with_unit("{publication}")
        .with_description("Attempts to publish a score, by outcome")
        .build()
});

/// What becomes of a pending score's publication.
#[derive(Debug, Clone, Copy)]
pub(crate) enum PublicationOutcome {
    /// The score service accepted the score.
    Published,
    /// No score is published: the test declares no maximum above 0, or the
    /// attempt was erased meanwhile.
    NotScored,
    /// The kernel has no result, or the score service refused the score
    /// for good; the score is deleted.
    Refused,
    /// The publication failed and is retried.
    Retried,
    /// The publication failed and its retry period has passed; the score is
    /// deleted.
    Expired,
}

impl PublicationOutcome {
    /// The outcome's value of `provatia.lti.publication.outcome`.
    fn as_str(self) -> &'static str {
        match self {
            Self::Published => "published",
            Self::NotScored => "not_scored",
            Self::Refused => "refused",
            Self::Retried => "retried",
            Self::Expired => "expired",
        }
    }
}

/// The scores waiting to be published, over every learning platform.
#[derive(Debug, Clone, Copy)]
struct Waiting {
    /// How many wait.
    count: i64,
    /// How long ago, in seconds, the oldest waiting score's result changed,
    /// or `None` when none waits.
    oldest_age_seconds: Option<f64>,
}

/// Registers the gauges of the scores waiting, and reads them from `pool`
/// until the process ends.
pub(crate) fn report_waiting(pool: PgPool) {
    // `None` before the first read, and after a read failed.
    let read: Arc<Mutex<Option<Waiting>>> = Arc::default();
    let last_read =
        |read: &Arc<Mutex<Option<Waiting>>>| *read.lock().unwrap_or_else(PoisonError::into_inner);
    let meter = global::meter(SCOPE);
    let counted = Arc::clone(&read);
    meter
        .i64_observable_gauge("provatia.lti.scores.pending")
        .with_unit("{score}")
        .with_description("Scores waiting to be published")
        .with_callback(move |observer| {
            if let Some(waiting) = last_read(&counted) {
                observer.observe(waiting.count, &[]);
            }
        })
        .build();
    let aged = Arc::clone(&read);
    meter
        .f64_observable_gauge("provatia.lti.scores.pending.oldest_age")
        .with_unit("s")
        .with_description("Time since the result of the oldest score waiting changed")
        .with_callback(move |observer| {
            if let Some(age) = last_read(&aged).and_then(|waiting| waiting.oldest_age_seconds) {
                observer.observe(age, &[]);
            }
        })
        .build();
    tokio::spawn(keep_reading(pool, read));
}

/// Counts a validated launch or deep linking request whose validation
/// gave `validated`.
pub(crate) fn record_launch<T>(validated: &Result<T, LaunchError>) {
    let outcome = match validated {
        Ok(_) => "accepted",
        Err(error) => launch_failure(error),
    };
    LAUNCHES.add(1, &[KeyValue::new("provatia.lti.launch.outcome", outcome)]);
}

/// Counts a publication with `outcome`.
pub(crate) fn record_publication(outcome: PublicationOutcome) {
    PUBLICATIONS.add(
        1,
        &[KeyValue::new(
            "provatia.lti.publication.outcome",
            outcome.as_str(),
        )],
    );
}

/// Reads the scores waiting from `pool` into `read` every
/// [`GAUGES_READ_INTERVAL`]. A failed read is logged, and the gauges report
/// nothing until the next one.
async fn keep_reading(pool: PgPool, read: Arc<Mutex<Option<Waiting>>>) {
    loop {
        let waiting = within(LONGEST_SILENCE, read_waiting(&pool))
            .await
            .inspect_err(|error| {
                log::error(
                    "the scores waiting to be published cannot be counted",
                    [("error", json!(log::chain(error)))],
                );
            })
            .ok();
        *read.lock().unwrap_or_else(PoisonError::into_inner) = waiting;
        tokio::time::sleep(GAUGES_READ_INTERVAL).await;
    }
}

/// The scores waiting to be published and how long ago the oldest one's
/// result changed, by the database's clock, which the directory counts.
async fn read_waiting(pool: &PgPool) -> Result<Waiting, sqlx::Error> {
    let mut transaction = directory_transaction(pool).await?;
    let (count, oldest_age_seconds) = sqlx::query_as(
        "SELECT count(*), extract(epoch FROM now() - min(occurred_at))::float8
         FROM pending_scores",
    )
    .fetch_one(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(Waiting {
        count,
        oldest_age_seconds,
    })
}

/// The value of `provatia.lti.launch.outcome` for `failure`.
fn launch_failure(failure: &LaunchError) -> &'static str {
    match failure {
        LaunchError::StateMismatch => "state_mismatch",
        LaunchError::ErrorResponse { .. } => "error_response",
        LaunchError::MissingIdToken => "missing_id_token",
        LaunchError::Token(_) => "invalid_token",
        LaunchError::WrongIssuer => "wrong_issuer",
        LaunchError::WrongAudience => "wrong_audience",
        LaunchError::WrongAuthorizedParty => "wrong_authorized_party",
        LaunchError::NonceMismatch => "nonce_mismatch",
        LaunchError::UnsupportedVersion(_) => "unsupported_version",
        LaunchError::UnknownDeployment(_) => "unknown_deployment",
        LaunchError::UnsupportedMessageType(_) => "unsupported_message_type",
        LaunchError::MissingClaim(_) => "missing_claim",
    }
}
