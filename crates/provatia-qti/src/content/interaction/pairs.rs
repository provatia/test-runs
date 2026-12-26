//! The pairs of choices that an answer to an interaction may hold: which two
//! make a pair, and in how many pairs each may be and must be. What it counts
//! takes time that grows with the choices and the names in their match
//! groups, as many as a document may hold.

use std::collections::{HashMap, HashSet};

use super::{
    AssociableAttributes, AssociableHotspot, ChoiceAttributes, Gap, GapChoice,
    SimpleAssociableChoice,
};
use crate::content::BodyPart;
use crate::diagnostics::Location;
use crate::simple_types::{Identifier, Identifiers};

/// The pairs that an interaction lets a candidate make.
pub(crate) struct Pairs<'m> {
    /// The choices that the first end of a pair names, and those that its
    /// second end names; one side where a pair has no direction, and either
    /// end names each of them.
    sides: Vec<Side<'m>>,
}

/// The choices that an end of a pair names.
struct Side<'m> {
    choices: Vec<End<'m>>,
    /// Where each stands in `choices`, by its name.
    places: HashMap<&'m str, usize>,
    /// The pairs that those without a match group offer to every choice of
    /// the other side.
    to_any: u64,
    /// The pairs that the others offer to each choice their match group
    /// names.
    to_named: HashMap<&'m str, u64>,
}

/// A choice that a pair names, or a gap that a choice fills.
pub(crate) struct End<'m> {
    pub(crate) choice: &'m ChoiceAttributes,
    pub(crate) location: Location,
    /// The choices it may be paired with; `None` means any (interpretation
    /// INT-030).
    group: Option<HashSet<&'m str>>,
    /// How many pairs it must be in, and how many it may be in, no fewer.
    least: u64,
    most: u64,
    /// How many pairs it may be in with one other choice, as far as it goes:
    /// one, or where an answer may repeat a pair, as many as it may be in.
    with_one: u64,
}

impl<'m> Pairs<'m> {
    /// The pairs of the interaction `part`, or `None` where an answer to it
    /// holds none.
    pub(crate) fn of(part: BodyPart<'m>) -> Option<Self> {
        let sides: Vec<Vec<_>> = match part {
            BodyPart::AssociateInteraction(interaction) => {
                vec![interaction.choices.iter().map(End::choice).collect()]
            }
            BodyPart::GraphicAssociateInteraction(interaction) => {
                vec![interaction.choices.iter().map(End::hotspot).collect()]
            }
            BodyPart::MatchInteraction(interaction) => {
                let sets = interaction.match_sets.iter();
                sets.map(|set| set.choices.iter().map(End::choice).collect())
                    .collect()
            }
            BodyPart::GapMatchInteraction(interaction) => vec![
                interaction.choices.iter().map(End::filling).collect(),
                interaction.gaps().into_iter().map(End::gap).collect(),
            ],
            BodyPart::GraphicGapMatchInteraction(interaction) => {
                let filling = interaction.choices.iter().map(End::filling);
                let hotspots = interaction.hotspots.iter().map(End::hotspot);
                vec![
                    filling.map(End::repeated).collect(),
                    hotspots.map(End::repeated).collect(),
                ]
            }
            _ => return None,
        };
        let sides = sides.into_iter().map(Side::new).collect();
        Some(Self { sides })
    }

    /// Whether the first end of a pair and its second end name the choices of
    /// a side each.
    fn directed(&self) -> bool {
        self.sides.len() == 2
    }

    /// The choices that the choices of the side `side` may be paired with.
    fn opposite(&self, side: usize) -> &Side<'m> {
        &self.sides[self.sides.len() - 1 - side]
    }

    /// The choices named `first` and `second`, where a candidate can make a
    /// pair of them.
    pub(crate) fn made_of(&self, [first, second]: [&str; 2]) -> Option<[&End<'m>; 2]> {
        let first = self.sides[0].named(first)?;
        let second = self.opposite(0).named(second)?;
        self.join(first, second).then_some([first, second])
    }

    /// How many of `pairs` one answer holds at most: as many of each as an
    /// answer may repeat, and no choice in more than it may be in.
    pub(crate) fn most_of<'k>(&self, pairs: impl Iterator<Item = [&'k str; 2]>) -> u64 {
        let mut times: HashMap<[&str; 2], u64> = HashMap::new();
        for mut pair in pairs {
            if !self.directed() {
                pair.sort_unstable();
            }
            *times.entry(pair).or_default() += 1;
        }
        let mut held: HashMap<(usize, &str), u64> = HashMap::new();
        for (pair, times) in times {
            let Some([first, second]) = self.made_of(pair) else {
                continue;
            };
            let times = times.min(first.with_one).min(second.with_one);
            for (at, end) in [(0, first), (self.sides.len() - 1, second)] {
                *held.entry((at, end.name())).or_default() += times;
            }
        }
        self.at_most(|end, at| {
            let held = held.get(&(at, end.name()));
            end.most.min(held.copied().unwrap_or(0))
        })
    }

    fn join(&self, end: &End<'_>, other: &End<'_>) -> bool {
        let two = self.directed() || end.name() != other.name();
        two && end.allows(other) && other.allows(end)
    }

    /// The choices that must be in more pairs than a candidate can put them
    /// in, each with the two numbers.
    pub(crate) fn out_of_reach(&self) -> impl Iterator<Item = (&End<'m>, u64, u64)> {
        let sides = self.sides.iter().enumerate();
        let ends = sides.flat_map(|(at, side)| side.choices.iter().map(move |end| (end, at)));
        ends.map(|(end, side)| (end, end.asked(), self.reach(end, side)))
            .filter(|(_, asked, reach)| asked > reach)
    }

    /// How many pairs a candidate can put `end` in, a choice of the side
    /// `side`.
    fn reach(&self, end: &End<'_>, side: usize) -> u64 {
        let others = self.opposite(side);
        let offered = if let Some(group) = &end.group {
            let named = group.iter().filter_map(|name| others.named(name));
            let partners = named.filter(|other| self.join(end, other));
            sum(partners.map(|other| other.with_one))
        } else {
            let to_it = others.to_named.get(end.name()).copied().unwrap_or(0);
            // Where a pair has no direction, it is among `others` itself.
            let to_itself = u64::from(!self.directed());
            others.to_any.saturating_add(to_it) - to_itself
        };
        end.most.min(offered)
    }

    /// The fewest pairs that can put every choice in as many as it must be
    /// in.
    pub(crate) fn least(&self) -> u64 {
        let of_side = |side: &Side<'_>| {
            let asked = side.choices.iter().map(End::asked);
            let of_one = asked.clone().max().unwrap_or(0);
            of_one.max(sum(asked).div_ceil(self.ends_at_a_side()))
        };
        self.sides.iter().map(of_side).max().unwrap_or(0)
    }

    /// The most pairs that can put no choice in more than it may be in.
    pub(crate) fn most(&self) -> u64 {
        self.at_most(|end, side| self.reach(end, side))
    }

    /// The most pairs that put each choice of a side in no more than `held`
    /// gives for the two.
    fn at_most(&self, held: impl Fn(&End<'m>, usize) -> u64) -> u64 {
        let of_side = |(at, side): (usize, &Side<'m>)| {
            let ends = side.choices.iter();
            sum(ends.map(|end| held(end, at))) / self.ends_at_a_side()
        };
        let sides = self.sides.iter().enumerate();
        sides.map(of_side).min().unwrap_or(0)
    }

    /// How many ends of a pair one side holds.
    fn ends_at_a_side(&self) -> u64 {
        if self.directed() { 1 } else { 2 }
    }
}

impl<'m> Side<'m> {
    fn new(choices: Vec<End<'m>>) -> Self {
        let places = choices.iter().map(End::name).zip(0..).collect();
        let mut to_any = 0_u64;
        let mut to_named = HashMap::new();
        for end in &choices {
            let Some(group) = &end.group else {
                to_any = to_any.saturating_add(end.with_one);
                continue;
            };
            for &name in group {
                let offered: &mut u64 = to_named.entry(name).or_default();
                *offered = offered.saturating_add(end.with_one);
            }
        }
        Self {
            choices,
            places,
            to_any,
            to_named,
        }
    }

    fn named(&self, name: &str) -> Option<&End<'m>> {
        self.places.get(name).map(|&place| &self.choices[place])
    }
}

impl<'m> End<'m> {
    fn new(choice: &'m ChoiceAttributes, pairs: &'m AssociableAttributes, at: Location) -> Self {
        let most = unlimited(*pairs.match_max.value());
        let least = pairs.match_min.as_ref().map_or(0, |least| *least.value());
        Self {
            choice,
            location: at,
            group: group(pairs.match_group.as_ref()),
            least: least.min(most),
            most,
            with_one: 1,
        }
    }

    fn choice(choice: &'m SimpleAssociableChoice) -> Self {
        Self::new(&choice.choice, &choice.associable, choice.location)
    }

    fn hotspot(hotspot: &'m AssociableHotspot) -> Self {
        Self::new(&hotspot.choice, &hotspot.associable, hotspot.location)
    }

    fn filling(filling: &'m GapChoice) -> Self {
        let at = match filling {
            GapChoice::Text(text) => text.location,
            GapChoice::Img(img) => img.location,
        };
        Self::new(filling.choice(), filling.associable(), at)
    }

    /// A gap, which one choice fills.
    fn gap(gap: &'m Gap) -> Self {
        let required = gap.required.as_ref().is_some_and(|value| *value.value());
        Self {
            choice: &gap.choice,
            location: gap.location,
            group: group(gap.match_group.as_ref()),
            least: u64::from(required),
            most: 1,
            with_one: 1,
        }
    }

    /// The choice, where an answer may hold a pair of it more than once.
    fn repeated(self) -> Self {
        let with_one = self.most;
        Self { with_one, ..self }
    }

    pub(crate) fn name(&self) -> &'m str {
        self.choice.identifier.as_str()
    }

    /// Whether its match group holds `other`.
    fn allows(&self, other: &End<'_>) -> bool {
        let group = self.group.as_ref();
        group.is_none_or(|group| group.contains(other.name()))
    }

    /// How many pairs it must be in whichever choices a session shows: none
    /// where template content may hide it (interpretation INT-085).
    fn asked(&self) -> u64 {
        if self.choice.template_identifier.is_some() {
            0
        } else {
            self.least
        }
    }
}

fn group(named: Option<&Identifiers>) -> Option<HashSet<&str>> {
    named.map(|named| named.0.iter().map(Identifier::as_str).collect())
}

/// The limit that the maximum `most` sets: none where it is 0.
pub(crate) fn unlimited(most: u64) -> u64 {
    if most == 0 { u64::MAX } else { most }
}

fn sum(counts: impl Iterator<Item = u64>) -> u64 {
    counts.fold(0, u64::saturating_add)
}
