//! Response and outcome processing, whose rules are the same but for the
//! names of their elements (QTI 3.0.1 information model, sections 2.5 and
//! 2.9), and the conditions that template processing shares with them.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::ControlFlow;
use std::sync::Arc;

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
        table: Arc<LookupTable>,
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

    /// Each outcome that a run of `rules` may set.
    pub(crate) fn outcomes(rules: &[Rule]) -> BTreeSet<&Identifier> {
        rules
            .iter()
            .flat_map(|rule| match rule {
                Rule::Condition(Condition {
                    branches,
                    otherwise,
                }) => {
                    let chosen = branches.iter().map(|(_, rules)| rules);
                    chosen
                        .chain([otherwise])
                        .flat_map(|it| Self::outcomes(it))
                        .collect()
                }
                Rule::SetOutcomeValue { identifier, .. }
                | Rule::LookupOutcomeValue { identifier, .. } => BTreeSet::from([identifier]),
                Rule::Exit => BTreeSet::new(),
            })
            .collect()
    }

    /// Adds to `awaited`, the outcomes that await a score, each that a run of
    /// `rules` with that score may set to another value: one set to what is
    /// read from an outcome there, and one set only where such an outcome
    /// lets the rule run, as each is where `is_open`. Returns whether such an
    /// outcome may end the run.
    pub(crate) fn follow<'r>(
        rules: &'r [Rule],
        awaited: &mut BTreeSet<&'r Identifier>,
        mut is_open: bool,
    ) -> bool {
        let mut may_end = false;
        for rule in rules {
            match rule {
                Rule::Condition(Condition {
                    branches,
                    otherwise,
                }) => {
                    let is_open = is_open || branches.iter().any(|(it, _)| it.reads(awaited));
                    for rules in branches.iter().map(|(_, rules)| rules).chain([otherwise]) {
                        may_end |= Self::follow(rules, awaited, is_open);
                    }
                }
                Rule::SetOutcomeValue {
                    identifier,
                    expression,
                }
                | Rule::LookupOutcomeValue {
                    identifier,
                    expression,
                    ..
                } => {
                    if is_open || expression.reads(awaited) {
                        awaited.insert(identifier);
                    }
                }
                Rule::Exit => may_end |= is_open,
            }
            is_open |= may_end;
        }
        may_end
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

/// Whether `reported`, the outcomes that CAT engines have set, hold a score of
/// the outcome of `declaration`: neither NULL nor a value that no external
/// scorer can give ([`OutcomeDeclaration::out_of_range`]; interpretation
/// INT-155).
pub(crate) fn is_scored_by_engine(
    declaration: &OutcomeDeclaration,
    reported: &BTreeMap<Identifier, VariableValue>,
) -> bool {
    reported
        .get(&declaration.identifier)
        .is_some_and(|value| !value.is_null() && declaration.out_of_range(value).is_none())
}

#[cfg(test)]
mod tests {
    use provatia_qti::AssessmentItem;

    use super::*;
    use crate::item_session::{ItemContent, ItemSession};
    use crate::time::Timestamp;

    /// The outcomes that rest on the score of `ESSAY` once an attempt has
    /// ended that `rules` process, `ESSAY` itself left out, at an item that
    /// is `adaptive` or not.
    fn awaiting(rules: &str, adaptive: bool) -> Vec<String> {
        let item = AssessmentItem::read(&format!(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="essay" title="Essay" adaptive="{adaptive}" time-dependent="false">
                 <qti-outcome-declaration identifier="ESSAY" cardinality="single" base-type="integer" external-scored="human"/>
                 <qti-outcome-declaration identifier="A" cardinality="single" base-type="integer"/>
                 <qti-outcome-declaration identifier="B" cardinality="single" base-type="integer"/>
                 <qti-response-processing>{rules}</qti-response-processing>
               </qti-assessment-item>"#
        ))
        .expect("the item reads");
        let content = ItemContent::new(item).expect("the runtime runs the item");
        let at = Timestamp::from_unix_milliseconds;
        let mut session = ItemSession::new(&content, 1);
        session.begin(&content, at(0)).expect("an attempt begins");
        session
            .submit(&content, at(1_000))
            .expect("the attempt ends");
        let mut unsettled = session.unsettled_outcomes(&content);
        assert!(unsettled.remove(&Identifier::from_static("ESSAY")));
        unsettled.into_iter().map(ToString::to_string).collect()
    }

    /// qti/item-processing#Outcome that adds to a mark
    #[test]
    fn an_outcome_awaits_a_score_that_its_rule_reads_or_that_decides_whether_it_runs() {
        const ONE: &str = r#"<qti-base-value base-type="integer">1</qti-base-value>"#;
        const EXIT: &str = "<qti-exit-response/>";
        let read = |outcome: &str| format!(r#"<qti-variable identifier="{outcome}"/>"#);
        let set = |outcome: &str, value: &str| {
            format!(
                r#"<qti-set-outcome-value identifier="{outcome}">{value}</qti-set-outcome-value>"#
            )
        };
        let when = |outcome: &str, rules: &str, otherwise: &str| {
            let read = read(outcome);
            format!(
                "<qti-response-condition><qti-response-if><qti-gt>{read}{ONE}</qti-gt>{rules}</qti-response-if><qti-response-else>{otherwise}</qti-response-else></qti-response-condition>"
            )
        };
        let sum = format!("<qti-sum>{ONE}{}</qti-sum>", read("A"));
        for (rules, expected) in [
            ([set("A", ONE), set("B", &sum)], &[][..]),
            ([set("A", &read("ESSAY")), set("B", &sum)], &["A", "B"]),
            ([set("A", ONE), when("ESSAY", "", &set("B", ONE))], &["B"]),
            (
                [when("ESSAY", EXIT, &set("A", ONE)), set("B", ONE)],
                &["A", "B"],
            ),
            ([when("A", EXIT, ""), set("B", ONE)], &[]),
            (
                [when("A", &set("B", &read("ESSAY")), ""), set("A", ONE)],
                &["B"],
            ),
        ] {
            let rules = rules.concat();
            assert_eq!(awaiting(&rules, false), expected, "{rules}");
            assert_eq!(awaiting(&rules, true), [""; 0], "{rules}");
        }
    }

    /// qti/item-processing#Mark that an attribute names
    #[test]
    fn an_outcome_awaits_a_score_that_an_attribute_names() {
        const ONE: &str = r#"<qti-base-value base-type="integer">1</qti-base-value>"#;
        const TRUE: &str = r#"<qti-base-value base-type="boolean">true</qti-base-value>"#;
        for expression in [
            format!(r#"<qti-any-n min="ESSAY" max="1">{TRUE}</qti-any-n>"#),
            format!(r#"<qti-any-n min="0" max="ESSAY">{TRUE}</qti-any-n>"#),
            format!(
                r#"<qti-equal tolerance-mode="absolute" tolerance="ESSAY 1">{ONE}{ONE}</qti-equal>"#
            ),
            format!(
                r#"<qti-equal tolerance-mode="relative" tolerance="1 ESSAY">{ONE}{ONE}</qti-equal>"#
            ),
            format!(r#"<qti-equal-rounded figures="ESSAY">{ONE}{ONE}</qti-equal-rounded>"#),
            format!(
                r#"<qti-round-to rounding-mode="decimalPlaces" figures="ESSAY">{ONE}</qti-round-to>"#
            ),
            format!(r#"<qti-index n="ESSAY"><qti-ordered>{ONE}</qti-ordered></qti-index>"#),
            format!(r#"<qti-repeat number-repeats="ESSAY">{ONE}</qti-repeat>"#),
            r#"<qti-random-integer min="ESSAY" max="9"/>"#.to_owned(),
            r#"<qti-random-integer max="ESSAY"/>"#.to_owned(),
            r#"<qti-random-integer max="9" step="ESSAY"/>"#.to_owned(),
            r#"<qti-random-float min="ESSAY" max="9"/>"#.to_owned(),
            r#"<qti-random-float max="ESSAY"/>"#.to_owned(),
        ] {
            let rules = |expression: &str| {
                format!(
                    r#"<qti-response-condition><qti-response-if><qti-is-null>{expression}</qti-is-null><qti-set-outcome-value identifier="A">{ONE}</qti-set-outcome-value></qti-response-if></qti-response-condition>"#
                )
            };
            assert_eq!(awaiting(&rules(&expression), false), ["A"], "{expression}");
            let written = expression.replace("ESSAY", "1");
            assert_eq!(awaiting(&rules(&written), false), [""; 0], "{written}");
        }
    }
}
