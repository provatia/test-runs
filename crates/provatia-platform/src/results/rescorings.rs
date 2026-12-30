//! The rescoring of an examination, which the kernel carries out: a version of
//! an item is put in the place of the one the examination's test presents, or
//! the scoring of a version of the test, with the later versions of its items
//! that it holds, in the place of what the one it offers has, or an item is
//! annulled ([`super::annulments`]), and every completed attempt is evaluated
//! again. Each is stored with who asks for it before the kernel is asked, and
//! recorded once the kernel has accepted it, by the queue's worker, as work of
//! the kind [`Kind::Rescorings`], when the kernel's answer was lost. The module
//! owns the table `rescorings`.

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use futures_util::{StreamExt, TryStreamExt, stream};
use provatia_api::{Members, ResourceIdError, member};
use provatia_kernel_client::{
    AnnulledItem, Client, DeliveryId, ItemVersion, LeftOut, LeftOutReason, RequestError, Rescoring,
    RescoringProgress, ScoringVersion,
};
use serde::Serialize;
use sqlx::PgConnection;
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use super::endpoints::published_or_closed;
use super::rescoring_changes;
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, act_once};
use crate::api::idempotency::IdempotencyKey;
use crate::api::kernel;
use crate::api::path_id::PathId;
use crate::api::problem::{ApiError, KernelProblems};
use crate::database::organization_transaction;
use crate::examinations::endpoints::{RescoredExamination, found};
use crate::examinations::{self, withdrawals};
use crate::id::{ExaminationId, ItemId, OrganizationId, RescoringId, TestId};
use crate::kernel::descriptions::Descriptions;
use crate::kernel::{REQUESTS_AT_ONCE, SETTLING_TIME, Tenant, TenantError};
use crate::queue::{self, Kind};
use crate::records::{self, Actor, AuditRecord};
use crate::state::ApiState;

/// What a rescoring puts in the place of what an examination is scored by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Replacement {
    /// A version of an item its test presents.
    Item {
        /// The item.
        item: ItemId,
        /// The number of the version.
        version: i32,
    },
    /// The scoring of a version of its test, with the later versions of its
    /// items that it holds.
    Test {
        /// The test.
        test: TestId,
        /// The number of the version.
        version: i32,
    },
    /// The points of an item its test presents, for everyone given it.
    Annulment {
        /// The item.
        item: ItemId,
    },
}

/// A [`Replacement`], as the table holds it: an annulment names no version.
#[derive(sqlx::FromRow)]
struct HeldReplacement {
    content_id: String,
    version: Option<i32>,
}

impl From<Replacement> for HeldReplacement {
    fn from(replacement: Replacement) -> Self {
        let (content_id, version) = match replacement {
            Replacement::Item { item, version } => (item.to_string(), Some(version)),
            Replacement::Test { test, version } => (test.to_string(), Some(version)),
            Replacement::Annulment { item } => (item.to_string(), None),
        };
        Self {
            content_id,
            version,
        }
    }
}

impl TryFrom<HeldReplacement> for Replacement {
    type Error = ResourceIdError;

    fn try_from(held: HeldReplacement) -> Result<Self, ResourceIdError> {
        let Some(version) = held.version else {
            let item = held.content_id.parse()?;
            return Ok(Self::Annulment { item });
        };
        if let Ok(item) = held.content_id.parse() {
            return Ok(Self::Item { item, version });
        }
        let test = held.content_id.parse()?;
        Ok(Self::Test { test, version })
    }
}

impl Replacement {
    /// The replacement as the kernel is asked for it and lists it.
    fn to_kernel(self) -> Rescoring {
        let number = |version| u32::try_from(version).expect("a version is positive");
        match self {
            Self::Item { item, version } => Rescoring::ItemVersion(ItemVersion {
                item: provatia_kernel_client::ItemId::from(item.to_string()),
                version: number(version),
            }),
            Self::Test { version, .. } => Rescoring::ScoringVersion(ScoringVersion {
                test_version: number(version),
            }),
            Self::Annulment { item } => Rescoring::AnnulledItem(AnnulledItem {
                item: provatia_kernel_client::ItemId::from(item.to_string()),
                annulled: true,
            }),
        }
    }
}

/// What the rescorings of an examination did, as the kernel holds it.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Rescored {
    /// The item versions in the place of those its test presents.
    pub(crate) replacements: Vec<ReplacedItem>,
    /// The version of its test whose scoring is in the place of that of the
    /// one it offers, if one is.
    pub(crate) scored_test_version: Option<u32>,
    /// How many rescorings the kernel has accepted.
    pub(crate) accepted: usize,
    /// The progress of the rescoring, while one runs in the kernel.
    pub(crate) progress: Option<RescoringProgress>,
}

/// An item a rescoring replaced, by the version in its place.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, utoipa::ToSchema)]
pub(crate) struct ReplacedItem {
    /// The item.
    #[schema(value_type = ItemId)]
    pub(crate) item: provatia_kernel_client::ItemId,
    /// The title of the version.
    pub(crate) title: String,
    /// Its QTI identifier.
    pub(crate) qti_identifier: String,
    /// The number of the version.
    #[schema(minimum = 1)]
    pub(crate) version: u32,
}

/// The last rescoring of an item of a result, which left the item's score as
/// it was.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
pub(super) struct NotRescored {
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
                LeftOutReason::UnreadableAnswer => NotRescoredReason::AnswerUnreadable,
            },
        }
    }
}

provatia_api::named_values! {
    /// Why an item of a result could not be scored again.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum NotRescoredReason(
        "a reason an item was not rescored",
        "Why an item of a result could not be scored again."
    ) {
        /// The candidate tried an adaptive item more than once: its score
        /// builds on every try, and only the last answer is kept. A version
        /// that is not adaptive scores every candidate by that.
        TriedMoreThanOnce = "tried_more_than_once",
        /// The version would have shown the candidate the item otherwise, such
        /// as with another number. One that shows what the item showed, and
        /// corrects how it is scored, scores every candidate.
        ShownOtherwise = "shown_otherwise",
        /// The candidate's answer could not be read when the attempt ended, so
        /// that the item awaits its score until it is annulled.
        AnswerUnreadable = "answer_unreadable",
    }
}

/// What the rescorings of the examination of `delivery`, of `organization`,
/// did, read with `client`.
pub(crate) async fn load_rescored(
    client: &Client,
    descriptions: &Descriptions,
    organization: OrganizationId,
    delivery: &DeliveryId,
) -> Result<Rescored, RequestError> {
    let delivery = client.get_delivery(delivery).await?;
    let replacements = stream::iter(delivery.replacements)
        .map(async |ItemVersion { item, version }| {
            let described = descriptions
                .of_item(client, organization, (&item, version))
                .await?;
            Ok::<_, RequestError>(ReplacedItem {
                item,
                title: described.title.clone(),
                qti_identifier: described.qti_identifier.clone(),
                version,
            })
        })
        .buffered(REQUESTS_AT_ONCE)
        .try_collect()
        .await?;
    Ok(Rescored {
        replacements,
        scored_test_version: delivery.scored_test_version,
        accepted: delivery.accepted_rescorings.len(),
        progress: delivery.rescoring,
    })
}

/// Stores that `actor` asks the kernel, now and under `kernel_key`, to
/// rescore `examination`, of the organisation `organization`, which
/// `transaction` acts for, with `replacement`, an annulment for `reason`. A
/// repeat under the same key, as after an answer that was lost, is the same
/// rescoring.
///
/// # Errors
///
/// Returns the database's error.
pub async fn insert(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    examination: ExaminationId,
    (replacement, reason): (Replacement, Option<&str>),
    actor: Actor,
    kernel_key: &str,
) -> Result<RescoringId, sqlx::Error> {
    let held = HeldReplacement::from(replacement);
    let new = RescoringId::generate();
    let (id, asked_at): (Uuid, OffsetDateTime) = sqlx::query_as(
        "INSERT INTO rescorings
           (organization_id, rescoring_id, examination_id, content_id, version, reason, actor,
            actor_id, kernel_key, asked_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, clock_timestamp())
         ON CONFLICT (organization_id, kernel_key) DO UPDATE SET asked_at = EXCLUDED.asked_at
         RETURNING rescoring_id, asked_at",
    )
    .bind(organization)
    .bind(new)
    .bind(examination)
    .bind(held.content_id)
    .bind(held.version)
    .bind(reason)
    .bind(actor.kind())
    .bind(actor.id())
    .bind(kernel_key)
    .fetch_one(&mut *transaction)
    .await?;
    let id = RescoringId::from(id);
    // The first request stored with it what stood before.
    if id == new {
        rescoring_changes::begin(transaction, examination, id).await?;
    }
    queue::insert(transaction, Kind::Rescorings, asked_at + SETTLING_TIME).await?;
    Ok(id)
}

/// When the first of the unrecorded rescorings of the organisation
/// `transaction` acts for is to be settled, or `None` when it has none.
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
pub(crate) async fn delete(
    transaction: &mut PgConnection,
    rescoring: RescoringId,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM rescorings WHERE rescoring_id = $1 AND recorded_at IS NULL")
        .bind(rescoring)
        .execute(transaction)
        .await?;
    Ok(())
}

/// Records that the kernel accepted `rescoring`, of `examination`, and
/// returns the audit records of that, none when it was recorded before: one of
/// the examination and, where an item is annulled, one of the item.
pub(crate) async fn record(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    rescoring: RescoringId,
) -> Result<Vec<AuditRecord>, sqlx::Error> {
    let updated: Option<HeldReplacement> = sqlx::query_as(
        "UPDATE rescorings SET recorded_at = clock_timestamp()
         WHERE rescoring_id = $1 AND recorded_at IS NULL RETURNING content_id, version",
    )
    .bind(rescoring)
    .fetch_optional(&mut *transaction)
    .await?;
    let Some(recorded) = updated else {
        return Ok(Vec::new());
    };
    examinations::update_rescored(transaction, examination, None, None).await?;
    if recorded.version.is_some() {
        return Ok(vec![AuditRecord::new("examination.rescore", &examination)]);
    }
    Ok(vec![
        AuditRecord::new("examination.annul_item", &examination),
        AuditRecord::new("examination.annul_item", &recorded.content_id),
    ])
}

/// A rescoring the kernel was asked for, as the table holds it.
#[derive(Debug, sqlx::FromRow)]
struct HeldRescoring {
    /// Its identifier.
    #[sqlx(rename = "rescoring_id")]
    id: RescoringId,
    /// What it puts in place.
    #[sqlx(flatten, try_from = "HeldReplacement")]
    replacement: Replacement,
    /// Who asked for it.
    #[sqlx(flatten)]
    actor: Actor,
    /// When it was last asked for.
    asked_at: OffsetDateTime,
    /// When it was recorded, once the kernel was known to have accepted it.
    recorded_at: Option<OffsetDateTime>,
}

/// Settles the rescorings of each examination of `tenant` the last of which
/// was asked for [`SETTLING_TIME`] ago or earlier, whose request is no longer
/// at work.
///
/// # Errors
///
/// As [`Tenant::each`].
pub async fn settle_each(tenant: &Tenant) -> Result<(), TenantError> {
    let due = tenant.read(list_to_settle).await?;
    tenant
        .each(Kind::Rescorings, due, ToString::to_string, settle)
        .await
}

/// The examinations of the organisation `transaction` acts for with a
/// rescoring that is not recorded, the last asked for [`SETTLING_TIME`] ago or
/// earlier.
async fn list_to_settle(transaction: &mut PgConnection) -> Result<Vec<ExaminationId>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT examination_id FROM rescorings WHERE recorded_at IS NULL
         GROUP BY examination_id HAVING max(asked_at) <= now() - make_interval(secs => $1)
         ORDER BY examination_id",
    )
    .bind(SETTLING_TIME.as_seconds_f64())
    .fetch_all(transaction)
    .await
}

/// Every rescoring of `examination`, recorded or not, locked until
/// `transaction` ends, in the order they were asked for.
async fn lock_by_examination(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<Vec<HeldRescoring>, sqlx::Error> {
    sqlx::query_as(
        "SELECT rescoring_id, content_id, version, actor, actor_id, asked_at, recorded_at
         FROM rescorings WHERE examination_id = $1
         ORDER BY asked_at, rescoring_id FOR UPDATE",
    )
    .bind(examination)
    .fetch_all(transaction)
    .await
}

/// Settles the rescorings of `examination` that are not recorded, by those the
/// kernel lists as accepted for its delivery: one whose version the kernel
/// lists more often than it is recorded is recorded for who asked for it, and
/// any other is deleted, since its request was answered with a failure and
/// changed nothing. A rescoring asked for or recorded meanwhile leaves them to
/// the next run.
async fn settle(tenant: &Tenant, examination: &ExaminationId) -> Result<(), TenantError> {
    let examination = *examination;
    let found = tenant
        .read(async |transaction| examinations::load(transaction, examination).await)
        .await?;
    let Some((delivery, read_at)) = found.and_then(|held| Some((held.delivery?, held.read_at)))
    else {
        return Ok(());
    };
    let client = tenant.client().await?;
    let accepted = client.get_delivery(&delivery).await?.accepted_rescorings;
    let mut transaction = tenant.begin().await?;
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
            .filter(|rescoring| **rescoring == listed)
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
        records::write(&mut transaction, tenant.organization, actor, &audited, &[]).await?;
        recorded.push(replacement);
    }
    transaction.commit().await?;
    Ok(())
}

/// A request to rescore an examination: with a version of an item, with a
/// version of its test, or with the points of an item for everyone.
#[derive(Debug, ToSchema)]
#[serde(untagged)]
enum RescoreExamination {
    /// With a version of an item.
    Item {
        /// The item, which the examination's test presents.
        item: ItemId,
        /// The version to put in the place of the one the test presents.
        #[schema(minimum = 1)]
        version: i32,
    },
    /// With a version of its test.
    Test {
        /// The version whose scoring, and whose later versions of items, to
        /// put in the place of those of the one the examination offers.
        #[schema(minimum = 1)]
        test_version: i32,
    },
    /// By annulling an item: everyone given it has its points.
    Annulment {
        /// The item, which the examination's test presents.
        item: ItemId,
        /// Always `true`.
        #[expect(
            dead_code,
            reason = "the schema of the member, which tells the request apart"
        )]
        annulled: bool,
        /// Why, in 1 to 500 characters, none a control character.
        #[schema(min_length = 1, max_length = 500)]
        reason: String,
    },
}

impl RescoreExamination {
    /// The request `members` hold.
    fn read(mut members: Members<ApiError>) -> Result<Self, ApiError> {
        let test_version = members.optional("test_version", member::positive_integer);
        if test_version.is_some() || members.has_faults() {
            return members.finish(test_version.map(|test_version| Self::Test { test_version }));
        }
        let item = members.required("item", member::identifier::<ItemId>);
        let annulled = members.optional("annulled", |value| match value.as_bool() {
            Some(true) => Ok(true),
            _ => Err("must be true".to_owned()),
        });
        if let Some(annulled) = annulled {
            let reason = members.required("reason", withdrawals::reason);
            return members.finish(item.zip(reason).map(|(item, reason)| Self::Annulment {
                item,
                annulled,
                reason,
            }));
        }
        let version = members.required("version", member::positive_integer);
        members.finish(
            item.zip(version)
                .map(|(item, version)| Self::Item { item, version }),
        )
    }

    /// What it puts in the place of what an examination that offers `test` is
    /// scored by, and why, where it annuls an item.
    fn replacement(&self, test: TestId) -> (Replacement, Option<&str>) {
        match *self {
            Self::Item { item, version } => (Replacement::Item { item, version }, None),
            Self::Test { test_version } => {
                let version = test_version;
                (Replacement::Test { test, version }, None)
            }
            Self::Annulment {
                item, ref reason, ..
            } => (Replacement::Annulment { item }, Some(reason)),
        }
    }
}

#[utoipa::path(
    post,
    path = "/examinations/{examination}/rescoring",
    operation_id = "rescore_examination",
    tag = "results",
    summary = "Rescore an examination",
    description = "Has the kernel put a version of an item in the place of the one the examination's test presents, \
                   such as one whose answer key is corrected, or the scoring of a version of the test in the place of \
                   that of the one it offers, such as one whose conversion table is corrected, with the later \
                   versions of its items that this one holds, and score every completed attempt again, in the \
                   background. An item whose version gives other points at most goes with a version of the test that \
                   holds it, where the test declares a highest score. Or it annuls an item found faulty, with why: \
                   every candidate given it has its points, whatever they answered, until a later rescoring with \
                   the item takes the place of that. A version that gives 0 for any answer takes its points from \
                   everyone instead. Each result that other versions then score \
                   gains a revision, and a released one is read as changed. A mark stands, unless its score lies \
                   outside the range that the version gives the outcome: the response then awaits a mark again. An \
                   item that the version cannot score \
                   keeps its score, and the result of the attempt says why with `not_rescored`. A score that a CAT \
                   engine computed stays too, and its `engine_outcomes` say that it is `outdated`. The \
                   examination reports the progress and what it was rescored with, and the event \
                   `examination.rescored` says when the rescoring has ended. An attempt started afterwards presents \
                   the version of the item; of a test it takes the scoring alone.",
    params(("examination" = ExaminationId, Path, description = "The examination, published or closed"), IdempotencyKey),
    request_body(content = RescoreExamination, content_type = "application/json"),
    responses(
        (status = 202, description = "The rescoring is accepted: the examination, with its progress", body = RescoredExamination),
        (status = 409, description = "The examination is a draft: `examination_not_published`"),
        (status = 422, description = "The body is invalid, the test does not present the item, or the kernel does not accept the version, such as one of an item that declares another response, one worth other points than the test counts, or one of the test that changes more than its scoring, or the item cannot be annulled, which `GET /v1/examinations/{examination}/annulments/{item}` says before: `invalid_request`; or the version uses a feature the kernel does not deliver: `content_not_deliverable`"),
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
    let request = RescoreExamination::read(members)?;
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let (transaction, offered, delivery) = published_or_closed(
        &state,
        organization,
        actor,
        (examination, Scope::ResultsWrite),
    )
    .await?;
    transaction.commit().await?;
    let asked = request.replacement(offered.settings.test);
    let pool = state.pool();
    let mut asked_for = None;
    if once.earlier(pool, organization).await?.is_none() {
        let kernel_key = once.kernel_key(organization, "rescore a delivery");
        let mut transaction = organization_transaction(pool, organization).await?;
        let rescoring = insert(
            &mut transaction,
            organization,
            examination,
            asked,
            actor,
            &kernel_key,
        )
        .await?;
        let client = kernel::client_in(&state, &mut transaction, organization).await?;
        transaction.commit().await?;
        asked_for = Some(rescoring);
        let rescored = client
            .rescore_delivery(&delivery, &asked.0.to_kernel(), &kernel_key)
            .await;
        if let Err(error) = rescored {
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
                None => Vec::new(),
            };
            let rescored = found(transaction, examination).await?;
            Ok(Changed::of_each(rescored, audited, Vec::new()))
        },
        async |transaction| found(transaction, examination).await,
    )
    .await?;
    Ok((
        StatusCode::ACCEPTED,
        Json(RescoredExamination::load(&state, organization, rescored).await?),
    ))
}
