//! The operators, which compute a value from the values of other
//! expressions (QTI 3.0.1 information model, section 2.11.3).

use crate::element::{Child, ChildField, ElementType, element};
use std::fmt;

use super::Expression;
use crate::diagnostics::Location;
use crate::element::read::{self, Attributes, Children, Read, Reporter};
use crate::element::write::{Writer, WrittenAttributes};
use crate::extension::ExtensionElement;
use crate::simple_types::{
    self, Coords, ExtensionAttribute, FromText, Identifier, IntOrIdentifier, Lexical,
    NumberOrVariable, Shape, qti_enumeration,
};
use crate::xml::{Element, QTI};

crate::enumeration! {
    /// An operator of one or more operands and no attribute, whose token is
    /// the name of its element (the binding's `Logic1toManyDType`).
    pub VariadicOperator {
        /// True when every operand is true.
        And = "qti-and",
        /// The greatest common divisor of the integers of the operands.
        Gcd = "qti-gcd",
        /// The lowest common multiple of the integers of the operands.
        Lcm = "qti-lcm",
        /// The greatest of the numbers of the operands.
        Max = "qti-max",
        /// The smallest of the numbers of the operands.
        Min = "qti-min",
        /// True when any operand is true.
        Or = "qti-or",
        /// The product of the numbers of the operands.
        Product = "qti-product",
    }
}

crate::enumeration! {
    /// An operator that builds a container of the values of any number of
    /// operands, whose token is the name of its element (the binding's
    /// `Logic0toManyDType`).
    pub ContainerOperator {
        /// A container of multiple cardinality.
        Multiple = "qti-multiple",
        /// A container of ordered cardinality.
        Ordered = "qti-ordered",
    }
}

crate::enumeration! {
    /// An operator of two operands and no attribute, whose token is the name
    /// of its element (the binding's `LogicPairDType`).
    pub BinaryOperator {
        /// Whether the first container holds the values of the second.
        Contains = "qti-contains",
        /// The second container without the value of the first operand.
        Delete = "qti-delete",
        /// The first number divided by the second.
        Divide = "qti-divide",
        /// Whether the first duration is at least the second.
        DurationGte = "qti-duration-gte",
        /// Whether the first duration is less than the second.
        DurationLt = "qti-duration-lt",
        /// Whether the first number is greater than the second.
        Gt = "qti-gt",
        /// Whether the first number is at least the second.
        Gte = "qti-gte",
        /// The first integer divided by the second, rounded down.
        IntegerDivide = "qti-integer-divide",
        /// The remainder of dividing the first integer by the second.
        IntegerModulus = "qti-integer-modulus",
        /// Whether the first number is less than the second.
        Lt = "qti-lt",
        /// Whether the first number is at most the second.
        Lte = "qti-lte",
        /// Whether the two operands hold the same value.
        Match = "qti-match",
        /// Whether the second container holds the value of the first operand.
        Member = "qti-member",
        /// The first number raised to the power of the second.
        Power = "qti-power",
        /// The first number minus the second.
        Subtract = "qti-subtract",
    }
}

crate::enumeration! {
    /// An operator of one operand and no attribute, whose token is the name
    /// of its element (the binding's `LogicSingleDType`).
    pub UnaryOperator {
        /// The number of values of a container.
        ContainerSize = "qti-container-size",
        /// An integer as a float.
        IntegerToFloat = "qti-integer-to-float",
        /// Whether the operand is NULL.
        IsNull = "qti-is-null",
        /// The negation of a boolean.
        Not = "qti-not",
        /// A value of a container, chosen at random.
        Random = "qti-random",
        /// A number rounded to an integer.
        Round = "qti-round",
        /// A number truncated towards zero to an integer.
        Truncate = "qti-truncate",
    }
}

qti_enumeration! {
    /// A function `qti-math-operator` applies.
    MathFunction {
        /// Sine of radians.
        Sin = "sin",
        /// Cosine of radians.
        Cos = "cos",
        /// Tangent of radians.
        Tan = "tan",
        /// Secant of radians.
        Sec = "sec",
        /// Cosecant of radians.
        Csc = "csc",
        /// Cotangent of radians.
        Cot = "cot",
        /// Inverse sine.
        Asin = "asin",
        /// Inverse cosine.
        Acos = "acos",
        /// Inverse tangent.
        Atan = "atan",
        /// Inverse tangent of two operands.
        Atan2 = "atan2",
        /// Inverse secant.
        Asec = "asec",
        /// Inverse cosecant.
        Acsc = "acsc",
        /// Inverse cotangent.
        Acot = "acot",
        /// Hyperbolic sine.
        Sinh = "sinh",
        /// Hyperbolic cosine.
        Cosh = "cosh",
        /// Hyperbolic tangent.
        Tanh = "tanh",
        /// Hyperbolic secant.
        Sech = "sech",
        /// Hyperbolic cosecant.
        Csch = "csch",
        /// Hyperbolic cotangent.
        Coth = "coth",
        /// Logarithm to base 10.
        Log = "log",
        /// Natural logarithm.
        Ln = "ln",
        /// The exponential function.
        Exp = "exp",
        /// Absolute value.
        Abs = "abs",
        /// The sign, as an integer: -1, 0, or 1.
        Signum = "signum",
        /// The greatest integer not above the operand, as an integer.
        Floor = "floor",
        /// The smallest integer not below the operand, as an integer.
        Ceil = "ceil",
        /// Radians converted to degrees.
        ToDegrees = "toDegrees",
        /// Degrees converted to radians.
        ToRadians = "toRadians",
    }
}

qti_enumeration! {
    /// A statistic `qti-stats-operator` computes from the numbers of a
    /// container.
    Statistic {
        /// The arithmetic mean.
        Mean = "mean",
        /// The variance of a sample.
        SampleVariance = "sampleVariance",
        /// The standard deviation of a sample.
        SampleStandardDeviation = "sampleSD",
        /// The variance of a population.
        PopulationVariance = "popVariance",
        /// The standard deviation of a population.
        PopulationStandardDeviation = "popSD",
    }
}

qti_enumeration! {
    /// What the `figures` of `qti-round-to` and `qti-equal-rounded` count.
    RoundingMode {
        /// Decimal places.
        DecimalPlaces = "decimalPlaces",
        /// Significant figures.
        SignificantFigures = "significantFigures",
    }
}

qti_enumeration! {
    /// How `qti-equal` compares two numbers.
    ToleranceMode {
        /// Within the range its tolerance gives around the first number.
        Absolute = "absolute",
        /// Exactly.
        Exact = "exact",
        /// Within the range its tolerance gives as percentages of the first
        /// number.
        Relative = "relative",
    }
}

/// The `tolerance` of `qti-equal`: its lower and upper bound, or one value
/// for both, as written (the binding's `ToleranceList`). The list may be
/// empty, as its list type admits; the absolute and relative modes need a
/// value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tolerance(pub Vec<ToleranceValue>);

impl fmt::Display for Tolerance {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        simple_types::write_list(f, &self.0)
    }
}

impl FromText for Tolerance {
    const EXPECTED: &'static str = "a space-separated list of values";

    fn from_text(text: &str) -> Option<Self> {
        let values = simple_types::tokens(text)
            .map(|token| {
                Lexical::from_text(token).map_or_else(
                    || ToleranceValue::Text(token.to_owned()),
                    ToleranceValue::Number,
                )
            })
            .collect();
        Some(Self(values))
    }
}

/// One value of a [`Tolerance`]: the union of `xs:double` and `xs:string`
/// the binding declares for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToleranceValue {
    /// A number, as written.
    Number(Lexical<f64>),
    /// Any other text, which the string of the union admits.
    Text(String),
}

impl fmt::Display for ToleranceValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ToleranceValue::Number(number) => number.fmt(f),
            ToleranceValue::Text(text) => f.write_str(text),
        }
    }
}

/// `qti-any-n`: whether at least `min` and at most `max` of its boolean
/// operands are true.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnyN {
    /// The number of true operands below which the result is false.
    pub min: NumberOrVariable<i64>,
    /// The number of true operands above which the result is false.
    pub max: NumberOrVariable<i64>,
    /// The operands, at least one.
    pub operands: Vec<Expression>,
    /// Where it was read from.
    pub location: Location,
}

element!(AnyN at location [min, max] { #[non_empty] operands });

/// `qti-equal`: whether two numbers are equal, exactly or within a
/// tolerance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Equal {
    /// How the numbers are compared; absent means exactly.
    pub tolerance_mode: Option<ToleranceMode>,
    /// The tolerance of an absolute or relative comparison.
    pub tolerance: Option<Tolerance>,
    /// Whether the lower bound of the range is in it; absent means true.
    pub include_lower_bound: Option<Lexical<bool>>,
    /// Whether the upper bound of the range is in it; absent means true.
    pub include_upper_bound: Option<Lexical<bool>>,
    /// The two numbers.
    pub operands: Box<[Expression; 2]>,
    /// Where it was read from.
    pub location: Location,
}

element!(Equal at location [
    tolerance_mode, tolerance, include_lower_bound, include_upper_bound
] { operands });

/// `qti-equal-rounded`: whether two numbers are equal once rounded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EqualRounded {
    /// What `figures` counts; absent means significant figures.
    pub rounding_mode: Option<RoundingMode>,
    /// The number of figures rounded to.
    pub figures: NumberOrVariable<i64>,
    /// The two numbers.
    pub operands: Box<[Expression; 2]>,
    /// Where it was read from.
    pub location: Location,
}

element!(EqualRounded at location [rounding_mode, figures] { operands });

/// `qti-field-value`: one field of a record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldValue {
    /// The field.
    pub field_identifier: Identifier,
    /// The record.
    pub operand: Box<Expression>,
    /// Where it was read from.
    pub location: Location,
}

element!(FieldValue at location [field_identifier] { operand });

/// `qti-index`: the value at a position of an ordered container.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Index {
    /// The position, counted from 1.
    pub n: IntOrIdentifier,
    /// The container.
    pub operand: Box<Expression>,
    /// Where it was read from.
    pub location: Location,
}

element!(Index at location [n] { operand });

/// `qti-inside`: whether a point, or any point of a container, is inside an
/// area.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inside {
    /// The kind of area.
    pub shape: Shape,
    /// Where the area is.
    pub coords: Coords,
    /// The point or points.
    pub operand: Box<Expression>,
    /// Where it was read from.
    pub location: Location,
}

element!(Inside at location [shape, coords] { operand });

/// `qti-pattern-match`: whether a string matches a regular expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatternMatch {
    /// The regular expression, or `{` and `}` around the identifier of a
    /// variable that holds it (the binding's `stringOrVariableRef`).
    pub pattern: String,
    /// The string.
    pub operand: Box<Expression>,
    /// Where it was read from.
    pub location: Location,
}

element!(PatternMatch at location [pattern] { operand });

impl PatternMatch {
    /// The template variable whose value is the regular expression, when
    /// `pattern` is `{` and `}` around its identifier: "the string
    /// "{myVariable}" refers to the template variable with identifier
    /// myVariable" (QTI 3.0.1 information model, section 2.7.2).
    ///
    /// ```
    /// use provatia_qti::Identifier;
    /// use provatia_qti::expression::{Expression, PatternMatch};
    ///
    /// let pattern_match = |pattern: &str| PatternMatch {
    ///     pattern: pattern.to_owned(),
    ///     operand: Box::new(Expression::Null),
    ///     location: Default::default(),
    /// };
    /// let mask = pattern_match("{MASK}");
    /// assert_eq!(mask.variable(), Some(Identifier::from_static("MASK")));
    /// assert_eq!(pattern_match("[0-9]{4}").variable(), None);
    /// ```
    #[must_use]
    pub fn variable(&self) -> Option<Identifier> {
        // Text between braces that is no identifier refers to no variable,
        // so the pattern is read as a regular expression, which `{` does
        // not start: no reason is lost.
        let name = self.pattern.strip_prefix('{')?.strip_suffix('}')?;
        name.parse().ok()
    }
}

/// `qti-repeat`: an ordered container filled with the values of its
/// operands, taken in turn, a number of times.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Repeat {
    /// How many times the operands are evaluated.
    pub number_repeats: IntOrIdentifier,
    /// The operands, at least one.
    pub operands: Vec<Expression>,
    /// Where it was read from.
    pub location: Location,
}

element!(Repeat at location [number_repeats] { #[non_empty] operands });

/// `qti-round-to`: a number rounded to a number of figures, as a float.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoundTo {
    /// What `figures` counts.
    pub rounding_mode: RoundingMode,
    /// The number of figures rounded to.
    pub figures: NumberOrVariable<i64>,
    /// The number.
    pub operand: Box<Expression>,
    /// Where it was read from.
    pub location: Location,
}

element!(RoundTo at location [rounding_mode, figures] { operand });

/// `qti-string-match`: whether two strings are the same, or the first holds
/// the second.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StringMatch {
    /// Whether case distinguishes the strings.
    pub case_sensitive: Lexical<bool>,
    /// Whether the first string matches when it holds the second: "If
    /// true, then the comparison returns true if the first string contains
    /// the second one" (QTI 3.0.1 information model, Table 5.138.2); absent
    /// means false.
    pub substring: Option<Lexical<bool>>,
    /// The two strings.
    pub operands: Box<[Expression; 2]>,
    /// Where it was read from.
    pub location: Location,
}

element!(StringMatch at location [case_sensitive, substring] { operands });

/// `qti-substring`: whether the first string is part of the second.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Substring {
    /// Whether case distinguishes the strings.
    pub case_sensitive: Lexical<bool>,
    /// The two strings.
    pub operands: Box<[Expression; 2]>,
    /// Where it was read from.
    pub location: Location,
}

element!(Substring at location [case_sensitive] { operands });

/// `qti-custom-operator`: an operation QTI leaves to a vendor, kept as
/// written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomOperator {
    /// A sub-class of the operator, whose definition is tool specific.
    pub class: Option<Identifier>,
    /// A URI that identifies the operator's definition.
    pub definition: Option<String>,
    /// The attributes of other namespaces the vendor gives it.
    pub extensions: Vec<ExtensionAttribute>,
    /// The operands, any number.
    pub operands: Vec<Expression>,
    /// The vendor's elements after the operands, each of another
    /// namespace.
    pub content: Vec<ExtensionElement>,
    /// Where it was read from.
    pub location: Location,
}

impl ElementType for CustomOperator {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let class = attributes.optional(reporter, "class");
        let definition = attributes.optional(reporter, "definition");
        let extensions = attributes.finish_with_namespaced_extensions(reporter, QTI);
        let mut children = Children::new(reporter, element);
        let operands = std::iter::from_fn(|| {
            children.next_local()?;
            Expression::read_next(reporter, &mut children)
        });
        let operands = read::all(operands.collect());
        let content = ChildField::read_from(reporter, &mut children);
        children.finish(reporter);
        Ok(Self {
            class: class?,
            definition: definition?,
            extensions,
            operands: operands?,
            content: content?,
            location: Location::of(element),
        })
    }

    fn write_as(&self, writer: &mut Writer, name: &str) {
        let attributes = WrittenAttributes::new()
            .with_optional("class", self.class.as_ref())
            .with_optional("definition", self.definition.as_ref())
            .with_extensions(&self.extensions);
        writer.children(name, attributes, &[&self.operands, &self.content]);
    }
}
