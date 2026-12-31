//! The outcomes of a test whose value rests on an external score still
//! awaited, found by following the rules of its outcome processing. A second
//! run with other scores in the place of the awaited ones would miss a
//! difference of two of them, or a band that neither run reaches.

use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::ops::ControlFlow;

use provatia_qti::{Identifier, VariableValue};

use super::scope::RunningVariables;
use super::{TestContent, TestSession};
use crate::expression::{Expression, Work};
use crate::processing::{Rule, set_outcome};
use crate::random::Random;

impl TestSession {
    /// The test's outcomes whose value rests on a score still awaited, in the
    /// order declared: each that awaits its own
    /// ([`TestSession::awaiting_external_test_scores`]), and each whose value
    /// the rules of outcome processing read from one, or set only where one
    /// lets them. An item whose processing stopped awaits its scores, one never
    /// attempted none, and where outcome processing itself stopped, every
    /// outcome awaits a run that ends. So does what is read of an item whose
    /// responses are lost
    /// ([`ItemSession::responses_lost`](crate::ItemSession::responses_lost)),
    /// a count of it included, until something scores it without them.
    #[must_use]
    pub fn unsettled_outcomes<'c>(&self, content: &'c TestContent) -> Vec<&'c Identifier> {
        let declared = content.test().outcome_declarations.iter();
        declared
            .map(|declaration| &declaration.identifier)
            .filter(|outcome| self.is_unsettled(outcome))
            .collect()
    }

    /// Whether the value of the test's outcome `outcome` rests on a score
    /// still awaited.
    pub(super) fn is_unsettled(&self, outcome: &Identifier) -> bool {
        self.outcome_processing_stopped || self.unsettled.contains(outcome)
    }

    /// Finds which of the outcomes that a run of the outcome processing of
    /// `content` has set rest on a score still awaited, every item holding a
    /// session.
    pub(super) fn find_unsettled(&mut self, content: &TestContent) {
        self.unsettled = BTreeSet::new();
        let awaiting = self.awaiting_external_test_scores(content);
        let awaits_item = self.items.iter().any(|(&position, instance)| {
            let item = instance
                .session
                .as_ref()
                .zip(self.place_at(content, position));
            item.is_some_and(|(item, place)| {
                item.lacks_responses(&place.item)
                    || !item.unsettled_outcomes(&place.item).is_empty()
            })
        });
        if self.outcome_processing_stopped || awaiting.is_empty() && !awaits_item {
            return;
        }
        let outcomes = self.outcomes.clone();
        self.reset_outcomes(content);
        let mut follower = Follower {
            random: self.outcome_draws(),
            session: self,
            content,
            work: Work::new(),
            unsettled: awaiting.into_iter().cloned().collect(),
            may_have_stopped: false,
        };
        // Either way the rules are followed.
        let _ = follower.follow(content.outcome_rules());
        let unsettled = follower.unsettled;
        self.outcomes = outcomes;
        self.unsettled = unsettled;
    }
}

/// Follows the outcome rules of `content` as they run on `session`.
struct Follower<'f> {
    session: &'f mut TestSession,
    content: &'f TestContent,
    random: Random,
    work: Work,
    /// The outcomes whose value so far rests on an awaited score.
    unsettled: BTreeSet<Identifier>,
    /// Whether an awaited score may have stopped processing before the rule
    /// followed.
    may_have_stopped: bool,
}

impl Follower<'_> {
    /// Follows `rules`, and breaks where processing is sure to stop.
    fn follow(&mut self, rules: &[Rule]) -> ControlFlow<()> {
        for rule in rules {
            let reads_unsettled = Cell::new(false);
            match rule {
                Rule::Condition(condition) => {
                    let chosen =
                        condition.chosen(|expression| self.evaluate(expression, &reads_unsettled));
                    if reads_unsettled.get() {
                        self.leave_open(condition.rules());
                    } else {
                        self.follow(chosen)?;
                    }
                }
                Rule::SetOutcomeValue {
                    identifier,
                    expression,
                } => {
                    let value = self.evaluate(expression, &reads_unsettled);
                    self.set(identifier, value, reads_unsettled.get());
                }
                Rule::LookupOutcomeValue {
                    identifier,
                    expression,
                    table,
                } => {
                    let value = table.look_up(&self.evaluate(expression, &reads_unsettled));
                    self.set(identifier, value, reads_unsettled.get());
                }
                Rule::Exit => return ControlFlow::Break(()),
            }
        }
        ControlFlow::Continue(())
    }

    /// Leaves unsettled each outcome that one of `rules` would set, of which
    /// an awaited score decides whether they run.
    fn leave_open<'r>(&mut self, rules: impl Iterator<Item = &'r Rule>) {
        for rule in rules {
            match rule {
                Rule::Condition(condition) => self.leave_open(condition.rules()),
                Rule::SetOutcomeValue { identifier, .. }
                | Rule::LookupOutcomeValue { identifier, .. } => {
                    self.set(identifier, VariableValue::Null, true);
                }
                Rule::Exit => self.may_have_stopped = true,
            }
        }
    }

    /// The value of `expression`, with `reads_unsettled` set where it rests
    /// on an awaited score.
    fn evaluate(&self, expression: &Expression, reads_unsettled: &Cell<bool>) -> VariableValue {
        expression.evaluate(&RunningVariables {
            session: self.session,
            content: self.content,
            random: &self.random,
            work: &self.work,
            outcome_processing: true,
            unsettled: &self.unsettled,
            reads_unsettled,
            derived: RefCell::default(),
        })
    }

    /// Sets the outcome `identifier` to `value`, unsettled where that
    /// `is_open`. One that a scorer gives stays as it is.
    fn set(&mut self, identifier: &Identifier, value: VariableValue, is_open: bool) {
        let declaration = self.content.outcome_declaration(identifier);
        let Some(declaration) = declaration.filter(|it| it.external_scored.is_none()) else {
            return;
        };
        set_outcome(&mut self.session.outcomes, declaration, value);
        if is_open || self.may_have_stopped {
            self.unsettled.insert(identifier.clone());
        } else {
            self.unsettled.remove(identifier);
        }
    }
}
