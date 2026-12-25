//! Expressions: computations over variables that yield a value. The
//! built-in expressions, those used only in outcome processing, and the
//! operators are kept apart, as the QTI 3.0.1 information model, section
//! 2.11, groups them, and so are the expressions that draw a random number,
//! which that section leaves out.

mod builtin;
mod operator;
mod outcome;
mod random;

pub use builtin::{MathConstant, Variable, VariableReference};
pub use operator::{
    AnyN, BinaryOperator, ContainerOperator, CustomOperator, Equal, EqualRounded, FieldValue,
    Index, Inside, MathFunction, PatternMatch, Repeat, RoundTo, RoundingMode, Statistic,
    StringMatch, Substring, Tolerance, ToleranceMode, ToleranceValue, UnaryOperator,
    VariadicOperator,
};
pub use outcome::{ItemSubset, OutcomeBound, TestVariables};
pub use random::{RandomFloat, RandomInteger};

use crate::diagnostics::Location;
use crate::element::read::{self, Attributes, Children, Read, Reporter};
use crate::element::write::{self, WriteXml, Writer, WrittenAttributes};
use crate::element::{Child, ChildField, ElementType, at_least_one};
use crate::variables::BaseValue;
use crate::xml::Element;

/// The operators whose result is a boolean, which the QTI 3.0.1 XSD leaves
/// out of the operands of `qti-sum` (`NumericLogic1toManyDType`).
const BOOLEAN_EXPRESSIONS: [&str; 20] = [
    "qti-and",
    "qti-any-n",
    "qti-contains",
    "qti-duration-gte",
    "qti-duration-lt",
    "qti-equal",
    "qti-equal-rounded",
    "qti-gt",
    "qti-gte",
    "qti-inside",
    "qti-is-null",
    "qti-lt",
    "qti-lte",
    "qti-match",
    "qti-member",
    "qti-not",
    "qti-or",
    "qti-pattern-match",
    "qti-string-match",
    "qti-substring",
];

/// An expression: a computation over variables that yields a value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expression {
    /// `qti-base-value`: a constant.
    BaseValue(BaseValue),
    /// `qti-variable`: the value of a variable.
    Variable(Variable),
    /// `qti-default`: the default value of a variable.
    Default(VariableReference),
    /// `qti-correct`: the correct response of a response variable.
    Correct(VariableReference),
    /// `qti-map-response`: the values of a response variable mapped through
    /// its mapping.
    MapResponse(VariableReference),
    /// `qti-map-response-point`: the points of a response variable mapped
    /// through its area mapping.
    MapResponsePoint(VariableReference),
    /// `qti-math-constant`: a mathematical constant, as a float.
    MathConstant(MathConstant),
    /// `qti-null`: NULL.
    Null,
    /// `qti-random-integer`: an integer drawn at random.
    RandomInteger(RandomInteger),
    /// `qti-random-float`: a float drawn at random.
    RandomFloat(RandomFloat),
    /// `qti-number-correct`: the number of items whose responses are all
    /// correct.
    NumberCorrect(ItemSubset),
    /// `qti-number-incorrect`: the number of items attempted whose responses
    /// are not all correct.
    NumberIncorrect(ItemSubset),
    /// `qti-number-presented`: the number of items attempted.
    NumberPresented(ItemSubset),
    /// `qti-number-responded`: the number of items attempted with a
    /// response.
    NumberResponded(ItemSubset),
    /// `qti-number-selected`: the number of items selected for the
    /// candidate.
    NumberSelected(ItemSubset),
    /// `qti-outcome-maximum`: the declared normal maxima of an outcome
    /// variable across items.
    OutcomeMaximum(OutcomeBound),
    /// `qti-outcome-minimum`: the declared normal minima of an outcome
    /// variable across items.
    OutcomeMinimum(OutcomeBound),
    /// `qti-test-variables`: the values of one variable across the item
    /// sessions of a test.
    TestVariables(TestVariables),
    /// An operator of one or more operands and no attribute.
    Variadic(VariadicOperator, Vec<Expression>),
    /// `qti-multiple` or `qti-ordered`: a container of the values of any
    /// number of operands.
    Container(ContainerOperator, Vec<Expression>),
    /// An operator of two operands and no attribute, and where it was read
    /// from.
    Binary(BinaryOperator, Box<[Expression; 2]>, Location),
    /// An operator of one operand and no attribute.
    Unary(UnaryOperator, Box<Expression>),
    /// `qti-any-n`: whether a number of its boolean operands within bounds
    /// are true.
    AnyN(AnyN),
    /// `qti-custom-operator`: an operation a vendor defines.
    CustomOperator(CustomOperator),
    /// `qti-equal`: whether two numbers are equal, within a tolerance.
    Equal(Equal),
    /// `qti-equal-rounded`: whether two numbers are equal once rounded.
    EqualRounded(EqualRounded),
    /// `qti-field-value`: one field of a record.
    FieldValue(FieldValue),
    /// `qti-index`: the value at a position of an ordered container.
    Index(Index),
    /// `qti-inside`: whether points are inside an area.
    Inside(Inside),
    /// `qti-math-operator`: a mathematical function of one or more numbers.
    MathOperator(MathFunction, Vec<Expression>),
    /// `qti-pattern-match`: whether a string matches a regular expression.
    PatternMatch(PatternMatch),
    /// `qti-repeat`: its operands' values repeated in an ordered container.
    Repeat(Repeat),
    /// `qti-round-to`: a number rounded to a number of figures.
    RoundTo(RoundTo),
    /// `qti-stats-operator`: a statistic of the numbers of a container.
    StatsOperator(Statistic, Box<Expression>),
    /// `qti-string-match`: whether two strings are the same, or the first
    /// holds the second.
    StringMatch(StringMatch),
    /// `qti-substring`: whether one string is part of another.
    Substring(Substring),
    /// `qti-sum`: the sum of its operands, none of them an operator whose
    /// result is a boolean.
    Sum(Vec<Expression>),
}

impl Expression {
    /// The expressions the expression applies to, in order; none for an
    /// expression that is not an operator.
    ///
    /// ```
    /// use provatia_qti::Identifier;
    /// use provatia_qti::expression::{Expression, Variable};
    ///
    /// let score = Expression::Variable(Variable {
    ///     identifier: Identifier::from_static("SCORE"),
    ///     weight_identifier: None,
    ///     location: Default::default(),
    /// });
    /// let sum = Expression::Sum(vec![score.clone(), Expression::Null]);
    /// assert_eq!(sum.operands(), [score, Expression::Null]);
    /// assert!(Expression::Null.operands().is_empty());
    /// ```
    #[must_use]
    pub fn operands(&self) -> &[Expression] {
        match self {
            Expression::BaseValue(_)
            | Expression::Variable(_)
            | Expression::Default(_)
            | Expression::Correct(_)
            | Expression::MapResponse(_)
            | Expression::MapResponsePoint(_)
            | Expression::MathConstant(_)
            | Expression::Null
            | Expression::RandomInteger(_)
            | Expression::RandomFloat(_)
            | Expression::NumberCorrect(_)
            | Expression::NumberIncorrect(_)
            | Expression::NumberPresented(_)
            | Expression::NumberResponded(_)
            | Expression::NumberSelected(_)
            | Expression::OutcomeMaximum(_)
            | Expression::OutcomeMinimum(_)
            | Expression::TestVariables(_) => &[],
            Expression::Variadic(_, operands)
            | Expression::Container(_, operands)
            | Expression::MathOperator(_, operands)
            | Expression::Sum(operands) => operands,
            Expression::Binary(_, operands, _) => &operands[..],
            Expression::Unary(_, operand) | Expression::StatsOperator(_, operand) => {
                std::slice::from_ref(operand)
            }
            Expression::AnyN(any_n) => &any_n.operands,
            Expression::CustomOperator(custom) => &custom.operands,
            Expression::Equal(equal) => &equal.operands[..],
            Expression::EqualRounded(equal) => &equal.operands[..],
            Expression::FieldValue(field_value) => std::slice::from_ref(&field_value.operand),
            Expression::Index(index) => std::slice::from_ref(&index.operand),
            Expression::Inside(inside) => std::slice::from_ref(&inside.operand),
            Expression::PatternMatch(pattern_match) => std::slice::from_ref(&pattern_match.operand),
            Expression::Repeat(repeat) => &repeat.operands,
            Expression::RoundTo(round_to) => std::slice::from_ref(&round_to.operand),
            Expression::StringMatch(string_match) => &string_match.operands[..],
            Expression::Substring(substring) => &substring.operands[..],
        }
    }

    /// Calls `visit` with the expression and each expression inside it, in
    /// document order, an operator before its operands.
    pub(crate) fn visit<'a>(&'a self, visit: &mut impl FnMut(&'a Expression)) {
        visit(self);
        for operand in self.operands() {
            operand.visit(visit);
        }
    }
}

/// Names, reads, and writes the expressions: those of the table by the
/// type their variant holds, and the others as said here.
macro_rules! expressions {
    ($($variant:ident = $name:literal,)+) => {
        impl Expression {
            /// The name of the expression's element.
            ///
            /// ```
            /// use provatia_qti::expression::{Expression, UnaryOperator};
            ///
            /// let not_null = Expression::Unary(UnaryOperator::Not, Box::new(Expression::Null));
            /// assert_eq!(not_null.name(), "qti-not");
            /// ```
            #[must_use]
            pub fn name(&self) -> &'static str {
                match self {
                    $(Expression::$variant(_) => $name,)+
                    Expression::Null => "qti-null",
                    Expression::Variadic(operator, _) => operator.token(),
                    Expression::Container(operator, _) => operator.token(),
                    Expression::Binary(operator, ..) => operator.token(),
                    Expression::Unary(operator, _) => operator.token(),
                    Expression::MathOperator(..) => "qti-math-operator",
                    Expression::StatsOperator(..) => "qti-stats-operator",
                    Expression::Sum(_) => "qti-sum",
                }
            }
        }

        impl Child for Expression {
            const NAMES: &'static str = "operand";

            fn read_next(
                reporter: &mut Reporter,
                children: &mut Children<'_>,
            ) -> Option<Read<Self>> {
                let element = children.next_element()?;
                let read = read::qti_local(&element.name).and_then(|name| match name {
                    $($name => Some(
                        ElementType::read(reporter, element).map(Expression::$variant),
                    ),)+
                    _ => read_untyped(reporter, element, name),
                });
                Some(read.unwrap_or_else(|| {
                    read::not_allowed(reporter, element, children.parent())
                }))
            }

            fn absence() -> String {
                "needs an expression".to_owned()
            }
        }

        impl WriteXml for Expression {
            fn write(&self, writer: &mut Writer) {
                let (name, none) = (self.name(), WrittenAttributes::new());
                match self {
                    $(Expression::$variant(expression) => expression.write_as(writer, name),)+
                    Expression::Null => writer.empty(name, none),
                    Expression::Variadic(_, operands)
                    | Expression::Container(_, operands)
                    | Expression::Sum(operands) => writer.children(name, none, &[operands]),
                    Expression::Binary(_, operands, _) => writer.children(name, none, &[operands]),
                    Expression::Unary(_, operand) => writer.children(name, none, &[operand]),
                    Expression::MathOperator(function, operands) => {
                        writer.children(name, none.with("name", function), &[operands]);
                    }
                    Expression::StatsOperator(statistic, operand) => {
                        writer.children(name, none.with("name", statistic), &[operand]);
                    }
                }
            }
        }
    };
}

expressions! {
    BaseValue = "qti-base-value",
    Variable = "qti-variable",
    Default = "qti-default",
    Correct = "qti-correct",
    MapResponse = "qti-map-response",
    MapResponsePoint = "qti-map-response-point",
    MathConstant = "qti-math-constant",
    RandomInteger = "qti-random-integer",
    RandomFloat = "qti-random-float",
    NumberCorrect = "qti-number-correct",
    NumberIncorrect = "qti-number-incorrect",
    NumberPresented = "qti-number-presented",
    NumberResponded = "qti-number-responded",
    NumberSelected = "qti-number-selected",
    OutcomeMaximum = "qti-outcome-maximum",
    OutcomeMinimum = "qti-outcome-minimum",
    TestVariables = "qti-test-variables",
    AnyN = "qti-any-n",
    CustomOperator = "qti-custom-operator",
    Equal = "qti-equal",
    EqualRounded = "qti-equal-rounded",
    FieldValue = "qti-field-value",
    Index = "qti-index",
    Inside = "qti-inside",
    PatternMatch = "qti-pattern-match",
    Repeat = "qti-repeat",
    RoundTo = "qti-round-to",
    StringMatch = "qti-string-match",
    Substring = "qti-substring",
}

/// Reads `element`, whose local name is `name`, as an expression whose
/// variant holds no type of its own, if it is one.
fn read_untyped(
    reporter: &mut Reporter,
    element: &Element,
    name: &str,
) -> Option<Read<Expression>> {
    let attributes = &mut Attributes::new(element);
    let read = if let Some(operator) = VariadicOperator::from_token(name) {
        operands(reporter, attributes, at_least_one)
            .map(|operands| Expression::Variadic(operator, operands))
    } else if let Some(operator) = ContainerOperator::from_token(name) {
        operands(reporter, attributes, ChildField::read_from)
            .map(|operands| Expression::Container(operator, operands))
    } else if let Some(operator) = BinaryOperator::from_token(name) {
        operands(reporter, attributes, ChildField::read_from)
            .map(|operands| Expression::Binary(operator, operands, Location::of(element)))
    } else if let Some(operator) = UnaryOperator::from_token(name) {
        operands(reporter, attributes, ChildField::read_from)
            .map(|operand| Expression::Unary(operator, operand))
    } else {
        match name {
            "qti-null" => {
                attributes.finish(reporter);
                read::empty_content(reporter, attributes.element());
                Ok(Expression::Null)
            }
            "qti-math-operator" => {
                let function = attributes.required(reporter, "name");
                let operands = operands(reporter, attributes, at_least_one);
                function.and_then(|function| Ok(Expression::MathOperator(function, operands?)))
            }
            "qti-stats-operator" => {
                let statistic = attributes.required(reporter, "name");
                let operand = operands(reporter, attributes, ChildField::read_from);
                statistic.and_then(|statistic| Ok(Expression::StatsOperator(statistic, operand?)))
            }
            "qti-sum" => {
                let operands: Read<Vec<Numeric>> = operands(reporter, attributes, at_least_one);
                operands.map(|operands| {
                    Expression::Sum(
                        operands
                            .into_iter()
                            .map(|Numeric(operand)| operand)
                            .collect(),
                    )
                })
            }
            _ => return None,
        }
    };
    Some(read)
}

/// Reads the operands of the element whose attributes are read, with
/// `read`, and reports what is left of both.
fn operands<T>(
    reporter: &mut Reporter,
    attributes: &mut Attributes<'_>,
    read: fn(&mut Reporter, &mut Children<'_>) -> Read<T>,
) -> Read<T> {
    attributes.finish(reporter);
    let mut children = Children::new(reporter, attributes.element());
    let operands = read(reporter, &mut children);
    children.finish(reporter);
    operands
}

/// The operand of an operator that takes one.
impl ChildField for Box<Expression> {
    fn read_from(reporter: &mut Reporter, children: &mut Children<'_>) -> Read<Self> {
        let [operand] = exactly(reporter, children)?;
        Ok(Box::new(operand))
    }
}

impl WriteXml for Box<Expression> {
    fn write(&self, writer: &mut Writer) {
        Expression::write(self, writer);
    }
}

/// The operands of an operator that takes two.
impl ChildField for Box<[Expression; 2]> {
    fn read_from(reporter: &mut Reporter, children: &mut Children<'_>) -> Read<Self> {
        exactly(reporter, children).map(Box::new)
    }
}

impl WriteXml for Box<[Expression; 2]> {
    fn write(&self, writer: &mut Writer) {
        write::each(writer, &self[..]);
    }
}

/// Reads `N` operands, and reports it when there are fewer.
fn exactly<const N: usize>(
    reporter: &mut Reporter,
    children: &mut Children<'_>,
) -> Read<[Expression; N]> {
    let operands = std::iter::from_fn(|| Expression::read_next(reporter, children));
    let operands = read::all(operands.take(N).collect())?;
    let count = operands.len();
    operands.try_into().or_else(|_| {
        let needed = if N == 1 {
            "1 operand".to_owned()
        } else {
            format!("{N} operands")
        };
        children.reject_parent(reporter, &format!("needs {needed}; it has {count}"))
    })
}

/// An operand of `qti-sum`, which no operator whose result is a boolean may
/// be.
struct Numeric(Expression);

impl Child for Numeric {
    const NAMES: &'static str = Expression::NAMES;

    fn read_next(reporter: &mut Reporter, children: &mut Children<'_>) -> Option<Read<Self>> {
        if children
            .next_local()
            .is_some_and(|name| BOOLEAN_EXPRESSIONS.contains(&name))
        {
            let element = children.next_element()?;
            return Some(read::not_allowed(reporter, element, children.parent()));
        }
        Expression::read_next(reporter, children).map(|operand| operand.map(Numeric))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AssessmentItem, test_support};

    /// The diagnostics of an item whose response processing asks whether
    /// `expression`, which starts on line 4, is NULL.
    fn diagnostics(expression: &str) -> Vec<String> {
        test_support::diagnostics(
            AssessmentItem::read,
            &format!(
                "<qti-assessment-item xmlns=\"http://www.imsglobal.org/xsd/imsqtiasi_v3p0\" identifier=\"i\" title=\"t\" time-dependent=\"false\"><qti-outcome-declaration identifier=\"EMPTY\" cardinality=\"single\" base-type=\"boolean\"/>\n  <qti-response-processing>\n    <qti-set-outcome-value identifier=\"EMPTY\"><qti-is-null>\n{expression}\n    </qti-is-null></qti-set-outcome-value>\n  </qti-response-processing>\n</qti-assessment-item>"
            ),
        )
    }

    #[test]
    fn operators_need_the_operands_their_types_declare() {
        assert_eq!(
            diagnostics("<qti-gt><qti-null/></qti-gt>"),
            ["4:1: qti-gt needs 2 operands; it has 1"]
        );
        assert_eq!(
            diagnostics("<qti-not><qti-null/><qti-null/></qti-not>"),
            ["4:21: qti-null is not allowed here in qti-not"]
        );
        assert_eq!(
            diagnostics("<qti-round-to rounding-mode=\"decimalPlaces\" figures=\"2\"/>"),
            ["4:1: qti-round-to needs 1 operand; it has 0"]
        );
        assert_eq!(
            diagnostics("<qti-and/>"),
            ["4:1: qti-and needs at least one operand"]
        );
    }

    #[test]
    fn a_container_takes_any_number_of_operands() {
        assert_eq!(
            diagnostics("<qti-multiple/><qti-ordered><qti-null/></qti-ordered>"),
            ["4:16: qti-ordered is not allowed here in qti-is-null"]
        );
    }

    #[test]
    fn a_sum_takes_no_boolean_expression() {
        for name in BOOLEAN_EXPRESSIONS {
            assert_eq!(
                diagnostics(&format!("<qti-sum><{name}/></qti-sum>")),
                [format!("4:10: {name} is not allowed here in qti-sum")]
            );
        }
        assert_eq!(
            diagnostics(
                "<qti-sum><qti-base-value base-type=\"integer\">1</qti-base-value><qti-not><qti-null/></qti-not></qti-sum>"
            ),
            ["4:64: qti-not is not allowed here in qti-sum"]
        );
    }

    #[test]
    fn a_string_base_value_keeps_its_whitespace() {
        let item = AssessmentItem::read("<qti-assessment-item xmlns=\"http://www.imsglobal.org/xsd/imsqtiasi_v3p0\" identifier=\"i\" title=\"t\" time-dependent=\"false\"><qti-outcome-declaration identifier=\"NAME\" cardinality=\"single\" base-type=\"string\"/><qti-response-processing><qti-set-outcome-value identifier=\"NAME\"><qti-base-value base-type=\"string\">a\tb\n</qti-base-value></qti-set-outcome-value></qti-response-processing></qti-assessment-item>")
            .expect("the item reads");
        let processing = item.response_processing.expect("the item has rules");
        let [crate::ResponseRule::SetOutcomeValue(set)] = &processing.rules[..] else {
            panic!("the item has one rule")
        };
        let Expression::BaseValue(BaseValue::String(value)) = &set.expression else {
            panic!("the rule sets a string")
        };
        assert_eq!(value.value(), "a\tb\n");
    }

    #[test]
    fn attributes_are_read_in_their_lexical_spaces() {
        assert_eq!(
            diagnostics("<qti-any-n min=\"x y\" max=\"2\"><qti-null/></qti-any-n>"),
            [
                "4:12: attribute min of qti-any-n is \"x y\"; expected an integer, or the identifier of a variable"
            ]
        );
        assert_eq!(
            diagnostics("<qti-index n=\"2147483648\"><qti-null/></qti-index>"),
            [
                "4:12: attribute n of qti-index is \"2147483648\"; expected an integer, or an identifier"
            ]
        );
        assert_eq!(
            diagnostics("<qti-inside shape=\"square\" coords=\"1,2\"><qti-null/></qti-inside>"),
            [
                "4:13: attribute shape of qti-inside is \"square\"; expected one of circle, default, ellipse, poly, or rect",
                "4:28: attribute coords of qti-inside is \"1,2\"; expected 3, 4, or an even number of at least 6 comma-separated lengths, each digits of at most 2147483647 with an optional %",
            ]
        );
        assert_eq!(
            diagnostics("<qti-base-value base-type=\"integer\">1.5</qti-base-value>"),
            ["4:1: qti-base-value of base type integer is \"1.5\"; expected an integer"]
        );
    }

    #[test]
    fn a_tolerance_may_be_a_list_of_no_values_as_its_list_type_admits() {
        let equal = |attributes: &str| {
            format!(
                "<qti-equal {attributes}><qti-base-value base-type=\"float\">1</qti-base-value><qti-base-value base-type=\"float\">1</qti-base-value></qti-equal>"
            )
        };
        let item = |expression: String| {
            format!(
                "<qti-assessment-item xmlns=\"http://www.imsglobal.org/xsd/imsqtiasi_v3p0\" identifier=\"i\" title=\"t\" time-dependent=\"false\"><qti-outcome-declaration identifier=\"PASSED\" cardinality=\"single\" base-type=\"boolean\"/>\n<qti-response-processing><qti-set-outcome-value identifier=\"PASSED\">{expression}</qti-set-outcome-value></qti-response-processing></qti-assessment-item>"
            )
        };
        AssessmentItem::read(&item(equal("tolerance=\" \"")))
            .expect("an exact comparison ignores its tolerance");
        assert_eq!(
            test_support::diagnostics(
                AssessmentItem::read,
                &item(equal("tolerance-mode=\"absolute\" tolerance=\"\""))
            ),
            ["2:69: qti-equal in the absolute mode needs a tolerance of one or two values"]
        );
    }

    /// The test of interpretation INT-086 of the conformance suite.
    #[test]
    fn an_integer_beyond_64_bits_is_rejected_where_it_is_written() {
        assert_eq!(
            diagnostics(
                "<qti-random-integer min=\"-9223372036854775808\" max=\"9223372036854775808\"/>"
            ),
            [
                "4:48: attribute max of qti-random-integer is \"9223372036854775808\"; expected an integer, or the identifier of a variable"
            ]
        );
    }

    #[test]
    fn an_element_that_is_no_expression_is_not_allowed() {
        assert_eq!(
            diagnostics("<qti-exit-response/>"),
            ["4:1: qti-exit-response is not allowed here in qti-is-null"]
        );
    }
}
