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

use crate::read::{self, Attributes, Children, Read, Reporter};
use crate::variables::{BaseValue, Whitespace};
use crate::write::{self, WriteXml, Writer, WrittenAttributes};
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
    /// An operator of two operands and no attribute.
    Binary(BinaryOperator, Box<[Expression; 2]>),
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
            Expression::Binary(_, operands) => &operands[..],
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
            Expression::BaseValue(_) => "qti-base-value",
            Expression::Variable(_) => "qti-variable",
            Expression::Default(_) => "qti-default",
            Expression::Correct(_) => "qti-correct",
            Expression::MapResponse(_) => "qti-map-response",
            Expression::MapResponsePoint(_) => "qti-map-response-point",
            Expression::MathConstant(_) => "qti-math-constant",
            Expression::Null => "qti-null",
            Expression::RandomInteger(_) => "qti-random-integer",
            Expression::RandomFloat(_) => "qti-random-float",
            Expression::NumberCorrect(_) => "qti-number-correct",
            Expression::NumberIncorrect(_) => "qti-number-incorrect",
            Expression::NumberPresented(_) => "qti-number-presented",
            Expression::NumberResponded(_) => "qti-number-responded",
            Expression::NumberSelected(_) => "qti-number-selected",
            Expression::OutcomeMaximum(_) => "qti-outcome-maximum",
            Expression::OutcomeMinimum(_) => "qti-outcome-minimum",
            Expression::TestVariables(_) => "qti-test-variables",
            Expression::Variadic(operator, _) => operator.token(),
            Expression::Container(operator, _) => operator.token(),
            Expression::Binary(operator, _) => operator.token(),
            Expression::Unary(operator, _) => operator.token(),
            Expression::AnyN(_) => "qti-any-n",
            Expression::CustomOperator(_) => "qti-custom-operator",
            Expression::Equal(_) => "qti-equal",
            Expression::EqualRounded(_) => "qti-equal-rounded",
            Expression::FieldValue(_) => "qti-field-value",
            Expression::Index(_) => "qti-index",
            Expression::Inside(_) => "qti-inside",
            Expression::MathOperator(..) => "qti-math-operator",
            Expression::PatternMatch(_) => "qti-pattern-match",
            Expression::Repeat(_) => "qti-repeat",
            Expression::RoundTo(_) => "qti-round-to",
            Expression::StatsOperator(..) => "qti-stats-operator",
            Expression::StringMatch(_) => "qti-string-match",
            Expression::Substring(_) => "qti-substring",
            Expression::Sum(_) => "qti-sum",
        }
    }

    /// Reads the expression `element`, a child of `parent` where an
    /// expression is expected.
    pub(crate) fn read(reporter: &mut Reporter, element: &Element, parent: &Element) -> Read<Self> {
        let Some(local) = read::qti_local(&element.name) else {
            return read::not_allowed(reporter, element, parent);
        };
        if let Some(expression) = read_operator_of_no_attribute(reporter, element, local) {
            return expression;
        }
        match local {
            "qti-base-value" => read_base_value(reporter, element),
            "qti-variable" => Variable::read(reporter, element).map(Expression::Variable),
            "qti-default" => VariableReference::read(reporter, element).map(Expression::Default),
            "qti-correct" => VariableReference::read(reporter, element).map(Expression::Correct),
            "qti-map-response" => {
                VariableReference::read(reporter, element).map(Expression::MapResponse)
            }
            "qti-map-response-point" => {
                VariableReference::read(reporter, element).map(Expression::MapResponsePoint)
            }
            "qti-math-constant" => {
                builtin::read_math_constant(reporter, element).map(Expression::MathConstant)
            }
            "qti-null" => {
                Attributes::new(element).finish(reporter);
                Children::new(reporter, element).finish(reporter);
                Ok(Expression::Null)
            }
            "qti-random-integer" => {
                RandomInteger::read(reporter, element).map(Expression::RandomInteger)
            }
            "qti-random-float" => RandomFloat::read(reporter, element).map(Expression::RandomFloat),
            "qti-number-correct" => {
                ItemSubset::read(reporter, element).map(Expression::NumberCorrect)
            }
            "qti-number-incorrect" => {
                ItemSubset::read(reporter, element).map(Expression::NumberIncorrect)
            }
            "qti-number-presented" => {
                ItemSubset::read(reporter, element).map(Expression::NumberPresented)
            }
            "qti-number-responded" => {
                ItemSubset::read(reporter, element).map(Expression::NumberResponded)
            }
            "qti-number-selected" => {
                ItemSubset::read(reporter, element).map(Expression::NumberSelected)
            }
            "qti-outcome-maximum" => {
                OutcomeBound::read(reporter, element).map(Expression::OutcomeMaximum)
            }
            "qti-outcome-minimum" => {
                OutcomeBound::read(reporter, element).map(Expression::OutcomeMinimum)
            }
            "qti-test-variables" => {
                TestVariables::read(reporter, element).map(Expression::TestVariables)
            }
            "qti-custom-operator" => {
                CustomOperator::read(reporter, element).map(Expression::CustomOperator)
            }
            "qti-any-n" => AnyN::read(reporter, element).map(Expression::AnyN),
            "qti-equal" => Equal::read(reporter, element).map(Expression::Equal),
            "qti-equal-rounded" => {
                EqualRounded::read(reporter, element).map(Expression::EqualRounded)
            }
            "qti-field-value" => FieldValue::read(reporter, element).map(Expression::FieldValue),
            "qti-index" => Index::read(reporter, element).map(Expression::Index),
            "qti-inside" => Inside::read(reporter, element).map(Expression::Inside),
            "qti-math-operator" => {
                let (function, operands) = operator::read_math_operator(reporter, element)?;
                Ok(Expression::MathOperator(function, operands))
            }
            "qti-pattern-match" => {
                PatternMatch::read(reporter, element).map(Expression::PatternMatch)
            }
            "qti-repeat" => Repeat::read(reporter, element).map(Expression::Repeat),
            "qti-round-to" => RoundTo::read(reporter, element).map(Expression::RoundTo),
            "qti-stats-operator" => {
                let (statistic, operand) = operator::read_stats_operator(reporter, element)?;
                Ok(Expression::StatsOperator(statistic, operand))
            }
            "qti-string-match" => StringMatch::read(reporter, element).map(Expression::StringMatch),
            "qti-substring" => Substring::read(reporter, element).map(Expression::Substring),
            "qti-sum" => {
                Attributes::new(element).finish(reporter);
                let operands = read_operands(reporter, element, usize::MAX, read_numeric)?;
                non_empty(reporter, element, operands).map(Expression::Sum)
            }
            _ => read::not_allowed(reporter, element, parent),
        }
    }

    /// Reads the content of `parent`, an element whose content is one
    /// expression, such as `qti-set-outcome-value` or `qti-pre-condition`.
    pub(crate) fn read_content_of(reporter: &mut Reporter, parent: &Element) -> Read<Self> {
        let mut children = Children::new(reporter, parent);
        let expression = children
            .next_element()
            .map(|child| Expression::read(reporter, child, parent));
        children.finish(reporter);
        expression.unwrap_or_else(|| {
            reporter.reject(
                parent.position,
                format!("{} needs an expression", parent.qualified),
            )
        })
    }

    /// The attributes of the expression's element as written.
    fn attributes(&self) -> WrittenAttributes<'_> {
        match self {
            Expression::BaseValue(value) => {
                WrittenAttributes::new().with("base-type", &value.base_type())
            }
            Expression::Variable(variable) => variable.attributes(),
            Expression::Default(variable)
            | Expression::Correct(variable)
            | Expression::MapResponse(variable)
            | Expression::MapResponsePoint(variable) => variable.attributes(),
            Expression::MathConstant(constant) => WrittenAttributes::new().with("name", constant),
            Expression::Null
            | Expression::Variadic(..)
            | Expression::Container(..)
            | Expression::Binary(..)
            | Expression::Unary(..)
            | Expression::Sum(_) => WrittenAttributes::new(),
            Expression::RandomInteger(random) => random.attributes(),
            Expression::RandomFloat(random) => random.attributes(),
            Expression::NumberCorrect(subset)
            | Expression::NumberIncorrect(subset)
            | Expression::NumberPresented(subset)
            | Expression::NumberResponded(subset)
            | Expression::NumberSelected(subset) => subset.attributes(),
            Expression::OutcomeMaximum(bound) | Expression::OutcomeMinimum(bound) => {
                bound.attributes()
            }
            Expression::TestVariables(variables) => variables.attributes(),
            Expression::CustomOperator(custom) => custom.attributes(),
            Expression::AnyN(any_n) => any_n.attributes(),
            Expression::Equal(equal) => equal.attributes(),
            Expression::EqualRounded(equal) => equal.attributes(),
            Expression::FieldValue(field_value) => field_value.attributes(),
            Expression::Index(index) => index.attributes(),
            Expression::Inside(inside) => inside.attributes(),
            Expression::MathOperator(function, _) => {
                WrittenAttributes::new().with("name", function)
            }
            Expression::PatternMatch(pattern_match) => pattern_match.attributes(),
            Expression::Repeat(repeat) => repeat.attributes(),
            Expression::RoundTo(round_to) => round_to.attributes(),
            Expression::StatsOperator(statistic, _) => {
                WrittenAttributes::new().with("name", statistic)
            }
            Expression::StringMatch(string_match) => string_match.attributes(),
            Expression::Substring(substring) => substring.attributes(),
        }
    }
}

impl WriteXml for Expression {
    fn write(&self, writer: &mut Writer) {
        let (name, attributes) = (self.name(), self.attributes());
        if let Expression::BaseValue(value) = self {
            writer.text_element(name, attributes, value.text());
        } else {
            writer.elements(name, attributes, |writer| {
                write::each(writer, self.operands());
                if let Expression::CustomOperator(custom) = self {
                    write::each(writer, &custom.content);
                }
            });
        }
    }
}

/// Reads `element`, whose local name is `local`, when it is an operator of
/// no attribute: of one, two, one or more, or any number of operands.
fn read_operator_of_no_attribute(
    reporter: &mut Reporter,
    element: &Element,
    local: &str,
) -> Option<Read<Expression>> {
    let read = if let Some(operator) = VariadicOperator::from_token(local) {
        Attributes::new(element).finish(reporter);
        at_least_one(reporter, element).map(|operands| Expression::Variadic(operator, operands))
    } else if let Some(operator) = ContainerOperator::from_token(local) {
        Attributes::new(element).finish(reporter);
        any_number(reporter, element).map(|operands| Expression::Container(operator, operands))
    } else if let Some(operator) = BinaryOperator::from_token(local) {
        Attributes::new(element).finish(reporter);
        exactly(reporter, element).map(|operands| Expression::Binary(operator, Box::new(operands)))
    } else {
        let operator = UnaryOperator::from_token(local)?;
        Attributes::new(element).finish(reporter);
        operand(reporter, element).map(|operand| Expression::Unary(operator, operand))
    };
    Some(read)
}

/// Reads the operands of `element`: each of its children, at least one.
fn at_least_one(reporter: &mut Reporter, element: &Element) -> Read<Vec<Expression>> {
    let operands = any_number(reporter, element)?;
    non_empty(reporter, element, operands)
}

/// Reads the operands of `element`: each of its children.
fn any_number(reporter: &mut Reporter, element: &Element) -> Read<Vec<Expression>> {
    read_operands(reporter, element, usize::MAX, Expression::read)
}

/// Reads the `N` operands of `element`, reporting each child beyond them.
fn exactly<const N: usize>(reporter: &mut Reporter, element: &Element) -> Read<[Expression; N]> {
    let operands = read_operands(reporter, element, N, Expression::read)?;
    let count = operands.len();
    operands.try_into().or_else(|_| {
        let needed = if N == 1 {
            "1 operand".to_owned()
        } else {
            format!("{N} operands")
        };
        reporter.reject(
            element.position,
            format!("{} needs {needed}; it has {count}", element.qualified),
        )
    })
}

/// Reads the one operand of `element`, reporting each child beyond it.
fn operand(reporter: &mut Reporter, element: &Element) -> Read<Box<Expression>> {
    let [operand] = exactly(reporter, element)?;
    Ok(Box::new(operand))
}

/// Reads the children of `element` with `read`, at most `most` of them; any
/// further child is reported as not allowed.
fn read_operands(
    reporter: &mut Reporter,
    element: &Element,
    most: usize,
    read: fn(&mut Reporter, &Element, &Element) -> Read<Expression>,
) -> Read<Vec<Expression>> {
    let mut children = Children::new(reporter, element);
    let mut operands = Vec::new();
    while operands.len() < most
        && let Some(child) = children.next_element()
    {
        operands.push(read(reporter, child, element));
    }
    children.finish(reporter);
    read::all(operands)
}

/// `operands`, the operands read of `element`, unless there are none.
fn non_empty(
    reporter: &mut Reporter,
    element: &Element,
    operands: Vec<Expression>,
) -> Read<Vec<Expression>> {
    if operands.is_empty() {
        return reporter.reject(
            element.position,
            format!("{} needs at least one operand", element.qualified),
        );
    }
    Ok(operands)
}

/// Reads an operand of `qti-sum`, which no operator whose result is a
/// boolean may be.
fn read_numeric(reporter: &mut Reporter, element: &Element, parent: &Element) -> Read<Expression> {
    match read::qti_local(&element.name) {
        Some(local) if BOOLEAN_EXPRESSIONS.contains(&local) => {
            read::not_allowed(reporter, element, parent)
        }
        _ => Expression::read(reporter, element, parent),
    }
}

/// Reads a `qti-base-value`: a value of the base type it states, whose text
/// is an `xs:string` and is kept as written.
fn read_base_value(reporter: &mut Reporter, element: &Element) -> Read<Expression> {
    let mut attributes = Attributes::new(element);
    let base_type = attributes.required(reporter, "base-type");
    attributes.finish(reporter);
    let text = read::text_content(reporter, element);
    BaseValue::read(reporter, element, base_type?, &text, Whitespace::Preserve)
        .map(Expression::BaseValue)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AssessmentItem, test_support};

    /// The diagnostics of an item whose response processing sets `SCORE` to
    /// `expression`, which starts on line 4.
    fn diagnostics(expression: &str) -> Vec<String> {
        test_support::diagnostics(
            AssessmentItem::read,
            &format!(
                "<qti-assessment-item xmlns=\"http://www.imsglobal.org/xsd/imsqtiasi_v3p0\" identifier=\"i\" title=\"t\" time-dependent=\"false\"><qti-outcome-declaration identifier=\"SCORE\" cardinality=\"single\" base-type=\"float\"/>\n  <qti-response-processing>\n    <qti-set-outcome-value identifier=\"SCORE\">\n{expression}\n    </qti-set-outcome-value>\n  </qti-response-processing>\n</qti-assessment-item>"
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
            ["4:16: qti-ordered is not allowed here in qti-set-outcome-value"]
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
            ["4:1: qti-exit-response is not allowed here in qti-set-outcome-value"]
        );
    }
}
