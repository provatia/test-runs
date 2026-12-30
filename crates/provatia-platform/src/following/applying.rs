//! The transaction that applies the effects of a page of events and moves the
//! position past them.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use provatia_kernel_client::{AttemptId, DeliveryId, ErasureId, EventPosition};
use serde_json::json;
use sqlx::PgConnection;

use super::effects::{Completion, Effect, Rescoring, Revision};
use super::update;
use crate::admission;
use crate::candidates::erasures;
use crate::cohort_scoring;
use crate::examinations::closing::{self, Closed};
use crate::examinations::entries;
use crate::examinations::kernel_requests::{self, Asked};
use crate::examinations::{self, CandidatesRead};
use crate::id::{EntryId, ExaminationId, OrganizationId};
use crate::invigilation::breaks;
use crate::kernel::{Tenant, TenantError};
use crate::marking::{self, NewResponse};
use crate::notifications::Subject;
use crate::outages;
use crate::records::event_type::EventType as RecordedType;
use crate::records::{self, Actor, Event as Recorded};
use crate::results::{ranks, rescoring_changes, right_answers};
use crate::score_reports;

/// Applies `effects`, those of the events after `from` up to `to` in the log of
/// `tenant`, and whether it did: `false` when another instance has moved the
/// position since, or when the candidates of an examination it would release
/// the first result of read something else since.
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
    let final_attempts: Vec<&AttemptId> = effects
        .iter()
        .filter_map(|effect| match effect {
            Effect::Finalization(revision) => Some(&revision.attempt),
            _ => None,
        })
        .collect();
    let finalized = entries::update_finalized_at(&mut transaction, &final_attempts).await?;
    let revised = keep_outcomes(&mut transaction, effects).await?;
    send_rescored(&mut transaction, effects).await?;
    let resulted: Vec<EntryId> = effects.iter().filter_map(Effect::entry).collect();
    score_reports::queue(&mut transaction, &resulted).await?;
    let mut changed = Vec::new();
    let mut rescored = BTreeMap::new();
    // In the order of the kernel's events.
    let mut recorded = Vec::new();
    for effect in effects {
        match effect {
            Effect::Completion(completion) => {
                changed.push(Subject::Entry(completion.entry.id));
                recorded.extend(completed.remove(&completion.attempt).unwrap_or_default());
            }
            Effect::Finalization(Revision { entry, attempt, .. }) => {
                recorded.extend(finalized.contains(attempt).then(|| Recorded {
                    kind: RecordedType::ResultFinalized,
                    resource: attempt.as_str().to_owned(),
                    state: json!({
                        "examination": entry.examination,
                        "entry": entry.id,
                        "attempt": attempt,
                    }),
                }));
            }
            Effect::Close(delivery) => {
                if let Some(closed) = close(&mut transaction, delivery).await? {
                    changed.extend(closed.entries.into_iter().map(Subject::Entry));
                    recorded.extend(closed.events);
                }
            }
            Effect::Rescoring(ended) => {
                if let Some((examination, event)) = end_rescoring(&mut transaction, ended).await? {
                    // While a further one runs, its own end compares.
                    let is_last = ended.rescored.progress.is_none();
                    let compared = is_last.then_some(ended.scores.as_slice());
                    rescored.insert(examination, compared);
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
    rank_again(&mut transaction, revised, rescored).await?;
    transaction.commit().await?;
    tenant.database.notify_committed(changed);
    Ok(true)
}

/// Computes the ranks of the examinations `rescored`, of each of which a
/// rescoring has ended, at once, since staff then read what it changed, which
/// is compared in the outcomes given, if any, and makes the ranks of the others
/// among `revised` due.
async fn rank_again(
    transaction: &mut PgConnection,
    mut revised: Vec<ExaminationId>,
    rescored: BTreeMap<ExaminationId, Option<&[String]>>,
) -> Result<(), sqlx::Error> {
    revised.retain(|examination| !rescored.contains_key(examination));
    ranks::make_due(transaction, &revised).await?;
    for (examination, compared) in rescored {
        ranks::update(transaction, examination).await?;
        if let Some(outcomes) = compared {
            rescoring_changes::end(transaction, examination, outcomes).await?;
        }
    }
    Ok(())
}

/// Locks, before anything `effects` change, the examinations they complete an
/// attempt of, close, or rescore, and then the entries they name, as every
/// change of an entry does (`docs/platform.md`, "Locks"), and returns whether
/// the candidates of each examination they release a first result of still
/// read what they did.
async fn lock(transaction: &mut PgConnection, effects: &[Effect]) -> Result<bool, sqlx::Error> {
    let opened = opened(effects);
    let examinations = examined(effects);
    let deliveries: Vec<&DeliveryId> = effects
        .iter()
        .filter_map(|effect| match effect {
            Effect::Close(delivery) | Effect::Rescoring(Rescoring { delivery, .. }) => {
                Some(delivery)
            }
            _ => None,
        })
        .collect();
    if !examinations.is_empty() || !deliveries.is_empty() {
        let locked = examinations::lock_each(transaction, &examinations, &deliveries).await?;
        if (opened.iter()).any(|(examination, read)| locked.get(examination) != Some(read)) {
            return Ok(false);
        }
    }
    let entries: Vec<EntryId> = effects.iter().filter_map(Effect::entry).collect();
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

/// Keeps what is read of each result among `effects`, and returns the
/// examinations of those results, whose ranks may have changed.
async fn keep_outcomes(
    transaction: &mut PgConnection,
    effects: &[Effect],
) -> Result<Vec<ExaminationId>, sqlx::Error> {
    let mut examinations = Vec::new();
    let mut read = Vec::new();
    for effect in effects {
        if let Effect::Completion(Completion {
            entry,
            attempt,
            read: kept,
            ..
        })
        | Effect::Finalization(Revision {
            entry,
            attempt,
            read: kept,
            ..
        })
        | Effect::Revision(Revision {
            entry,
            attempt,
            read: kept,
            ..
        }) = effect
        {
            examinations.push(entry.examination);
            read.extend(kept.as_ref().map(|kept| (attempt, kept)));
        }
    }
    entries::update_outcomes(transaction, &read).await?;
    Ok(examinations)
}

/// Has the kernel sent again what the responses were given whose items a
/// rescoring has scored anew in the results among `effects`.
async fn send_rescored(
    transaction: &mut PgConnection,
    effects: &[Effect],
) -> Result<(), sqlx::Error> {
    let mut rescored = Vec::new();
    for effect in effects {
        if let Effect::Finalization(revision) | Effect::Revision(revision) = effect {
            let keys = revision.rescored.iter();
            rescored.extend(keys.map(|key| (&revision.attempt, key.as_str())));
        }
    }
    marking::update_rescored(transaction, &rescored).await
}

/// The examination of the delivery that a rescoring of has ended, if it is
/// one's, with the event of that and what is in place. The version of the test
/// that scores the examination now is stored, and which results are left as
/// they were.
async fn end_rescoring(
    transaction: &mut PgConnection,
    Rescoring {
        delivery,
        rescored,
        skipped,
        ..
    }: &Rescoring,
) -> Result<Option<(ExaminationId, Recorded)>, sqlx::Error> {
    let Some(examination) = examinations::lock_by_delivery(transaction, delivery).await? else {
        return Ok(None);
    };
    // While a further one runs, its own end says how many have.
    let ended = rescored
        .progress
        .is_none()
        .then(|| i32::try_from(rescored.accepted).unwrap_or(i32::MAX));
    let scored_by = rescored
        .scored_test_version
        .map(|version| i32::try_from(version).unwrap_or(i32::MAX));
    examinations::update_rescored(transaction, examination.id, ended, scored_by).await?;
    entries::update_skipped(transaction, examination.id, skipped).await?;
    cohort_scoring::make_due(transaction, &[examination.id]).await?;
    right_answers::make_due(transaction, examination.id).await?;
    let mut event = examination.event(RecordedType::ExaminationRescored);
    event.state["replacements"] = json!(rescored.replacements);
    if let Some(version) = scored_by {
        event.state["scored_test_version"] = json!(version);
    }
    Ok(Some((examination.id, event)))
}

/// Closes the examination whose delivery `delivery` the kernel has closed,
/// when it is published and no close of it is asked for, which would be the
/// one that closed the delivery and records the close itself.
async fn close(
    transaction: &mut PgConnection,
    delivery: &DeliveryId,
) -> Result<Option<Closed>, sqlx::Error> {
    let Some(examination) = examinations::lock_by_delivery(transaction, delivery).await? else {
        return Ok(None);
    };
    if kernel_requests::load_any(transaction, examination.id, Asked::Close).await? {
        return Ok(None);
    }
    closing::record(transaction, examination.id).await
}

/// Carries out each completion among `effects`: makes its entry completed
/// when the attempt is the one it is admitted to, or waits with, and creates
/// a response to mark for each item that awaits scores. Returns the events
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
        .map(|one| (&one.attempt, one.actor, one.completed_at))
        .collect();
    // An attempt completed before, as one an entry admitted again to start
    // another last started, completes its entry no more.
    let open = entries::update_completed_at(transaction, &ended).await?;
    // The cohort scores of a closed examination await each of these attempts.
    let scored: BTreeSet<ExaminationId> = completions
        .iter()
        .filter(|one| open.contains(&one.attempt))
        .map(|one| one.entry.examination)
        .collect();
    for examination in scored {
        cohort_scoring::restart(transaction, examination).await?;
    }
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
