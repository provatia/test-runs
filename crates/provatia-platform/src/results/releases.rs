//! The release of results to candidates: which entries of a closed
//! examination a release takes, what the kernel is asked before the first,
//! after which candidates review their attempts, and which entries the
//! assessment platform releases as work of the kind [`Kind::Releases`]. The
//! module owns no table.

use std::collections::{HashMap, HashSet};

use axum::Json;
use axum::extract::State;
use futures_util::{StreamExt, TryStreamExt, stream};
use provatia_api::{InvalidField, Members, json_pointer, member};
use provatia_kernel_client::{
    AttemptId, Client, DeliveryId, DeliveryState, ProblemCode, RequestError, ReviewPolicy,
    UpdateDelivery,
};
use serde::Serialize;
use serde_json::json;
use sqlx::PgConnection;
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::corrected_content::{NotTakenOver, list_not_taken_over};
use super::endpoints::published_or_closed;
use super::of_attempt::reads_answers;
use super::ranks::DecidingAttempt;
use super::right_answers::{self, Checked, RightAnswers, UncheckedKeys};
use super::{Standing, ranks};
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, act_once, authorized};
use crate::api::idempotency::IdempotencyKey;
use crate::api::path_id::PathId;
use crate::api::problem::{ApiError, Code, KernelProblems};
use crate::content::readings;
use crate::database::read_time;
use crate::examinations::endpoints::{found, unknown};
use crate::examinations::entries::{self, AdmittedAttempt, Entry, EntryQuery, EntryState};
use crate::examinations::offered_test::soon;
use crate::examinations::{self, CandidatesRead, ExaminationState, ResultsReleased};
use crate::id::{EntryId, ExaminationId, OrganizationId};
use crate::invigilation::incidents;
use crate::kernel::{REQUESTS_AT_ONCE, Tenant, TenantError, if_held};
use crate::notifications::Subject;
use crate::queue::Kind;
use crate::records::event_type::EventType;
use crate::records::{self, Actor, AuditRecord, Event};
use crate::state::ApiState;

/// The entries of an examination that have made an attempt, but those whose
/// every completed attempt has its result cancelled.
#[derive(Debug, Default)]
struct Attempted {
    /// Those whose attempts all have a final result, which a release takes.
    releasable: Vec<Entry>,
    /// The others.
    left_out: Vec<Entry>,
    /// How many attempts of the entries that are not withdrawn are completed
    /// and have a result that is not cancelled.
    results: usize,
    /// How many such results, those of withdrawn entries among them, a
    /// rescoring left whole or with an earlier score.
    not_rescored: usize,
    /// How many of the entries that are not withdrawn are still to be ranked,
    /// in an examination that ranks ([`ranks::is_to_be_ranked`]).
    to_rank: Option<usize>,
}

/// The entries of `examination`, of the organisation `transaction` acts for,
/// or those of them that `named` holds, that have made an attempt, but those
/// whose every completed attempt has its result cancelled, which no release
/// takes, by whether each of their results is final or cancelled
/// ([`Standing::kept`]). A withdrawn entry, as one moved to a make-up
/// examination, is neither released nor named
/// (`specs/platform/results-release` "Release").
///
/// The examination is read here, after its lock where the transaction takes
/// one, by which what holds its results back is as it stands under the lock.
async fn attempted(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    named: Option<&[EntryId]>,
) -> Result<Attempted, sqlx::Error> {
    let mut attempted = Attempted::default();
    let Some(examination) = examinations::load(transaction, examination).await? else {
        return Ok(attempted);
    };
    let query = EntryQuery {
        admitted_once: true,
        entries: named,
        ..EntryQuery::of(examination.id)
    };
    let entries = entries::list(transaction, &query).await?;
    let ids: Vec<EntryId> = entries.iter().map(|entry| entry.id).collect();
    let admitted = entries::list_attempts_of_each(transaction, &ids).await?;
    let ranks_by = (
        DecidingAttempt::of(examination.settings.solutions_shown),
        examination.choosing(),
    );
    attempted.to_rank = examination.settings.rank.as_ref().map(|_| 0);
    for entry in entries {
        let attempts = admitted.get(&entry.id).map_or(&[][..], Vec::as_slice);
        let completed = attempts.iter().filter(|attempt| attempt.completed);
        let (cancelled, results): (Vec<&AdmittedAttempt>, Vec<&AdmittedAttempt>) =
            completed.partition(|attempt| attempt.cancelled());
        let not_rescored = results.iter().filter(|attempt| attempt.not_rescored);
        attempted.not_rescored += not_rescored.count();
        if entry.state == EntryState::Withdrawn {
            continue;
        }
        attempted.results += results.len();
        if let Some(to_rank) = &mut attempted.to_rank {
            let is_final = |attempt: &AdmittedAttempt| {
                Standing::kept(&examination, attempt) == Standing::Final
            };
            *to_rank += usize::from(ranks::is_to_be_ranked(attempts, is_final, ranks_by));
        }
        if results.is_empty() && !cancelled.is_empty() {
            continue;
        }
        let is_final = attempts.iter().all(|attempt| {
            let standing = Standing::kept(&examination, attempt);
            matches!(standing, Standing::Final | Standing::Cancelled)
        });
        if is_final {
            attempted.releasable.push(entry);
        } else {
            attempted.left_out.push(entry);
        }
    }
    Ok(attempted)
}

/// Has the kernel hold back what a first release of the examination `of`
/// names, of `tenant`, does not release: revokes the candidate session tokens
/// of each of `attempts`, those whose completion the follower of its events has
/// yet to apply, which revokes them first, and then gives the delivery its
/// review policy as [`open_review_policy`] does, so that a review needs a token
/// issued after the release. An attempt that the kernel no longer holds has
/// none.
///
/// # Errors
///
/// Returns the database's error, the kernel's refusal, or the failure of a
/// request to it. Asked again, the kernel does what it did not do.
async fn open_reviews(
    tenant: &Tenant,
    of: (ExaminationId, &DeliveryId),
    attempts: Vec<AttemptId>,
) -> Result<Option<CandidatesRead>, TenantError> {
    let client = tenant.client().await?;
    stream::iter(attempts)
        .map(async |attempt| if_held(client.revoke_candidate_session_tokens(&attempt).await))
        .buffer_unordered(REQUESTS_AT_ONCE)
        .try_for_each(async |_| Ok(()))
        .await?;
    open_review_policy(tenant, of).await
}

/// Has the kernel give `delivery`, that of `examination` of `tenant`, the
/// review policy of what its candidates read, before its first release, and
/// returns what they read; `None` when the examination is gone.
///
/// What they read may change while the kernel is asked, and another release
/// may give the policy of the new choice before this request arrives. The
/// request changes the delivery only as it was before the examination was
/// read, so that one that arrives after the other, its answer lost, changes
/// nothing. A release commits only while its candidates still read what this
/// returned, under a lock of the examination, and calls this again when they
/// do not: the policy it gave may be the last the kernel took. The kernel says
/// whether the delivery is closed, since the examination is recorded as closed
/// only later. A delivery deleted since has no attempt left to review.
///
/// # Errors
///
/// Returns the database's error, the kernel's refusal, or the failure of a
/// request to it.
pub(crate) async fn open_review_policy(
    tenant: &Tenant,
    (examination, delivery): (ExaminationId, &DeliveryId),
) -> Result<Option<CandidatesRead>, TenantError> {
    let client = tenant.client().await?;
    loop {
        let held = if_held(client.get_tagged_delivery(delivery).await)?;
        let found = tenant
            .read(async |transaction| examinations::load(transaction, examination).await)
            .await?;
        let Some(found) = found else {
            return Ok(None);
        };
        let read = found.settings.candidates_read;
        let Some(held) = held else {
            return Ok(Some(read));
        };
        let policy = review_policy(read, held.value.state == DeliveryState::Closed);
        match if_held(set_review_policy(client, delivery, policy, &held.tag).await) {
            Ok(_) => return Ok(Some(read)),
            // Changed since, as by another release.
            Err(error) if error.is_refused_with(&ProblemCode::PreconditionFailed) => {}
            Err(error) => return Err(error.into()),
        }
    }
}

/// The review policy of the delivery of an examination whose candidates read
/// `candidates_read`, once it has released a result: the solutions only once
/// it is `closed`, so that no candidate still answering learns them from one
/// who has finished (`specs/platform/results-release` "Solutions after the
/// close").
const fn review_policy(candidates_read: CandidatesRead, closed: bool) -> ReviewPolicy {
    match candidates_read {
        CandidatesRead::Nothing | CandidatesRead::Score => ReviewPolicy::None,
        CandidatesRead::ScoreResponsesAndSolutions if closed => ReviewPolicy::ResponsesAndSolutions,
        CandidatesRead::ScoreAndResponses | CandidatesRead::ScoreResponsesAndSolutions => {
            ReviewPolicy::Responses
        }
    }
}

/// Gives `delivery`, as it was at the tag `if_match`, the review policy `policy`.
async fn set_review_policy(
    client: &Client,
    delivery: &DeliveryId,
    policy: ReviewPolicy,
    if_match: &str,
) -> Result<(), RequestError> {
    let update = UpdateDelivery {
        review_policy: Some(policy),
        ..UpdateDelivery::default()
    };
    client
        .update_delivery(delivery, &update, if_match)
        .await
        .map(drop)
}

/// Releases the entries of `tenant` that await it of the assessment platform:
/// of an examination whose results are released as each attempt is completed,
/// those that were withdrawn then and are no longer, and of one whose
/// candidates may cancel a result, those not chosen by its close.
///
/// # Errors
///
/// As [`Tenant::each`].
pub async fn release_due(tenant: &Tenant) -> Result<(), TenantError> {
    let awaiting = tenant.read(examinations::list_awaiting_release).await?;
    tenant
        .each(
            Kind::Releases,
            awaiting,
            ToString::to_string,
            release_awaiting,
        )
        .await
}

/// Releases the entries of `examination` that await it, once the kernel has
/// given its delivery the review policy of a first release. A change of what
/// its candidates read meanwhile leaves them to the next run.
async fn release_awaiting(tenant: &Tenant, examination: &ExaminationId) -> Result<(), TenantError> {
    let (organization, examination) = (tenant.organization, *examination);
    let mut transaction = tenant.begin().await?;
    let first = entries::load_first_release(&mut transaction, examination)
        .await?
        .is_none();
    let found = examinations::load(&mut transaction, examination).await?;
    transaction.commit().await?;
    let Some(found) = found else {
        return Ok(());
    };
    let of = found
        .delivery
        .as_ref()
        .filter(|_| first)
        .map(|delivery| (examination, delivery));
    let opened = match of {
        Some(of) => open_review_policy(tenant, of).await?,
        None => None,
    };
    let mut transaction = tenant.begin().await?;
    let Some(locked) = examinations::lock(&mut transaction, examination).await? else {
        return Ok(());
    };
    if let Some(of) = of
        && Some(locked.settings.candidates_read) != opened
    {
        transaction.commit().await?;
        open_review_policy(tenant, of).await?;
        return Ok(());
    }
    let awaiting = entries::list_unreleased(&mut transaction, examination).await?;
    let released = entries::update_released(&mut transaction, &awaiting, None).await?;
    write(&mut transaction, organization, examination, &released).await?;
    ranks::update_due(&mut transaction, examination).await?;
    transaction.commit().await?;
    let released = released.into_iter().map(Subject::Entry).collect();
    tenant.database.notify_committed(released);
    Ok(())
}

/// When [`release_due`] is due for the organisation `transaction` acts for:
/// now, while an entry awaits it.
pub(crate) async fn load_due(
    transaction: &mut PgConnection,
) -> Result<Option<OffsetDateTime>, sqlx::Error> {
    if examinations::load_any_awaiting_release(&mut *transaction).await? {
        read_time(transaction).await.map(Some)
    } else {
        Ok(None)
    }
}

/// Records that the assessment platform released `released`, entries of
/// `examination`, of `organization`.
pub(super) async fn write(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    examination: ExaminationId,
    released: &[EntryId],
) -> Result<(), sqlx::Error> {
    if released.is_empty() {
        return Ok(());
    }
    let event = Event {
        kind: EventType::ResultsReleased,
        resource: examination.to_string(),
        state: json!({ "entries": released }),
    };
    records::write(
        transaction,
        organization,
        Actor::AssessmentPlatform,
        &[],
        &[event],
    )
    .await
}

/// The entries one request names at most.
pub(super) const MAX_ENTRIES_NAMED: usize = 1000;

/// A request to release results; a request without a body releases those of
/// every entry whose results are final and not held back.
#[derive(Debug, Default, ToSchema)]
struct ReleaseResults {
    /// The entries whose results to release, 1 to 1,000, those held back among
    /// them; when omitted, every entry whose results are final and not held
    /// back.
    #[schema(min_items = 1, max_items = 1000, required = false, nullable = false)]
    entries: Option<Vec<EntryId>>,
    /// Whether to release none of `entries` where staff hold one of them back,
    /// as a client asks that read none of them as held back; false when
    /// omitted. A release that names no entries leaves those held back out
    /// either way.
    #[schema(required = false, nullable = false)]
    unless_held: Option<bool>,
}

impl ReleaseResults {
    /// The request `members` hold, if the request has a body.
    fn read(members: Option<Members<ApiError>>) -> Result<Self, ApiError> {
        let Some(mut members) = members else {
            return Ok(Self::default());
        };
        let entries = members.optional_list("entries", 1..=MAX_ENTRIES_NAMED, member::identifier);
        let unless_held = members.optional("unless_held", member::boolean);
        members.finish(Some(Self {
            entries,
            unless_held,
        }))
    }

    /// The entries the request releases in `examination`, of the
    /// organisation `transaction` acts for, and those it names none of and
    /// leaves out, whose results are not final or are held back; refuses,
    /// naming each, an entry the request names that the examination does not
    /// have, whose results are not final, or, where it asks for that, whose
    /// results are held back.
    async fn chosen(
        &self,
        transaction: &mut PgConnection,
        examination: ExaminationId,
    ) -> Result<Attempted, ApiError> {
        let named = self.entries.as_deref();
        let mut attempted = attempted(transaction, examination, named).await?;
        let Some(named) = named else {
            let held = attempted.releasable.extract_if(.., |entry| entry.is_held());
            attempted.left_out.extend(held);
            return Ok(attempted);
        };
        refuse_unknown(transaction, examination, named).await?;
        let mut releasable: HashMap<EntryId, Entry> = attempted
            .releasable
            .into_iter()
            .map(|entry| (entry.id, entry))
            .collect();
        let not_final = faults(named, |entry| {
            (!releasable.contains_key(entry)).then(|| {
                format!("the entry {entry} has no final result, or none that is not cancelled")
            })
        });
        if !not_final.is_empty() {
            return Err(ApiError::new(
                Code::ResultNotFinal,
                "an entry the request names has no final result, so none is released",
            )
            .with_errors(not_final.into_iter().map(Into::into)));
        }
        let held = faults(named, |entry| {
            let is_held = releasable.get(entry).is_some_and(Entry::is_held);
            (self.unless_held == Some(true) && is_held)
                .then(|| format!("the results of the entry {entry} are held back"))
        });
        if !held.is_empty() {
            return Err(ApiError::new(
                Code::ResultHeld,
                "the results of an entry the request names are held back, so none is released",
            )
            .with_errors(held.into_iter().map(Into::into)));
        }
        Ok(Attempted {
            releasable: named
                .iter()
                .filter_map(|entry| releasable.remove(entry))
                .collect(),
            left_out: Vec::new(),
            results: attempted.results,
            not_rescored: attempted.not_rescored,
            to_rank: attempted.to_rank,
        })
    }

    /// What a request answered before did in `examination`, as it stands now.
    async fn released(
        &self,
        transaction: &mut PgConnection,
        examination: ExaminationId,
    ) -> Result<Released, ApiError> {
        let Some(named) = &self.entries else {
            let attempted = attempted(transaction, examination, None).await?;
            let (released, not_released): (Vec<_>, Vec<_>) = (attempted.releasable.iter())
                .chain(&attempted.left_out)
                .partition(|entry| entry.released_at.is_some());
            return Ok(Released::new(released, not_released));
        };
        let entries = list_named(transaction, examination, named).await?;
        let released = entries.iter().filter(|entry| entry.released_at.is_some());
        Ok(Released::new(released, []))
    }
}

/// Those of the entries `named` that `examination` has.
pub(super) async fn list_named(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    named: &[EntryId],
) -> Result<Vec<Entry>, sqlx::Error> {
    let query = EntryQuery {
        entries: Some(named),
        ..EntryQuery::of(examination)
    };
    entries::list(transaction, &query).await
}

/// Refuses `named` unless `examination` has each of the entries.
pub(super) async fn refuse_unknown(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    named: &[EntryId],
) -> Result<(), ApiError> {
    let held: HashSet<EntryId> = list_named(transaction, examination, named)
        .await?
        .into_iter()
        .map(|entry| entry.id)
        .collect();
    let unknown = faults(named, |entry| {
        (!held.contains(entry)).then(|| format!("the examination has no entry {entry}"))
    });
    if unknown.is_empty() {
        Ok(())
    } else {
        Err(provatia_api::RequestError::Invalid(unknown).into())
    }
}

/// Each of the entries `named` in which `fault` finds one, by its position.
pub(super) fn faults(
    named: &[EntryId],
    fault: impl Fn(&EntryId) -> Option<String>,
) -> Vec<InvalidField> {
    named
        .iter()
        .enumerate()
        .filter_map(|(position, entry)| {
            let field = json_pointer(&["entries", &position.to_string()]);
            Some(InvalidField::new(field, fault(entry)?))
        })
        .collect()
}

/// An entry a release did not release, and why.
#[derive(Debug, Serialize, ToSchema)]
struct NotReleased {
    /// The entry.
    entry: EntryId,
    /// Why: `result_not_final`, or `result_held` where staff hold it back.
    reason: Code,
}

/// What a release did.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct Released {
    /// The entries whose results are released, those released before
    /// included; of those the request names, when it names any.
    released: Vec<EntryId>,
    /// Each entry that made an attempt and was not released, and why; none
    /// when the request names entries.
    not_released: Vec<NotReleased>,
}

impl Released {
    /// The release of the results of `released`, which leaves out
    /// `not_released`.
    fn new<'e>(
        released: impl IntoIterator<Item = &'e Entry>,
        not_released: impl IntoIterator<Item = &'e Entry>,
    ) -> Self {
        Self {
            released: released.into_iter().map(|entry| entry.id).collect(),
            not_released: not_released
                .into_iter()
                .map(|entry| NotReleased {
                    entry: entry.id,
                    reason: if entry.is_held() {
                        Code::ResultHeld
                    } else {
                        Code::ResultNotFinal
                    },
                })
                .collect(),
        }
    }
}

/// What a release of every entry of an examination would do.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct ReleaseCounts {
    /// The entries whose results are final and neither released nor held back,
    /// which it releases.
    #[schema(minimum = 0)]
    releasable: usize,
    /// Those entries, so that a release of them releases what was counted
    /// and none that became final since.
    releasable_entries: Vec<EntryId>,
    /// Those of these entries, and of `held_entries`, of which an incident is
    /// recorded, so that staff read it before they release the result.
    releasable_with_incidents: Vec<EntryId>,
    /// The entries that have made an attempt and whose results are neither
    /// final nor held back, which it leaves out: all while the examination is
    /// rescored.
    #[schema(minimum = 0)]
    not_final: usize,
    /// The entries whose results staff hold back, final or not, which it leaves
    /// out too.
    #[schema(minimum = 0)]
    held: usize,
    /// Those of them whose results are final, which a release that names them
    /// takes.
    held_entries: Vec<EntryId>,
    /// The entries whose results are released already.
    #[schema(minimum = 0)]
    released: usize,
    /// The entries that are still to be ranked, released or not, in an
    /// examination that ranks: until it is 0, no rank that a release gives is
    /// final.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false, minimum = 0)]
    to_rank: Option<usize>,
    /// The results of the examination, one of each completed attempt but those
    /// cancelled and those of withdrawn entries.
    #[schema(minimum = 0)]
    results: usize,
    /// The results, but those cancelled, that a rescoring left whole or with
    /// an earlier score, which the list of results names with `not_rescored`:
    /// those of withdrawn entries count here.
    #[schema(minimum = 0)]
    not_rescored: usize,
    /// The questions whose keys staff check. While staff have a result to
    /// release, they are three, or as many as are in doubt: first each whose key
    /// the answers put in doubt, then those whose wrong option chosen most lies
    /// furthest above the right one, then those answered right least often.
    /// Otherwise they are those in doubt. None that staff said is right
    /// (`POST /v1/examinations/{examination}/key-confirmation`), nor any until
    /// the answers are counted: a while after the close and after each
    /// rescoring, and, while the examination is open and releases results at
    /// completion or lets candidates cancel theirs, a day after an attempt
    /// ended.
    keys_to_check: Vec<RightAnswers>,
    /// How many of its questions were not checked, by reason, those that were
    /// annulled left out.
    keys_unchecked: Vec<UncheckedKeys>,
    /// Whether the answers have been counted, without which neither list says
    /// anything of a key.
    keys_counted: bool,
    /// Whether, of at least 10 questions with one right option whose keys were
    /// checked, a wrong option was chosen more often than the right one in more
    /// than three quarters, as where the key is another paper's.
    wrong_options_lead: bool,
    /// What was corrected since the closed examination, or annulled in another
    /// one, and is not in force in this one, while staff have a result to
    /// release: each item annulled, and then the 100 others stored last, as
    /// `GET /v1/examinations/{examination}/corrected-content` lists them,
    /// without an item of which nothing is another that a candidate reads or
    /// that scores. Absent where nothing is to be released, and where the
    /// kernel does not say so within 1 second.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    corrected_content: Option<Vec<NotTakenOver>>,
}

#[utoipa::path(
    get,
    path = "/examinations/{examination}/release",
    operation_id = "count_release",
    tag = "results",
    summary = "Count what a release would release",
    description = "How many entries of the examination a release of every entry whose results are final would \
                   release, and which, of which of them an incident is recorded, how many it would leave out, how \
                   many of them since staff hold them back, and how many are released already, of those that have \
                   made an attempt; in an examination that ranks, how many are still to be ranked; how many results \
                   the examination has; in how many of them a rescoring left the score of an item as it was; the \
                   questions whose keys are to be checked; and, before a release, what was corrected since the \
                   examination, or annulled in another, and is not in force in it. The answer to a request with \
                   `content:read` as well names each of these, and that to one with `results:release` the questions \
                   to check and those annulled once the examination is closed. A question with one right option is \
                   named with that one and the wrong one chosen most, which is then recorded as `content.read` of the \
                   version of the test.",
    params(("examination" = ExaminationId, Path, description = "The examination")),
    responses(
        (status = 200, description = "The counts", body = ReleaseCounts),
    ),
    security(("staff_session" = ["results:read"]), ("platform_credential" = ["results:read"])),
)]
pub(crate) async fn count(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    PathId(examination): PathId<ExaminationId>,
) -> Result<Json<ReleaseCounts>, ApiError> {
    let (mut transaction, held) = authorized(
        state.pool(),
        authenticated.organization(),
        authenticated.actor(),
        Scope::ResultsRead,
    )
    .await?;
    let found = found(&mut transaction, examination).await?;
    let attempted = attempted(&mut transaction, examination, None).await?;
    let unreleased = |entries: &[Entry], held: bool| -> Vec<EntryId> {
        entries
            .iter()
            .filter(|entry| entry.released_at.is_none() && entry.is_held() == held)
            .map(|entry| entry.id)
            .collect()
    };
    let releasable_entries = unreleased(&attempted.releasable, false);
    let held_entries = unreleased(&attempted.releasable, true);
    let with_incidents = incidents::list_entries(&mut transaction, examination).await?;
    let (releasable, not_final) = (
        releasable_entries.len(),
        unreleased(&attempted.left_out, false).len(),
    );
    let held_back = held_entries.len() + unreleased(&attempted.left_out, true).len();
    let awaits_release =
        found.state == ExaminationState::Closed && releasable + not_final + held_back > 0;
    let by_staff = found.settings.results_released == ResultsReleased::ByStaff;
    let Checked {
        to_check: mut keys_to_check,
        unchecked: keys_unchecked,
        is_counted: keys_counted,
        wrong_options_lead,
    } = right_answers::load_checked(&mut transaction, examination, by_staff && awaits_release)
        .await?;
    transaction.commit().await?;
    let mut corrected_content = None;
    if awaits_release || keys_to_check.iter().any(RightAnswers::is_key_doubted) {
        let (reading, offered) = (state.clone(), found.clone());
        let organization = authenticated.organization();
        let read =
            Box::pin(async move { list_not_taken_over(&reading, organization, &offered).await });
        // The counts are read whatever becomes of the kernel.
        corrected_content = soon(&state, read).await;
        for counted in &mut keys_to_check {
            counted.note_corrected(corrected_content.as_deref().unwrap_or_default());
        }
    }
    corrected_content = corrected_content.filter(|_| awaits_release);
    let reads_answers = reads_answers(&held, &found);
    if !held.contains(&Scope::ContentRead) {
        corrected_content = corrected_content.map(|listed| {
            listed
                .into_iter()
                .map(|content| content.without_content(reads_answers))
                .collect()
        });
    }
    if !reads_answers {
        keys_to_check = keys_to_check
            .into_iter()
            .filter_map(RightAnswers::without_question)
            .collect();
    }
    if keys_to_check.iter().any(RightAnswers::names_key) {
        let (test, version) = found.settings.tested();
        readings::record(&state, &authenticated, Scope::ResultsRead, (&test, version)).await?;
    }
    Ok(Json(ReleaseCounts {
        releasable,
        releasable_with_incidents: releasable_entries
            .iter()
            .chain(&held_entries)
            .filter(|entry| with_incidents.contains(entry))
            .copied()
            .collect(),
        releasable_entries,
        not_final,
        held: held_back,
        held_entries,
        released: attempted.releasable.len() + attempted.left_out.len()
            - releasable
            - not_final
            - held_back,
        to_rank: attempted.to_rank,
        results: attempted.results,
        not_rescored: attempted.not_rescored,
        keys_to_check,
        keys_unchecked,
        keys_counted,
        wrong_options_lead,
        corrected_content,
    }))
}

#[utoipa::path(
    post,
    path = "/examinations/{examination}/release",
    operation_id = "release_results",
    tag = "results",
    summary = "Release the results of an examination",
    description = "Releases the results of the entries of the closed examination that the request names, or, when it \
                   names none, of every entry that is neither withdrawn nor held back and whose attempts all have a \
                   final result: each is completed, each of its responses to mark settled, no rescoring of the \
                   examination goes on, and its cohort scores, if it states any, are written. A cancelled result \
                   counts as final, and an entry whose every result is cancelled is neither released nor named. Such \
                   a request names each other entry that is not withdrawn and made an attempt, with \
                   `result_not_final`, or with `result_held` where staff hold it back; one that names entries \
                   releases all of them, those held back too, or none. A release is never withdrawn; an entry \
                   released before stays released. The first release ends every candidate session token of the \
                   examination, and lets a released candidate review their attempts when the examination's \
                   `candidates_read` names their responses. A request may send no body.",
    params(("examination" = ExaminationId, Path, description = "The examination, closed"), IdempotencyKey),
    request_body(content = Option<ReleaseResults>, content_type = "application/json"),
    responses(
        (status = 200, description = "What the release did", body = Released),
        (status = 409, description = "The examination is not closed: `examination_not_closed`, or a draft: `examination_not_published`; or an entry the request names has no final result, each named: `result_not_final`, or is held back where the request asks to release none then, each named: `result_held`; or what its candidates read was changed while the kernel was asked: `examination_changed`"),
        (status = 422, description = "The body is invalid, or names an entry the examination does not have: `invalid_request`"),
        KernelProblems,
    ),
    security(("staff_session" = ["results:release"]), ("platform_credential" = ["results:release"])),
)]
pub(crate) async fn release(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    key: IdempotencyKey,
    PathId(examination): PathId<ExaminationId>,
    members: Result<Option<Members<ApiError>>, ApiError>,
) -> Result<Json<Released>, ApiError> {
    let request = ReleaseResults::read(members?)?;
    let once = key.of(provatia_api::fingerprint(
        "release results",
        &[
            examination.uuid().as_bytes(),
            json!([request.entries, request.unless_held])
                .to_string()
                .as_bytes(),
        ],
    ));
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let by = authenticated.staff_actor();
    let answered_before = once.earlier(state.pool(), organization).await?.is_some();
    let (mut transaction, found, delivery) = published_or_closed(
        &state,
        organization,
        actor,
        (examination, Scope::ResultsRelease),
    )
    .await?;
    if found.state != ExaminationState::Closed {
        return Err(ApiError::new(
            Code::ExaminationNotClosed,
            format!("the examination {examination} is not closed"),
        ));
    }
    let first = if answered_before {
        false
    } else {
        request.chosen(&mut transaction, examination).await?;
        let released = entries::load_first_release(&mut transaction, examination).await?;
        released.is_none()
    };
    let tenant = state.tenant(organization);
    let attempts = if first {
        tenant.client_in(&mut transaction).await?;
        entries::list_unfollowed_attempts(&mut transaction, examination).await?
    } else {
        Vec::new()
    };
    transaction.commit().await?;
    let of = (examination, &delivery);
    let opened = if first {
        open_reviews(&tenant, of, attempts).await?
    } else {
        None
    };
    let mut read_differently = false;
    let answered = act_once(
        &state.database,
        organization,
        actor,
        Access::Scope(Scope::ResultsRelease),
        &once,
        examination.to_string(),
        async |transaction| {
            // A change of what candidates read, refused once results are
            // released, is made before the release or after it.
            let locked = examinations::lock(transaction, examination)
                .await?
                .ok_or_else(|| unknown(examination))?;
            if first && Some(locked.settings.candidates_read) != opened {
                read_differently = true;
                return Err(ApiError::new(
                    Code::ExaminationChanged,
                    format!(
                        "what the candidates of the examination {examination} read was changed \
                         while its release waited for the kernel, so no result is released"
                    ),
                ));
            }
            let chosen = request.chosen(transaction, examination).await?;
            let releasable: Vec<EntryId> = chosen.releasable.iter().map(|entry| entry.id).collect();
            let newly = entries::update_released(transaction, &releasable, Some(by)).await?;
            // One released before its attempt completed or its mark was given
            // stays released.
            let (earlier, not_released): (Vec<_>, Vec<_>) =
                (chosen.left_out.iter()).partition(|entry| entry.released_at.is_some());
            let released = chosen.releasable.iter().chain(earlier);
            let released = Json(Released::new(released, not_released));
            if newly.is_empty() {
                return Ok(Changed::unchanged(released));
            }
            ranks::update_due(transaction, examination).await?;
            let record = AuditRecord::new("results.release", &examination);
            let event = Event {
                kind: EventType::ResultsReleased,
                resource: examination.to_string(),
                state: json!({ "entries": newly }),
            };
            Ok(Changed::new(released, record, vec![event]))
        },
        async |transaction| request.released(transaction, examination).await.map(Json),
    )
    .await;
    if read_differently {
        open_review_policy(&tenant, of).await?;
    }
    answered
}
