//! The items of a section of a format sheet: which questions each holds,
//! of which kind, and what it shares with those beside it.

use std::num::NonZeroUsize;

use provatia_qti::decimal;

use crate::Result;
use crate::format_sheet::{QuestionKind, Recording, Section, Shared, Sharing};

/// An item of a section.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Item<'a> {
    /// The place of its first question in the section, from 0.
    pub(crate) first: usize,
    /// How many questions it holds.
    pub(crate) questions: usize,
    /// How many questions the kinds of its section have in one round, where
    /// they go in turn, and so to the next item of its kind; 1 where they do
    /// not.
    pub(crate) round: usize,
    pub(crate) kind: &'a QuestionKind,
    /// The group whose passage, recording, or schedule it shows.
    pub(crate) group: Option<Group<'a>>,
}

/// Questions that share one passage, recording, or schedule.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Group<'a> {
    /// The place of its first question in the section, from 0.
    pub(crate) first: usize,
    pub(crate) questions: usize,
    pub(crate) shares: Shared,
    pub(crate) sharing: &'a Sharing,
}

impl Item<'_> {
    /// The seconds of the recordings that play as it opens: its own, and what
    /// its group shares, which plays with the first question of the group.
    pub(crate) fn recording_seconds(&self) -> u32 {
        let group = self.group.filter(|group| group.first == self.first);
        let shared = group.and_then(|group| group.sharing.recording());
        self.kind.recording_seconds() + shared.map_or(0, Recording::seconds)
    }
}

impl Section {
    /// Its items, in order: of its kinds of question in turn, or each kind
    /// as many questions as it counts, after those of the kind before.
    pub(crate) fn items(&self) -> Result<Vec<Item<'_>>> {
        let refused = |what: &str| format!("section {}: {what}", self.identifier);
        let count = self.questions.count;
        let groups = self.groups();
        if !self.sharing.is_empty()
            && self
                .sharing
                .iter()
                .flat_map(|of| &of.questions)
                .map(|questions| questions.get())
                .sum::<usize>()
                != count
        {
            return Err(refused("the groups that share hold not as many questions as it").into());
        }
        let counted: usize = self
            .question_kinds
            .iter()
            .filter_map(|kind| kind.count)
            .map(NonZeroUsize::get)
            .sum();
        let in_turn = self.question_kinds.iter().all(|kind| kind.count.is_none());
        if !in_turn
            && (counted != count || self.question_kinds.iter().any(|kind| kind.count.is_none()))
        {
            return Err(refused("its kinds count not as many questions as it").into());
        }
        let round = self.question_kinds.iter().map(|kind| kind.together()).sum();
        let mut items = Vec::new();
        let mut first = 0;
        let mut kinds = self.question_kinds.iter().cycle();
        while let Some(kind) = kinds.next().filter(|_| first < count) {
            let questions = kind.together();
            let end = first + kind.count.map_or(questions, NonZeroUsize::get);
            while first < end {
                let last = first + questions;
                let group = groups.iter().rfind(|group| group.first <= first);
                let group = group.filter(|group| first < group.first + group.questions);
                if last > end
                    || last > count
                    || group.is_some_and(|group| last > group.first + group.questions)
                {
                    return Err(refused("an item holds questions of two kinds or groups").into());
                }
                items.push(Item {
                    first,
                    questions,
                    round: if in_turn { round } else { 1 },
                    kind,
                    group: group.copied(),
                });
                first = last;
            }
        }
        Ok(items)
    }

    /// The most points that its questions give together.
    pub(crate) fn most(&self) -> Result<f64> {
        let points = self.items()?.into_iter().map(|item| {
            let (points, weight) = self.most_of(item)?;
            Ok(decimal::product(&[points, weight]))
        });
        Ok(decimal::sum(&points.collect::<Result<Vec<_>>>()?))
    }

    /// The most points of its item `item`, and what they count for.
    pub(crate) fn most_of(&self, item: Item<'_>) -> Result<(f64, f64)> {
        let questions = f64::from(u32::try_from(item.questions)?);
        Ok((
            decimal::product(&[self.scoring.most(item.kind), questions]),
            self.weight_of(&item).unwrap_or(1.0),
        ))
    }

    /// What a point of its item `item` counts for, where the section states
    /// the marks of its questions.
    pub(crate) fn weight_of(&self, item: &Item<'_>) -> Option<f64> {
        let marks = &self.question_marks.as_ref()?.marks;
        let most = marks.iter().cycle().nth(item.first)?;
        Some(decimal::quotient(most.get(), self.scoring.most(item.kind)))
    }

    /// The seconds before which its item `item` is not left.
    pub(crate) fn least_time_of(&self, item: &Item<'_>) -> Option<u32> {
        let held = self.question_minimum_time.as_ref();
        held.map(|_| item.recording_seconds() + item.kind.speech_seconds())
    }

    /// The seconds after which its item `item` closes.
    pub(crate) fn limit_of(&self, item: &Item<'_>) -> Option<u32> {
        let limit = self.question_time_limit.as_ref()?;
        let recording = if limit.after_recording {
            item.recording_seconds()
        } else {
            0
        };
        Some(recording + limit.seconds.get())
    }

    /// Its groups of questions that share something, in order.
    pub(crate) fn groups(&self) -> Vec<Group<'_>> {
        let mut first = 0;
        let mut groups = Vec::new();
        for sharing in &self.sharing {
            for questions in sharing.questions.iter().map(|questions| questions.get()) {
                groups.extend(sharing.shares.map(|shares| Group {
                    first,
                    questions,
                    shares,
                    sharing,
                }));
                first += questions;
            }
        }
        groups
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;
    use crate::test_material::{cited, programme, sheet};

    /// The section of 6 questions with `kinds` and `sharing`.
    fn section(kinds: &Value, sharing: &Value) -> Section {
        let mut format = programme().format;
        let section = &mut format["parts"][0]["sections"][0];
        section["questions"]["count"] = json!(6);
        section["questionKinds"] = kinds.clone();
        section["sharing"] = sharing.clone();
        sheet(&format).parts.remove(0).sections.remove(0)
    }

    /// The first question, the number of questions, and the first question
    /// of the group of each item.
    fn places(section: &Section) -> Vec<(usize, usize, Option<usize>)> {
        let items = section.items().expect("the items");
        items
            .iter()
            .map(|item| {
                (
                    item.first,
                    item.questions,
                    item.group.map(|group| group.first),
                )
            })
            .collect()
    }

    #[test]
    fn kinds_that_count_follow_one_another_and_share_by_group() {
        let section = section(
            &cited(
                json!([{ "interaction": "completeWords", "count": 3, "together": 3 }, { "interaction": "choice", "choices": 4, "count": 3 }]),
            ),
            &cited(json!([{ "questions": [3] }, { "questions": [2, 1], "shares": "passage" }])),
        );
        assert_eq!(
            places(&section),
            [
                (0, 3, None),
                (3, 1, Some(3)),
                (4, 1, Some(3)),
                (5, 1, Some(5))
            ]
        );
    }

    #[test]
    fn kinds_without_counts_go_in_turn() {
        let section = section(
            &cited(json!([{ "interaction": "match" }, { "interaction": "textEntry" }])),
            &json!([]),
        );
        let items = section.items().expect("the items");
        let kinds: Vec<_> = items.iter().map(|item| item.kind.interaction).collect();
        assert_eq!(kinds.len(), 6);
        assert!(kinds.chunks(2).all(|pair| pair == &kinds[..2]));
    }

    #[test]
    fn counts_that_do_not_make_the_section_are_refused() {
        // programmes/coverage#Groups that leave a question out
        for (kinds, sharing) in [
            (
                cited(json!([{ "interaction": "choice", "count": 3 }])),
                json!([]),
            ),
            (
                cited(json!([{ "interaction": "choice", "count": 6 }, { "interaction": "match" }])),
                json!([]),
            ),
            (
                cited(json!([{ "interaction": "choice" }])),
                cited(json!([{ "questions": [5], "shares": "passage" }])),
            ),
            (
                cited(json!([{ "interaction": "matching", "together": 4 }])),
                json!([]),
            ),
            (
                cited(json!([{ "interaction": "matching", "together": 3 }])),
                cited(json!([{ "questions": [2, 4], "shares": "passage" }])),
            ),
        ] {
            assert!(
                section(&kinds, &sharing).items().is_err(),
                "{kinds} {sharing}"
            );
        }
    }
}
