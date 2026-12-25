//! The end of admission and the close of an examination, whose states and
//! delivery the examination's own modules hold. At `closes_at` the waiting
//! entries with no open attempt are refused, those admitted with none are
//! admitted no longer, and once no attempt is open the
//! examination is closed, both by the queue's worker, as work of the kind
//! [`Kind::Closes`]. It is closed as well when a request asks for it, and, by
//! the follower of the kernel's event log, when the kernel has closed its
//! delivery at `ends_at`.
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
use provatia_kernel_client::{Client, DeliveryId, DeliveryState, ProblemCode, RequestError};
use provatia_service::sealing::SealingKeys;
use serde_json::json;
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;

use super::endpoints::{ExaminationView, current, found, not_published, unknown};
use super::entries::{self, Entry};
use super::kernel_requests::{self, Asked, KernelRequest};
use super::{Examination, ExaminationState, ResultsReleased, retention};
use crate::access::Scope;
use crate::admission::{self, entry_tokens};
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, act_once};
use crate::api::idempotency::IdempotencyKey;
use crate::api::kernel;
use crate::api::path_id::PathId;
use crate::api::problem::{
    ApiError, ExaminationsWriteWholeChangeProblems, KernelProblems, Problem,
};
use crate::cohort_scoring;
use crate::database::{Database, organization_transaction};
use crate::id::{EntryId, ExaminationId, OrganizationId};
use crate::kernel::{
    Kernel, REQUESTS_AT_ONCE, SETTLING_TIME, TenantError, open_attempts, unless_refused,
};
use crate::notifications::Subject;
use crate::queue::{self, Kind};
use crate::records::event_type::EventType;
use crate::records::{self, Actor, AuditRecord, Event};
use crate::results::ranks;
use crate::staff::assignments;
use crate::state::ApiState;

/// How long after `closes_at` the waiting entries are refused, so that a
/// start the kernel was asked for before it is recorded first. With the
/// 15 seconds between two looks of the queue's worker, it is within the 60
/// seconds `specs/platform/examinations` "End of admission" allows. Chosen,
/// not measured.
pub(super) const ADMISSION_AT_WORK: Duration = Duration::from_secs(10);

/// What the close of an examination changed.
#[derive(Debug)]
pub struct Closed {
    /// The examination, closed.
    pub examination: Examination,
    /// The events of the close: the examination's, and one for each entry
    /// that waited or was admitted with no open attempt.
    pub events: Vec<Event>,
    /// The entries whose waiting requests the close wakes, whatever their
    /// state: each that a browser may be following.
    pub entries: Vec<EntryId>,
}

/// Has the kernel close `delivery`, the delivery of `examination`, which
/// starts no attempt from then on, and terminate each attempt still open.
///
/// # Errors
///
/// Returns the kernel's refusal, or the failure of a request to it.
pub async fn ask(
    client: &Client,
    examination: ExaminationId,
    delivery: &DeliveryId,
) -> Result<(), RequestError> {
    client
        .close_delivery(delivery, &format!("{examination}-close"))
        .await?;
    terminate_attempts(client, examination, delivery).await
}

/// Has the kernel terminate each attempt of `delivery`, the delivery of
/// `examination`, still open.
///
/// # Errors
///
/// Returns the kernel's refusal, or the failure of a request to it.
pub async fn terminate_attempts(
    client: &Client,
    examination: ExaminationId,
    delivery: &DeliveryId,
) -> Result<(), RequestError> {
    let open = open_attempts::list_to_close(client, delivery).await?;
    stream::iter(open)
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

/// Closes the published examination `examination`, whose delivery the
/// kernel has closed, with what was asked of the kernel for it settled; the
/// entries that wait are refused, one that waited while its attempt was
/// open is completed with the attempt, and one admitted with no open
/// attempt is admitted no longer. `None` when it is not published.
///
/// # Errors
///
/// Returns the database's error.
pub async fn record(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<Option<Closed>, sqlx::Error> {
    let Some(closed) = super::update_state(
        transaction,
        examination,
        ExaminationState::Published,
        ExaminationState::Closed,
    )
    .await?
    else {
        return Ok(None);
    };
    kernel_requests::delete_by_examination(transaction, examination).await?;
    cohort_scoring::make_due(transaction, &[examination]).await?;
    if closed.results_released == ResultsReleased::AtCompletion && closed.candidates_may_cancel {
        // The results not chosen are kept, and released
        // (`specs/platform/results` "Release at completion").
        queue::insert(transaction, Kind::Releases, OffsetDateTime::now_utc()).await?;
    }
    let mut events = vec![closed.event(EventType::ExaminationClosed)];
    let completed = admission::complete_waiting(transaction, examination).await?;
    events.extend(completed.iter().map(Entry::completed_event));
    events.extend(end_admission_of(transaction, examination).await?.1);
    // The close ends the choice of a result, which a rank waits for.
    ranks::update(transaction, examination).await?;
    retention::queue_first(transaction).await?;
    Ok(Some(Closed {
        examination: closed,
        events,
        entries: entry_tokens::list_followed(transaction, examination).await?,
    }))
}

/// Refuses the entries of `examination` that wait or are admitted with no
/// open attempt, and returns them with the event of each.
async fn end_admission_of(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<(Vec<EntryId>, Vec<Event>), sqlx::Error> {
    Ok(admission::end_admission(transaction, examination)
        .await?
        .into_iter()
        .map(|(entry, state)| (entry, admission::refused_event(examination, entry, state)))
        .unzip())
}

/// Ends the admission of each examination of `organization` whose
/// `closes_at` has passed, and carries out each close that is due: of one
/// with no attempt open after it, and one a request asked for and did not
/// record. The kernel is asked with a client of its tenant from `kernel`,
/// whose API credential opens with `key`. A close the kernel refuses is
/// logged, and tried again by the next run.
///
/// # Errors
///
/// Returns the failure of the database, of the credential, or of the
/// kernel itself, which would fail every close.
pub async fn close_due(
    database: &Database,
    kernel: &Kernel,
    key: &SealingKeys,
    organization: OrganizationId,
) -> Result<(), TenantError> {
    let pool = database.pool();
    let ended_by = OffsetDateTime::now_utc() - ADMISSION_AT_WORK;
    let mut transaction = organization_transaction(pool, organization).await?;
    let ended = super::list_closing_by(&mut transaction, ended_by).await?;
    transaction.commit().await?;
    for examination in ended {
        end_admission(database, organization, examination, ended_by).await?;
    }
    let mut transaction = organization_transaction(pool, organization).await?;
    let closes = kernel_requests::list(&mut transaction, Asked::Close).await?;
    transaction.commit().await?;
    if closes.is_empty() {
        return Ok(());
    }
    let client = kernel.client(pool, key, organization).await?;
    for close in &closes {
        let done = settle(database, &client, organization, close).await;
        unless_refused(
            done,
            "the kernel refused to close an examination, which the next run tries again",
            ("examination", json!(close.examination.to_string())),
        )?;
    }
    Ok(())
}

/// When the first end of admission or close of the organisation
/// `transaction` acts for is due, or `None` when none is. An examination
/// whose admission has ended and an attempt of which is open is due once the
/// last is completed, which the follower of the kernel's event log queues.
///
/// # Errors
///
/// Returns the database's error.
pub async fn load_due(
    transaction: &mut PgConnection,
) -> Result<Option<OffsetDateTime>, sqlx::Error> {
    let now = OffsetDateTime::now_utc();
    let ended_by = now - ADMISSION_AT_WORK;
    let ending = super::storage::load_closes_after(transaction, ended_by).await?;
    let asked = kernel_requests::load_due(transaction, Asked::Close).await?;
    let ended = super::list_closing_by(transaction, ended_by).await?;
    let open = entries::list_with_open_attempt(transaction, &ended).await?;
    // One whose close is asked for is due then, and by now at the latest.
    let closable = ended.iter().any(|ended| !open.contains(ended));
    Ok([
        ending.map(|closes_at| closes_at + ADMISSION_AT_WORK),
        asked,
        (closable && asked.is_none()).then_some(now),
    ]
    .into_iter()
    .flatten()
    .min())
}

/// Queues the close of the examinations of `entries`, of the organisation
/// `transaction` acts for, an attempt of each of which is completed, when the
/// admission to one of them has ended: the attempt may have been the last it
/// waited for.
///
/// # Errors
///
/// Returns the database's error.
pub async fn queue_after_completions(
    transaction: &mut PgConnection,
    examinations: &[ExaminationId],
) -> Result<(), sqlx::Error> {
    let now = OffsetDateTime::now_utc();
    if super::load_any_closing_by(transaction, examinations, now).await? {
        queue::insert(transaction, Kind::Closes, now).await?;
    }
    Ok(())
}

/// Refuses the entries of `examination` that wait or are admitted with no
/// open attempt, when it is published and its `closes_at` is at or before
/// `ended_by`, and asks for its close once none of its attempts is open.
async fn end_admission(
    database: &Database,
    organization: OrganizationId,
    examination: ExaminationId,
    ended_by: OffsetDateTime,
) -> Result<(), sqlx::Error> {
    let mut transaction = organization_transaction(database.pool(), organization).await?;
    let ended = super::lock(&mut transaction, examination)
        .await?
        .is_some_and(|locked| {
            locked.state == ExaminationState::Published && locked.window.closes_at() <= ended_by
        });
    if !ended {
        return Ok(());
    }
    let (refused, events) = end_admission_of(&mut transaction, examination).await?;
    if !entries::load_open_attempt(&mut transaction, examination).await?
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
    let actor = Actor::AssessmentPlatform;
    records::write(&mut transaction, organization, actor, &[], &events).await?;
    transaction.commit().await?;
    database.notify_committed(refused.into_iter().map(Subject::Entry).collect());
    Ok(())
}

/// Carries out the close `close`, recorded with who asked for it. One a
/// request asked for is left to it for [`SETTLING_TIME`], while it may be at
/// work, and dropped when the kernel has not closed the delivery by then,
/// since the request was answered with a failure and changed nothing. An
/// attempt still open in the kernel when none is in the assessment platform
/// was started for a start that recorded none.
async fn settle(
    database: &Database,
    client: &Client,
    organization: OrganizationId,
    close: &KernelRequest,
) -> Result<(), TenantError> {
    let pool = database.pool();
    let asked_by_request = close.actor != Actor::AssessmentPlatform;
    if asked_by_request && close.asked_at + SETTLING_TIME > OffsetDateTime::now_utc() {
        return Ok(());
    }
    let Some(delivery) = load_delivery(pool, organization, close.examination).await? else {
        return Ok(());
    };
    if asked_by_request && client.get_delivery(&delivery).await?.state == DeliveryState::Open {
        let mut transaction = organization_transaction(pool, organization).await?;
        kernel_requests::delete(&mut transaction, close.id).await?;
        transaction.commit().await?;
        return Ok(());
    }
    ask(client, close.examination, &delivery).await?;
    let mut transaction = organization_transaction(pool, organization).await?;
    let Some(closed) = record(&mut transaction, close.examination).await? else {
        return Ok(());
    };
    let audited =
        asked_by_request.then(|| AuditRecord::new("examination.close", &close.examination));
    records::write(
        &mut transaction,
        organization,
        close.actor,
        audited.as_slice(),
        &closed.events,
    )
    .await?;
    transaction.commit().await?;
    database.notify_committed(closed.entries.into_iter().map(Subject::Entry).collect());
    Ok(())
}

/// The delivery of `examination`, of `organization`, if it has one.
async fn load_delivery(
    pool: &PgPool,
    organization: OrganizationId,
    examination: ExaminationId,
) -> Result<Option<DeliveryId>, sqlx::Error> {
    let mut transaction = organization_transaction(pool, organization).await?;
    let found = super::load(&mut transaction, examination).await?;
    transaction.commit().await?;
    Ok(found.and_then(|found| found.delivery))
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
                   with an assignment to the whole of it. An examination also closes by itself, at its `ends_at`, or \
                   after its `closes_at` once none of its attempts is open.",
    params(("examination" = ExaminationId, Path, description = "The examination"), IdempotencyKey),
    responses(
        (status = 200, description = "The examination, closed", body = ExaminationView),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        ExaminationsWriteWholeChangeProblems,
        (status = 404, description = "No examination of the organisation has the identifier, or it names another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The examination is a draft: `examination_not_published`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The `Idempotency-Key` header is invalid: `invalid_request`, or names another request: `idempotency_key_reused`", body = Problem, content_type = "application/problem+json"),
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
        (ExaminationState::Closed, _) => return Ok(Json(published.into())),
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
            let Some(closed) = record(transaction, examination).await? else {
                let closed = found(transaction, examination).await?;
                return Ok(Changed::unchanged(Json(closed.into())));
            };
            Ok(Changed::new(
                Json(closed.examination.into()),
                AuditRecord::new("examination.close", &examination),
                closed.events,
            )
            .notifying(closed.entries.into_iter().map(Subject::Entry)))
        },
        async |transaction| Ok(Json(found(transaction, examination).await?.into())),
    )
    .await
}
