//! What a later version of an item changes for those who answered the earlier
//! one, read it, or marked its answers.

use std::collections::BTreeSet;
use std::mem;

use super::asset_references::AssetHref;
use super::explanations::explains;
use super::view::remove_authors_marks;
use crate::content::{BodyPart, Walk};
use crate::item::AssessmentItem;
use crate::variables::CorrectResponse;

/// A part of an item that a later version of it may change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ItemChange {
    /// The correct responses.
    Key,
    /// All else that decides the score, such as a mapping.
    Scoring,
    /// What a candidate reads and chooses from before anything is explained.
    Text,
    /// The files that this names.
    Files,
    /// The feedback, with its files, and a card that speaks it or a guide.
    Explanation,
    /// The rubric blocks that no candidate sees, with their files.
    Guide,
}

impl AssessmentItem {
    /// What `later`, another version of the item, changes: nothing where only
    /// titles, labels, or names of files are others. Whatever its name, a file
    /// is what `file` returns for a reference of this item, and `later_file`
    /// for one of `later`, such as the digest of its bytes. To which stimulus a
    /// reference leads is not told.
    ///
    /// Feedback with an interaction that asks is a part of the question, and
    /// another template is another scoring and another text.
    #[must_use]
    pub fn changes_to(
        &self,
        later: &AssessmentItem,
        file: impl FnMut(AssetHref<'_>) -> String,
        later_file: impl FnMut(AssetHref<'_>) -> String,
    ) -> BTreeSet<ItemChange> {
        let (ours, theirs) = (Parts::of(self, file), Parts::of(later, later_file));
        let ((explained, guide), (explains, later_guide)) =
            (ours.explaining(), theirs.explaining());
        let (before, now) = (&ours.rest, &theirs.rest);
        let is_explained_otherwise =
            explained != explains || before.modal_feedbacks != now.modal_feedbacks;
        let found = [
            (ItemChange::Key, ours.keys != theirs.keys),
            (ItemChange::Scoring, ours.rules() != theirs.rules()),
            (ItemChange::Text, ours.asked != theirs.asked),
            (ItemChange::Files, ours.files != theirs.files),
            (ItemChange::Explanation, is_explained_otherwise),
            (ItemChange::Guide, guide != later_guide),
        ];
        let found = found.into_iter().filter(|(_, is_found)| *is_found);
        let mut changes: BTreeSet<ItemChange> = found.map(|(change, _)| change).collect();
        // What is left is a card, or where a block stands.
        if changes.is_empty()
            && (&before.item_body, &before.catalog_info) != (&now.item_body, &now.catalog_info)
        {
            changes.insert(ItemChange::Explanation);
        }
        changes
    }
}

/// An item taken apart, each reference to a file become what the file holds.
struct Parts {
    keys: Vec<Option<CorrectResponse>>,
    /// The item without the keys, its titles, and its labels.
    rest: AssessmentItem,
    /// The item as it asks a candidate, without what explains and without its
    /// references to files, and with its templates.
    asked: AssessmentItem,
    /// What these references became, in document order.
    files: Vec<String>,
}

impl Parts {
    fn of(item: &AssessmentItem, file: impl FnMut(AssetHref<'_>) -> String) -> Self {
        let mut rest = item.clone();
        remove_authors_marks(&mut rest);
        rest.rewrite_asset_references(file);
        let responses = rest.response_declarations.iter_mut();
        let keys = responses.map(|response| response.correct_response.take());
        let keys = keys.collect();
        let mut asked = rest.clone();
        asked.retain(|part| !explains(part), |_| false);
        let mut asked = asked.candidate_view_with_feedback();
        let mut stimulus_refs = mem::take(&mut asked.stimulus_refs);
        for reference in &mut stimulus_refs {
            reference.href.clear();
        }
        let mut files = Vec::new();
        asked.rewrite_asset_references(|reference| {
            files.push(reference.href.to_owned());
            String::new()
        });
        let asked = AssessmentItem {
            stimulus_refs,
            template_declarations: rest.template_declarations.clone(),
            template_processing: rest.template_processing.clone(),
            context_declarations: rest.context_declarations.clone(),
            ..asked
        };
        Self {
            keys,
            rest,
            asked,
            files,
        }
    }

    /// What decides the score beside the keys.
    fn rules(&self) -> impl PartialEq {
        let item = &self.rest;
        (
            &item.response_declarations,
            &item.outcome_declarations,
            &item.template_declarations,
            &item.context_declarations,
            &item.template_processing,
            &item.response_processing,
        )
    }

    /// The feedback and the rubric blocks of the content that explain.
    fn explaining(&self) -> (Vec<BodyPart<'_>>, Vec<BodyPart<'_>>) {
        let mut parts = Vec::new();
        self.rest
            .walk(&mut |part| parts.extend(explains(part).then_some(part)));
        let is_feedback = |part: &BodyPart<'_>| !matches!(part, BodyPart::RubricBlock(_));
        parts.into_iter().partition(is_feedback)
    }
}
