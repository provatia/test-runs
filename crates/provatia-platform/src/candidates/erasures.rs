//! Erasures of candidate records: a record is deleted with everything that
//! refers to it when its erasure is accepted, and the kernel is asked to erase
//! its candidate identifier until its event log says that the data is removed.
//! The queue's worker asks for each organisation as work of the kind
//! [`Kind::Erasures`], and the follower of the event log completes. The module
//! owns the table `erasures`.

use std::collections::BTreeMap;
use std::time::Duration;

use axum::extract::State;
use axum::http::StatusCode;
use provatia_kernel_client::CandidateId;
use provatia_service::log;
use serde_json::json;
use sqlx::PgConnection;
use time::OffsetDateTime;

use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, change};
use crate::api::path_id::PathId;
use crate::api::problem::ApiError;
use crate::candidates;
use crate::cohort_scoring;
use crate::examinations;
use crate::examinations::entries::{self, EntryQuery};
use crate::id::{CandidateRecordId, EntryId, ErasureId, ExaminationId, OrganizationId};
use crate::kernel::{SETTLING_TIME, Tenant, TenantError};
use crate::notifications::Subject;
use crate::queue::{self, Kind};
use crate::records::AuditRecord;
use crate::results::{ranks, rescoring_changes};
use crate::state::ApiState;

/// How long after a candidate record is deleted the queue first asks the
/// kernel for its erasure, which the request asked for at once. Each later
/// request waits as long as has passed since the deletion, so that the
/// erasures of many candidates, each of which the kernel takes some time to
/// carry out, are asked for a few times. Chosen, not measured.
const FIRST_ASKED_AGAIN: Duration = Duration::from_mins(1);

/// The erasures one run of the queue's worker asks the kernel for at most,
/// so that those of the many candidates of an examination whose retention has
/// passed do not run into its limit, which would count as a failure. Chosen,
/// not measured.
const ASKED_AT_ONCE: i64 = 1000;

/// When an erasure is to be asked of the kernel again, in SQL, with
/// [`FIRST_ASKED_AGAIN`] in seconds as `$1`.
macro_rules! asked_again {
    () => {
        "(coalesce(asked_at, accepted_at)
          + greatest(make_interval(secs => $1), coalesce(asked_at, accepted_at) - accepted_at))"
    };
}

/// An erasure the kernel has not reported complete.
#[derive(Debug, Clone)]
pub struct Erasure {
    /// Its identifier, from which the idempotency keys of its requests to
    /// the kernel are formed.
    pub(crate) id: ErasureId,
    /// The candidate identifier to erase.
    pub(crate) candidate: CandidateId,
    /// Whether [`SETTLING_TIME`] has passed since the candidate record was
    /// deleted, so that no request that had read it can start an attempt.
    settled: bool,
}

/// Records the erasure of `candidate`, the candidate identifier of the
/// deleted candidate record `record` of the organisation `organization`,
/// which `transaction` acts for.
///
/// # Errors
///
/// Returns the database's error.
pub async fn insert(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    record: CandidateRecordId,
    candidate: CandidateId,
) -> Result<Erasure, sqlx::Error> {
    let recorded = insert_each(transaction, organization, &[(record, candidate)]).await?;
    let erasure = recorded
        .into_iter()
        .next()
        .ok_or(sqlx::Error::RowNotFound)?;
    // The candidate's open attempts went with the record, one of which may
    // have been the last an ended examination waited for.
    queue::insert_after(transaction, Kind::Closes, Duration::ZERO).await?;
    Ok(erasure)
}

/// Records the erasure of each candidate identifier of `erased`, given with
/// its deleted candidate record, of the organisation `organization`, which
/// `transaction` acts for.
pub(crate) async fn insert_each(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    erased: &[(CandidateRecordId, CandidateId)],
) -> Result<Vec<Erasure>, sqlx::Error> {
    if erased.is_empty() {
        return Ok(Vec::new());
    }
    let erasures: Vec<Erasure> = erased
        .iter()
        .map(|(_, candidate)| Erasure {
            id: ErasureId::generate(),
            candidate: candidate.clone(),
            settled: false,
        })
        .collect();
    let ids: Vec<ErasureId> = erasures.iter().map(|erasure| erasure.id).collect();
    let records: Vec<CandidateRecordId> = erased.iter().map(|(record, _)| *record).collect();
    let candidates: Vec<&str> = erased
        .iter()
        .map(|(_, candidate)| candidate.as_str())
        .collect();
    sqlx::query(
        "INSERT INTO erasures (organization_id, erasure_id, candidate_record_id, candidate, accepted_at)
         SELECT $1, erasure, record, candidate, now()
         FROM unnest($2::uuid[], $3::uuid[], $4::text[]) AS erased (erasure, record, candidate)",
    )
    .bind(organization)
    .bind(&ids)
    .bind(&records)
    .bind(&candidates)
    .execute(&mut *transaction)
    .await?;
    queue::insert_after(transaction, Kind::Erasures, FIRST_ASKED_AGAIN).await?;
    Ok(erasures)
}

/// The erasures of the organisation `transaction` acts for that are to be
/// asked of the kernel now, in order of identifier, a bounded number at once.
///
/// # Errors
///
/// Returns the database's error.
pub async fn list(transaction: &mut PgConnection) -> Result<Vec<Erasure>, sqlx::Error> {
    let rows: Vec<(ErasureId, String, bool)> = sqlx::query_as(concat!(
        "SELECT erasure_id, candidate, accepted_at + make_interval(secs => $2) <= now()
         FROM erasures WHERE ",
        asked_again!(),
        " <= now() ORDER BY erasure_id LIMIT $3"
    ))
    .bind(FIRST_ASKED_AGAIN.as_secs_f64())
    .bind(SETTLING_TIME.as_seconds_f64())
    .bind(ASKED_AT_ONCE)
    .fetch_all(transaction)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, candidate, settled)| Erasure {
            id,
            candidate: CandidateId::from(candidate),
            settled,
        })
        .collect())
}

/// When the first of the erasures of the organisation `transaction` acts for
/// is to be asked of the kernel, or `None` when it has none.
pub(crate) async fn load_due(
    transaction: &mut PgConnection,
) -> Result<Option<OffsetDateTime>, sqlx::Error> {
    sqlx::query_scalar(concat!("SELECT min(", asked_again!(), ") FROM erasures"))
        .bind(FIRST_ASKED_AGAIN.as_secs_f64())
        .fetch_one(transaction)
        .await
}

/// Has every erasure of the organisation `transaction` acts for asked of the
/// kernel again at once, since the event that one is complete may be lost.
///
/// # Errors
///
/// Returns the database's error.
pub async fn queue_again(transaction: &mut PgConnection) -> Result<(), sqlx::Error> {
    let erasures = sqlx::query("UPDATE erasures SET asked_at = NULL")
        .execute(&mut *transaction)
        .await?;
    if erasures.rows_affected() > 0 {
        queue::insert_after(transaction, Kind::Erasures, Duration::ZERO).await?;
    }
    Ok(())
}

/// Records `kernel_erasure` as the kernel's answer to a request of
/// `erasure`, `settled` when no attempt could start after the request.
async fn update_kernel_erasure(
    transaction: &mut PgConnection,
    erasure: ErasureId,
    kernel_erasure: &provatia_kernel_client::ErasureId,
    settled: bool,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE erasures SET kernel_erasure_id = $2, settled = $3, asked_at = now()
         WHERE erasure_id = $1",
    )
    .bind(erasure)
    .bind(kernel_erasure.as_str())
    .bind(settled)
    .execute(transaction)
    .await?;
    Ok(())
}

/// Deletes the settled erasures the kernel names `kernel_erasures`, whose
/// data it has removed, and returns the candidate record each erased, by the
/// kernel's name.
pub(crate) async fn delete_by_kernel_erasure(
    transaction: &mut PgConnection,
    kernel_erasures: &[&provatia_kernel_client::ErasureId],
) -> Result<BTreeMap<provatia_kernel_client::ErasureId, CandidateRecordId>, sqlx::Error> {
    if kernel_erasures.is_empty() {
        return Ok(BTreeMap::new());
    }
    let names: Vec<&str> = kernel_erasures.iter().map(|named| named.as_str()).collect();
    let erased: Vec<(String, CandidateRecordId)> = sqlx::query_as(
        "DELETE FROM erasures WHERE kernel_erasure_id = ANY($1) AND settled
         RETURNING kernel_erasure_id, candidate_record_id",
    )
    .bind(&names)
    .fetch_all(transaction)
    .await?;
    Ok(erased
        .into_iter()
        .map(|(named, record)| (named.into(), record))
        .collect())
}

/// Asks the kernel for each erasure of `tenant` that is due, as [`ask`] does.
///
/// # Errors
///
/// As [`Tenant::each`].
pub async fn ask_each(tenant: &Tenant) -> Result<(), TenantError> {
    let due = tenant.read(list).await?;
    let named = |erasure: &Erasure| erasure.id.to_string();
    tenant.each(Kind::Erasures, due, named, ask).await
}

/// Asks the kernel to carry out `erasure`, of `tenant`, and records its
/// answer. A request that read the candidate record before its deletion may
/// start an attempt after it, so the request that settles the erasure is made
/// [`SETTLING_TIME`] after the deletion, under an idempotency key of its own,
/// and covers such an attempt. Asked again under one key before it has removed
/// the data, the kernel gives the same answer; asked again after, it removes
/// nothing more and reports once more, so that an erasure whose answer was not
/// recorded by the time the kernel reported it completes as well.
///
/// # Errors
///
/// Returns the failure of the database or of the kernel.
pub(crate) async fn ask(tenant: &Tenant, erasure: &Erasure) -> Result<(), TenantError> {
    let key = if erasure.settled {
        format!("{}-settled", erasure.id)
    } else {
        erasure.id.to_string()
    };
    let client = tenant.client().await?;
    let accepted = client.erase_candidate(&erasure.candidate, &key).await?;
    let mut transaction = tenant.begin().await?;
    update_kernel_erasure(&mut transaction, erasure.id, &accepted.id, erasure.settled).await?;
    transaction.commit().await?;
    Ok(())
}

#[utoipa::path(
    delete,
    path = "/candidate-records/{record}",
    operation_id = "erase_candidate_record",
    tag = "candidates",
    summary = "Erase a candidate record",
    description = "Deletes the candidate record with its name, reference, PNP document, photo, group memberships, \
                   entries, access codes, incidents, marks, and score reports, and erases every attempt of its \
                   candidate identifier in the kernel, with its result. None is retrievable once the request is \
                   accepted. The scores and ranks of everyone else stay as they are: a rank still counts an entry \
                   that it ranked, by the scores alone that it compares, and returns none in its place. The erasure \
                   is complete when the kernel has removed the attempts' data, which the event `candidate.erased` \
                   records.",
    params(("record" = CandidateRecordId, Path, description = "The candidate record")),
    responses(
        (status = 202, description = "The candidate record is deleted, and the kernel asked to erase its attempts"),
    ),
    security(("staff_session" = ["records:delete"]), ("platform_credential" = ["records:delete"])),
)]
pub(crate) async fn erase(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    PathId(record): PathId<CandidateRecordId>,
) -> Result<StatusCode, ApiError> {
    let organization = authenticated.organization();
    let erasure = change(
        &state.database,
        organization,
        authenticated.actor(),
        Access::Scope(Scope::RecordsDelete),
        async |transaction| {
            let entries = entries::list(transaction, &EntryQuery::of_record(&record)).await?;
            let ids: Vec<EntryId> = entries.iter().map(|entry| entry.id).collect();
            let entered: Vec<ExaminationId> =
                entries.iter().map(|entry| entry.examination).collect();
            // In the order of docs/platform.md, "Locks", which the deletion of
            // the record alone would not keep.
            examinations::lock_each(transaction, &entered, &[]).await?;
            entries::lock_each(transaction, &ids).await?;
            let ranked = ranks::load_erased(transaction, &ids).await?;
            let candidate = candidates::delete(transaction, record)
                .await?
                .ok_or_else(|| ApiError::not_found(format!("no candidate record is {record}")))?;
            let erasure = insert(transaction, organization, record, candidate).await?;
            cohort_scoring::make_awaited_due(transaction, &entered).await?;
            ranks::make_due(transaction, &entered).await?;
            ranks::keep_erased(transaction, ranked).await?;
            rescoring_changes::delete_by_entry(transaction, &ids).await?;
            Ok(
                Changed::recorded(erasure, AuditRecord::new("candidate.erase", &record))
                    .notifying(ids.into_iter().map(Subject::Entry)),
            )
        },
    )
    .await?;
    ask_at_once(&state, organization, &erasure).await;
    Ok(StatusCode::ACCEPTED)
}

/// Asks the kernel for `erasure`, of `organization`, so that its attempts
/// are gone by the time the request is answered; a failure, which is
/// logged, leaves it to the queue.
async fn ask_at_once(state: &ApiState, organization: OrganizationId, erasure: &Erasure) {
    if let Err(error) = ask(&state.tenant(organization), erasure).await {
        log::warning(
            "the kernel was not asked for an erasure at once, which the queue retries",
            [
                ("organization", json!(organization.to_string())),
                ("error", json!(log::chain(&error))),
            ],
        );
    }
}
