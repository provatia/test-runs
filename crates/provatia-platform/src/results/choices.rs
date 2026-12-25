//! The choice to keep or cancel a result, where an examination offers it
//! (`specs/platform/results` "Cancelling a result"): from the completion of
//! an attempt until the close, its candidate reads its outcomes and keeps
//! or cancels it, once. A result kept in an examination whose results are
//! released as each attempt is completed releases its entry, and those not
//! chosen by the close are kept, and released then, as work of the kind
//! [`Kind::Releases`](crate::queue::Kind::Releases). A release changes the
//! kernel first and records the release last (design decision "A result
//! may be released when the attempt ends"). The module owns no table.

use axum::Json;
use axum::extract::State;
use provatia_api::{Members, member};
use provatia_kernel_client::{AttemptId, Client, ReviewPolicy};
use provatia_service::sealing::SealingKeys;
use provatia_service::transactions::Transaction;
use serde::Serialize;
use serde_json::json;
use sqlx::PgConnection;
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::candidate::{CandidateResult, candidate_results};
use super::releases;
use crate::admission::bearer::{Bearer, Presented};
use crate::admission::last_completed;
use crate::api::change::{Changed, change_in};
use crate::api::kernel;
use crate::api::path_id::PathId;
use crate::api::problem::{
    ApiError, Code, EntryTokenProblems, JsonProblems, KernelProblems, Problem,
};
use crate::database::{Database, organization_transaction};
use crate::examinations::entries::{self, AdmittedAttempt, Choice};
use crate::examinations::{
    self, CandidatesRead, Examination, ExaminationState, ResultsReleased, SolutionsShown,
};
use crate::id::{self, EntryId, ExaminationId, OrganizationId};
use crate::kernel::{Kernel, TenantError, unless_refused};
use crate::notifications::Subject;
use crate::records::event_type::EventType;
use crate::records::{self, Actor, Event};
use crate::results::ranks;
use crate::safe_exam_browser::Hashes;
use crate::score_reports;
use crate::state::ApiState;

/// A request to keep or cancel the result of an attempt.
#[derive(Debug, ToSchema)]
pub(crate) struct ChooseResult {
    /// `kept`, or `cancelled`, so that the result is never released.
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
                   before any release.",
    responses(
        (status = 200, description = "The result", body = CandidateResult),
        (status = 409, description = "The candidate kept or cancelled the result already: `result_chosen`; or no result of the entry awaits a choice, as the examination offers none, has no completed attempt of the entry, or is closed: `choice_closed`", body = Problem, content_type = "application/problem+json"),
        EntryTokenProblems,
        KernelProblems,
    ),
    security(("entry_token" = [])),
)]
pub(crate) async fn read(
    State(state): State<ApiState>,
    presented: Presented,
    hashes: Hashes,
) -> Result<Json<CandidateResult>, ApiError> {
    let (bearer, mut transaction) = Bearer::begin(&state, presented, &hashes).await?;
    let organization = bearer.organization;
    let entry = bearer.token.entry;
    let (examination, attempts) = attempts_of(&mut transaction, entry).await?;
    let last = last_completed(&attempts)
        .filter(|_| examination.candidates_may_cancel)
        .ok_or_else(|| choice_closed(&examination))?;
    if last.chosen.is_some() {
        return Err(result_chosen());
    }
    if !examination.choosing() {
        return Err(choice_closed(&examination));
    }
    let last = last.clone();
    let client = kernel::client_in(&state, &mut transaction, organization).await?;
    transaction.commit().await?;
    let read = (&state, &client);
    candidate_results(read, organization, &examination, (vec![last], None))
        .await?
        .pop()
        .map(Json)
        .ok_or_else(|| ApiError::not_found("the kernel holds the result no more"))
}

#[utoipa::path(
    post,
    path = "/entry/attempts/{attempt}/choice",
    operation_id = "choose_result",
    tag = "candidate",
    summary = "Keep or cancel a result",
    description = "In an examination whose candidates may cancel a result, keeps or cancels the result of a \
                   completed attempt of the entry, until the examination closes, which keeps every result not \
                   chosen. A cancelled result is never released, and leaves the rank and the cohort scores. A \
                   result kept in an examination whose results are released `at_completion` releases the entry. \
                   The choice does not change: the same choice repeated has the effect of one.",
    params(("attempt" = id::AttemptId, Path, description = "The attempt, as the result to choose names it")),
    request_body(content = ChooseResult, content_type = "application/json"),
    responses(
        (status = 200, description = "The choice made", body = ChosenResult),
        (status = 400, description = "The path or the body cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No completed attempt of the entry has the identifier: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The candidate made the other choice already: `result_chosen`; or the examination offers no choice, or is closed: `choice_closed`", body = Problem, content_type = "application/problem+json"),
        JsonProblems,
        (status = 422, description = "`choice` is missing or invalid: `invalid_request`", body = Problem, content_type = "application/problem+json"),
        EntryTokenProblems,
        KernelProblems,
    ),
    security(("entry_token" = [])),
)]
pub(crate) async fn choose(
    State(state): State<ApiState>,
    presented: Presented,
    hashes: Hashes,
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
    let examination = examination_of(&mut transaction, entry).await?;
    let of = (examination, entry, &attempt);
    let mut again = false;
    loop {
        let mut opened = None;
        if asked == Choice::Kept {
            (transaction, opened) =
                prepare_release(&state, transaction, organization, of, again).await?;
        }
        let made = change_in(
            &state.database,
            transaction,
            organization,
            Actor::Candidate,
            async |transaction| record_choice(transaction, organization, of, asked, opened).await,
        )
        .await?;
        if let Some(choice) = made {
            return Ok(Json(ChosenResult { attempt, choice }));
        }
        // Another release may have given the policy of what candidates read
        // now, which the one given here has replaced.
        again = true;
        transaction = organization_transaction(state.pool(), organization).await?;
    }
}

/// Records the choice `asked` of the result of `attempt`, of `entry` of
/// `examination` of `organization`, and returns the choice made; `None`, and
/// changes nothing, when the choice releases the first result of an
/// examination whose candidates no longer read `opened`, for which
/// [`prepare_release`] is asked again.
async fn record_choice(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    (examination, entry, attempt): (ExaminationId, EntryId, &AttemptId),
    asked: Choice,
    opened: Option<CandidatesRead>,
) -> Result<Changed<Option<Choice>>, ApiError> {
    // Locked against the close, which keeps every result not chosen, and
    // against a change of what its candidates read.
    let examination = examinations::lock_shared(transaction, examination)
        .await?
        .ok_or_else(|| unknown(attempt))?;
    entries::lock_each(transaction, &[entry]).await?;
    let attempts = attempts_of_entry(transaction, entry).await?;
    let made = attempts
        .iter()
        .find(|made| &made.id == attempt && made.completed)
        .ok_or_else(|| unknown(attempt))?;
    if let Some(choice) = made.chosen {
        return answered(choice, asked).map(|()| Changed::unchanged(Some(choice)));
    }
    if !examination.choosing() {
        return Err(choice_closed(&examination));
    }
    if opened.is_some_and(|opened| opened != examination.candidates_read) {
        return Ok(Changed::unchanged(None));
    }
    entries::update_chosen(transaction, attempt, asked).await?;
    score_reports::queue(transaction, &[entry]).await?;
    let events = match asked {
        Choice::Cancelled => vec![Event {
            kind: EventType::ResultCancelled,
            resource: entry.to_string(),
            state: json!({ "examination": examination.id, "attempt": attempt }),
        }],
        Choice::Kept => {
            release_kept(transaction, organization, &examination, entry).await?;
            Vec::new()
        }
    };
    ranks::make_due(transaction, &[examination.id]).await?;
    Ok(Changed::unrecorded(Some(asked), events).notifying([Subject::Entry(entry)]))
}

/// Has the kernel do what a release of `entry` of `examination` at the
/// keeping of `attempt` needs: at the first of the examination's, or when
/// asked `again`, give the delivery the review policy its candidates read
/// (`specs/platform/results` "Review policy at the release"), and give the
/// attempt the solutions where they are shown as each result is released
/// ("Solutions at completion"). Asked again, the kernel does what it did not
/// do; a keeping then refused leaves the policies a release at completion
/// would have given. What it needs is read in `transaction`; the change goes
/// on in the transaction returned, `transaction` itself where the keeping
/// releases nothing, and releases only while the candidates read what is
/// returned with it, if anything.
async fn prepare_release(
    state: &ApiState,
    mut transaction: Transaction,
    organization: OrganizationId,
    (examination, entry, attempt): (ExaminationId, EntryId, &AttemptId),
    again: bool,
) -> Result<(Transaction, Option<CandidatesRead>), ApiError> {
    let examination = examinations::load(&mut transaction, examination).await?;
    let Some(examination) = examination.filter(releases_at_keeping) else {
        return Ok((transaction, None));
    };
    let first = again
        || entries::load_first_release(&mut transaction, examination.id)
            .await?
            .is_none();
    // Only a completed attempt of the entry not chosen yet is kept, which
    // the change refuses otherwise.
    let keeps = attempts_of_entry(&mut transaction, entry)
        .await?
        .iter()
        .any(|made| &made.id == attempt && made.completed && made.chosen.is_none());
    let client = kernel::client_in(state, &mut transaction, organization).await?;
    transaction.commit().await?;
    let mut opened = None;
    if first && let Some(delivery) = &examination.delivery {
        // The choice is recorded only while they still read this.
        let of = (examination.id, delivery, false);
        opened = releases::open_review_policy(state.pool(), &client, organization, of)
            .await
            .map_err(kernel::tenant_failure)?;
    }
    if keeps && examination.solutions_shown == Some(SolutionsShown::AtCompletion) {
        client
            .set_attempt_review_policy(attempt, ReviewPolicy::ResponsesAndSolutions)
            .await
            .map_err(|error| kernel::failure(&error))?;
    }
    let transaction = organization_transaction(state.pool(), organization).await?;
    Ok((transaction, opened))
}

/// Whether keeping a result of `examination` releases its entry: it releases
/// its results as each attempt is completed, and is open still.
fn releases_at_keeping(examination: &Examination) -> bool {
    examination.results_released == ResultsReleased::AtCompletion && examination.choosing()
}

/// Releases `entry`, whose candidate kept a result of `examination`, of
/// `organization`, when the examination releases its results as each attempt
/// is completed (`specs/platform/results` "Release at completion").
async fn release_kept(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    examination: &Examination,
    entry: EntryId,
) -> Result<(), sqlx::Error> {
    if !releases_at_keeping(examination) {
        return Ok(());
    }
    let released = entries::update_released(transaction, &[entry], None).await?;
    write_release(transaction, organization, examination.id, &released).await
}

/// Records that the assessment platform released `released`, entries of
/// `examination`.
async fn write_release(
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

/// Answers a choice `asked` of a result whose candidate chose `made`: the
/// same choice has the effect of one, and the other is refused.
fn answered(made: Choice, asked: Choice) -> Result<(), ApiError> {
    if made == asked {
        Ok(())
    } else {
        Err(result_chosen())
    }
}

/// The examination of `entry`, of the organisation `transaction` acts for.
async fn examination_of(
    transaction: &mut PgConnection,
    entry: EntryId,
) -> Result<ExaminationId, ApiError> {
    entries::load(transaction, entry)
        .await?
        .map(|found| found.examination)
        .ok_or_else(|| ApiError::not_found("the entry is gone"))
}

/// The examination of `entry`, of the organisation `transaction` acts for,
/// and the entry's attempts, in the order they started.
async fn attempts_of(
    transaction: &mut PgConnection,
    entry: EntryId,
) -> Result<(Examination, Vec<AdmittedAttempt>), ApiError> {
    let examination = examination_of(transaction, entry).await?;
    let examination = examinations::load(transaction, examination)
        .await?
        .ok_or_else(|| ApiError::not_found("the entry is gone"))?;
    Ok((examination, attempts_of_entry(transaction, entry).await?))
}

/// The attempts of `entry`, of the organisation `transaction` acts for, in
/// the order they started.
async fn attempts_of_entry(
    transaction: &mut PgConnection,
    entry: EntryId,
) -> Result<Vec<AdmittedAttempt>, sqlx::Error> {
    Ok(entries::list_attempts_of_each(transaction, &[entry])
        .await?
        .remove(&entry)
        .unwrap_or_default())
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

/// Releases, in each closed examination of `organization` whose results are
/// released as each attempt is completed and whose candidates may cancel
/// them, the entries whose results were kept without a choice, once the
/// kernel, asked with a client of the organisation's tenant from `kernel`,
/// whose API credential opens with `key`, has done what a first release
/// needs. An examination the kernel refuses that of is logged, and tried
/// again by the next run.
///
/// # Errors
///
/// Returns the failure of the database, of the credential, or of the
/// kernel itself, which would fail every release; what is left is released
/// by the next run.
pub async fn release_at_close(
    database: &Database,
    kernel: &Kernel,
    key: &SealingKeys,
    organization: OrganizationId,
) -> Result<(), TenantError> {
    let pool = database.pool();
    let mut transaction = organization_transaction(pool, organization).await?;
    let closed = examinations::list_kept_at_close(&mut transaction).await?;
    transaction.commit().await?;
    if closed.is_empty() {
        return Ok(());
    }
    let client = kernel.client(pool, key, organization).await?;
    for examination in closed {
        let done = release_closed(database, &client, organization, examination).await;
        unless_refused(
            done,
            "the kernel refused what a release at the close needs, which the next run asks again",
            ("examination", json!(examination.to_string())),
        )?;
    }
    Ok(())
}

/// Releases the entries of `examination`, closed, whose results were kept
/// without a choice, once the kernel has given its delivery the review policy
/// of a first release after the close. A change of what its candidates read
/// meanwhile leaves them to the next run.
async fn release_closed(
    database: &Database,
    client: &Client,
    organization: OrganizationId,
    examination: ExaminationId,
) -> Result<(), TenantError> {
    let pool = database.pool();
    let mut transaction = organization_transaction(pool, organization).await?;
    let first = entries::load_first_release(&mut transaction, examination)
        .await?
        .is_none();
    let delivery = examinations::load(&mut transaction, examination)
        .await?
        .and_then(|found| found.delivery);
    transaction.commit().await?;
    let of = delivery
        .as_ref()
        .map(|delivery| (examination, delivery, true));
    let opened = if first && let Some(of) = of {
        releases::open_review_policy(pool, client, organization, of).await?
    } else {
        None
    };
    let mut transaction = organization_transaction(pool, organization).await?;
    let locked = examinations::lock(&mut transaction, examination).await?;
    if first && locked.map(|locked| locked.candidates_read) != opened {
        transaction.commit().await?;
        if let Some(of) = of {
            releases::open_review_policy(pool, client, organization, of).await?;
        }
        return Ok(());
    }
    let kept = entries::list_unreleased_kept(&mut transaction, examination).await?;
    let released = entries::update_released(&mut transaction, &kept, None).await?;
    write_release(&mut transaction, organization, examination, &released).await?;
    ranks::update_due(&mut transaction, examination).await?;
    transaction.commit().await?;
    database.notify_committed(released.into_iter().map(Subject::Entry).collect());
    Ok(())
}

/// When the release of results kept at the close of an examination of the
/// organisation `transaction` acts for is due: now, while one is left.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn load_due(
    transaction: &mut PgConnection,
) -> Result<Option<OffsetDateTime>, sqlx::Error> {
    Ok(examinations::load_any_kept_at_close(transaction)
        .await?
        .then(OffsetDateTime::now_utc))
}
