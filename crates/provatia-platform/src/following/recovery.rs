//! What the follower does when the kernel no longer holds the events after
//! the position it has applied: it reads the resources those events may have
//! concerned, applies what they show as the events would have been, and goes
//! on from the log's end. Several rescorings of an examination that ended
//! meanwhile are taken in as one.

use std::collections::{BTreeMap, HashMap};

use futures_util::{StreamExt, TryStreamExt, stream};
use provatia_kernel_client::{
    AttemptId, AttemptQuery, AttemptState, Client, Cursor, Delivery, DeliveryId, DeliveryState,
    Event, EventPosition, EventResource, EventState, EventType, ProblemCode, ResourceId,
    ResultQuery, ResultStatus,
};
use provatia_service::log;
use serde_json::json;
use time::OffsetDateTime;

use super::{Following, apply, effects, update};
use crate::candidates::erasures;
use crate::examinations::{self, entries};
use crate::kernel::{ATTEMPTS_A_REQUEST, REQUESTS_AT_ONCE, Tenant, TenantError};

/// The events applied in one transaction, as many as a page of the log
/// holds.
const EVENTS_AT_ONCE: usize = 100;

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

    let event = |kind: &EventType, resource: &str, state: EventState| Event {
        position: latest.clone(),
        event_type: kind.to_string(),
        occurred_at: OffsetDateTime::now_utc(),
        actor: None,
        resource: EventResource {
            id: Some(ResourceId::from(resource.to_owned())),
        },
        state,
    };
    let of_attempts: Vec<Vec<Event>> = stream::iter(attempts)
        .map(async |(attempt, completed)| {
            let result = match client.get_result_scores(&attempt).await {
                Ok(result) => result,
                // It is open, or erased in the kernel.
                Err(error) if error.is_refused_with(&ProblemCode::NotFound) => {
                    return Ok(Vec::new());
                }
                Err(error) => return Err(error),
            };
            let state = EventState {
                delivery: Some(result.delivery),
                attempt: Some(attempt.clone()),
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
        .chain(closed.iter().map(|delivery| {
            let state = EventState::default();
            event(&EventType::DeliveryClosed, delivery.id.as_str(), state)
        }))
        .chain(rescored.iter().map(|delivery| {
            let state = EventState::default();
            event(&EventType::DeliveryRescored, delivery.as_str(), state)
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

/// The deliveries of the published examinations of `tenant`: those open in the
/// kernel, and those closed.
async fn list_deliveries(tenant: &Tenant) -> Result<(Vec<Delivery>, Vec<Delivery>), TenantError> {
    let client = tenant.client().await?;
    let published = tenant.read(examinations::list_published_deliveries).await?;
    let held: Vec<Option<Delivery>> = stream::iter(published)
        .map(
            async |delivery| match client.get_delivery(&delivery).await {
                Ok(delivery) => Ok(Some(delivery)),
                // Deleted by another client: no event of it is of use.
                Err(error) if error.is_refused_with(&ProblemCode::NotFound) => Ok(None),
                Err(error) => Err(error),
            },
        )
        .buffered(REQUESTS_AT_ONCE)
        .try_collect()
        .await?;
    Ok(held
        .into_iter()
        .flatten()
        .partition(|delivery| delivery.state == DeliveryState::Open))
}

/// The deliveries of `tenant` of which a rescoring has ended that is not taken
/// in, and that none changes now.
async fn list_rescored(tenant: &Tenant) -> Result<Vec<DeliveryId>, TenantError> {
    let client = tenant.client().await?;
    let rescored = tenant.read(examinations::list_rescored_deliveries).await?;
    let read: Vec<Option<DeliveryId>> = stream::iter(rescored)
        .map(
            async |(delivery, ended)| match client.get_delivery(&delivery).await {
                Ok(read) => {
                    let ended = usize::try_from(ended).unwrap_or(0);
                    let is_left = read.accepted_rescorings.len() > ended;
                    Ok((is_left && read.rescoring.is_none()).then_some(delivery))
                }
                Err(error) if error.is_refused_with(&ProblemCode::NotFound) => Ok(None),
                Err(error) => Err(error),
            },
        )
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
    open: &[Delivery],
) -> Result<BTreeMap<AttemptId, bool>, TenantError> {
    let mut unrecorded = Vec::new();
    for delivery in open {
        unrecorded.append(&mut list_unrecorded(tenant, &delivery.id).await?);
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
    let mut unrecorded = Vec::new();
    let mut cursor: Option<Cursor> = None;
    loop {
        let query = AttemptQuery {
            state: Some(AttemptState::Completed),
            cursor: cursor.as_ref(),
            ..AttemptQuery::default()
        };
        let page = client.list_attempts(delivery, &query).await?;
        let mut listed: Vec<AttemptId> = page.data.into_iter().map(|attempt| attempt.id).collect();
        let list = async |transaction: &mut _| entries::list_by_attempt(transaction, &listed).await;
        let recorded = tenant.read(list).await?;
        listed.retain(|attempt| !recorded.contains_key(attempt));
        unrecorded.append(&mut listed);
        cursor = page.next_cursor;
        if cursor.is_none() {
            return Ok(unrecorded);
        }
    }
}

/// The attempts of `tenant` whose result, known to be final, has a revision in
/// the kernel later than the one kept, as a score corrected or a rescoring
/// makes.
async fn list_revised(tenant: &Tenant) -> Result<Vec<AttemptId>, TenantError> {
    let client = tenant.client().await?;
    let mut revised = Vec::new();
    for (delivery, kept) in tenant.read(entries::list_kept_revisions).await? {
        let attempts: Vec<AttemptId> = kept.keys().cloned().collect();
        for attempts in attempts.chunks(ATTEMPTS_A_REQUEST) {
            revised.append(&mut revised_among(client, &delivery, (attempts, &kept)).await?);
        }
    }
    Ok(revised)
}

/// Those of `attempts`, of `delivery`, whose result has a revision later
/// than the one `kept` holds.
async fn revised_among(
    client: &Client,
    delivery: &DeliveryId,
    (attempts, kept): (&[AttemptId], &HashMap<AttemptId, u32>),
) -> Result<Vec<AttemptId>, TenantError> {
    let mut revised = Vec::new();
    let mut cursor: Option<Cursor> = None;
    loop {
        let query = ResultQuery {
            attempts,
            cursor: cursor.as_ref(),
        };
        let page = match client.list_results(delivery, &query).await {
            Ok(page) => page,
            // Deleted by another client.
            Err(error) if error.is_refused_with(&ProblemCode::NotFound) => return Ok(revised),
            Err(error) => return Err(error.into()),
        };
        revised.extend(
            page.data
                .into_iter()
                .filter(|result| kept.get(&result.attempt) < Some(&result.revision))
                .map(|result| result.attempt),
        );
        cursor = page.next_cursor;
        if cursor.is_none() {
            return Ok(revised);
        }
    }
}
