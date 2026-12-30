//! What the tool does when the kernel no longer holds the events after the
//! position it stored, as after it was stopped for longer than the kernel
//! keeps them: it asks the kernel for the state of each attempt that the
//! missing events may have concerned.

use std::collections::HashSet;

use futures_util::{StreamExt, TryStreamExt, stream};
use provatia_kernel_client::{AttemptId, Client, EventPosition, ProblemCode, RequestError};
use sqlx::PgPool;

use super::queue::{self, Gone};
use super::results::ResultRevision;
use super::{FollowError, REQUESTS_AT_ONCE, Unrecorded, unrecorded};
use crate::attempts;
use crate::id::RegistrationId;
use crate::starts::Starts;

/// What the kernel holds of an attempt.
enum Held {
    /// A result, of which this is the current revision.
    Result(ResultRevision),
    /// The attempt, without a result.
    Open,
    /// Nothing: its candidate was erased, or its delivery deleted.
    Nothing,
}

/// Asks `kernel` for each attempt launched through the learning platform of
/// `registration_id`, those a launch has not recorded included, and then
/// moves the position from the first of `positions` to the second, as a read
/// of the events between them does: with a pending score for each line item
/// not given that of the result's revision, and without the attempts the
/// kernel holds no more. Returns whether it found a result. The second
/// position was taken before the attempts are read, so that what changes
/// meanwhile is in the log after it.
pub(super) async fn read_again(
    pool: &PgPool,
    kernel: &Client,
    registration_id: RegistrationId,
    (expired, latest): (&EventPosition, &EventPosition),
) -> Result<bool, FollowError> {
    let (_, found) = unrecorded::of_starts(pool, kernel, registration_id, Starts::All).await?;
    let unrecorded = Unrecorded {
        is_deletion_missed: true,
        ..found
    };
    let mut launched = attempts::list(pool, registration_id).await?;
    // Its launch may have recorded one meanwhile.
    let recorded: HashSet<&str> = launched.iter().map(AttemptId::as_str).collect();
    let started: Vec<_> = unrecorded
        .attempts
        .iter()
        .map(|((attempt, _), _)| attempt)
        .filter(|attempt| !recorded.contains(attempt.as_str()))
        .cloned()
        .collect();
    launched.extend(started);
    let held: Vec<_> = stream::iter(launched)
        .map(async |attempt| {
            let held = load(kernel, &attempt).await?;
            Ok::<_, RequestError>((attempt, held))
        })
        .buffered(REQUESTS_AT_ONCE)
        .try_collect()
        .await?;
    let mut results = Vec::new();
    let mut gone = Gone::default();
    for (attempt, held) in held {
        match held {
            Held::Result(result) => results.push(result),
            Held::Open => {}
            Held::Nothing => gone.attempts.push(attempt),
        }
    }
    let moved = queue::update_position(
        pool,
        registration_id,
        Some(expired),
        latest,
        &results,
        &gone,
        &unrecorded,
    )
    .await?;
    Ok(moved && !results.is_empty())
}

/// What `kernel` holds of `attempt`.
async fn load(kernel: &Client, attempt: &AttemptId) -> Result<Held, RequestError> {
    if let Some(result) = ResultRevision::load(kernel, attempt).await? {
        return Ok(Held::Result(result));
    }
    match kernel.get_attempt(attempt).await {
        Ok(_) => Ok(Held::Open),
        Err(error) if error.is_refused_with(&ProblemCode::NotFound) => Ok(Held::Nothing),
        Err(error) => Err(error),
    }
}
