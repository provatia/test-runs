//! The transaction that applies the effects of a page of events and moves the
//! position past them.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use provatia_kernel_client::{AttemptId, DeliveryId, ErasureId, EventPosition};
use serde_json::json;
use sqlx::PgConnection;

use super::effects::{Completion, Effect, Rescoring};
use super::update;
use crate::admission;
use crate::candidates::erasures;
use crate::cohort_scoring::{self, standing_scale};
use crate::examinations::closing::{self, Closed};
use crate::examinations::entries::{self, ReadOutcomes};
use crate::examinations::kernel_requests::{self, Asked};
use crate::examinations::{self, CandidatesRead};
use crate::id::{EntryId, ExaminationId, OrganizationId};
use crate::invigilation::breaks;
use crate::kernel::{Tenant, TenantError};
use crate::marking::{self, NewResponse, RescoredResponse};
use crate::notifications::Subject;
use crate::outages;
use crate::records::event_type::EventType as RecordedType;
use crate::records::{self, Actor, Event as Recorded};
use crate::results::{self, rescoring_changes, rescorings, right_answers};

/// The responses of which a rescoring has changed something, as `effects` say.
fn rescored_of(effects: &[Effect]) -> Vec<&RescoredResponse> {
    let of_each = effects.iter().filter_map(|effect| match effect {
        Effect::Revision(revision) => Some(&revision.rescored),
        _ => None,
    });
    of_each.flatten().collect()
}

/// Applies `effects`, those of the events after `from` up to `to` in the log of
/// `tenant`, and whether it did: `false` when another instance has moved the
/// position since, when an examination of a result has been deleted since, or
/// when the candidates of one it would release the first result of read
/// something else since.
pub(super) async fn apply(
    tenant: &Tenant,
    (from, to): (Option<&EventPosition>, &EventPosition),
    effects: &[Effect],
) -> Result<bool, TenantError> {
    let organization = tenant.organization;
    let mut transaction = tenant.begin().await?;
    if !update(&mut transaction, organization, from, to).await? {
        return Ok(false);
    }
    if !lock(&mut transaction, effects).await? {
        return Ok(false);
    }
    let mut completed = complete(&mut transaction, organization, effects).await?;
    let removals: Vec<&ErasureId> = effects
        .iter()
        .filter_map(|effect| match effect {
            Effect::Removal(erasure) => Some(erasure),
            _ => None,
        })
        .collect();
    let mut erased = erasures::delete_by_kernel_erasure(&mut transaction, &removals).await?;
    let read: Vec<&ReadOutcomes> = effects
        .iter()
        .filter_map(|effect| effect.result()?.1)
        .collect();
    let mut revised = entries::update_outcomes(&mut transaction, &read).await?;
    let marked = marking::update_rescored(&mut transaction, &rescored_of(effects)).await?;
    let mut changed = Vec::new();
    // The examinations a rescoring of which has ended.
    let mut rescored = BTreeSet::new();
    // In the order of the kernel's events. What the log says of the results
    // follows, since each rests on all that the events changed.
    let mut recorded = marked.events;
    for effect in effects {
        match effect {
            Effect::Completion(completion) => {
                changed.push(Subject::Entry(completion.entry.id));
                recorded.extend(completed.remove(&completion.attempt).unwrap_or_default());
            }
            Effect::Close {
                delivery,
                is_deleted,
            } => {
                let Some(examination) =
                    examinations::lock_by_delivery(&mut transaction, delivery).await?
                else {
                    continue;
                };
                if *is_deleted {
                    rescorings::end_all(&mut transaction, examination.id).await?;
                    rescored.insert(examination.id);
                }
                if let Some(closed) = close(&mut transaction, organization, examination.id).await? {
                    changed.extend(closed.entries.into_iter().map(Subject::Entry));
                    recorded.push(closed.examination.event(RecordedType::ExaminationClosed));
                }
            }
            Effect::Rescoring(ended) => {
                if let Some((examination, event)) = end_rescoring(&mut transaction, ended).await? {
                    rescored.insert(examination);
                    recorded.push(event);
                }
            }
            Effect::MovedEnd(examination) => {
                let actor = Actor::AssessmentPlatform;
                let (examination, asked) = (*examination, Asked::End);
                kernel_requests::insert(&mut transaction, organization, examination, asked, actor)
                    .await?;
            }
            Effect::Outage(outage) => {
                outages::insert(&mut transaction, organization, outage).await?;
            }
            Effect::Removal(erasure) => {
                recorded.extend(erased.remove(erasure).map(|record| Recorded {
                    kind: RecordedType::CandidateErased,
                    resource: record.to_string(),
                    state: json!({}),
                }));
            }
            Effect::Revision(_) | Effect::None => {}
        }
    }
    records::write(
        &mut transaction,
        organization,
        Actor::AssessmentPlatform,
        &[],
        &recorded,
    )
    .await?;
    let examined = examined(effects);
    if !examined.is_empty() {
        closing::queue_after_completions(&mut transaction, &examined).await?;
    }
    revised.extend(marked.entries);
    results::propagate(&mut transaction, &revised).await?;
    for examination in rescored {
        results::resume(&mut transaction, examination).await?;
    }
    transaction.commit().await?;
    tenant.database.notify_committed(changed);
    Ok(true)
}

/// Locks, before anything `effects` change, the examinations of which they
/// change a result, or which they close or rescore, and then the entries they
/// name, as every change of an entry does (`docs/platform.md`, "Locks"), and
/// returns whether each examination of a result still stands, and the candidates
/// of each they release a first result of still read what they did.
async fn lock(transaction: &mut PgConnection, effects: &[Effect]) -> Result<bool, sqlx::Error> {
    let opened = opened(effects);
    let (examinations, entries): (Vec<ExaminationId>, Vec<EntryId>) = effects
        .iter()
        .filter_map(|effect| effect.result())
        .map(|(entry, _)| (entry.examination, entry.id))
        .unzip();
    let deliveries: Vec<&DeliveryId> = effects
        .iter()
        .filter_map(|effect| match effect {
            Effect::Close { delivery, .. } | Effect::Rescoring(Rescoring { delivery, .. }) => {
                Some(delivery)
            }
            _ => None,
        })
        .collect();
    if !examinations.is_empty() || !deliveries.is_empty() {
        let locked = examinations::lock_each(transaction, &examinations, &deliveries).await?;
        if (examinations.iter()).any(|examination| !locked.contains_key(examination))
            || (opened.iter()).any(|(examination, read)| locked.get(examination) != Some(read))
        {
            return Ok(false);
        }
    }
    if !entries.is_empty() {
        entries::lock_each(transaction, &entries).await?;
    }
    Ok(true)
}

/// The examinations that `effects` complete an attempt of.
fn examined(effects: &[Effect]) -> Vec<ExaminationId> {
    let examinations = effects.iter().filter_map(|effect| match effect {
        Effect::Completion(completion) => Some(completion.entry.examination),
        _ => None,
    });
    examinations.collect()
}

/// The examinations that `effects` may release the first result of, each with
/// what its candidates read when its review policy was given.
pub(super) fn opened(effects: &[Effect]) -> BTreeMap<ExaminationId, CandidatesRead> {
    effects
        .iter()
        .filter_map(|effect| match effect {
            Effect::Completion(Completion { entry, opened, .. }) => {
                opened.map(|read| (entry.examination, read))
            }
            _ => None,
        })
        .collect()
}

/// The examination of the delivery that a rescoring of has ended, if it is
/// one's, with the event of that and what is in place. The version of the test
/// that scores the examination now is stored, which results are left as they
/// were, and, unless a further one runs, which scores are to be compared.
async fn end_rescoring(
    transaction: &mut PgConnection,
    Rescoring {
        delivery,
        rescored,
        scores,
        skipped,
    }: &Rescoring,
) -> Result<Option<(ExaminationId, Recorded)>, sqlx::Error> {
    let Some(examination) = examinations::lock_by_delivery(transaction, delivery).await? else {
        return Ok(None);
    };
    // While a further one runs, its own end says how many have.
    let ended = rescored
        .progress
        .is_none()
        .then(|| i32::try_from(rescored.accepted.len()).unwrap_or(i32::MAX));
    let scored_by = rescored
        .scored_test_version
        .map(|version| i32::try_from(version).unwrap_or(i32::MAX));
    examinations::update_rescored(transaction, examination.id, ended, scored_by).await?;
    entries::update_skipped(transaction, examination.id, skipped).await?;
    if ended.is_some() {
        rescoring_changes::end(transaction, examination.id, scores).await?;
    }
    cohort_scoring::make_due(transaction, &[examination.id]).await?;
    right_answers::make_due(transaction, examination.id).await?;
    let mut event = examination.event(RecordedType::ExaminationRescored);
    event.state["replacements"] = json!(rescored.replacements);
    event.state["accepted_rescorings"] = json!(rescored.accepted);
    if let Some(version) = scored_by {
        event.state["scored_test_version"] = json!(version);
    }
    Ok(Some((examination.id, event)))
}

/// Closes `examination`, of `organization`, whose delivery the kernel has
/// closed, or holds no more, when it is published and no close of it is asked
/// for, which would be the one that closed the delivery and records the close
/// itself.
async fn close(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    examination: ExaminationId,
) -> Result<Option<Closed>, sqlx::Error> {
    if kernel_requests::load_any(transaction, examination, Asked::Close).await? {
        return Ok(None);
    }
    closing::record(transaction, organization, examination).await
}

/// Carries out each completion among `effects`: makes its entry completed
/// when the attempt is the last that its candidate started, and creates a
/// response to mark for each item that awaits scores. Returns the events
/// of what changed, by attempt.
async fn complete(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    effects: &[Effect],
) -> Result<BTreeMap<AttemptId, Vec<Recorded>>, sqlx::Error> {
    let completions: Vec<&Completion> = effects
        .iter()
        .filter_map(|effect| match effect {
            Effect::Completion(completion) => Some(completion),
            _ => None,
        })
        .collect();
    if completions.is_empty() {
        return Ok(BTreeMap::new());
    }
    let ended: Vec<_> = completions
        .iter()
        .map(|one| (&one.attempt, one.end, one.completed_at))
        .collect();
    // An attempt completed before, as one an entry admitted again to start
    // another last started, completes its entry no more.
    let open = entries::update_completed_at(transaction, &ended).await?;
    // The cohort scores of a closed examination await each of these attempts.
    let scored: Vec<(ExaminationId, EntryId)> = completions
        .iter()
        .filter(|one| open.contains(&one.attempt))
        .map(|one| (one.entry.examination, one.entry.id))
        .collect();
    standing_scale::make_due_of(transaction, &scored).await?;
    let ended: Vec<ExaminationId> = scored.iter().map(|(examination, _)| *examination).collect();
    right_answers::make_due_within_a_day(transaction, &ended).await?;
    let is_current = |one: &Completion| {
        one.entry.attempt.as_ref() == Some(&one.attempt) && open.contains(&one.attempt)
    };
    let current: Vec<EntryId> = completions
        .iter()
        .filter(|one| is_current(one))
        .map(|one| one.entry.id)
        .collect();
    let completed = admission::complete(transaction, &current).await?;
    let awaiting: Vec<NewResponse<'_>> = completions
        .iter()
        .flat_map(|one| {
            one.awaiting.iter().map(|item| NewResponse {
                examination: one.entry.examination,
                entry: one.entry.id,
                attempt: &one.attempt,
                key: &item.key,
                title: &item.title,
                number: item.number,
                outcomes: &item.outcomes,
            })
        })
        .collect();
    let created = marking::insert(transaction, organization, &awaiting).await?;
    let breaks: Vec<_> = completions
        .iter()
        .map(|one| (one.entry.id, &one.attempt, one.breaks.as_slice()))
        .collect();
    breaks::insert(transaction, organization, &breaks).await?;
    let silences: Vec<_> = completions
        .iter()
        .map(|one| (&one.attempt, one.silences.as_slice()))
        .collect();
    entries::update_silences(transaction, &silences).await?;
    // Released as each attempt is completed (`specs/platform/results-release`
    // "Release at completion"), that of an entry which the close completed
    // while it waited among them.
    let releasing: Vec<EntryId> = completions
        .iter()
        .filter(|one| one.releases && is_current(one))
        .map(|one| one.entry.id)
        .collect();
    let released: HashSet<EntryId> = entries::update_released(transaction, &releasing, None)
        .await?
        .into_iter()
        .collect();
    let mut recorded: BTreeMap<AttemptId, Vec<Recorded>> = completions
        .iter()
        .map(|one| {
            let event = (is_current(one) && completed.contains(&one.entry.id))
                .then(|| one.entry.completed_event());
            let release = released.contains(&one.entry.id).then(|| Recorded {
                kind: RecordedType::ResultsReleased,
                resource: one.entry.examination.to_string(),
                state: json!({ "entries": [one.entry.id] }),
            });
            (
                one.attempt.clone(),
                event.into_iter().chain(release).collect(),
            )
        })
        .collect();
    for (response, created) in awaiting.iter().zip(created) {
        if let Some((events, created)) = recorded.get_mut(response.attempt).zip(created) {
            events.push(Recorded {
                kind: RecordedType::ResponseCreated,
                resource: created.to_string(),
                state: json!({
                    "examination": response.examination,
                    "state": "awaiting_first",
                }),
            });
        }
    }
    Ok(recorded)
}
