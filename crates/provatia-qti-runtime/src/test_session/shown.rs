//! What a test session shows beside its items: the test feedback its
//! outcomes make visible (QTI 3.0.1 information model, section 2.10), and
//! its rubric blocks (section 5.160), each with the outcomes it prints and
//! without the feedback inside it that they hide.

use std::borrow::Cow;
use std::cell::Cell;

use provatia_qti::content::{BodyPart, FlowStatic, Inline, TestRubricBlock};
use provatia_qti::{Identifier, TestFeedback, TestFeedbackAccess, VariableValue};

use super::{Phase, TestContent, TestSession};
use crate::item_session::{Printer, Visibility, rests_on};

impl TestSession {
    /// The test feedback visible now, of the test and then of each test
    /// part, in document order: feedback with access `during`, of the test
    /// and of the current test part, once outcome processing has run and
    /// until the one or the other ends; and feedback with access `atEnd`, of
    /// the test part that ended last, and, once the test has ended, of the
    /// test and each part that ended (QTI 3.0.1 information model, sections
    /// 2.10 and 5.157.1). A feedback is visible when its outcome variable
    /// holds its identifier, alone or in a container, unless its `show-hide`
    /// is `hide`, which inverts that. Its printed variables print the test's
    /// outcomes as they are now, as an item's print its session's (section
    /// 7.30), and it holds of the feedback inside it what they show. One is
    /// left out while that variable, or one it prints outside such feedback,
    /// rests on a score still awaited.
    #[must_use]
    pub fn feedback(&self, content: &TestContent) -> Vec<TestFeedback> {
        let test = content.test();
        let closed = self.phase == Phase::Closed;
        let mut parts = test.test_parts.iter().map(|part| &part.identifier);
        let ended_last = parts.rfind(|part| self.parts_ended.contains(*part));
        let available = |feedback: &TestFeedback, part: Option<&Identifier>| {
            let has_ended = part.map_or(closed, |part| self.parts_ended.contains(part));
            match feedback.access {
                TestFeedbackAccess::During => {
                    self.processed && !has_ended && part.is_none_or(|part| *part == self.test_part)
                }
                TestFeedbackAccess::AtEnd => has_ended && (closed || part == ended_last),
            }
        };
        let is_settled = Cell::new(true);
        let value = |identifier: &Identifier| self.outcome_shown(identifier, &is_settled);
        let of_test = test
            .test_feedbacks
            .iter()
            .filter(|feedback| available(feedback, None));
        let of_parts = test.test_parts.iter().flat_map(|part| {
            part.test_feedbacks
                .iter()
                .filter(move |feedback| available(feedback, Some(&part.identifier)))
        });
        let mut printer = Printer::new(&value);
        of_test
            .chain(of_parts)
            .filter_map(|feedback| {
                is_settled.set(true);
                let is_shown = Visibility::new(
                    &feedback.outcome_identifier,
                    &feedback.identifier,
                    Some(feedback.show_hide),
                )
                .shown(value);
                let mut reported = feedback.clone();
                reported.retain(|part| self.shows(part));
                reported.visit_inline_mut(|inline| printer.print_in(inline));
                (is_shown && is_settled.get()).then_some(reported)
            })
            .collect()
    }

    /// Makes of `block`, a rubric block of the test, a test part, or a
    /// section, what is shown of it with the outcomes as they are now: without
    /// the feedback inside it that they hide, and with its printed variables
    /// printed, the one after its content at the end of that. One that rests
    /// on a score still awaited prints nothing.
    pub fn present_rubric_block(&self, block: &mut TestRubricBlock) {
        let last = block.printed_variable.take().map(Box::new);
        let last = last.map(|printed| FlowStatic::Inline(Inline::PrintedVariable(printed)));
        block.content_body.extend(last);
        block.retain(|part| self.shows(part));
        let is_settled = Cell::new(true);
        let value = |identifier: &Identifier| self.outcome_shown(identifier, &is_settled);
        let mut printer = Printer::new(&value);
        block.visit_inline_mut(|inline| {
            is_settled.set(true);
            printer.print_in(inline);
            if !is_settled.get() {
                *inline = Inline::Text(String::new());
            }
        });
    }

    /// Whether `part`, inside test feedback or a rubric block, is shown: the
    /// outcomes do not hide it, and it is no feedback that rests on a score
    /// still awaited.
    fn shows(&self, part: BodyPart<'_>) -> bool {
        let value = |outcome: &Identifier| self.outcomes.get(outcome).map(Cow::Borrowed);
        Visibility::of(part).is_none_or(|visibility| visibility.shown(value))
            && !rests_on(part, |outcome| self.is_unsettled(outcome))
    }

    /// The value of the test's outcome `outcome` for content that shows it,
    /// with `is_settled` made false where it rests on a score still awaited.
    fn outcome_shown(
        &self,
        outcome: &Identifier,
        is_settled: &Cell<bool>,
    ) -> Option<Cow<'_, VariableValue>> {
        is_settled.set(is_settled.get() && !self.is_unsettled(outcome));
        self.outcomes.get(outcome).map(Cow::Borrowed)
    }
}
