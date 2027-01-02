//! The choice to keep or cancel a result, where an examination offers it
//! (`specs/platform/results-release` "Cancelling a result"): from the
//! completion of an attempt until the close, its candidate reads its outcomes
//! and keeps or cancels it, once, on the outcomes they read. One cancelled may
//! be kept after all, at any time, once a rescoring gave it other scores
//! ("Cancelled result kept after all"). A result kept in an examination whose
//! results are released as each attempt is completed releases its entry, and
//! those not chosen by the close are kept, and released then ([`releases`]). A
//! release changes the kernel first and records the release last (design
//! decision "A result may be released when the attempt ends"). The module owns
//! no table.

use std::collections::HashMap;

use axum::Json;
use axum::extract::State;
use provatia_api::{IfMatch, Members, Tagged, member};
use provatia_kernel_client::{AttemptId, Client, ReviewPolicy};
use serde::Serialize;
use serde_json::json;
use sqlx::PgConnection;
use utoipa::ToSchema;

use super::candidate::{CandidateResult, candidate_results};
use super::files::refuse_passing;
use super::rescoring_changes::score_identifiers;
use super::{read_described, releases};
use crate::admission::bearer::{Bearer, Presented};
use crate::admission::{last_completed, result_to_choose};
use crate::api::change::{Changed, change_in};
use crate::api::kernel;
use crate::api::path_id::PathId;
use crate::api::problem::{ApiError, Code, KernelProblems};
use crate::cohort_scoring::standing_scale;
use crate::examinations::entries::{self, AdmittedAttempt, Choice};
use crate::examinations::{
    self, CandidatesRead, Examination, ExaminationState, HeldBack, ResultsReleased, SolutionsShown,
};
use crate::id::{self, EntryId, ExaminationId, OrganizationId};
use crate::kernel::Tenant;
use crate::notifications::Subject;
use crate::records::event_type::EventType;
use crate::records::{Actor, Event};
use crate::results::ranks;
use crate::safe_exam_browser::Hashes;
use crate::state::ApiState;

/// A request to keep or cancel the result of an attempt.
#[derive(Debug, ToSchema)]
struct ChooseResult {
    /// `kept`, or `cancelled`, so that the result is not released.
    choice: Choice,
}

impl ChooseResult {
    /// The request `members` hold.
    fn read(mut members: Members<ApiError>) -> Result<Self, ApiError> {
        let choice = members.required("choice", member::enumerated::<Choice>);
        members.finish(choice.map(|choice| Self { choice }))
    }
}

/// The choice made of the result of an attempt.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct ChosenResult {
    /// The attempt.
    #[schema(value_type = id::AttemptId)]
    attempt: AttemptId,
    /// What its candidate chose.
    choice: Choice,
}

#[utoipa::path(
    get,
    path = "/entry/choice",
    operation_id = "read_result_to_choose",
    tag = "candidate",
    summary = "Read the result to keep or cancel",
    description = "In an examination whose candidates may cancel a result, from the completion of the entry's \
                   last attempt until its candidate chooses or the examination closes, the result of that attempt \
                   as `GET /v1/entry/results` gives one: the outcomes the test declares for candidates, \
                   before any release. Where a rescoring has changed the scores of one the candidate cancelled, \
                   that result, at any time: it stays cancelled until they keep it.",
    responses(
        (status = 200, description = "The result", body = CandidateResult, headers(
            ("ETag" = String, description = "The entity tag of what the choice is made on"),
        )),
        (status = 409, description = "The candidate kept or cancelled the result already: `result_chosen`; or no result of the entry awaits a choice, as the examination offers none, has no completed attempt of the entry, or is closed: `choice_closed`"),
        KernelProblems,
    ),
    security(("entry_token" = [])),
)]
pub(crate) async fn read(
    State(state): State<ApiState>,
    presented: Presented,
    hashes: Hashes,
) -> Result<Tagged<CandidateResult>, ApiError> {
    let (bearer, mut transaction) = Bearer::begin(&state, presented, &hashes).await?;
    let organization = bearer.organization;
    let (examination, attempts) = attempts_of(&mut transaction, bearer.token.entry).await?;
    let Some(open) = result_to_choose(&attempts, &examination) else {
        let last = last_completed(&attempts);
        let is_chosen = examination.settings.candidates_may_cancel
            && last.is_some_and(|last| last.chosen.is_some());
        return Err(if is_chosen {
            result_chosen()
        } else {
            choice_closed(&examination)
        });
    };
    let client = kernel::client_in(&state, &mut transaction, organization).await?;
    transaction.commit().await?;
    let (offered, _) = offered((&state, &client), organization, &examination, open).await?;
    Ok(Tagged::new(offered.entity_tag(), offered))
}

/// The result of `attempt`, of `examination` of `organization`, as its
/// candidate reads it to choose, and its scores, those that await nothing, by
/// identifier.
async fn offered(
    reader: (&ApiState, &Client),
    organization: OrganizationId,
    examination: &Examination,
    attempt: &AdmittedAttempt,
) -> Result<(CandidateResult, HashMap<String, f64>), ApiError> {
    // As it stands once it is kept.
    let attempt = AdmittedAttempt {
        chosen: None,
        ..attempt.clone()
    };
    let (results, versions) =
        read_described(reader, organization, examination, &[&attempt]).await?;
    let gone = || ApiError::not_found("the kernel holds the result no more");
    let result = results.get(&attempt.id).ok_or_else(gone)?;
    let identifiers = score_identifiers(versions.of(result));
    let mut scores = ranks::numeric_outcomes(&result.outcomes);
    scores.retain(|outcome, _| {
        identifiers.contains(outcome)
            && (result.unsettled.iter()).all(|unsettled| unsettled.as_str() != outcome)
    });
    // The scale of the cohort scores was computed without it.
    let of = (vec![attempt], None);
    let read = candidate_results(examination, (&versions, results), of, &[]).pop();
    Ok((read.ok_or_else(gone)?, scores))
}

#[utoipa::path(
    post,
    path = "/entry/attempts/{attempt}/choice",
    operation_id = "choose_result",
    tag = "candidate",
    summary = "Keep or cancel a result",
    description = "In an examination whose candidates may cancel a result, keeps or cancels the result of a \
                   completed attempt of the entry, until the examination closes, which keeps every result not \
                   chosen. A cancelled result is not released, and leaves the rank and the cohort scores. A \
                   result kept in an examination whose results are released `at_completion` releases the entry. \
                   It is made on the outcomes as the candidate read them, by the entity tag of the result to \
                   choose. The choice does not change, and the same choice repeated has the effect of one, but \
                   where a rescoring has changed the scores of a cancelled result since: it may then be kept \
                   after all, or cancelled again, at any time, also once the examination is closed or its \
                   results are released.",
    params(("attempt" = id::AttemptId, Path, description = "The attempt, as the result to choose names it"), IfMatch),
    request_body(content = ChooseResult, content_type = "application/json"),
    responses(
        (status = 200, description = "The choice made", body = ChosenResult),
        (status = 404, description = "No completed attempt of the entry has the identifier: `not_found`"),
        (status = 409, description = "The candidate made the other choice already: `result_chosen`; the examination offers no choice, or is closed: `choice_closed`; no result of it counts while it is rescored: `rescoring_in_progress`; or while its cohort scores are computed: `cohort_scoring_in_progress`"),
        (status = 422, description = "`choice` is missing or invalid: `invalid_request`"),
        KernelProblems,
    ),
    security(("entry_token" = [])),
)]
pub(crate) async fn choose(
    State(state): State<ApiState>,
    presented: Presented,
    hashes: Hashes,
    if_match: IfMatch,
    named: Result<PathId<id::AttemptId>, ApiError>,
    members: Result<Members<ApiError>, ApiError>,
) -> Result<Json<ChosenResult>, ApiError> {
    let (bearer, mut transaction) = Bearer::begin(&state, presented, &hashes).await?;
    let members = members?;
    let PathId(id) = named?;
    let attempt = AttemptId::from(id.to_string());
    let asked = ChooseResult::read(members)?.choice;
    let organization = bearer.organization;
    let entry = bearer.token.entry;
    let tenant = state.tenant(organization);
    let mut again = false;
    loop {
        let (examination, attempts) = attempts_of(&mut transaction, entry).await?;
        let of = (examination.id, entry, &attempt);
        let is_closed = examination.state == ExaminationState::Closed;
        let mut prepared = None;
        // Any other is refused, or was made before.
        let open = (attempts.iter()).find(|made| made.id == attempt && is_open(&examination, made));
        if let Some(open) = open {
            let is_first = again
                || entries::load_first_release(&mut transaction, examination.id)
                    .await?
                    .is_none();
            let client = tenant.client_in(&mut transaction).await?;
            transaction.commit().await?;
            let (read, scores) =
                offered((&state, client), organization, &examination, open).await?;
            if_match.check(&read.entity_tag())?;
            let mut opened = None;
            if asked == Choice::Kept && releases_at_keeping(&examination) {
                let kept = (&examination, &attempt);
                opened = prepare_release((&tenant, client), kept, is_first).await?;
            }
            let rescorings_ended = examination.rescorings_ended;
            prepared = Some(Prepared {
                rescorings_ended,
                scores,
                opened,
            });
            transaction = tenant.begin().await?;
        }
        let made = change_in(
            &state.database,
            transaction,
            organization,
            Actor::Candidate,
            async |transaction| {
                record_choice(transaction, organization, of, is_closed, asked, prepared).await
            },
        )
        .await?;
        if let Some(choice) = made {
            return Ok(Json(ChosenResult { attempt, choice }));
        }
        // Another release may have given the policy of what candidates read
        // now, which the one given here has replaced.
        again = true;
        transaction = tenant.begin().await?;
    }
}

/// What stood when the kernel was asked for what a choice needs, which is
/// recorded only while that stands.
#[derive(Debug)]
struct Prepared {
    /// How many rescorings of the examination had ended when the result held
    /// the outcomes that the choice is made on.
    rescorings_ended: Option<i32>,
    /// The scores of the result that the choice is made on, by identifier.
    scores: HashMap<String, f64>,
    /// What its candidates read, by which the review policy of its first
    /// release was given, where the choice may be that.
    opened: Option<CandidatesRead>,
}

/// Whether the candidate of `attempt`, of `examination`, may keep or cancel its
/// result now.
pub(super) fn is_open(examination: &Examination, attempt: &AdmittedAttempt) -> bool {
    awaits_choice(examination, attempt) && !examination.held_back.is_some_and(HeldBack::passes)
}

/// Whether the candidate of `attempt`, of `examination`, has still to keep or
/// cancel its result, now or once a rescoring or a computation of cohort scores
/// has ended.
pub(super) fn awaits_choice(examination: &Examination, attempt: &AdmittedAttempt) -> bool {
    attempt.completed
        && (is_reopened(examination, attempt) || attempt.chosen.is_none() && examination.choosing())
}

/// Whether the candidate of `attempt`, of `examination`, cancelled its result
/// and may keep it after all (`specs/platform/results-release` "Cancelled
/// result kept after all").
fn is_reopened(examination: &Examination, attempt: &AdmittedAttempt) -> bool {
    attempt.reopened && examination.settings.candidates_may_cancel
}

/// Records the choice `asked` of the result of `attempt`, of `entry` of
/// `examination` of `organization`, which `is_closed`, and returns the choice
/// made; `None`, and changes nothing, where it could be made and what was
/// `prepared` for it does not stand.
async fn record_choice(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    (examination, entry, attempt): (ExaminationId, EntryId, &AttemptId),
    is_closed: bool,
    asked: Choice,
    prepared: Option<Prepared>,
) -> Result<Changed<Option<Choice>>, ApiError> {
    // Locked against the close, which keeps every result not chosen, and
    // against a change of what its candidates read.
    let locked = if is_closed {
        // Its release changes the examination too.
        examinations::lock(transaction, examination).await?
    } else {
        examinations::lock_shared(transaction, examination).await?
    };
    let examination = locked.ok_or_else(|| unknown(attempt))?;
    entries::lock_each(transaction, &[entry]).await?;
    let attempts = entries::list_attempts_of(transaction, entry).await?;
    let made = attempts
        .iter()
        .find(|made| &made.id == attempt && made.completed)
        .ok_or_else(|| unknown(attempt))?;
    let is_reopened = is_reopened(&examination, made);
    if let Some(choice) = made.chosen.filter(|_| !is_reopened) {
        return refuse_another(choice, asked).map(|()| Changed::unchanged(Some(choice)));
    }
    if !is_reopened && !examination.choosing() {
        return Err(choice_closed(&examination));
    }
    refuse_passing(examination.id, examination.held_back)?;
    let prepared = prepared.filter(|prepared| {
        prepared.rescorings_ended == examination.rescorings_ended
            && prepared
                .opened
                .is_none_or(|opened| opened == examination.settings.candidates_read)
    });
    let Some(Prepared { scores, .. }) = prepared else {
        return Ok(Changed::unchanged(None));
    };
    entries::update_chosen(transaction, attempt, asked, &scores).await?;
    let of = [(examination.id, entry)];
    let events = match asked {
        Choice::Cancelled if is_reopened => Vec::new(),
        Choice::Cancelled => vec![Event {
            kind: EventType::ResultCancelled,
            resource: entry.to_string(),
            state: json!({ "examination": examination.id, "attempt": attempt }),
        }],
        Choice::Kept => {
            release_at_keeping(transaction, organization, &examination, entry).await?;
            // The cohort scores left it out while it was cancelled.
            if is_reopened {
                standing_scale::make_due_of(transaction, &of).await?;
            }
            Vec::new()
        }
    };
    super::propagate(transaction, &of).await?;
    Ok(Changed::unrecorded(Some(asked), events).notifying([Subject::Entry(entry)]))
}

/// Has the kernel of `tenant`, which `client` asks, do what a release of an
/// entry of `examination` at the keeping of `attempt` needs: where it may be the
/// first of the examination's, give the delivery the review policy its
/// candidates read (`specs/platform/results-release` "Review policy at the
/// release"), and give the attempt the solutions where they are shown as each
/// result is released ("Solutions at completion"). Asked again, the kernel does
/// what it did not do; a keeping then refused leaves the policies a release at
/// completion would have given. Returns what the candidates read by the policy
/// given, if one is.
async fn prepare_release(
    (tenant, client): (&Tenant, &Client),
    (examination, attempt): (&Examination, &AttemptId),
    is_first: bool,
) -> Result<Option<CandidatesRead>, ApiError> {
    let mut opened = None;
    if is_first && let Some(delivery) = &examination.delivery {
        opened = releases::open_review_policy(tenant, (examination.id, delivery)).await?;
    }
    if examination.settings.solutions_shown == Some(SolutionsShown::AtCompletion) {
        client
            .set_attempt_review_policy(attempt, ReviewPolicy::ResponsesAndSolutions)
            .await
            .map_err(|error| kernel::failure(&error))?;
    }
    Ok(opened)
}

/// Whether keeping a result of `examination` releases its entry: it releases
/// its results as each attempt is completed.
fn releases_at_keeping(examination: &Examination) -> bool {
    examination.settings.results_released == ResultsReleased::AtCompletion
}

/// Releases `entry`, whose candidate kept a result of `examination`, of
/// `organization`, when the examination releases its results as each attempt
/// is completed (`specs/platform/results-release` "Release at completion").
async fn release_at_keeping(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    examination: &Examination,
    entry: EntryId,
) -> Result<(), sqlx::Error> {
    if !releases_at_keeping(examination) {
        return Ok(());
    }
    let released = entries::update_released(transaction, &[entry], None).await?;
    releases::write(transaction, organization, examination.id, &released).await
}

/// Refuses a choice `asked` of a result whose candidate chose `made`, unless
/// it is the same, which has the effect of one.
fn refuse_another(made: Choice, asked: Choice) -> Result<(), ApiError> {
    if made == asked {
        Ok(())
    } else {
        Err(result_chosen())
    }
}

/// The examination of `entry`, of the organisation `transaction` acts for,
/// and the entry's attempts, in the order they started.
async fn attempts_of(
    transaction: &mut PgConnection,
    entry: EntryId,
) -> Result<(Examination, Vec<AdmittedAttempt>), ApiError> {
    let gone = || ApiError::not_found("the entry is gone");
    let found = entries::load(transaction, entry).await?.ok_or_else(gone)?;
    let examination = examinations::load(transaction, found.examination).await?;
    let attempts = entries::list_attempts_of(transaction, entry).await?;
    Ok((examination.ok_or_else(gone)?, attempts))
}

/// The refusal of a choice of a result whose candidate chose already.
fn result_chosen() -> ApiError {
    ApiError::new(
        Code::ResultChosen,
        "the candidate kept or cancelled the result already, which does not change",
    )
}

/// The refusal of a choice where `examination` offers none now.
fn choice_closed(examination: &Examination) -> ApiError {
    ApiError::new(
        Code::ChoiceClosed,
        if examination.state == ExaminationState::Closed {
            "the examination is closed, which kept every result not chosen"
        } else {
            "no result of the entry awaits a choice"
        },
    )
}

/// The refusal of a choice of `attempt`, which no completed attempt of the
/// entry is.
fn unknown(attempt: &AttemptId) -> ApiError {
    ApiError::not_found(format!("no completed attempt of the entry is {attempt}"))
}
