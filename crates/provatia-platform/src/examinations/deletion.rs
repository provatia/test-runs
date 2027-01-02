//! The deletion of an examination, with everything that refers to it and, of a
//! closed one, its delivery in the kernel, whose attempts and results go with
//! it: at a request, or once its [retention] has passed, when the candidate
//! records it leaves without an entry and in no group are erased with it. The
//! kernel is asked first, and the examination deleted once it has deleted the
//! delivery. In whose name is stored before the kernel is asked, so that the
//! queue's worker, as work of the kind [`Kind::Deletions`], deletes an
//! examination whose delivery is gone though the answer was lost.
//!
//! One transaction deletes the examination for every reader, however many
//! entries it has ([`Deletion::insert`]). Its rows are removed after that,
//! some entries a transaction ([`Deletion::remove`]): by the request, which
//! goes on for [`RUN`], and by the worker, which removes what is left. The
//! module owns the table `examination_deletions`.

use std::time::Duration;

use axum::extract::State;
use axum::http::StatusCode;
use provatia_api::IfMatch;
use provatia_kernel_client::{Client, DeliveryId, ProblemCode, RequestError};
use provatia_service::log;
use serde_json::json;
use sqlx::PgConnection;
use time::OffsetDateTime;
use tokio::time::Instant;

use super::changes::entity_tag;
use super::endpoints::unknown;
use super::kernel_requests::{self, Asked, KernelRequest};
use super::{Examination, ExaminationState, closing, entries, retention};
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, change, held_scopes};
use crate::api::kernel;
use crate::api::path_id::PathId;
use crate::api::problem::{ApiError, Code, KernelProblems};
use crate::candidates::{self, erasures, photos};
use crate::database::{organization_transaction, read_time};
use crate::id::{ExaminationId, OrganizationId};
use crate::kernel::{Tenant, TenantError};
use crate::queue::{self, Kind};
use crate::records::event_type::EventType;
use crate::records::{self, Actor, AuditRecord, Event};
use crate::staff::assignments;
use crate::state::ApiState;

/// The examinations whose retention has passed that one run of the queue's
/// worker begins to delete at most, so that it ends before it is cut off,
/// and other work of its organisation follows. Chosen, not measured.
const EXPIRED_AT_ONCE: i64 = 10;

/// How many entries one transaction removes at most, with every row that
/// refers to them: less than a second's work, for which it holds their
/// candidate records.
const ENTRIES_AT_ONCE: i64 = 1_000;

/// How long a request, or one run of the queue's worker, goes on removing the
/// rows of deleted examinations. Chosen, not measured.
const RUN: Duration = Duration::from_secs(5);

/// What the kernel is asked for that deletes an examination.
const ASKED: [Asked; 2] = [Asked::Deletion, Asked::Expiry];

/// Has the kernel delete `delivery`, the delivery of the closed examination
/// `examination`, with its attempts and their results, once none is open: an
/// attempt the kernel has not completed since the close is terminated. A
/// delivery the kernel does not hold is deleted already.
pub(crate) async fn ask(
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

/// An examination that is deleted while rows of it are left.
#[derive(Debug, sqlx::FromRow)]
struct Deletion {
    #[sqlx(rename = "examination_id")]
    examination: ExaminationId,
    /// In whose name.
    #[sqlx(flatten)]
    actor: Actor,
    /// Whether its retention had passed, so that the candidate records it
    /// leaves without an entry and in no group are erased with it.
    expired: bool,
}

impl Deletion {
    /// Deletes the examination, which `transaction` has locked, for every
    /// reader, and returns the records of that; `None` when another deletion
    /// was first.
    async fn insert(
        &self,
        transaction: &mut PgConnection,
        organization: OrganizationId,
    ) -> Result<Option<(AuditRecord, Event)>, sqlx::Error> {
        let inserted = sqlx::query(
            "INSERT INTO examination_deletions
               (organization_id, examination_id, expired, actor, actor_id)
             VALUES ($1, $2, $3, $4, $5)
             ON CONFLICT DO NOTHING",
        )
        .bind(organization)
        .bind(self.examination)
        .bind(self.expired)
        .bind(self.actor.kind())
        .bind(self.actor.id())
        .execute(&mut *transaction)
        .await?;
        if inserted.rows_affected() == 0 {
            return Ok(None);
        }
        // Read with each staff member, and refused in a change of theirs where
        // no examination is found.
        assignments::delete_by_examination(transaction, self.examination).await?;
        kernel_requests::delete_by_examination(transaction, self.examination).await?;
        queue::insert_after(transaction, Kind::Deletions, Duration::ZERO).await?;
        let action = if self.expired {
            "examination.expire"
        } else {
            "examination.delete"
        };
        let event = Event {
            kind: EventType::ExaminationDeleted,
            resource: self.examination.to_string(),
            state: json!({}),
        };
        Ok(Some((AuditRecord::new(action, &self.examination), event)))
    }

    /// Removes what is left of the examination, of `tenant`, until `until`.
    async fn remove(&self, tenant: &Tenant, until: Instant) -> Result<(), sqlx::Error> {
        while Instant::now() < until && self.remove_next(tenant).await? {}
        Ok(())
    }

    /// Removes [`ENTRIES_AT_ONCE`] of the entries left, or, when none is, the
    /// examination, and returns whether something of it is left. Two that
    /// remove the same entries wait for each other at their candidate records,
    /// and the later finds the entries gone.
    async fn remove_next(&self, tenant: &Tenant) -> Result<bool, sqlx::Error> {
        let mut transaction = tenant.begin().await?;
        let left = entries::list_first(&mut transaction, self.examination, ENTRIES_AT_ONCE).await?;
        if left.is_empty() {
            // First, since no statement finds the examination while it stands.
            sqlx::query("DELETE FROM examination_deletions WHERE examination_id = $1")
                .bind(self.examination)
                .execute(&mut *transaction)
                .await?;
            super::delete(&mut transaction, self.examination).await?;
            transaction.commit().await?;
            return Ok(false);
        }
        // Before the entries, as the erasure of a record reaches them.
        let entered = candidates::lock_entered(&mut transaction, &left).await?;
        photos::update_due(&mut transaction, self.examination, Some(&left)).await?;
        entries::delete(&mut transaction, &left).await?;
        if self.expired {
            let organization = tenant.organization;
            let erased = candidates::delete_left(&mut transaction, &entered).await?;
            erasures::insert_each(&mut transaction, organization, &erased).await?;
            let audited: Vec<AuditRecord> = erased
                .iter()
                .map(|(record, _)| AuditRecord::new("candidate.expire", record))
                .collect();
            records::write(&mut transaction, organization, self.actor, &audited, &[]).await?;
        }
        transaction.commit().await?;
        Ok(true)
    }
}

/// Deletes the closed examinations of `tenant` whose retention has passed, a
/// bounded number at once, settles each deletion asked for, one whose request
/// is no longer at work and one the retention began before a failure, and
/// removes what is left of the examinations deleted, for [`RUN`] at most.
///
/// # Errors
///
/// As [`Tenant::each`].
pub async fn delete_due(tenant: &Tenant) -> Result<(), TenantError> {
    let mut transaction = tenant.begin().await?;
    for (examination, set_by) in retention::list_passed(&mut transaction, EXPIRED_AT_ONCE).await? {
        let actor = Actor::StaffMember(set_by);
        kernel_requests::insert(
            &mut transaction,
            tenant.organization,
            examination,
            Asked::Expiry,
            actor,
        )
        .await?;
    }
    let requests = kernel_requests::list_due(&mut transaction, &ASKED).await?;
    transaction.commit().await?;
    let named = |request: &KernelRequest| request.examination.to_string();
    let settled = tenant.each(Kind::Deletions, requests, named, settle).await;
    // Though the kernel answers none, since the rows wait for no answer.
    let left: Vec<Deletion> = tenant
        .read(async |transaction| {
            sqlx::query_as(
                "SELECT examination_id, expired, actor, actor_id FROM examination_deletions
                 ORDER BY examination_id",
            )
            .fetch_all(transaction)
            .await
        })
        .await?;
    let until = Instant::now() + RUN;
    for deletion in left {
        deletion.remove(tenant, until).await?;
    }
    settled
}

/// When the first deletion of an examination of the organisation
/// `transaction` acts for is due, or `None` when none is: now, while rows of a
/// deleted one are left.
///
/// # Errors
///
/// Returns the database's error.
pub async fn load_due(
    transaction: &mut PgConnection,
) -> Result<Option<OffsetDateTime>, sqlx::Error> {
    let left = sqlx::query_scalar("SELECT now() WHERE EXISTS (SELECT FROM examination_deletions)")
        .fetch_optional(&mut *transaction)
        .await?;
    Ok([
        left,
        kernel_requests::load_due(transaction, &ASKED).await?,
        retention::load_due(transaction).await?,
    ]
    .into_iter()
    .flatten()
    .min())
}

/// Settles `request`. The delivery of an examination whose retention has
/// passed still is deleted; of any other the examination is deleted when the
/// kernel holds its delivery no more, and the request is dropped when it
/// does: one a staff member or a client made was answered with a failure and
/// changed nothing, and the retention of an expired one was changed before the
/// kernel carried it out.
async fn settle(tenant: &Tenant, request: &KernelRequest) -> Result<(), TenantError> {
    let examination = request.examination;
    let mut transaction = tenant.begin().await?;
    let found = super::load(&mut transaction, examination).await?;
    let passes_at = retention::load_passing(&mut transaction, examination).await?;
    let now = read_time(&mut *transaction).await?;
    transaction.commit().await?;
    let Some(delivery) = found.and_then(|found| found.delivery) else {
        return Ok(());
    };
    let has_passed = passes_at.is_some_and(|passes_at| passes_at <= now);
    let client = tenant.client().await?;
    if request.asked == Asked::Expiry && has_passed {
        ask(client, examination, &delivery).await?;
    } else if is_held(client, &delivery).await? {
        let mut transaction = tenant.begin().await?;
        kernel_requests::delete(&mut transaction, request.id).await?;
        return Ok(transaction.commit().await?);
    }
    let deletion = Deletion {
        examination,
        actor: request.actor,
        expired: request.asked == Asked::Expiry,
    };
    let organization = tenant.organization;
    let mut transaction = tenant.begin().await?;
    if super::lock(&mut transaction, examination).await?.is_some()
        && let Some((audited, event)) = deletion.insert(&mut transaction, organization).await?
    {
        let audited = if deletion.expired {
            audited
        } else {
            audited.asked_at(request.asked_at)
        };
        records::write(
            &mut transaction,
            organization,
            request.actor,
            &[audited],
            &[event],
        )
        .await?;
        transaction.commit().await?;
    }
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
                   only with an assignment to the whole of it. With `If-Match`, it is deleted only as its client \
                   read it: neither changed since, nor published and closed, nor one of its results released. \
                   An entry added since does not hold it back.",
    params(
        ("examination" = ExaminationId, Path, description = "The examination"),
        ("If-Match" = Option<String>, Header, nullable = false, description = "The `ETag` of the examination as the client read it; without it, the examination is deleted as it is"),
    ),
    responses(
        (status = 204, description = "The examination is deleted"),
        (status = 403, description = "the staff session or the platform credential lacks `examinations:write`, or for a closed examination `records:delete`: `missing_scope`; or no assignment of the staff member covers every room, in an examination with rooms: `not_assigned`"),
        (status = 409, description = "The examination is published: `examination_published`"),
        KernelProblems,
    ),
    security(("staff_session" = ["examinations:write"]), ("platform_credential" = ["examinations:write"]), ("staff_session" = ["records:delete"]), ("platform_credential" = ["records:delete"])),
)]
pub(crate) async fn delete(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    PathId(examination): PathId<ExaminationId>,
    if_match: IfMatch,
) -> Result<StatusCode, ApiError> {
    let read = if_match.given();
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let pool = state.pool();
    let mut transaction = organization_transaction(pool, organization).await?;
    let found = super::load(&mut transaction, examination).await?;
    let scope = match found.as_ref().map(|found| found.state) {
        Some(ExaminationState::Closed) => Scope::RecordsDelete,
        Some(ExaminationState::Draft) => Scope::ExaminationsWrite,
        // Either scope learns that it is gone, or published.
        _ => {
            let held = held_scopes(&mut transaction, actor).await?;
            if held.contains(&Scope::RecordsDelete) {
                Scope::RecordsDelete
            } else {
                Scope::ExaminationsWrite
            }
        }
    };
    transaction.commit().await?;
    assignments::authorize_whole(pool, organization, actor, scope, examination).await?;
    let found = found.ok_or_else(|| unknown(examination))?;
    let refuse_changed = |held: &Examination| {
        read.as_ref()
            .map_or(Ok(()), |read| read.check(&entity_tag(held)))
    };
    refuse_changed(&found)?;
    if let (ExaminationState::Closed, Some(delivery)) = (found.state, &found.delivery) {
        let mut transaction = organization_transaction(pool, organization).await?;
        let locked = super::lock(&mut transaction, examination)
            .await?
            .ok_or_else(|| unknown(examination))?;
        refuse_changed(&locked)?;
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
    let deletion = Deletion {
        examination,
        actor,
        expired: false,
    };
    let deleted = change(
        &state.database,
        organization,
        actor,
        Access::Scope(scope),
        async |transaction| {
            let locked = super::lock(transaction, examination)
                .await?
                .ok_or_else(|| unknown(examination))?;
            // The results of a closed one are gone by now, whatever a colleague
            // changed since the kernel was asked.
            if found.state != ExaminationState::Closed {
                refuse_changed(&locked)?;
            }
            if locked.state == ExaminationState::Published || locked.state != found.state {
                return Err(ApiError::new(
                    Code::ExaminationPublished,
                    format!("the examination {examination} is published, so it is not deleted"),
                ));
            }
            let (audited, event) = deletion
                .insert(transaction, organization)
                .await?
                .ok_or_else(|| unknown(examination))?;
            Ok(Changed::new(StatusCode::NO_CONTENT, audited, vec![event]))
        },
    )
    .await?;
    let until = Instant::now() + RUN;
    if let Err(error) = deletion.remove(&state.tenant(organization), until).await {
        log::warning(
            "the rows of a deleted examination wait for the queue",
            [
                ("organization", json!(organization)),
                ("examination", json!(examination)),
                ("error", json!(log::chain(&error))),
            ],
        );
    }
    Ok(deleted)
}
