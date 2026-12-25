//! Score publication: for each registered learning platform, the tool
//! follows its tenant's event log from a stored position, deletes what it
//! stores of the attempts of a candidate the kernel erases, and, beside the
//! reads, so that a learning platform that does not answer delays none,
//! publishes the score of each result created, finalised, or revised for an
//! attempt launched through the learning platform with a line item, retrying
//! a publication that fails.
//! `publisher` publishes them, `queue` stores the position read after and
//! the scores still to publish, `timestamps` the latest timestamp sent for
//! each line item and user, `unrecorded` finds the attempts an event names
//! before their launch is recorded, and `recovery` reads the attempts again
//! when the kernel no longer holds the events after the stored position.

mod publisher;
pub mod queue;
mod recovery;
mod timestamps;
mod unrecorded;

use std::collections::HashMap;
use std::panic::resume_unwind;
use std::sync::Arc;
use std::time::Duration;

use provatia_kernel_client::{
    AttemptId, Client, Event, EventPosition, EventQuery, EventType, EventWait, RequestError,
};
use provatia_service::transactions::{LONGEST_SILENCE, unless_silent};
use provatia_service::{log, within};
use serde_json::json;
use sqlx::PgPool;
use thiserror::Error;
use tokio::sync::watch;
use tokio::task::{self, JoinHandle, JoinSet};

use self::publisher::publish_pending;
use self::queue::ResultRevision;
pub use self::unrecorded::Unrecorded;
use crate::deep_linking::sessions;
use crate::id::RegistrationId;
use crate::launch::pending_logins;
use crate::registrations::{self, Registration};
use crate::state::ToolState;

/// How long a read of the event log waits for an event.
const EVENT_WAIT: EventWait = EventWait::MAX;

/// How often the tool looks for learning platforms registered since it
/// started, and deletes expired logins and deep linking sessions.
const DISCOVERY_INTERVAL: Duration = Duration::from_mins(1);

/// How long a follower waits after its first failure before it reads
/// again; each further failure in a row doubles the wait, up to
/// [`DISCOVERY_INTERVAL`], so that a revoked API credential or a kernel
/// down for long costs a read and a log record a minute.
const FIRST_RETRY_WAIT: Duration = Duration::from_secs(5);

/// The event types the tool follows: those whose results it publishes, a
/// result created, final or awaiting external scoring, a result that became
/// final, and a result revised, as by a corrected score or a rescoring; and
/// an erasure, whose attempts it deletes. The two events of a result final
/// at once replace one another in the queue, so its score is published
/// once.
const FOLLOWED_EVENT_TYPES: [EventType; 4] = [
    EventType::ResultCreated,
    EventType::ResultFinalized,
    EventType::ResultRevised,
    EventType::CandidateErased,
];

/// The attempts asked for at once. Chosen, not measured.
const ATTEMPTS_AT_ONCE: usize = 8;

/// Starts following the event log of every registered learning platform,
/// and of each one registered later, and deletes, each time it looks for
/// them, the logins and deep linking sessions that expired, which a
/// learning platform that sends no further request would otherwise leave.
/// Aborting the returned task stops every follower.
#[must_use]
pub fn spawn(state: ToolState) -> JoinHandle<()> {
    tokio::spawn(async move {
        let mut followers = JoinSet::new();
        let mut followed: HashMap<task::Id, RegistrationId> = HashMap::new();
        loop {
            while let Some(ended) = followers.try_join_next_with_id() {
                let id = match ended {
                    Ok((id, ())) => id,
                    Err(error) => {
                        log::error(
                            "a follower of an event log failed",
                            [("error", json!(log::chain(&error)))],
                        );
                        error.id()
                    }
                };
                followed.remove(&id);
            }
            match within(LONGEST_SILENCE, registrations::list(&state.pool)).await {
                Ok(ids) => {
                    for registration_id in ids {
                        if !followed.values().any(|other| *other == registration_id) {
                            let task = followers.spawn(follow(state.clone(), registration_id));
                            followed.insert(task.id(), registration_id);
                        }
                    }
                }
                Err(error) => log::error(
                    "the registered learning platforms cannot be read",
                    [("error", json!(log::chain(&error)))],
                ),
            }
            delete_expired(&state).await;
            tokio::time::sleep(DISCOVERY_INTERVAL).await;
        }
    })
}

/// Follows the event log of the tenant of `registration_id`'s learning
/// platform, and publishes its scores beside the reads, until the learning
/// platform is no longer registered. It begins anew once the database's server
/// has fallen silent.
pub async fn follow(state: ToolState, registration_id: RegistrationId) {
    loop {
        // Each registration read wakes the publication of the scores waiting.
        let (registration, read) = watch::channel(None);
        // Each is a task of its own, since what one hears would hide that the
        // other hears nothing.
        let mut halves = JoinSet::new();
        let (following, publishing) = (state.clone(), state.clone());
        halves.spawn(async move {
            let events = follow_events(&following, registration_id, &registration);
            unless_silent(LONGEST_SILENCE, events).await
        });
        halves.spawn(async move {
            let scores = publish_scores(&publishing, registration_id, read);
            unless_silent(LONGEST_SILENCE, scores).await
        });
        match halves.join_next().await {
            Some(Ok(None)) => log::warning(
                "the database server does not answer, and the following of an event log begins anew",
                [("registration", json!(registration_id.0))],
            ),
            Some(Ok(Some(()))) | None => return,
            // Neither is cancelled before this ends.
            Some(Err(error)) => resume_unwind(error.into_panic()),
        }
    }
}

/// Reads the event log of the tenant of `registration_id`'s learning
/// platform until the learning platform is no longer registered, sending
/// its registration to `current` before each read and after one that added
/// scores. The suspension of the tenant is no failure to correct: it is
/// logged once, and the log is read again as after one.
async fn follow_events(
    state: &ToolState,
    registration_id: RegistrationId,
    current: &watch::Sender<Option<Arc<Registration>>>,
) {
    // The issuer of the registration as last read, which a failure to read
    // the registration leaves as it was.
    let mut issuer = None;
    let mut retry_wait = FIRST_RETRY_WAIT;
    let mut is_suspended = false;
    loop {
        let followed = match state.registration(registration_id).await {
            Ok(Some(registration)) => {
                issuer = Some(registration.platform.issuer.clone());
                let registration = Arc::new(registration);
                current.send_replace(Some(Arc::clone(&registration)));
                match read_next_events(state, registration_id, &registration).await {
                    Ok(true) => {
                        current.send_replace(Some(registration));
                        Ok(())
                    }
                    read => read.map(drop),
                }
            }
            Ok(None) => Err(FollowError::Unregistered),
            Err(error) => Err(error.into()),
        };
        match followed {
            Ok(()) => {
                retry_wait = FIRST_RETRY_WAIT;
                is_suspended = false;
                continue;
            }
            Err(FollowError::Unregistered) => {
                log::info(
                    "the learning platform is no longer registered; its event log is no longer followed",
                    [
                        ("registration", json!(registration_id.0)),
                        ("issuer", json!(issuer)),
                    ],
                );
                return;
            }
            Err(FollowError::Kernel(error)) if error.is_suspension() => {
                if !is_suspended {
                    log::info(
                        "the tenant is suspended in the kernel; its scores are published once it is reinstated",
                        [
                            ("registration", json!(registration_id.0)),
                            ("issuer", json!(issuer)),
                        ],
                    );
                }
                is_suspended = true;
            }
            Err(error) => log::error(
                "the event log cannot be followed",
                [
                    ("registration", json!(registration_id.0)),
                    ("issuer", json!(issuer)),
                    ("error", json!(log::chain(&error))),
                ],
            ),
        }
        tokio::time::sleep(retry_wait).await;
        retry_wait = next_retry_wait(retry_wait);
    }
}

/// Publishes the pending scores of `registration_id` each time `current`
/// receives its registration, and each time the wait of a score held back
/// ends, which a read of the event log waiting for its 55 seconds would
/// otherwise put off.
async fn publish_scores(
    state: &ToolState,
    registration_id: RegistrationId,
    mut current: watch::Receiver<Option<Arc<Registration>>>,
) {
    let mut next_wait = None;
    loop {
        let woken = match next_wait {
            Some(wait) => tokio::select! {
                changed = current.changed() => changed.is_ok(),
                () = tokio::time::sleep(wait) => true,
            },
            None => current.changed().await.is_ok(),
        };
        if !woken {
            return;
        }
        let Some(registration) = current.borrow_and_update().clone() else {
            continue;
        };
        let issuer = registration.platform.issuer.clone();
        let published = async {
            publish_pending(state, registration_id, registration).await?;
            queue::load_next_wait(&state.pool, registration_id).await
        };
        next_wait = published.await.unwrap_or_else(|error| {
            log::error(
                "the scores waiting cannot be published",
                [
                    ("registration", json!(registration_id.0)),
                    ("issuer", json!(issuer)),
                    ("error", json!(log::chain(&error))),
                ],
            );
            None
        });
    }
}

/// An event log that cannot be followed now. A follower waits, longer after
/// each failure in a row, and reads again, except for an unregistered
/// learning platform, whose follower ends.
#[derive(Debug, Error)]
enum FollowError {
    /// The learning platform is no longer registered.
    #[error("the learning platform is no longer registered")]
    Unregistered,
    /// The tool's database failed.
    #[error("the database failed")]
    Database(#[from] sqlx::Error),
    /// The kernel refused to read the event log, or the read failed.
    #[error("the kernel's event log cannot be read")]
    Kernel(#[from] RequestError),
}

/// Reads the events after the stored position of `registration_id`, and
/// moves the position past them with a pending score for each result's event,
/// whose attempt is recorded if its launch has not yet, and without the
/// attempts of each erasure; returns whether a result's event was among
/// them. The position moves only from the one read after, so that of two
/// instances one adds the scores of an event, and no lock or transaction is
/// held while a request is in flight.
async fn read_next_events(
    state: &ToolState,
    registration_id: RegistrationId,
    registration: &Registration,
) -> Result<bool, FollowError> {
    let kernel = state.kernel(registration.api_credential.clone());
    let position = queue::load_position(&state.pool, registration_id).await?;
    if let Some(position) = &position
        && settle(&state.pool, &kernel, registration_id, position).await?
    {
        // Published now, before a read that may wait.
        return Ok(true);
    }
    let query = EventQuery {
        after: position.as_ref(),
        types: &FOLLOWED_EVENT_TYPES,
        wait: EVENT_WAIT,
    };
    let page = match kernel.read_events(&query).await {
        Ok(page) => page,
        Err(error) => {
            let (Some(expired), Some(latest)) = (&position, error.position_to_go_on_after()) else {
                return Err(error.into());
            };
            log::warning(
                "the events after the stored position are deleted; the attempts are read again",
                [
                    ("registration", json!(registration_id.0)),
                    ("issuer", json!(registration.platform.issuer)),
                ],
            );
            let positions = (expired, latest);
            return recovery::read_again(&state.pool, &kernel, registration_id, positions).await;
        }
    };
    // A read with `types` returns a later position with no event when it
    // examined only events of other types; storing it spares the next read
    // examining them again.
    if Some(&page.position) == position.as_ref() {
        return Ok(false);
    }
    let mut results = Vec::new();
    let mut erased = Vec::new();
    for event in &page.data {
        match followed(event) {
            Followed::Result(result) => results.push(result),
            Followed::Erasure(attempts) => erased.extend_from_slice(attempts),
            Followed::NoResult => log::error(
                "an event names no attempt or no revision",
                [
                    ("registration", json!(registration_id.0)),
                    ("issuer", json!(registration.platform.issuer)),
                    ("resource", json!(event.resource.id)),
                ],
            ),
        }
    }
    let named: Vec<&str> = results
        .iter()
        .map(|result| result.attempt.as_str())
        .collect();
    let unrecorded = unrecorded::of_events(&state.pool, &kernel, registration_id, &named).await?;
    let moved = queue::update_position(
        &state.pool,
        registration_id,
        position.as_ref(),
        &page.position,
        &results,
        &erased,
        &unrecorded,
    )
    .await?;
    Ok(moved && !results.is_empty())
}

/// Settles the launches cut off through the learning platform of
/// `registration_id`: records the attempts `kernel` started for them, adds
/// the scores of their results that were not added before, and deletes the
/// launches. Returns whether it found a result. Nothing is changed when
/// another instance has moved the position from `position` meanwhile,
/// perhaps past the erasure of such an attempt; the next read settles them.
async fn settle(
    pool: &PgPool,
    kernel: &Client,
    registration_id: RegistrationId,
    position: &EventPosition,
) -> Result<bool, FollowError> {
    let (cut_off, results) = unrecorded::of_launches_cut_off(pool, kernel, registration_id).await?;
    if cut_off.settled.is_empty() {
        return Ok(false);
    }
    let (read, next) = (Some(position), position);
    let is_settled =
        queue::update_position(pool, registration_id, read, next, &results, &[], &cut_off).await?;
    Ok(is_settled && !results.is_empty())
}

/// Deletes the expired logins and deep linking sessions of every learning
/// platform; a failure is logged, and the next look deletes them.
async fn delete_expired(state: &ToolState) {
    let expired = pending_logins::delete_expired(&state.pool);
    if let Err(error) = within(LONGEST_SILENCE, expired).await {
        log::error(
            "the expired logins cannot be deleted",
            [("error", json!(log::chain(&error)))],
        );
    }
    let expired = sessions::delete_expired(&state.pool);
    if let Err(error) = within(LONGEST_SILENCE, expired).await {
        log::error(
            "the expired deep linking sessions cannot be deleted",
            [("error", json!(log::chain(&error)))],
        );
    }
}

/// What a followed event asks of the tool.
#[derive(Debug, PartialEq)]
enum Followed<'event> {
    /// A result's event: publish the score of its attempt.
    Result(ResultRevision),
    /// A `candidate.erased` event: delete these attempts, which may be none,
    /// since the kernel records an erasure of a candidate with no attempt.
    Erasure(&'event [AttemptId]),
    /// A result's event that names no attempt or no revision.
    NoResult,
}

/// What `event`, of [`FOLLOWED_EVENT_TYPES`], asks of the tool, by its type.
fn followed(event: &Event) -> Followed<'_> {
    if event.event_type == EventType::CandidateErased.to_string() {
        return Followed::Erasure(&event.state.attempts);
    }
    match (&event.state.attempt, event.state.revision) {
        (Some(attempt), Some(revision)) => Followed::Result(ResultRevision {
            attempt: attempt.clone(),
            revision,
            made_at: event.occurred_at,
        }),
        _ => Followed::NoResult,
    }
}

/// The wait after a follower's failure that follows one of `wait`: twice
/// it, up to [`DISCOVERY_INTERVAL`].
fn next_retry_wait(wait: Duration) -> Duration {
    wait.saturating_mul(2).min(DISCOVERY_INTERVAL)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An event of `event_type` with the resource state `state`.
    fn event(event_type: &str, state: &serde_json::Value) -> Event {
        serde_json::from_value(json!({
            "position": "5k2m9q7v1h3x8c0t4w6r2n8p1d",
            "type": event_type,
            "occurred_at": "2026-12-07T10:05:00Z",
            "resource": { "type": "candidate" },
            "state": state,
        }))
        .expect("an event")
    }

    #[test]
    fn an_erasure_of_no_attempt_asks_for_nothing_to_be_deleted() {
        let erasure = event(
            "candidate.erased",
            &json!({ "erasure": "ers_01m92r3fq8e1ab6n6ekr2wq0vd", "attempts": [] }),
        );
        assert_eq!(followed(&erasure), Followed::Erasure(&[]));
    }

    #[test]
    fn a_result_s_event_without_an_attempt_names_no_result() {
        let finalized = event("result.finalized", &json!({ "status": "final" }));
        assert_eq!(followed(&finalized), Followed::NoResult);
    }

    #[test]
    fn a_follower_s_wait_after_a_failure_doubles_up_to_a_minute() {
        let mut waits = vec![FIRST_RETRY_WAIT];
        while waits.len() < 6 {
            let last = *waits.last().expect("a wait");
            waits.push(next_retry_wait(last));
        }
        assert_eq!(
            waits.iter().map(Duration::as_secs).collect::<Vec<_>>(),
            [5, 10, 20, 40, 60, 60]
        );
    }
}
