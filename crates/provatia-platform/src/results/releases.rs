//! The release of results to candidates: which entries of a closed
//! examination a release takes, what the kernel is asked before the first,
//! after which candidates review their attempts, and which entries the
//! assessment platform releases as work of the kind [`Kind::Releases`]. The
//! module owns no table.

use std::collections::{BTreeSet, HashMap, HashSet};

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

use super::endpoints::published_or_closed;
use super::ranks;
use super::right_answers::{self, RightAnswers};
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, act_once, authorized};
use crate::api::idempotency::IdempotencyKey;
use crate::api::path_id::PathId;
use crate::api::problem::{ApiError, Code, KernelProblems};
use crate::cohort_scoring;
use crate::content::readings;
use crate::database::read_time;
use crate::examinations::endpoints::found;
use crate::examinations::entries::{self, AdmittedAttempt, Entry, EntryQuery, EntryState};
use crate::examinations::{self, CandidatesRead, ExaminationState};
use crate::id::{EntryId, ExaminationId, OrganizationId};
use crate::invigilation::incidents;
use crate::kernel::{REQUESTS_AT_ONCE, Tenant, TenantError, if_held};
use crate::marking;
use crate::notifications::Subject;
use crate::queue::Kind;
use crate::records::event_type::EventType;
use crate::records::{self, Actor, AuditRecord, Event};
use crate::state::ApiState;

/// The entries of an examination that have made an attempt, but those whose
/// every completed attempt has its result cancelled.
#[derive(Debug)]
struct Attempted {
    /// Those whose attempts all have a final result, which a release takes.
    pub(crate) releasable: Vec<Entry>,
    /// The others.
    pub(crate) not_final: Vec<Entry>,
    /// How many attempts of the entries that are not withdrawn are completed
    /// and have a result that is not cancelled.
    results: usize,
    /// How many such results, those of withdrawn entries among them, a
    /// rescoring left whole or with an earlier score.
    not_rescored: usize,
}

/// The entries of the closed examination `examination`, of the organisation
/// `transaction` acts for, that have made an attempt, but those whose every
/// completed attempt has its result cancelled, which no release takes. An
/// entry's results are final once the assessment platform has learnt that
/// each of its attempts completed and each of its responses to mark is
/// settled, a computation has written the examination's cohort scores, if it
/// states any, and no result awaits another outcome of the test; a cancelled
/// result counts as final.
async fn attempted(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<Attempted, sqlx::Error> {
    let mut entries = entries::list(
        transaction,
        &EntryQuery {
            admitted_once: true,
            ..EntryQuery::of(examination)
        },
    )
    .await?;
    let ids: Vec<EntryId> = entries.iter().map(|entry| entry.id).collect();
    let every = entries::list_attempts_of_each(transaction, &ids).await?;
    // A withdrawn entry, as one moved to a make-up examination, is neither
    // released nor named (`specs/platform/results-release` "Release").
    let withdrawn: HashSet<EntryId> = entries
        .extract_if(.., |entry| entry.state == EntryState::Withdrawn)
        .map(|entry| entry.id)
        .collect();
    entries.retain(|entry| {
        let completed = every
            .get(&entry.id)
            .into_iter()
            .flatten()
            .filter(|attempt| attempt.completed);
        !completed.clone().all(AdmittedAttempt::cancelled) || completed.count() == 0
    });
    let (mut results, mut not_rescored) = (0, 0);
    for (entry, attempts) in &every {
        for attempt in attempts {
            if attempt.completed && !attempt.cancelled() {
                results += usize::from(!withdrawn.contains(entry));
                not_rescored += usize::from(attempt.not_rescored);
            }
        }
    }
    let cancelled: BTreeSet<&AttemptId> = every
        .values()
        .flatten()
        .filter(|attempt| attempt.cancelled())
        .map(|attempt| &attempt.id)
        .collect();
    let unsettled: HashSet<EntryId> = marking::list_unsettled(transaction, examination)
        .await?
        .into_iter()
        .filter(|response| !cancelled.contains(&response.attempt))
        .map(|response| response.entry)
        .collect();
    let awaits_cohort_scores = cohort_scoring::load_awaited(transaction, examination).await?;
    let awaiting = entries::list_awaiting_outcomes(transaction, examination).await?;
    let (releasable, not_final) = entries.into_iter().partition(|entry| {
        !awaits_cohort_scores
            && !entry.open_attempt
            && !unsettled.contains(&entry.id)
            && !awaiting.contains(&entry.id)
    });
    Ok(Attempted {
        releasable,
        not_final,
        results,
        not_rescored,
    })
}

/// Has the kernel hold back what a first release of the examination `of`
/// names, of `tenant`, does not release: revokes the candidate session tokens
/// of each of `attempts`, all those of its delivery, and then gives the
/// delivery its review policy as [`open_review_policy`] does, so that a review
/// needs a token issued after the release. An attempt that the kernel no
/// longer holds has none.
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
    let locked = examinations::lock(&mut transaction, examination).await?;
    if let Some(of) = of
        && locked.map(|locked| locked.settings.candidates_read) != opened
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
const MAX_ENTRIES_NAMED: usize = 1000;

/// A request to release results; a request without a body releases those of
/// every entry whose results are final.
#[derive(Debug, Default, ToSchema)]
struct ReleaseResults {
    /// The entries whose results to release, 1 to 1,000; every entry whose
    /// results are final when omitted.
    #[schema(min_items = 1, max_items = 1000, required = false, nullable = false)]
    entries: Option<Vec<EntryId>>,
}

impl ReleaseResults {
    /// The request `members` hold, if the request has a body.
    fn read(members: Option<Members<ApiError>>) -> Result<Self, ApiError> {
        let Some(mut members) = members else {
            return Ok(Self::default());
        };
        let entries = members.optional_list("entries", 1..=MAX_ENTRIES_NAMED, member::identifier);
        members.finish(Some(Self { entries }))
    }

    /// The entries the request releases in `examination`, of the
    /// organisation `transaction` acts for, and those it names none of and
    /// leaves out, whose results are not final; refuses, naming each, an
    /// entry the request names that the examination does not have, or whose
    /// results are not final.
    async fn chosen(
        &self,
        transaction: &mut PgConnection,
        examination: ExaminationId,
    ) -> Result<Attempted, ApiError> {
        let attempted = attempted(transaction, examination).await?;
        let Some(named) = &self.entries else {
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
        Ok(Attempted {
            releasable: named
                .iter()
                .filter_map(|entry| releasable.remove(entry))
                .collect(),
            not_final: Vec::new(),
            results: attempted.results,
            not_rescored: attempted.not_rescored,
        })
    }

    /// What a request answered before did in `examination`, as it stands now.
    async fn released(
        &self,
        transaction: &mut PgConnection,
        examination: ExaminationId,
    ) -> Result<Released, ApiError> {
        let Some(named) = &self.entries else {
            let attempted = attempted(transaction, examination).await?;
            let (released, not_released): (Vec<_>, Vec<_>) = (attempted.releasable.iter())
                .chain(&attempted.not_final)
                .partition(|entry| entry.released_at.is_some());
            return Ok(Released::new(released, not_released));
        };
        let named: HashSet<&EntryId> = named.iter().collect();
        let entries = entries::list(transaction, &EntryQuery::of(examination)).await?;
        let released = entries
            .iter()
            .filter(|entry| entry.released_at.is_some() && named.contains(&entry.id));
        Ok(Released::new(released, []))
    }
}

/// Refuses `named` unless `examination` has each of the entries.
async fn refuse_unknown(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    named: &[EntryId],
) -> Result<(), ApiError> {
    let held: HashSet<EntryId> = entries::list(transaction, &EntryQuery::of(examination))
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
fn faults(named: &[EntryId], fault: impl Fn(&EntryId) -> Option<String>) -> Vec<InvalidField> {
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
    /// Why: `result_not_final`.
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
                    reason: Code::ResultNotFinal,
                })
                .collect(),
        }
    }
}

/// What a release of every entry of an examination would do.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct ReleaseCounts {
    /// The entries whose results are final and not released, which it
    /// releases.
    #[schema(minimum = 0)]
    releasable: usize,
    /// Those entries, so that a release of them releases what was counted
    /// and none that became final since.
    releasable_entries: Vec<EntryId>,
    /// Those of these entries of which an incident is recorded, so that staff
    /// read it before they release the result.
    releasable_with_incidents: Vec<EntryId>,
    /// The entries that have made an attempt and whose results are not final,
    /// which it leaves out.
    #[schema(minimum = 0)]
    not_final: usize,
    /// The entries whose results are released already.
    #[schema(minimum = 0)]
    released: usize,
    /// The results of the examination, one of each completed attempt but those
    /// cancelled and those of withdrawn entries, which its export as QTI
    /// documents holds.
    #[schema(minimum = 0)]
    results: usize,
    /// The results, but those cancelled, that a rescoring left whole or with
    /// an earlier score, which the list of results names with `not_rescored`.
    #[schema(minimum = 0)]
    not_rescored: usize,
    /// The questions of the closed examination answered right least often, the
    /// least first, whose keys staff check before they release the results:
    /// none once every result is released, nor until they are counted, a while
    /// after the close and after each rescoring.
    #[schema(max_items = 3)]
    least_right: Vec<RightAnswers>,
}

#[utoipa::path(
    get,
    path = "/examinations/{examination}/release",
    operation_id = "count_release",
    tag = "results",
    summary = "Count what a release would release",
    description = "How many entries of the examination a release of every entry whose results are final would \
                   release, and which, of which of them an incident is recorded, how many it would leave out, and how many are released already, of those \
                   that have made an attempt; how many results the examination has; in how many of them a \
                   rescoring left the score of an item as it was; and, while a result is not released, the three \
                   questions answered right least often. The answer to a request with `content:read` as well names \
                   each of these and, where it has one right option, that one and the wrong one chosen most, and \
                   is then recorded as `content.read` of the version of the test.",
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
    let attempted = attempted(&mut transaction, examination).await?;
    let unreleased = |entries: &[Entry]| {
        entries
            .iter()
            .filter(|entry| entry.released_at.is_none())
            .count()
    };
    let releasable_entries: Vec<EntryId> = attempted
        .releasable
        .iter()
        .filter(|entry| entry.released_at.is_none())
        .map(|entry| entry.id)
        .collect();
    let with_incidents = incidents::list_entries(&mut transaction, examination).await?;
    let (releasable, not_final) = (releasable_entries.len(), unreleased(&attempted.not_final));
    let mut least_right = Vec::new();
    if releasable + not_final > 0 {
        least_right = right_answers::list_least_right(&mut transaction, examination).await?;
    }
    transaction.commit().await?;
    if !held.contains(&Scope::ContentRead) {
        least_right = least_right
            .into_iter()
            .filter_map(RightAnswers::without_question)
            .collect();
    }
    if least_right.iter().any(RightAnswers::names_key) {
        let (test, version) = found.settings.tested();
        readings::record(&state, &authenticated, Scope::ResultsRead, (&test, version)).await?;
    }
    Ok(Json(ReleaseCounts {
        releasable,
        releasable_with_incidents: releasable_entries
            .iter()
            .filter(|entry| with_incidents.contains(entry))
            .copied()
            .collect(),
        releasable_entries,
        not_final,
        released: attempted.releasable.len() + attempted.not_final.len() - releasable - not_final,
        results: attempted.results,
        not_rescored: attempted.not_rescored,
        least_right,
    }))
}

#[utoipa::path(
    post,
    path = "/examinations/{examination}/release",
    operation_id = "release_results",
    tag = "results",
    summary = "Release the results of an examination",
    description = "Releases the results of the entries of the closed examination that the request names, or, when it \
                   names none, of every entry that is not withdrawn and whose attempts all have a final result: each \
                   is completed, each of its responses to mark settled, and the examination's cohort scores, if it \
                   states any, written. A cancelled result counts as final, and an entry whose every result is \
                   cancelled is neither released nor named. Such a request names each other entry that is not \
                   withdrawn and made an attempt, with `result_not_final`; one that names entries releases all of \
                   them or none. A release is never \
                   withdrawn; an entry released before stays released. The first release ends every candidate \
                   session token of the examination, and lets a released candidate review their attempts when the \
                   examination's `candidates_read` names their responses. A request may send no body.",
    params(("examination" = ExaminationId, Path, description = "The examination, closed"), IdempotencyKey),
    request_body(content = Option<ReleaseResults>, content_type = "application/json"),
    responses(
        (status = 200, description = "What the release did", body = Released),
        (status = 409, description = "The examination is not closed: `examination_not_closed`, or a draft: `examination_not_published`; or an entry the request names has no final result, each named: `result_not_final`; or what its candidates read was changed while the kernel was asked: `examination_changed`"),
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
            json!(request.entries).to_string().as_bytes(),
        ],
    ));
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let by = authenticated.staff_actor();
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
    request.chosen(&mut transaction, examination).await?;
    let first = entries::load_first_release(&mut transaction, examination)
        .await?
        .is_none();
    let attempts = entries::list_attempts(&mut transaction, examination).await?;
    let tenant = state.tenant(organization);
    if first {
        tenant.client_in(&mut transaction).await?;
    }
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
            let locked = examinations::lock(transaction, examination).await?;
            if first && locked.map(|locked| locked.settings.candidates_read) != opened {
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
                (chosen.not_final.iter()).partition(|entry| entry.released_at.is_some());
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
