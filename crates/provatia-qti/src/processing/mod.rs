//! Processing: the rules by which an item's template variables are given
//! their values, its responses become outcomes, and a test's outcomes are
//! computed, and what the kinds of rules share.

mod outcome;
mod response;
mod template;

pub use outcome::{OutcomeProcessing, OutcomeRule};
pub use response::{ResponseProcessing, ResponseRule, StandardTemplate};
pub use template::{TemplateProcessing, TemplateRule};

use std::iter;

use crate::diagnostics::Location;
use crate::expression::Expression;
use crate::read::{self, Attributes, Children, Read, Reporter};
use crate::simple_types::Identifier;
use crate::write::{self, WriteXml, Writer, WrittenAttributes};
use crate::xml::Element;

/// A condition of one kind of processing: the rules of the first branch
/// whose expression is true run, or else those of the `else` branch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Condition<R> {
    /// The `if` branch.
    pub if_branch: Branch<R>,
    /// The `else-if` branches, in order.
    pub else_if_branches: Vec<Branch<R>>,
    /// The rules of the `else` branch, when it is present.
    pub else_branch: Option<Vec<R>>,
}

impl<R: Rule> WriteXml for Condition<R> {
    fn write(&self, writer: &mut Writer) {
        let [name, if_name, else_if_name, else_name] = R::CONDITION;
        writer.elements(name, WrittenAttributes::new(), |writer| {
            write_branch(writer, &self.if_branch, if_name);
            for branch in &self.else_if_branches {
                write_branch(writer, branch, else_if_name);
            }
            if let Some(rules) = &self.else_branch {
                writer.elements(else_name, WrittenAttributes::new(), |writer| {
                    write::each(writer, rules);
                });
            }
        });
    }
}

/// A branch of a [`Condition`]: its rules run when its expression is true.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Branch<R> {
    /// The expression, whose value is a single boolean.
    pub expression: Expression,
    /// The rules, in the order they run.
    pub rules: Vec<R>,
}

/// A rule that gives a variable, or its correct response or default value,
/// a value from an expression: `qti-set-outcome-value`,
/// `qti-set-template-value`, `qti-set-correct-response`, or
/// `qti-set-default-value` (the binding's `SetValueDType`), which give it the
/// expression's value, or `qti-lookup-outcome-value`, which gives it the
/// value its lookup table holds for the expression's value. The binding's
/// `LookupOutcomeValueDType` has the attributes and content of
/// `SetValueDType`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetValue {
    /// The variable set; for `qti-lookup-outcome-value`, an outcome variable
    /// whose declaration has a lookup table.
    pub identifier: Identifier,
    /// The expression whose value gives the variable its value.
    pub expression: Expression,
    /// Where the rule was read from.
    pub location: Location,
}

impl SetValue {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let (identifier, expression) = read_identified_expression(reporter, element)?;
        Ok(Self {
            identifier,
            expression,
            location: Location::of(element),
        })
    }

    /// Writes the rule as `element`.
    fn write_as(&self, writer: &mut Writer, element: SetElement) {
        let attributes = WrittenAttributes::new().with("identifier", &self.identifier);
        writer.elements(element.token(), attributes, |writer| {
            self.expression.write(writer);
        });
    }
}

crate::enumeration! {
    /// The element a [`SetValue`] is written as, whose token is its name.
    pub(crate) SetElement {
        /// Sets an outcome variable.
        OutcomeValue = "qti-set-outcome-value",
        /// Sets an outcome variable through its lookup table.
        LookupOutcomeValue = "qti-lookup-outcome-value",
        /// Sets a template variable.
        TemplateValue = "qti-set-template-value",
        /// Sets the correct response of a response variable.
        CorrectResponse = "qti-set-correct-response",
        /// Sets the default value of a response or an outcome variable.
        DefaultValue = "qti-set-default-value",
    }
}

/// Defines the rules of response or outcome processing, which differ only in
/// the names of their condition, fragment, and exit: the enum `$name`, its
/// reading, its writing, and what its rules set and hold.
macro_rules! processing_rules {
    (
        $(#[$meta:meta])*
        $name:ident {
            $condition:ident = [
                $condition_name:literal,
                $if_name:literal,
                $else_if_name:literal,
                $else_name:literal
            ],
            $fragment:ident = $fragment_name:literal,
            $(#[$exit_meta:meta])*
            $exit:ident = $exit_name:literal,
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub enum $name {
            #[doc = concat!(
                "`", $condition_name,
                "`: the rules of the first branch whose expression is true."
            )]
            $condition(Condition<$name>),
            #[doc = concat!(
                "`", $fragment_name,
                "`: rules grouped so that they can be managed as a separate resource."
            )]
            $fragment(Vec<$name>),
            /// `qti-set-outcome-value`: gives an outcome variable the value
            /// of an expression.
            SetOutcomeValue(SetValue),
            $(#[$exit_meta])*
            $exit,
            /// `qti-lookup-outcome-value`: gives an outcome variable the
            /// value its lookup table holds for the value of an expression.
            LookupOutcomeValue(SetValue),
            /// An `xi:include`, which the model does not resolve.
            Include(Box<Include<$name>>),
        }

        impl Rule for $name {
            const CONDITION: [&'static str; 4] =
                [$condition_name, $if_name, $else_if_name, $else_name];

            fn read(reporter: &mut Reporter, element: &Element, parent: &Element) -> Read<Self> {
                if is_include(&element.name) {
                    let read = |reporter: &mut Reporter, child: &Element, fallback: &Element| {
                        read::qti_local(&child.name)
                            .is_some()
                            .then(|| Self::read(reporter, child, fallback))
                    };
                    return Include::read(reporter, element, &read)
                        .map(|include| $name::Include(Box::new(include)));
                }
                match read::qti_local(&element.name) {
                    Some($condition_name) => {
                        read_condition(reporter, element).map($name::$condition)
                    }
                    Some($fragment_name) => {
                        Attributes::new(element).finish(reporter);
                        read_rules(reporter, element).map($name::$fragment)
                    }
                    Some("qti-set-outcome-value") => {
                        SetValue::read(reporter, element).map($name::SetOutcomeValue)
                    }
                    Some($exit_name) => {
                        Attributes::new(element).finish(reporter);
                        Children::new(reporter, element).finish(reporter);
                        Ok($name::$exit)
                    }
                    Some("qti-lookup-outcome-value") => {
                        SetValue::read(reporter, element).map($name::LookupOutcomeValue)
                    }
                    _ => read::not_allowed(reporter, element, parent),
                }
            }

            fn set(&self) -> Option<(SetElement, &SetValue)> {
                match self {
                    $name::SetOutcomeValue(set) => Some((SetElement::OutcomeValue, set)),
                    $name::LookupOutcomeValue(set) => Some((SetElement::LookupOutcomeValue, set)),
                    $name::$condition(_) | $name::$fragment(_) | $name::$exit | $name::Include(_) => {
                        None
                    }
                }
            }

            fn held(&self) -> Vec<&Self> {
                match self {
                    $name::$condition(condition) => branch_rules(condition).collect(),
                    $name::$fragment(rules) => rules.iter().collect(),
                    $name::Include(include) => include.fallback_contents().collect(),
                    $name::SetOutcomeValue(_) | $name::$exit | $name::LookupOutcomeValue(_) => {
                        Vec::new()
                    }
                }
            }

            fn expressions(&self) -> Vec<&Expression> {
                match self {
                    $name::$condition(condition) => branch_expressions(condition).collect(),
                    _ => self.set().map(|(_, set)| &set.expression).into_iter().collect(),
                }
            }
        }

        impl WriteXml for $name {
            fn write(&self, writer: &mut Writer) {
                match self {
                    $name::$condition(condition) => condition.write(writer),
                    $name::$fragment(rules) => {
                        writer.elements($fragment_name, WrittenAttributes::new(), |writer| {
                            write::each(writer, rules);
                        });
                    }
                    $name::SetOutcomeValue(set) => set.write_as(writer, SetElement::OutcomeValue),
                    $name::$exit => writer.empty($exit_name, WrittenAttributes::new()),
                    $name::LookupOutcomeValue(lookup) => {
                        lookup.write_as(writer, SetElement::LookupOutcomeValue);
                    }
                    $name::Include(include) => include.write(writer),
                }
            }
        }
    };
}

pub(crate) use processing_rules;

/// A rule of one kind of processing, which conditions nest.
pub(crate) trait Rule: WriteXml + Sized {
    /// The names of a condition over these rules and of its `if`, `else-if`,
    /// and `else` branches.
    const CONDITION: [&'static str; 4];

    /// Reads the rule `element`, a child of `parent` where a rule is
    /// expected.
    fn read(reporter: &mut Reporter, element: &Element, parent: &Element) -> Read<Self>;

    /// What the rule sets, with the element it is written as, if it sets a
    /// variable.
    fn set(&self) -> Option<(SetElement, &SetValue)>;

    /// The rules this rule holds, in document order: those of a condition's
    /// branches, of a fragment, and of an inclusion's fallback, the rules
    /// they hold left out.
    fn held(&self) -> Vec<&Self>;

    /// The expressions of this rule, in document order: those of a
    /// condition's branches, or the one a rule evaluates, those of the rules
    /// it holds left out.
    fn expressions(&self) -> Vec<&Expression>;
}

/// Reads a condition over the rules `R`.
fn read_condition<R: Rule>(reporter: &mut Reporter, element: &Element) -> Read<Condition<R>> {
    let [_, if_name, else_if_name, else_name] = R::CONDITION;
    Attributes::new(element).finish(reporter);
    let mut children = Children::new(reporter, element);
    let if_branch = children.required(reporter, if_name, read_branch);
    let else_if_branches = children.each(reporter, else_if_name, read_branch);
    let else_branch = children.optional(else_name).map(|child| {
        Attributes::new(child).finish(reporter);
        read_rules(reporter, child)
    });
    children.finish(reporter);
    Ok(Condition {
        if_branch: if_branch?,
        else_if_branches: else_if_branches?,
        else_branch: else_branch.transpose()?,
    })
}

/// Reads a branch of a condition over the rules `R`.
fn read_branch<R: Rule>(reporter: &mut Reporter, element: &Element) -> Read<Branch<R>> {
    Attributes::new(element).finish(reporter);
    let mut children = Children::new(reporter, element);
    let expression = children
        .next_element()
        .map(|child| Expression::read(reporter, child, element));
    let rules = remaining_rules(reporter, &mut children, element);
    children.finish(reporter);
    let Some(expression) = expression else {
        return reporter.reject(
            element.position,
            format!("{} needs an expression", element.qualified),
        );
    };
    Ok(Branch {
        expression: expression?,
        rules: rules?,
    })
}

/// Writes `branch` as the element `name`.
fn write_branch<R: WriteXml>(writer: &mut Writer, branch: &Branch<R>, name: &str) {
    writer.elements(name, WrittenAttributes::new(), |writer| {
        branch.expression.write(writer);
        write::each(writer, &branch.rules);
    });
}

/// Reads each child of `element` as a rule.
fn read_rules<R: Rule>(reporter: &mut Reporter, element: &Element) -> Read<Vec<R>> {
    let mut children = Children::new(reporter, element);
    let rules = remaining_rules(reporter, &mut children, element);
    children.finish(reporter);
    rules
}

/// Reads as a rule each child of `parent` that `children` still holds.
fn remaining_rules<R: Rule>(
    reporter: &mut Reporter,
    children: &mut Children<'_>,
    parent: &Element,
) -> Read<Vec<R>> {
    let mut rules = Vec::new();
    while let Some(child) = children.next_element() {
        rules.push(R::read(reporter, child, parent));
    }
    read::all(rules)
}

/// Reads a rule made of the variable it sets and one expression.
fn read_identified_expression(
    reporter: &mut Reporter,
    element: &Element,
) -> Read<(Identifier, Expression)> {
    let mut attributes = Attributes::new(element);
    let identifier = attributes.required(reporter, "identifier");
    attributes.finish(reporter);
    let expression = Expression::read_content_of(reporter, element);
    Ok((identifier?, expression?))
}

/// Calls `visit` with each of `rules`, each followed by the rules it holds,
/// at any depth.
pub(crate) fn each_rule<'r, R: Rule + 'r>(
    rules: impl IntoIterator<Item = &'r R>,
    visit: &mut impl FnMut(&'r R),
) {
    for rule in rules {
        visit(rule);
        each_rule(rule.held(), visit);
    }
}

/// The rules of the branches of `condition`, in document order.
fn branch_rules<R>(condition: &Condition<R>) -> impl Iterator<Item = &R> {
    iter::once(&condition.if_branch)
        .chain(&condition.else_if_branches)
        .flat_map(|branch| &branch.rules)
        .chain(condition.else_branch.iter().flatten())
}

/// The expressions of the branches of `condition` that have one, in
/// document order.
fn branch_expressions<R>(condition: &Condition<R>) -> impl Iterator<Item = &Expression> {
    iter::once(&condition.if_branch)
        .chain(&condition.else_if_branches)
        .map(|branch| &branch.expression)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AssessmentItem, test_support};

    const NULL: &str = "<qti-null/>";

    /// An item that declares `SCORE`, and `GRADE` with a lookup table, and
    /// whose response processing holds `rules`, which start on line 3.
    fn item(rules: &str) -> String {
        format!(
            "<qti-assessment-item xmlns=\"http://www.imsglobal.org/xsd/imsqtiasi_v3p0\" identifier=\"i\" title=\"t\" time-dependent=\"false\"><qti-outcome-declaration identifier=\"SCORE\" cardinality=\"single\" base-type=\"float\"/><qti-outcome-declaration identifier=\"GRADE\" cardinality=\"single\" base-type=\"string\"><qti-interpolation-table><qti-interpolation-table-entry source-value=\"0.5\" target-value=\"pass\"/></qti-interpolation-table></qti-outcome-declaration>\n  <qti-response-processing>\n{rules}\n  </qti-response-processing>\n</qti-assessment-item>"
        )
    }

    fn diagnostics(rules: &str) -> Vec<String> {
        test_support::diagnostics(AssessmentItem::read, &item(rules))
    }

    #[test]
    fn every_kind_of_response_rule_reads_in_order() {
        let set =
            format!("<qti-set-outcome-value identifier=\"SCORE\">{NULL}</qti-set-outcome-value>");
        let rules = format!(
            "<qti-response-condition><qti-response-if>{NULL}{set}</qti-response-if><qti-response-else-if>{NULL}</qti-response-else-if><qti-response-else/></qti-response-condition>\n<qti-response-processing-fragment><qti-exit-response/></qti-response-processing-fragment>\n<qti-lookup-outcome-value identifier=\"GRADE\">{NULL}</qti-lookup-outcome-value>"
        );
        let processing = AssessmentItem::read(&item(&rules))
            .expect("the item reads")
            .response_processing
            .expect("the item has response processing");
        let [
            ResponseRule::ResponseCondition(condition),
            ResponseRule::ResponseProcessingFragment(fragment),
            ResponseRule::LookupOutcomeValue(lookup),
        ] = &processing.rules[..]
        else {
            panic!("the rules read as written: {:?}", processing.rules)
        };
        assert!(matches!(
            &condition.if_branch.rules[..],
            [ResponseRule::SetOutcomeValue(set)] if set.identifier.as_str() == "SCORE"
        ));
        assert_eq!(condition.else_if_branches.len(), 1);
        assert_eq!(
            condition.else_if_branches[0].rules,
            Vec::<ResponseRule>::new()
        );
        assert_eq!(condition.else_branch, Some(Vec::new()));
        assert_eq!(fragment, &[ResponseRule::ExitResponse]);
        assert_eq!(
            (lookup.identifier.as_str(), &lookup.expression),
            ("GRADE", &Expression::Null)
        );
    }

    #[test]
    fn a_condition_needs_its_if_branch_first() {
        assert_eq!(
            diagnostics(&format!(
                "<qti-response-condition><qti-response-else/><qti-response-if>{NULL}</qti-response-if></qti-response-condition>"
            )),
            [
                "3:1: qti-response-condition lacks the required element qti-response-if",
                "3:45: qti-response-if is not allowed here in qti-response-condition",
            ]
        );
    }

    #[test]
    fn a_branch_needs_an_expression_before_its_rules() {
        assert_eq!(
            diagnostics("<qti-response-condition><qti-response-if/></qti-response-condition>"),
            ["3:25: qti-response-if needs an expression"]
        );
        assert_eq!(
            diagnostics(
                "<qti-response-condition><qti-response-if><qti-exit-response/></qti-response-if></qti-response-condition>"
            ),
            ["3:42: qti-exit-response is not allowed here in qti-response-if"]
        );
    }

    #[test]
    fn a_rule_of_another_kind_of_processing_is_not_allowed() {
        assert_eq!(
            diagnostics("<qti-exit-test/>"),
            ["3:1: qti-exit-test is not allowed here in qti-response-processing"]
        );
    }

    #[test]
    fn a_rule_that_sets_a_variable_needs_one_expression() {
        assert_eq!(
            diagnostics(&format!(
                "<qti-lookup-outcome-value identifier=\"GRADE\"/>\n<qti-set-outcome-value identifier=\"SCORE\">{NULL}{NULL}</qti-set-outcome-value>"
            )),
            [
                "3:1: qti-lookup-outcome-value needs an expression",
                "4:54: qti-null is not allowed here in qti-set-outcome-value",
            ]
        );
    }
}
