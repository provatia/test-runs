//! The deletion of a content object of the item bank, recorded once the
//! kernel has carried it out. Who asks for it is stored before the kernel is
//! asked, so that the queue's worker, as work of the kind
//! [`Kind::ContentDeletions`], records one whose answer was lost. The module
//! owns the table `content_deletions`.
//!
//! The kernel knows no examination, so the deletion of a test that one
//! offers is refused here. The examinations are read, and the deletion
//! stored, under a lock of the test that the creation of an examination, and
//! the change of its test, take too ([`lock_test`]): whichever commits first,
//! the other sees it, so that no examination is left offering a test that
//! is gone.

use std::collections::HashSet;

use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use provatia_api::InvalidField;
use provatia_kernel_client::{Client, DeliveryId, Problem, ProblemCode, RequestError, ResourceId};
use provatia_service::sealing::SealingKeys;
use serde_json::json;
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;
use uuid::Uuid;

use super::ContentKind;
use super::endpoints::{content_object, missing};
use super::test_templates::made_tests;
use super::{outlines, question_sets, test_assembly};
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::kernel;
use crate::api::problem::{
    ApiError, KernelProblems, PinningTestVersion, Problem as ApiProblem, ReferencedBy,
    StaffUnauthenticatedProblem,
};
use crate::database::organization_transaction;
use crate::examinations::{self, ContentReferences, Examination, ExaminationQuery};
use crate::id::{OrganizationId, TestId};
use crate::kernel::{Kernel, SETTLING_TIME, TenantError, unless_refused};
use crate::queue::{self, Kind};
use crate::records::event_type::EventType;
use crate::records::{self, Actor, AuditRecord, Event, StaffActor};
use crate::state::ApiState;

/// What the kernel answers a deletion with.
#[derive(Debug)]
pub enum Deleted {
    /// The content object is gone.
    Gone,
    /// What the problem's `referenced_by` names references the content
    /// object, so it stays.
    InUse(Box<Problem>),
}

/// Records that `actor` asks now for the deletion of `content`, of the
/// organisation `organization`, which `transaction` acts for. One asked for
/// before and not settled was not carried out, since the kernel holds the
/// content object still, so this one takes its place.
///
/// # Errors
///
/// Returns the database's error.
pub async fn insert_deletion(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    content: &ResourceId,
    actor: StaffActor,
) -> Result<(), sqlx::Error> {
    let asked_at = OffsetDateTime::now_utc();
    sqlx::query(
        "INSERT INTO content_deletions (organization_id, content_id, actor, actor_id, asked_at)
         VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (organization_id, content_id) DO UPDATE
         SET actor = EXCLUDED.actor, actor_id = EXCLUDED.actor_id, asked_at = EXCLUDED.asked_at",
    )
    .bind(organization.uuid())
    .bind(content.as_str())
    .bind(actor.kind())
    .bind(actor.uuid())
    .bind(asked_at)
    .execute(&mut *transaction)
    .await?;
    queue::insert(
        transaction,
        Kind::ContentDeletions,
        asked_at + SETTLING_TIME,
    )
    .await
}

/// Locks the test `test`, of the organisation `transaction` acts for, until
/// the transaction ends, against its deletion and the examinations given it
/// meanwhile, and returns whether its deletion is asked for and not
/// settled. The lock's key is a hash of the test's identifier, in the form of
/// one number, which no lock of the event log takes; two tests whose hashes
/// meet only wait for each other.
///
/// # Errors
///
/// Returns the database's error.
pub async fn lock_test(transaction: &mut PgConnection, test: TestId) -> Result<bool, sqlx::Error> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1, 0))")
        .bind(test.to_string())
        .execute(&mut *transaction)
        .await?;
    sqlx::query_scalar("SELECT EXISTS (SELECT FROM content_deletions WHERE content_id = $1)")
        .bind(test.to_string())
        .fetch_one(transaction)
        .await
}

/// Refuses to give an examination the test `test`, locked by `transaction`
/// as [`lock_test`] does, while its deletion is asked for.
///
/// # Errors
///
/// Returns 422 naming `/test`, or the database's error.
pub(crate) async fn refuse_deleted_test(
    transaction: &mut PgConnection,
    test: TestId,
) -> Result<(), ApiError> {
    if lock_test(transaction, test).await? {
        return Err(provatia_api::RequestError::Invalid(vec![InvalidField::new(
            "/test",
            "is being deleted from the item bank",
        )])
        .into());
    }
    Ok(())
}

/// When the first of the deletions of content of the organisation
/// `transaction` acts for is to be settled, or `None` when it has none.
///
/// # Errors
///
/// Returns the database's error.
pub async fn load_due(
    transaction: &mut PgConnection,
) -> Result<Option<OffsetDateTime>, sqlx::Error> {
    sqlx::query_scalar("SELECT min(asked_at) + make_interval(secs => $1) FROM content_deletions")
        .bind(SETTLING_TIME.as_seconds_f64())
        .fetch_one(transaction)
        .await
}

/// Has the kernel delete `content`, a content object of `kind` of
/// `organization` whose deletion was asked for, with `client`, and settles
/// the deletion: recorded with who asked for it when the content object is
/// gone, or dropped when the kernel refuses it. Without an answer of the
/// kernel it stays to be settled.
///
/// # Errors
///
/// Returns [`TenantError`] when the database fails, or the kernel does not
/// answer or refuses for another reason than a reference.
pub async fn delete(
    pool: &PgPool,
    client: &Client,
    organization: OrganizationId,
    (kind, content): (ContentKind, &ResourceId),
) -> Result<Deleted, TenantError> {
    let Err(error) = client.delete_content(kind.of_kernel(), content).await else {
        record(pool, organization, (kind, content)).await?;
        return Ok(Deleted::Gone);
    };
    match error {
        // Another request deleted it meanwhile.
        RequestError::Problem(problem) if problem.code == ProblemCode::NotFound => {
            record(pool, organization, (kind, content)).await?;
            Ok(Deleted::Gone)
        }
        RequestError::Problem(problem) if problem.code == ProblemCode::ContentInUse => {
            drop_deletion(pool, organization, content).await?;
            Ok(Deleted::InUse(problem.into()))
        }
        failure => {
            if failure.is_refusal() {
                drop_deletion(pool, organization, content).await?;
            }
            Err(failure.into())
        }
    }
}

/// Settles each deletion of `organization` asked for [`SETTLING_TIME`] ago
/// or earlier, whose request is no longer at work: recorded with who asked
/// for it when the kernel holds the content object no more, and dropped when
/// it does, since the request was answered with a failure and changed
/// nothing. The kernel is asked with a client of its tenant from `kernel`,
/// whose API credential opens with `key`.
///
/// # Errors
///
/// Returns [`TenantError`] when the database fails, the API credential cannot
/// be read, or the kernel does not answer.
pub async fn settle_each(
    pool: &PgPool,
    kernel: &Kernel,
    key: &SealingKeys,
    organization: OrganizationId,
) -> Result<(), TenantError> {
    let mut transaction = organization_transaction(pool, organization).await?;
    let contents: Vec<String> =
        sqlx::query_scalar("SELECT content_id FROM content_deletions WHERE asked_at <= $1")
            .bind(OffsetDateTime::now_utc() - SETTLING_TIME)
            .fetch_all(&mut *transaction)
            .await?;
    transaction.commit().await?;
    if contents.is_empty() {
        return Ok(());
    }
    let client = kernel.client(pool, key, organization).await?;
    for content in contents.into_iter().map(ResourceId::from) {
        let Some(kind) = ContentKind::of(&content) else {
            continue;
        };
        match client.get_content(kind.of_kernel(), &content).await {
            Ok(_) => drop_deletion(pool, organization, &content).await?,
            Err(error) if error.is_refused_with(&ProblemCode::NotFound) => {
                record(pool, organization, (kind, &content)).await?;
            }
            Err(error) => {
                unless_refused(
                    Err(error.into()),
                    "the kernel refused to settle the deletion of content, which the next run tries again",
                    ("content", json!(content.to_string())),
                )?;
            }
        }
    }
    Ok(())
}

/// Records, in `organization`, that `content`, of `kind`, is deleted, with
/// who asked for it, unless its deletion is settled; what the assessment
/// platform keeps of it goes with it.
async fn record(
    pool: &PgPool,
    organization: OrganizationId,
    (kind, content): (ContentKind, &ResourceId),
) -> Result<(), sqlx::Error> {
    let mut transaction = organization_transaction(pool, organization).await?;
    if let Some(actor) = delete_deletion(&mut transaction, content).await? {
        if kind == ContentKind::Test {
            test_assembly::delete(&mut transaction, content).await?;
            made_tests::delete(&mut transaction, content).await?;
            outlines::delete(&mut transaction, content).await?;
        }
        if kind == ContentKind::Section {
            question_sets::delete(&mut transaction, content).await?;
        }
        records::write(
            &mut transaction,
            organization,
            Actor::from_staff(actor),
            &[AuditRecord::new("content.delete", content)],
            &[Event {
                kind: EventType::ContentDeleted,
                resource: content.to_string(),
                state: json!({ "kind": kind }),
            }],
        )
        .await?;
    }
    transaction.commit().await
}

/// Drops the deletion of `content`, of `organization`, which the kernel did
/// not carry out.
async fn drop_deletion(
    pool: &PgPool,
    organization: OrganizationId,
    content: &ResourceId,
) -> Result<(), sqlx::Error> {
    let mut transaction = organization_transaction(pool, organization).await?;
    delete_deletion(&mut transaction, content).await?;
    transaction.commit().await
}

/// Deletes the row of the deletion of `content`, and returns who asked for
/// it, or `None` when it is settled already.
async fn delete_deletion(
    transaction: &mut PgConnection,
    content: &ResourceId,
) -> Result<Option<StaffActor>, sqlx::Error> {
    let actor: Option<(String, Uuid)> = sqlx::query_as(
        "DELETE FROM content_deletions WHERE content_id = $1 RETURNING actor, actor_id",
    )
    .bind(content.as_str())
    .fetch_optional(transaction)
    .await?;
    actor
        .map(|(kind, id)| StaffActor::read(&kind, id))
        .transpose()
}

#[utoipa::path(
    delete,
    path = "/content/{content}",
    operation_id = "delete_content",
    tag = "content",
    summary = "Delete a content object",
    description = "Deletes a content object of the item bank and every version of it, permanently, unless an \
                   examination, a test version, or a delivery references one of its versions.",
    params(
        ("content" = String, Path, description = "The content object's identifier in the kernel, with the prefix of its kind"),
    ),
    responses(
        (status = 204, description = "The content object was deleted"),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = ApiProblem, content_type = "application/problem+json"),
        StaffUnauthenticatedProblem,
        (status = 403, description = "The staff session or the platform credential lacks `content:write`: `missing_scope`; or the request comes from another origin than the assessment platform's: `cross_origin_request`", body = ApiProblem, content_type = "application/problem+json"),
        (status = 404, description = "No content object of the item bank has the identifier: `not_found`", body = ApiProblem, content_type = "application/problem+json"),
        (status = 409, description = "An examination, a test version, or a delivery references a version of the content, which `referenced_by` names: `content_in_use`", body = ApiProblem, content_type = "application/problem+json"),
        KernelProblems,
    ),
    security(("staff_session" = ["content:write"]), ("platform_credential" = ["content:write"])),
)]
pub(crate) async fn delete_content(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    content: Result<Path<String>, PathRejection>,
) -> Result<StatusCode, ApiError> {
    let (kind, content) = content_object(content?.0)?;
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let client = kernel::authorized(&state, organization, actor, Scope::ContentWrite).await?;
    let test = (kind == ContentKind::Test)
        .then(|| content.as_str().parse::<TestId>())
        .transpose()
        .map_err(|_| ApiError::not_found(format!("{content} names no content object")))?;
    // From here on, content the kernel does not hold was deleted.
    client
        .get_content(kind.of_kernel(), &content)
        .await
        .map_err(|error| missing(&error, &content))?;
    let mut transaction = organization_transaction(state.pool(), organization).await?;
    if let Some(test) = test {
        lock_test(&mut transaction, test).await?;
        let offering = examinations::list(
            &mut transaction,
            &ExaminationQuery {
                references: Some(&ContentReferences {
                    tests: &[test],
                    ..ContentReferences::default()
                }),
                ..ExaminationQuery::default()
            },
        )
        .await?;
        if !offering.is_empty() {
            return Err(ApiError::content_in_use(
                format!(
                    "the test {content} is offered by the examinations referenced_by lists, so it stays"
                ),
                ReferencedBy {
                    examinations: offering.iter().map(|examination| examination.id).collect(),
                    test_versions: Vec::new(),
                    deliveries: Vec::new(),
                },
            ));
        }
    }
    insert_deletion(
        &mut transaction,
        organization,
        &content,
        authenticated.staff_actor(),
    )
    .await?;
    transaction.commit().await?;
    let deleted = delete(state.pool(), &client, organization, (kind, &content))
        .await
        .map_err(kernel::tenant_failure)?;
    match deleted {
        Deleted::Gone => Ok(StatusCode::NO_CONTENT),
        Deleted::InUse(problem) => Err(in_use(&state, organization, &problem).await?),
    }
}

/// The examinations of the organisation `organization` that use content
/// `references` name.
async fn using(
    state: &ApiState,
    organization: OrganizationId,
    references: &ContentReferences<'_>,
) -> Result<Vec<Examination>, ApiError> {
    let mut transaction = organization_transaction(state.pool(), organization).await?;
    let examinations = examinations::list(
        &mut transaction,
        &ExaminationQuery {
            references: Some(references),
            ..ExaminationQuery::default()
        },
    )
    .await?;
    transaction.commit().await?;
    Ok(examinations)
}

/// The refusal of a deletion the kernel refused as `problem`, naming with
/// what references the content the examinations of the organisation
/// `organization` that use it, and the deliveries that are no
/// examination's.
async fn in_use(
    state: &ApiState,
    organization: OrganizationId,
    problem: &Problem,
) -> Result<ApiError, ApiError> {
    let (deliveries, test_versions) =
        problem
            .referenced_by
            .as_ref()
            .map_or((&[][..], &[][..]), |referenced_by| {
                (
                    referenced_by.deliveries.as_slice(),
                    referenced_by.test_versions.as_slice(),
                )
            });
    // The kernel writes a test's identifier as the platform does, so one it
    // names parses; one that did not would name no examination's test.
    let pinning: Vec<(TestId, i32)> = test_versions
        .iter()
        .filter_map(|pinning| {
            let test = pinning.test.as_str().parse().ok()?;
            Some((test, i32::try_from(pinning.version).ok()?))
        })
        .collect();
    let examinations = using(
        state,
        organization,
        &ContentReferences {
            tests: &[],
            test_versions: &pinning,
            deliveries,
        },
    )
    .await?;
    let delivered: HashSet<&str> = examinations
        .iter()
        .filter_map(|examination| examination.delivery.as_ref().map(DeliveryId::as_str))
        .collect();
    Ok(ApiError::content_in_use(
        problem.detail.clone(),
        ReferencedBy {
            examinations: examinations
                .iter()
                .map(|examination| examination.id)
                .collect(),
            test_versions: test_versions
                .iter()
                .map(|pinning| PinningTestVersion {
                    test: pinning.test.to_string(),
                    version: pinning.version,
                })
                .collect(),
            deliveries: deliveries
                .iter()
                .filter(|delivery| !delivered.contains(delivery.as_str()))
                .map(ToString::to_string)
                .collect(),
        },
    ))
}
