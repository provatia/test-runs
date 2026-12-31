//! The test parts and sections of a test version, with their time limits and
//! how many questions each holds and gives, so that a staff member compares
//! the test with the format of a testing programme
//! (`specs/platform/item-bank` "Structure of a test").

use std::collections::{BTreeMap, HashSet};
use std::iter;

use provatia_kernel_client::{self as kernel_client, ContentDescription, QtiIdentifier};
use serde::Serialize;
use utoipa::ToSchema;

use super::outlines::title_of;
use super::test_assembly::NavigationMode;

/// The test parts and sections of a test, in order.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct TestStructure {
    /// The test's own time limits.
    time_limits: TimeLimits,
    /// Its test parts.
    parts: Vec<PartStructure>,
}

/// The time limits of a test, a test part, or a section, in seconds.
#[derive(Debug, Serialize, ToSchema)]
struct TimeLimits {
    /// The least time a candidate spends, its `min-time`, when declared.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    minimum_seconds: Option<f64>,
    /// Its time limit, its `max-time`, when declared.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    maximum_seconds: Option<f64>,
}

impl From<kernel_client::TimeLimitsSeconds> for TimeLimits {
    fn from(limits: kernel_client::TimeLimitsSeconds) -> Self {
        Self {
            minimum_seconds: limits.minimum_seconds,
            maximum_seconds: limits.maximum_seconds,
        }
    }
}

provatia_api::named_values! {
    /// When the responses of a test part are processed.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum SubmissionMode(
        "a submission mode",
        "When the responses of a test part are processed."
    ) {
        /// Those of each item, when the item is submitted.
        Individual = "individual",
        /// Those of every item, when the part ends.
        Simultaneous = "simultaneous",
    }
}

/// A test part, with its sections.
#[derive(Debug, Serialize, ToSchema)]
struct PartStructure {
    /// The `identifier` of its `qti-test-part`.
    identifier: String,
    /// Its title, or those of its outermost sections where it declares none.
    title: String,
    /// How a candidate moves through its items.
    navigation_mode: NavigationMode,
    /// When its responses are processed.
    submission_mode: SubmissionMode,
    /// Its own time limits.
    time_limits: TimeLimits,
    /// How many questions its sections hold.
    #[schema(minimum = 0)]
    questions: u32,
    /// How many of them a candidate is given whom no rule leads past one;
    /// absent where a section it holds does not say it.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, minimum = 0)]
    questions_given: Option<u32>,
    /// Its sections in document order, each section a section holds after
    /// it.
    sections: Vec<SectionStructure>,
}

/// A section of a test part.
#[derive(Debug, Serialize, ToSchema)]
struct SectionStructure {
    /// How many sections hold it: 0 for one its test part holds, and one
    /// more than the nearest section before it of one less for one that
    /// section holds.
    #[schema(minimum = 0)]
    depth: u32,
    /// The `identifier` of its `qti-assessment-section`.
    identifier: String,
    /// Its title.
    title: String,
    /// Its own time limits.
    time_limits: TimeLimits,
    /// How many questions it holds, those of the sections it holds
    /// included: an item stands for one, or for as many as it states.
    #[schema(minimum = 0)]
    questions: u32,
    /// How many of them a candidate is given whom no rule leads past one;
    /// absent where some may be given more than others, because a CAT engine
    /// chooses them or a selection draws among members of different sizes, also
    /// one that draws as many as there are, which may draw one twice.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, minimum = 0)]
    questions_given: Option<u32>,
}

/// How many questions something holds, and how many of them a candidate is
/// given, where each is given as many.
#[derive(Clone, Copy)]
struct Questions {
    held: u32,
    given: Option<u32>,
}

impl Questions {
    /// Those of an item that stands for `count`.
    fn of_item(count: u32) -> Self {
        Self {
            held: count,
            given: Some(count),
        }
    }

    /// Those of `members` together.
    fn all(members: &[Self]) -> Self {
        Self {
            held: members.iter().map(|member| member.held).sum(),
            given: members.iter().map(|member| member.given).sum(),
        }
    }

    /// How many a candidate is given by a selection of `drawn` of `members`:
    /// not known of members of different sizes, however many it draws, since
    /// the kernel does not say whether it may draw one twice.
    fn drawn(members: &[Self], drawn: i32) -> Option<u32> {
        let (first, others) = members.split_first()?;
        let is_even = others.iter().all(|other| other.given == first.given);
        is_even.then_some(first.given?.saturating_mul(u32::try_from(drawn).ok()?))
    }
}

/// The questions of each of `sections`, those of one test part, and those of
/// the part. An item stands for as many as `stated` gives for its reference,
/// or for one, and a CAT engine chooses those of the sections `adaptive`.
fn count(
    sections: &[kernel_client::SectionStructureDescription],
    stated: &BTreeMap<QtiIdentifier, u32>,
    adaptive: &HashSet<&QtiIdentifier>,
) -> (Vec<Questions>, Questions) {
    let mut counted = Vec::with_capacity(sections.len());
    // From the last to the first, since each stands before those it holds:
    // those that wait for the one that holds them, with their depths.
    let mut waiting: Vec<(u32, Questions)> = Vec::new();
    for section in sections.iter().rev() {
        let items = section.item_references.iter();
        let items = items.map(|item| Questions::of_item(stated.get(item).copied().unwrap_or(1)));
        let held = iter::from_fn(|| waiting.pop_if(|(depth, _)| *depth > section.depth));
        let members: Vec<_> = items.chain(held.map(|(_, questions)| questions)).collect();
        let mut questions = Questions::all(&members);
        if adaptive.contains(&section.identifier) {
            questions.given = None;
        } else if let Some(drawn) = section.presented {
            questions.given = Questions::drawn(&members, drawn);
        }
        waiting.push((section.depth, questions));
        counted.push(questions);
    }
    counted.reverse();
    let outer: Vec<_> = waiting
        .into_iter()
        .map(|(_, questions)| questions)
        .collect();
    (counted, Questions::all(&outer))
}

impl PartStructure {
    /// The structure of `part`, whose questions `count` counts.
    fn of_kernel(
        part: kernel_client::PartStructureDescription,
        stated: &BTreeMap<QtiIdentifier, u32>,
        adaptive: &HashSet<&QtiIdentifier>,
    ) -> Self {
        let (counted, questions) = count(&part.sections, stated, adaptive);
        let title = title_of(&part);
        let sections = part.sections.into_iter().zip(counted);
        Self {
            identifier: part.identifier.to_string(),
            title,
            navigation_mode: match part.navigation_mode {
                kernel_client::NavigationMode::Linear => NavigationMode::Linear,
                kernel_client::NavigationMode::Nonlinear => NavigationMode::Nonlinear,
            },
            submission_mode: match part.submission_mode {
                kernel_client::SubmissionMode::Individual => SubmissionMode::Individual,
                kernel_client::SubmissionMode::Simultaneous => SubmissionMode::Simultaneous,
            },
            time_limits: part.time_limits.into(),
            questions: questions.held,
            questions_given: questions.given,
            sections: sections
                .map(|(section, questions)| SectionStructure {
                    depth: section.depth,
                    identifier: section.identifier.to_string(),
                    title: section.title,
                    time_limits: section.time_limits.into(),
                    questions: questions.held,
                    questions_given: questions.given,
                })
                .collect(),
        }
    }
}

impl TestStructure {
    /// The structure `structure` of the test that the kernel describes as
    /// `described`.
    pub(crate) fn of_kernel(
        structure: kernel_client::TestStructureDescription,
        described: &ContentDescription,
    ) -> Self {
        let adaptive = described.adaptive_sections.iter();
        let adaptive = adaptive.map(|section| &section.identifier).collect();
        let none = BTreeMap::new();
        let stated = described.questions.as_ref().unwrap_or(&none);
        let parts = structure.parts.into_iter();
        let parts = parts.map(|part| PartStructure::of_kernel(part, stated, &adaptive));
        Self {
            time_limits: structure.time_limits.into(),
            parts: parts.collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use provatia_kernel_testing::answer;
    use serde_json::{Value, json};

    use super::*;

    /// The questions held and given that the description of a test of one
    /// test part says of the part and of each of `sections`, which are the
    /// depth, the identifier, the item references, and the number presented
    /// of each. `BLOCK` stands for ten questions, `PAGE` for none, and a CAT
    /// engine chooses the items of `POOL`.
    fn counted(sections: &[(u32, &str, &[&str], Option<i32>)]) -> Vec<(u32, Option<u32>)> {
        let sections: Vec<Value> = sections
            .iter()
            .map(|(depth, identifier, items, presented)| {
                json!({
                    "depth": depth, "identifier": identifier, "item_references": items,
                    "presented": presented,
                })
            })
            .collect();
        let described = answer(
            "ContentDescription",
            json!({
                "adaptive_sections": [{ "identifier": "POOL" }],
                "questions": { "BLOCK": 10, "PAGE": 0 },
                "structure": { "parts": [{ "sections": sections }] },
            }),
        );
        let mut described: ContentDescription =
            serde_json::from_value(described).expect("a description");
        let structure = described.structure.take().expect("the structure");
        let structure = TestStructure::of_kernel(structure, &described);
        let part = &structure.parts[0];
        let sections = part.sections.iter();
        let sections = sections.map(|section| (section.questions, section.questions_given));
        iter::once((part.questions, part.questions_given))
            .chain(sections)
            .collect()
    }

    /// platform/item-bank#Text of ten gaps and a page of instructions
    #[test]
    fn an_item_is_as_many_questions_as_it_states() {
        assert_eq!(
            counted(&[(0, "S1", &["PAGE", "I1", "BLOCK"], None)]),
            [(11, Some(11)), (11, Some(11))]
        );
    }

    /// platform/item-bank#One question of each pair
    #[test]
    fn a_section_gives_what_the_sections_it_holds_give() {
        assert_eq!(
            counted(&[
                (0, "S1", &[], None),
                (1, "A", &["I1", "I2"], Some(1)),
                (1, "B", &["I3", "I4"], Some(1)),
                (0, "S2", &["I5"], None),
            ]),
            [
                (5, Some(3)),
                (4, Some(2)),
                (2, Some(1)),
                (2, Some(1)),
                (1, Some(1))
            ]
        );
        assert_eq!(
            counted(&[
                (0, "S1", &[], Some(2)),
                (1, "A", &["I1"], None),
                (2, "B", &["I2", "I3"], None),
                (1, "C", &["I4", "I5", "I6"], None),
                (1, "D", &["I7", "I8", "I9"], None),
            ])[..2],
            [(9, Some(6)), (9, Some(6))]
        );
    }

    /// platform/item-bank#Question or text of ten gaps
    #[test]
    fn what_differs_from_candidate_to_candidate_is_not_told() {
        for sections in [
            &[(0, "S1", &["I1", "BLOCK"][..], Some(1))][..],
            &[(0, "S1", &["I1", "BLOCK"], Some(2))],
            &[(0, "POOL", &["I1", "I2"], None)],
        ] {
            let told = counted(sections);
            let (held, _) = told[0];
            assert_eq!(told, [(held, None), (held, None)]);
        }
    }
}
