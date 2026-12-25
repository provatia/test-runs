//! The plan of a test session: the items it presents, in order, which the
//! selection and ordering rules of its sections decide from the seed when
//! the session is created (QTI 3.0.1 information model, sections 5.98 and
//! 5.129), and what a session knows of it.

use std::collections::BTreeMap;
use std::fmt;
use std::num::NonZeroU32;

use provatia_qti::Identifier;

use super::{Exposure, ItemKey, TestContent, TestInputError, TestSession};
use crate::random::Random;
use crate::time::Timestamp;

/// What a test session knows of its plan, the key of the item at each
/// position: every key, as a session created or restored with its plan
/// knows it ([`WholePlan`]), or the keys of the items it holds, as a
/// session restored with only its items knows them ([`HeldKeys`]). A
/// session offers the inputs and queries that walk the plan, such as a
/// move, the moves it allows, ending a test part or the test, an adaptive
/// stage, and the items it presents, only with its whole plan. The two are
/// its only implementations, and no other crate can add one.
pub trait Plan: Keys {}

/// What a session reads of its plan whatever it knows of it, which only the
/// two plans implement.
pub trait Keys: fmt::Debug + Clone + PartialEq + Sized {
    /// The key of the item at `position`, if the plan knows it.
    fn key_at(&self, position: usize) -> Option<&ItemKey>;

    /// The position of the item of `key`, if the plan knows it.
    fn position_of(&self, key: &ItemKey) -> Option<usize>;

    /// The positions and keys the plan knows, in order.
    fn known(&self) -> impl Iterator<Item = (usize, &ItemKey)>;

    /// The number of items of the plan, if the plan knows every key.
    fn items(&self) -> Option<usize>;

    /// The number of items of the plan, whether or not it knows every key.
    fn length(&self) -> usize;

    /// Ends, in order, each timed unit of `session` whose maximum time has
    /// elapsed by `at`, and returns their identifiers; ending one needs
    /// every item restored, and the whole plan.
    ///
    /// # Errors
    ///
    /// Rejects the input when a unit has elapsed and the session does not
    /// hold every item, or does not know its whole plan.
    fn end_elapsed_units(
        session: &mut TestSession<Self>,
        content: &TestContent,
        at: Timestamp,
    ) -> Result<Vec<Identifier>, TestInputError>;
}

/// The whole plan of a session: the key of the item at each position.
#[derive(Debug, Clone, PartialEq)]
pub struct WholePlan {
    keys: Vec<ItemKey>,
    positions: BTreeMap<ItemKey, usize>,
}

impl WholePlan {
    /// The plan of `keys`, the key of the item at each position, whose
    /// position each key gives in `positions`.
    pub(super) fn new(keys: Vec<ItemKey>, positions: BTreeMap<ItemKey, usize>) -> Self {
        Self { keys, positions }
    }

    /// The plan of `keys`, the key of the item at each position, which
    /// names each item once.
    pub(super) fn of(keys: Vec<ItemKey>) -> Self {
        let positions = indexed(&keys);
        Self { keys, positions }
    }

    /// The number of items of the plan.
    pub(super) fn len(&self) -> usize {
        self.keys.len()
    }

    /// The key of the item at each position, in order.
    pub(super) fn keys(&self) -> std::slice::Iter<'_, ItemKey> {
        self.keys.iter()
    }

    /// Inserts `keys` at `position`, moving the items from it on along.
    pub(super) fn insert(&mut self, position: usize, keys: impl IntoIterator<Item = ItemKey>) {
        self.keys.splice(position..position, keys);
        self.positions = indexed(&self.keys);
    }
}

impl Plan for WholePlan {}

impl Keys for WholePlan {
    fn key_at(&self, position: usize) -> Option<&ItemKey> {
        self.keys.get(position)
    }

    fn position_of(&self, key: &ItemKey) -> Option<usize> {
        self.positions.get(key).copied()
    }

    fn known(&self) -> impl Iterator<Item = (usize, &ItemKey)> {
        self.keys.iter().enumerate()
    }

    fn items(&self) -> Option<usize> {
        Some(self.keys.len())
    }

    fn length(&self) -> usize {
        self.keys.len()
    }

    fn end_elapsed_units(
        session: &mut TestSession<Self>,
        content: &TestContent,
        at: Timestamp,
    ) -> Result<Vec<Identifier>, TestInputError> {
        session.end_elapsed(content, at)
    }
}

/// The keys of the items a session restored with only its items holds, by
/// position: the session knows no other item of its plan.
#[derive(Debug, Clone, PartialEq)]
pub struct HeldKeys {
    keys: BTreeMap<usize, ItemKey>,
    positions: BTreeMap<ItemKey, usize>,
    length: usize,
}

impl HeldKeys {
    /// The keys `keys`, by position, whose position each key gives in
    /// `positions`, of a plan of `length` items.
    pub(super) fn new(
        keys: BTreeMap<usize, ItemKey>,
        positions: BTreeMap<ItemKey, usize>,
        length: usize,
    ) -> Self {
        Self {
            keys,
            positions,
            length,
        }
    }
}

impl Plan for HeldKeys {}

impl Keys for HeldKeys {
    fn key_at(&self, position: usize) -> Option<&ItemKey> {
        self.keys.get(&position)
    }

    fn position_of(&self, key: &ItemKey) -> Option<usize> {
        self.positions.get(key).copied()
    }

    fn known(&self) -> impl Iterator<Item = (usize, &ItemKey)> {
        self.keys.iter().map(|(position, key)| (*position, key))
    }

    fn items(&self) -> Option<usize> {
        None
    }

    fn length(&self) -> usize {
        self.length
    }

    fn end_elapsed_units(
        session: &mut TestSession<Self>,
        content: &TestContent,
        at: Timestamp,
    ) -> Result<Vec<Identifier>, TestInputError> {
        match session.first_expiry(content, at) {
            Some(_) => Err(TestInputError::PlanNotRestored),
            None => Ok(Vec::new()),
        }
    }
}

/// A test part as its selection and ordering rules see it: its members, in
/// document order.
#[derive(Debug, Clone)]
pub(crate) struct PartPlan {
    pub(crate) identifier: Identifier,
    pub(crate) members: Vec<Member>,
}

/// A member of a test part or a section.
#[derive(Debug, Clone)]
pub(crate) enum Member {
    Item(ItemMember),
    Section(SectionMember),
}

/// How the section that holds a member selects and orders it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Placement {
    /// Whether every selection of the section includes the member.
    pub(crate) required: bool,
    /// Whether the ordering of the section leaves the member where it is.
    pub(crate) fixed: bool,
}

/// An item reference among the members of a section.
#[derive(Debug, Clone)]
pub(crate) struct ItemMember {
    pub(crate) reference: Identifier,
    pub(crate) placement: Placement,
}

/// A section among the members of a test part or a section, with its
/// selection and ordering rules.
#[derive(Debug, Clone)]
pub(crate) struct SectionMember {
    pub(crate) placement: Placement,
    /// Whether its members are shuffled with those of the section that
    /// holds it, as one block when this is false: an invisible section with
    /// `keep-together="false"` mixes them.
    pub(crate) kept_together: bool,
    /// How many of its members a session selects, and whether a member may
    /// be selected more than once; `None` selects each once.
    pub(crate) selection: Option<Selection>,
    /// Whether its ordering shuffles its members.
    pub(crate) shuffled: bool,
    /// The identifier of the section where it selects adaptively, so that a
    /// CAT engine gives its items as the session runs and the plan holds
    /// none of them when the session is created.
    pub(crate) adaptive: Option<Identifier>,
    pub(crate) members: Vec<Member>,
}

/// The plan of a session when it is created: its items, in the order
/// presented, and where each adaptive section stands among them.
#[derive(Debug, Clone)]
pub(crate) struct Assembled {
    pub(crate) items: Vec<ItemKey>,
    pub(crate) adaptive: Vec<AdaptiveSlot>,
}

/// Where an adaptive section, a member of a test part, stands in the plan:
/// before the item at a position, or at the end of the plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AdaptiveSlot {
    pub(crate) section: Identifier,
    pub(crate) test_part: Identifier,
    pub(crate) position: usize,
}

/// A `qti-selection`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Selection {
    pub(crate) count: usize,
    pub(crate) with_replacement: bool,
}

/// The items of a session of a test of `parts`, in the order presented,
/// each numbered when `numbered` holds for its reference, as the item
/// references of a section that selects with replacement are: the n-th
/// instance of its reference has the number n. Every random choice is drawn
/// from `random`, and each selection without replacement within `exposure`,
/// if any.
pub(crate) fn assemble(
    parts: &[PartPlan],
    numbered: impl Fn(&Identifier) -> bool,
    random: &Random,
    exposure: Option<&Exposure>,
) -> Assembled {
    let mut counts: BTreeMap<Identifier, u32> = BTreeMap::new();
    let mut assembled = Assembled {
        items: Vec::new(),
        adaptive: Vec::new(),
    };
    for part in parts {
        for member in &part.members {
            if let Member::Section(SectionMember {
                adaptive: Some(section),
                ..
            }) = member
            {
                assembled.adaptive.push(AdaptiveSlot {
                    section: section.clone(),
                    test_part: part.identifier.clone(),
                    position: assembled.items.len(),
                });
            }
            let references = blocks_of(member, random, exposure)
                .into_iter()
                .flat_map(|block| block.references);
            for reference in references {
                let occurrence = numbered(&reference).then(|| {
                    let count = counts.entry(reference.clone()).or_insert(0);
                    *count = count.saturating_add(1);
                    NonZeroU32::new(*count).unwrap_or(NonZeroU32::MIN)
                });
                assembled.items.push(ItemKey {
                    reference,
                    occurrence,
                });
            }
        }
    }
    assembled
}

/// The number of items a session of a test of `parts` presents, at most,
/// each item of an adaptive section counted once, as a CAT engine presents
/// it at most once.
pub(crate) fn max_items(parts: &[PartPlan]) -> u64 {
    fn of(member: &Member) -> u64 {
        let Member::Section(section) = member else {
            return 1;
        };
        let once = of_each(&section.members);
        match section.selection {
            // The required members once each, and then any member at each
            // draw: at most every member once, and the largest at each draw.
            Some(selection) if selection.with_replacement => {
                let largest = section.members.iter().map(of).max().unwrap_or(0);
                let drawn = u64::try_from(selection.count).unwrap_or(u64::MAX);
                once.saturating_add(drawn.saturating_mul(largest))
            }
            _ => once,
        }
    }
    fn of_each(members: &[Member]) -> u64 {
        members.iter().map(of).fold(0, u64::saturating_add)
    }
    parts
        .iter()
        .map(|part| of_each(&part.members))
        .fold(0, u64::saturating_add)
}

/// What an ordering moves as one, an item reference or those of a section
/// kept together, and whether it leaves them where they are.
struct Block {
    references: Vec<Identifier>,
    fixed: bool,
}

/// The blocks `member` stands for once its section's rules are applied: one
/// for an item or a section kept together, or those of a section that mixes
/// its members with those of the section that holds it.
fn blocks_of(member: &Member, random: &Random, exposure: Option<&Exposure>) -> Vec<Block> {
    match member {
        // A CAT engine gives the items of an adaptive section.
        Member::Section(SectionMember {
            adaptive: Some(_), ..
        }) => Vec::new(),
        Member::Item(item) => vec![Block {
            references: vec![item.reference.clone()],
            fixed: item.placement.fixed,
        }],
        Member::Section(section) => {
            let blocks = section_blocks(section, random, exposure);
            if section.kept_together {
                vec![Block {
                    references: blocks
                        .into_iter()
                        .flat_map(|block| block.references)
                        .collect(),
                    fixed: section.placement.fixed,
                }]
            } else {
                blocks
            }
        }
    }
}

/// The blocks of `section`'s members its selection selects, in the order its
/// ordering arranges them.
fn section_blocks(
    section: &SectionMember,
    random: &Random,
    exposure: Option<&Exposure>,
) -> Vec<Block> {
    let mut blocks: Vec<Block> = selected(section, random, exposure)
        .into_iter()
        .flat_map(|member| blocks_of(member, random, exposure))
        .collect();
    if section.shuffled {
        random.shuffle_unfixed(&mut blocks, |block| block.fixed);
    }
    blocks
}

/// The members of `section` its selection selects, in document order: each
/// required member, and as many others as the selection's count leaves,
/// drawn once each, or, with replacement, drawn from every member each
/// time. Without a selection, every member is selected once. Without
/// replacement and within `exposure`, the others are drawn first among the
/// members within its limit and then among those fewest sessions drew.
fn selected<'s>(
    section: &'s SectionMember,
    random: &Random,
    exposure: Option<&Exposure>,
) -> Vec<&'s Member> {
    let members = &section.members;
    let Some(selection) = section.selection else {
        return members.iter().collect();
    };
    let (mut chosen, mut others): (Vec<usize>, Vec<usize>) =
        (0..members.len()).partition(|index| {
            members.get(*index).is_some_and(|member| match member {
                Member::Item(item) => item.placement.required,
                Member::Section(inner) => inner.placement.required,
            })
        });
    let left = selection.count.saturating_sub(chosen.len());
    if selection.with_replacement {
        let last = u64::try_from(members.len().saturating_sub(1)).unwrap_or(u64::MAX);
        if !members.is_empty() {
            for _ in 0..left {
                if let Ok(drawn) = usize::try_from(random.at_most(last)) {
                    chosen.push(drawn);
                }
            }
        }
    } else {
        random.shuffle_unfixed(&mut others, |_| false);
        if let Some(exposure) = exposure {
            // A stable sort keeps the shuffled order among the members within
            // the limit, and among those drawn as often as each other.
            let within = exposure.sessions_allowed();
            others.sort_by_key(|index| {
                let drawn = members
                    .get(*index)
                    .map_or(0, |member| drawn(member, exposure));
                if drawn < within { 0 } else { drawn }
            });
        }
        chosen.extend(others.into_iter().take(left));
    }
    chosen.sort_unstable();
    chosen
        .into_iter()
        .filter_map(|index| members.get(index))
        .collect()
}

/// How many earlier sessions drew `member`: those that drew its item, or,
/// for a section, its item drawn most.
fn drawn(member: &Member, exposure: &Exposure) -> u64 {
    match member {
        Member::Item(item) => exposure.drawn.get(&item.reference).copied().unwrap_or(0),
        Member::Section(section) => section
            .members
            .iter()
            .map(|member| drawn(member, exposure))
            .max()
            .unwrap_or(0),
    }
}

/// The position of each key of `keys`.
fn indexed(keys: &[ItemKey]) -> BTreeMap<ItemKey, usize> {
    keys.iter()
        .enumerate()
        .map(|(position, key)| (key.clone(), position))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An item member `reference`, required or fixed as the flags say.
    fn item(reference: &'static str, required: bool, fixed: bool) -> Member {
        Member::Item(ItemMember {
            reference: Identifier::from_static(reference),
            placement: Placement { required, fixed },
        })
    }

    /// A visible section of `members`, selecting and shuffling as given.
    fn section(
        selection: Option<Selection>,
        shuffled: bool,
        members: Vec<Member>,
    ) -> SectionMember {
        SectionMember {
            placement: Placement {
                required: false,
                fixed: false,
            },
            kept_together: true,
            selection,
            shuffled,
            adaptive: None,
            members,
        }
    }

    /// The references a session of one part holding `section` presents,
    /// with draws from `seed`.
    fn assembled(section: &SectionMember, seed: u64) -> Vec<String> {
        let parts = [PartPlan {
            identifier: Identifier::from_static("P"),
            members: vec![Member::Section(section.clone())],
        }];
        assemble(&parts, |_| false, &Random::new(seed), None)
            .items
            .into_iter()
            .map(|key| key.to_string())
            .collect()
    }

    #[test]
    fn a_selection_includes_each_required_member_and_selects_its_count() {
        let pool = section(
            Some(Selection {
                count: 3,
                with_replacement: false,
            }),
            false,
            vec![
                item("A", false, false),
                item("B", true, false),
                item("C", false, false),
                item("D", false, false),
                item("E", false, false),
            ],
        );
        for seed in 0..50 {
            let selected = assembled(&pool, seed);
            assert_eq!(selected.len(), 3, "seed {seed}");
            assert!(selected.contains(&"B".to_owned()), "seed {seed}");
            let mut sorted = selected.clone();
            sorted.sort();
            assert_eq!(selected, sorted, "a selection keeps document order");
        }
    }

    #[test]
    fn a_selection_with_replacement_may_select_a_member_more_than_once() {
        let drill = section(
            Some(Selection {
                count: 4,
                with_replacement: true,
            }),
            false,
            vec![item("A", false, false), item("B", false, false)],
        );
        let repeated = (0..20).any(|seed| {
            let selected = assembled(&drill, seed);
            assert_eq!(selected.len(), 4, "seed {seed}");
            selected
                .iter()
                .filter(|reference| *reference == "A")
                .count()
                > 1
        });
        assert!(repeated);
    }

    #[test]
    fn an_ordering_shuffles_every_member_but_a_fixed_one() {
        let ordered = section(
            None,
            true,
            vec![
                item("A", false, false),
                item("B", false, true),
                item("C", false, false),
                item("D", false, false),
            ],
        );
        let mut orders = Vec::new();
        for seed in 0..30 {
            let order = assembled(&ordered, seed);
            assert_eq!(order[1], "B", "seed {seed}");
            orders.push(order);
        }
        orders.dedup();
        assert!(orders.len() > 1);
    }

    #[test]
    fn an_invisible_section_mixes_its_members_with_its_parents_unless_kept_together() {
        let inner = |kept_together| {
            Member::Section(SectionMember {
                kept_together,
                ..section(
                    None,
                    false,
                    vec![item("C", false, false), item("D", false, false)],
                )
            })
        };
        let parent = |kept_together| {
            section(
                None,
                true,
                vec![
                    item("A", false, false),
                    item("B", false, false),
                    inner(kept_together),
                ],
            )
        };
        let apart = |order: &[String]| {
            let (c, d) = (
                order.iter().position(|reference| reference == "C"),
                order.iter().position(|reference| reference == "D"),
            );
            c.zip(d).is_some_and(|(c, d)| c.abs_diff(d) > 1)
        };
        assert!((0..30).any(|seed| apart(&assembled(&parent(false), seed))));
        assert!((0..30).all(|seed| !apart(&assembled(&parent(true), seed))));
    }
}
