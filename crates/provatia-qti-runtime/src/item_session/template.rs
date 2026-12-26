//! Template processing in the form the runtime runs it: rules built once,
//! when an item's content is built, and run when a session is created, to
//! give the template variables their values and to set correct responses and
//! default values (QTI 3.0.1 information model, section 2.7).

use std::collections::{BTreeMap, BTreeSet};

use provatia_qti::expression::Expression as Model;
use provatia_qti::{Identifier, SetValue, Single, TemplateRule, VariableValue};

use super::variables::SessionVariables;
use super::{ItemContent, ItemSession, StoppedProcessing};
use crate::expression::{Expression, ItemScope, Pattern, Patterns, Scope, Work};
use crate::processing::Condition;
use crate::random::Random;
use crate::unsupported::ItemSupportError;

/// The number of times template processing runs at most, a constraint that
/// is false restarting it: "The maximum number of times that the operations
/// preceding the qti-template-constraint can be expected to be performed is
/// assumed to be 100" (QTI 3.0.1 information model, section 5.150).
const MAX_RUNS: u32 = 100;

/// A template rule the runtime runs.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Rule {
    /// `qti-template-condition`.
    Condition(Condition<Rule>),
    /// `qti-set-template-value`, `qti-set-correct-response`, or
    /// `qti-set-default-value`.
    Set {
        target: Target,
        identifier: Identifier,
        expression: Expression,
    },
    /// `qti-exit-template`: no further rule runs.
    Exit,
    /// `qti-template-constraint`: unless its expression is true, the
    /// template variables return to their defaults and template processing
    /// starts again, at most [`MAX_RUNS`] times in all.
    Constraint(Expression),
}

/// What a rule sets of the variable it names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Target {
    /// The value of a template variable.
    Value,
    /// The correct response of a response variable.
    CorrectResponse,
    /// The default value of a response or an outcome variable.
    Default,
}

/// The rules of the template processing of `item`, in the form the runtime
/// runs them, each variable they name resolved against `item` and each
/// pattern compiled into `patterns`.
pub(crate) fn rules(
    item: &ItemScope<'_>,
    patterns: &Patterns,
) -> Result<Vec<Rule>, ItemSupportError> {
    item.item
        .template_processing
        .iter()
        .flat_map(|processing| &processing.rules)
        .map(|rule| checked(rule, item, patterns))
        .collect()
}

/// The template variables that `rules` set, each to nothing but values drawn
/// at random: one that a rule also computes, such as twice its draw, does not
/// hold the draw.
pub(crate) fn drawn(rules: &[Rule]) -> BTreeSet<Identifier> {
    let mut set = BTreeMap::new();
    let mut left: Vec<&Rule> = rules.iter().collect();
    while let Some(rule) = left.pop() {
        match rule {
            Rule::Condition(condition) => left.extend(condition.rules()),
            Rule::Set {
                target: Target::Value,
                identifier,
                expression,
            } => {
                let only_drawn = set.entry(identifier).or_insert(true);
                *only_drawn &= expression.draws();
            }
            Rule::Set { .. } | Rule::Exit | Rule::Constraint(_) => {}
        }
    }
    set.into_iter()
        .filter(|(_, only_drawn)| *only_drawn)
        .map(|(identifier, _)| identifier.clone())
        .collect()
}

/// Runs the template processing of `content` on `session`, a session of
/// `content` being created whose template variables hold their defaults,
/// drawing on from the session's random state. A rule sets a variable to
/// its expression's value when that value has the variable's declared
/// cardinality and base type, and to NULL otherwise. A constraint that is
/// not true restarts the rules, unless they have run [`MAX_RUNS`] times,
/// when processing goes on with the rule after the constraint (section
/// 5.150). Either way the session returns to the state template
/// processing began in: the template variables take their defaults, and
/// the correct responses and default values the abandoned run set are
/// dropped, since processing that restarts begins again from that state.
/// Processing that spends its work ([`Work`]), its restarts included,
/// stops in that state too, its random state included, and the session says
/// so (interpretation INT-054).
///
/// Each of the variables [`drawn`] gives takes its value of `received`, given
/// by template variable, where there is one that fits its declaration. The
/// draw is made all the same, so that whatever else is drawn comes out as
/// without `received`.
pub(crate) fn run(
    content: &ItemContent,
    session: &mut ItemSession,
    received: &BTreeMap<Identifier, VariableValue>,
) {
    let start = Templates::of(session);
    let random = Random::new(session.random);
    let work = Work::new();
    for last in (1..=MAX_RUNS).map(|run| run == MAX_RUNS) {
        let run = Run {
            content,
            random: &random,
            work: &work,
            start: &start,
            received,
            last,
        };
        match run.until_exit(content.template_rules(), session) {
            Flow::Continue | Flow::Exit => {
                session.random = random.state();
                return;
            }
            Flow::Restart => start.restore(session),
            Flow::OutOfWork => {
                start.restore(session);
                session.stopped_processing = Some(StoppedProcessing::Template);
                return;
            }
        }
    }
}

/// `rule` in the form the runtime runs it.
fn checked(
    rule: &TemplateRule,
    item: &ItemScope<'_>,
    patterns: &Patterns,
) -> Result<Rule, ItemSupportError> {
    let expression = |expression: &Model| Expression::of(expression, item, patterns);
    let setting = |target, set: &SetValue| {
        let declared = match target {
            Target::Value => item.declares_template(&set.identifier),
            Target::CorrectResponse => item.response(&set.identifier).is_ok(),
            Target::Default => {
                item.response(&set.identifier).is_ok() || item.outcome(&set.identifier).is_some()
            }
        };
        if !declared {
            return Err(ItemSupportError::UndeclaredVariable(set.identifier.clone()));
        }
        Ok(Rule::Set {
            target,
            identifier: set.identifier.clone(),
            expression: expression(&set.expression)?,
        })
    };
    Ok(match rule {
        TemplateRule::TemplateCondition(condition) => {
            Rule::Condition(Condition::of(condition, expression, |rules| {
                rules
                    .iter()
                    .map(|rule| checked(rule, item, patterns))
                    .collect()
            })?)
        }
        TemplateRule::SetTemplateValue(set) => setting(Target::Value, set)?,
        TemplateRule::SetCorrectResponse(set) => setting(Target::CorrectResponse, set)?,
        TemplateRule::SetDefaultValue(set) => setting(Target::Default, set)?,
        TemplateRule::ExitTemplate => Rule::Exit,
        TemplateRule::TemplateConstraint(constraint) => Rule::Constraint(expression(constraint)?),
    })
}

/// Whether template processing goes on after a rule, stops, or starts
/// again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Flow {
    Continue,
    Exit,
    Restart,
    /// The work of template processing is spent.
    OutOfWork,
}

/// One run of the template processing of `content`.
struct Run<'r> {
    content: &'r ItemContent,
    random: &'r Random,
    work: &'r Work,
    start: &'r Templates,
    /// The values that take the place of those drawn.
    received: &'r BTreeMap<Identifier, VariableValue>,
    /// Whether it is the last of the [`MAX_RUNS`].
    last: bool,
}

impl Run<'_> {
    /// Runs `rules` as [`run`] does, returning whether a `qti-exit-template`
    /// stopped them, a constraint restarts them, or the work is spent.
    fn until_exit(&self, rules: &[Rule], session: &mut ItemSession) -> Flow {
        let evaluate = |expression: &Expression, session: &ItemSession| {
            expression.evaluate(&SessionVariables {
                session,
                content: self.content,
                random: self.random,
                work: self.work,
            })
        };
        for rule in rules {
            if self.work.spent() {
                return Flow::OutOfWork;
            }
            match rule {
                Rule::Condition(condition) => {
                    let chosen = condition.chosen(|expression| evaluate(expression, session));
                    match self.until_exit(chosen, session) {
                        Flow::Continue => {}
                        flow @ (Flow::Exit | Flow::Restart | Flow::OutOfWork) => return flow,
                    }
                }
                Rule::Set {
                    target,
                    identifier,
                    expression,
                } => {
                    let value = evaluate(expression, session);
                    let received = self.received(*target, identifier).cloned();
                    self.set(session, *target, identifier, received.unwrap_or(value));
                }
                Rule::Exit => return Flow::Exit,
                Rule::Constraint(expression) => {
                    if evaluate(expression, session) != VariableValue::Single(Single::Boolean(true))
                    {
                        if !self.last {
                            return Flow::Restart;
                        }
                        self.start.restore(session);
                    }
                }
            }
        }
        if self.work.spent() {
            Flow::OutOfWork
        } else {
            Flow::Continue
        }
    }

    /// The value that takes the place of the one a rule draws for `target`
    /// of the variable `identifier`, if any.
    fn received(&self, target: Target, identifier: &Identifier) -> Option<&VariableValue> {
        if target != Target::Value || !self.content.drawn().contains(identifier) {
            return None;
        }
        let declared = self.content.template_declaration(identifier)?;
        self.received
            .get(identifier)
            .filter(|value| value.fits(declared.cardinality, declared.base_type))
    }

    /// Sets `target` of the variable `identifier` of `session` to `value`,
    /// or to NULL when `value` does not fit its declaration.
    fn set(
        &self,
        session: &mut ItemSession,
        target: Target,
        identifier: &Identifier,
        value: VariableValue,
    ) {
        let Some(declared) = self.content.declared(identifier) else {
            return;
        };
        let value = value.fitted(declared.cardinality, declared.base_type);
        let values = match target {
            Target::Value => &mut session.templates,
            Target::CorrectResponse => &mut session.correct_responses,
            Target::Default => &mut session.defaults,
        };
        values.insert(identifier.clone(), value);
        if target == Target::Value && self.content.pattern_variables().contains(identifier) {
            session.compile_pattern(identifier, self.work);
        }
    }
}

/// What template processing sets: the values of the template variables with
/// the patterns they hold, and the correct responses and default values that
/// replace those declared.
struct Templates {
    values: BTreeMap<Identifier, VariableValue>,
    patterns: BTreeMap<Identifier, Pattern>,
    correct_responses: BTreeMap<Identifier, VariableValue>,
    defaults: BTreeMap<Identifier, VariableValue>,
}

impl Templates {
    /// What `session` holds.
    fn of(session: &ItemSession) -> Self {
        Self {
            values: session.templates.clone(),
            patterns: session.patterns.clone(),
            correct_responses: session.correct_responses.clone(),
            defaults: session.defaults.clone(),
        }
    }

    /// Returns `session` to what it held.
    fn restore(&self, session: &mut ItemSession) {
        session.templates.clone_from(&self.values);
        session.patterns.clone_from(&self.patterns);
        session
            .correct_responses
            .clone_from(&self.correct_responses);
        session.defaults.clone_from(&self.defaults);
    }
}
