//! The deletion of a closed examination, with everything that refers to it
//! and its delivery in the kernel, whose attempts and results go with it: at
//! a request, or once its [retention] has passed, when the candidate
//! records it leaves without an entry and in no group are erased with it.
//! The kernel is asked first, and the examination deleted once it has
//! deleted the delivery. In whose name is stored before the kernel is
//! asked, so that the queue's worker, as work of the kind
//! [`Kind::Deletions`](crate::queue::Kind::Deletions), deletes an
//! examination whose delivery is gone though the answer was lost. The
//! module owns no table.

use axum::extract::State;
use axum::http::StatusCode;
use provatia_kernel_client::{Client, DeliveryId, ProblemCode, RequestError};
use provatia_service::sealing::SealingKeys;
use serde_json::json;
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;

use super::endpoints::unknown;
use super::kernel_requests::{self, Asked, KernelRequest};
use super::{ExaminationState, closing, entries, retention};
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, change};
use crate::api::kernel;
use crate::api::path_id::PathId;
use crate::api::problem::{ApiError, Code, KernelProblems, Problem, StaffUnauthenticatedProblem};
use crate::candidates::{self, erasures};
use crate::database::organization_transaction;
use crate::id::{ExaminationId, OrganizationId};
use crate::kernel::{Kernel, SETTLING_TIME, TenantError, unless_refused};
use crate::records::event_type::EventType;
use crate::records::{self, Actor, AuditRecord, Event};
use crate::staff::assignments;
use crate::state::ApiState;

/// The action of the audit record of a deletion a request asks for.
const DELETED: &str = "examination.delete";

/// The examinations whose retention has passed that one run of the queue's
/// worker begins to delete at most, so that it ends before it is cut off,
/// and other work of its organisation follows. Chosen, not measured.
const EXPIRED_AT_ONCE: i64 = 10;

/// Has the kernel delete `delivery`, the delivery of the closed examination
/// `examination`, with its attempts and their results, once none is open: an
/// attempt the kernel has not completed since the close is terminated. A
/// delivery the kernel does not hold is deleted already.
///
/// # Errors
///
/// Returns the kernel's refusal, or the failure of a request to it.
pub async fn ask(
    client: &Client,
    examination: ExaminationId,
    delivery: &DeliveryId,
) -> Result<(), RequestError> {
    let deleted = async {
        closing::terminate_attempts(client, examination, delivery).await?;
        client.delete_delivery(delivery).await
    }
    .await;
    match deleted {
        Err(error) if !error.is_refused_with(&ProblemCode::NotFound) => Err(error),
        _ => Ok(()),
    }
}

/// Deletes the examination `examination` with everything that refers to it,
/// and returns the records of that, the audit record of `action`; `None`
/// when it does not exist.
///
/// # Errors
///
/// Returns the database's error.
async fn record(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    action: &'static str,
) -> Result<Option<(AuditRecord, Event)>, sqlx::Error> {
    let deleted = super::delete(transaction, examination).await?;
    Ok(deleted.then(|| {
        let event = Event {
            kind: EventType::ExaminationDeleted,
            resource: examination.to_string(),
            state: json!({}),
        };
        (AuditRecord::new(action, &examination), event)
    }))
}

/// Deletes the closed examinations of `organization` whose retention has
/// passed, a bounded number at once, and settles each deletion asked
/// for: one a request asked for [`SETTLING_TIME`] ago or earlier, whose
/// request is no longer at work, and one the retention began before a
/// failure. The kernel is asked with a client of its tenant from `kernel`,
/// whose API credential opens with `key`. A deletion the kernel refuses is
/// logged, and tried again by the next run.
///
/// # Errors
///
/// Returns the failure of the database, of the credential, or of the
/// kernel itself, which would fail every deletion.
pub async fn delete_due(
    pool: &PgPool,
    kernel: &Kernel,
    key: &SealingKeys,
    organization: OrganizationId,
) -> Result<(), TenantError> {
    let now = OffsetDateTime::now_utc();
    let mut transaction = organization_transaction(pool, organization).await?;
    for (examination, set_by) in
        retention::list_passed(&mut transaction, now, EXPIRED_AT_ONCE).await?
    {
        let actor = Actor::StaffMember(set_by);
        kernel_requests::insert(
            &mut transaction,
            organization,
            examination,
            Asked::Expiry,
            actor,
        )
        .await?;
    }
    let mut requested = kernel_requests::list(&mut transaction, Asked::Deletion).await?;
    let expired = kernel_requests::list(&mut transaction, Asked::Expiry).await?;
    transaction.commit().await?;
    requested.retain(|request| request.asked_at + SETTLING_TIME <= now);
    if requested.is_empty() && expired.is_empty() {
        return Ok(());
    }
    let client = kernel.client(pool, key, organization).await?;
    let asked = requested
        .iter()
        .map(|request| (request, Asked::Deletion))
        .chain(expired.iter().map(|request| (request, Asked::Expiry)));
    for (request, asked) in asked {
        let done = settle(pool, &client, organization, request, asked).await;
        unless_refused(
            done,
            "the kernel refused the deletion of an examination, which the next run tries again",
            ("examination", json!(request.examination.to_string())),
        )?;
    }
    Ok(())
}

/// When the first deletion of an examination of the organisation
/// `transaction` acts for is due, or `None` when none is.
///
/// # Errors
///
/// Returns the database's error.
pub async fn load_due(
    transaction: &mut PgConnection,
) -> Result<Option<OffsetDateTime>, sqlx::Error> {
    Ok([
        kernel_requests::load_due(transaction, Asked::Deletion).await?,
        kernel_requests::load_due(transaction, Asked::Expiry).await?,
        retention::load_due(transaction).await?,
    ]
    .into_iter()
    .flatten()
    .min())
}

/// Settles `request`, which asked for `asked`. The delivery of an
/// examination whose retention has passed still is deleted; of any other the
/// examination is deleted when the kernel holds its delivery no more, and
/// the request is dropped when it does: one a staff member or a client made
/// was answered with a failure and changed nothing, and the retention of an
/// expired one was changed before the kernel carried it out.
async fn settle(
    pool: &PgPool,
    client: &Client,
    organization: OrganizationId,
    request: &KernelRequest,
    asked: Asked,
) -> Result<(), TenantError> {
    let examination = request.examination;
    let mut transaction = organization_transaction(pool, organization).await?;
    let found = super::load(&mut transaction, examination).await?;
    let passes_at = retention::load_passing(&mut transaction, examination).await?;
    transaction.commit().await?;
    let Some(delivery) = found.and_then(|found| found.delivery) else {
        return Ok(());
    };
    let has_passed = passes_at.is_some_and(|passes_at| passes_at <= OffsetDateTime::now_utc());
    if asked == Asked::Expiry && has_passed {
        ask(client, examination, &delivery).await?;
    } else if is_held(client, &delivery).await? {
        let mut transaction = organization_transaction(pool, organization).await?;
        kernel_requests::delete(&mut transaction, request.id).await?;
        return Ok(transaction.commit().await?);
    }
    let mut transaction = organization_transaction(pool, organization).await?;
    let (records, events) = if asked == Asked::Expiry {
        record_expiry(&mut transaction, organization, examination).await?
    } else {
        let deleted = record(&mut transaction, examination, DELETED).await?;
        deleted.into_iter().unzip()
    };
    records::write(
        &mut transaction,
        organization,
        request.actor,
        &records,
        &events,
    )
    .await?;
    transaction.commit().await?;
    Ok(())
}

/// Whether the kernel holds `delivery`.
async fn is_held(client: &Client, delivery: &DeliveryId) -> Result<bool, RequestError> {
    match client.get_delivery(delivery).await {
        Ok(_) => Ok(true),
        Err(error) if error.is_refused_with(&ProblemCode::NotFound) => Ok(false),
        Err(error) => Err(error),
    }
}

/// Deletes the examination `examination` of `organization` as [`record`]
/// does, and erases each candidate record it leaves without an entry and in
/// no group, and returns the records of both; none when another deletion was
/// first.
async fn record_expiry(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    examination: ExaminationId,
) -> Result<(Vec<AuditRecord>, Vec<Event>), sqlx::Error> {
    super::lock(transaction, examination).await?;
    let entered = entries::list_candidate_records(transaction, examination).await?;
    let Some((expired, event)) = record(transaction, examination, "examination.expire").await?
    else {
        return Ok((Vec::new(), Vec::new()));
    };
    let left = candidates::delete_left(transaction, &entered).await?;
    erasures::insert_each(transaction, organization, &left).await?;
    let erased = left
        .iter()
        .map(|(record, _)| AuditRecord::new("candidate.expire", record));
    Ok((
        std::iter::once(expired).chain(erased).collect(),
        vec![event],
    ))
}

#[utoipa::path(
    delete,
    path = "/examinations/{examination}",
    operation_id = "delete_examination",
    tag = "examinations",
    summary = "Delete an examination",
    description = "Deletes a draft, at a request with `examinations:write`, or a closed examination, at one with \
                   `records:delete`, with its entries, access codes, and marks, and with its delivery in the \
                   kernel, whose attempts and results go with it. Its audit records and events stay. In \
                   an examination with rooms, an invigilator or a coordinator who is not an administrator deletes it \
                   only with an assignment to the whole of it.",
    params(("examination" = ExaminationId, Path, description = "The examination")),
    responses(
        (status = 204, description = "The examination is deleted"),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        StaffUnauthenticatedProblem,
        (status = 403, description = "The staff session or the platform credential lacks `examinations:write`, or for a closed examination `records:delete`: `missing_scope`; or, in an examination with rooms, no assignment of the staff member covers every room: `not_assigned`; or the request comes from another origin than the assessment platform's: `cross_origin_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No examination of the organisation has the identifier, or it names another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The examination is published: `examination_published`", body = Problem, content_type = "application/problem+json"),
        KernelProblems,
    ),
    security(("staff_session" = ["examinations:write"]), ("platform_credential" = ["examinations:write"]), ("staff_session" = ["records:delete"]), ("platform_credential" = ["records:delete"])),
)]
pub(crate) async fn delete(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    PathId(examination): PathId<ExaminationId>,
) -> Result<StatusCode, ApiError> {
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let pool = state.pool();
    let mut transaction = organization_transaction(pool, organization).await?;
    let found = super::load(&mut transaction, examination).await?;
    transaction.commit().await?;
    let closed = found
        .as_ref()
        .is_some_and(|found| found.state == ExaminationState::Closed);
    let scope = if closed {
        Scope::RecordsDelete
    } else {
        Scope::ExaminationsWrite
    };
    assignments::authorize_whole(pool, organization, actor, scope, examination).await?;
    let found = found.ok_or_else(|| unknown(examination))?;
    if let (ExaminationState::Closed, Some(delivery)) = (found.state, &found.delivery) {
        let mut transaction = organization_transaction(pool, organization).await?;
        kernel_requests::insert(
            &mut transaction,
            organization,
            examination,
            Asked::Deletion,
            actor,
        )
        .await?;
        let client = kernel::client_in(&state, &mut transaction, organization).await?;
        transaction.commit().await?;
        ask(&client, examination, delivery)
            .await
            .map_err(|error| kernel::failure(&error))?;
    }
    change(
        &state.database,
        organization,
        actor,
        Access::Scope(scope),
        async |transaction| {
            let locked = super::lock(transaction, examination)
                .await?
                .ok_or_else(|| unknown(examination))?;
            if locked.state == ExaminationState::Published || locked.state != found.state {
                return Err(ApiError::new(
                    Code::ExaminationPublished,
                    format!("the examination {examination} is published, so it is not deleted"),
                ));
            }
            let (audited, event) = record(transaction, examination, DELETED)
                .await?
                .ok_or_else(|| unknown(examination))?;
            Ok(Changed::new(StatusCode::NO_CONTENT, audited, vec![event]))
        },
    )
    .await
}
