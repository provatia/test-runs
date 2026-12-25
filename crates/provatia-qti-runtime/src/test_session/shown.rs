//! What a test session shows beside its items: the test feedback its
//! outcomes make visible (QTI 3.0.1 information model, section 2.10), and
//! the rubric blocks that apply at the candidate's position, by view
//! (section 2.8.6).

use provatia_qti::content::{BodyPart, RubricBlock, TestRubricBlock};
use provatia_qti::{Identifier, TestFeedback, TestFeedbackAccess, View};
use std::borrow::Cow;

use super::{Phase, TestContent, TestSession};
use crate::item_session::{Printer, Visibility};

/// A rubric block that applies at a position of a test session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShownRubricBlock<'c> {
    /// A rubric block of the test, a test part, or a section.
    Test(&'c TestRubricBlock),
    /// A rubric block in the body of the item.
    Item(&'c RubricBlock),
}

impl ShownRubricBlock<'_> {
    /// The identifier its `id` attribute gives it, if any.
    #[must_use]
    pub fn id(&self) -> Option<&Identifier> {
        match self {
            ShownRubricBlock::Test(block) => block.attributes.id.as_ref(),
            ShownRubricBlock::Item(block) => block.attributes.id.as_ref(),
        }
    }
}

impl TestSession {
    /// The test feedback visible now, of the test and then of each test
    /// part, in document order: feedback with access `during`, of the test
    /// and of the current test part, once outcome processing has run and
    /// until the test ends; and feedback with access `atEnd`, of each test
    /// part once it has ended, and of the test once it has ended (QTI 3.0.1
    /// information model, sections 2.10 and 5.157.1). A feedback is visible
    /// when its outcome variable holds its identifier, alone or in a
    /// container, unless its `show-hide` is `hide`, which inverts that. Its
    /// printed variables print the test's outcomes as they are now, as an
    /// item's print its session's (section 7.30).
    #[must_use]
    pub fn feedback(&self, content: &TestContent) -> Vec<TestFeedback> {
        let test = content.test();
        let closed = self.phase == Phase::Closed;
        let during = self.processed && !closed;
        let available = |feedback: &TestFeedback, part: Option<&Identifier>| match feedback.access {
            TestFeedbackAccess::During => during && part.is_none_or(|part| *part == self.test_part),
            TestFeedbackAccess::AtEnd => match part {
                Some(part) => self.parts_ended.contains(part),
                None => closed,
            },
        };
        let shown = |feedback: &TestFeedback| {
            Visibility::new(
                &feedback.outcome_identifier,
                &feedback.identifier,
                Some(feedback.show_hide),
            )
            .shown(|identifier| self.outcomes.get(identifier).map(Cow::Borrowed))
        };
        let of_test = test
            .test_feedbacks
            .iter()
            .filter(|feedback| available(feedback, None));
        let of_parts = test.test_parts.iter().flat_map(|part| {
            part.test_feedbacks
                .iter()
                .filter(move |feedback| available(feedback, Some(&part.identifier)))
        });
        let value = |identifier: &Identifier| self.outcomes.get(identifier).map(Cow::Borrowed);
        let mut printer = Printer::new(&value);
        of_test
            .chain(of_parts)
            .filter(|feedback| shown(feedback))
            .map(|feedback| {
                let mut reported = feedback.clone();
                reported.visit_inline_mut(|inline| printer.print_in(inline));
                reported
            })
            .collect()
    }

    /// The rubric blocks that apply at the candidate's position and whose
    /// `view` names `view`: those of the test, its test part, the sections
    /// that hold the item from the outermost, and the item's body, in that
    /// order; while the session awaits a stage, those of the test, its test
    /// part, and the adaptive section; none once the test has ended.
    #[must_use]
    pub fn rubric_blocks<'c>(
        &self,
        content: &'c TestContent,
        view: View,
    ) -> Vec<ShownRubricBlock<'c>> {
        if self.phase == Phase::Closed {
            return Vec::new();
        }
        let place = match self.phase.awaiting() {
            Some(_) => None,
            None => match self.place_at(content, self.position) {
                Some(place) => Some(place),
                None => return Vec::new(),
            },
        };
        let shown = |block: &&TestRubricBlock| block.view.0.contains(&view);
        let mut blocks: Vec<ShownRubricBlock<'c>> = content
            .test()
            .rubric_blocks
            .iter()
            .chain(content.rubric_blocks(&self.test_part))
            .chain(
                self.current_sections(content)
                    .iter()
                    .flat_map(|section| content.rubric_blocks(section)),
            )
            .filter(shown)
            .map(ShownRubricBlock::Test)
            .collect();
        if let Some(body) = place.and_then(|place| place.item.item().item_body.as_ref()) {
            body.visit(|part| {
                if let BodyPart::RubricBlock(block) = part
                    && block.view.0.contains(&view)
                {
                    blocks.push(ShownRubricBlock::Item(block));
                }
            });
        }
        blocks
    }
}
