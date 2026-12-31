//! What the follower does when the kernel no longer holds the events after
//! the position it has applied: it reads the resources those events may have
//! concerned, applies what they show as the events would have been, and goes
//! on from the log's end. Several rescorings of an examination that ended
//! meanwhile are taken in as one.

use std::cmp::Reverse;
use std::collections::BTreeMap;

use futures_util::{StreamExt, TryStreamExt, stream};
use provatia_kernel_client::{
    AttemptId, AttemptState, DeliveryId, DeliveryState, Event, EventActor, EventPosition,
    EventResource, EventState, EventType, RequestError, ResultQuery, ResultStatus, Silence,
    TrailEntry,
};
use provatia_service::log;
use serde_json::json;

use super::applying::apply;
use super::effects::effects;
use super::{Following, update};
use crate::candidates::erasures;
use crate::database::read_time;
use crate::examinations::{self, entries};
use crate::invigilation::interventions;
use crate::kernel::{
    ATTEMPTS_A_REQUEST, REQUESTS_AT_ONCE, Tenant, TenantError, every_page, if_held, open_attempts,
};

/// The events applied in one transaction, as many as a page of the log
/// holds.
const EVENTS_AT_ONCE: usize = 100;

/// The longest silences of an attempt that the event of its completion lists
/// (`specs/kernel/attempts` "Silences in the activity trail").
const SILENCES_TOLD: usize = 100;

/// Brings `tenant` up to date with the kernel, and moves its position from the
/// first of `positions`, after which events are deleted, to the second. The
/// second was taken before the resources are read, so that what changes
/// meanwhile is in the log after it, and an event read here and there has one
/// effect. A failure leaves the position, so that the next read begins again
/// and finds less left to do.
pub(super) async fn read_again(
    following: &Following,
    tenant: &Tenant,
    (expired, latest): (&EventPosition, &EventPosition),
) -> Result<(), TenantError> {
    let organization = tenant.organization;
    log::warning(
        "the kernel's events after those applied are deleted; its resources are read again",
        [("organization", json!(organization.to_string()))],
    );
    let client = tenant.client().await?;
    let (open, closed) = list_deliveries(tenant).await?;
    let attempts = attempts_to_read(tenant, &open).await?;
    let revised = list_revised(tenant).await?;
    let rescored = list_rescored(tenant).await?;
    let occurred_at = read_time(tenant.database.pool()).await?;

    let event = |kind: &EventType, resource: &str, state: EventState| Event {
        position: latest.clone(),
        event_type: kind.to_string(),
        occurred_at,
        actor: None,
        resource: EventResource {
            id: Some(resource.to_owned()),
        },
        state,
    };
    let of_attempts: Vec<Vec<Event>> = stream::iter(attempts)
        .map(async |(attempt, completed)| {
            let Some(result) = if_held(client.get_result_scores(&attempt).await)? else {
                // It is open, or erased in the kernel.
                return Ok::<_, RequestError>(Vec::new());
            };
            let silences = if completed {
                Vec::new()
            } else {
                silences(&interventions::trail(client, &attempt).await?)
            };
            let state = EventState {
                delivery: Some(result.delivery),
                completed_at: Some(result.completed_at),
                attempt: Some(attempt.clone()),
                silences,
                ..EventState::default()
            };
            let completion = (!completed).then(|| {
                event(
                    &EventType::AttemptCompleted,
                    attempt.as_str(),
                    state.clone(),
                )
            });
            let finalization = (result.status == ResultStatus::Final)
                .then(|| event(&EventType::ResultFinalized, attempt.as_str(), state));
            Ok(completion.into_iter().chain(finalization).collect())
        })
        .buffered(REQUESTS_AT_ONCE)
        .try_collect()
        .await?;
    let events: Vec<Event> = of_attempts
        .into_iter()
        .flatten()
        .chain(revised.into_iter().map(|attempt| {
            let state = EventState {
                attempt: Some(attempt.clone()),
                ..EventState::default()
            };
            event(&EventType::ResultRevised, attempt.as_str(), state)
        }))
        .chain((closed.iter().chain(&rescored)).map(|(delivery, kind)| {
            let state = EventState::default();
            event(kind, delivery.as_str(), state)
        }))
        .collect();

    for page in events.chunks(EVENTS_AT_ONCE) {
        let (effects, failure) = effects(following, tenant, page).await?;
        if let Some(error) = failure {
            return Err(error);
        }
        if !apply(tenant, (Some(expired), expired), &effects).await? {
            return Ok(());
        }
    }
    let mut transaction = tenant.begin().await?;
    if update(&mut transaction, organization, Some(expired), latest).await? {
        erasures::queue_again(&mut transaction).await?;
        transaction.commit().await?;
    }
    Ok(())
}

/// The times in which nothing was heard of the candidate of an attempt that its
/// `trail` holds, as many as the event of its completion lists.
fn silences(trail: &[TrailEntry]) -> Vec<Silence> {
    let held = trail.iter().filter_map(|entry| {
        Some(Silence {
            last_heard_at: entry.last_heard_at?,
            ended_at: entry.occurred_at,
            heard_again: matches!(entry.actor, EventActor::Candidate),
        })
    });
    let mut told: Vec<Silence> = held.collect();
    told.sort_by_key(|silence| Reverse(silence.ended_at - silence.last_heard_at));
    told.truncate(SILENCES_TOLD);
    told.sort_by_key(|silence| silence.last_heard_at);
    told
}

/// The deliveries of the published examinations of `tenant`: those open in the
/// kernel, and those closed or deleted there, each with the type of the event
/// that said so.
async fn list_deliveries(
    tenant: &Tenant,
) -> Result<(Vec<DeliveryId>, Vec<(DeliveryId, EventType)>), TenantError> {
    let client = tenant.client().await?;
    let mut read = stream::iter(tenant.read(examinations::list_published_deliveries).await?)
        .map(async |delivery| {
            let held = if_held(client.get_delivery(&delivery).await);
            (delivery, held)
        })
        .buffered(REQUESTS_AT_ONCE);
    let (mut open, mut closed) = (Vec::new(), Vec::new());
    while let Some((delivery, held)) = read.next().await {
        match held? {
            Some(held) if held.state == DeliveryState::Open => open.push(delivery),
            Some(_) => closed.push((delivery, EventType::DeliveryClosed)),
            None => closed.push((delivery, EventType::DeliveryDeleted)),
        }
    }
    Ok((open, closed))
}

/// The deliveries of `tenant` of which a rescoring has ended that is not taken
/// in, and that none changes now, and those deleted, which ends every one of
/// theirs, each with the type of the event that said so.
async fn list_rescored(tenant: &Tenant) -> Result<Vec<(DeliveryId, EventType)>, TenantError> {
    let client = tenant.client().await?;
    let rescored = tenant.read(examinations::list_rescored_deliveries).await?;
    let read: Vec<Option<(DeliveryId, EventType)>> = stream::iter(rescored)
        .map(async |(delivery, ended)| {
            let ended = usize::try_from(ended).unwrap_or(0);
            let Some(held) = if_held(client.get_delivery(&delivery).await)? else {
                return Ok(Some((delivery, EventType::DeliveryDeleted)));
            };
            let is_left = held.rescoring.is_none() && held.accepted_rescorings.len() > ended;
            Ok::<_, RequestError>(is_left.then_some((delivery, EventType::DeliveryRescored)))
        })
        .buffered(REQUESTS_AT_ONCE)
        .try_collect()
        .await?;
    Ok(read.into_iter().flatten().collect())
}

/// The attempts of `tenant` whose events may be among those deleted, each with
/// whether its completion is applied: those whose result is not known to be
/// final, and those completed in the deliveries `open` that no entry has. In a
/// closed one, such an attempt is none of an entry's
/// (`specs/platform/admission` "Start not recorded before the close").
async fn attempts_to_read(
    tenant: &Tenant,
    open: &[DeliveryId],
) -> Result<BTreeMap<AttemptId, bool>, TenantError> {
    let mut unrecorded = Vec::new();
    for delivery in open {
        unrecorded.append(&mut list_unrecorded(tenant, delivery).await?);
    }
    // Read after them, so that an attempt whose start is recorded meanwhile
    // is among the one or the other.
    let unfinalized = tenant.read(entries::list_unfinalized_attempts).await?;
    let mut attempts: BTreeMap<AttemptId, bool> = unfinalized.into_iter().collect();
    for attempt in unrecorded {
        attempts.entry(attempt).or_insert(false);
    }
    Ok(attempts)
}

/// The attempts completed in `delivery`, of an examination of `tenant`, that
/// no entry has: the start of each was not recorded.
async fn list_unrecorded(
    tenant: &Tenant,
    delivery: &DeliveryId,
) -> Result<Vec<AttemptId>, TenantError> {
    let client = tenant.client().await?;
    let completed = open_attempts::list_in_state(client, delivery, AttemptState::Completed).await?;
    let mut completed: Vec<AttemptId> = completed.into_iter().map(|attempt| attempt.id).collect();
    let list = async |transaction: &mut _| entries::list_by_attempt(transaction, &completed).await;
    let recorded = tenant.read(list).await?;
    completed.retain(|attempt| !recorded.contains_key(attempt));
    Ok(completed)
}

/// The attempts of `tenant` whose result, known to be final, has a revision in
/// the kernel later than the one kept, as a score corrected or a rescoring
/// makes.
async fn list_revised(tenant: &Tenant) -> Result<Vec<AttemptId>, TenantError> {
    let client = tenant.client().await?;
    let mut revised = Vec::new();
    for (delivery, kept) in &tenant.read(entries::list_kept_revisions).await? {
        let attempts: Vec<AttemptId> = kept.keys().cloned().collect();
        for attempts in attempts.chunks(ATTEMPTS_A_REQUEST) {
            let results = every_page(|cursor| async move {
                let cursor = cursor.as_ref();
                let query = ResultQuery { attempts, cursor };
                client.list_results(delivery, &query).await
            });
            // A delivery that another client deleted has none.
            let results = if_held(results.await)?.unwrap_or_default();
            revised.extend(
                (results.into_iter())
                    .filter(|result| kept.get(&result.attempt) < Some(&result.revision))
                    .map(|result| result.attempt),
            );
        }
    }
    Ok(revised)
}
