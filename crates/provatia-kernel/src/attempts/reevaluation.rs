//! A completed attempt evaluated again as the rescorings of its delivery have
//! it: the versions that take the place of those it was delivered, and the
//! items a rescoring leaves out of it.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use provatia_qti_runtime::{ItemInputError, ItemKey, TestContent};
use provatia_service::log;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::result::{RevisedBy, StoredRescoring, StoredVersion};
use super::session::AttemptSession;
use super::stages;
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

provatia_api::named_values! {
    /// Why a rescoring left an item out.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(super) enum LeftOutReason(
        "a reason an item was left out",
        "Why a rescoring left an item out."
    ) {
        /// The version is adaptive, and the candidate made more than one
        /// attempt, or took a hint that counts as none: its score builds on
        /// each, and only the responses of the last are kept. A version that is
        /// not adaptive scores the item, from those.
        SeveralAdaptiveAttempts = "several_adaptive_attempts",
        /// The version would have shown the candidate another question, such as
        /// another printed number, template block, or choice, so that it scores
        /// answers to one they never saw. A version that leaves what the item
        /// shows as it was scores the item.
        OtherValues = "other_values",
        /// The kernel could not read the candidate's answer when the attempt
        /// ended, and every version would score it as none. The item's
        /// annulment scores it, or its external scores where no response
        /// counts.
        UnreadableAnswer = "unreadable_answer",
    }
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
/// outcomes reflect, and returns the change, what each of them put in place;
/// `None` when they reflect the latest rescoring.
/// An item with a session that the version of a rescoring cannot score, as
/// [`refusal`] finds, is left out of that rescoring, and keeps its outcomes
/// or takes those of an earlier one. A last report still owed to a CAT engine
/// tells the outcomes as they become. The delivery's row is locked FOR SHARE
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
            // the item was annulled since. One in place already stays.
            let made = recorded.iter().rfind(|made| {
                made.replaced == Replaced::Item(*item)
                    && made.rescoring > scored
                    && !refused.contains_key(&made.rescoring)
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
    let rescorings = InForce::of(attempt).replaced_by((&recorded, scored), &refused);
    if replacements.scoring() != attempt.record.replacements.scoring() {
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
    stages::correct_reports(transaction, attempt).await?;
    Ok(Some(RevisedBy::Rescoring { rescorings }))
}

/// The replacements of `recorded`, rescorings in order, for an attempt whose
/// plan pins those of the rescorings up to the one numbered `pinned`, without
/// those in `refused`, with the scoring of the latest and the stimuli of those
/// that it pins; and the items whose last rescoring is among those in
/// `refused`, each with the version and the reason.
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
    let of_test = || {
        recorded
            .iter()
            .filter(|made| made.replaced == Replaced::Scoring)
    };
    let presenting = of_test().filter(|made| made.rescoring <= pinned);
    (
        Replacements::new(
            in_place(made().filter(|made| made.rescoring <= pinned)),
            after,
        )
        .scored_by(of_test().next_back().map(|made| made.version))
        .presenting(presenting.map(|made| made.version).collect()),
        left_out,
    )
}

/// What scores an item of an attempt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Scored {
    version: i32,
    /// Whether the points of the version count, whatever was answered.
    is_annulled: bool,
}

impl Scored {
    /// Whether a version that did not score the item `before` does now.
    fn is_replacing(self, before: Self) -> bool {
        self.version != before.version || (before.is_annulled && !self.is_annulled)
    }
}

/// What scored `item`, `scored` at first, before and after each request that
/// `recorded`, the rescorings of a delivery, were recorded for, by its number:
/// those after the rescoring `last`, but for the ones in `refused`.
fn steps(
    item: ItemId,
    mut scored: Scored,
    (recorded, last): (&[Replacement], i32),
    refused: &Refused,
) -> Vec<(i32, Scored, Scored)> {
    let mut steps = Vec::new();
    for (number, request) in rescorings::by_request(recorded) {
        let before = scored;
        for made in request {
            if made.rescoring <= last || refused.contains_key(&made.rescoring) {
                continue;
            }
            if made.replaced == Replaced::Item(item) {
                scored = Scored {
                    version: made.version,
                    is_annulled: false,
                };
            } else if made.replaced == Replaced::Annulled(item) {
                scored.is_annulled = true;
            }
        }
        steps.push((number, before, scored));
    }
    steps
}

/// What scores an attempt: a version of the test, and each item that the
/// candidate was given.
struct InForce {
    test: i32,
    items: Vec<(ItemId, Scored)>,
}

impl InForce {
    fn of(attempt: &AttemptSession) -> Self {
        let numbers = attempt.session.question_numbers(&attempt.record.content);
        let given = attempt.presented().into_iter().zip(numbers);
        let items = (attempt.plan.values().zip(given))
            .filter(|(_, (is_presented, number))| *is_presented || number.is_some())
            .map(|(planned, _)| {
                let replacement = attempt.record.replacements.of(planned.item);
                let scored = Scored {
                    version: attempt.scored_version(planned),
                    is_annulled: replacement.annulled.is_some(),
                };
                (planned.item, scored)
            });
        Self {
            test: attempt.scored_test_version(),
            items: items.collect(),
        }
    }

    /// What each of `recorded`, the rescorings of a delivery, after the one
    /// numbered `last` and but for those in `refused`, put in the place of
    /// this. A version of an item stands at the last that put it there, and
    /// nowhere if it scored the item before; of the test stands each since the
    /// last that brought back the one of before.
    fn replaced_by(
        &self,
        (recorded, last): (&[Replacement], i32),
        refused: &Refused,
    ) -> Vec<StoredRescoring> {
        let mut tests = BTreeMap::new();
        for (number, request) in rescorings::by_request(recorded) {
            let mut later = request.iter().filter(|made| made.rescoring > last);
            let of_test = later.find(|made| made.replaced == Replaced::Scoring);
            tests.extend(of_test.map(|made| (number, made.version)));
            if of_test.is_some_and(|made| made.version == self.test) {
                tests.clear();
            }
        }
        // A test may hold an item in several versions, all replaced by one.
        let mut items = BTreeSet::new();
        for (item, before) in &self.items {
            let steps = steps(*item, *before, (recorded, last), refused);
            let is_replaced = (steps.last()).is_some_and(|(.., now)| now.is_replacing(*before));
            let by = (steps.iter()).rfind(|(_, before, after)| after.is_replacing(*before));
            let by = by.filter(|_| is_replaced);
            items.extend(by.map(|(number, _, after)| (*number, item.uuid(), after.version)));
        }
        let numbers: BTreeSet<i32> = (tests.keys().copied())
            .chain(items.iter().map(|(number, ..)| *number))
            .collect();
        let of = |number| StoredRescoring {
            number,
            replacements: (items.iter().filter(|(by, ..)| *by == number))
                .map(|(_, item, version)| StoredVersion {
                    item: *item,
                    version: *version,
                })
                .collect(),
            test_version: tests.get(&number).copied(),
        };
        numbers.into_iter().map(of).collect()
    }
}

/// The items annulled whose points the candidate of `attempt`, completed, has,
/// each with the number of the rescoring that annulled it.
pub(super) async fn annulments(
    transaction: &mut Transaction,
    attempt: &AttemptSession,
) -> Result<BTreeMap<ItemId, i32>, ApiError> {
    let annulled = attempt.annulled_items();
    if annulled.is_empty() {
        return Ok(BTreeMap::new());
    }
    let (delivery, last) = (attempt.record.delivery, attempt.record.scored_rescoring);
    let recorded = rescorings::list_replacements(transaction, delivery, last).await?;
    let refused = &attempt.record.refused_rescorings;
    let by = |item| {
        let delivered = Scored {
            version: 0,
            is_annulled: false,
        };
        let steps = steps(item, delivered, (&recorded, 0), refused);
        let by =
            (steps.iter()).rfind(|(_, before, after)| after.is_annulled && !before.is_annulled);
        by.map(|(number, ..)| (item, *number))
            .ok_or_else(|| ApiError::unusable_stored("attempt", "no rescoring annulled an item"))
    };
    annulled.into_iter().map(by).collect()
}

/// Why the version of `item` in `target` cannot score its sessions in
/// `attempt`, for the first whose answer is lost or that refuses the version
/// ([`provatia_qti_runtime::ItemSession::check_version`]); `None` when it can
/// score each.
fn refusal(
    attempt: &AttemptSession,
    item: ItemId,
    target: &CachedTest,
) -> Result<Option<LeftOutReason>, ApiError> {
    for planned in attempt.plan.values() {
        if planned.item != item {
            continue;
        }
        let (content, session) = attempt.item(&planned.key)?;
        if session.responses_lost() {
            return Ok(Some(LeftOutReason::UnreadableAnswer));
        }
        let version = target.item_at(&planned.key.reference)?;
        let delivered = attempt
            .record
            .content
            .delivered_item(&planned.key.reference)
            .unwrap_or(content);
        match session.check_version(delivered, version) {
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

#[cfg(test)]
mod tests {
    use proptest::prelude::*;
    use uuid::Uuid;

    use super::*;

    const ITEMS: u128 = 3;

    /// A request for a rescoring: a version of an item, a version of the test
    /// with those of items that it brings, each with whether the item stays
    /// annulled, or the annulment of an item.
    #[derive(Debug, Clone)]
    enum Request {
        Item(u128, i32),
        Test(i32, Vec<(u128, i32, bool)>),
        Annulment(u128),
    }

    fn request() -> impl Strategy<Value = Request> {
        let version = 1..=3i32;
        let brought = (0..ITEMS, version.clone(), any::<bool>());
        prop_oneof![
            4 => (0..ITEMS, version.clone()).prop_map(|(item, version)| Request::Item(item, version)),
            3 => (version, prop::collection::vec(brought, 0..3))
                .prop_map(|(version, items)| Request::Test(version, items)),
            2 => (0..ITEMS).prop_map(Request::Annulment),
        ]
    }

    impl Request {
        /// What the kernel records for it, but for the numbers.
        fn recorded(&self) -> Vec<Replacement> {
            let made = |replaced, version, with_test| Replacement {
                rescoring: 0,
                replaced,
                version,
                with_test,
            };
            let item = |item| ItemId::from(Uuid::from_u128(item));
            match self {
                Self::Item(of, version) => vec![made(Replaced::Item(item(*of)), *version, false)],
                Self::Annulment(of) => vec![made(Replaced::Annulled(item(*of)), 1, false)],
                Self::Test(version, items) => {
                    let brought = items.iter().flat_map(|(of, version, stays_annulled)| {
                        let annulled = made(Replaced::Annulled(item(*of)), *version, true);
                        let replaced = made(Replaced::Item(item(*of)), *version, true);
                        [Some(replaced), stays_annulled.then_some(annulled)]
                    });
                    let test = made(Replaced::Scoring, *version, false);
                    brought.flatten().chain([test]).collect()
                }
            }
        }
    }

    /// The version of the test, and of each item with whether it is annulled.
    type State = (i32, BTreeMap<ItemId, (i32, bool)>);

    /// What scores an attempt after each of `requests`, with what the kernel
    /// recorded for them and the rescorings that left an item out, as
    /// `refusals` has it.
    fn follow(
        requests: &[Request],
        refusals: &[bool],
    ) -> (Vec<State>, Vec<Vec<Replacement>>, Refused) {
        let items = (0..ITEMS).map(|item| (ItemId::from(Uuid::from_u128(item)), (1, false)));
        let mut states: Vec<State> = vec![(1, items.collect())];
        let (mut recorded, mut refused) = (Vec::new(), Refused::new());
        let mut numbers = (1..).zip(refusals);
        for request in requests {
            let (mut test, mut items) = states[states.len() - 1].clone();
            let mut of_request = request.recorded();
            for (made, (rescoring, is_refused)) in of_request.iter_mut().zip(&mut numbers) {
                made.rescoring = rescoring;
                match made.replaced {
                    Replaced::Scoring => test = made.version,
                    Replaced::Annulled(item) => items.entry(item).or_default().1 = true,
                    Replaced::Item(_) if *is_refused => {
                        refused.insert(rescoring, LeftOutReason::OtherValues);
                    }
                    Replaced::Item(item) => {
                        items.insert(item, (made.version, false));
                    }
                }
            }
            states.push((test, items));
            recorded.push(of_request);
        }
        (states, recorded, refused)
    }

    proptest! {
        /// The rescorings named are held against what scored the attempt after
        /// each request, written down one after the other.
        ///
        /// kernel/results#Rescorings that reach a result together
        #[test]
        fn a_revision_names_the_rescorings_whose_versions_score_the_result(
            requests in prop::collection::vec(request(), 1..8),
            taken_in in 0usize..8,
            refusals in prop::collection::vec(prop::bool::weighted(0.2), 40),
        ) {
            let start = taken_in.min(requests.len() - 1);
            let (states, recorded, refused) = follow(&requests, &refusals);
            let last = recorded[..start].concat().len();
            let (before, after) = (&states[start], &states[requests.len()]);
            let given = before.1.iter().map(|(item, (version, is_annulled))| {
                let scored = Scored { version: *version, is_annulled: *is_annulled };
                (*item, scored)
            });
            let in_force = InForce { test: before.0, items: given.collect() };

            let taken_in = (&recorded.concat()[..], i32::try_from(last).expect("few"));
            let named = in_force.replaced_by(taken_in, &refused);

            let is_put = |item, from: usize, to: usize| {
                let ((version, was_annulled), (now, is_annulled)) = (states[from].1[&item], states[to].1[&item]);
                version != now || (was_annulled && !is_annulled)
            };
            let mut replaced = BTreeSet::new();
            let mut of_test = Vec::new();
            for rescoring in &named {
                let number = usize::try_from(rescoring.number).expect("a place");
                prop_assert!(start < number && number <= requests.len());
                prop_assert!(!rescoring.replacements.is_empty() || rescoring.test_version.is_some());
                of_test.extend(rescoring.test_version.map(|version| (number, version)));
                for version in &rescoring.replacements {
                    let item = ItemId::from(version.item);
                    prop_assert!(replaced.insert(item), "{:?} stands twice", item);
                    prop_assert_eq!(version.version, after.1[&item].0);
                    prop_assert!(is_put(item, number - 1, number));
                    prop_assert!((number..requests.len()).all(|later| !is_put(item, later, later + 1)));
                }
            }
            for item in before.1.keys() {
                prop_assert_eq!(replaced.contains(item), is_put(*item, start, requests.len()));
            }
            let back = (start..=requests.len()).rfind(|place| states[*place].0 == before.0);
            let since = back.expect("the one of before") + 1..=requests.len();
            let expected: Vec<_> = since
                .filter(|number| matches!(requests[number - 1], Request::Test(..)))
                .map(|number| (number, states[number].0))
                .collect();
            prop_assert_eq!(of_test, expected);
        }
    }
}
