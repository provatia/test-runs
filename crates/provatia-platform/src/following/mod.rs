//! Following the kernel: each instance reads the event log of each
//! organisation's tenant after the position the organisation's events have
//! been applied up to, and applies a page of those it acts on in a
//! transaction that also advances that position, so that an event read
//! twice, or by two instances, has one effect. The module owns the table
//! `kernel_positions`.
//!
//! An effect on the kernel, such as revoking an attempt's candidate session
//! tokens, cannot join that transaction; it is asked for before it, and a
//! repeat changes nothing.
//!
//! A candidate's start has the kernel start an attempt before it records it,
//! so an attempt may be read here as completed before any entry names it.
//! Nothing would bring such an event back once it is passed over, so the start
//! is recorded here first, for the entry of the candidate the kernel names;
//! the request that started the attempt then finds it recorded. From a close
//! on, neither records it.
//!
//! When the kernel no longer holds the events after the position, as once
//! the platform was stopped for longer than it keeps them, `recovery` reads
//! what they said from the kernel's resources.

mod recovery;

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::pin::pin;
use std::sync::Arc;
use std::time::Duration;

use futures_util::{StreamExt, stream};
use provatia_kernel_client::{
    ANY_TAG, Attempt, AttemptId, AttemptResult, Client, DeliveryId, ErasureId, Event, EventActor,
    EventPosition, EventQuery, EventType, EventWait, ProblemCode, RequestError, ResultStatus,
    ReviewPolicy, ScoredItem,
};
use provatia_service::log;
use provatia_service::sealing::SealingKeys;
use serde_json::json;
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;
use tokio::task::{AbortHandle, Id, JoinSet};

use crate::admission;
use crate::candidates::erasures;
use crate::cohort_scoring;
use crate::database::{Database, in_background, organization_transaction};
use crate::examinations::closing::{self, Closed};
use crate::examinations::entries::{self, Entry, ReadOutcomes};
use crate::examinations::kernel_requests::{self, Asked};
use crate::examinations::{self, CandidatesRead, Delivered, ResultsReleased, SolutionsShown};
use crate::id::{EntryId, ExaminationId, OrganizationId};
use crate::invigilation::breaks::{self, Break};
use crate::kernel::descriptions::Descriptions;
use crate::kernel::numbering::Numberings;
use crate::kernel::{Kernel, REQUESTS_AT_ONCE, TenantError};
use crate::marking::{self, NewResponse};
use crate::metrics::Lags;
use crate::notifications::Subject;
use crate::organizations;
use crate::records::event_type::EventType as RecordedType;
use crate::records::{self, Actor, Event as Recorded};
use crate::results::rescorings::{self, ReplacedItem};
use crate::results::{ranks, releases};
use crate::score_reports;

/// How often an instance reads the organisations, to follow one created
/// since. A command creates an organisation, and its first examination is
/// published later, so the 10 seconds delay nothing an organisation's
/// events bring about.
const ORGANIZATIONS_READ_INTERVAL: Duration = Duration::from_secs(10);
/// The first wait after a read or an application that failed; each further
/// failure doubles it, up to [`MAX_RETRY_DELAY`].
const MIN_RETRY_DELAY: Duration = Duration::from_secs(1);
/// The longest wait after a failure, and the wait after each read of an
/// organisation that is suspended in the kernel.
const MAX_RETRY_DELAY: Duration = Duration::from_secs(30);

/// The event types the assessment platform acts on.
const FOLLOWED: [EventType; 6] = [
    EventType::AttemptCompleted,
    EventType::CandidateRemoved,
    EventType::DeliveryClosed,
    EventType::DeliveryRescored,
    EventType::ResultFinalized,
    EventType::ResultRevised,
];

/// What following needs: the database, the key the organisations' API
/// credentials are sealed under, and the kernel.
#[derive(Debug, Clone)]
pub struct Following {
    /// The database, with its outbox.
    pub database: Database,
    /// The key of `PROVATIA_PLATFORM_SECRET_KEY`.
    pub secret_keys: SealingKeys,
    /// The kernel.
    pub kernel: Kernel,
    /// The descriptions of content the instance keeps.
    pub descriptions: Arc<Descriptions>,
    /// The numbers of the items of tests the instance keeps.
    pub numberings: Arc<Numberings>,
    /// How far behind each organisation's event log the last read was.
    pub lags: Lags,
}

/// The task that follows the kernel for every organisation. It stops, with
/// every organisation's follower, when dropped.
#[derive(Debug)]
pub struct Follower(AbortHandle);

impl Follower {
    /// Starts following the kernel for every organisation, and for each
    /// organisation created later within 10 seconds.
    #[must_use]
    pub fn start(following: Following) -> Self {
        Self(tokio::spawn(follow_every_organization(following)).abort_handle())
    }
}

impl Drop for Follower {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// Follows each organisation, reading them again every
/// [`ORGANIZATIONS_READ_INTERVAL`], and stops following one removed; the
/// followers stop with this task.
async fn follow_every_organization(following: Following) {
    let mut followers = JoinSet::new();
    let mut followed: HashMap<OrganizationId, AbortHandle> = HashMap::new();
    // The organisation each follower's task follows, until it ends.
    let mut tasks: HashMap<Id, OrganizationId> = HashMap::new();
    loop {
        match in_background(organizations::list(following.database.pool())).await {
            Ok(listed) => {
                let listed: HashSet<OrganizationId> = listed
                    .into_iter()
                    .map(|organization| organization.id)
                    .collect();
                followed.retain(|organization, follower| {
                    let kept = listed.contains(organization);
                    if !kept {
                        follower.abort();
                    }
                    kept
                });
                // A follower ends only once aborted or after a panic; its
                // organisation's lag is forgotten once it has ended, and one
                // still listed is followed again.
                while let Some(ended) = followers.try_join_next_with_id() {
                    let id = match ended {
                        Ok((id, ())) => id,
                        Err(error) => {
                            if error.is_panic() {
                                log::error(
                                    "following the kernel ended in a panic",
                                    [("error", json!(log::chain(&error)))],
                                );
                            }
                            error.id()
                        }
                    };
                    if let Some(organization) = tasks.remove(&id) {
                        following.lags.forget(organization);
                        if listed.contains(&organization) {
                            followed.remove(&organization);
                        }
                    }
                }
                for organization in listed {
                    followed.entry(organization).or_insert_with(|| {
                        let task = followers.spawn(follow(following.clone(), organization));
                        tasks.insert(task.id(), organization);
                        task
                    });
                }
            }
            Err(error) => log::warning(
                "the organisations cannot be read",
                [("error", json!(log::chain(&error)))],
            ),
        }
        tokio::time::sleep(ORGANIZATIONS_READ_INTERVAL).await;
    }
}

/// Follows the kernel for `organization` until aborted, waiting after each
/// failure, which is logged, longer the more follow one another. When a
/// reader kept from an earlier read fails, the read is repeated at once with
/// one made anew, whose failure is logged: the organisation's API credential
/// may have been replaced since. The suspension of the organisation in the
/// kernel is no failure: it is logged once, and the lag, which would grow
/// until the reinstatement, is forgotten.
async fn follow(following: Following, organization: OrganizationId) {
    let mut delay = MIN_RETRY_DELAY;
    let mut kept = None;
    let mut is_suspended = false;
    loop {
        let is_kept = kept.is_some();
        // A page's effects are a large future, kept on the heap.
        match Box::pin(read_and_apply(&following, organization, kept.take())).await {
            Ok(reader) => {
                kept = reader;
                delay = MIN_RETRY_DELAY;
                is_suspended = false;
            }
            Err(error) if error.is_suspension() => {
                following.lags.forget(organization);
                if !is_suspended {
                    log::info(
                        "the organisation is suspended in the kernel, and followed again once it is reinstated",
                        [("organization", json!(organization.to_string()))],
                    );
                }
                is_suspended = true;
                tokio::time::sleep(MAX_RETRY_DELAY).await;
            }
            Err(_) if is_kept => {}
            Err(error) => {
                log::warning(
                    "following the kernel failed",
                    [
                        ("organization", json!(organization.to_string())),
                        ("error", json!(log::chain(&error))),
                    ],
                );
                tokio::time::sleep(delay).await;
                delay = (delay * 2).min(MAX_RETRY_DELAY);
            }
        }
    }
}

/// What the event log of an organisation's tenant is read with, kept from
/// one read to the next, so that a log with no event costs the database
/// nothing.
struct Reader {
    /// A client with the organisation's API credential.
    client: Client,
    /// The position up to which the organisation's events are applied.
    position: Option<EventPosition>,
}

impl Reader {
    /// The reader of the log of `organization`, from where its events are
    /// applied.
    async fn load(
        following: &Following,
        organization: OrganizationId,
    ) -> Result<Self, TenantError> {
        let pool = following.database.pool();
        let mut transaction = organization_transaction(pool, organization).await?;
        let position = load(&mut transaction).await?;
        transaction.commit().await?;
        let client = following
            .kernel
            .client(pool, &following.secret_keys, organization)
            .await?;
        Ok(Self { client, position })
    }
}

/// Reads a page of the events of `organization` with `reader`, or one made
/// anew, waiting for an event when none follows, applies them in one
/// transaction, and returns the reader of the next page; `None` when another
/// instance has moved the position since, so that the next read starts from
/// where that instance has got to. When the kernel fails for an event, those
/// before it are applied, and the rest are read again.
async fn read_and_apply(
    following: &Following,
    organization: OrganizationId,
    reader: Option<Reader>,
) -> Result<Option<Reader>, TenantError> {
    let Reader { client, position } = match reader {
        Some(reader) => reader,
        None => in_background(Reader::load(following, organization)).await?,
    };
    let query = EventQuery {
        after: position.as_ref(),
        types: &FOLLOWED,
        wait: EventWait::MAX,
    };
    let page = match client.read_events(&query).await {
        Ok(page) => page,
        Err(error) => {
            let (Some(expired), Some(latest)) = (&position, error.position_to_go_on_after()) else {
                return Err(error.into());
            };
            recovery::read_again(following, &client, organization, (expired, latest)).await?;
            return Ok(None);
        }
    };
    // Read up to the log's end when the page is empty, and otherwise up
    // to the first event it returned.
    following.lags.record(
        organization,
        page.data
            .first()
            .map_or_else(OffsetDateTime::now_utc, |event| event.occurred_at),
    );
    let (effects, failure) = effects(following, &client, organization, &page.data).await?;
    // A read that skips events of types not followed moves the position on
    // past the last event it returned.
    let read = if effects.len() == page.data.len() {
        Some(page.position)
    } else {
        effects
            .len()
            .checked_sub(1)
            .map(|last| page.data[last].position.clone())
    };
    let moved = read.filter(|read| Some(read) != position.as_ref());
    if let Some(read) = &moved
        && !in_background(apply(
            following,
            organization,
            (position.as_ref(), read),
            &effects,
        ))
        .await?
    {
        // What the candidates of a first release read may have changed, and
        // the policy given for it may be the last the kernel took.
        for examination in opened(&effects).into_keys() {
            let pool = following.database.pool();
            let mut transaction = organization_transaction(pool, organization).await?;
            let found = examinations::load(&mut transaction, examination).await?;
            transaction.commit().await?;
            if let Some(delivery) = found.and_then(|found| found.delivery) {
                let of = (examination, &delivery, false);
                releases::open_review_policy(pool, &client, organization, of).await?;
            }
        }
        return Ok(None);
    }
    match failure {
        Some(error) => Err(error),
        None => Ok(Some(Reader {
            client,
            position: moved.or(position),
        })),
    }
}

/// Applies `effects`, those of the events after the first position of
/// `moved` up to the second, in the log of `organization`, and whether it
/// did: `false` when another instance has moved the position since, or when
/// the candidates of an examination it would release the first result of
/// read something else since.
async fn apply(
    following: &Following,
    organization: OrganizationId,
    (from, to): (Option<&EventPosition>, &EventPosition),
    effects: &[Effect],
) -> Result<bool, TenantError> {
    let mut transaction = organization_transaction(following.database.pool(), organization).await?;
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
    let resulted: Vec<EntryId> = effects.iter().filter_map(Effect::entry).collect();
    score_reports::queue(&mut transaction, &resulted).await?;
    let mut changed = Vec::new();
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
            Effect::Rescoring(delivery, replacements) => {
                recorded.extend(end_rescoring(&mut transaction, delivery, replacements).await?);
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
    let examined: Vec<ExaminationId> = effects
        .iter()
        .filter_map(|effect| match effect {
            Effect::Completion(completion) => Some(completion.entry.examination),
            _ => None,
        })
        .collect();
    if !examined.is_empty() {
        closing::queue_after_completions(&mut transaction, &examined).await?;
    }
    ranks::make_due(&mut transaction, &revised).await?;
    transaction.commit().await?;
    following.database.notify_committed(changed);
    Ok(true)
}

/// Locks, before anything `effects` change, the examinations they release a
/// first result of, close, or rescore, and then the entries they name, as
/// every change of an entry does (`docs/platform.md` "Locks"), and returns
/// whether the candidates of each first release still read what they did.
async fn lock(transaction: &mut PgConnection, effects: &[Effect]) -> Result<bool, sqlx::Error> {
    let opened = opened(effects);
    let examinations: Vec<ExaminationId> = opened.keys().copied().collect();
    let deliveries: Vec<&DeliveryId> = effects
        .iter()
        .filter_map(|effect| match effect {
            Effect::Close(delivery) | Effect::Rescoring(delivery, _) => Some(delivery),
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

/// The examinations that `effects` may release the first result of, each with
/// what its candidates read when its review policy was given.
fn opened(effects: &[Effect]) -> BTreeMap<ExaminationId, CandidatesRead> {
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
        })
        | Effect::Revision(Revision {
            entry,
            attempt,
            read: kept,
        }) = effect
        {
            examinations.push(entry.examination);
            read.extend(kept.as_ref().map(|kept| (attempt, kept)));
        }
    }
    entries::update_outcomes(transaction, &read).await?;
    Ok(examinations)
}

/// What an event of the kernel's does to an organisation.
enum Effect {
    /// The attempt of an entry is completed.
    Completion(Completion),
    /// The result of the attempt of an entry is final.
    Finalization(Revision),
    /// The result of the attempt of an entry has a revision that leaves it
    /// awaiting scores, or changes it once final.
    Revision(Revision),
    /// The kernel has closed the delivery, at its end or on request.
    Close(DeliveryId),
    /// The rescoring of a delivery has ended, with these item versions in
    /// the place of those its test presents.
    Rescoring(DeliveryId, Vec<ReplacedItem>),
    /// The data of an erased candidate is removed.
    Removal(ErasureId),
    /// Nothing: the attempt is no entry's, or the delivery no
    /// examination's.
    None,
}

impl Effect {
    /// The entry whose result it changes, if any.
    fn entry(&self) -> Option<EntryId> {
        match self {
            Self::Completion(Completion { entry, .. })
            | Self::Finalization(Revision { entry, .. })
            | Self::Revision(Revision { entry, .. }) => Some(entry.id),
            Self::Close(_) | Self::Rescoring(..) | Self::Removal(_) | Self::None => None,
        }
    }
}

/// The completion of an attempt of an entry.
struct Completion {
    /// The entry.
    entry: Entry,
    /// The attempt.
    attempt: AttemptId,
    /// Who completed it, where the event still said so.
    actor: Option<EventActor>,
    /// When the kernel completed it.
    occurred_at: OffsetDateTime,
    /// The items of its result that await scores.
    awaiting: Vec<Awaiting>,
    /// Whether its entry is released with it, in an examination whose
    /// results are released as each attempt is completed and whose
    /// candidates may not cancel a result, which they keep first.
    releases: bool,
    /// What the candidates of its examination read when the review policy of
    /// a first release was given, when this may be the first.
    opened: Option<CandidatesRead>,
    /// What is kept of its result, unless the kernel holds it no more.
    read: Option<ReadOutcomes>,
    /// The breaks its candidate took.
    breaks: Vec<Break>,
}

/// A revision of the result of an attempt of an entry.
struct Revision {
    /// The entry.
    entry: Entry,
    /// The attempt.
    attempt: AttemptId,
    /// What is kept of its result, unless the kernel holds it no more.
    read: Option<ReadOutcomes>,
}

impl From<&AttemptResult<Vec<ScoredItem>>> for ReadOutcomes {
    fn from(result: &AttemptResult<Vec<ScoredItem>>) -> Self {
        Self {
            revision: result.revision,
            is_final: result.status == ResultStatus::Final,
            numeric: ranks::numeric(&result.test_outcomes),
            awaiting: result
                .awaiting_scores
                .iter()
                .map(|outcome| outcome.as_str().to_owned())
                .collect(),
            processing_stopped: result.outcome_processing_stopped
                || (result.items.iter()).any(|item| item.stopped_processing.is_some()),
            not_rescored: result.items.iter().any(|item| item.left_out.is_some()),
        }
    }
}

/// The effects of `events` on `organization`, in order, up to the first that
/// [`named`] leaves for the next read, or for which the kernel failed, with
/// that failure. The kernel is asked for what [`REQUESTS_AT_ONCE`] events need
/// at once.
async fn effects(
    following: &Following,
    client: &Client,
    organization: OrganizationId,
    events: &[Event],
) -> Result<(Vec<Effect>, Option<TenantError>), TenantError> {
    if events.is_empty() {
        return Ok((Vec::new(), None));
    }
    let pool = following.database.pool();
    let (named, events, failure) = named(pool, client, organization, events).await?;
    let asking = Asking {
        pool,
        client,
        descriptions: &following.descriptions,
        numberings: &following.numberings,
        organization,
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
    /// The examination of each delivery that has one.
    examinations: BTreeMap<DeliveryId, Delivered>,
    /// The deliveries the page closes, whose examinations are recorded as
    /// closed with it.
    closed: BTreeSet<DeliveryId>,
}

/// What `events` name in `organization`, once the start of each attempt they
/// complete in an examination's delivery and no entry has is recorded, as
/// that of its candidate's entry; with the events this covers, those up to
/// the first whose attempt the kernel failed to give, and that failure, or up
/// to the first such attempt completed after its delivery closed: whether an
/// entry has it is known once the close is applied.
async fn named<'a>(
    pool: &PgPool,
    client: &Client,
    organization: OrganizationId,
    events: &'a [Event],
) -> Result<(Named, &'a [Event], Option<TenantError>), sqlx::Error> {
    let named = in_background(load_named(pool, organization, events)).await?;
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
                (index, examination, client.get_attempt(&attempt).await)
            })
            .buffered(REQUESTS_AT_ONCE)
    );
    while let Some((index, examination, attempt)) = started.next().await {
        match attempt {
            Ok(attempt) => {
                in_background(record_start(pool, organization, examination, &attempt)).await?;
            }
            // Erased in the kernel since.
            Err(error) if error.is_refused_with(&ProblemCode::NotFound) => {}
            Err(error) => {
                covered = &events[..index];
                failure = Some(error.into());
                break;
            }
        }
    }
    let named = in_background(load_named(pool, organization, covered)).await?;
    Ok((named, covered, failure))
}

/// Records the start of `attempt`, completed in the delivery of
/// `examination`, unless the request that started it has recorded it since.
async fn record_start(
    pool: &PgPool,
    organization: OrganizationId,
    examination: ExaminationId,
    attempt: &Attempt,
) -> Result<(), sqlx::Error> {
    let mut transaction = organization_transaction(pool, organization).await?;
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

/// What `events` name, as `organization` holds it now.
async fn load_named(
    pool: &PgPool,
    organization: OrganizationId,
    events: &[Event],
) -> Result<Named, sqlx::Error> {
    let attempts: Vec<AttemptId> = events
        .iter()
        .filter_map(|event| completed_attempt(event).or_else(|| event.state.attempt.clone()))
        .collect();
    let deliveries: Vec<DeliveryId> = events
        .iter()
        .filter_map(|event| {
            rescored_delivery(event)
                .or_else(|| closed_delivery(event))
                .or_else(|| event.state.delivery.clone())
        })
        .collect();
    let mut transaction = organization_transaction(pool, organization).await?;
    let mut examinations =
        examinations::list_by_delivery(&mut transaction, &deliveries, &[]).await?;
    let held: Vec<ExaminationId> = examinations
        .values()
        .map(|delivered| delivered.examination)
        .collect();
    let entries = entries::list_by_attempt(&mut transaction, &attempts).await?;
    let granting_breaks = entries::list_granting_breaks(&mut transaction, &attempts).await?;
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
        completed: events.iter().filter_map(completed_attempt).collect(),
        closed: events.iter().filter_map(closed_delivery).collect(),
    })
}

/// The attempt `event` says is completed, if it says so.
fn completed_attempt(event: &Event) -> Option<AttemptId> {
    named_by(event, &EventType::AttemptCompleted).map(AttemptId::from)
}

/// The delivery `event` says is closed, if it says so.
fn closed_delivery(event: &Event) -> Option<DeliveryId> {
    named_by(event, &EventType::DeliveryClosed).map(DeliveryId::from)
}

/// The delivery `event` says was rescored, if it says so.
fn rescored_delivery(event: &Event) -> Option<DeliveryId> {
    named_by(event, &EventType::DeliveryRescored).map(DeliveryId::from)
}

/// The identifier of the resource `event` concerns, when it is of the type
/// `kind`.
fn named_by(event: &Event, kind: &EventType) -> Option<String> {
    let id = event.resource.id.as_ref()?;
    (event.event_type == kind.to_string()).then(|| id.as_str().to_owned())
}

/// What the effect of an event is asked of the kernel with.
struct Asking<'a> {
    pool: &'a PgPool,
    client: &'a Client,
    descriptions: &'a Descriptions,
    numberings: &'a Numberings,
    organization: OrganizationId,
}

/// The effect of `event`, which names what `named` holds. An attempt
/// completed has its candidate session tokens revoked, and its result read.
async fn effect(asking: &Asking<'_>, named: &Named, event: &Event) -> Result<Effect, TenantError> {
    if let Some(erasure) = &event.state.erasure {
        return Ok(Effect::Removal(erasure.clone()));
    }
    if let Some(delivery) = closed_delivery(event) {
        return closing(asking, named, delivery).await;
    }
    if let Some(delivery) = rescored_delivery(event) {
        // The kernel may hold the delivery no more, as one deleted before the
        // organisation was bound to the tenant, and is asked only for an
        // examination's, whose deletion removes it from the kernel first.
        if !named.examinations.contains_key(&delivery) {
            return Ok(Effect::None);
        }
        let rescored = rescorings::load_rescored(asking.client, &delivery).await?;
        return Ok(Effect::Rescoring(delivery, rescored.replacements));
    }
    if let Some(attempt) = completed_attempt(event) {
        let Some(entry) = named.entries.get(&attempt).cloned() else {
            return Ok(Effect::None);
        };
        let releasing = event
            .state
            .delivery
            .as_ref()
            .and_then(|delivery| Some((delivery, named.examinations.get(delivery)?)))
            .filter(|(_, delivered)| {
                delivered.results_released == ResultsReleased::AtCompletion
                    && !delivered.candidates_may_cancel
            });
        let mut opened = None;
        let read = async {
            asking
                .client
                .revoke_candidate_session_tokens(&attempt)
                .await?;
            // The first release opens the reviews its candidates read
            // (`specs/platform/results` "Review policy at the release").
            if let Some((delivery, delivered)) = releasing
                && !delivered.released
            {
                let closed = named.closed.contains(delivery);
                let of = (delivered.examination, delivery, closed);
                opened = releases::open_review_policy(
                    asking.pool,
                    asking.client,
                    asking.organization,
                    of,
                )
                .await?;
            }
            // Solutions as each result is released, to its candidate alone
            // (`specs/platform/results` "Solutions at completion").
            if let Some((_, delivered)) = releasing
                && delivered.solutions_shown == Some(SolutionsShown::AtCompletion)
            {
                asking
                    .client
                    .set_attempt_review_policy(&attempt, ReviewPolicy::ResponsesAndSolutions)
                    .await?;
            }
            let (awaiting, read) = items_awaiting_scores(asking, named, &attempt).await?;
            // An ability before the release, where no response awaits a mark
            // (`specs/platform/cohort-scoring` "Abilities at completion").
            if let Some((delivery, delivered)) = releasing
                && awaiting.is_empty()
            {
                cohort_scoring::write_abilities(
                    asking.client,
                    delivered,
                    delivery,
                    (&attempt, entry.id),
                )
                .await?;
            }
            let breaks = if named.granting_breaks.contains(&attempt) {
                let of = (entry.id, &attempt);
                breaks::read(asking.pool, asking.client, asking.organization, of).await?
            } else {
                Vec::new()
            };
            Ok::<_, TenantError>((awaiting, Some(read), breaks))
        };
        let (awaiting, read, breaks) = match read.await {
            // Erased in the kernel since, by another client: nothing of it is
            // left to mark, and its event must not hold up the later ones.
            Err(TenantError::Kernel(error)) if error.is_refused_with(&ProblemCode::NotFound) => {
                (Vec::new(), None, Vec::new())
            }
            read => read?,
        };
        return Ok(Effect::Completion(Completion {
            entry,
            attempt,
            actor: event.actor,
            occurred_at: event.occurred_at,
            awaiting,
            releases: releasing.is_some(),
            opened,
            read,
            breaks,
        }));
    }
    Ok(revision(asking, named, event).await?)
}

/// The effect of the close of `delivery`, whose solutions released before it
/// are shown from it on.
async fn closing(
    asking: &Asking<'_>,
    named: &Named,
    delivery: DeliveryId,
) -> Result<Effect, TenantError> {
    if let Some(delivered) = named.examinations.get(&delivery)
        && delivered.results_released == ResultsReleased::AtCompletion
        && delivered.released
        && delivered.candidates_read == CandidatesRead::ScoreResponsesAndSolutions
    {
        let policy = releases::review_policy(delivered.candidates_read, true);
        releases::set_review_policy(asking.client, &delivery, policy, ANY_TAG).await?;
    }
    Ok(Effect::Close(delivery))
}

/// The effect of `event`, of the type `result.finalized` or
/// `result.revised`, with what is kept of the result it names.
async fn revision(
    asking: &Asking<'_>,
    named: &Named,
    event: &Event,
) -> Result<Effect, RequestError> {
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
    let read = if named.completed.contains(&attempt) {
        None
    } else {
        match asking.client.get_result_scores(&attempt).await {
            Ok(result) => {
                revised_abilities(asking, named, (&entry, &attempt), &result).await?;
                Some(ReadOutcomes::from(&result))
            }
            Err(error) if error.is_refused_with(&ProblemCode::NotFound) => None,
            Err(error) => return Err(error),
        }
    };
    let revision = Revision {
        entry,
        attempt,
        read,
    };
    Ok(
        if event.event_type == EventType::ResultFinalized.to_string() {
            Effect::Finalization(revision)
        } else {
            Effect::Revision(revision)
        },
    )
}

/// Writes the abilities of the attempt of `entry` whose result is `result`,
/// in an examination whose results are released as each attempt is
/// completed, once the last of its responses to mark is marked, and after
/// each change of its scores since (`specs/platform/cohort-scoring`
/// "Abilities at completion", "Abilities after a changed score"). The
/// revision that an ability itself makes finds the result holding it, and
/// writes none.
async fn revised_abilities<Items>(
    asking: &Asking<'_>,
    named: &Named,
    (entry, attempt): (&Entry, &AttemptId),
    result: &AttemptResult<Items>,
) -> Result<(), RequestError> {
    let Some(delivered) = named.examinations.get(&result.delivery) else {
        return Ok(());
    };
    if delivered.results_released != ResultsReleased::AtCompletion
        || delivered.cohort_scores.is_empty()
    {
        return Ok(());
    }
    if result.status == ResultStatus::PendingExternalScoring {
        let (awaiting, _) = items_awaiting_scores(asking, named, attempt).await?;
        if !awaiting.is_empty() {
            return Ok(());
        }
    }
    cohort_scoring::write_abilities(
        asking.client,
        delivered,
        &result.delivery,
        (attempt, entry.id),
    )
    .await
}

/// The event that a rescoring of the examination of `delivery`, if it is
/// one's, has ended, with the item versions `replacements` in the place of
/// those its test presents.
async fn end_rescoring(
    transaction: &mut PgConnection,
    delivery: &DeliveryId,
    replacements: &[ReplacedItem],
) -> Result<Vec<Recorded>, sqlx::Error> {
    let Some(examination) = examinations::lock_by_delivery(transaction, delivery).await? else {
        return Ok(Vec::new());
    };
    examinations::update_rescored(transaction, examination.id).await?;
    cohort_scoring::make_due(transaction, &[examination.id]).await?;
    let mut event = examination.event(RecordedType::ExaminationRescored);
    event.state["replacements"] = json!(replacements);
    Ok(vec![event])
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

/// An item of a result whose outcomes await their scores.
struct Awaiting {
    /// The item's key, as the result names it.
    key: String,
    /// The item's title.
    title: String,
    /// The item's number in the test, if it has one.
    number: Option<u32>,
    /// The outcomes awaiting their scores.
    outcomes: Vec<String>,
}

/// Each item of the result of `attempt` with outcomes that await their
/// scores, each of which its version declares externally scored, and what
/// is kept of the result.
async fn items_awaiting_scores(
    asking: &Asking<'_>,
    named: &Named,
    attempt: &AttemptId,
) -> Result<(Vec<Awaiting>, ReadOutcomes), RequestError> {
    let client = asking.client;
    let result = client.get_result_scores(attempt).await?;
    let read = ReadOutcomes::from(&result);
    if result.status != ResultStatus::PendingExternalScoring {
        return Ok((Vec::new(), read));
    }
    let mut awaiting = Vec::new();
    for item in &result.items {
        let version = (&item.item, item.scored_version);
        let described = asking
            .descriptions
            .of_item(client, asking.organization, version)
            .await?;
        if described
            .outcomes
            .iter()
            .all(|outcome| outcome.external_scored.is_none())
        {
            continue;
        }
        let read = client.get_item_scores(attempt, &item.key).await?;
        if !read.awaiting_scores.is_empty() {
            let outcomes = read
                .awaiting_scores
                .iter()
                .map(|outcome| outcome.as_str().to_owned())
                .collect();
            awaiting.push(Awaiting {
                key: read.key,
                title: described.title.clone(),
                number: None,
                outcomes,
            });
        }
    }
    if !awaiting.is_empty()
        && let Some(delivered) = named.examinations.get(&result.delivery)
    {
        let test = (&delivered.test, delivered.test_version);
        let numbering = asking
            .numberings
            .of_test(client, asking.descriptions, asking.organization, test)
            .await?;
        for item in &mut awaiting {
            item.number = numbering.get(&item.key);
        }
    }
    Ok((awaiting, read))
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
        .map(|one| (&one.attempt, one.actor, one.occurred_at))
        .collect();
    // An attempt completed before, as one an entry admitted again to start
    // another last started, completes its entry no more.
    let open = entries::update_completed_at(transaction, &ended).await?;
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
    // Released as each attempt is completed (`specs/platform/results`
    // "Release at completion").
    let releasing: Vec<EntryId> = completions
        .iter()
        .filter(|one| one.releases && is_current(one) && completed.contains(&one.entry.id))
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

/// The position up to which the events of the organisation `transaction`
/// acts for have been applied, `None` before the first.
async fn load(transaction: &mut PgConnection) -> Result<Option<EventPosition>, sqlx::Error> {
    let position: Option<String> = sqlx::query_scalar("SELECT position FROM kernel_positions")
        .fetch_optional(transaction)
        .await?;
    Ok(position.map(EventPosition::from))
}

/// Moves the position of `organization` from `from` to `to`, and whether
/// it was at `from`: when another instance has moved it, this one has
/// nothing to apply, and the transaction is to be dropped.
async fn update(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    from: Option<&EventPosition>,
    to: &EventPosition,
) -> Result<bool, sqlx::Error> {
    let moved = match from {
        None => {
            sqlx::query(
                "INSERT INTO kernel_positions (organization_id, position) VALUES ($1, $2)
                 ON CONFLICT (organization_id) DO NOTHING",
            )
            .bind(organization.uuid())
            .bind(to.as_str())
            .execute(transaction)
            .await?
        }
        Some(from) => {
            sqlx::query(
                "UPDATE kernel_positions SET position = $2, advanced_at = now()
                 WHERE organization_id = $1 AND position = $3",
            )
            .bind(organization.uuid())
            .bind(to.as_str())
            .bind(from.as_str())
            .execute(transaction)
            .await?
        }
    };
    Ok(moved.rows_affected() == 1)
}
