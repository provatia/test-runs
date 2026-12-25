//! The release of results to candidates: which entries of a closed
//! examination a release takes, and what the kernel is asked before the
//! first, after which candidates review their attempts. The module owns no
//! table.

use std::collections::{BTreeSet, HashMap, HashSet};

use axum::Json;
use axum::extract::State;
use futures_util::{StreamExt, TryStreamExt, stream};
use provatia_api::{InvalidField, Members, json_pointer, member};
use provatia_kernel_client::{
    AttemptId, Client, DeliveryId, ProblemCode, RequestError, ReviewPolicy, UpdateDelivery,
};
use serde::Serialize;
use serde_json::json;
use sqlx::{PgConnection, PgPool};
use utoipa::ToSchema;

use super::endpoints::published_or_closed;
use super::ranks;
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, act_once, authorized};
use crate::api::idempotency::IdempotencyKey;
use crate::api::kernel;
use crate::api::path_id::PathId;
use crate::api::problem::{
    ApiError, Code, KernelProblems, Problem, ResultsReadProblems, ResultsReleaseChangeProblems,
    ServiceProblems,
};
use crate::cohort_scoring;
use crate::database::organization_transaction;
use crate::examinations::endpoints::found;
use crate::examinations::entries::{self, AdmittedAttempt, Entry, EntryQuery, EntryState};
use crate::examinations::{self, CandidatesRead, ExaminationState};
use crate::id::{EntryId, ExaminationId, OrganizationId};
use crate::kernel::REQUESTS_AT_ONCE;
use crate::kernel::TenantError;
use crate::marking;
use crate::records::event_type::EventType;
use crate::records::{AuditRecord, Event};
use crate::state::ApiState;

/// The entries of an examination that have made an attempt, but those whose
/// every completed attempt has its result cancelled.
#[derive(Debug)]
pub(crate) struct Attempted {
    /// Those whose attempts all have a final result, which a release takes.
    pub(crate) releasable: Vec<Entry>,
    /// The others.
    pub(crate) not_final: Vec<Entry>,
    /// How many attempts of the entries that are not withdrawn are completed
    /// and have a result that is not cancelled.
    results: usize,
    /// How many such results, those of withdrawn entries among them, have an
    /// item that was not rescored.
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
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn attempted(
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
    let every = entries::list_attempts_of_examination(transaction, examination).await?;
    // A withdrawn entry, as one moved to a make-up examination, is neither
    // released nor named (`specs/platform/results` "Release").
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

/// Has the kernel, through `client`, hold back what a first release of the
/// examination `of` names, of `organization`, does not release: revokes the
/// candidate session tokens of each of `attempts`, all those of its delivery,
/// and then gives the delivery its review policy as [`open_review_policy`]
/// does, so that a review needs a token issued after the release.
///
/// # Errors
///
/// Returns the database's error, the kernel's refusal, or the failure of a
/// request to it. Asked again, the kernel does what it did not do.
async fn open_reviews(
    pool: &PgPool,
    client: &Client,
    organization: OrganizationId,
    of: (ExaminationId, &DeliveryId, bool),
    attempts: Vec<AttemptId>,
) -> Result<Option<CandidatesRead>, TenantError> {
    stream::iter(attempts)
        .map(async |attempt| client.revoke_candidate_session_tokens(&attempt).await)
        .buffer_unordered(REQUESTS_AT_ONCE)
        .try_collect::<()>()
        .await?;
    open_review_policy(pool, client, organization, of).await
}

/// Has the kernel, through `client`, give `delivery`, that of `examination`
/// of `organization`, the review policy of what its candidates read, before
/// its first release, and returns what they read; `None` when the
/// examination is gone.
///
/// What they read may change while the kernel is asked, and another release
/// may give the policy of the new choice before this request arrives. The
/// request changes the delivery only as it was before the examination was
/// read, so that one that arrives after the other, its answer lost, changes
/// nothing. A release commits only while its candidates still read what this
/// returned, under a lock of the examination, and calls this again when they
/// do not: the policy it gave may be the last the kernel took. `closed` says
/// that the delivery is closed, though the examination may not be recorded
/// as closed yet.
///
/// # Errors
///
/// Returns the database's error, the kernel's refusal, or the failure of a
/// request to it.
pub(crate) async fn open_review_policy(
    pool: &PgPool,
    client: &Client,
    organization: OrganizationId,
    (examination, delivery, closed): (ExaminationId, &DeliveryId, bool),
) -> Result<Option<CandidatesRead>, TenantError> {
    loop {
        let tag = client.get_tagged_delivery(delivery).await?.tag;
        let mut transaction = organization_transaction(pool, organization).await?;
        let found = examinations::load(&mut transaction, examination).await?;
        transaction.commit().await?;
        let Some(found) = found else {
            return Ok(None);
        };
        let closed = closed || found.state == ExaminationState::Closed;
        let policy = review_policy(found.candidates_read, closed);
        match set_review_policy(client, delivery, policy, &tag).await {
            Ok(()) => return Ok(Some(found.candidates_read)),
            // Changed since, as by another release.
            Err(error) if error.is_refused_with(&ProblemCode::PreconditionFailed) => {}
            Err(error) => return Err(error.into()),
        }
    }
}

/// The review policy of the delivery of an examination whose candidates
/// read `candidates_read`, once it has released a result: the solutions
/// only once it is `closed`, so that no candidate still answering learns
/// them from one who has finished (`specs/platform/results` "Solutions after
/// the close").
#[must_use]
pub(crate) const fn review_policy(candidates_read: CandidatesRead, closed: bool) -> ReviewPolicy {
    match candidates_read {
        CandidatesRead::Nothing | CandidatesRead::Score => ReviewPolicy::None,
        CandidatesRead::ScoreResponsesAndSolutions if closed => ReviewPolicy::ResponsesAndSolutions,
        CandidatesRead::ScoreAndResponses | CandidatesRead::ScoreResponsesAndSolutions => {
            ReviewPolicy::Responses
        }
    }
}

/// Gives `delivery`, as it was at the tag `if_match`, or whatever it is with
/// [`ANY_TAG`](provatia_kernel_client::ANY_TAG), the review policy `policy`.
///
/// # Errors
///
/// Returns the kernel's refusal, or the failure of the request.
pub(crate) async fn set_review_policy(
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

/// The entries one request names at most.
const MAX_ENTRIES_NAMED: usize = 1000;

/// A request to release results; a request without a body releases those of
/// every entry whose results are final.
#[derive(Debug, Default, ToSchema)]
pub(crate) struct ReleaseResults {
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
pub(crate) struct NotReleased {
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
    /// The results, but those cancelled, with an item that kept its score in a
    /// rescoring that could not score it again, which the list of results
    /// names with `not_rescored`.
    #[schema(minimum = 0)]
    not_rescored: usize,
}

#[utoipa::path(
    get,
    path = "/examinations/{examination}/release",
    operation_id = "count_release",
    tag = "results",
    summary = "Count what a release would release",
    description = "How many entries of the examination a release of every entry whose results are final would \
                   release, and which, how many it would leave out, and how many are released already, of those \
                   that have made an attempt; how many results the examination has; and in how many of them a \
                   rescoring left the score of an item as it was.",
    params(("examination" = ExaminationId, Path, description = "The examination")),
    responses(
        (status = 200, description = "The counts", body = ReleaseCounts),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        ResultsReadProblems,
        (status = 404, description = "No examination of the organisation has the identifier, or it names another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        ServiceProblems,
    ),
    security(("staff_session" = ["results:read"]), ("platform_credential" = ["results:read"])),
)]
pub(crate) async fn count(
    State(pool): State<PgPool>,
    authenticated: Authenticated,
    PathId(examination): PathId<ExaminationId>,
) -> Result<Json<ReleaseCounts>, ApiError> {
    let (mut transaction, _) = authorized(
        &pool,
        authenticated.organization(),
        authenticated.actor(),
        Scope::ResultsRead,
    )
    .await?;
    found(&mut transaction, examination).await?;
    let attempted = attempted(&mut transaction, examination).await?;
    transaction.commit().await?;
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
    let (releasable, not_final) = (releasable_entries.len(), unreleased(&attempted.not_final));
    Ok(Json(ReleaseCounts {
        releasable,
        releasable_entries,
        not_final,
        released: attempted.releasable.len() + attempted.not_final.len() - releasable - not_final,
        results: attempted.results,
        not_rescored: attempted.not_rescored,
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
        (status = 400, description = "The path or the body cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        ResultsReleaseChangeProblems,
        (status = 404, description = "No examination of the organisation has the identifier, or it names another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The examination is not closed: `examination_not_closed`, or a draft: `examination_not_published`; or an entry the request names has no final result, each named: `result_not_final`; or what its candidates read was changed while the kernel was asked: `examination_changed`", body = Problem, content_type = "application/problem+json"),
        (status = 413, description = "The body is longer than the endpoint accepts: `body_too_large`", body = Problem, content_type = "application/problem+json"),
        (status = 415, description = "A body is sent and is not `application/json`: `unsupported_media_type`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The body is invalid, or names an entry the examination does not have: `invalid_request`; or the `Idempotency-Key` header is invalid: `invalid_request`, or names another request: `idempotency_key_reused`", body = Problem, content_type = "application/problem+json"),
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
    let client = if first {
        Some(kernel::client_in(&state, &mut transaction, organization).await?)
    } else {
        None
    };
    transaction.commit().await?;
    let of = (examination, &delivery, true);
    let opened = match &client {
        Some(client) => open_reviews(state.pool(), client, organization, of, attempts)
            .await
            .map_err(kernel::tenant_failure)?,
        None => None,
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
            if first && locked.map(|locked| locked.candidates_read) != opened {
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
    if let Some(client) = client.filter(|_| read_differently) {
        open_review_policy(state.pool(), &client, organization, of)
            .await
            .map_err(kernel::tenant_failure)?;
    }
    answered
}
