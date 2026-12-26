//! A completed attempt evaluated again as the rescorings of its delivery have
//! it: the versions that take the place of those it was delivered, and the
//! items a rescoring leaves out of it.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use provatia_qti_runtime::{ItemContent, ItemInputError, ItemKey, ItemSession, TestContent};
use provatia_service::log;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::recorded::outside_normal_range;
use super::result::RevisedBy;
use super::session::AttemptSession;
use crate::api::problem::ApiError;
use crate::content::cached_test::CachedTest;
use crate::content::test_content::{self, ItemReplacement, Replacements};
use crate::database::Transaction;
use crate::deliveries::rescorings::{self, Replaced, Replacement};
use crate::id::{DeliveryId, ItemId};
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
) -> Result<Option<RevisedBy>, ApiError> {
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
    Ok(Some(RevisedBy::Rescoring {
        items,
        test_version: attempt
            .record
            .replacements
            .scoring()
            .filter(|_| is_scored_otherwise),
    }))
}

/// The replacements of `recorded`, rescorings in order, for an attempt whose
/// plan pins those of the rescorings up to the one numbered `pinned`, without
/// those in `refused`, with the scoring of the latest; and the items whose
/// last rescoring is among those, each with the version and the reason.
pub(super) fn split(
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
                .is_some_and(|score| outside_normal_range(declared, &score).is_some())
        })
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
