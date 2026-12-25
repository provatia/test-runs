//! Numbers and booleans that keep the text they were written as, and numbers
//! that a variable or an identifier may give instead.

use std::fmt;
use std::num::NonZeroU64;

use super::{Identifier, list, trimmed};
use crate::read::FromText;

/// An `xs:decimal` as written: digits with an optional sign and decimal
/// point, such as `-1.5`, and no exponent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decimal(String);

impl Decimal {
    /// The decimal as written.
    ///
    /// ```
    /// use provatia_qti::AssessmentItem;
    /// use provatia_qti::content::{Block, BlockStatic, HtmlBlock};
    ///
    /// let item = AssessmentItem::read(r#"
    ///     <qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    ///         identifier="gauge" title="Gauge" time-dependent="false">
    ///       <qti-item-body><div role="meter" aria-valuenow="0.75">75 %</div></qti-item-body>
    ///     </qti-assessment-item>"#)?;
    /// let first = item.item_body.and_then(|body| body.content.into_iter().next());
    /// let Some(Block::Static(BlockStatic::Html(HtmlBlock::Div(div)))) = first else {
    ///     panic!("the body holds a div")
    /// };
    /// let aria = div.attributes.aria.expect("the div has WAI-ARIA attributes");
    /// assert_eq!(aria.valuenow.as_ref().map(|value| value.as_str()), Some("0.75"));
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Decimal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl FromText for Decimal {
    const EXPECTED: &'static str = "a decimal number such as -1.5, without an exponent";

    fn from_text(text: &str) -> Option<Self> {
        let number = trimmed(text);
        let unsigned = number.strip_prefix(['+', '-']).unwrap_or(number);
        let (whole, fraction) = unsigned.split_once('.').unwrap_or((unsigned, ""));
        let digits = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
        (digits(whole) && digits(fraction) && !(whole.is_empty() && fraction.is_empty()))
            .then(|| Self(text.to_owned()))
    }
}

/// What only this crate can implement, so that [`Canonical`] may gain a
/// method.
pub trait Sealed {}

/// A value with a canonical text form. Only the types of this crate and the
/// numbers and booleans it reads implement it, and no other can.
///
/// ```compile_fail,E0277
/// struct Weight(f64);
///
/// impl provatia_qti::Canonical for Weight {
///     fn canonical(&self) -> String {
///         self.0.to_string()
///     }
/// }
/// ```
pub trait Canonical: Sealed {
    /// The canonical text of the value.
    fn canonical(&self) -> String;
}

impl Sealed for bool {}

impl Canonical for bool {
    fn canonical(&self) -> String {
        self.to_string()
    }
}

impl Sealed for i32 {}

impl Canonical for i32 {
    fn canonical(&self) -> String {
        self.to_string()
    }
}

impl Sealed for i64 {}

impl Canonical for i64 {
    fn canonical(&self) -> String {
        self.to_string()
    }
}

impl Sealed for u64 {}

impl Canonical for u64 {
    fn canonical(&self) -> String {
        self.to_string()
    }
}

impl Sealed for f64 {}

impl Canonical for f64 {
    fn canonical(&self) -> String {
        if self.is_nan() {
            "NaN".to_owned()
        } else if self.is_infinite() {
            if self.is_sign_positive() {
                "INF"
            } else {
                "-INF"
            }
            .to_owned()
        } else {
            self.to_string()
        }
    }
}

/// A value together with the text it was read from. Two lexical values are
/// equal when their texts are, so that `1.0` and `1`, both valid for the
/// same double, are kept apart and written back as read.
#[derive(Debug, Clone)]
pub struct Lexical<T> {
    text: String,
    value: T,
}

impl<T> Lexical<T> {
    /// The text the value was read from, or its canonical text when it was
    /// built from a value.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The value.
    #[must_use]
    pub fn value(&self) -> &T {
        &self.value
    }
}

impl<T> Lexical<T> {
    /// A value read from `text` by a rule [`FromText`] does not state, such
    /// as the whitespace replacement of an `xs:normalizedString`.
    pub(crate) fn read_as(text: &str, value: T) -> Self {
        Self {
            text: text.to_owned(),
            value,
        }
    }
}

impl<T: Canonical> Lexical<T> {
    /// A lexical value written in its canonical form.
    #[must_use]
    pub fn new(value: T) -> Self {
        Self {
            text: value.canonical(),
            value,
        }
    }
}

impl<T> fmt::Display for Lexical<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

impl<T> PartialEq for Lexical<T> {
    fn eq(&self, other: &Self) -> bool {
        self.text == other.text
    }
}

impl<T> Eq for Lexical<T> {}

impl<T: FromText> FromText for Lexical<T> {
    const EXPECTED: &'static str = T::EXPECTED;

    fn from_text(text: &str) -> Option<Self> {
        T::from_text(text).map(|value| Self {
            text: text.to_owned(),
            value,
        })
    }
}

/// A number, or the identifier of a template or outcome variable of single
/// cardinality that holds one when the expression is evaluated: the
/// binding's `integerOrVariableRef` for `i64` and `floatOrVariableRef` for
/// `f64` (QTI 3.0.1 information model, section 2.7.2).
#[derive(Debug, Clone)]
pub enum NumberOrVariable<T> {
    /// The number, as written.
    Number(Lexical<T>),
    /// The variable that holds the number.
    Variable(Identifier),
}

/// Two values are equal when they are written alike, as [`Lexical`] values
/// are.
impl<T> PartialEq for NumberOrVariable<T> {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (NumberOrVariable::Number(number), NumberOrVariable::Number(other)) => number == other,
            (NumberOrVariable::Variable(variable), NumberOrVariable::Variable(other)) => {
                variable == other
            }
            _ => false,
        }
    }
}

impl<T> Eq for NumberOrVariable<T> {}

impl<T> fmt::Display for NumberOrVariable<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NumberOrVariable::Number(number) => number.fmt(f),
            NumberOrVariable::Variable(variable) => variable.fmt(f),
        }
    }
}

/// An `integerOrVariableRef`: the union of `xs:integer` and the binding's
/// `VariableStringDType`.
impl FromText for NumberOrVariable<i64> {
    const EXPECTED: &'static str = "an integer, or the identifier of a variable";

    fn from_text(text: &str) -> Option<Self> {
        number_or_variable(text)
    }
}

/// A `floatOrVariableRef`: the union of `xs:double` and the binding's
/// `VariableStringDType`.
impl FromText for NumberOrVariable<f64> {
    const EXPECTED: &'static str = "a number, or the identifier of a variable";

    fn from_text(text: &str) -> Option<Self> {
        number_or_variable(text)
    }
}

/// An `xs:int`, or an identifier naming a variable that holds one: the
/// binding's `IntOrIdentifier`.
///
/// ```
/// use provatia_qti::{IntOrIdentifier, Identifier};
///
/// let item = provatia_qti::AssessmentItem::read(r#"
///     <qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
///         identifier="i" title="t" time-dependent="false">
///       <qti-response-declaration identifier="RESPONSE" cardinality="ordered"
///           base-type="identifier"/>
///       <qti-outcome-declaration identifier="FIRST" cardinality="single"
///           base-type="identifier"/>
///       <qti-response-processing>
///         <qti-set-outcome-value identifier="FIRST">
///           <qti-index n="1"><qti-variable identifier="RESPONSE"/></qti-index>
///         </qti-set-outcome-value>
///       </qti-response-processing>
///     </qti-assessment-item>"#)?;
/// # let processing = item.response_processing.expect("the item has response processing");
/// # let provatia_qti::ResponseRule::SetOutcomeValue(set) = &processing.rules[0] else {
/// #     panic!("the rule sets FIRST")
/// # };
/// # let provatia_qti::expression::Expression::Index(index) = &set.expression else {
/// #     panic!("FIRST is indexed")
/// # };
/// // `index` is the qti-index of the item's one rule.
/// assert!(matches!(&index.n, IntOrIdentifier::Int(n) if *n.value() == 1));
/// # Ok::<(), provatia_qti::DocumentError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IntOrIdentifier {
    /// The number, as written.
    Int(Lexical<i32>),
    /// The variable that holds the number.
    Identifier(Identifier),
}

impl fmt::Display for IntOrIdentifier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            IntOrIdentifier::Int(number) => number.fmt(f),
            IntOrIdentifier::Identifier(identifier) => identifier.fmt(f),
        }
    }
}

impl FromText for IntOrIdentifier {
    const EXPECTED: &'static str = "an integer, or an identifier";

    fn from_text(text: &str) -> Option<Self> {
        Identifier::from_text(text)
            .map(IntOrIdentifier::Identifier)
            .or_else(|| Lexical::from_text(text).map(IntOrIdentifier::Int))
    }
}

/// Reads an `xs:double`: a decimal or scientific number, `INF`, `-INF`, or
/// `NaN`, with surrounding whitespace collapsed. [`Canonical`] writes the
/// canonical form back.
#[must_use]
pub fn parse_double(text: &str) -> Option<f64> {
    match trimmed(text) {
        "INF" => Some(f64::INFINITY),
        "-INF" => Some(f64::NEG_INFINITY),
        "NaN" => Some(f64::NAN),
        number => {
            let mantissa = number.split(['e', 'E']).next().unwrap_or_default();
            let well_formed = mantissa.bytes().any(|byte| byte.is_ascii_digit())
                && number.bytes().all(|byte| {
                    byte.is_ascii_digit() || matches!(byte, b'+' | b'-' | b'.' | b'e' | b'E')
                });
            // What the check lets through and Rust's grammar refuses, such
            // as `1e` or `1-2`, is no `xs:double` either.
            well_formed.then(|| number.parse().ok()).flatten()
        }
    }
}

/// An `xs:integer` that fits in a signed 64-bit integer.
impl FromText for i64 {
    const EXPECTED: &'static str = "an integer";

    fn from_text(text: &str) -> Option<Self> {
        // Rust reads the integers XML Schema writes: digits, with a sign or
        // none. What it refuses is no integer, or is outside this type.
        trimmed(text).parse().ok()
    }
}

/// An `xs:int`: an integer from -2147483648 to 2147483647.
impl FromText for i32 {
    const EXPECTED: &'static str = "an integer from -2147483648 to 2147483647";

    fn from_text(text: &str) -> Option<Self> {
        trimmed(text).parse().ok()
    }
}

/// A list of `xs:int`, separated by whitespace.
impl FromText for Vec<i32> {
    const EXPECTED: &'static str = "a space-separated list of integers";

    fn from_text(text: &str) -> Option<Self> {
        list(text)
    }
}

/// An `xs:nonNegativeInteger` that fits in an unsigned 64-bit integer.
impl FromText for u64 {
    const EXPECTED: &'static str = "a non-negative integer";

    fn from_text(text: &str) -> Option<Self> {
        let (negative, digits) = signed_digits(text)?;
        if negative && digits.bytes().any(|digit| digit != b'0') {
            return None;
        }
        // The digits are well formed, so only a number beyond 64 bits fails
        // to parse, and it is no value of this type.
        digits.parse().ok()
    }
}

/// An `xs:integer` of at least 1 that fits in an unsigned 64-bit integer.
impl FromText for NonZeroU64 {
    const EXPECTED: &'static str = "a positive integer";

    fn from_text(text: &str) -> Option<Self> {
        u64::from_text(text).and_then(NonZeroU64::new)
    }
}

impl FromText for f64 {
    const EXPECTED: &'static str = "a number";

    fn from_text(text: &str) -> Option<Self> {
        parse_double(text)
    }
}

/// An `xs:double` of at least 0, the binding's `NonNegativeDoubleDType`, as
/// `normal-maximum` and the times of `qti-time-limits` are.
pub(crate) struct NonNegative(pub(crate) Lexical<f64>);

impl FromText for NonNegative {
    const EXPECTED: &'static str = "a number of at least 0";

    fn from_text(text: &str) -> Option<Self> {
        Lexical::<f64>::from_text(text)
            .filter(|number| *number.value() >= 0.0)
            .map(Self)
    }
}

/// An `xs:double` greater than 0, as the `step` of a slider is read: the
/// binding's `NonNegativeDoubleDType` admits 0, a step that moves the
/// control by no amount (interpretation INT-089 of the conformance suite).
pub(crate) struct Positive(pub(crate) Lexical<f64>);

impl FromText for Positive {
    const EXPECTED: &'static str = "a number greater than 0";

    fn from_text(text: &str) -> Option<Self> {
        Lexical::<f64>::from_text(text)
            .filter(|number| *number.value() > 0.0)
            .map(Self)
    }
}

/// Reads the union of a number and `VariableStringDType`, whose pattern is
/// an `NCName`'s and whose whitespace is kept, so the name is not trimmed.
fn number_or_variable<T: FromText>(text: &str) -> Option<NumberOrVariable<T>> {
    Lexical::from_text(text)
        .map(NumberOrVariable::Number)
        .or_else(|| text.parse().ok().map(NumberOrVariable::Variable))
}

/// The sign and digits of an integer's text, with surrounding whitespace
/// collapsed: whether it is negative, and its digits.
pub(crate) fn signed_digits(text: &str) -> Option<(bool, &str)> {
    let text = trimmed(text);
    let (negative, digits) = match text.strip_prefix('-') {
        Some(digits) => (true, digits),
        None => (false, text.strip_prefix('+').unwrap_or(text)),
    };
    (!digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit()))
        .then_some((negative, digits))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lexical_values_keep_their_text() {
        let one = Lexical::<f64>::from_text("1.0").expect("the text is a double");
        assert_eq!(one.text(), "1.0");
        assert!((one.value() - 1.0).abs() < f64::EPSILON);
        assert_ne!(
            one,
            Lexical::<f64>::from_text("1").expect("the text is a double")
        );
        assert_eq!(Lexical::new(f64::NEG_INFINITY).text(), "-INF");
    }

    #[test]
    fn a_variable_named_for_a_number_keeps_no_whitespace() {
        let read = NumberOrVariable::<i64>::from_text;
        assert_eq!(
            read("places"),
            Some(NumberOrVariable::Variable(Identifier::from_static(
                "places"
            )))
        );
        assert_eq!(read(" places"), None);
        assert!(
            matches!(read(" 3 "), Some(NumberOrVariable::Number(number)) if *number.value() == 3)
        );
        assert!(matches!(
            NumberOrVariable::<f64>::from_text("NaN"),
            Some(NumberOrVariable::Number(number)) if number.value().is_nan()
        ));
    }
}
