//! The deletion of a content object of the item bank, recorded once the
//! kernel has carried it out. Who asks for it is stored before the kernel is
//! asked, so that the queue's worker, as work of the kind
//! [`Kind::ContentDeletions`], records one whose answer was lost. The module
//! owns the table `content_deletions`.
//!
//! The kernel knows no examination, so the deletion of a test that one
//! offers is refused here. The examinations are counted, and the deletion
//! stored, under a lock of the test that the creation of an examination, and
//! the change of its test, take too ([`lock_test`]): whichever commits first,
//! the other sees it, so that no examination is left offering a test that
//! is gone.
//!
//! A preview keeps nothing: a deletion that only previews hold up ends them,
//! and is carried out when it is asked for again, once the kernel has removed
//! what they held.

use std::collections::{HashMap, HashSet};

use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use provatia_api::{IfMatch, InvalidField};
use provatia_kernel_client::{
    Client, ContentId, ContentQuery, DeliveryQuery, Problem, ProblemCode, RequestError,
};
use serde_json::json;
use sqlx::{FromRow as _, PgConnection, Row as _};
use time::OffsetDateTime;

use super::ContentKind;
use super::endpoints::{Content, content_object, missing};
use super::references::count_offering;
use super::test_templates::made_tests;
use super::topics::entity_tag;
use super::{outlines, previews, question_sets, test_assembly};
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::authorized;
use crate::api::kernel;
use crate::api::problem::{
    ApiError, KernelProblems, PinningTestVersion, ReferencedBy, ReferringObject,
};
use crate::id::{OrganizationId, PreviewId, TestId};
use crate::kernel::{SETTLING_TIME, Tenant, TenantError};
use crate::queue::{self, Kind};
use crate::records::event_type::EventType;
use crate::records::field_change::FieldChange;
use crate::records::{self, Actor, AuditRecord, Event, StaffActor};
use crate::state::ApiState;

/// What the kernel answers a deletion with.
#[derive(Debug)]
pub(crate) enum Deleted {
    /// The content object is gone.
    Gone,
    /// What the problem's `referenced_by` names references the content
    /// object, so it stays.
    InUse(Box<Problem>),
}

/// Records that `actor` asks now for the deletion of `content`, called
/// `qti_identifier`, of the organisation `organization`, which `transaction`
/// acts for, and returns when. One asked for before and not settled was not
/// carried out, since the kernel holds the content object still, so this one
/// takes its place.
///
/// # Errors
///
/// Returns the database's error.
pub async fn insert_deletion(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    (content, qti_identifier): (&ContentId, &str),
    actor: StaffActor,
) -> Result<OffsetDateTime, sqlx::Error> {
    let asked_at: OffsetDateTime = sqlx::query_scalar(
        "INSERT INTO content_deletions
           (organization_id, content_id, qti_identifier, actor, actor_id, asked_at)
         VALUES ($1, $2, $3, $4, $5, clock_timestamp())
         ON CONFLICT (organization_id, content_id) DO UPDATE
         SET qti_identifier = EXCLUDED.qti_identifier, actor = EXCLUDED.actor,
             actor_id = EXCLUDED.actor_id, asked_at = EXCLUDED.asked_at
         RETURNING asked_at",
    )
    .bind(organization)
    .bind(content.as_str())
    .bind(qti_identifier)
    .bind(actor.kind())
    .bind(actor.uuid())
    .fetch_one(&mut *transaction)
    .await?;
    queue::insert(
        transaction,
        Kind::ContentDeletions,
        asked_at + SETTLING_TIME,
    )
    .await?;
    Ok(asked_at)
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
pub(crate) async fn load_due(
    transaction: &mut PgConnection,
) -> Result<Option<OffsetDateTime>, sqlx::Error> {
    sqlx::query_scalar("SELECT min(asked_at) + make_interval(secs => $1) FROM content_deletions")
        .bind(SETTLING_TIME.as_seconds_f64())
        .fetch_one(transaction)
        .await
}

/// Has the kernel delete `content`, a content object of `kind` of `tenant`
/// whose deletion was asked for at `asked_at`, and settles the deletion:
/// recorded with who asked for it when the content object is gone, or dropped
/// when the kernel did not carry it out. When the kernel's answer is lost, it
/// stays to be settled.
///
/// # Errors
///
/// Returns [`TenantError`] when the database fails, or the kernel does not
/// answer or refuses for another reason than a reference.
pub(crate) async fn delete(
    tenant: &Tenant,
    (kind, content): (ContentKind, &ContentId),
    asked_at: OffsetDateTime,
) -> Result<Deleted, TenantError> {
    let client = tenant.client().await?;
    let Err(error) = client.delete_content(content).await else {
        record(tenant, (kind, content)).await?;
        return Ok(Deleted::Gone);
    };
    match error {
        // Another request deleted it meanwhile.
        RequestError::Problem(problem) if problem.code == ProblemCode::NotFound => {
            record(tenant, (kind, content)).await?;
            Ok(Deleted::Gone)
        }
        RequestError::Problem(problem) if problem.code == ProblemCode::ContentInUse => {
            drop_deletion(tenant, content, asked_at).await?;
            Ok(Deleted::InUse(problem.into()))
        }
        failure => {
            if failure.is_not_carried_out() {
                drop_deletion(tenant, content, asked_at).await?;
            }
            Err(failure.into())
        }
    }
}

/// Settles each deletion of `tenant` asked for [`SETTLING_TIME`] ago or
/// earlier, whose request is no longer at work.
///
/// # Errors
///
/// As [`Tenant::each`].
pub async fn settle_each(tenant: &Tenant) -> Result<(), TenantError> {
    let due: Vec<(String, OffsetDateTime)> = tenant
        .read(async |transaction| {
            sqlx::query_as(
                "SELECT content_id, asked_at FROM content_deletions
                 WHERE asked_at <= now() - make_interval(secs => $1)",
            )
            .bind(SETTLING_TIME.as_seconds_f64())
            .fetch_all(transaction)
            .await
        })
        .await?;
    let due = due
        .into_iter()
        .map(|(content, asked_at)| (ContentId::from(content), asked_at));
    let named = |(content, _): &(ContentId, OffsetDateTime)| content.to_string();
    tenant
        .each(Kind::ContentDeletions, due, named, settle)
        .await
}

/// Settles the deletion of `content`, asked for at `asked_at`: recorded with
/// who asked for it when the kernel holds the content object no more, and
/// dropped when it does, since the request was answered with a failure and
/// changed nothing.
async fn settle(
    tenant: &Tenant,
    (content, asked_at): &(ContentId, OffsetDateTime),
) -> Result<(), TenantError> {
    let Some(kind) = ContentKind::of(content) else {
        return Ok(());
    };
    let client = tenant.client().await?;
    match client.get_content(content).await {
        Ok(_) => Ok(drop_deletion(tenant, content, *asked_at).await?),
        Err(error) if error.is_refused_with(&ProblemCode::NotFound) => {
            Ok(record(tenant, (kind, content)).await?)
        }
        Err(error) => Err(error.into()),
    }
}

/// Records, in `tenant`, that `content`, of `kind`, is deleted, with who asked
/// for it, unless its deletion is settled; what the assessment platform keeps
/// of it goes with it.
async fn record(
    tenant: &Tenant,
    (kind, content): (ContentKind, &ContentId),
) -> Result<(), sqlx::Error> {
    let mut transaction = tenant.begin().await?;
    let deleted = delete_deletion(&mut transaction, content).await?;
    if let Some((actor, qti_identifier, asked_at)) = deleted {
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
            tenant.organization,
            Actor::from_staff(actor),
            &[AuditRecord::new("content.delete", content)
                .naming(vec![FieldChange {
                    field: "/qti_identifier".to_owned(),
                    before: Some(json!(qti_identifier)),
                    after: None,
                }])
                .asked_at(asked_at)],
            &[Event {
                kind: EventType::ContentDeleted,
                resource: content.to_string(),
                state: json!({ "kind": kind, "qti_identifier": qti_identifier }),
            }],
        )
        .await?;
    }
    transaction.commit().await
}

/// Drops the deletion of `content`, of `tenant`, asked for at `asked_at`,
/// which the kernel did not carry out, unless another took its place.
async fn drop_deletion(
    tenant: &Tenant,
    content: &ContentId,
    asked_at: OffsetDateTime,
) -> Result<(), sqlx::Error> {
    let mut transaction = tenant.begin().await?;
    sqlx::query("DELETE FROM content_deletions WHERE content_id = $1 AND asked_at = $2")
        .bind(content.as_str())
        .bind(asked_at)
        .execute(&mut *transaction)
        .await?;
    transaction.commit().await
}

/// Deletes the row of the deletion of `content`, and returns who asked for
/// it, the QTI identifier of what is deleted, and when it was asked for, or
/// `None` when it is settled already.
async fn delete_deletion(
    transaction: &mut PgConnection,
    content: &ContentId,
) -> Result<Option<(StaffActor, String, OffsetDateTime)>, sqlx::Error> {
    let deleted = sqlx::query(
        "DELETE FROM content_deletions WHERE content_id = $1
         RETURNING actor, actor_id, qti_identifier, asked_at",
    )
    .bind(content.as_str())
    .fetch_optional(transaction)
    .await?;
    deleted
        .map(|row| {
            let actor = StaffActor::from_row(&row)?;
            Ok((
                actor,
                row.try_get("qti_identifier")?,
                row.try_get("asked_at")?,
            ))
        })
        .transpose()
}

#[utoipa::path(
    delete,
    path = "/content/{content}",
    operation_id = "delete_content",
    tag = "content",
    summary = "Delete a content object",
    description = "Deletes a content object of the item bank and every version of it, permanently, unless an \
                   examination, a test version, or a delivery references one of its versions, or the \
                   latest version of a question or a question set refers to it. The questions of a \
                   deleted test stay. With `If-Match`, it is deleted only with the versions its client knows of.",
    params(
        ("content" = String, Path, description = "The content object's identifier in the kernel, with the prefix of its kind"),
        ("If-Match" = Option<String>, Header, nullable = false, description = "The `ETag` of the content object as the client read it; without it, the content object is deleted as it is"),
    ),
    responses(
        (status = 204, description = "The content object was deleted"),
        (status = 409, description = "What `referenced_by` names uses the content: `content_in_use`. Where only a preview, which is then ended, or a deleted examination still holds it, `referenced_by` names nothing, and the request succeeds when it is repeated some seconds later"),
        KernelProblems,
    ),
    security(("staff_session" = ["content:write"]), ("platform_credential" = ["content:write"])),
)]
pub(crate) async fn delete_content(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    content: Result<Path<String>, PathRejection>,
    if_match: IfMatch,
) -> Result<StatusCode, ApiError> {
    let (kind, content) = content_object(content?.0)?;
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let tenant = state.tenant(organization);
    let (mut transaction, _) =
        authorized(state.pool(), organization, actor, Scope::ContentWrite).await?;
    let client = tenant.client_in(&mut transaction).await?;
    transaction.commit().await?;
    let test = (kind == ContentKind::Test)
        .then(|| content.as_str().parse::<TestId>())
        .transpose()
        .map_err(|_| ApiError::not_found(format!("{content} names no content object")))?;
    // From here on, content the kernel does not hold was deleted.
    let held = client
        .get_content(&content)
        .await
        .map_err(|error| missing(&error, &content))?;
    let held = Content::new(kind, held);
    // A version stored from here until the kernel deletes goes with the others,
    // since the kernel's deletion names none.
    if let Some(read) = if_match.given() {
        read.check(&entity_tag(&held))?;
    }
    let mut transaction = tenant.begin().await?;
    if let Some(test) = test {
        lock_test(&mut transaction, test).await?;
        let offering = count_offering(&mut transaction, &[content.as_str()]).await?;
        if let Some(&examinations) = offering.get(content.as_str()) {
            return Err(ApiError::content_in_use(
                format!("examinations offer the test {content}, so it stays"),
                ReferencedBy {
                    examinations,
                    ..ReferencedBy::default()
                },
            ));
        }
    }
    let actor = authenticated.staff_actor();
    let named = (&content, held.qti_identifier.as_str());
    let asked_at = insert_deletion(&mut transaction, organization, named, actor).await?;
    transaction.commit().await?;
    match delete(&tenant, (kind, &content), asked_at).await? {
        Deleted::Gone => Ok(StatusCode::NO_CONTENT),
        Deleted::InUse(problem) => {
            let (referenced_by, open) =
                referencing(tenant.client().await?, (kind, &content), &problem)
                    .await
                    .map_err(|error| kernel::failure(&error))?;
            if referenced_by != ReferencedBy::default() {
                return Err(ApiError::content_in_use(problem.detail, referenced_by));
            }
            for preview in open {
                previews::end_at_once(&tenant, preview).await;
            }
            Err(ApiError::content_in_use(
                format!(
                    "a preview or a deleted examination that held {content} is being removed, \
                     after which it can be deleted"
                ),
                referenced_by,
            ))
        }
    }
}

/// What references `content`, of `kind`, which the kernel refused to delete as
/// `problem`, and the previews that hold it: of a test its deliveries, and of
/// other content the test versions that pin it, whose own deliveries are not
/// named besides, and the content that refers to it.
async fn referencing(
    client: &Client,
    (kind, content): (ContentKind, &ContentId),
    problem: &Problem,
) -> Result<(ReferencedBy, HashSet<PreviewId>), RequestError> {
    let mut open = HashSet::new();
    let mut is_of_preview = |name: &str| {
        let preview = previews::named(name);
        open.extend(preview);
        preview.is_some()
    };
    let mut referenced_by = ReferencedBy::default();
    if kind == ContentKind::Test {
        let deliveries = client
            .list_deliveries(&DeliveryQuery {
                test: Some(&content.as_str().to_owned().into()),
                ..DeliveryQuery::default()
            })
            .await?;
        referenced_by.deliveries = deliveries
            .data
            .iter()
            .filter(|delivery| !is_of_preview(&delivery.title))
            .map(|delivery| delivery.id.to_string())
            .collect();
        return Ok((referenced_by, open));
    }
    let Some(named) = &problem.referenced_by else {
        return Ok((referenced_by, open));
    };
    let mut tests: Vec<&str> = (named.test_versions.iter())
        .map(|pinning| pinning.test.as_str())
        .collect();
    tests.dedup();
    let referring: Vec<&str> = (named.content.iter())
        .map(|referring| referring.content.as_str())
        .collect();
    let mut titles: HashMap<ContentId, String> = HashMap::new();
    // The kernel names as many of each as it lists at once.
    for ids in [tests, referring] {
        if ids.is_empty() {
            continue;
        }
        let query = ContentQuery {
            ids: &ids,
            ..ContentQuery::default()
        };
        let held = client.list_content(&query).await?.data.into_iter();
        titles.extend(
            held.filter(|content| !is_of_preview(&content.qti_identifier))
                .map(|content| (content.id, content.title)),
        );
    }
    // What was deleted meanwhile keeps nothing.
    let title_of = |id: &str| titles.get(&ContentId::from(id.to_owned())).cloned();
    referenced_by.test_versions = (named.test_versions.iter())
        .filter_map(|pinning| {
            Some(PinningTestVersion {
                title: title_of(pinning.test.as_str())?,
                test: pinning.test.to_string(),
                version: pinning.version,
            })
        })
        .collect();
    referenced_by.content = (named.content.iter())
        .filter_map(|referring| {
            Some(ReferringObject {
                title: title_of(referring.content.as_str())?,
                content: referring.content.to_string(),
                version: referring.version,
            })
        })
        .collect();
    Ok((referenced_by, open))
}
