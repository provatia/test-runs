//! The attempts that a launch under way, or cut off, has had the kernel
//! start and the tool has not recorded: an event may name one before its
//! launch records it, and the score of one whose launch never does is due
//! all the same.

use futures_util::{StreamExt, TryStreamExt, stream};
use provatia_kernel_client::{
    AttemptId, AttemptQuery, CandidateId, Client, Cursor, ProblemCode, RequestError,
};
use sqlx::PgPool;

use super::results::ResultRevision;
use super::{FollowError, REQUESTS_AT_ONCE};
use crate::id::RegistrationId;
use crate::launch::starts::{self, Start, StartId, StartedAttempt, Starts};

/// What the kernel holds of launches under way.
#[derive(Debug, Default)]
pub struct Unrecorded {
    /// The attempts it started for them that the tool has not recorded.
    pub(super) attempts: Vec<(StartedAttempt, StartId)>,
    /// The launches cut off, which are settled once the attempts are recorded.
    pub(super) settled: Vec<Start>,
    /// Whether erasures may have gone unread, which no event names any more.
    pub(super) is_erasure_missed: bool,
}

/// What `kernel` holds of the launches under way through the learning
/// platform of `registration_id` that events naming the attempts `named`
/// may concern, read after them. The launches are stored before the kernel
/// starts their attempt, so an event of an attempt is never read before
/// its launch can be. No request is made while none is under way.
pub(super) async fn of_events(
    pool: &PgPool,
    kernel: &Client,
    registration_id: RegistrationId,
    named: &[&str],
) -> Result<Unrecorded, FollowError> {
    if named.is_empty() {
        return Ok(Unrecorded::default());
    }
    let unrecorded = starts::load_unrecorded(pool, registration_id, named).await?;
    let candidates: Vec<Option<CandidateId>> = stream::iter(unrecorded)
        .map(async |attempt| candidate_of(kernel, &attempt).await)
        .buffered(REQUESTS_AT_ONCE)
        .try_collect()
        .await?;
    let candidates: Vec<CandidateId> = candidates.into_iter().flatten().collect();
    if candidates.is_empty() {
        return Ok(Unrecorded::default());
    }
    of_starts(pool, kernel, registration_id, Starts::Of(&candidates))
        .await
        .map(|(_, unrecorded)| unrecorded)
}

/// The launches cut off through the learning platform of
/// `registration_id`, to settle, and the results `kernel` holds of their
/// learners' attempts, as a launch cut off once it had taken an attempt over
/// leaves its score to them.
pub(super) async fn of_launches_cut_off(
    pool: &PgPool,
    kernel: &Client,
    registration_id: RegistrationId,
) -> Result<(Unrecorded, Vec<ResultRevision>), FollowError> {
    let (listed, found) = of_starts(pool, kernel, registration_id, Starts::CutOff).await?;
    let mut settled = Vec::new();
    let mut started = Vec::new();
    for (start, attempts) in listed {
        settled.push(start);
        started.extend(attempts);
    }
    let results: Vec<Option<ResultRevision>> = stream::iter(started)
        .map(async |(attempt, _)| ResultRevision::load(kernel, &attempt).await)
        .buffered(REQUESTS_AT_ONCE)
        .try_collect()
        .await?;
    let results = results.into_iter().flatten().collect();
    Ok((Unrecorded { settled, ..found }, results))
}

/// The launches under way through the learning platform of
/// `registration_id` that `starts` asks for, each with the attempts
/// `kernel` holds of its learner, and those not recorded.
pub(super) async fn of_starts(
    pool: &PgPool,
    kernel: &Client,
    registration_id: RegistrationId,
    starts: Starts<'_>,
) -> Result<(Vec<(Start, Vec<StartedAttempt>)>, Unrecorded), FollowError> {
    let listed: Vec<_> = stream::iter(starts::list(pool, registration_id, starts).await?)
        .map(async |start| {
            let attempts = attempts_of(kernel, &start).await?;
            Ok::<_, RequestError>((start, attempts))
        })
        .buffered(REQUESTS_AT_ONCE)
        .try_collect()
        .await?;
    let named: Vec<&str> = listed
        .iter()
        .flat_map(|(_, attempts)| attempts.iter().map(|(attempt, _)| attempt.as_str()))
        .collect();
    let unrecorded = if named.is_empty() {
        Vec::new()
    } else {
        starts::load_unrecorded(pool, registration_id, &named).await?
    };
    let mut found = Unrecorded::default();
    for (start, attempts) in &listed {
        let new = attempts
            .iter()
            .filter(|(attempt, _)| unrecorded.contains(attempt))
            .map(|attempt| (attempt.clone(), start.id));
        found.attempts.extend(new);
    }
    Ok((listed, found))
}

/// The candidate of `attempt`, or `None` for an attempt `kernel` holds no
/// more.
async fn candidate_of(
    kernel: &Client,
    attempt: &AttemptId,
) -> Result<Option<CandidateId>, RequestError> {
    match kernel.get_attempt(attempt).await {
        Ok(attempt) => Ok(Some(attempt.candidate)),
        Err(error) if error.is_refused_with(&ProblemCode::NotFound) => Ok(None),
        Err(error) => Err(error),
    }
}

/// The attempts `kernel` holds of the candidate of `start` in its delivery:
/// none of a delivery it holds no more.
async fn attempts_of(kernel: &Client, start: &Start) -> Result<Vec<StartedAttempt>, RequestError> {
    let mut attempts = Vec::new();
    let mut cursor: Option<Cursor> = None;
    loop {
        let query = AttemptQuery {
            candidate: Some(&start.candidate),
            state: None,
            cursor: cursor.as_ref(),
        };
        let page = match kernel.list_attempts(&start.delivery, &query).await {
            Ok(page) => page,
            Err(error) if error.is_refused_with(&ProblemCode::NotFound) => return Ok(Vec::new()),
            Err(error) => return Err(error),
        };
        let started = page.data.into_iter();
        attempts.extend(started.map(|attempt| (attempt.id, attempt.created_at)));
        cursor = page.next_cursor;
        if cursor.is_none() {
            return Ok(attempts);
        }
    }
}
