//! Outcome processing in the form the runtime runs it: rules built once,
//! when a test's content is built, and run over the item sessions of a test
//! session each time it processes its outcomes (QTI 3.0.1 information
//! model, section 2.9).

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};

use provatia_qti::{Identifier, OutcomeDeclaration, OutcomeRule, VariableValue};

use super::scope::{RunningVariables, TestScope};
use super::{TestContent, TestInputError, TestSession};
use crate::expression::{Expression, Patterns, Work};
use crate::item_session::{ItemSession, LookupTable};
use crate::processing::{Condition, Rule, set_outcome};
use crate::random::Random;
use crate::unsupported::{ItemSupportError, TestSupportError};

impl TestSession {
    /// Rejects a submission unless every item was restored, where the
    /// outcome processing that follows it may not wait.
    pub(super) fn require_outcomes_ready(
        &self,
        content: &TestContent,
    ) -> Result<(), TestInputError> {
        if content.outcomes_wait() {
            Ok(())
        } else {
            self.require_all_restored(content)
        }
    }

    /// Runs the outcome processing that follows a submission. A session
    /// restored with only some items leaves it to the end of the test part,
    /// as [`TestContent::outcomes_wait`] allows, which the submission
    /// checked.
    pub(super) fn process_submission(&mut self, content: &TestContent) {
        if self.items.len() == self.plan.len() {
            self.process_outcomes(content);
        }
    }

    /// Runs the outcome processing of `content`, the outcomes reset to their
    /// defaults first. It reads every item session, so that of each item
    /// that holds none is derived for the run; the caller has checked that
    /// every item was restored, with a reference `content` has.
    pub(super) fn process_outcomes(&mut self, content: &TestContent) {
        let positions = self.derive_sessions(content);
        run(self, content);
        self.find_unsettled(content);
        for position in positions {
            if let Some(instance) = self.items.get_mut(&position) {
                instance.session = None;
            }
        }
        self.processed = true;
    }

    /// Gives each item that holds no session the one derived for it, and
    /// returns their positions.
    fn derive_sessions(&mut self, content: &TestContent) -> Vec<usize> {
        let derived: Vec<(usize, ItemSession)> = self
            .items
            .iter()
            .filter(|(_, instance)| instance.session.is_none())
            .filter_map(|(&position, instance)| {
                let place = self.place_at(content, position)?;
                let session = self.derived_session(content, place, (position, instance));
                Some((position, session))
            })
            .collect();
        let positions = derived.iter().map(|(position, _)| *position).collect();
        for (position, session) in derived {
            if let Some(instance) = self.items.get_mut(&position) {
                instance.session = Some(session);
            }
        }
        positions
    }

    /// Resets the test's outcomes to what a run of the outcome processing of
    /// `content` begins with: their defaults (section 2.9), those a CAT
    /// engine returned with a stage the engine's values, and those an
    /// external scorer scored their scores.
    pub(super) fn reset_outcomes(&mut self, content: &TestContent) {
        self.begin_outcomes(provatia_qti::initial_values(
            &content.test().outcome_declarations,
        ));
    }

    /// Makes `outcomes` the test's, those an engine or a scorer gave aside,
    /// which keep the values given.
    fn begin_outcomes(&mut self, outcomes: BTreeMap<Identifier, VariableValue>) {
        self.outcomes = outcomes;
        for (identifier, value) in self.engine_outcomes.iter().chain(&self.external_scores) {
            self.outcomes.insert(identifier.clone(), value.clone());
        }
    }

    /// Leaves the test's outcomes as a run of the outcome processing of
    /// `content` that stopped does.
    pub(super) fn stop_outcome_processing(&mut self, content: &TestContent) {
        self.reset_outcomes(content);
        self.outcome_processing_stopped = true;
        self.unsettled.clear();
    }

    /// The random source of a run of outcome processing: that of the run
    /// that first drew, or one seeded from the session's.
    pub(super) fn outcome_draws(&self) -> Random {
        let state = self.outcome_random;
        Random::new(state.unwrap_or_else(|| Random::new(self.random).next_u64()))
    }

    /// Whether the last run of outcome processing would have taken more work
    /// than one may, so that it stopped and set nothing, and the test's
    /// outcomes are not what its items' give (interpretation INT-054).
    #[must_use]
    pub fn outcome_processing_stopped(&self) -> bool {
        self.outcome_processing_stopped
    }
}

/// The rules of the outcome processing of the test of `scope`, in the form
/// the runtime runs them, each variable they name resolved against `scope`
/// and each pattern compiled into `patterns`.
pub(crate) fn rules(
    scope: &TestScope<'_>,
    patterns: &Patterns,
) -> Result<Vec<Rule>, TestSupportError> {
    built(
        scope
            .test
            .outcome_processing
            .iter()
            .flat_map(|processing| &processing.rules),
        scope,
        patterns,
    )
}

/// Runs the outcome processing of `content` on `session`: the test's
/// outcomes are reset ([`TestSession::reset_outcomes`]), then each rule
/// runs, its random expressions drawing what they drew in the run before.
/// A rule sets an outcome to its expression's value when that value has the
/// outcome's declared cardinality and base type, and to NULL otherwise, as in
/// an item. A run that would spend more than its work ([`Work`]) stops and
/// sets nothing: the outcomes no engine or scorer gave stay as they were when
/// it began, and the session says so (interpretation INT-054).
fn run(session: &mut TestSession, content: &TestContent) {
    let before = session.outcomes.clone();
    session.reset_outcomes(content);
    let random = session.outcome_draws();
    let begun = random.state();
    let work = Work::new();
    // The caller has derived every item session, so none is derived here.
    let evaluate = |expression: &Expression, session: &TestSession| {
        expression.evaluate(&RunningVariables {
            session,
            content,
            random: &random,
            work: &work,
            outcome_processing: true,
            unsettled: &BTreeSet::new(),
            reads_unsettled: &Cell::new(false),
            derived: RefCell::default(),
        })
    };
    let set = |session: &mut TestSession, identifier: &Identifier, value| {
        if let Some(declaration) = content.outcome_declaration(identifier) {
            set_outcome(&mut session.outcomes, declaration, value);
        }
    };
    // Either way the run is over.
    let _ = Rule::run(content.outcome_rules(), session, &work, &evaluate, &set);
    session.outcome_processing_stopped = work.spent();
    if session.outcome_processing_stopped {
        session.begin_outcomes(before);
    } else if random.state() != begun {
        session.outcome_random = Some(begun);
    }
}

/// `rules`, in the form the runtime runs them.
fn built<'r>(
    rules: impl IntoIterator<Item = &'r OutcomeRule>,
    scope: &TestScope<'_>,
    patterns: &Patterns,
) -> Result<Vec<Rule>, TestSupportError> {
    let mut built = Vec::new();
    for rule in rules {
        add(rule, scope, patterns, &mut built)?;
    }
    Ok(built)
}

/// Adds `rule`, in the form the runtime runs it, to `rules`: the rules of a
/// `qti-outcome-processing-fragment` in its place, since a fragment only
/// groups them (section 6.32).
fn add(
    rule: &OutcomeRule,
    scope: &TestScope<'_>,
    patterns: &Patterns,
    rules: &mut Vec<Rule>,
) -> Result<(), TestSupportError> {
    let expression = |expression: &provatia_qti::expression::Expression| {
        Expression::of(expression, scope, patterns).map_err(TestSupportError::OutcomeProcessing)
    };
    rules.push(match rule {
        OutcomeRule::OutcomeCondition(condition) => {
            Rule::Condition(Condition::of(condition, expression, |rules| {
                built(rules, scope, patterns)
            })?)
        }
        OutcomeRule::SetOutcomeValue(set) => Rule::SetOutcomeValue {
            identifier: outcome(scope, &set.identifier)?.identifier.clone(),
            expression: expression(&set.expression)?,
        },
        OutcomeRule::LookupOutcomeValue(lookup) => {
            let declaration = outcome(scope, &lookup.identifier)?;
            Rule::LookupOutcomeValue {
                identifier: declaration.identifier.clone(),
                expression: expression(&lookup.expression)?,
                table: scope
                    .tables
                    .lookups
                    .of(declaration, LookupTable::of)
                    .map_err(TestSupportError::OutcomeProcessing)?,
            }
        }
        OutcomeRule::ExitTest => Rule::Exit,
        OutcomeRule::OutcomeProcessingFragment(fragment) => {
            for rule in fragment {
                add(rule, scope, patterns, rules)?;
            }
            return Ok(());
        }
        OutcomeRule::Include(_) => return Err(TestSupportError::OutcomeRule("xi:include")),
    });
    Ok(())
}

/// The declaration of the outcome variable `identifier` of the test of
/// `scope`, which a rule sets.
fn outcome<'t>(
    scope: &TestScope<'t>,
    identifier: &Identifier,
) -> Result<&'t OutcomeDeclaration, TestSupportError> {
    scope.outcome(identifier).ok_or_else(|| {
        TestSupportError::OutcomeProcessing(ItemSupportError::UndeclaredVariable(
            identifier.clone(),
        ))
    })
}
