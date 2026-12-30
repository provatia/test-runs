//! The items a session presents through pre-conditions and branch rules, and
//! their numbers, also where the candidate ends the test before the last,
//! against a second way of finding them: a walk of the tree of the test's
//! parts, sections, and items, where the session goes from place to place of
//! its plan.

use std::slice;

use proptest::prelude::*;
use proptest::sample::Index;
use provatia_qti_runtime::{Move, TestContent, TestSession, TestState};

use crate::support::{at, constant, item_ref, points, rule, section, test_part};

/// Where a branch rule leads: to one of what follows its holder, or to a
/// reserved target.
#[derive(Debug, Clone, Copy)]
enum Target {
    Later(Index),
    ExitSection,
    ExitTestPart,
    ExitTest,
}

/// The rules of a test part, a section, or an item reference.
#[derive(Debug, Clone)]
struct Rules {
    /// Whether its pre-condition holds.
    holds: bool,
    /// The targets of its branch rules, each with whether the rule is true.
    branches: Vec<(Target, bool)>,
}

/// A section, or an item reference, which has no members.
#[derive(Debug, Clone)]
struct Member {
    rules: Rules,
    members: Option<Vec<Member>>,
}

#[derive(Debug, Clone)]
struct Part {
    is_linear: bool,
    rules: Rules,
    sections: Vec<Member>,
}

/// Where the walk goes on from what it has passed.
enum Onward {
    Next,
    To(usize),
    ExitSection,
    ExitTestPart,
    ExitTest,
}

impl Rules {
    /// The place `index` names among those after `end`, the last place of
    /// the holder, up to `last`; `None` where there is none.
    fn later(index: Index, end: usize, last: usize) -> Option<usize> {
        (end < last).then(|| end + 1 + index.index(last - end))
    }

    /// The rules in XML, where what stands at a place is named `prefix` and
    /// its place.
    fn xml(&self, prefix: &str, end: usize, last: usize) -> String {
        let when = |holds: bool| constant("boolean", &holds.to_string());
        let branches = self.branches.iter().filter_map(|(target, is_true)| {
            let target = match target {
                Target::Later(index) => format!("{prefix}{}", Self::later(*index, end, last)?),
                Target::ExitSection => "EXIT_SECTION".to_owned(),
                Target::ExitTestPart => "EXIT_TESTPART".to_owned(),
                Target::ExitTest => "EXIT_TEST".to_owned(),
            };
            let target = format!(r#"target="{target}""#);
            Some(rule("qti-branch-rule", &target, &when(*is_true)))
        });
        rule("qti-pre-condition", "", &when(self.holds)) + &branches.collect::<String>()
    }

    /// Where the first branch rule leads that is true and whose target
    /// presents an item, as `presents` says of a place.
    fn onward(&self, end: usize, last: usize, presents: impl Fn(usize) -> bool) -> Onward {
        let branches = self.branches.iter().filter(|(_, is_true)| *is_true);
        let mut led = branches.filter_map(|(target, _)| match target {
            Target::Later(index) => Self::later(*index, end, last)
                .filter(|place| presents(*place))
                .map(Onward::To),
            Target::ExitSection => Some(Onward::ExitSection),
            Target::ExitTestPart => Some(Onward::ExitTestPart),
            Target::ExitTest => Some(Onward::ExitTest),
        });
        led.next().unwrap_or(Onward::Next)
    }
}

/// `members` and all that they hold, in document order: the place of each in
/// its test part is its index here.
fn every(members: &[Member]) -> Vec<&Member> {
    members
        .iter()
        .flat_map(|member| {
            let held = member.members.as_deref().unwrap_or_default();
            std::iter::once(member).chain(every(held))
        })
        .collect()
}

/// Each of `members` with its place and the last it takes, the first of them
/// at `first`.
fn placed(members: &[Member], first: usize) -> impl Iterator<Item = (&Member, usize, usize)> {
    members.iter().scan(first, |next, member| {
        let place = *next;
        *next += every(slice::from_ref(member)).len();
        Some((member, place, *next - 1))
    })
}

impl Member {
    fn presents(&self) -> bool {
        let every = every(slice::from_ref(self));
        every.iter().any(|member| member.members.is_none())
    }

    /// The member in XML, at the places `place` to `end` of the part `part`,
    /// whose last place is `last`.
    fn xml(&self, part: &str, (place, end): (usize, usize), last: usize) -> String {
        let prefix = format!("{part}-");
        let identifier = format!("{prefix}{place}");
        let rules = self.rules.xml(&prefix, end, last);
        let Some(members) = &self.members else {
            return item_ref(&identifier, &rules);
        };
        let held = placed(members, place + 1)
            .map(|(member, place, end)| member.xml(part, (place, end), last));
        section(&identifier, &(rules + &held.collect::<String>()))
    }
}

/// A walk of one test part navigated in linear mode.
struct Walk<'t> {
    every: Vec<&'t Member>,
    /// The places of the items presented.
    presented: Vec<usize>,
}

impl Walk<'_> {
    /// Walks through `members`, the sections of the part or the members of a
    /// section, the first of them at the place `first`, from the target
    /// `jump` on, if any.
    fn through(&mut self, members: &[Member], first: usize, mut jump: Option<usize>) -> Onward {
        for (member, place, end) in placed(members, first) {
            if jump.is_some_and(|target| target > end) {
                continue;
            }
            let within = jump.take().filter(|target| *target != place);
            if !member.rules.holds {
                continue;
            }
            let before = self.presented.len();
            let mut left = match &member.members {
                None => {
                    self.presented.push(place);
                    Onward::Next
                }
                Some(members) => self.through(members, place + 1, within),
            };
            left = match left {
                // The rules of a section that presents nothing are not asked.
                Onward::Next if self.presented.len() == before => continue,
                Onward::Next | Onward::ExitSection => {
                    let presents = |place: usize| self.every[place].presents();
                    member.rules.onward(end, self.every.len() - 1, presents)
                }
                left => left,
            };
            match left {
                Onward::Next => {}
                Onward::To(target) => jump = Some(target),
                // No section holds the sections of a part.
                Onward::ExitSection if first == 0 => {}
                left => return left,
            }
        }
        jump.map_or(Onward::Next, Onward::To)
    }
}

/// The items that `parts` present to a candidate who only goes on, each with
/// the number of its part.
fn walked(parts: &[Part]) -> Vec<(usize, String)> {
    let mut course = Vec::new();
    let mut jump = None;
    for (number, part) in parts.iter().enumerate() {
        if jump.is_some_and(|target| target != number) {
            continue;
        }
        jump = None;
        if !part.rules.holds {
            continue;
        }
        let every = every(&part.sections);
        let items = every
            .iter()
            .enumerate()
            .filter(|(_, member)| member.members.is_none());
        let mut presented: Vec<usize> = items.map(|(place, _)| place).collect();
        let mut left = Onward::Next;
        if part.is_linear {
            let mut walk = Walk {
                every,
                presented: Vec::new(),
            };
            left = walk.through(&part.sections, 0, None);
            presented = walk.presented;
        }
        if presented.is_empty() {
            continue;
        }
        course.extend(
            presented
                .iter()
                .map(|place| (number, format!("P{number}-{place}"))),
        );
        if !matches!(left, Onward::ExitTest) {
            let presents = |part: usize| parts[part].sections.iter().any(Member::presents);
            left = part.rules.onward(number, parts.len() - 1, presents);
        }
        match left {
            Onward::ExitTest => break,
            Onward::To(target) => jump = Some(target),
            _ => {}
        }
    }
    course
}

/// The content of the test of `parts`.
fn content_of(parts: &[Part]) -> TestContent {
    let parts = parts.iter().enumerate().map(|(number, part)| {
        let name = format!("P{number}");
        let last = every(&part.sections).len() - 1;
        let held = placed(&part.sections, 0)
            .map(|(section, place, end)| section.xml(&name, (place, end), last));
        let held = part.rules.xml("P", number, parts.len() - 1) + &held.collect::<String>();
        let navigation = if part.is_linear {
            "linear"
        } else {
            "nonlinear"
        };
        test_part(&name, [navigation, "individual"], &held)
    });
    points(&parts.collect::<Vec<_>>())
}

fn rules() -> impl Strategy<Value = Rules> {
    let target = prop_oneof![
        5 => any::<Index>().prop_map(Target::Later),
        2 => Just(Target::ExitSection),
        1 => Just(Target::ExitTestPart),
        1 => Just(Target::ExitTest),
    ];
    let branches = prop::collection::vec((target, any::<bool>()), 1..3);
    let branches = prop::option::weighted(0.4, branches).prop_map(Option::unwrap_or_default);
    (prop::bool::weighted(0.8), branches).prop_map(|(holds, branches)| Rules { holds, branches })
}

/// The parts of a test, whose sections nest up to three deep.
fn parts() -> impl Strategy<Value = Vec<Part>> {
    let item = || {
        rules().prop_map(|rules| Member {
            rules,
            members: None,
        })
    };
    let holding = |member: BoxedStrategy<Member>| {
        (rules(), prop::collection::vec(member, 0..4)).prop_map(|(rules, members)| Member {
            rules,
            members: Some(members),
        })
    };
    let inner = holding(item().boxed());
    let middle = holding(prop_oneof![3 => item(), 1 => inner].boxed());
    let outer = holding(prop_oneof![3 => item(), 2 => middle].boxed());
    let sections = prop::collection::vec(outer, 1..4);
    let part =
        (prop::bool::weighted(0.8), rules(), sections).prop_map(|(is_linear, rules, sections)| {
            Part {
                is_linear,
                rules,
                sections,
            }
        });
    prop::collection::vec(part, 1..4).prop_filter("a test presents an item", |parts| {
        parts
            .iter()
            .any(|part| part.sections.iter().any(Member::presents))
    })
}

proptest! {
    #[test]
    fn a_session_presents_and_numbers_the_items_that_a_walk_of_the_test_finds(parts in parts()) {
        let content = content_of(&parts);
        let walked = walked(&parts);
        let mut session = TestSession::new(&content, at(0), 0);
        let mut presented = Vec::new();
        while session.state() != TestState::Closed {
            prop_assert!(presented.len() < walked.len(), "{:?} is all there is", presented);
            let position = session.position(&content).expect("the session stands at an item");
            let index = session.position_of(position.key).expect("the plan holds the item");
            presented.push(position.key.to_string());

            let number = presented.len();
            let (part, _) = walked[number - 1];
            let last_of_part = walked.iter().filter(|(other, _)| *other <= part).count();
            prop_assert_eq!(&session.question_numbers(&content)[index], &Some(number..=number));
            if let Some(last) = session.last_question_number(&content) {
                prop_assert_eq!(last, last_of_part);
            }

            let mut ended = session.clone();
            prop_assert_eq!(ended.end_test(&content, at(0)), Ok(()));
            let numbered = ended.presented_items(&content).zip(ended.question_numbers(&content));
            let given: Vec<String> = numbered
                .filter_map(|((key, _), number)| number.map(|_| key.to_string()))
                .collect();
            prop_assert!(given.iter().eq(walked.iter().map(|(_, item)| item)), "{:?}", given);

            let moves = session.moves(&content, at(0));
            prop_assert!(!moves.next_ends_test || number == walked.len());
            prop_assert!(!moves.next_ends_test_part || number == last_of_part);
            let moved = if moves.next {
                session.navigate(&content, at(0), Move::Next)
            } else {
                session.end_test_part(&content, at(0))
            };
            prop_assert_eq!(moved, Ok(()));
        }
        let walked: Vec<String> = walked.into_iter().map(|(_, item)| item).collect();
        prop_assert_eq!(presented, walked);
    }
}
