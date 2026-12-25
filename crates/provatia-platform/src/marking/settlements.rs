//! What a mark does to its response: the response awaits another mark, or
//! adjudication, or is settled with a score for each outcome, which the
//! kernel takes.
//!
//! The kernel is asked to take the scores before the response is settled
//! here, since a request it does not answer changes nothing. The mark is
//! pending meanwhile, so that when the kernel took the scores and the
//! answer, or the commit, was lost, the queue's worker records it. Of two
//! marks given at once the kernel takes the scores of the first that
//! reaches it, under one idempotency key, and the other is refused.

use std::collections::BTreeMap;

use provatia_kernel_client::{
    Client, ItemScores, OutcomeScore, ProblemCode, QtiValue, RequestError, SupplyScores,
};
use sqlx::PgConnection;
use thiserror::Error;
use time::OffsetDateTime;

use super::marks::{self, Mark, OutcomeValues};
use super::settings::MarkingSettings;
use super::{HeldResponse, ResponseState};
use crate::cohort_scoring;
use crate::examinations;
use crate::id::{MarkId, ResponseToMarkId};
use crate::kernel::{SCORES_A_REQUEST, SETTLING_TIME, Tenant, TenantError};
use crate::queue::Kind;
use crate::records::event_type::EventType;
use crate::records::{self, Actor, AuditRecord, Event};

/// What a mark does to its response.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum MarkEffect {
    /// Another marker marks it.
    AwaitsSecond,
    /// A marker who gave neither mark decides.
    AwaitsAdjudication,
    /// It is settled with a score for each outcome.
    Settled(OutcomeValues),
}

/// What a mark of `values` does to `response`, whose recorded marks are
/// `marks`, in an examination with the marking settings `settings`.
pub(crate) fn effect_of(
    settings: MarkingSettings,
    response: &HeldResponse,
    marks: &[Mark],
    values: &OutcomeValues,
) -> MarkEffect {
    match (settings, response.state, marks) {
        (MarkingSettings::TwoMarkers { .. }, ResponseState::AwaitingFirst, _) => {
            MarkEffect::AwaitsSecond
        }
        (
            MarkingSettings::TwoMarkers {
                tolerance,
                resolution,
            },
            ResponseState::AwaitingSecond,
            [first, ..],
        ) => values
            .iter()
            .map(|(outcome, value)| {
                let score = resolution.resolve(tolerance, first.values.get(outcome)?, value)?;
                Some((outcome.clone(), score))
            })
            .collect::<Option<OutcomeValues>>()
            .map_or(MarkEffect::AwaitsAdjudication, MarkEffect::Settled),
        _ => MarkEffect::Settled(values.clone()),
    }
}

/// Scores the kernel did not take.
#[derive(Debug, Error)]
pub(crate) enum SupplyError {
    /// It holds another score for an outcome, of an earlier mark.
    #[error("the kernel holds another score for an outcome")]
    ScoredOtherwise,
    /// It did not answer, or refused a request.
    #[error("the kernel did not take the scores")]
    Kernel(#[from] RequestError),
}

/// Supplies `scores` to the kernel as the scores of the outcomes of
/// `response` that await theirs, with the response's identifier as their
/// scorer identifier, so that scores supplied again after a failure add no
/// revision. An outcome the kernel has scored already must hold the score
/// given now.
///
/// # Errors
///
/// Returns that the kernel holds another score for an outcome, its refusal,
/// or the failure of a request to it.
pub(crate) async fn supply(
    client: &Client,
    response: &HeldResponse,
    scores: &OutcomeValues,
) -> Result<(), SupplyError> {
    let item = read(client, response).await?;
    if !agree(&scores_taken(&item, response), scores) {
        return Err(SupplyError::ScoredOtherwise);
    }
    let identifier = response.id.to_string();
    let awaits = |outcome: &str| {
        let mut awaiting = item.awaiting_scores.iter();
        awaiting.any(|awaiting| awaiting.as_str() == outcome)
    };
    for (place, outcomes) in response.outcomes.chunks(SCORES_A_REQUEST).enumerate() {
        let awaited: Vec<OutcomeScore<'_>> = outcomes
            .iter()
            .filter(|outcome| awaits(outcome))
            .filter_map(|outcome| {
                Some(OutcomeScore {
                    key: Some(&response.key),
                    outcome,
                    value: scores.get(outcome)?,
                })
            })
            .collect();
        if awaited.is_empty() {
            continue;
        }
        let supplied = client
            .supply_external_scores(
                &response.attempt,
                &SupplyScores {
                    scorer: &identifier,
                    explanation: None,
                    scores: &awaited,
                },
                &format!("{identifier}-{place}"),
            )
            .await;
        match supplied {
            Ok(_) => {}
            // Another score was supplied since the item was read.
            Err(error) if error.is_refused_with(&ProblemCode::IdempotencyKeyReused) => {
                return Err(SupplyError::ScoredOtherwise);
            }
            Err(error) => return Err(error.into()),
        }
    }
    Ok(())
}

/// Whether the kernel holds a score for an outcome of `response`.
pub(crate) async fn is_scored(
    client: &Client,
    response: &HeldResponse,
) -> Result<bool, RequestError> {
    let item = read(client, response).await?;
    Ok(!scores_taken(&item, response).is_empty())
}

/// Records the pending mark `mark`, whose scores the kernel has taken, as
/// the one that settles `response`, which `transaction` has locked, and
/// returns the event of it. Every other pending mark of the response is
/// deleted.
pub(crate) async fn record(
    transaction: &mut PgConnection,
    response: &HeldResponse,
    mark: MarkId,
) -> Result<Event, sqlx::Error> {
    marks::update_pending(transaction, mark).await?;
    marks::delete_pending_of(transaction, response.id).await?;
    super::update_state(transaction, response.id, ResponseState::Settled).await?;
    cohort_scoring::make_due_after_settlement(transaction, response.examination).await?;
    Ok(response.event(EventType::ResponseSettled, ResponseState::Settled))
}

/// Settles each response of `tenant` with a pending mark, once every such mark
/// was given [`SETTLING_TIME`] ago or earlier, so that the request that gave
/// it is no longer at work.
///
/// # Errors
///
/// As [`Tenant::each`].
pub async fn settle_each(tenant: &Tenant) -> Result<(), TenantError> {
    let given_by = OffsetDateTime::now_utc() - SETTLING_TIME;
    let marks = tenant
        .read(async |transaction| marks::list_pending(transaction, None).await)
        .await?;
    let mut pending: BTreeMap<ResponseToMarkId, Vec<Mark>> = BTreeMap::new();
    for mark in marks {
        pending.entry(mark.response).or_default().push(mark);
    }
    pending.retain(|_, marks| marks.iter().all(|mark| mark.recorded_at <= given_by));
    let named = |(response, _): &(ResponseToMarkId, _)| response.to_string();
    tenant.each(Kind::Marks, pending, named, settle).await
}

/// Records, of the pending marks `pending` of `response`, the one whose
/// scores the kernel has taken, with its marker as the actor, once the
/// kernel has every one of them, and deletes the others, or all when it has
/// taken none.
async fn settle(
    tenant: &Tenant,
    (response, pending): &(ResponseToMarkId, Vec<Mark>),
) -> Result<(), TenantError> {
    let (organization, response) = (tenant.organization, *response);
    let client = tenant.client().await?;
    let mut transaction = tenant.begin().await?;
    let Some(held) = super::load(&mut transaction, response).await? else {
        return Ok(());
    };
    // The examination may be deleted, and the response with it, since the
    // response was read.
    let Some(examination) = examinations::load(&mut transaction, held.examination).await? else {
        return Ok(());
    };
    let marks = marks::list(&mut transaction, &[response]).await?;
    transaction.commit().await?;
    let taken = scores_taken(&read(client, &held).await?, &held);
    let recorded = pending.iter().find_map(|mark| {
        match effect_of(examination.settings.marking, &held, &marks, &mark.values) {
            MarkEffect::Settled(scores) if !taken.is_empty() && agree(&taken, &scores) => {
                Some((mark, scores))
            }
            _ => None,
        }
    });
    if let Some((_, scores)) = &recorded {
        match supply(client, &held, scores).await {
            Ok(()) => {}
            Err(SupplyError::Kernel(error)) => return Err(error.into()),
            // Scored by another client of the tenant since it was read: the
            // next run finds no mark that gave the scores.
            Err(SupplyError::ScoredOtherwise) => return Ok(()),
        }
    }
    let mut transaction = tenant.begin().await?;
    cohort_scoring::lock_scored(&mut transaction, held.examination).await?;
    let locked = super::lock(&mut transaction, response).await?;
    let unsettled = locked.filter(|locked| locked.state != ResponseState::Settled);
    if let (Some((mark, _)), Some(locked)) = (recorded, unsettled) {
        let settled = record(&mut transaction, &locked, mark.id).await?;
        records::write(
            &mut transaction,
            organization,
            Actor::from_staff(mark.marker),
            &[AuditRecord::new("mark.record", &response)],
            &[settled],
        )
        .await?;
    } else {
        let given: Vec<MarkId> = pending.iter().map(|mark| mark.id).collect();
        marks::delete_pending(&mut transaction, &given).await?;
    }
    transaction.commit().await?;
    Ok(())
}

/// The scores of the item of the result that holds `response`.
async fn read(client: &Client, response: &HeldResponse) -> Result<ItemScores, RequestError> {
    client
        .get_item_scores(&response.attempt, &response.key)
        .await
}

/// The score of each outcome of `response` that `item` holds scored, as a
/// number.
fn scores_taken(item: &ItemScores, response: &HeldResponse) -> BTreeMap<String, Option<f64>> {
    item.outcomes
        .iter()
        .filter(|(identifier, _)| !item.awaiting_scores.contains(identifier))
        .filter(|(identifier, _)| {
            response
                .outcomes
                .iter()
                .any(|outcome| outcome == identifier.as_str())
        })
        .map(|(identifier, value)| (identifier.as_str().to_owned(), value.number()))
        .collect()
}

/// Whether `scores` gives each outcome of `taken` the number it has.
fn agree(taken: &BTreeMap<String, Option<f64>>, scores: &OutcomeValues) -> bool {
    taken
        .iter()
        .all(|(outcome, number)| scores.get(outcome).and_then(QtiValue::number) == *number)
}
