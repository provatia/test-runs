//! What the follower does when the kernel no longer holds the events after
//! the position it has applied: it reads the resources those events may have
//! concerned, applies what they show as the events would have been, and goes
//! on from the log's end.
//!
//! The kernel shows that no rescoring runs, and not whether one ended since.
//! Every cohort score is therefore computed again, as after the end of one,
//! and the organisation's own event of an end is left out.

use std::collections::{BTreeMap, HashMap};

use futures_util::{StreamExt, TryStreamExt, stream};
use provatia_kernel_client::{
    AttemptId, AttemptQuery, AttemptState, Client, Cursor, Delivery, DeliveryId, DeliveryState,
    Event, EventPosition, EventResource, EventState, EventType, ProblemCode, ResourceId,
    ResultQuery, ResultStatus,
};
use provatia_service::log;
use serde_json::json;
use sqlx::PgPool;
use time::OffsetDateTime;

use super::{Following, apply, effects, update};
use crate::candidates::erasures;
use crate::cohort_scoring;
use crate::database::{in_background, organization_transaction};
use crate::examinations::{self, entries};
use crate::id::OrganizationId;
use crate::kernel::{ATTEMPTS_A_REQUEST, REQUESTS_AT_ONCE, TenantError};

/// The events applied in one transaction, as many as a page of the log
/// holds.
const EVENTS_AT_ONCE: usize = 100;

/// Brings `organization` up to date with the kernel, read with `client`, and
/// moves its position from the first of `positions`, after which events are
/// deleted, to the second. The second was taken before the resources are
/// read, so that what changes meanwhile is in the log after it, and an event
/// read here and there has one effect. A failure leaves the position, so that
/// the next read begins again and finds less left to do.
pub(super) async fn read_again(
    following: &Following,
    client: &Client,
    organization: OrganizationId,
    (expired, latest): (&EventPosition, &EventPosition),
) -> Result<(), TenantError> {
    log::warning(
        "the kernel's events after those applied are deleted; its resources are read again",
        [("organization", json!(organization.to_string()))],
    );
    let pool = following.database.pool();
    let (open, closed) = list_deliveries(pool, client, organization).await?;
    let attempts = attempts_to_read(pool, client, organization, &open).await?;
    let revised = list_revised(pool, client, organization).await?;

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
        .collect();

    for page in events.chunks(EVENTS_AT_ONCE) {
        let (effects, failure) = effects(following, client, organization, page).await?;
        if let Some(error) = failure {
            return Err(error);
        }
        let applying = apply(following, organization, (Some(expired), expired), &effects);
        if !in_background(applying).await? {
            return Ok(());
        }
    }
    let moving = async {
        let mut transaction = organization_transaction(pool, organization).await?;
        if update(&mut transaction, organization, Some(expired), latest).await? {
            erasures::queue_again(&mut transaction).await?;
            cohort_scoring::make_each_due(&mut transaction).await?;
            transaction.commit().await?;
        }
        Ok(())
    };
    in_background(moving).await
}

/// The deliveries of the published examinations of `organization`: those
/// open in the kernel, and those closed.
async fn list_deliveries(
    pool: &PgPool,
    client: &Client,
    organization: OrganizationId,
) -> Result<(Vec<Delivery>, Vec<Delivery>), TenantError> {
    let reading = async {
        let mut transaction = organization_transaction(pool, organization).await?;
        let deliveries = examinations::list_published_deliveries(&mut transaction).await?;
        transaction.commit().await?;
        Ok::<_, sqlx::Error>(deliveries)
    };
    let held: Vec<Option<Delivery>> = stream::iter(in_background(reading).await?)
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

/// The attempts of `organization` whose events may be among those deleted,
/// each with whether its completion is applied: those whose result is not
/// known to be final, and those completed in the deliveries `open` that no
/// entry has. In a closed one, such an attempt is none of an entry's
/// (`specs/platform/admission` "Start not recorded before the close").
async fn attempts_to_read(
    pool: &PgPool,
    client: &Client,
    organization: OrganizationId,
    open: &[Delivery],
) -> Result<BTreeMap<AttemptId, bool>, TenantError> {
    let mut unrecorded = Vec::new();
    for delivery in open {
        unrecorded.append(&mut list_unrecorded(pool, client, organization, &delivery.id).await?);
    }
    // Read after them, so that an attempt whose start is recorded meanwhile
    // is among the one or the other.
    let reading = async {
        let mut transaction = organization_transaction(pool, organization).await?;
        let attempts = entries::list_unfinalized_attempts(&mut transaction).await?;
        transaction.commit().await?;
        Ok::<_, sqlx::Error>(attempts)
    };
    let mut attempts: BTreeMap<AttemptId, bool> =
        in_background(reading).await?.into_iter().collect();
    for attempt in unrecorded {
        attempts.entry(attempt).or_insert(false);
    }
    Ok(attempts)
}

/// The attempts completed in `delivery`, of an examination of
/// `organization`, that no entry has: the start of each was not recorded.
async fn list_unrecorded(
    pool: &PgPool,
    client: &Client,
    organization: OrganizationId,
    delivery: &DeliveryId,
) -> Result<Vec<AttemptId>, TenantError> {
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
        let reading = async {
            let mut transaction = organization_transaction(pool, organization).await?;
            let recorded = entries::list_by_attempt(&mut transaction, &listed).await?;
            transaction.commit().await?;
            Ok::<_, sqlx::Error>(recorded)
        };
        let recorded = in_background(reading).await?;
        listed.retain(|attempt| !recorded.contains_key(attempt));
        unrecorded.append(&mut listed);
        cursor = page.next_cursor;
        if cursor.is_none() {
            return Ok(unrecorded);
        }
    }
}

/// The attempts of `organization` whose result, known to be final, has a
/// revision in the kernel later than the one kept, as a score corrected or a
/// rescoring makes.
async fn list_revised(
    pool: &PgPool,
    client: &Client,
    organization: OrganizationId,
) -> Result<Vec<AttemptId>, TenantError> {
    let reading = async {
        let mut transaction = organization_transaction(pool, organization).await?;
        let kept = entries::list_kept_revisions(&mut transaction).await?;
        transaction.commit().await?;
        Ok::<_, sqlx::Error>(kept)
    };
    let mut revised = Vec::new();
    for (delivery, kept) in in_background(reading).await? {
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
