//! Rescoring a delivery: a client replaces a version of one of its items
//! with another that item processing accepts for re-evaluation, that the
//! test takes in its place, and that declares the externally scored outcomes
//! alike, or the scoring of its test with that of another version that nothing
//! else of the test differs in, with the later versions of its items that this
//! one pins; the delivery records the replacements, and a bulk job re-evaluates
//! every completed attempt against them
//! (`src/attempts/background/rescoring.rs`).
//! An item found faulty is annulled so: every candidate given it has the points
//! of the version that scores the delivery, whatever they answered.
//! Neither the items an attempt presented nor its plan change.

use std::collections::{BTreeMap, BTreeSet};
use std::iter;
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
use crate::api::problem::{ApiCredentialProblems, ApiError, Invalid};
use crate::attempts::reevaluation::{self, Refused};
use crate::content::cache::ContentCache;
use crate::content::cached_test::CachedTest;
use crate::content::test_content;
use crate::database::Transaction;
use crate::deliveries::rescorings::{self, Replaced, Replacement};
use crate::deliveries::{self, Delivery, Rescoring};
use crate::id::{DeliveryId, ItemId, TenantId};
use crate::jobs::{self, Job};
use crate::tenancy::authentication::Credential;
use crate::tenancy::scope::Scope;

#[utoipa::path(
    post,
    path = "/deliveries/{delivery}/rescoring",
    operation_id = "rescore_delivery",
    tag = "deliveries",
    summary = "Rescore a delivery",
    description = "Scores the completed attempts of the delivery again, in the background, with what the body puts in \
                   place. The delivery lists what was put in place, and reports the progress until the rescoring \
                   ends, which the event `delivery.rescored` records. One asked for while another runs starts the \
                   count again, and each attempt is scored against both.\n\n\
                   A version of an item is accepted when it declares the response variables and the externally scored \
                   outcomes of the version that scores the item, and no others; at least that version's other outcome \
                   variables, each with the same cardinality and base type; and every other variable that the test \
                   reads of it; when it binds a portable custom interaction to each response that version binds one \
                   to; and when it refers only to stimuli that the delivery's test version pins, or one that a \
                   rescoring put in place. One with another highest score needs a version of the test that pins it, \
                   unless the test declares no highest score of its own, which may sum it.\n\n\
                   A version of the test is accepted when it differs from the version delivered, its title and tool \
                   name apart, in its scoring alone: its outcome declarations, its outcome processing, and the \
                   weights, variable mappings, and categories of its item references. It declares each outcome of \
                   that version, with its cardinality, base type, and `external-scored` value, and an externally \
                   scored one with its range too, and no further externally scored one. Each later version of an item \
                   that it pins is put in place with it, under the conditions above but that of the highest score. \
                   Whoever starts afterwards is presented each stimulus in the version that it pins, and the test's own \
                   instructions and feedback with the files that it names.\n\n\
                   An item is annulled unless an outcome of it is externally scored or it says no highest score, \
                   which `GET /v1/deliveries/{delivery}/annulments/{item}` tells before. A rescoring with a version \
                   of the item takes the place of its annulment; one with a version of the test leaves it annulled, with \
                   the points of the version that the test pins.\n\n\
                   What holds of each attempt:\n\n\
                   - One that is completed gains a result revision, `rescored`, which names the versions that scored \
                   it, also where its score stays, unless it holds nothing of what was put in place.\n\
                   - One that is open goes on with what it started with, and is scored with what was put in place \
                   once it completes. One started afterwards is presented it too.\n\
                   - What was presented stays as it was, and so does the route: a candidate who took the easier stage \
                   by a weight that was wrong keeps its items.\n\
                   - A templated item is scored by the values its candidate was shown, and a context variable by the \
                   value supplied, or else by the version's default.\n\
                   - What a CAT engine set, such as an ability, stays: the engine is asked for nothing, and the \
                   result names in `outdated_outcomes` each that it set by a score which has changed since. A last \
                   report still owed to the engine tells the scores as they become.\n\
                   - An item that the version cannot score keeps its score, and the result says why in `left_out`.\n\
                   - An external score is let go where the version gives its outcome another least or greatest value \
                   than the version before, since 5 of 10 is not 5 of 5: the outcome awaits another, and the result is \
                   not final until it has one.\n\
                   - One whose stored state cannot be used keeps its result, and counts as skipped.",
    params(
        ("delivery" = DeliveryId, Path, description = "The delivery"),
        ("Idempotency-Key" = Option<String>, Header, nullable = false, description = "Makes a repeated request act on nothing; see the API conventions"),
    ),
    request_body(content = Rescoring, content_type = "application/json"),
    responses(
        (status = 202, description = "The rescoring is accepted: the delivery, with its progress", body = Delivery),
        (status = 422, description = "A member of the body is invalid, the delivery's test version does not pin the item, the item or the test has no such version, or the version is in force already or not accepted, with an error for each reason at `/item`, `/version`, or `/test_version`: `invalid_request`; or the kernel does not deliver the version, as `detail` says: `content_not_deliverable`"),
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
        record(
            &mut transaction,
            &cache,
            (credential.tenant, id),
            (replaced, version),
            idempotency_key.as_str(),
        )
        .await?;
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
/// content of `cache`, for the request with the idempotency key `request`, and
/// queues its job unless one runs.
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
    request: Option<&str>,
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
    rescorings::record_rescoring(transaction, id, (&items, asked), request, job, attempts).await?;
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
            require_item(
                transaction,
                cache,
                (id, delivery),
                &current,
                (item, version),
            )
            .await?;
            BTreeMap::new()
        }
        Replaced::Scoring => {
            require_scoring(transaction, cache, (id, delivery), &current, version).await?
        }
        Replaced::Annulled(_) => BTreeMap::new(),
    };
    let mut next = latest;
    let mut replacement = |replaced, version, with_test| {
        next += 1;
        Replacement {
            rescoring: next,
            replaced,
            version,
            with_test,
        }
    };
    let items: Vec<Replacement> = items
        .into_iter()
        .flat_map(|(item, version)| {
            // An annulled item stays so until a rescoring names it.
            let annulled = is_annulled(&current, item).then_some(Replaced::Annulled(item));
            iter::once(Replaced::Item(item))
                .chain(annulled)
                .map(move |replaced| (replaced, version))
        })
        .map(|(replaced, version)| replacement(replaced, version, true))
        .collect();
    let asked = replacement(replaced, version, false);
    if replaced == Replaced::Scoring {
        // The kernel runs the scoring with the items it brings.
        made.extend(items.iter().chain([&asked]));
        let (scored, _) = reevaluation::split(&made, asked.rescoring, &Refused::new());
        test_content::replaced(transaction, cache, tenant, test, &scored).await?;
    }
    Ok((items, asked))
}

/// Requires that version `version` of `item` can replace the one in
/// `current`, what scores `delivery`, alone.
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
    (id, delivery): (DeliveryId, &Delivery),
    current: &Arc<CachedTest>,
    (item, version): (ItemId, i32),
) -> Result<(), ApiError> {
    let pins = current.pins().values().filter(|pinned| pinned.item == item);
    let pinned: BTreeSet<i32> = pins.map(|pinned| pinned.version).collect();
    if pinned.is_empty() {
        return Err(not_pinned());
    }
    if pinned == BTreeSet::from([version]) && !is_annulled(current, item) {
        let detail = "is the version of the item the delivery delivers";
        return Err(invalid("version", [detail.to_owned()]));
    }
    let requested = BTreeSet::from([(item, version)]);
    let corrected = delivery.corrected_tests();
    let (scored, in_force) = ((id, delivery), (&*corrected, current));
    let compared =
        corrected_content::compare_items(transaction, cache, scored, in_force, &requested).await?;
    let compared = compared.into_values().next().ok_or_else(|| {
        invalid(
            "version",
            [format!("the item {item} has no version {version}")],
        )
    })??;
    refuse("version", compared.refused_alone(current))
}

/// Whether `item` is annulled in `current`, what scores a delivery.
pub(super) fn is_annulled(current: &CachedTest, item: ItemId) -> bool {
    let mut pins = current.pins().values().filter(|pinned| pinned.item == item);
    pins.any(|pinned| {
        let content = current.item(&pinned.reference);
        content.is_some_and(ItemContent::is_annulled)
    })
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
    current: &Arc<CachedTest>,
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
    let items = compared.items.into_iter();
    Ok(items
        .map(|(item, corrected)| (item, corrected.pinned))
        .collect())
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
