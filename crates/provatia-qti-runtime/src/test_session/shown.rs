//! What a test session shows beside its items: the test feedback its
//! outcomes make visible (QTI 3.0.1 information model, section 2.10), and
//! the outcomes that its rubric blocks print (section 5.160).

use std::borrow::Cow;
use std::cell::Cell;

use provatia_qti::content::{FlowStatic, Inline, TestRubricBlock};
use provatia_qti::{Identifier, TestFeedback, TestFeedbackAccess, VariableValue};

use super::{Phase, TestContent, TestSession};
use crate::item_session::{Printer, Visibility};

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
    /// 7.30). One is left out while that variable, or one it prints, rests on
    /// a score still awaited.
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
                reported.visit_inline_mut(|inline| printer.print_in(inline));
                (is_shown && is_settled.get()).then_some(reported)
            })
            .collect()
    }

    /// Prints in `block`, a rubric block of the test, a test part, or a
    /// section, the outcome that its `qti-printed-variable` names, after its
    /// content and as the outcome is now: nothing while it rests on a score
    /// still awaited.
    pub fn print_in_rubric_block(&self, block: &mut TestRubricBlock) {
        let Some(printed) = block.printed_variable.take() else {
            return;
        };
        let is_settled = Cell::new(true);
        let value = |identifier: &Identifier| self.outcome_shown(identifier, &is_settled);
        let mut text = Inline::PrintedVariable(Box::new(printed));
        Printer::new(&value).print_in(&mut text);
        if is_settled.get() {
            block.content_body.push(FlowStatic::Inline(text));
        }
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
