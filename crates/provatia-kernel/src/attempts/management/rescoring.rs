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
use provatia_api::{fingerprint, member};
use provatia_qti_runtime::ItemContent;
use serde_json::json;
use uuid::Uuid;

use super::annulment;
use super::corrected_content::{self, Difference};
use crate::api::body::Members;
use crate::api::idempotency::{Claim, IdempotencyKey};
use crate::api::problem::{ApiCredentialProblems, ApiError, Invalid, Problem};
use crate::attempts::reevaluation::{self, Refused};
use crate::content::cache::ContentCache;
use crate::content::cached_test::CachedTest;
use crate::content::pins::PinnedItem;
use crate::content::test_content;
use crate::database::Transaction;
use crate::deliveries::rescorings::{self, Replaced, Replacement};
use crate::deliveries::{self, Delivery, Rescoring};
use crate::id::{DeliveryId, ItemId, TenantId, TestId};
use crate::jobs::{self, Job};
use crate::tenancy::authentication::Credential;
use crate::tenancy::scope::Scope;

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
    // Counted before the delivery's row is locked, and what it puts in place
    // read, which may wait for room: the lock keeps every start and completion
    // of the delivery waiting. An attempt completed in between is re-evaluated
    // without having been counted.
    let attempts = count_completed(transaction, id).await?;
    let missing = || deliveries::not_found(id);
    let read = deliveries::load(transaction, id)
        .await?
        .ok_or_else(missing)?;
    let requested = (replaced, version);
    let mut made = replacements(transaction, cache, tenant, (id, &read), requested).await?;
    let (delivery, job) = rescorings::lock_for_rescoring(transaction, id)
        .await?
        .ok_or_else(missing)?;
    if delivery.latest_rescoring != read.latest_rescoring {
        // Another was recorded meanwhile, which this one follows.
        made = replacements(transaction, cache, tenant, (id, &delivery), requested).await?;
    }
    let (items, asked) = made;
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

/// What the next rescoring of the delivery `id` of `tenant` puts in place, as
/// [`record`] is asked to: the versions of items that the scoring of a test
/// brings with it, and what was asked for.
async fn replacements(
    transaction: &mut Transaction,
    cache: &ContentCache,
    tenant: TenantId,
    (id, delivery): (DeliveryId, &Delivery),
    (replaced, version): (Replaced, Option<i32>),
) -> Result<(Vec<Replacement>, Replacement), ApiError> {
    let latest = delivery.latest_rescoring;
    let mut made = rescorings::list_replacements(transaction, id, latest).await?;
    let (in_force, _) = reevaluation::split(&made, latest, &Refused::new());
    let test = (delivery.test, delivery.test_version);
    let current = test_content::replaced(transaction, cache, tenant, test, &in_force).await?;
    let version = match replaced {
        Replaced::Annulled(item) => annulment::points_of(&current, item)?.version,
        Replaced::Item(_) | Replaced::Scoring => version.unwrap_or_default(),
    };
    let items = match replaced {
        Replaced::Item(item) => {
            require_item(transaction, cache, (test, &current), (item, version)).await?;
            BTreeMap::new()
        }
        Replaced::Scoring => {
            require_scoring(transaction, cache, (id, delivery), &current, version).await?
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
        let (scored, _) = reevaluation::split(&made, asked.rescoring, &Refused::new());
        test_content::replaced(transaction, cache, tenant, test, &scored).await?;
    }
    Ok((items, asked))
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
    cache: &ContentCache,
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
        corrected_content::compare_items(transaction, cache, (test, current), &requested).await?;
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
    cache: &ContentCache,
    (id, delivery): (DeliveryId, &Delivery),
    current: &CachedTest,
    version: i32,
) -> Result<BTreeMap<ItemId, i32>, ApiError> {
    let (test, scored) = (delivery.test, delivery.scored_test_version);
    if scored.unwrap_or(delivery.test_version) == version {
        let detail = "is the version of the test whose scoring the delivery has";
        return Err(invalid("test_version", [detail.to_owned()]));
    }
    let compared =
        corrected_content::compare_test(transaction, cache, (id, delivery), current, version)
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

/// How many completed attempts `delivery` has, each of which the next
/// rescoring re-evaluates, since none reflects a rescoring not recorded.
async fn count_completed(
    transaction: &mut Transaction,
    delivery: DeliveryId,
) -> Result<i32, ApiError> {
    let count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM attempts
         WHERE delivery_id = $1 AND state = 'completed' AND removal_job IS NULL",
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
