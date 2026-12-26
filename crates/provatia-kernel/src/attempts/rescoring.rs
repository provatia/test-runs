//! Rescoring a delivery: a client replaces a version of one of its items
//! with another that item processing accepts for re-evaluation, that the
//! test takes in its place, and that declares the externally scored outcomes
//! alike, or the scoring of its test with that of another version that nothing
//! else of the test differs in, with the later versions of its items that this
//! one pins; the delivery records the replacements, and a bulk job re-evaluates
//! every completed attempt against them, one attempt at a time in the order of
//! their identifiers, writing a result revision for each attempt whose
//! outcomes, the versions that gave them, or the items left out of it change,
//! and skipping one whose stored state cannot be re-evaluated.
//! An item found faulty is annulled so: every candidate given it has the points
//! of the version that scores the delivery, whatever they answered.
//! Neither the items an attempt presented nor its plan change.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use axum::Json;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use provatia_api::fingerprint;
use provatia_qti_runtime::{ItemContent, ItemInputError, ItemKey, ItemSession, TestContent};
use provatia_service::log;
use serde::{Deserialize, Serialize};
use serde_json::json;
use utoipa::ToSchema;
use uuid::Uuid;

use super::annulment;
use super::corrected_content::{self, Difference};
use super::result::scoring::outside_range;
use super::result::{self, Change};
use super::session::{AttemptSession, Restore};
use provatia_api::member;

use crate::api::body::Members;
use crate::api::idempotency::{Claim, IdempotencyKey};
use crate::api::problem::{ApiCredentialProblems, ApiError, Invalid, Problem};
use crate::content::cache::ContentCache;
use crate::content::cached_test::CachedTest;
use crate::content::pins::PinnedItem;
use crate::content::test_content::{self, ItemReplacement, Replacements};
use crate::database::{Database, Transaction, tenant_transaction};
use crate::deliveries::rescorings::{self, Replaced, Replacement, RunningRescoring};
use crate::deliveries::{self, Delivery, Rescoring};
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

/// What a request to rescore a delivery puts in place: the version of what is
/// replaced, an item the delivery's test version pins or the scoring of the
/// test; or the points of an item it annuls, which names no version.
fn read_request(body: Result<Members, ApiError>) -> Result<(Replaced, Option<i32>), ApiError> {
    let mut members = body?;
    let test_version = members.optional("test_version", member::positive_integer);
    if test_version.is_some() || members.has_faults() {
        return members.finish(test_version.map(|version| (Replaced::Scoring, Some(version))));
    }
    let item = members.required("item", member::identifier::<ItemId>);
    let annulled = members.optional("annulled", |value| match value.as_bool() {
        Some(true) => Ok(()),
        _ => Err("must be true".to_owned()),
    });
    if annulled.is_some() || members.has_faults() {
        return members.finish(item.map(|item| (Replaced::Annulled(item), None)));
    }
    let version = members.required("version", member::positive_integer);
    members.finish(item.map(Replaced::Item).zip(version.map(Some)))
}

#[utoipa::path(
    post,
    path = "/deliveries/{delivery}/rescoring",
    operation_id = "rescore_delivery",
    tag = "deliveries",
    summary = "Rescore a delivery",
    description = "Replaces the version of one of the delivery's items with another version of it, which the kernel \
                   accepts when it declares the response variables and the externally scored outcomes of the version \
                   the delivery delivers, and no others, at least that version's other outcome variables, each with \
                   the same cardinality and base type, and every other variable that the test reads of it, when it \
                   binds a portable custom interaction to each response that version binds one to, and when it \
                   refers only to stimuli the delivery's test version pins. A version of an item that declares \
                   another highest score is accepted alone only where the test declares none for an outcome of its \
                   own. Or replaces the scoring of the delivery's test with that of another version of it, \
                   `test_version`: its outcome declarations, its outcome processing, and the weights, variable \
                   mappings, and categories of its item references, together with the later versions of its items \
                   that it pins, each of which the kernel accepts as it does one alone. Or annuls an item found \
                   faulty, `annulled`: every candidate given it has the points of the version that scores it, \
                   whatever they answered, until a rescoring with a version of the item takes the place of that; an \
                   item with an externally scored outcome is not annulled, and neither is one that says no highest \
                   score. The kernel accepts a version \
                   that differs in nothing else from the version delivered but titles and tool names, and that \
                   declares every outcome of that one, with its cardinality, base type, and `external-scored` value, \
                   and no further externally scored one. In the background, the recorded responses to the item, if \
                   one was replaced, are re-evaluated in every completed attempt, and outcome processing runs again; \
                   each attempt that other versions then score gains a result revision, `rescored`, which names \
                   them, and one whose stored state cannot be re-evaluated is skipped. The delivery lists what was \
                   put in place, and reports the rescoring's progress until it ends, which the event \
                   `delivery.rescored` records.",
    params(
        ("delivery" = DeliveryId, Path, description = "The delivery"),
        ("Idempotency-Key" = Option<String>, Header, nullable = false, description = "Makes a repeated request act on nothing; see the API conventions"),
    ),
    request_body(content = Rescoring, content_type = "application/json"),
    responses(
        (status = 202, description = "The rescoring is accepted: the delivery, with its progress", body = Delivery),
        (status = 400, description = "The path cannot be decoded, or the body is not JSON: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such delivery, or an identifier of another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 413, description = "The body is longer than the endpoint accepts, which the API conventions give: `body_too_large`", body = Problem, content_type = "application/problem+json"),
        (status = 415, description = "The body is not `application/json`: `unsupported_media_type`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "A member of the body or the idempotency key is invalid: the item is not one the delivery's test pins, it has no such version, that version is the one the delivery delivers, or it declares its response variables or externally scored outcomes otherwise, lacks another outcome variable of the delivered version or declares it otherwise, lacks a variable that the test reads of it, binds no portable custom interaction to a response the delivered version binds one to, refers to a stimulus the test version does not pin, or has another highest score than the one the test counts; or the test has no such version, that version is the one whose scoring is in force, or it differs in more than its scoring, each difference by its own error at `/test_version`: `invalid_request`, `idempotency_key_reused`; or the version uses a feature the kernel does not deliver: `content_not_deliverable`", body = Problem, content_type = "application/problem+json"),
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
    let (replaced, version) = read_request(body)?;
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
                    match replaced {
                        Replaced::Item(item) => item.to_string(),
                        Replaced::Scoring => "scoring".to_owned(),
                        Replaced::Annulled(item) => format!("annulled {item}"),
                    }
                    .as_bytes(),
                    &version.unwrap_or_default().to_be_bytes(),
                ],
            ),
            id.uuid(),
        )
        .await?;
    if let Claim::New = claim {
        let requested = (replaced, version);
        record(&mut transaction, &cache, (credential.tenant, id), requested).await?;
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
/// outcomes reflect, and returns the change, the latest version of each item
/// and of the test's scoring; `None` when they reflect the latest rescoring.
/// An item with a session that the version of a rescoring cannot score, as
/// [`refusal`] finds, is left out of that rescoring, and keeps its outcomes
/// or takes those of an earlier one. The delivery's row is locked FOR SHARE
/// until the transaction ends, so a rescoring recorded later waits for it.
pub(super) async fn reevaluate(
    transaction: &mut Transaction,
    attempt: &mut AttemptSession,
) -> Result<Option<Change>, ApiError> {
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
        let applied: BTreeSet<ItemId> = recorded
            .iter()
            .filter(|made| made.rescoring > scored && !refused.contains_key(&made.rescoring))
            .filter_map(|made| made.replaced.item())
            .collect();
        let target = test_content::replaced(
            transaction,
            &cache,
            attempt.record.tenant,
            attempt.record.test,
            &replacements,
        )
        .await?;
        let before = refused.len();
        for item in &applied {
            let Some(reason) = refusal(attempt, *item, &target)? else {
                continue;
            };
            // It is the version that cannot score the attempt, whether or not
            // the item was annulled since.
            let made = recorded.iter().rfind(|made| {
                made.replaced == Replaced::Item(*item) && !refused.contains_key(&made.rescoring)
            });
            refused.extend(made.map(|made| (made.rescoring, reason)));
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
        if !applied.contains(&pinned.item) {
            continue;
        }
        let version = target.item_at(&pinned.reference)?;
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
    let replaced = &attempt.record.replacements;
    let is_scored_otherwise = replacements.scoring() != replaced.scoring();
    let items = versions_in_place(applied, replaced, &replacements);
    if is_scored_otherwise {
        attempt
            .session
            .reevaluate_outcomes(&target, at)
            .map_err(|error| unusable(&error))?;
    }
    attempt.record.content = target;
    attempt.record.scored_rescoring = latest;
    attempt.record.refused_rescorings = refused;
    attempt.record.replacements = replacements;
    attempt.record.left_out = left_out;
    Ok(Some(Change::Rescoring {
        items,
        test_version: attempt
            .record
            .replacements
            .scoring()
            .filter(|_| is_scored_otherwise),
    }))
}

/// The version that rescorings put in place for each item of `applied`, which
/// `before` scored and `after` scores: none for one that they only annulled.
fn versions_in_place(
    applied: BTreeSet<ItemId>,
    before: &Replacements,
    after: &Replacements,
) -> Vec<(ItemId, i32)> {
    applied
        .into_iter()
        .filter_map(|item| {
            let (before, after) = (before.of(item), after.of(item));
            let is_corrected = before.annulled.is_some() && after.annulled.is_none();
            let is_in_place = is_corrected || before.version != after.version;
            Some((item, after.version.filter(|_| is_in_place)?))
        })
        .collect()
}

/// Why the version of `item` in `target` cannot score its sessions in
/// `attempt`, for the first that it cannot: that session refuses it
/// ([`provatia_qti_runtime::ItemSession::check_version`]), or holds a score
/// of an external scorer that the version lets none give; `None` when it can
/// score each.
fn refusal(
    attempt: &AttemptSession,
    item: ItemId,
    target: &CachedTest,
) -> Result<Option<LeftOutReason>, ApiError> {
    for planned in attempt.plan.values().filter(|planned| planned.item == item) {
        let version = target.item_at(&planned.key.reference)?;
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
/// writing a result revision when other versions score it. An attempt whose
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

/// Records on the delivery of `tenant` the rescoring that puts version
/// `version` of what is `replaced` in place, or annuls an item, with the
/// content of `cache`, and queues its job unless one runs.
///
/// # Errors
///
/// Answers 404 for no such delivery, and refuses what [`require_item`],
/// [`require_scoring`], and [`annulment::points_of`] refuse.
async fn record(
    transaction: &mut Transaction,
    cache: &ContentCache,
    (tenant, id): (TenantId, DeliveryId),
    (replaced, version): (Replaced, Option<i32>),
) -> Result<(), ApiError> {
    // Counted before the delivery's row is locked, which would keep every
    // start and completion of it waiting for the count. An attempt completed
    // in between is re-evaluated without having been counted.
    let attempts = count_completed(transaction, id).await?;
    let (delivery, job) = rescorings::lock_for_rescoring(transaction, id)
        .await?
        .ok_or_else(|| deliveries::not_found(id))?;
    let latest = delivery.latest_rescoring;
    let mut made = rescorings::list_replacements(transaction, id, latest).await?;
    let (in_force, _) = split(&made, latest, &Refused::new());
    let test = (delivery.test, delivery.test_version);
    let current = test_content::replaced(transaction, cache, tenant, test, &in_force).await?;
    let version = match replaced {
        Replaced::Annulled(item) => annulment::points_of(&current, item)?.version,
        Replaced::Item(_) | Replaced::Scoring => version.unwrap_or_default(),
    };
    let items = match replaced {
        Replaced::Item(item) => {
            require_item(transaction, (test, &current), (item, version)).await?;
            BTreeMap::new()
        }
        Replaced::Scoring => {
            require_scoring(transaction, (id, &delivery), &current, version).await?
        }
        Replaced::Annulled(_) => BTreeMap::new(),
    };
    let mut next = latest;
    let mut replacement = |replaced, version| {
        next += 1;
        Replacement {
            rescoring: next,
            replaced,
            version,
        }
    };
    let items: Vec<Replacement> = items
        .into_iter()
        .map(|(item, version)| replacement(Replaced::Item(item), version))
        .collect();
    let asked = replacement(replaced, version);
    if replaced == Replaced::Scoring {
        // The kernel runs the scoring with the items it brings.
        made.extend(items.iter().chain([&asked]));
        let (scored, _) = split(&made, asked.rescoring, &Refused::new());
        test_content::replaced(transaction, cache, tenant, test, &scored).await?;
    }
    let job = if let Some(running) = job {
        running
    } else {
        let job = Uuid::now_v7();
        jobs::insert(transaction, tenant, job, Job::Rescoring).await?;
        job
    };
    rescorings::record_rescoring(transaction, id, (&items, asked), job, attempts).await?;
    Ok(())
}

/// Requires that version `version` of `item` can replace the one in
/// `current`, what scores a delivery of the test version `test`, alone.
///
/// # Errors
///
/// Refuses an item the delivery's test version does not pin, a version the
/// item lacks, the one the delivery delivers, unless the item is annulled,
/// which that version takes the place of, and each difference that
/// [`corrected_content::ComparedItem::refused_alone`] names
/// (`invalid_request`); and a version the kernel does not deliver
/// (`content_not_deliverable`).
async fn require_item(
    transaction: &mut Transaction,
    (test, current): ((TestId, i32), &CachedTest),
    (item, version): (ItemId, i32),
) -> Result<(), ApiError> {
    let pins = || current.pins().values().filter(|pinned| pinned.item == item);
    let pinned: BTreeSet<i32> = pins().map(|pinned| pinned.version).collect();
    if pinned.is_empty() {
        return Err(not_pinned());
    }
    let is_annulled = |pinned: &PinnedItem| {
        let content = current.item(&pinned.reference);
        content.is_some_and(ItemContent::is_annulled)
    };
    if pinned == BTreeSet::from([version]) && !pins().any(is_annulled) {
        let detail = "is the version of the item the delivery delivers";
        return Err(invalid("version", [detail.to_owned()]));
    }
    let requested = BTreeSet::from([(item, version)]);
    let compared =
        corrected_content::compare_items(transaction, (test, current), &requested).await?;
    let compared = compared.into_values().next().ok_or_else(|| {
        invalid(
            "version",
            [format!("the item {item} has no version {version}")],
        )
    })??;
    refuse("version", compared.refused_alone(current))
}

/// The versions of items that version `version` of the test of the delivery
/// `id`, which `current` scores, puts in place with its scoring.
///
/// # Errors
///
/// Refuses a version the test lacks, the one whose scoring is in force, and
/// one that cannot score the delivery's attempts, each difference that
/// [`corrected_content::compare_test`] finds named (`invalid_request`).
async fn require_scoring(
    transaction: &mut Transaction,
    (id, delivery): (DeliveryId, &Delivery),
    current: &CachedTest,
    version: i32,
) -> Result<BTreeMap<ItemId, i32>, ApiError> {
    let (test, scored) = (delivery.test, delivery.scored_test_version);
    if scored.unwrap_or(delivery.test_version) == version {
        let detail = "is the version of the test whose scoring the delivery has";
        return Err(invalid("test_version", [detail.to_owned()]));
    }
    let compared = corrected_content::compare_test(transaction, (id, delivery), current, version)
        .await?
        .ok_or_else(|| {
            invalid(
                "test_version",
                [format!("the test {test} has no version {version}")],
            )
        })?;
    refuse("test_version", compared.differences)?;
    Ok(compared.items)
}

/// Refuses a request whose member `member` names a version with
/// `differences`, unless there are none.
fn refuse(member: &str, differences: impl IntoIterator<Item = Difference>) -> Result<(), ApiError> {
    let mut details = differences
        .into_iter()
        .map(|difference| difference.detail)
        .peekable();
    match details.peek() {
        Some(_) => Err(invalid(member, details)),
        None => Ok(()),
    }
}

/// The refusal of an item that the test version a delivery delivers does not
/// pin.
pub(super) fn not_pinned() -> ApiError {
    let detail = "the test version the delivery delivers pins no version of this item";
    invalid("item", [detail.to_owned()])
}

/// The refusal of a request for its member `member`, for each of `details`.
pub(super) fn invalid(member: &str, details: impl IntoIterator<Item = String>) -> ApiError {
    let pointer = provatia_api::json_pointer(&[member]);
    let faults = details
        .into_iter()
        .map(|detail| Invalid::field(pointer.clone(), detail));
    ApiError::invalid_request(faults.collect())
}

/// Locks and restores `attempt` of `tenant`, completed, with every item and
/// the content of `cache`, re-evaluates it, and writes what that changes:
/// the record, each item session that changed, a result revision when its
/// outcomes or the items left out change, and the progress of `rescoring`,
/// which the job that found the attempt runs.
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
    let Some(change) = reevaluate(transaction, &mut attempt).await? else {
        return Ok(());
    };
    attempt.update_record(transaction).await?;
    attempt.update_changed_items(transaction, &before).await?;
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
/// those in `refused`, with the scoring of the latest; and the items whose
/// last rescoring is among those, each with the version and the reason.
fn split(
    recorded: &[Replacement],
    pinned: i32,
    refused: &Refused,
) -> (Replacements, Vec<(ItemId, LeftOut)>) {
    let made = || {
        let made = recorded.iter();
        made.filter(|made| !refused.contains_key(&made.rescoring))
    };
    let later: BTreeSet<ItemId> = made()
        .filter(|made| made.rescoring > pinned)
        .filter_map(|made| made.replaced.item())
        .collect();
    let mut after = in_place(made());
    after.retain(|item, _| later.contains(item));
    let last: BTreeMap<ItemId, &Replacement> = recorded
        .iter()
        .filter_map(|made| Some((made.replaced.item()?, made)))
        .collect();
    let left_out = last
        .into_iter()
        .filter_map(|(item, made)| {
            let reason = *refused.get(&made.rescoring)?;
            let version = made.version;
            Some((item, LeftOut { version, reason }))
        })
        .collect();
    let scoring = recorded
        .iter()
        .rfind(|made| made.replaced == Replaced::Scoring);
    (
        Replacements::new(
            in_place(made().filter(|made| made.rescoring <= pinned)),
            after,
        )
        .scored_by(scoring.map(|made| made.version)),
        left_out,
    )
}

/// What scores each item that one of `made`, rescorings in order, replaces: the
/// last version, and the points of the item where it was annulled since.
fn in_place<'r>(
    made: impl IntoIterator<Item = &'r Replacement>,
) -> BTreeMap<ItemId, ItemReplacement> {
    let mut items: BTreeMap<ItemId, ItemReplacement> = BTreeMap::new();
    for made in made {
        match made.replaced {
            Replaced::Item(item) => {
                let version = Some(made.version);
                let annulled = None;
                items.insert(item, ItemReplacement { version, annulled });
            }
            Replaced::Annulled(item) => {
                items.entry(item).or_default().annulled = Some(made.version);
            }
            Replaced::Scoring => {}
        }
    }
    items
}
