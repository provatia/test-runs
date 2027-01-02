//! The end of admission and the close of an examination, whose states and
//! delivery the examination's own modules hold. At `closes_at`, or that of
//! their room, the waiting entries with no open attempt are refused, and those
//! admitted with none are admitted no longer; after that of the examination,
//! once no attempt is open, it is closed, both by the queue's worker, as work
//! of the kind [`Kind::Closes`]. It is closed as well when a request asks for
//! it, and, by the follower of the kernel's event log, when the kernel has
//! closed its delivery at `ends_at`, or another client has deleted it.
//!
//! A close the assessment platform carries out is stored with who asks for it
//! before the kernel is asked, from when the examination takes no change a
//! closed one does not: the kernel's delivery, once closed, stays so. The
//! module owns no table.

use std::time::Duration;

use axum::Json;
use axum::extract::State;
use futures_util::{StreamExt, TryStreamExt, stream};
use provatia_api::fingerprint;
use provatia_kernel_client::{
    Client, Delivery, DeliveryId, DeliveryState, ProblemCode, RequestError,
};
use sqlx::PgConnection;
use time::OffsetDateTime;

use super::endpoints::{ExaminationView, current, current_in, not_published, unknown, viewed};
use super::entries::{self, Entry};
use super::kernel_requests::{self, Asked, KernelRequest};
use super::storage::update_closed;
use super::{Examination, ExaminationState, ResultsReleased, retention};
use crate::access::Scope;
use crate::admission::{self, entry_tokens};
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, act_once};
use crate::api::idempotency::IdempotencyKey;
use crate::api::kernel;
use crate::api::path_id::PathId;
use crate::api::problem::{ApiError, KernelProblems, ROOMS_NOT_ASSIGNED};
use crate::cohort_scoring;
use crate::database::organization_transaction;
use crate::id::{EntryId, ExaminationId, OrganizationId};
use crate::kernel::{REQUESTS_AT_ONCE, Tenant, TenantError, if_held, open_attempts};
use crate::notifications::Subject;
use crate::outages;
use crate::queue::{self, Kind};
use crate::records::event_type::EventType;
use crate::records::{self, Actor, AuditQuery, AuditRecord, Event, RecordedAudit};
use crate::results::{ranks, right_answers};
use crate::score_reports;
use crate::staff::assignments;
use crate::state::ApiState;

/// How long after `closes_at` the waiting entries are refused, so that a
/// start the kernel was asked for before it is recorded first. With the
/// 15 seconds between two looks of the queue's worker, it is within the 60
/// seconds `specs/platform/examinations` "End of admission" allows. Chosen,
/// not measured.
pub(super) const ADMISSION_AT_WORK: Duration = Duration::from_secs(10);

/// What an audit record says of who asked for a close.
const CLOSE: &str = "examination.close";

/// What the close of an examination changed.
#[derive(Debug)]
pub struct Closed {
    /// The examination, closed.
    pub(crate) examination: Examination,
    /// The entries whose waiting requests the close wakes, whatever their
    /// state: each that a browser may be following.
    pub entries: Vec<EntryId>,
}

/// Has the kernel close `delivery`, the delivery of `examination`, which
/// starts no attempt from then on, and terminate each attempt still open. One
/// that another client deleted is closed for good, with no attempt open.
pub(crate) async fn ask(
    client: &Client,
    examination: ExaminationId,
    delivery: &DeliveryId,
) -> Result<(), RequestError> {
    let key = format!("{examination}-close");
    if_held(client.close_delivery(delivery, &key).await)?;
    terminate_attempts(client, examination, delivery).await
}

/// Has the kernel terminate each attempt of `delivery`, the delivery of
/// `examination`, still open: none, once it is deleted.
///
/// # Errors
///
/// Returns the kernel's refusal, or the failure of a request to it.
pub async fn terminate_attempts(
    client: &Client,
    examination: ExaminationId,
    delivery: &DeliveryId,
) -> Result<(), RequestError> {
    let open = if_held(open_attempts::list_to_close(client, delivery).await)?;
    stream::iter(open.into_iter().flatten())
        .map(async |attempt| {
            let key = format!("{examination}-close-{attempt}");
            match client.terminate_attempt(&attempt, &key).await {
                // Completed since it was listed, by its candidate or its time.
                Err(error) if error.is_refused_with(&ProblemCode::AttemptNotInProgress) => Ok(()),
                terminated => terminated.map(|_| ()),
            }
        })
        .buffer_unordered(REQUESTS_AT_ONCE)
        .try_collect()
        .await
}

/// Closes the published examination `examination` of `organization`, whose
/// delivery the kernel has closed, with its close settled, and a change of its
/// end left to be recorded for who asked for it. The entries that wait are
/// refused; one that waited while its attempt was open is completed with the
/// attempt, and one admitted with no open attempt is admitted no longer. `None`
/// when it is not published. What becomes of the entries is recorded, by the
/// assessment platform; the event of the close itself is the caller's, who
/// knows who asked for it.
///
/// # Errors
///
/// Returns the database's error.
pub async fn record(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    examination: ExaminationId,
) -> Result<Option<Closed>, sqlx::Error> {
    let Some(closed) = update_closed(transaction, examination).await? else {
        return Ok(None);
    };
    kernel_requests::delete_closes(transaction, examination).await?;
    right_answers::make_due(transaction, examination).await?;
    if closed.settings.results_released == ResultsReleased::AtCompletion
        && closed.settings.candidates_may_cancel
    {
        // The results not chosen are kept, and released
        // (`specs/platform/results-release` "Release at completion").
        queue::insert_after(transaction, Kind::Releases, Duration::ZERO).await?;
    }
    let completed = admission::complete_waiting(transaction, examination).await?;
    let completed: Vec<Event> = completed.iter().map(Entry::completed_event).collect();
    let actor = Actor::AssessmentPlatform;
    records::write(transaction, organization, actor, &[], &completed).await?;
    end_admission_of(transaction, organization, examination, |_| true).await?;
    cohort_scoring::make_due(transaction, &[examination]).await?;
    // The close ends the choice of a result, which a report and a rank wait
    // for.
    score_reports::queue_kept_at_close(transaction, examination).await?;
    ranks::update(transaction, examination).await?;
    retention::queue_first(transaction).await?;
    Ok(Some(Closed {
        examination: closed,
        entries: entry_tokens::list_followed(transaction, examination).await?,
    }))
}

/// The audit record of who asked for the close of `examination`, and `None`
/// where it closed by itself, or is not closed.
pub(crate) async fn load_asked(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<Option<RecordedAudit>, sqlx::Error> {
    let query = AuditQuery {
        action: Some(CLOSE),
        resource: Some(&examination.to_string()),
        ..AuditQuery::default()
    };
    Ok(records::list(transaction, &query, None).await?.pop())
}

/// Refuses the entries of `examination`, of `organization`, that wait or are
/// admitted with no open attempt, of those `has_ended` tells, and returns
/// them. The refusals are the assessment platform's, also where a request
/// ends the admission: nobody refused a candidate.
async fn end_admission_of(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    examination: ExaminationId,
    has_ended: impl Fn(&Entry) -> bool,
) -> Result<Vec<EntryId>, sqlx::Error> {
    let (refused, events): (Vec<_>, Vec<_>) =
        admission::end_admission(transaction, examination, has_ended)
            .await?
            .into_iter()
            .map(|(entry, state)| (entry, admission::refused_event(examination, entry, state)))
            .unzip();
    let actor = Actor::AssessmentPlatform;
    records::write(transaction, organization, actor, &[], &events).await?;
    Ok(refused)
}

/// Ends the admission of each room and each examination of `tenant` whose
/// `closes_at` has passed, and carries out each close that is due: of one with
/// no attempt open after it, and one a request asked for and did not record.
///
/// # Errors
///
/// As [`Tenant::each`].
pub async fn close_due(tenant: &Tenant) -> Result<(), TenantError> {
    let (ended_by, ended) = tenant
        .read(async |transaction| {
            let ended_by = outages::read_time(&mut *transaction).await? - ADMISSION_AT_WORK;
            let ended = super::storage::list_ending_by(transaction, ended_by).await?;
            Ok((ended_by, ended))
        })
        .await?;
    for examination in ended {
        end_admission(tenant, examination, ended_by).await?;
    }
    let closes = tenant
        .read(async |transaction| kernel_requests::list_due(transaction, &[Asked::Close]).await)
        .await?;
    let named = |close: &KernelRequest| close.examination.to_string();
    tenant.each(Kind::Closes, closes, named, settle).await
}

/// When the first end of admission or close of the organisation
/// `transaction` acts for is due, or `None` when none is, once [`close_due`]
/// has been at work since `began_at`: what has ended meanwhile it has not
/// seen. An examination whose admission has ended and an attempt of which is
/// open is due once the last is completed, which the follower of the kernel's
/// event log queues.
pub(crate) async fn load_due(
    transaction: &mut PgConnection,
    began_at: OffsetDateTime,
) -> Result<Option<OffsetDateTime>, sqlx::Error> {
    let ended_by = began_at - ADMISSION_AT_WORK;
    let ending = super::storage::load_closes_after(transaction, ended_by).await?;
    let asked = kernel_requests::load_due(transaction, &[Asked::Close]).await?;
    let ended = super::list_closing_by(transaction, ended_by).await?;
    let open = entries::list_with_open_attempt(transaction, &ended).await?;
    // One whose close is asked for is due then, and at once at the latest.
    let closable = ended.iter().any(|ended| !open.contains(ended));
    Ok([
        ending.map(|closes_at| closes_at + ADMISSION_AT_WORK),
        asked,
        (closable && asked.is_none()).then_some(began_at),
    ]
    .into_iter()
    .flatten()
    .min())
}

/// Queues the end of the admission of entries that `transaction` gives the
/// rooms `given` of `examination`, or none, when the hours of one of them are
/// over: the queue has ended the admission of that room without them.
pub(super) async fn queue_after_rooms_given(
    transaction: &mut PgConnection,
    examination: &Examination,
    given: impl IntoIterator<Item = Option<&str>>,
) -> Result<(), sqlx::Error> {
    let ends = |room| examination.window_in(room).closes_at();
    if (given.into_iter().map(ends)).any(|end| end <= examination.read_at) {
        queue::insert_after(transaction, Kind::Closes, Duration::ZERO).await?;
    }
    Ok(())
}

/// Queues the close of `examinations`, of the organisation `transaction` acts
/// for, an attempt of each of which is completed, when the admission to one of
/// them has ended: the attempt may have been the last it waited for. Queues
/// the release of the results that the close of one keeps, too: it may have
/// ended the attempt.
pub(crate) async fn queue_after_completions(
    transaction: &mut PgConnection,
    examinations: &[ExaminationId],
) -> Result<(), sqlx::Error> {
    if super::load_any_past_admission(transaction, examinations).await? {
        queue::insert_after(transaction, Kind::Closes, Duration::ZERO).await?;
    }
    if super::load_any_keeping_results(transaction, examinations).await? {
        queue::insert_after(transaction, Kind::Releases, Duration::ZERO).await?;
    }
    Ok(())
}

/// Refuses the entries of `examination` that wait or are admitted with no
/// open attempt and whose hours ended at or before `ended_by`, when it is
/// published, and, once its own have, asks for its close when none of its
/// attempts is open.
async fn end_admission(
    tenant: &Tenant,
    examination: ExaminationId,
    ended_by: OffsetDateTime,
) -> Result<(), sqlx::Error> {
    let organization = tenant.organization;
    let mut transaction = tenant.begin().await?;
    let Some(locked) = super::lock(&mut transaction, examination)
        .await?
        .filter(|locked| locked.state == ExaminationState::Published)
    else {
        return Ok(());
    };
    let refused = end_admission_of(&mut transaction, organization, examination, |entry| {
        locked.window_in(entry.room.as_deref()).closes_at() <= ended_by
    })
    .await?;
    if locked.window_in(None).closes_at() <= ended_by
        && !entries::load_open_attempt(&mut transaction, examination).await?
        && !kernel_requests::load_any(&mut transaction, examination, Asked::Close).await?
    {
        kernel_requests::insert(
            &mut transaction,
            organization,
            examination,
            Asked::Close,
            Actor::AssessmentPlatform,
        )
        .await?;
    }
    transaction.commit().await?;
    let refused = refused.into_iter().map(Subject::Entry).collect();
    tenant.database.notify_committed(refused);
    Ok(())
}

/// Carries out the close `close`, recorded with who asked for it. One a
/// request asked for, which is no longer at work, is dropped when the kernel
/// has not closed the delivery, since the request was answered with a failure
/// and changed nothing. An attempt still open in the kernel when none is in
/// the assessment platform was started for a start that recorded none.
async fn settle(tenant: &Tenant, close: &KernelRequest) -> Result<(), TenantError> {
    let asked_by_request = close.actor != Actor::AssessmentPlatform;
    let found = tenant
        .read(async |transaction| super::load(transaction, close.examination).await)
        .await?;
    let Some(delivery) = found.and_then(|found| found.delivery) else {
        return Ok(());
    };
    let client = tenant.client().await?;
    let is_open = |delivery: Delivery| delivery.state == DeliveryState::Open;
    if asked_by_request && if_held(client.get_delivery(&delivery).await)?.is_some_and(is_open) {
        let mut transaction = tenant.begin().await?;
        kernel_requests::delete(&mut transaction, close.id).await?;
        transaction.commit().await?;
        return Ok(());
    }
    ask(client, close.examination, &delivery).await?;
    let mut transaction = tenant.begin().await?;
    let organization = tenant.organization;
    let Some(closed) = record(&mut transaction, organization, close.examination).await? else {
        return Ok(());
    };
    let asked = AuditRecord::new(CLOSE, &close.examination).asked_at(close.asked_at);
    let audited = asked_by_request.then_some(asked);
    let events = [closed.examination.event(EventType::ExaminationClosed)];
    records::write(
        &mut transaction,
        organization,
        close.actor,
        audited.as_slice(),
        &events,
    )
    .await?;
    transaction.commit().await?;
    let entries = closed.entries.into_iter().map(Subject::Entry).collect();
    tenant.database.notify_committed(entries);
    Ok(())
}

#[utoipa::path(
    post,
    path = "/examinations/{examination}/close",
    operation_id = "close_examination",
    tag = "examinations",
    summary = "Close an examination",
    description = "Closes the examination's delivery in the kernel, terminates every attempt still open, refuses \
                   every waiting entry, and makes the examination closed. A closed examination is answered as it \
                   is; a request repeated after a failure closes it once. In an \
                   examination with rooms, an invigilator or a coordinator who is not an administrator closes it only \
                   with an assignment to the whole of it. An examination also closes by itself, at its `ends_at`, \
                   after its `closes_at` once none of its attempts is open, or once another client of the kernel \
                   deletes its delivery.",
    params(("examination" = ExaminationId, Path, description = "The examination"), IdempotencyKey),
    responses(
        (status = 200, description = "The examination, closed", body = ExaminationView),
        (status = 403, description = ROOMS_NOT_ASSIGNED),
        (status = 409, description = "The examination is a draft: `examination_not_published`"),
        KernelProblems,
    ),
    security(("staff_session" = ["examinations:write"]), ("platform_credential" = ["examinations:write"])),
)]
pub(crate) async fn close(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    key: IdempotencyKey,
    PathId(examination): PathId<ExaminationId>,
) -> Result<Json<ExaminationView>, ApiError> {
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    assignments::authorize_whole(
        state.pool(),
        organization,
        actor,
        Scope::ExaminationsWrite,
        examination,
    )
    .await?;
    let once = key.of(fingerprint(
        "close examination",
        &[examination.uuid().as_bytes()],
    ));
    if once.earlier(state.pool(), organization).await?.is_some() {
        return current(state.pool(), organization, examination).await;
    }
    let mut transaction = organization_transaction(state.pool(), organization).await?;
    let published = super::lock(&mut transaction, examination)
        .await?
        .ok_or_else(|| unknown(examination))?;
    let delivery = match (published.state, &published.delivery) {
        (ExaminationState::Closed, _) => {
            return Ok(Json(viewed(&mut transaction, published).await?));
        }
        (ExaminationState::Published, Some(delivery)) => delivery.clone(),
        _ => return Err(not_published(examination)),
    };
    kernel_requests::insert(
        &mut transaction,
        organization,
        examination,
        Asked::Close,
        actor,
    )
    .await?;
    let client = kernel::client_in(&state, &mut transaction, organization).await?;
    transaction.commit().await?;
    ask(&client, examination, &delivery)
        .await
        .map_err(|error| kernel::failure(&error))?;
    act_once(
        &state.database,
        organization,
        actor,
        Access::Scope(Scope::ExaminationsWrite),
        &once,
        examination.to_string(),
        async |transaction| {
            let Some(closed) = record(transaction, organization, examination).await? else {
                let closed = current_in(transaction, examination).await?;
                return Ok(Changed::unchanged(Json(closed)));
            };
            let event = closed.examination.event(EventType::ExaminationClosed);
            Ok(Changed::new(
                Json(viewed(transaction, closed.examination).await?),
                AuditRecord::new(CLOSE, &examination),
                vec![event],
            )
            .notifying(closed.entries.into_iter().map(Subject::Entry)))
        },
        async |transaction| Ok(Json(current_in(transaction, examination).await?)),
    )
    .await
}
