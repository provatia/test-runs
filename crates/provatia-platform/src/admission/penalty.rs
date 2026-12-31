//! What a wrong answer costs in an attempt, and a question left unanswered, as
//! its candidate reads it before the start (`specs/platform/admission` "What a
//! wrong answer costs"), from the kernel's description of the test.

use std::collections::{BTreeSet, HashMap};

use provatia_kernel_client::{
    self as kernel_client, ContentDescription, PartStructureDescription, PenaltyDescription,
    SectionStructureDescription,
};
use serde::Serialize;
use utoipa::ToSchema;

use crate::content::outlines::title_seen;

/// Where a wrong answer to a question of an attempt can take points away, and
/// whether a question left unanswered can.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub(crate) struct CandidatePenalty {
    /// What a wrong answer takes.
    wrong_answer: Cost,
    /// The titles of the test parts, and of the sections of others, that hold
    /// a question of which a wrong answer takes points; that of a section whose
    /// title another has too, with the title of its part. None where each one
    /// with a question holds such a question, where `wrong_answer` is not
    /// `points`, and where candidates see no title that tells a place from the
    /// others.
    sections: Vec<String>,
    /// What a question left unanswered takes.
    no_answer: Cost,
}

provatia_api::named_values! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) enum Cost(
        "what an answer takes",
        "What an answer takes from the score."
    ) {
        /// Nothing.
        Nothing = "nothing",
        /// Perhaps points: the rules of a question or of the test hold what
        /// can take some, and do not show when they do.
        NotShown = "not_shown",
        /// Points.
        Points = "points",
    }
}

impl From<&kernel_client::Cost> for Cost {
    fn from(cost: &kernel_client::Cost) -> Self {
        match cost {
            kernel_client::Cost::Nothing => Self::Nothing,
            kernel_client::Cost::NotShown => Self::NotShown,
            kernel_client::Cost::Points => Self::Points,
        }
    }
}

impl CandidatePenalty {
    /// That of an attempt at the test `described`, which is presented the parts
    /// that `presents` names.
    pub(super) fn of(
        described: &ContentDescription,
        presents: impl Fn(&PartStructureDescription) -> bool,
    ) -> Option<Self> {
        let test = described.structure.as_ref()?;
        let parts: Vec<_> = test.parts.iter().filter(|part| presents(part)).collect();
        let sections = parts.iter().flat_map(|part| &part.sections);
        let of_sections = sections.filter_map(|section| section.penalty.as_ref());
        let penalties: Vec<_> = test.penalty.iter().chain(of_sections).collect();
        let takes = |cost_of: fn(&PenaltyDescription) -> &kernel_client::Cost, cost: Cost| {
            let mut costs = penalties.iter().map(|penalty| Cost::from(cost_of(penalty)));
            costs.any(|held| held == cost).then_some(cost)
        };
        // A place may be named only where each question shows its cost; that no
        // answer takes points is known as soon as one shows it.
        let wrong_answer = takes(|of| &of.wrong_answer, Cost::NotShown)
            .or_else(|| takes(|of| &of.wrong_answer, Cost::Points));
        let no_answer = takes(|of| &of.no_answer, Cost::Points)
            .or_else(|| takes(|of| &of.no_answer, Cost::NotShown));
        wrong_answer.or(no_answer)?;
        let named = wrong_answer.filter(|cost| *cost == Cost::Points);
        Some(Self {
            wrong_answer: wrong_answer.unwrap_or(Cost::Nothing),
            sections: named
                .and_then(|_| Places::of(&parts).costing())
                .unwrap_or_default(),
            no_answer: no_answer.unwrap_or(Cost::Nothing),
        })
    }
}

/// The sections of an attempt by what candidates see of them.
struct Places<'a> {
    parts: &'a [&'a PartStructureDescription],
    /// The place, among those of its part, of the outermost section around each
    /// that candidates see, itself included.
    outermost: Vec<Vec<Option<usize>>>,
    /// The part and the outermost section of each section of a title that
    /// candidates see.
    titled: HashMap<&'a str, BTreeSet<(usize, usize)>>,
}

impl<'a> Places<'a> {
    fn of(parts: &'a [&'a PartStructureDescription]) -> Self {
        let mut titled: HashMap<&str, BTreeSet<_>> = HashMap::new();
        let outermost = parts.iter().enumerate().map(|(of, part)| {
            let mut around: Vec<Option<usize>> = Vec::new();
            let sections = part.sections.iter().enumerate().map(|(place, section)| {
                around.truncate(section.depth as usize);
                let outer = around.last().copied().flatten();
                let seen = outer.or_else(|| section.visible.then_some(place));
                around.push(seen);
                if let Some(seen) = seen.filter(|_| section.visible) {
                    titled.entry(&section.title).or_default().insert((of, seen));
                }
                seen
            });
            sections.collect()
        });
        Self {
            parts,
            outermost: outermost.collect(),
            titled,
        }
    }

    /// The names of those where a wrong answer takes points; `None` where it
    /// does in each, or where candidates see no title that tells one from the
    /// others.
    fn costing(&self) -> Option<Vec<String>> {
        let mut names: Vec<String> = Vec::new();
        let mut is_everywhere = true;
        for (of, part) in self.parts.iter().enumerate() {
            let mut asking = part
                .sections
                .iter()
                .filter(|section| !section.item_references.is_empty());
            let is_whole = asking.all(costs);
            is_everywhere &= is_whole;
            for (section, seen) in part.sections.iter().zip(&self.outermost[of]) {
                if !costs(section) {
                    continue;
                }
                let name = match seen {
                    _ if is_whole => self.part_name(of),
                    Some(place) => self.section_name(of, *place),
                    None => self.own_title(of),
                }?;
                if !names.contains(&name) {
                    names.push(name);
                }
            }
        }
        (!is_everywhere).then_some(names)
    }

    /// The title that a part declares, unless another part has it too.
    fn own_title(&self, of: usize) -> Option<String> {
        let title = self.parts[of].title.as_ref()?;
        let named = |part: &&&PartStructureDescription| part.title.as_ref() == Some(title);
        (self.parts.iter().filter(named).count() == 1).then(|| title.clone())
    }

    /// The title of a part, or, where it declares none, those of its sections,
    /// unless another part has one of them too.
    fn part_name(&self, of: usize) -> Option<String> {
        let part = self.parts[of];
        if part.title.is_some() {
            return self.own_title(of);
        }
        let outer = part.sections.iter().filter(|section| section.visible);
        let is_shared = outer.filter(|section| section.depth == 0).any(|section| {
            let mut held = self.titled[&section.title[..]].iter();
            held.any(|(other, _)| *other != of)
        });
        title_seen(part).filter(|_| !is_shared)
    }

    /// The title of the section at `place` of a part, with that of the part
    /// where another part has a section of this title.
    fn section_name(&self, of: usize, place: usize) -> Option<String> {
        let title = &self.parts[of].sections[place].title;
        let held = &self.titled[&title[..]];
        if held.len() == 1 {
            return Some(title.clone());
        }
        let within = held.iter().filter(|(other, _)| *other == of).count();
        let part = self.own_title(of).filter(|_| within == 1)?;
        Some(format!("{title} ({part})"))
    }
}

/// Whether a wrong answer to a question that `section` holds itself takes
/// points.
fn costs(section: &SectionStructureDescription) -> bool {
    let mut penalty = section.penalty.iter();
    penalty.any(|penalty| penalty.wrong_answer != kernel_client::Cost::Nothing)
}

#[cfg(test)]
mod tests {
    use provatia_kernel_testing::answer;
    use serde_json::{Value, json};

    use super::*;

    /// A section of `questions` at `depth`, which candidates see, and where a
    /// wrong answer costs what `penalty` says.
    fn section(title: &str, (depth, questions): (u32, usize), penalty: &Value) -> Value {
        json!({
            "identifier": title, "title": title, "depth": depth, "visible": true,
            "item_references": vec!["I"; questions], "penalty": penalty,
        })
    }

    /// `section`, which candidates do not see.
    fn unseen(mut section: Value) -> Value {
        section["visible"] = json!(false);
        section
    }

    /// What an entry reads of a test of `parts`, each its title, if any, and
    /// its sections, whose own rules cost what `of_test` says.
    fn told(of_test: &Value, parts: &[(Option<&str>, &[Value])]) -> Value {
        let parts = parts.iter().map(
            |(title, sections)| json!({ "identifier": "P", "title": title, "sections": sections }),
        );
        let structure = json!({ "penalty": of_test, "parts": parts.collect::<Vec<_>>() });
        let described = answer("ContentDescription", json!({ "structure": structure }));
        let described: ContentDescription =
            serde_json::from_value(described).expect("a description");
        serde_json::to_value(CandidatePenalty::of(&described, |_| true)).expect("a value")
    }

    /// What wrong answers take and no answer, by the names of the API.
    fn costs_of(wrong_answer: &str, no_answer: &str) -> Value {
        json!({ "wrong_answer": wrong_answer, "no_answer": no_answer })
    }

    /// platform/admission#Points taken in two of three parts
    /// platform/admission#Points taken in one section of a part
    /// platform/admission#Points taken everywhere
    /// platform/admission#Points that may be taken in another section
    /// platform/admission#Points taken in a question set
    /// platform/admission#Points taken in a section that candidates are not to see
    #[test]
    fn a_candidate_reads_where_a_wrong_answer_costs_points() {
        let costs = &costs_of("points", "nothing");
        let costs_blanks = &costs_of("points", "not_shown");
        let may_cost = &costs_of("not_shown", "not_shown");
        let free = &Value::Null;
        let verbal = [section("V", (0, 0), free), section("V1", (1, 2), costs)];
        let logic = [section("Logic", (0, 1), costs)];
        let words = section("Words", (0, 1), costs_blanks);
        let passages = section("Passages", (0, 1), free);
        let set = section("Set of 2024", (1, 1), costs);
        let drawn = section("Drawn", (0, 0), free);
        let within = section("Within", (1, 1), costs);
        let on_trial = unseen(section("On trial", (0, 1), costs));
        let rules = [passages.clone(), section("Rules", (0, 1), may_cost)];
        let read = |sections: &[&str], no_answer: &str| {
            let wrong_answer = if no_answer == "may" {
                "not_shown"
            } else {
                "points"
            };
            let no_answer = if no_answer == "nothing" {
                no_answer
            } else {
                "not_shown"
            };
            json!({ "wrong_answer": wrong_answer, "sections": sections, "no_answer": no_answer })
        };
        let english = [words.clone(), passages.clone()];
        for (parts, expected) in [
            (
                &[
                    (Some("Verbal"), &verbal[..]),
                    (None, &logic),
                    (Some("English"), &english[1..]),
                ][..],
                read(&["Verbal", "Logic"], "nothing"),
            ),
            (
                &[(Some("English"), &english)],
                read(&["Words"], "not_shown"),
            ),
            (
                &[(Some("Verbal"), &verbal), (None, &logic)],
                read(&[], "nothing"),
            ),
            (&[(Some("English"), &english[1..])], Value::Null),
            // The rules of a question are not read.
            (&[(None, &logic), (None, &rules)], read(&[], "may")),
            (&[(None, &rules)], read(&[], "may")),
            // The section that candidates see around a question set.
            (
                &[(None, &[drawn.clone(), set.clone(), set, passages.clone()])],
                read(&["Drawn"], "nothing"),
            ),
            (
                &[(None, &[unseen(drawn), within, passages.clone()])],
                read(&["Within"], "nothing"),
            ),
            // The part in place of a section that they do not see.
            (
                &[(Some("English"), &[passages.clone(), on_trial.clone()])],
                read(&["English"], "nothing"),
            ),
            (
                &[(None, &[passages.clone(), on_trial.clone()])],
                read(&[], "nothing"),
            ),
            (
                &[
                    (None, &[section("Seen", (0, 1), costs), on_trial.clone()]),
                    (None, &english[1..]),
                ],
                read(&["Seen"], "nothing"),
            ),
            (
                &[(None, &[on_trial]), (None, &english[1..])],
                read(&[], "nothing"),
            ),
        ] {
            assert_eq!(told(free, parts), expected, "{parts:?}");
        }
    }

    /// platform/admission#Sections of one title in two parts
    #[test]
    fn a_section_whose_title_another_has_is_named_with_its_part() {
        let (costs, free) = (&costs_of("points", "nothing"), &Value::Null);
        let choices = |penalty| section("Choices", (0, 1), penalty);
        let essays = section("Essays", (0, 1), free);
        let costing = [choices(costs), essays.clone()];
        let sparing = [choices(free), essays.clone()];
        for (parts, expected) in [
            (
                &[
                    (Some("Mathematics"), &costing[..]),
                    (Some("Physics"), &sparing),
                ][..],
                &["Choices (Mathematics)"][..],
            ),
            (
                &[(Some("Mathematics"), &costing), (Some("Physics"), &costing)],
                &["Choices (Mathematics)", "Choices (Physics)"],
            ),
            // Nothing tells these places from the others.
            (&[(None, &costing), (Some("Physics"), &sparing)], &[]),
            (&[(None, &costing[..1]), (None, &sparing)], &[]),
            (&[(Some("Physics"), &[choices(costs), choices(free)])], &[]),
            (
                &[(Some("Physics"), &costing), (Some("Physics"), &sparing)],
                &[],
            ),
            (
                &[
                    (Some("Physics"), &costing[..1]),
                    (Some("Physics"), &sparing),
                ],
                &[],
            ),
        ] {
            assert_eq!(told(free, parts)["sections"], json!(expected), "{parts:?}");
        }
    }

    /// platform/admission#Points that the test itself takes
    /// platform/admission#Points taken for no answer alone
    #[test]
    fn a_candidate_reads_what_the_test_itself_takes_and_what_no_answer_does() {
        let free = &Value::Null;
        let costs = &costs_of("points", "nothing");
        let (of_blanks, of_both) = (
            &costs_of("nothing", "points"),
            &costs_of("points", "points"),
        );
        let passages = section("Passages", (0, 1), free);
        let words = |penalty| [section("Words", (0, 1), penalty), passages.clone()];
        let read = |wrong_answer: &str, sections: &[&str], no_answer: &str| json!({ "wrong_answer": wrong_answer, "sections": sections, "no_answer": no_answer });
        for (of_test, sections, expected) in [
            (
                &costs_of("not_shown", "not_shown"),
                words(costs),
                read("not_shown", &[], "not_shown"),
            ),
            (
                &costs_of("not_shown", "points"),
                words(free),
                read("not_shown", &[], "points"),
            ),
            (free, words(of_blanks), read("nothing", &[], "points")),
            (free, words(of_both), read("points", &["Words"], "points")),
            (
                free,
                [
                    section("Words", (0, 1), costs),
                    section("Passages", (0, 1), of_blanks),
                ],
                read("points", &["Words"], "points"),
            ),
        ] {
            let parts = [(Some("Verbal"), &sections[..])];
            assert_eq!(told(of_test, &parts), expected, "{of_test} {sections:?}");
        }
    }
}
