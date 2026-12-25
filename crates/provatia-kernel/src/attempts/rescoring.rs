//! Rescoring a delivery: a client replaces a version of one of its items
//! with another that item processing accepts for re-evaluation, that the
//! test takes in its place, and that declares the externally scored outcomes
//! alike, the delivery records the replacement, and a bulk job re-evaluates
//! the recorded responses of every completed attempt against it, one attempt
//! at a time in the order of their identifiers, writing a result revision for
//! each attempt whose outcomes or the items left out of it change, and
//! skipping one whose stored state cannot be re-evaluated.
//! Neither the items an attempt presented nor its plan change.

use std::collections::BTreeMap;
use std::sync::Arc;

use axum::Json;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use provatia_api::fingerprint;
use provatia_qti::{AssessmentItem, Identifier};
use provatia_qti_runtime::{ItemContent, ItemInputError, ItemKey, ItemSession, TestContent};
use provatia_service::log;
use serde::{Deserialize, Serialize};
use serde_json::json;
use utoipa::ToSchema;
use uuid::Uuid;

use super::portable;
use super::result::scoring::outside_range;
use super::result::{self, Change};
use super::session::{AttemptSession, Restore};
use provatia_api::member;

use crate::api::body::Members;
use crate::api::idempotency::{Claim, IdempotencyKey};
use crate::api::problem::{ApiCredentialProblems, ApiError, Invalid, Problem};
use crate::content::cache::ContentCache;
use crate::content::test_content::{self, Replacements};
use crate::database::{Database, Transaction, tenant_transaction};
use crate::deliveries::rescorings::{self, Replacement, RunningRescoring};
use crate::deliveries::{self, Delivery};
use crate::events::EventActor;
use crate::id::{AttemptId, DeliveryId, ItemId, TenantId, TestId};
use crate::jobs::{self, Job};
use crate::queue::ProcessingFailure;
use crate::tenancy::authentication::Credential;
use crate::tenancy::scope::Scope;
use crate::timestamps::timestamp;

/// A rescoring that left an item as it was scored before.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub(super) struct LeftOut {
    /// The number of the item version the delivery was rescored with.
    #[schema(minimum = 1)]
    pub(super) version: i32,
    pub(super) reason: LeftOutReason,
}

/// Why a rescoring left an item out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub(super) enum LeftOutReason {
    /// The version is adaptive, and the candidate made several attempts:
    /// its score builds on every attempt, and only the responses of the
    /// last are kept.
    SeveralAdaptiveAttempts,
    /// The version's template processing would have shown the candidate
    /// other values, so that it scores answers to a question they never
    /// saw.
    OtherValues,
    /// An external scorer gave a score outside the range the version
    /// declares for its outcome.
    ScoreOutOfRange,
}

/// The rescorings of a delivery that left an item of one attempt out, by
/// number, each with the reason.
pub(super) type Refused = BTreeMap<i32, LeftOutReason>;

/// A request to rescore a delivery.
#[derive(Debug, ToSchema)]
struct RescoreDelivery {
    /// An item the delivery's test version pins.
    item: ItemId,
    /// The version of the item that replaces the one the delivery delivers:
    /// another one, whose response variables, and whose outcomes declared
    /// externally scored, are declared as in that version, and which binds
    /// a portable custom interaction to each response that version binds one
    /// to.
    #[schema(minimum = 1)]
    version: i32,
}

impl RescoreDelivery {
    fn read(body: Result<Members, ApiError>) -> Result<Self, ApiError> {
        let mut members = body?;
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
    path = "/deliveries/{delivery}/rescoring",
    operation_id = "rescore_delivery",
    tag = "deliveries",
    summary = "Rescore a delivery",
    description = "Replaces the version of one of the delivery's items with another version of it, which the kernel \
                   accepts when it declares the response variables and the externally scored outcomes of the \
                   version the delivery delivers, and no others, at least that version's other outcome variables, \
                   each with the same cardinality and base type, and every other variable that the test reads of \
                   it, when it binds a portable custom interaction to each response that version binds one to, and \
                   when it refers only to stimuli the delivery's test version pins. In the background, \
                   the recorded responses to the item in every completed attempt are re-evaluated against the \
                   replacement and outcome processing runs again; each attempt whose outcomes change gains a result \
                   revision, `rescored`, and one whose stored state cannot be re-evaluated is skipped. The delivery \
                   lists the replacement, and reports the rescoring's progress until it ends, which the event \
                   `delivery.rescored` records.",
    params(
        ("delivery" = DeliveryId, Path, description = "The delivery"),
        ("Idempotency-Key" = Option<String>, Header, nullable = false, description = "Makes a repeated request act on nothing; see the API conventions"),
    ),
    request_body(content = RescoreDelivery, content_type = "application/json"),
    responses(
        (status = 202, description = "The rescoring is accepted: the delivery, with its progress", body = Delivery),
        (status = 400, description = "The path cannot be decoded, or the body is not JSON: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such delivery, or an identifier of another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 413, description = "The body is longer than the endpoint accepts, which the API conventions give: `body_too_large`", body = Problem, content_type = "application/problem+json"),
        (status = 415, description = "The body is not `application/json`: `unsupported_media_type`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "A member of the body or the idempotency key is invalid: the item is not one the delivery's test pins, it has no such version, that version is the one the delivery delivers, or it declares its response variables or externally scored outcomes otherwise, lacks another outcome variable of the delivered version or declares it otherwise, lacks a variable that the test reads of it, binds no portable custom interaction to a response the delivered version binds one to, or refers to a stimulus the test version does not pin: `invalid_request`, `idempotency_key_reused`; or the version uses a feature the kernel does not deliver: `content_not_deliverable`", body = Problem, content_type = "application/problem+json"),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["deliveries:write"])),
)]
pub(crate) async fn rescore(
    credential: Credential,
    State(cache): State<Arc<ContentCache>>,
    idempotency_key: IdempotencyKey,
    delivery: Result<Path<String>, PathRejection>,
    body: Result<Members, ApiError>,
) -> Result<(StatusCode, Json<Delivery>), ApiError> {
    credential.require(Scope::DeliveriesWrite)?;
    let id: DeliveryId = provatia_api::from_path(&delivery?.0)?;
    let request = RescoreDelivery::read(body)?;
    let (mut transaction, _) =
        deliveries::ends::begin_request(&credential.database, credential.tenant, id).await?;
    let claim = idempotency_key
        .claim(
            &mut transaction,
            credential.tenant,
            &fingerprint(
                "rescore delivery",
                &[
                    id.to_string().as_bytes(),
                    request.item.to_string().as_bytes(),
                    &request.version.to_be_bytes(),
                ],
            ),
            id.uuid(),
        )
        .await?;
    if let Claim::New = claim {
        record(&mut transaction, &cache, (credential.tenant, id), &request).await?;
    }
    let delivery = deliveries::load(&mut transaction, id)
        .await?
        .ok_or_else(|| deliveries::not_found(id))?;
    transaction.commit().await?;
    Ok((StatusCode::ACCEPTED, Json(delivery)))
}

/// The replacements an attempt of `delivery` runs with when its plan pins
/// those of the delivery's rescorings up to the one numbered `pinned`, the
/// latest when it started, and its outcomes reflect those up to the one
/// numbered `scored`, which its item sessions were re-evaluated against but
/// for those in `refused`; and the items whose last rescoring is among
/// those, as [`split`] gives both.
pub(super) async fn replacements(
    transaction: &mut Transaction,
    delivery: DeliveryId,
    (pinned, scored): (i32, i32),
    refused: &Refused,
) -> Result<(Replacements, Vec<(ItemId, LeftOut)>), sqlx::Error> {
    if scored == 0 {
        return Ok((Replacements::default(), Vec::new()));
    }
    let recorded = rescorings::list_replacements(transaction, delivery, scored).await?;
    Ok(split(&recorded, pinned, refused))
}

/// Re-evaluates `attempt`, restored with every item and ended, against the
/// replacements its delivery's rescorings recorded since the one its
/// outcomes reflect, and returns them, each the latest version of its item;
/// `None` when they reflect the latest rescoring. An item with a session that
/// the version of a rescoring cannot score, as [`refusal`] finds, is left out
/// of that rescoring, and keeps its outcomes or takes those of an earlier one.
/// The delivery's row is locked FOR SHARE until the transaction ends, so a
/// rescoring recorded later waits for it.
pub(super) async fn reevaluate(
    transaction: &mut Transaction,
    attempt: &mut AttemptSession,
) -> Result<Option<Vec<(ItemId, i32)>>, ApiError> {
    let latest = rescorings::load_latest_rescoring(transaction, attempt.record.delivery).await?;
    let scored = attempt.record.scored_rescoring;
    if latest <= scored {
        return Ok(None);
    }
    let recorded =
        rescorings::list_replacements(transaction, attempt.record.delivery, latest).await?;
    let cache = Arc::clone(&attempt.record.cache);
    let mut refused = attempt.record.refused_rescorings.clone();
    let (replacements, left_out, applied, target) = loop {
        let (replacements, left_out) = split(&recorded, attempt.record.pinned_rescoring, &refused);
        let applied = latest_replacements(
            recorded
                .iter()
                .filter(|made| made.rescoring > scored && !refused.contains_key(&made.rescoring)),
        );
        let target = test_content::replaced(
            transaction,
            &cache,
            attempt.record.tenant,
            attempt.record.test,
            &replacements,
        )
        .await?;
        let before = refused.len();
        for replacement in &applied {
            let version = &target
                .item_version(replacement.item, replacement.version)?
                .content;
            if let Some(reason) = refusal(attempt, replacement.item, version)? {
                refused.insert(replacement.rescoring, reason);
            }
        }
        // Where one was refused, the rescoring of its item before it is tried.
        if refused.len() == before {
            break (replacements, left_out, applied, target);
        }
    };
    let unusable =
        |error: &dyn std::error::Error| ApiError::unusable_stored("attempt", &log::chain(error));
    let at = timestamp(attempt.record.now);
    let mut content = TestContent::clone(&attempt.record.content);
    for pinned in target.pins().values() {
        let Some(replacement) = applied.iter().find(|made| made.item == pinned.item) else {
            continue;
        };
        let version = &target
            .item_version(replacement.item, replacement.version)?
            .content;
        let keys: Vec<ItemKey> = attempt
            .plan
            .values()
            .map(|item| &item.key)
            .filter(|key| key.reference == pinned.reference)
            .cloned()
            .collect();
        // Once one instance of the reference is re-evaluated, the session
        // runs only with content that carries the version, which is put in
        // place once.
        let mut keys = keys.iter();
        let Some(first) = keys.next() else {
            continue;
        };
        attempt
            .session
            .reevaluate(&content, at, first, version)
            .map_err(|error| unusable(&error))?;
        content = content
            .with_item_version(&pinned.reference, Arc::clone(version))
            .map_err(|error| unusable(&error))?;
        for key in keys {
            attempt
                .session
                .reevaluate(&content, at, key, version)
                .map_err(|error| unusable(&error))?;
        }
    }
    attempt.record.content = target;
    attempt.record.scored_rescoring = latest;
    attempt.record.refused_rescorings = refused;
    attempt.record.replacements = replacements;
    attempt.record.left_out = left_out;
    Ok(Some(versions(&applied)))
}

/// Why `version` cannot score the sessions of `item` in `attempt`, for the
/// first that it cannot: that session refuses it
/// ([`provatia_qti_runtime::ItemSession::check_version`]), or holds a score
/// of an external scorer that `version` lets none give; `None` when it can
/// score each.
fn refusal(
    attempt: &AttemptSession,
    item: ItemId,
    version: &ItemContent,
) -> Result<Option<LeftOutReason>, ApiError> {
    for planned in attempt.plan.values().filter(|planned| planned.item == item) {
        let (content, session) = attempt.item(&planned.key)?;
        let delivered = attempt
            .record
            .content
            .delivered_item(&planned.key.reference)
            .unwrap_or(content);
        match session.check_version(delivered, version) {
            Ok(()) if holds_score_out_of_range(&session, version) => {
                return Ok(Some(LeftOutReason::ScoreOutOfRange));
            }
            Ok(()) => {}
            Err(ItemInputError::EarlierAttempts) => {
                return Ok(Some(LeftOutReason::SeveralAdaptiveAttempts));
            }
            Err(ItemInputError::OtherValues) => return Ok(Some(LeftOutReason::OtherValues)),
            Err(error) => {
                return Err(ApiError::unusable_stored("attempt", &log::chain(&error)));
            }
        }
    }
    Ok(None)
}

/// Whether `session`, closed, holds a score for an outcome `version` declares
/// externally scored that lies outside the range it declares.
fn holds_score_out_of_range(session: &ItemSession, version: &ItemContent) -> bool {
    let awaiting = session.awaiting_external_scores(version);
    version
        .item()
        .outcome_declarations
        .iter()
        .filter(|declared| declared.external_scored.is_some())
        .filter(|declared| {
            !awaiting
                .iter()
                .any(|(outcome, _)| **outcome == declared.identifier)
        })
        .any(|declared| {
            session
                .variable(&declared.identifier)
                .is_some_and(|score| outside_range(declared, &score).is_some())
        })
}

/// The next completed attempt of the delivery of `rescoring` whose
/// outcomes reflect a rescoring before its latest, after the last one its
/// job visited, in order of identifier: each step reads only the attempts
/// after that one.
pub(crate) async fn load_next(
    transaction: &mut Transaction,
    rescoring: RunningRescoring,
) -> Result<Option<AttemptId>, sqlx::Error> {
    // No attempt identifier sorts before the nil UUID.
    let after = rescoring.visited.map_or(Uuid::nil(), AttemptId::uuid);
    let attempt: Option<Uuid> = sqlx::query_scalar(
        "SELECT attempt_id FROM retrievable_attempts
         WHERE delivery_id = $1 AND state = 'completed' AND attempt_id > $2 AND scored_rescoring < $3
         ORDER BY attempt_id LIMIT 1",
    )
    .bind(rescoring.delivery.uuid())
    .bind(after)
    .bind(rescoring.latest)
    .fetch_optional(&mut **transaction)
    .await?;
    Ok(attempt.map(AttemptId::from))
}

/// Re-evaluates the completed attempt `attempt` of `tenant`, which a step of
/// the job of `rescoring` found, against the replacements of its delivery's
/// rescorings, with the content of `cache`, in a transaction of its own,
/// writing a result revision when its outcomes change. An attempt whose
/// stored state or content cannot be used is counted as skipped, in a
/// transaction of its own, unless the database failed, which leaves it to
/// be found again. An attempt removed since, or that reflects the latest
/// rescoring, is left as it is, so repeating the step changes nothing.
pub(crate) async fn rescore_attempt(
    database: &Database,
    cache: &Arc<ContentCache>,
    tenant: TenantId,
    rescoring: RunningRescoring,
    attempt: AttemptId,
) -> Result<(), ProcessingFailure> {
    let mut transaction = tenant_transaction(database, tenant).await?;
    let rescored = rescore_completed(&mut transaction, cache, tenant, rescoring, attempt).await;
    match rescored {
        Ok(()) => transaction.commit().await?,
        // A client asked for the attempt's removal since it was found.
        Err(problem) if problem.is_not_found() => {}
        // The problem was logged, with its cause, when it was made.
        Err(problem) if problem.is_service_failure() => return Err(ProcessingFailure::Attempt),
        // The problem was logged, with its cause, when it was made.
        Err(_) => {
            // Dropped, the transaction rolls back what the step wrote.
            drop(transaction);
            log::warning(
                "a rescoring skips an attempt that cannot be re-evaluated",
                [
                    ("tenant", json!(tenant)),
                    ("delivery", json!(rescoring.delivery)),
                    ("attempt", json!(attempt)),
                ],
            );
            let mut transaction = tenant_transaction(database, tenant).await?;
            rescorings::count_skipped(&mut transaction, rescoring, attempt).await?;
            transaction.commit().await?;
        }
    }
    Ok(())
}

/// Records the rescoring `request` asks for on the delivery of `tenant`,
/// with the content of `cache`, and queues its job unless one runs.
///
/// # Errors
///
/// Answers 404 for no such delivery, and refuses an item its test version
/// does not pin, a version the item lacks, the version the delivery
/// delivers, one whose response variables or externally scored outcomes
/// are declared otherwise than in the version delivered, one the test does
/// not take, one that binds no portable custom interaction to a response the
/// version delivered binds one to, and one that refers to a stimulus the test
/// version does not pin (`invalid_request`).
async fn record(
    transaction: &mut Transaction,
    cache: &ContentCache,
    (tenant, id): (TenantId, DeliveryId),
    request: &RescoreDelivery,
) -> Result<(), ApiError> {
    let invalid = |member: &str, detail: String| {
        ApiError::invalid_request(vec![Invalid::field(
            provatia_api::json_pointer(&[member]),
            detail,
        )])
    };
    // Counted before the delivery's row is locked, which would keep every
    // start and completion of it waiting for the count. An attempt completed
    // in between is re-evaluated without having been counted.
    let attempts = count_completed(transaction, id).await?;
    let (delivery, job) = rescorings::lock_for_rescoring(transaction, id)
        .await?
        .ok_or_else(|| deliveries::not_found(id))?;
    let recorded =
        rescorings::list_replacements(transaction, id, delivery.latest_rescoring).await?;
    let delivered = versions(&latest_replacements(&recorded));
    let test = (delivery.test, delivery.test_version);
    let replacements = Replacements::new(delivered, []);
    let current = test_content::replaced(transaction, cache, tenant, test, &replacements).await?;
    let pinned: Vec<_> = current
        .pins()
        .values()
        .filter(|pinned| pinned.item == request.item)
        .collect();
    if pinned.is_empty() {
        return Err(invalid(
            "item",
            format!("the test version the delivery {id} delivers pins no version of this item"),
        ));
    }
    if pinned
        .iter()
        .all(|pinned| pinned.version == request.version)
    {
        return Err(invalid(
            "version",
            format!("is the version of the item the delivery {id} delivers"),
        ));
    }
    let Some(version) =
        test_content::item_version(transaction, request.item, request.version).await?
    else {
        return Err(invalid(
            "version",
            format!(
                "the item {} has no version {}",
                request.item, request.version
            ),
        ));
    };
    let version = Arc::new(version);
    for reference in pinned.iter().map(|pinned| &pinned.reference) {
        let delivered = current.item(reference).ok_or_else(|| {
            ApiError::unusable_stored("content", "a pinned item reference is missing")
        })?;
        if let Some(response) = delivered.differing_response(&version) {
            return Err(invalid(
                "version",
                format!(
                    "declares the response variable {response} otherwise than the version the delivery delivers"
                ),
            ));
        }
        if let Some(outcome) = differing_external_outcome(delivered.item(), version.item()) {
            return Err(invalid(
                "version",
                format!(
                    "declares the externally scored outcome {outcome} otherwise than the version the delivery delivers"
                ),
            ));
        }
        if let Some(response) = unbound_response(delivered.item(), version.item()) {
            return Err(invalid(
                "version",
                format!(
                    "binds no portable custom interaction to the response {response}, which the version the delivery delivers binds one to"
                ),
            ));
        }
        if let Err(error) = current.with_item_version(reference, Arc::clone(&version)) {
            return Err(invalid("version", log::chain(&error)));
        }
    }
    let replacement = Replacement {
        rescoring: delivery.latest_rescoring + 1,
        item: request.item,
        version: request.version,
    };
    require_pinned_stimuli(transaction, cache, tenant, test, &recorded, replacement).await?;
    let job = if let Some(running) = job {
        running
    } else {
        let job = Uuid::now_v7();
        jobs::insert(transaction, tenant, job, Job::Rescoring).await?;
        job
    };
    rescorings::record_rescoring(transaction, (tenant, id), replacement, job, attempts).await?;
    Ok(())
}

/// Refuses `replacement`, of the delivery whose test version is `test` and
/// whose rescorings recorded `recorded`, where it refers to a stimulus the
/// test version does not pin: the stimuli a test version pins are those it
/// was stored with, and no candidate could be shown another.
///
/// # Errors
///
/// Refuses such a replacement (`invalid_request`).
async fn require_pinned_stimuli(
    transaction: &mut Transaction,
    cache: &ContentCache,
    tenant: TenantId,
    test: (TestId, i32),
    recorded: &[Replacement],
    replacement: Replacement,
) -> Result<(), ApiError> {
    let tried = Replacements::new(
        versions(&latest_replacements(recorded.iter().chain([&replacement]))),
        [],
    );
    let replaced = test_content::replaced(transaction, cache, tenant, test, &tried).await?;
    let presented = replaced.item_version(replacement.item, replacement.version)?;
    match replaced.unpinned_stimulus(presented) {
        Some(stimulus) => Err(ApiError::invalid_request(vec![Invalid::field(
            provatia_api::json_pointer(&["version"]),
            format!(
                "presents the stimulus {}, which the test version the delivery delivers does not pin",
                stimulus.href
            ),
        )])),
        None => Ok(()),
    }
}

/// Locks and restores `attempt` of `tenant`, completed, with every item and
/// the content of `cache`, re-evaluates it, and writes what that changes:
/// the record, each item session that changed, a result revision when its
/// outcomes or the items left out change, and the progress of `rescoring`, which the job that
/// found the attempt runs.
async fn rescore_completed(
    transaction: &mut Transaction,
    cache: &Arc<ContentCache>,
    tenant: TenantId,
    rescoring: RunningRescoring,
    attempt: AttemptId,
) -> Result<(), ApiError> {
    let mut attempt =
        AttemptSession::lock(transaction, cache, tenant, attempt, Restore::All).await?;
    let presented = attempt.presented();
    let before = attempt.item_sessions();
    let Some(applied) = reevaluate(transaction, &mut attempt).await? else {
        return Ok(());
    };
    attempt.update_record(transaction).await?;
    attempt.update_changed_items(transaction, &before).await?;
    let change = Change::Rescoring { items: applied };
    result::revise(
        transaction,
        &attempt,
        &presented,
        change,
        EventActor::Kernel,
    )
    .await?;
    // A rescoring recorded since the step found the attempt starts the job
    // again from the first attempt.
    let visited =
        (attempt.record.scored_rescoring == rescoring.latest).then_some(attempt.record.id);
    rescorings::count_rescored(transaction, attempt.record.delivery, visited).await?;
    Ok(())
}

/// The first response, in order of identifier, that a portable custom
/// interaction of `delivered` is bound to and none of `version` is, whose
/// stored interaction states `version` could then not take.
fn unbound_response<'i>(
    delivered: &'i AssessmentItem,
    version: &AssessmentItem,
) -> Option<&'i Identifier> {
    let bound = portable::bound_responses(version);
    portable::bound_responses(delivered)
        .into_iter()
        .find(|response| !bound.contains(response))
}

/// The first outcome, in order of identifier, that one of `delivered` and
/// `version` declares externally scored and the other declares otherwise:
/// not externally scored, or with another cardinality, base type, or
/// `external-scored` value.
fn differing_external_outcome<'i>(
    delivered: &'i AssessmentItem,
    version: &'i AssessmentItem,
) -> Option<&'i Identifier> {
    let declared = |item: &'i AssessmentItem| {
        item.outcome_declarations
            .iter()
            .filter_map(|declaration| {
                let scored = declaration.external_scored?;
                Some((
                    &declaration.identifier,
                    (declaration.cardinality, declaration.base_type, scored),
                ))
            })
            .collect::<BTreeMap<_, _>>()
    };
    let (ours, theirs) = (declared(delivered), declared(version));
    ours.keys()
        .chain(theirs.keys())
        .filter(|identifier| ours.get(*identifier) != theirs.get(*identifier))
        .min()
        .copied()
}

/// How many completed attempts `delivery` has, each of which the next
/// rescoring re-evaluates, since none reflects a rescoring not recorded.
async fn count_completed(
    transaction: &mut Transaction,
    delivery: DeliveryId,
) -> Result<i32, ApiError> {
    let count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM attempts
         WHERE delivery_id = $1 AND state = 'completed' AND removal IS NULL",
    )
    .bind(delivery.uuid())
    .fetch_one(&mut **transaction)
    .await?;
    i32::try_from(count).map_err(|_| {
        ApiError::internal(
            "a delivery holds more attempts than a count stores",
            [("delivery", json!(delivery))],
        )
    })
}

/// The replacements of `recorded`, rescorings in order, for an attempt whose
/// plan pins those of the rescorings up to the one numbered `pinned`, without
/// those in `refused`; and the items whose last rescoring is among those,
/// each with the version and the reason.
fn split(
    recorded: &[Replacement],
    pinned: i32,
    refused: &Refused,
) -> (Replacements, Vec<(ItemId, LeftOut)>) {
    let (before, after): (Vec<&Replacement>, Vec<&Replacement>) = recorded
        .iter()
        .filter(|made| !refused.contains_key(&made.rescoring))
        .partition(|made| made.rescoring <= pinned);
    let left_out = latest_replacements(recorded)
        .into_iter()
        .filter_map(|made| {
            let reason = *refused.get(&made.rescoring)?;
            let version = made.version;
            Some((made.item, LeftOut { version, reason }))
        })
        .collect();
    (
        Replacements::new(
            versions(&latest_replacements(before)),
            versions(&latest_replacements(after)),
        ),
        left_out,
    )
}

/// The latest rescoring of each item of `recorded`, rescorings in order, in
/// order of item.
fn latest_replacements<'r>(
    recorded: impl IntoIterator<Item = &'r Replacement>,
) -> Vec<Replacement> {
    recorded
        .into_iter()
        .map(|made| (made.item, *made))
        .collect::<BTreeMap<_, _>>()
        .into_values()
        .collect()
}

/// The item and the version of each of `replacements`.
fn versions(replacements: &[Replacement]) -> Vec<(ItemId, i32)> {
    replacements
        .iter()
        .map(|made| (made.item, made.version))
        .collect()
}
