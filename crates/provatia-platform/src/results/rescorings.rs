//! The rescoring of an examination, which the kernel carries out: a version of
//! an item is put in the place of the one the examination's test presents, and
//! every completed attempt is evaluated again. Each is stored with who asks
//! for it before the kernel is asked, and recorded once the kernel has
//! accepted it, by the queue's worker, as work of the kind
//! [`Kind::Rescorings`], when the kernel's answer was lost. The module owns
//! the table `rescorings`.

use std::collections::BTreeMap;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use futures_util::{StreamExt, TryStreamExt, stream};
use provatia_api::{Members, member};
use provatia_kernel_client::{
    Client, ContentKind, DeliveryId, ItemVersion, LeftOut, LeftOutReason, RequestError,
    RescoringProgress, ResourceId,
};
use provatia_service::sealing::SealingKeys;
use serde::Serialize;
use serde_json::json;
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use super::endpoints::published_or_closed;
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, act_once};
use crate::api::idempotency::IdempotencyKey;
use crate::api::kernel;
use crate::api::path_id::PathId;
use crate::api::problem::{
    ApiError, JsonProblems, KernelProblems, Problem, ResultsWriteChangeProblems,
};
use crate::database::organization_transaction;
use crate::examinations::endpoints::{RescoredExamination, found};
use crate::examinations::{self};
use crate::id::{ExaminationId, ItemId, OrganizationId, RescoringId};
use crate::kernel::{Kernel, REQUESTS_AT_ONCE, SETTLING_TIME, TenantError, unless_refused};
use crate::queue::{self, Kind};
use crate::records::{self, Actor, AuditRecord};
use crate::state::ApiState;

/// A version of an item that a rescoring puts in the place of the one an
/// examination's test presents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Replacement {
    /// The item.
    pub item: ItemId,
    /// The number of the version.
    pub version: i32,
}

impl Replacement {
    /// The replacement as the kernel is asked for it and lists it.
    pub(crate) fn to_kernel(self) -> ItemVersion {
        ItemVersion {
            item: provatia_kernel_client::ItemId::from(self.item.to_string()),
            version: u32::try_from(self.version).expect("a version is positive"),
        }
    }
}

/// What the rescorings of an examination did, as the kernel holds it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Rescored {
    /// The item versions in the place of those its test presents.
    pub replacements: Vec<ReplacedItem>,
    /// The progress of the rescoring, while one runs.
    pub progress: Option<RescoringProgress>,
}

/// An item a rescoring replaced, by the version in its place.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, utoipa::ToSchema)]
pub(crate) struct ReplacedItem {
    /// The item.
    #[schema(value_type = ItemId)]
    pub item: provatia_kernel_client::ItemId,
    /// Its QTI identifier.
    pub qti_identifier: String,
    /// The number of the version.
    #[schema(minimum = 1)]
    pub version: u32,
}

/// The last rescoring of an item of a result, which left the item's score as
/// it was.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
pub(crate) struct NotRescored {
    /// The version of the item the examination was rescored with.
    #[schema(minimum = 1)]
    version: u32,
    /// Why the item could not be scored again.
    reason: NotRescoredReason,
}

impl From<LeftOut> for NotRescored {
    fn from(left_out: LeftOut) -> Self {
        Self {
            version: left_out.version,
            reason: match left_out.reason {
                LeftOutReason::SeveralAdaptiveAttempts => NotRescoredReason::TriedMoreThanOnce,
                LeftOutReason::OtherValues => NotRescoredReason::ShownOtherwise,
                LeftOutReason::ScoreOutOfRange => NotRescoredReason::ScoreOutOfRange,
            },
        }
    }
}

provatia_api::named_values! {
    /// Why an item of a result could not be scored again.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) enum NotRescoredReason(
        "a reason an item was not rescored",
        "Why an item of a result could not be scored again: the candidate tried an adaptive item \
         more than once, whose score builds on every try, and only the last answer is kept; the \
         version would have shown the candidate the item otherwise, such as with another number; or \
         a marker gave a score that the version does not allow, such as 8 points of 5."
    ) {
        /// The candidate tried an adaptive item more than once.
        TriedMoreThanOnce = "tried_more_than_once",
        /// The version would have shown the candidate the item otherwise.
        ShownOtherwise = "shown_otherwise",
        /// The item holds a mark outside the range the version declares.
        ScoreOutOfRange = "score_out_of_range",
    }
}

/// What the rescorings of the examination of `delivery` did, read with
/// `client`.
///
/// # Errors
///
/// Returns the kernel's refusal, or the failure of a request to it.
pub(crate) async fn load_rescored(
    client: &Client,
    delivery: &DeliveryId,
) -> Result<Rescored, RequestError> {
    let delivery = client.get_delivery(delivery).await?;
    let replacements = stream::iter(delivery.replacements)
        .map(async |ItemVersion { item, version }| {
            let id = ResourceId::from(item.as_str().to_owned());
            let content = client.get_content(ContentKind::Item, &id).await?;
            Ok::<_, RequestError>(ReplacedItem {
                item,
                qti_identifier: content.qti_identifier,
                version,
            })
        })
        .buffered(REQUESTS_AT_ONCE)
        .try_collect()
        .await?;
    Ok(Rescored {
        replacements,
        progress: delivery.rescoring,
    })
}

/// Stores that `actor` asks the kernel, now and under `kernel_key`, to
/// rescore `examination`, of the organisation `organization`, which
/// `transaction` acts for, with `replacement`. A repeat under the same key,
/// as after an answer that was lost, is the same rescoring.
///
/// # Errors
///
/// Returns the database's error.
pub async fn insert(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    examination: ExaminationId,
    replacement: Replacement,
    actor: Actor,
    kernel_key: &str,
) -> Result<RescoringId, sqlx::Error> {
    let asked_at = OffsetDateTime::now_utc();
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO rescorings
           (organization_id, rescoring_id, examination_id, item_id, version, actor, actor_id,
            kernel_key, asked_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
         ON CONFLICT (organization_id, kernel_key) DO UPDATE SET asked_at = EXCLUDED.asked_at
         RETURNING rescoring_id",
    )
    .bind(organization.uuid())
    .bind(RescoringId::generate().uuid())
    .bind(examination.uuid())
    .bind(replacement.item.to_string())
    .bind(replacement.version)
    .bind(actor.kind())
    .bind(actor.id())
    .bind(kernel_key)
    .bind(asked_at)
    .fetch_one(&mut *transaction)
    .await?;
    queue::insert(transaction, Kind::Rescorings, asked_at + SETTLING_TIME).await?;
    Ok(RescoringId::from(id))
}

/// When the first of the unrecorded rescorings of the organisation
/// `transaction` acts for is to be settled, or `None` when it has none.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn load_due(
    transaction: &mut PgConnection,
) -> Result<Option<OffsetDateTime>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT min(asked_at) + make_interval(secs => $1) FROM rescorings WHERE recorded_at IS NULL",
    )
    .bind(SETTLING_TIME.as_seconds_f64())
    .fetch_one(transaction)
    .await
}

/// Deletes `rescoring`, which the kernel did not accept, unless it is
/// recorded.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn delete(
    transaction: &mut PgConnection,
    rescoring: RescoringId,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM rescorings WHERE rescoring_id = $1 AND recorded_at IS NULL")
        .bind(rescoring.uuid())
        .execute(transaction)
        .await?;
    Ok(())
}

/// Records that the kernel accepted `rescoring`, of `examination`, and
/// returns the audit record of that, or `None` when it was recorded before.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn record(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    rescoring: RescoringId,
) -> Result<Option<AuditRecord>, sqlx::Error> {
    let updated = sqlx::query(
        "UPDATE rescorings SET recorded_at = $2
         WHERE rescoring_id = $1 AND recorded_at IS NULL",
    )
    .bind(rescoring.uuid())
    .bind(OffsetDateTime::now_utc())
    .execute(&mut *transaction)
    .await?;
    if updated.rows_affected() == 0 {
        return Ok(None);
    }
    examinations::update_rescored(transaction, examination).await?;
    Ok(Some(AuditRecord::new("examination.rescore", &examination)))
}

/// A rescoring the kernel was asked for, as the table holds it.
#[derive(Debug)]
struct HeldRescoring {
    /// Its identifier.
    id: RescoringId,
    /// What replaces a version of the examination's test.
    replacement: Replacement,
    /// Who asked for it.
    actor: Actor,
    /// When it was last asked for.
    asked_at: OffsetDateTime,
    /// When it was recorded, once the kernel was known to have accepted it.
    recorded_at: Option<OffsetDateTime>,
}

/// Settles each rescoring of `organization` last asked for
/// [`SETTLING_TIME`] ago or earlier, whose request is no longer at work, as
/// `settle` does, with a client of its tenant from `kernel`, whose API
/// credential opens with `key`. An examination whose delivery the kernel
/// refuses to return is logged, and tried again by the next run.
///
/// # Errors
///
/// Returns the failure of the database, of the credential, or of the
/// kernel itself, which would fail every rescoring.
pub async fn settle_each(
    pool: &PgPool,
    kernel: &Kernel,
    key: &SealingKeys,
    organization: OrganizationId,
) -> Result<(), TenantError> {
    let mut transaction = organization_transaction(pool, organization).await?;
    let mut last_asked = load_last_asked(&mut transaction).await?;
    transaction.commit().await?;
    let asked_by = OffsetDateTime::now_utc() - SETTLING_TIME;
    last_asked.retain(|_, asked_at| *asked_at <= asked_by);
    if last_asked.is_empty() {
        return Ok(());
    }
    let client = kernel.client(pool, key, organization).await?;
    for examination in last_asked.into_keys().map(ExaminationId::from) {
        let done = settle(pool, &client, organization, examination).await;
        unless_refused(
            done,
            "the kernel refused to settle the rescoring of an examination, which the next run tries again",
            ("examination", json!(examination.to_string())),
        )?;
    }
    Ok(())
}

/// When the last rescoring that is not recorded was asked for, by
/// examination, of the organisation `transaction` acts for.
async fn load_last_asked(
    transaction: &mut PgConnection,
) -> Result<BTreeMap<Uuid, OffsetDateTime>, sqlx::Error> {
    let rows: Vec<(Uuid, OffsetDateTime)> = sqlx::query_as(
        "SELECT examination_id, max(asked_at) FROM rescorings
         WHERE recorded_at IS NULL GROUP BY examination_id",
    )
    .fetch_all(transaction)
    .await?;
    Ok(rows.into_iter().collect())
}

/// Every rescoring of `examination`, recorded or not, locked until
/// `transaction` ends, in the order they were asked for.
async fn lock_by_examination(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<Vec<HeldRescoring>, sqlx::Error> {
    type Row = (
        Uuid,
        String,
        i32,
        String,
        Option<Uuid>,
        OffsetDateTime,
        Option<OffsetDateTime>,
    );
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT rescoring_id, item_id, version, actor, actor_id, asked_at, recorded_at
         FROM rescorings WHERE examination_id = $1
         ORDER BY asked_at, rescoring_id FOR UPDATE",
    )
    .bind(examination.uuid())
    .fetch_all(transaction)
    .await?;
    rows.into_iter()
        .map(
            |(id, item, version, actor, actor_id, asked_at, recorded_at)| {
                Ok(HeldRescoring {
                    id: RescoringId::from(id),
                    replacement: Replacement {
                        item: item
                            .parse()
                            .expect("the database holds an item's identifier"),
                        version,
                    },
                    actor: Actor::read(&actor, actor_id)?,
                    asked_at,
                    recorded_at,
                })
            },
        )
        .collect()
}

/// Settles the rescorings of `examination` that are not recorded, by those
/// the kernel lists as accepted for its delivery, read with `client`: one
/// whose item version the kernel lists more often than it is recorded is
/// recorded for who asked for it, and any other is deleted, since its
/// request was answered with a failure and changed nothing. A rescoring
/// asked for or recorded meanwhile leaves them to the next run.
async fn settle(
    pool: &PgPool,
    client: &Client,
    organization: OrganizationId,
    examination: ExaminationId,
) -> Result<(), TenantError> {
    let mut transaction = organization_transaction(pool, organization).await?;
    let found = examinations::load(&mut transaction, examination).await?;
    transaction.commit().await?;
    let Some(delivery) = found.and_then(|found| found.delivery) else {
        return Ok(());
    };
    let read_at = OffsetDateTime::now_utc();
    let accepted = client.get_delivery(&delivery).await?.accepted_rescorings;
    let mut transaction = organization_transaction(pool, organization).await?;
    let held = lock_by_examination(&mut transaction, examination).await?;
    let moved = held.iter().any(|rescoring| {
        rescoring.recorded_at.unwrap_or(rescoring.asked_at) >= read_at
            || (rescoring.recorded_at.is_none() && rescoring.asked_at > read_at - SETTLING_TIME)
    });
    if moved {
        return Ok(());
    }
    let (recorded, unrecorded): (Vec<_>, Vec<_>) = held
        .into_iter()
        .partition(|rescoring| rescoring.recorded_at.is_some());
    let mut recorded: Vec<Replacement> = recorded
        .iter()
        .map(|rescoring| rescoring.replacement)
        .collect();
    for HeldRescoring {
        id,
        replacement,
        actor,
        ..
    } in unrecorded
    {
        let listed = replacement.to_kernel();
        let times_accepted = accepted
            .iter()
            .filter(|version| **version == listed)
            .count();
        let times_recorded = recorded
            .iter()
            .filter(|recorded| **recorded == replacement)
            .count();
        if times_accepted <= times_recorded {
            delete(&mut transaction, id).await?;
            continue;
        }
        let audited = record(&mut transaction, examination, id).await?;
        records::write(
            &mut transaction,
            organization,
            actor,
            audited.as_slice(),
            &[],
        )
        .await?;
        recorded.push(replacement);
    }
    transaction.commit().await?;
    Ok(())
}

/// A request to rescore an examination with a version of an item.
#[derive(Debug, ToSchema)]
pub(crate) struct RescoreExamination {
    /// The item, which the examination's test presents.
    item: ItemId,
    /// The version to put in the place of the one the test presents.
    #[schema(minimum = 1)]
    version: i32,
}

impl RescoreExamination {
    /// The request `members` hold.
    fn read(mut members: Members<ApiError>) -> Result<Self, ApiError> {
        let item = members.required("item", member::identifier::<ItemId>);
        let version = members.required("version", member::positive_integer);
        members.finish(
            item.zip(version)
                .map(|(item, version)| Self { item, version }),
        )
    }
}

#[utoipa::path(
    post,
    path = "/examinations/{examination}/rescoring",
    operation_id = "rescore_examination",
    tag = "results",
    summary = "Rescore an examination",
    description = "Has the kernel put a version of an item in the place of the one the examination's test presents, \
                   such as one whose answer key is corrected, and evaluate the responses to the item again in every \
                   completed attempt, in the background. Each result whose outcomes change gains a revision, and a \
                   released one is read as changed; marks stand. An item that the version cannot score \
                   keeps its score, and the result of the attempt says why with `not_rescored`. The \
                   examination lists the version and reports the progress, and the event `examination.rescored` \
                   says when the rescoring has ended. An attempt started afterwards presents the version.",
    params(("examination" = ExaminationId, Path, description = "The examination, published or closed"), IdempotencyKey),
    request_body(content = RescoreExamination, content_type = "application/json"),
    responses(
        (status = 202, description = "The rescoring is accepted: the examination, with its progress", body = RescoredExamination),
        (status = 400, description = "The path or the body cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        ResultsWriteChangeProblems,
        (status = 404, description = "No examination of the organisation has the identifier, or it names another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The examination is a draft: `examination_not_published`", body = Problem, content_type = "application/problem+json"),
        JsonProblems,
        (status = 422, description = "The body is invalid, the test does not present the item, or the kernel does not accept the version, such as one that declares another response or another externally scored outcome: `invalid_request`; or the version uses a feature the kernel does not deliver: `content_not_deliverable`; or the `Idempotency-Key` header is invalid: `invalid_request`, or names another request: `idempotency_key_reused`", body = Problem, content_type = "application/problem+json"),
        KernelProblems,
    ),
    security(("staff_session" = ["results:write"]), ("platform_credential" = ["results:write"])),
)]
pub(crate) async fn rescore(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    key: IdempotencyKey,
    named: Result<PathId<ExaminationId>, ApiError>,
    members: Members<ApiError>,
) -> Result<(StatusCode, Json<RescoredExamination>), ApiError> {
    let PathId(examination) = named?;
    let once =
        key.of(members.fingerprint("rescore an examination", &[examination.uuid().as_bytes()]));
    let RescoreExamination { item, version } = RescoreExamination::read(members)?;
    let replacement = Replacement { item, version };
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let (transaction, _, delivery) = published_or_closed(
        &state,
        organization,
        actor,
        (examination, Scope::ResultsWrite),
    )
    .await?;
    transaction.commit().await?;
    let pool = state.pool();
    let mut asked_for = None;
    if once.earlier(pool, organization).await?.is_none() {
        let kernel_key = once.kernel_key(organization, "rescore a delivery");
        let mut transaction = organization_transaction(pool, organization).await?;
        let rescoring = insert(
            &mut transaction,
            organization,
            examination,
            replacement,
            actor,
            &kernel_key,
        )
        .await?;
        let client = kernel::client_in(&state, &mut transaction, organization).await?;
        transaction.commit().await?;
        asked_for = Some(rescoring);
        let asked = client
            .rescore_delivery(&delivery, &replacement.to_kernel(), &kernel_key)
            .await;
        if let Err(error) = asked {
            if error.is_refusal() {
                let mut transaction = organization_transaction(pool, organization).await?;
                delete(&mut transaction, rescoring).await?;
                transaction.commit().await?;
            }
            return Err(kernel::refusal(&error));
        }
    }
    let rescored = act_once(
        &state.database,
        organization,
        actor,
        Access::Scope(Scope::ResultsWrite),
        &once,
        examination.to_string(),
        async |transaction| {
            // Recorded already when an earlier request with the key lost
            // the kernel's answer, and the queue's worker settled it.
            let audited = match asked_for {
                Some(rescoring) => record(transaction, examination, rescoring).await?,
                None => None,
            };
            let rescored = found(transaction, examination).await?;
            Ok(match audited {
                Some(audited) => Changed::recorded(rescored, audited),
                None => Changed::unchanged(rescored),
            })
        },
        async |transaction| found(transaction, examination).await,
    )
    .await?;
    Ok((
        StatusCode::ACCEPTED,
        Json(RescoredExamination::load(&state, organization, rescored).await?),
    ))
}
