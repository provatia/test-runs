//! Response and outcome processing, whose rules are the same but for the
//! names of their elements (QTI 3.0.1 information model, sections 2.5 and
//! 2.9), and the conditions that template processing shares with them.

use std::collections::BTreeMap;
use std::ops::ControlFlow;

use provatia_qti::expression::Expression as Model;
use provatia_qti::{Branch, Identifier, OutcomeDeclaration, Single, VariableValue};

use crate::expression::{Expression, Extent, Work};
use crate::item_session::LookupTable;

/// A response or an outcome rule the runtime runs.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Rule {
    /// `qti-response-condition` or `qti-outcome-condition`.
    Condition(Condition<Rule>),
    /// `qti-set-outcome-value`.
    SetOutcomeValue {
        identifier: Identifier,
        expression: Expression,
    },
    /// `qti-lookup-outcome-value`: an outcome set to the value its lookup
    /// table gives the expression's value.
    LookupOutcomeValue {
        identifier: Identifier,
        expression: Expression,
        table: LookupTable,
    },
    /// `qti-exit-response` or `qti-exit-test`: no further rule runs in this
    /// run (section 6.32.5).
    Exit,
}

impl Rule {
    /// Runs `rules` on `session`, a rule reading the value `evaluate` gives
    /// its expression and setting an outcome with `set`, until one exits or
    /// `work` is spent, when it breaks.
    pub(crate) fn run<S>(
        rules: &[Rule],
        session: &mut S,
        work: &Work,
        evaluate: &impl Fn(&Expression, &S) -> VariableValue,
        set: &impl Fn(&mut S, &Identifier, VariableValue),
    ) -> ControlFlow<()> {
        for rule in rules {
            if work.spent() {
                return ControlFlow::Break(());
            }
            match rule {
                Rule::Condition(condition) => {
                    let chosen = condition.chosen(|expression| evaluate(expression, session));
                    Self::run(chosen, session, work, evaluate, set)?;
                }
                Rule::SetOutcomeValue {
                    identifier,
                    expression,
                } => {
                    let value = evaluate(expression, session);
                    set(session, identifier, value);
                }
                Rule::LookupOutcomeValue {
                    identifier,
                    expression,
                    table,
                } => {
                    let value = table.look_up(&evaluate(expression, session));
                    set(session, identifier, value);
                }
                Rule::Exit => return ControlFlow::Break(()),
            }
        }
        ControlFlow::Continue(())
    }

    /// The most that running `rules` once evaluates, every branch of a
    /// condition included, each expression bounded by `extent`; `None` when
    /// that bounds none.
    pub(crate) fn extent(
        rules: &[Rule],
        extent: &impl Fn(&Expression) -> Option<Extent>,
    ) -> Option<Extent> {
        rules.iter().try_fold(Extent::default(), |total, rule| {
            Some(total.and(match rule {
                Rule::Condition(Condition {
                    branches,
                    otherwise,
                }) => branches.iter().try_fold(
                    Self::extent(otherwise, extent)?,
                    |total, (expression, rules)| {
                        Some(
                            total
                                .and(extent(expression)?)
                                .and(Self::extent(rules, extent)?),
                        )
                    },
                )?,
                Rule::SetOutcomeValue { expression, .. }
                | Rule::LookupOutcomeValue { expression, .. } => extent(expression)?,
                Rule::Exit => Extent::default(),
            }))
        })
    }
}

/// A condition over the rules `R` of one kind of processing: the rules of
/// the first branch whose expression is true, or else those of `otherwise`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Condition<R> {
    branches: Vec<(Expression, Vec<R>)>,
    otherwise: Vec<R>,
}

impl<R> Condition<R> {
    /// `condition` of a document, its expressions built by `expression` and
    /// the rules of each branch by `rules`.
    pub(crate) fn of<M, E>(
        condition: &provatia_qti::Condition<M>,
        expression: impl Fn(&Model) -> Result<Expression, E>,
        rules: impl Fn(&[M]) -> Result<Vec<R>, E>,
    ) -> Result<Self, E> {
        let branch =
            |branch: &Branch<M>| Ok((expression(&branch.expression)?, rules(&branch.rules)?));
        Ok(Self {
            branches: std::iter::once(&condition.if_branch)
                .chain(&condition.else_if_branches)
                .map(branch)
                .collect::<Result<_, E>>()?,
            otherwise: rules(condition.else_branch.as_deref().unwrap_or_default())?,
        })
    }

    /// The rules of each branch.
    pub(crate) fn rules(&self) -> impl Iterator<Item = &R> {
        self.branches
            .iter()
            .flat_map(|(_, rules)| rules)
            .chain(&self.otherwise)
    }

    /// The rules that run, where `evaluate` gives the value of an
    /// expression. None after the first that is true is evaluated.
    pub(crate) fn chosen(&self, evaluate: impl Fn(&Expression) -> VariableValue) -> &[R] {
        self.branches
            .iter()
            .find(|(expression, _)| {
                evaluate(expression) == VariableValue::Single(Single::Boolean(true))
            })
            .map_or(&self.otherwise, |(_, rules)| rules)
    }
}

/// Sets the outcome of `declaration` in `outcomes` to `value`, or to NULL
/// when `value` does not have its declared cardinality and base type. An
/// outcome declared `external-scored` keeps its value, which "is produced by
/// human or by machine scoring" (section 4.5.10; interpretations INT-044 and
/// INT-096).
pub(crate) fn set_outcome(
    outcomes: &mut BTreeMap<Identifier, VariableValue>,
    declaration: &OutcomeDeclaration,
    value: VariableValue,
) {
    if declaration.external_scored.is_none() {
        outcomes.insert(
            declaration.identifier.clone(),
            value.fitted(declaration.cardinality, declaration.base_type),
        );
    }
}
