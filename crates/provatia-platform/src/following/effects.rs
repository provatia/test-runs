//! What the events of a page bring about, and everything the kernel is asked
//! for it, before the transaction that applies them: an effect on the kernel,
//! such as revoking an attempt's candidate session tokens, cannot join that
//! transaction, and a repeat of it changes nothing.
//!
//! A candidate's start has the kernel start an attempt before it records it,
//! so an attempt may be read here as completed before any entry names it.
//! Nothing would bring such an event back once it is passed over, so the start
//! is recorded here first, for the entry of the candidate the kernel names;
//! the request that started the attempt then finds it recorded. From a close
//! on, neither records it.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::pin::pin;

use futures_util::{StreamExt, stream};
use provatia_kernel_client::{
    Attempt, AttemptId, AttemptResult, Client, DeliveryId, ErasureId, Event, EventActor, EventType,
    ProblemCode, RequestError, ReviewPolicy, RevisionReason, ScoredItem, Silence,
};
use time::OffsetDateTime;

use super::Following;
use crate::admission;
use crate::cohort_scoring;
use crate::examinations::entries::{self, AttemptEnd, Entry, ReadOutcomes, given_scores};
use crate::examinations::{self, CandidatesRead, Delivered, ResultsReleased, SolutionsShown};
use crate::id::ExaminationId;
use crate::invigilation::breaks::{self, Break};
use crate::kernel::descriptions::Descriptions;
use crate::kernel::numbering::Numberings;
use crate::kernel::{REQUESTS_AT_ONCE, Tenant, TenantError, if_held};
use crate::marking::{self, Rescorable, RescoredResponse};
use crate::outages::KernelOutage;
use crate::records::{self, Actor};
use crate::results::rescorings::{self, Rescored};
use crate::results::{releases, rescoring_changes};

/// What an event of the kernel's does to an organisation.
pub(super) enum Effect {
    /// The attempt of an entry is completed.
    Completion(Completion),
    /// The result of the attempt of an entry has another revision.
    Revision(Revision),
    /// The kernel has closed the delivery, at its end or on request, or
    /// another client has deleted it there, with every result of it.
    Close {
        delivery: DeliveryId,
        is_deleted: bool,
    },
    /// The rescoring of an examination's delivery has ended.
    Rescoring(Rescoring),
    /// The kernel has moved the end of the delivery of an examination.
    MovedEnd(ExaminationId),
    /// An outage of the kernel has ended.
    Outage(KernelOutage),
    /// The data of an erased candidate is removed.
    Removal(ErasureId),
    /// Nothing: the attempt is no entry's, or the delivery no
    /// examination's.
    None,
}

impl Effect {
    /// The entry whose result it changes, with what is kept of that, unless
    /// the kernel holds it no more.
    pub(super) fn result(&self) -> Option<(&Entry, Option<&ReadOutcomes>)> {
        match self {
            Self::Completion(Completion { entry, read, .. })
            | Self::Revision(Revision { entry, read, .. }) => Some((entry, read.as_ref())),
            Self::Close { .. }
            | Self::Rescoring(_)
            | Self::MovedEnd(_)
            | Self::Outage(_)
            | Self::Removal(_)
            | Self::None => None,
        }
    }
}

/// The completion of an attempt of an entry.
pub(super) struct Completion {
    /// The entry.
    pub(super) entry: Entry,
    /// The attempt.
    pub(super) attempt: AttemptId,
    /// How it ended, where the event said so.
    pub(super) end: Option<AttemptEnd>,
    /// When it completed, as the kernel says.
    pub(super) completed_at: Option<OffsetDateTime>,
    /// Whether its entry is released with it, in an examination whose
    /// results are released as each attempt is completed and whose
    /// candidates may not cancel a result, which they keep first.
    pub(super) releases: bool,
    /// What the candidates of its examination read when the review policy of
    /// a first release was given, when this may be the first.
    pub(super) opened: Option<CandidatesRead>,
    /// The items of its result that await scores.
    pub(super) awaiting: Vec<Awaiting>,
    /// What is kept of its result, unless the kernel holds it no more.
    pub(super) read: Option<ReadOutcomes>,
    /// The breaks its candidate took.
    pub(super) breaks: Vec<Break>,
    /// The times in which nothing was heard of its candidate.
    pub(super) silences: Vec<Silence>,
}

/// A revision of the result of an attempt of an entry.
pub(super) struct Revision {
    /// The entry.
    pub(super) entry: Entry,
    /// What is kept of its result, unless the kernel holds it no more.
    pub(super) read: Option<ReadOutcomes>,
    /// The responses to its items of which a rescoring has changed which marks
    /// count, or let go a score.
    pub(super) rescored: Vec<RescoredResponse>,
}

/// The end of a rescoring.
pub(super) struct Rescoring {
    /// The delivery.
    pub(super) delivery: DeliveryId,
    /// What the kernel holds of its rescorings.
    pub(super) rescored: Rescored,
    /// The outcomes whose values are the scores of its results.
    pub(super) scores: Vec<String>,
    /// The attempts it skipped.
    pub(super) skipped: Vec<AttemptId>,
}

/// The effects of `events` on `tenant`, in order, up to the first that
/// [`named`] leaves for the next read, or for which the kernel failed, with
/// that failure. The kernel is asked for what [`REQUESTS_AT_ONCE`] events need
/// at once.
pub(super) async fn effects(
    following: &Following,
    tenant: &Tenant,
    events: &[Event],
) -> Result<(Vec<Effect>, Option<TenantError>), TenantError> {
    if events.is_empty() {
        return Ok((Vec::new(), None));
    }
    let client = tenant.client().await?;
    let (named, events, failure) = named(tenant, client, events).await?;
    let asking = Asking {
        tenant,
        client,
        descriptions: &following.descriptions,
        numberings: &following.numberings,
    };
    let mut found = pin!(
        stream::iter(0..events.len())
            .map(|index| effect(&asking, &named, &events[index]))
            .buffered(REQUESTS_AT_ONCE)
    );
    let mut effects = Vec::with_capacity(events.len());
    while let Some(effect) = found.next().await {
        match effect {
            Ok(effect) => effects.push(effect),
            Err(error) => return Ok((effects, Some(error))),
        }
    }
    Ok((effects, failure))
}

/// What the events of a page name, as the organisation holds it.
struct Named {
    /// The entry of each attempt that has one.
    entries: BTreeMap<AttemptId, Entry>,
    /// The attempts the page completes, whose results the completions read
    /// after every event of the page was written.
    completed: BTreeSet<AttemptId>,
    /// The attempts that were started with a grant of breaks.
    granting_breaks: BTreeSet<AttemptId>,
    /// The marked responses of each attempt, which a rescoring may change.
    rescorable: HashMap<AttemptId, Vec<Rescorable>>,
    /// The examination of each delivery that has one.
    examinations: BTreeMap<DeliveryId, Delivered>,
}

/// What `events` name in `tenant`, read with `client`, once the start of each
/// attempt they complete in an examination's delivery and no entry has is
/// recorded, as that of its candidate's entry; with the events this covers,
/// those up to the first whose attempt the kernel failed to give, and that
/// failure, or up to the first such attempt completed after its delivery
/// closed: whether an entry has it is known once the close is applied.
async fn named<'a>(
    tenant: &Tenant,
    client: &Client,
    events: &'a [Event],
) -> Result<(Named, &'a [Event], Option<TenantError>), sqlx::Error> {
    let named = load_named(tenant, events).await?;
    let mut covered = events;
    let mut closed = BTreeSet::new();
    let mut unrecorded = Vec::new();
    for (index, event) in events.iter().enumerate() {
        closed.extend(closed_delivery(event));
        let unnamed =
            completed_attempt(event).filter(|attempt| !named.entries.contains_key(attempt));
        let delivered = (event.state.delivery.as_ref())
            .and_then(|delivery| named.examinations.get_key_value(delivery));
        if let Some((attempt, (delivery, delivered))) = unnamed.zip(delivered) {
            if closed.contains(delivery) {
                covered = &events[..index];
                break;
            }
            unrecorded.push((index, attempt, delivered.examination));
        }
    }
    if unrecorded.is_empty() && covered.len() == events.len() {
        return Ok((named, events, None));
    }
    let mut failure = None;
    let mut started = pin!(
        stream::iter(unrecorded)
            .map(async |(index, attempt, examination)| {
                let attempt = if_held(client.get_attempt(&attempt).await);
                (index, examination, attempt)
            })
            .buffered(REQUESTS_AT_ONCE)
    );
    while let Some((index, examination, attempt)) = started.next().await {
        match attempt {
            Ok(Some(attempt)) => record_start(tenant, examination, &attempt).await?,
            // Erased in the kernel since.
            Ok(None) => {}
            Err(error) => {
                covered = &events[..index];
                failure = Some(error.into());
                break;
            }
        }
    }
    let named = load_named(tenant, covered).await?;
    Ok((named, covered, failure))
}

/// Records the start of `attempt`, completed in the delivery of
/// `examination`, unless the request that started it has recorded it since.
async fn record_start(
    tenant: &Tenant,
    examination: ExaminationId,
    attempt: &Attempt,
) -> Result<(), sqlx::Error> {
    let organization = tenant.organization;
    let mut transaction = tenant.begin().await?;
    let started =
        admission::start_completed(&mut transaction, organization, examination, attempt).await?;
    records::write(
        &mut transaction,
        organization,
        Actor::Candidate,
        &[],
        started.as_slice(),
    )
    .await?;
    transaction.commit().await
}

/// What `events` name, as `tenant` holds it now.
async fn load_named(tenant: &Tenant, events: &[Event]) -> Result<Named, sqlx::Error> {
    let attempts: Vec<AttemptId> = events
        .iter()
        .filter_map(|event| completed_attempt(event).or_else(|| event.state.attempt.clone()))
        .collect();
    let deliveries: Vec<DeliveryId> = events
        .iter()
        .filter_map(|event| {
            rescored_delivery(event)
                .or_else(|| closed_delivery(event))
                .or_else(|| postponed_delivery(event))
                .or_else(|| event.state.delivery.clone())
        })
        .collect();
    let mut transaction = tenant.begin().await?;
    let mut examinations =
        examinations::list_by_delivery(&mut transaction, &deliveries, &[]).await?;
    let held: Vec<ExaminationId> = examinations
        .values()
        .map(|delivered| delivered.examination)
        .collect();
    let entries = entries::list_by_attempt(&mut transaction, &attempts).await?;
    let granting_breaks = entries::list_granting_breaks(&mut transaction, &attempts).await?;
    let rescorable = marking::list_rescorable(&mut transaction, &attempts).await?;
    // The examination of a result's event, which names no delivery.
    let unnamed: Vec<ExaminationId> = entries
        .values()
        .map(|entry| entry.examination)
        .filter(|examination| !held.contains(examination))
        .collect();
    if !unnamed.is_empty() {
        examinations.extend(examinations::list_by_delivery(&mut transaction, &[], &unnamed).await?);
    }
    transaction.commit().await?;
    Ok(Named {
        entries,
        examinations,
        granting_breaks,
        rescorable,
        completed: events.iter().filter_map(completed_attempt).collect(),
    })
}

/// The attempt `event` says is completed, if it says so.
fn completed_attempt(event: &Event) -> Option<AttemptId> {
    named_by(event, EventType::AttemptCompleted).map(AttemptId::from)
}

/// The delivery `event` says is closed or deleted, if it says so: neither
/// starts another attempt.
fn closed_delivery(event: &Event) -> Option<DeliveryId> {
    named_by(event, EventType::DeliveryClosed)
        .or_else(|| named_by(event, EventType::DeliveryDeleted))
        .map(DeliveryId::from)
}

/// The delivery `event` says was rescored, if it says so.
fn rescored_delivery(event: &Event) -> Option<DeliveryId> {
    named_by(event, EventType::DeliveryRescored).map(DeliveryId::from)
}

/// The delivery whose end `event` says that the kernel moved, if it says so:
/// the kernel changes nothing else of one by itself.
fn postponed_delivery(event: &Event) -> Option<DeliveryId> {
    matches!(event.actor, Some(EventActor::Kernel))
        .then(|| named_by(event, EventType::DeliveryUpdated))?
        .map(DeliveryId::from)
}

/// The outage of the kernel `event` tells of, if it tells of one.
fn outage(event: &Event) -> Option<KernelOutage> {
    if event.event_type != EventType::OutageEnded.as_str() {
        return None;
    }
    let (began_at, ended_at) = event.state.began_at.zip(event.state.ended_at)?;
    Some(KernelOutage { began_at, ended_at })
}

/// The identifier of the resource `event` concerns, when it is of the type
/// `kind`.
fn named_by(event: &Event, kind: EventType) -> Option<String> {
    let id = event.resource.id.as_ref()?;
    (event.event_type == kind.as_str()).then(|| id.clone())
}

/// What the effect of an event is asked of the kernel with.
struct Asking<'a> {
    tenant: &'a Tenant,
    client: &'a Client,
    descriptions: &'a Descriptions,
    numberings: &'a Numberings,
}

/// The effect of `event`, which names what `named` holds.
async fn effect(asking: &Asking<'_>, named: &Named, event: &Event) -> Result<Effect, TenantError> {
    if let Some(erasure) = &event.state.erasure {
        return Ok(Effect::Removal(erasure.clone()));
    }
    if let Some(delivery) = closed_delivery(event) {
        show_solutions(asking, named, &delivery).await?;
        let is_deleted = event.event_type == EventType::DeliveryDeleted.to_string();
        return Ok(Effect::Close {
            delivery,
            is_deleted,
        });
    }
    if let Some(delivery) = rescored_delivery(event) {
        return rescoring(asking, named, delivery, event.state.skipped.clone()).await;
    }
    if let Some(delivery) = postponed_delivery(event) {
        let delivered = named.examinations.get(&delivery);
        return Ok(delivered.map_or(Effect::None, |delivered| {
            Effect::MovedEnd(delivered.examination)
        }));
    }
    if let Some(outage) = outage(event) {
        return Ok(Effect::Outage(outage));
    }
    if let Some(attempt) = completed_attempt(event) {
        return completion(asking, named, (event, attempt)).await;
    }
    revision(asking, named, event).await
}

/// The effect of `event`, which completes `attempt`.
async fn completion(
    asking: &Asking<'_>,
    named: &Named,
    (event, attempt): (&Event, AttemptId),
) -> Result<Effect, TenantError> {
    let Some(entry) = named.entries.get(&attempt).cloned() else {
        return Ok(Effect::None);
    };
    let at_completion = event
        .state
        .delivery
        .as_ref()
        .and_then(|delivery| Some((delivery, named.examinations.get(delivery)?)))
        .filter(|(_, delivered)| delivered.results_released == ResultsReleased::AtCompletion);
    let mut completion = Completion {
        entry,
        attempt,
        end: event.state.reason.and_then(AttemptEnd::of_kernel),
        completed_at: event.state.completed_at,
        releases: at_completion.is_some_and(|(_, delivered)| !delivered.candidates_may_cancel),
        opened: None,
        awaiting: Vec::new(),
        read: None,
        breaks: Vec::new(),
        silences: event.state.silences.clone(),
    };
    match ask_of_completed(asking, named, at_completion, &mut completion).await {
        // Erased in the kernel since, by another client: nothing of it is
        // left to mark, and its event must not hold up the later ones.
        Err(TenantError::Kernel(error)) if error.is_refused_with(&ProblemCode::NotFound) => {}
        asked => asked?,
    }
    Ok(Effect::Completion(completion))
}

/// Has the kernel revoke the candidate session tokens of the attempt of
/// `completion`, show what its release, where it releases its entry, lets its
/// candidate read, and take the scores from elsewhere that its entry holds and
/// its abilities, where its examination releases results `at_completion`, and
/// then fills `completion` with what is kept of its result and with the breaks
/// its candidate took.
async fn ask_of_completed(
    asking: &Asking<'_>,
    named: &Named,
    at_completion: Option<(&DeliveryId, &Delivered)>,
    completion: &mut Completion,
) -> Result<(), TenantError> {
    let client = asking.client;
    let (entry, attempt) = (&completion.entry, &completion.attempt);
    client.revoke_candidate_session_tokens(attempt).await?;
    if completion.releases
        && let Some((delivery, delivered)) = at_completion
    {
        // The first release opens the reviews its candidates read
        // (`specs/platform/results-release` "Review policy at the release").
        if !delivered.released {
            let of = (delivered.examination, delivery);
            completion.opened = releases::open_review_policy(asking.tenant, of).await?;
        }
        // Solutions as each result is released, to its candidate alone
        // (`specs/platform/results-release` "Solutions at completion").
        if delivered.solutions_shown == Some(SolutionsShown::AtCompletion) {
            client
                .set_attempt_review_policy(attempt, ReviewPolicy::ResponsesAndSolutions)
                .await?;
        }
    }
    let Some(mut result) = given_scores::supply(client, attempt, &entry.outcomes).await? else {
        return Ok(());
    };
    completion.awaiting = items_awaiting_scores(asking, named, &result).await?;
    // An ability before the release or the choice, where no response awaits a
    // mark (`specs/platform/cohort-scoring` "Abilities at completion").
    if let Some((delivery, delivered)) = at_completion
        && completion.awaiting.is_empty()
        && let Some(with_abilities) =
            cohort_scoring::write_abilities(asking.tenant, delivered, delivery, (attempt, entry.id))
                .await?
    {
        result = with_abilities;
    }
    if named.granting_breaks.contains(attempt) {
        completion.breaks = breaks::read(asking.tenant, (entry.id, attempt)).await?;
    }
    completion.read = Some(ReadOutcomes::from(&result));
    Ok(())
}

/// Shows the solutions of `delivery`, which is closed, where a release has
/// opened its reviews: the kernel says whether one has, since the release may
/// not be recorded yet.
async fn show_solutions(
    asking: &Asking<'_>,
    named: &Named,
    delivery: &DeliveryId,
) -> Result<(), TenantError> {
    if let Some(delivered) = named.examinations.get(delivery)
        && delivered.results_released == ResultsReleased::AtCompletion
        && delivered.candidates_read == CandidatesRead::ScoreResponsesAndSolutions
        // One deleted since has no attempt left to show.
        && let Some(held) = if_held(asking.client.get_delivery(delivery).await)?
        && held.review_policy != ReviewPolicy::None
    {
        releases::open_review_policy(asking.tenant, (delivered.examination, delivery)).await?;
    }
    Ok(())
}

/// The effect of the end of a rescoring of `delivery` that skipped `skipped`:
/// what the kernel holds of it, and the outcomes whose values it may have
/// changed. The tenant's other clients have deliveries too, of which nothing
/// is asked.
async fn rescoring(
    asking: &Asking<'_>,
    named: &Named,
    delivery: DeliveryId,
    skipped: Vec<AttemptId>,
) -> Result<Effect, TenantError> {
    let Some(delivered) = named.examinations.get(&delivery) else {
        return Ok(Effect::None);
    };
    let (client, descriptions) = (asking.client, asking.descriptions);
    let organization = asking.tenant.organization;
    let rescored = rescorings::load_rescored(client, descriptions, organization, &delivery).await;
    // One deleted since took its results with it, and its own event ends the
    // rescoring.
    let Some(rescored) = if_held(rescored)? else {
        return Ok(Effect::None);
    };
    let scored_by = rescored
        .scored_test_version
        .unwrap_or(delivered.test_version);
    let of = (&delivered.test, scored_by);
    let described = descriptions.of_test(client, organization, of).await?;
    let scores = rescoring_changes::score_identifiers(&described);
    Ok(Effect::Rescoring(Rescoring {
        delivery,
        rescored,
        scores,
        skipped,
    }))
}

/// The effect of `event`, of the type `result.finalized` or
/// `result.revised`, with what is kept of the result it names.
async fn revision(
    asking: &Asking<'_>,
    named: &Named,
    event: &Event,
) -> Result<Effect, TenantError> {
    // The resource of `result.finalized` and `result.revised` is the result,
    // and its state names the attempt.
    let Some((entry, attempt)) = event
        .state
        .attempt
        .as_ref()
        .and_then(|attempt| Some((named.entries.get(attempt)?.clone(), attempt.clone())))
    else {
        return Ok(Effect::None);
    };
    // A completion of the page reads the result as of this event or later.
    let result = if named.completed.contains(&attempt) {
        None
    } else {
        if_held(asking.client.get_result_scores(&attempt).await)?
    };
    let with_abilities = match &result {
        Some(result) => revised_abilities(asking, named, &entry, result).await?,
        None => None,
    };
    let read = with_abilities
        .as_ref()
        .or(result.as_ref())
        .map(ReadOutcomes::from);
    // The kernel held what settled a response before it was asked.
    let rescored = match (&result, named.rescorable.get(&attempt)) {
        (Some(result), Some(responses)) => rescored_of(asking, result, responses).await?,
        _ => Vec::new(),
    };
    Ok(Effect::Revision(Revision {
        entry,
        read,
        rescored,
    }))
}

/// What a rescoring has made of `responses`, the marked ones of the attempt
/// whose result is `result`.
async fn rescored_of(
    asking: &Asking<'_>,
    result: &AttemptResult<Vec<ScoredItem>>,
    responses: &[Rescorable],
) -> Result<Vec<RescoredResponse>, RequestError> {
    let is_rescoring = result.reason == RevisionReason::Rescored;
    let organization = asking.tenant.organization;
    let mut rescored = Vec::new();
    for item in &result.items {
        let Some(response) = responses.iter().find(|one| one.is_to(&item.key)) else {
            continue;
        };
        let version = (&item.item, item.scored_version);
        let described = (asking.descriptions)
            .of_item(asking.client, organization, version)
            .await?;
        rescored.extend(response.rescored_in(item, &described, is_rescoring));
    }
    Ok(rescored)
}

/// Writes the abilities of the attempt of `entry` whose result is `result`,
/// in an examination whose results are released as each attempt is
/// completed, once the last of its responses to mark is marked, and after
/// each change of its scores since (`specs/platform/cohort-scoring`
/// "Abilities at completion", "Abilities after a changed score"), and returns
/// the result with them, where it wrote any. The revision that an ability
/// itself makes finds the result holding it, and writes none.
async fn revised_abilities(
    asking: &Asking<'_>,
    named: &Named,
    entry: &Entry,
    result: &AttemptResult<Vec<ScoredItem>>,
) -> Result<Option<AttemptResult<Vec<ScoredItem>>>, TenantError> {
    let Some(delivered) = named.examinations.get(&result.delivery) else {
        return Ok(None);
    };
    if delivered.results_released != ResultsReleased::AtCompletion
        || delivered.cohort_scores.is_empty()
        || (result.items.iter()).any(|item| !item.awaiting_scores.is_empty())
    {
        return Ok(None);
    }
    cohort_scoring::write_abilities(
        asking.tenant,
        delivered,
        &result.delivery,
        (&result.attempt, entry.id),
    )
    .await
}

/// An item of a result whose outcomes await their scores.
pub(super) struct Awaiting {
    /// The item's key, as the result names it.
    pub(super) key: String,
    /// The item's title.
    pub(super) title: String,
    /// The item's number in the test, if it has one.
    pub(super) number: Option<u32>,
    /// The outcomes awaiting their scores.
    pub(super) outcomes: Vec<String>,
}

/// Each item of `result` with outcomes that await their scores, each of which
/// its version declares externally scored.
async fn items_awaiting_scores(
    asking: &Asking<'_>,
    named: &Named,
    result: &AttemptResult<Vec<ScoredItem>>,
) -> Result<Vec<Awaiting>, RequestError> {
    let client = asking.client;
    let mut awaiting = Vec::new();
    for item in &result.items {
        if item.awaiting_scores.is_empty() {
            continue;
        }
        let version = (&item.item, item.scored_version);
        let described = asking
            .descriptions
            .of_item(client, asking.tenant.organization, version)
            .await?;
        awaiting.push(Awaiting {
            key: item.key.clone(),
            title: described.title.clone(),
            number: None,
            outcomes: (item.awaiting_scores.iter())
                .map(|outcome| outcome.as_str().to_owned())
                .collect(),
        });
    }
    if !awaiting.is_empty()
        && let Some(delivered) = named.examinations.get(&result.delivery)
    {
        let test = (&delivered.test, delivered.test_version);
        let numbering = asking
            .numberings
            .of_test(
                client,
                asking.descriptions,
                asking.tenant.organization,
                test,
            )
            .await?;
        for item in &mut awaiting {
            item.number = numbering.get(&item.key);
        }
    }
    Ok(awaiting)
}
