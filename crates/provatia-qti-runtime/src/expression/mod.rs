//! Expressions in the form the runtime evaluates them: built once from the
//! model when an item's content is built, which declines what the runtime
//! does not evaluate, and evaluated against the variables of a session.

mod area;
mod arithmetic;
mod build;
mod container;
mod extent;
mod item_subset;
mod logic;
mod mapping;
mod number;
mod parameter;
mod pattern;
mod random;
mod rounding;
mod scope;
mod text;
mod work;

pub use pattern::PatternError;

pub(crate) use area::Space;
pub(crate) use extent::{Extent, holds_text};
pub(crate) use item_subset::{Count, ItemSubsetExpression};
pub(crate) use number::Number;
pub(crate) use parameter::Parameter;
pub(crate) use pattern::{Pattern, Patterns};
pub(crate) use scope::{ItemScope, Scope, Tables};
pub(crate) use work::Work;

use std::collections::BTreeSet;
use std::sync::Arc;

use area::Area;
use arithmetic::{Aggregate, Arithmetic, Conversion, Divisors};
use container::ContainerOperation;
use logic::{Comparison, Connective, Tolerance};
use mapping::{AreaMapping, Mapping};
use pattern::PatternSource;
use provatia_qti::expression::{MathFunction, RoundingMode, Statistic};
use provatia_qti::{Identifier, Single, VariableValue};
use random::{RandomFloat, RandomInteger};
use rounding::Rounding;
use text::StringComparison;

use crate::random::Random;

/// An expression the runtime evaluates.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Expression {
    /// `qti-base-value`.
    BaseValue(Single),
    /// `qti-variable`: the value of a variable of the session.
    Variable(Identifier),
    /// `qti-variable` of outcome processing naming an item variable with a
    /// weight: its value multiplied by the weight its item reference
    /// declares under the second identifier.
    WeightedVariable(Identifier, Identifier),
    /// An expression of outcome processing over a subset of a test's items.
    Items(ItemSubsetExpression),
    /// `qti-correct`: the correct response of a response variable.
    Correct(Identifier),
    /// `qti-default`: the default value of a variable.
    Default(Identifier),
    /// `qti-map-response`: a response mapped through its variable's mapping.
    MapResponse(Identifier, Arc<Mapping>),
    /// `qti-map-response-point`: a response's points mapped through its
    /// variable's area mapping.
    MapResponsePoint(Identifier, Arc<AreaMapping>),
    /// `qti-math-constant`, as a float.
    MathConstant(f64),
    /// `qti-null`.
    Null,
    /// `qti-is-null`.
    IsNull(Box<Expression>),
    /// `qti-match`.
    Match(Box<[Expression; 2]>),
    /// `qti-not`.
    Not(Box<Expression>),
    /// `qti-and` or `qti-or`.
    Connective(Connective, Vec<Expression>),
    /// `qti-any-n`.
    AnyN {
        min: Parameter<i64>,
        max: Parameter<i64>,
        operands: Vec<Expression>,
    },
    /// `qti-gt`, `qti-gte`, `qti-lt`, `qti-lte`, `qti-duration-gte`, or
    /// `qti-duration-lt`.
    Comparison(Comparison, Box<[Expression; 2]>),
    /// `qti-equal`.
    Equal(Tolerance<Parameter<f64>>, Box<[Expression; 2]>),
    /// `qti-equal-rounded`.
    EqualRounded(RoundingMode, Parameter<i64>, Box<[Expression; 2]>),
    /// `qti-sum`, `qti-product`, `qti-min`, or `qti-max`.
    Aggregate(Aggregate, Vec<Expression>),
    /// `qti-gcd` or `qti-lcm`.
    Divisors(Divisors, Vec<Expression>),
    /// `qti-subtract`, `qti-divide`, `qti-power`, `qti-integer-divide`, or
    /// `qti-integer-modulus`.
    Arithmetic(Arithmetic, Box<[Expression; 2]>),
    /// `qti-integer-to-float`, `qti-round`, or `qti-truncate`.
    Conversion(Conversion, Box<Expression>),
    /// `qti-round-to`.
    RoundTo(RoundingMode, Parameter<i64>, Box<Expression>),
    /// `qti-math-operator`.
    Math(MathFunction, Vec<Expression>),
    /// `qti-stats-operator`.
    Statistic(Statistic, Box<Expression>),
    /// An operator that builds, measures, searches, or takes apart a
    /// container or a record.
    Container(ContainerOperation),
    /// `qti-string-match`, or `qti-substring` with its operands exchanged.
    StringMatch(StringComparison, Box<[Expression; 2]>),
    /// `qti-inside`.
    Inside(Area, Box<Expression>),
    /// `qti-random-integer`.
    RandomInteger(RandomInteger),
    /// `qti-random-float`.
    RandomFloat(RandomFloat),
    /// `qti-random`.
    Random(Box<Expression>),
    /// `qti-pattern-match`.
    PatternMatch(PatternSource, Box<Expression>),
}

impl Expression {
    /// The expression's value, with the session's variables `variables`, or
    /// NULL once the work of the run is spent ([`Work`]).
    pub(crate) fn evaluate(&self, variables: &impl Variables) -> VariableValue {
        if !variables.work().spend(1) {
            return VariableValue::Null;
        }
        counted(self.value(variables), variables)
    }

    /// Whether its value is drawn from the random source, in whole or in
    /// part.
    pub(crate) fn draws(&self) -> bool {
        matches!(
            self,
            Expression::RandomInteger(_) | Expression::RandomFloat(_) | Expression::Random(_)
        ) || self.operands().iter().any(Self::draws)
    }

    /// Whether it reads the value of one of `variables`, itself, through an
    /// attribute, or through an operand.
    pub(crate) fn reads(&self, variables: &BTreeSet<&Identifier>) -> bool {
        let (read, operands) = self.inputs();
        read.iter().any(|identifier| variables.contains(identifier))
            || operands.iter().any(|operand| operand.reads(variables))
    }

    /// The expressions whose values it is computed from.
    fn operands(&self) -> &[Expression] {
        self.inputs().1
    }

    /// What its value is computed from: the variables of the session whose
    /// values it reads itself or through an attribute, and its operands.
    fn inputs(&self) -> (Vec<&Identifier>, &[Expression]) {
        match self {
            Expression::BaseValue(_)
            | Expression::Items(_)
            | Expression::Correct(_)
            | Expression::Default(_)
            | Expression::MathConstant(_)
            | Expression::Null => (vec![], &[]),
            Expression::Variable(identifier)
            | Expression::WeightedVariable(identifier, _)
            | Expression::MapResponse(identifier, _)
            | Expression::MapResponsePoint(identifier, _) => (vec![identifier], &[]),
            Expression::RandomInteger(random) => (random.variables(), &[]),
            Expression::RandomFloat(random) => (random.variables(), &[]),
            Expression::IsNull(operand)
            | Expression::Not(operand)
            | Expression::Conversion(_, operand)
            | Expression::Statistic(_, operand)
            | Expression::Inside(_, operand)
            | Expression::Random(operand)
            | Expression::PatternMatch(PatternSource::Compiled(_), operand)
            | Expression::Container(
                ContainerOperation::Size(operand) | ContainerOperation::FieldValue(_, operand),
            ) => (vec![], std::slice::from_ref(operand)),
            Expression::PatternMatch(PatternSource::Variable(identifier), operand) => {
                (vec![identifier], std::slice::from_ref(operand))
            }
            Expression::RoundTo(_, number, operand)
            | Expression::Container(ContainerOperation::Index(number, operand)) => (
                parameter::variables([number]),
                std::slice::from_ref(operand),
            ),
            Expression::Match(operands)
            | Expression::Comparison(_, operands)
            | Expression::Arithmetic(_, operands)
            | Expression::StringMatch(_, operands)
            | Expression::Container(
                ContainerOperation::Contains(operands)
                | ContainerOperation::Member(operands)
                | ContainerOperation::Delete(operands),
            ) => (vec![], operands.as_slice()),
            Expression::Equal(tolerance, operands) => (tolerance.variables(), operands.as_slice()),
            Expression::EqualRounded(_, figures, operands) => {
                (parameter::variables([figures]), operands.as_slice())
            }
            Expression::Connective(_, operands)
            | Expression::Aggregate(_, operands)
            | Expression::Divisors(_, operands)
            | Expression::Math(_, operands)
            | Expression::Container(ContainerOperation::Collection(_, operands)) => {
                (vec![], operands)
            }
            Expression::AnyN { min, max, operands } => (parameter::variables([min, max]), operands),
            Expression::Container(ContainerOperation::Repeat(count, operands)) => {
                (parameter::variables([count]), operands)
            }
        }
    }

    /// The expression's value, with the session's variables `variables`.
    fn value(&self, variables: &impl Variables) -> VariableValue {
        let all = |operands| evaluate_all(operands, variables);
        let both = |operands| evaluate_both(operands, variables);
        match self {
            // `atan2` reads the sign that a zero is written with.
            Expression::BaseValue(value @ Single::Float(_)) => VariableValue::Single(value.clone()),
            Expression::BaseValue(value) => VariableValue::Single(value.clone()).normalized(),
            Expression::Variable(identifier) => variables.value(identifier),
            Expression::WeightedVariable(identifier, weight) => {
                variables.weighted(identifier, weight)
            }
            Expression::Items(expression) => variables.items(expression),
            Expression::Correct(identifier) => variables.correct(identifier),
            Expression::Default(identifier) => variables.default(identifier),
            Expression::MapResponse(identifier, mapping) => {
                let value = counted(variables.value(identifier), variables);
                compared(&value, mapping.entries(), variables, || mapping.map(&value))
            }
            Expression::MapResponsePoint(identifier, mapping) => {
                let value = counted(variables.value(identifier), variables);
                compared(&value, mapping.corners(), variables, || mapping.map(&value))
            }
            Expression::MathConstant(value) => VariableValue::Single(Single::Float(*value)),
            Expression::Null => VariableValue::Null,
            Expression::IsNull(operand) => boolean(operand.evaluate(variables).is_null()),
            Expression::Match(operands) => {
                let [first, second] = both(operands);
                first.matches(&second).map_or(VariableValue::Null, boolean)
            }
            Expression::Not(operand) => logic::not(&operand.evaluate(variables)),
            Expression::Connective(connective, operands) => {
                connective.apply(operands.iter().map(|operand| operand.evaluate(variables)))
            }
            Expression::AnyN { min, max, operands } => logic::any_n(
                min.value(variables),
                max.value(variables),
                operands.iter().map(|operand| operand.evaluate(variables)),
            ),
            Expression::Comparison(comparison, operands) => {
                let [first, second] = both(operands);
                comparison.apply(&first, &second)
            }
            Expression::Equal(tolerance, operands) => {
                let [first, second] = both(operands);
                tolerance
                    .resolve(variables)
                    .map_or(VariableValue::Null, |tolerance| {
                        tolerance.apply(&first, &second)
                    })
            }
            Expression::EqualRounded(mode, figures, operands) => {
                let [first, second] = both(operands);
                let rounding = figures
                    .value(variables)
                    .and_then(|figures| Rounding::new(*mode, figures));
                logic::equal_rounded(rounding, &first, &second)
            }
            Expression::Aggregate(aggregate, operands) => aggregate.apply(&all(operands)),
            Expression::Divisors(divisors, operands) => divisors.apply(&all(operands)),
            Expression::Arithmetic(arithmetic, operands) => {
                let [first, second] = both(operands);
                arithmetic.apply(&first, &second)
            }
            Expression::Conversion(conversion, operand) => {
                conversion.apply(&operand.evaluate(variables))
            }
            Expression::RoundTo(mode, figures, operand) => {
                let rounding = figures
                    .value(variables)
                    .and_then(|figures| Rounding::new(*mode, figures));
                arithmetic::round_to(rounding, &operand.evaluate(variables))
            }
            Expression::Math(function, operands) => arithmetic::math(*function, &all(operands)),
            Expression::Statistic(statistic, operand) => {
                arithmetic::statistic(*statistic, &operand.evaluate(variables))
            }
            Expression::Container(operation) => operation.evaluate(variables),
            Expression::StringMatch(comparison, operands) => {
                let [first, second] = both(operands);
                comparison.apply(&first, &second)
            }
            Expression::Inside(area, operand) => {
                let points = operand.evaluate(variables);
                compared(&points, area.corners(), variables, || area.inside(&points))
            }
            Expression::RandomInteger(random) => random.evaluate(variables),
            Expression::RandomFloat(random) => random.evaluate(variables),
            Expression::Random(operand) => {
                random::one_of(&operand.evaluate(variables), variables.random())
            }
            Expression::PatternMatch(pattern, operand) => {
                pattern.matches(&operand.evaluate(variables), variables)
            }
        }
    }
}

/// The variables an expression reads.
pub(crate) trait Variables {
    /// The value of a variable, or NULL.
    fn value(&self, identifier: &Identifier) -> VariableValue;

    /// The correct response of a response variable, or NULL.
    fn correct(&self, identifier: &Identifier) -> VariableValue;

    /// The default value a variable declares, or NULL.
    fn default(&self, identifier: &Identifier) -> VariableValue;

    /// The random source a random expression draws from.
    fn random(&self) -> &Random;

    /// The pattern a template variable holds, compiled, or `None` when its
    /// value is not one the runtime compiles.
    fn pattern(&self, identifier: &Identifier) -> Option<&Pattern>;

    /// The work left to the run of processing that evaluates the
    /// expression.
    fn work(&self) -> &Work;

    /// The value of the item variable `identifier` multiplied by the weight
    /// `weight` of its item reference, in outcome processing; elsewhere no
    /// such expression is built.
    fn weighted(&self, identifier: &Identifier, _weight: &Identifier) -> VariableValue {
        self.value(identifier)
    }

    /// The value of `expression`, in outcome processing; elsewhere no such
    /// expression is built.
    fn items(&self, _expression: &ItemSubsetExpression) -> VariableValue {
        VariableValue::Null
    }
}

/// The single boolean `value`.
fn boolean(value: bool) -> VariableValue {
    VariableValue::Single(Single::Boolean(value))
}

/// The single integer `value`.
fn integer(value: i64) -> VariableValue {
    VariableValue::Single(Single::Integer(value))
}

/// The single float `value`, a zero without its sign (interpretation
/// INT-119).
fn float(value: f64) -> VariableValue {
    VariableValue::Single(Single::Float(value + 0.0))
}

/// The single float `value`, or NULL when it is not finite (QTI 3.0.1
/// information model, sections 2.11.3.19 and 2.11.3.30, and interpretation
/// INT-033).
fn finite(value: f64) -> VariableValue {
    if value.is_finite() {
        float(value)
    } else {
        VariableValue::Null
    }
}

/// The single float `value`, computed from `operands`, or NULL when it is not
/// finite, unless it is infinite as one of them is (interpretation INT-033).
pub(crate) fn computed(value: f64, operands: &[f64]) -> VariableValue {
    if value.is_infinite() && operands.iter().any(|operand| operand.is_infinite()) {
        float(value)
    } else {
        finite(value)
    }
}

/// `value`, the work of copying it taken from that left to `variables`, or
/// NULL when less is left.
fn counted(value: VariableValue, variables: &impl Variables) -> VariableValue {
    if variables.work().spend(work::units(&value)) {
        value
    } else {
        VariableValue::Null
    }
}

/// What `apply` gives, which compares each value of `value` with `others`
/// others, or NULL when that is more work than is left to
/// `variables`.
fn compared(
    value: &VariableValue,
    others: usize,
    variables: &impl Variables,
    apply: impl FnOnce() -> VariableValue,
) -> VariableValue {
    let compared = value.singles().count().saturating_mul(others);
    if variables.work().spend(compared) {
        apply()
    } else {
        VariableValue::Null
    }
}

/// The values of `operands`, with the session's variables `variables`.
fn evaluate_all(operands: &[Expression], variables: &impl Variables) -> Vec<VariableValue> {
    operands
        .iter()
        .map(|operand| operand.evaluate(variables))
        .collect()
}

/// The values of the two operands `operands`, with the session's variables
/// `variables`.
fn evaluate_both(
    [first, second]: &[Expression; 2],
    variables: &impl Variables,
) -> [VariableValue; 2] {
    [first.evaluate(variables), second.evaluate(variables)]
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::collections::BTreeMap;

    use provatia_qti::expression::{self, UnaryOperator};
    use provatia_qti::{AssessmentItem, Lexical, ResponseRule, Shape};

    use super::*;
    use crate::unsupported::ItemSupportError;

    /// The variables of a session of the item of `evaluated`: `RESPONSE`
    /// holds `B`, its correct response is `A`, and its default `C`; `COUNT`
    /// holds 2; the template variable `MASK` holds the pattern
    /// `[A-Z][a-z]+`. The last field counts how often the work left is asked
    /// for, as each expression evaluated asks.
    struct Planets(Random, Work, Pattern, Cell<usize>);

    impl Variables for Planets {
        fn value(&self, identifier: &Identifier) -> VariableValue {
            match identifier.as_str() {
                "RESPONSE" => identifier_value("B"),
                "COUNT" => integer(2),
                _ => VariableValue::Null,
            }
        }

        fn correct(&self, _: &Identifier) -> VariableValue {
            identifier_value("A")
        }

        fn default(&self, _: &Identifier) -> VariableValue {
            identifier_value("C")
        }

        fn random(&self) -> &Random {
            &self.0
        }

        fn pattern(&self, identifier: &Identifier) -> Option<&Pattern> {
            (identifier.as_str() == "MASK").then_some(&self.2)
        }

        fn work(&self) -> &Work {
            self.3.set(self.3.get() + 1);
            &self.1
        }
    }

    impl Planets {
        /// The variables, with a random source seeded with `seed`.
        fn new(seed: u64) -> Self {
            let mask = Pattern::new("[A-Z][a-z]+").expect("the pattern compiles");
            Self(Random::new(seed), Work::new(), mask, Cell::new(0))
        }
    }

    fn identifier_value(text: &'static str) -> VariableValue {
        VariableValue::Single(Single::Identifier(Identifier::from_static(text)))
    }

    /// The value of `expression`, an expression of an item with a response
    /// variable `RESPONSE` of base type identifier, with [`Planets`].
    /// The item is not time-dependent: it is read as one that is, so that
    /// an expression reading `duration`, which reading would then reject, is
    /// built as a caller may build it in code.
    fn evaluated(expression: &str) -> Result<VariableValue, ItemSupportError> {
        let mut item = AssessmentItem::read(&format!(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="t" time-dependent="true">
                 <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"/>
                 <qti-outcome-declaration identifier="FOUND" cardinality="single" base-type="boolean"/>
                 <qti-outcome-declaration identifier="COUNT" cardinality="single" base-type="integer"/>
                 <qti-response-processing>
                   <qti-set-outcome-value identifier="FOUND"><qti-is-null>{expression}</qti-is-null></qti-set-outcome-value>
                 </qti-response-processing>
               </qti-assessment-item>"#
        ))
        .expect("the item reads");
        item.time_dependent = Lexical::new(false);
        let processing = item
            .response_processing
            .as_ref()
            .expect("the item has response processing");
        let [ResponseRule::SetOutcomeValue(set)] = processing.rules.as_slice() else {
            panic!("the processing sets one outcome")
        };
        let expression::Expression::Unary(UnaryOperator::IsNull, expression) = &set.expression
        else {
            panic!("the outcome is whether the expression is NULL")
        };
        let scope = ItemScope {
            item: &item,
            declarations: &crate::item_session::Declarations::of(&item),
            spaces: &BTreeMap::new(),
            tables: &Tables::default(),
        };
        Expression::of(expression, &scope, &Patterns::new())
            .map(|expression| expression.evaluate(&Planets::new(1)))
    }

    #[test]
    fn variable_correct_and_default_look_up_the_session_and_the_declaration() {
        let cases = [
            (
                "<qti-variable identifier=\"RESPONSE\"/>",
                identifier_value("B"),
            ),
            (
                "<qti-correct identifier=\"RESPONSE\"/>",
                identifier_value("A"),
            ),
            (
                "<qti-default identifier=\"RESPONSE\"/>",
                identifier_value("C"),
            ),
            (
                "<qti-member><qti-variable identifier=\"RESPONSE\"/><qti-multiple><qti-correct identifier=\"RESPONSE\"/><qti-default identifier=\"RESPONSE\"/></qti-multiple></qti-member>",
                boolean(false),
            ),
            (
                "<qti-string-match case-sensitive=\"false\"><qti-base-value base-type=\"string\">Mars</qti-base-value><qti-base-value base-type=\"string\">MARS</qti-base-value></qti-string-match>",
                boolean(true),
            ),
            (
                "<qti-string-match case-sensitive=\"true\"><qti-base-value base-type=\"string\">The planet Mars</qti-base-value><qti-base-value base-type=\"string\">Mars</qti-base-value></qti-string-match>",
                boolean(false),
            ),
        ];
        for (expression, value) in cases {
            assert_eq!(evaluated(expression), Ok(value), "{expression}");
        }
    }

    /// QTI 3.0.1 information model, section 5.139.1.
    #[test]
    fn a_substring_lies_within_the_second_string() {
        let string =
            |text: &str| format!(r#"<qti-base-value base-type="string">{text}</qti-base-value>"#);
        for (case_sensitive, first, second, value) in [
            (true, string("Hell"), string("Shell"), boolean(false)),
            (false, string("Hell"), string("Shell"), boolean(true)),
            (true, string("hell"), string("Shell"), boolean(true)),
            (true, string("Shell"), string("hell"), boolean(false)),
            (
                true,
                string("Hell"),
                "<qti-null/>".to_owned(),
                VariableValue::Null,
            ),
        ] {
            let expression = format!(
                r#"<qti-substring case-sensitive="{case_sensitive}">{first}{second}</qti-substring>"#
            );
            assert_eq!(evaluated(&expression), Ok(value), "{expression}");
        }
    }

    #[test]
    fn an_empty_string_is_null_to_every_operator() {
        let empty = r#"<qti-base-value base-type="string"></qti-base-value>"#;
        let cases = [
            (format!("<qti-is-null>{empty}</qti-is-null>"), boolean(true)),
            (
                format!("<qti-match>{empty}{empty}</qti-match>"),
                VariableValue::Null,
            ),
            (
                format!("<qti-container-size>{empty}</qti-container-size>"),
                integer(0),
            ),
        ];
        for (expression, value) in cases {
            assert_eq!(evaluated(&expression), Ok(value), "{expression}");
        }
    }

    #[test]
    fn a_parameter_given_by_a_variable_takes_its_value_or_makes_the_operator_null() {
        let cases = [
            (r#"<qti-random-integer max="0"/>"#, integer(0)),
            (
                r#"<qti-any-n min="COUNT" max="3"><qti-base-value base-type="boolean">true</qti-base-value><qti-base-value base-type="boolean">true</qti-base-value></qti-any-n>"#,
                boolean(true),
            ),
            (
                r#"<qti-any-n min="FOUND" max="3"><qti-base-value base-type="boolean">true</qti-base-value></qti-any-n>"#,
                VariableValue::Null,
            ),
            (
                r#"<qti-index n="COUNT"><qti-ordered><qti-base-value base-type="integer">7</qti-base-value><qti-base-value base-type="integer">9</qti-base-value></qti-ordered></qti-index>"#,
                integer(9),
            ),
            (
                r#"<qti-container-size><qti-repeat number-repeats="COUNT"><qti-base-value base-type="integer">7</qti-base-value></qti-repeat></qti-container-size>"#,
                integer(2),
            ),
            (
                r#"<qti-round-to rounding-mode="decimalPlaces" figures="COUNT"><qti-base-value base-type="float">1.2345</qti-base-value></qti-round-to>"#,
                float(1.23),
            ),
        ];
        for (expression, value) in cases {
            assert_eq!(evaluated(expression), Ok(value), "{expression}");
        }
    }

    /// qti/item-processing#Repeat past its bound
    #[test]
    fn a_repeat_of_more_than_65_536_values_is_null() {
        let size = |rounds: u32, operands: usize| {
            let operand = r#"<qti-base-value base-type="integer">7</qti-base-value>"#;
            let operands = operand.repeat(operands);
            evaluated(&format!(
                r#"<qti-container-size><qti-repeat number-repeats="{rounds}">{operands}</qti-repeat></qti-container-size>"#
            ))
        };
        assert_eq!(size(65_536, 1), Ok(integer(65_536)));
        // The size of NULL is 0.
        assert_eq!(size(65_537, 1), Ok(integer(0)));
        assert_eq!(size(40_000, 2), Ok(integer(0)));
    }

    /// The test of interpretation INT-054 of the conformance suite.
    #[test]
    fn a_repeat_evaluates_none_of_its_operands_once_the_work_is_spent() {
        let repeat = Expression::Container(ContainerOperation::Repeat(
            Parameter::Number(65_536),
            vec![Expression::Null; 1_000],
        ));
        let variables = Planets::new(1);
        assert!(!variables.1.spend(usize::MAX));
        assert_eq!(repeat.value(&variables), VariableValue::Null);
        assert_eq!(variables.3.get(), 1, "only the first round asks");
    }

    #[test]
    fn duration_is_declined_in_an_item_that_is_not_time_dependent() {
        assert_eq!(
            evaluated(r#"<qti-is-null><qti-variable identifier="duration"/></qti-is-null>"#),
            Err(ItemSupportError::Duration)
        );
    }

    #[test]
    fn pattern_match_matches_the_whole_string_and_is_null_for_null() {
        let matched = |pattern: &str, operand: &str| {
            evaluated(&format!(
                r#"<qti-pattern-match pattern="{pattern}">{operand}</qti-pattern-match>"#
            ))
        };
        let string =
            |text: &str| format!(r#"<qti-base-value base-type="string">{text}</qti-base-value>"#);
        let cases = [
            (r"M[a-z]+", string("Mars"), Some(true)),
            (r"M[a-z]+", string("Mars Express"), Some(false)),
            (r"[a-z]+", string("Mars"), Some(false)),
            (r"\d{3}-\d{2}", string("123-45"), Some(true)),
            (r"\p{Lu}\p{Ll}*", string("Phobos"), Some(true)),
            (r"[a-z-[aeiou]]+", string("phbs"), Some(true)),
            (r"[a-z-[aeiou]]+", string("phobos"), Some(false)),
            (r"M.*", "<qti-null/>".to_owned(), None),
        ];
        for (pattern, operand, expected) in cases {
            assert_eq!(
                matched(pattern, &operand),
                Ok(expected.map_or(VariableValue::Null, boolean)),
                "{pattern} on {operand}"
            );
        }
        assert_eq!(
            matched("a{1001}", &string("Mars")),
            Err(ItemSupportError::Pattern {
                pattern: "a{1001}".to_owned(),
                error: PatternError::Positions,
            })
        );
    }

    /// An area in percentages of the image of the interaction its variable
    /// is bound to, whose space the item states or not.
    #[test]
    fn an_area_in_percentages_is_of_its_image_and_declined_where_that_is_not_known() {
        let item = AssessmentItem::read(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="t" time-dependent="false">
                 <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="point"/>
                 <qti-outcome-declaration identifier="FOUND" cardinality="single" base-type="boolean"/>
                 <qti-item-body>
                   <qti-select-point-interaction response-identifier="RESPONSE" max-choices="1">
                     <img src="mars.png" alt="Mars"/>
                   </qti-select-point-interaction>
                 </qti-item-body>
                 <qti-response-processing>
                   <qti-set-outcome-value identifier="FOUND">
                     <qti-inside shape="circle" coords="50%,50%,10"><qti-variable identifier="RESPONSE"/></qti-inside>
                   </qti-set-outcome-value>
                 </qti-response-processing>
               </qti-assessment-item>"#,
        )
        .expect("the item reads");
        let processing = item
            .response_processing
            .as_ref()
            .expect("the item has response processing");
        let [ResponseRule::SetOutcomeValue(set)] = processing.rules.as_slice() else {
            panic!("the processing sets one outcome")
        };
        let built = |spaces: BTreeMap<Identifier, Space>| {
            let scope = ItemScope {
                item: &item,
                declarations: &crate::item_session::Declarations::of(&item),
                spaces: &spaces,
                tables: &Tables::default(),
            };
            Expression::of(&set.expression, &scope, &Patterns::new()).map(|built| match built {
                Expression::Inside(area, _) => area,
                _ => panic!("not an area: {built:?}"),
            })
        };
        let space = Space {
            width: 300.0,
            height: 150.0,
        };
        assert_eq!(
            built(BTreeMap::from([(
                Identifier::from_static("RESPONSE"),
                space
            )])),
            Ok(Area::of(Shape::Circle, "150,75,10", None).expect("the area resolves"))
        );
        assert_eq!(
            built(BTreeMap::new()),
            Err(ItemSupportError::Coordinates("50%,50%,10".to_owned()))
        );
    }

    #[test]
    fn a_pattern_taken_from_a_template_variable_is_the_one_it_holds() {
        let variables = Planets::new(1);
        let string = |text: &str| VariableValue::Single(Single::String(text.to_owned()));
        let mask = PatternSource::Variable(Identifier::from_static("MASK"));
        assert_eq!(mask.matches(&string("Mars"), &variables), boolean(true));
        assert_eq!(mask.matches(&string("mars"), &variables), boolean(false));
        assert_eq!(mask.matches(&string("Mars\n"), &variables), boolean(false));
        assert_eq!(
            mask.matches(&VariableValue::Null, &variables),
            VariableValue::Null
        );
        // A variable that holds no pattern the runtime compiled.
        let count = PatternSource::Variable(Identifier::from_static("COUNT"));
        assert_eq!(
            count.matches(&string("Mars"), &variables),
            VariableValue::Null
        );
    }
}
