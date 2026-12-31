//! Values of variables during a session.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use unicase::UniCase;
use unicode_normalization::{UnicodeNormalization, is_nfc};

use crate::diagnostics::excerpt;
use crate::element::read::{Read, Reporter};
use crate::simple_types::FromText;
use crate::xml::Element;
use crate::{
    BaseType, Canonical, Cardinality, Identifier, Lexical, MimeType, OutcomeDeclaration, Pair,
    Point,
};

/// One value of a base type.
#[derive(Debug, Clone, PartialEq)]
pub enum Single {
    /// A truth value, `true` or `false`.
    Boolean(bool),
    /// A pair of identifiers from a source to a destination.
    DirectedPair(Pair),
    /// A length of time in seconds.
    Duration(f64),
    /// A file, held by reference.
    File(File),
    /// A double-precision number.
    Float(f64),
    /// An identifier, such as a choice's, in the lexical space of an XML
    /// `NCName`.
    Identifier(Identifier),
    /// A whole number.
    Integer(i64),
    /// An unordered pair of identifiers.
    Pair(Pair),
    /// A point of a graphic.
    Point(Point),
    /// A string of characters; an empty one is NULL.
    String(String),
    /// A URI, kept as written.
    Uri(String),
}

impl Single {
    /// Reads the text of a value of `base_type` whose type is an
    /// `xs:string`, as a `qti-base-value` or a lookup table's `target-value`
    /// and `default-value` write it: a string's value is the text as written.
    /// A file cannot be written as text, so a `file` value is never read.
    ///
    /// # Errors
    ///
    /// Returns the form a value of `base_type` takes, completing "expected
    /// ...", when `text` is not one.
    pub fn parse_as_written(base_type: BaseType, text: &str) -> Result<Self, &'static str> {
        fn read<T: FromText>(text: &str, single: fn(T) -> Single) -> Result<Single, &'static str> {
            T::from_text(text).map(single).ok_or(T::EXPECTED)
        }
        match base_type {
            BaseType::Boolean => read(text, Single::Boolean),
            BaseType::DirectedPair => read(text, Single::DirectedPair),
            BaseType::Duration => read(text, Single::Duration),
            BaseType::File => Err(
                "no value: a file cannot be written as the text of a value (interpretation INT-022)",
            ),
            BaseType::Float => read(text, Single::Float),
            BaseType::Identifier => read(text, Single::Identifier),
            BaseType::Integer => read(text, Single::Integer),
            BaseType::Pair => read(text, Single::Pair),
            BaseType::Point => read(text, Single::Point),
            BaseType::String => Ok(Single::String(text.to_owned())),
            BaseType::Uri => Ok(Single::Uri(text.to_owned())),
        }
    }

    /// Reads the text of a value of `base_type` whose type is an
    /// `xs:normalizedString`, as a `qti-value` or the `map-key` of a
    /// `qti-map-entry` writes it: as [`Single::parse_as_written`] does, once
    /// each tab, line feed, and carriage return is a space (XML Schema Part
    /// 2, section 4.3.6).
    ///
    /// # Errors
    ///
    /// As [`Single::parse_as_written`].
    pub fn parse(base_type: BaseType, text: &str) -> Result<Self, &'static str> {
        Self::parse_as_written(base_type, &text.replace(['\t', '\n', '\r'], " "))
    }

    /// Reads `text`, the content of `element`, as a value of `base_type`, by
    /// `parse`.
    pub(crate) fn read(
        reporter: &mut Reporter,
        element: &Element,
        base_type: BaseType,
        text: &str,
        parse: fn(BaseType, &str) -> Result<Self, &'static str>,
    ) -> Read<Lexical<Self>> {
        match parse(base_type, text) {
            Ok(value) => Ok(Lexical::read_as(text, value)),
            Err(expected) => reporter.reject(
                element.position,
                format!(
                    "{} of base type {base_type} is \"{}\"; expected {expected}",
                    element.qualified,
                    excerpt(text)
                ),
            ),
        }
    }

    /// The base type of the value.
    #[must_use]
    pub fn base_type(&self) -> BaseType {
        match self {
            Single::Boolean(_) => BaseType::Boolean,
            Single::DirectedPair(_) => BaseType::DirectedPair,
            Single::Duration(_) => BaseType::Duration,
            Single::File(_) => BaseType::File,
            Single::Float(_) => BaseType::Float,
            Single::Identifier(_) => BaseType::Identifier,
            Single::Integer(_) => BaseType::Integer,
            Single::Pair(_) => BaseType::Pair,
            Single::Point(_) => BaseType::Point,
            Single::String(_) => BaseType::String,
            Single::Uri(_) => BaseType::Uri,
        }
    }

    /// Whether two values are the same value, as `qti-match` compares them:
    /// a pair matches the same identifiers in either order.
    #[must_use]
    pub fn matches(&self, other: &Single) -> bool {
        self.match_key()
            .is_some_and(|key| other.match_key() == Some(key))
    }

    /// The value as `qti-match` compares it: two values match exactly when
    /// their keys are equal. A pair's identifiers are in order, and a zero
    /// of either sign is one zero. A string is [`as_seen`]. NaN matches
    /// nothing, so it has no key.
    #[must_use]
    pub fn match_key(&self) -> Option<MatchKey<'_>> {
        let number = |value: f64| (!value.is_nan()).then(|| (value + 0.0).to_bits());
        Some(match self {
            Single::Boolean(value) => MatchKey::Boolean(*value),
            Single::DirectedPair(pair) => MatchKey::DirectedPair(&pair.first, &pair.second),
            Single::Duration(value) => MatchKey::Duration(number(*value)?),
            Single::File(file) => MatchKey::File(&file.reference),
            Single::Float(value) => MatchKey::Float(number(*value)?),
            Single::Identifier(value) => MatchKey::Identifier(value),
            Single::Integer(value) => MatchKey::Integer(*value),
            Single::Pair(pair) => MatchKey::Pair(
                (&pair.first).min(&pair.second),
                (&pair.first).max(&pair.second),
            ),
            Single::Point(point) => MatchKey::Point(point.x, point.y),
            Single::String(value) => MatchKey::String(as_seen(value)),
            Single::Uri(value) => MatchKey::Uri(value),
        })
    }
}

/// The text a result document and a CAT engine are given: a pair or a point as
/// its two parts separated by a space, a duration as its seconds, and a file
/// as the caller's reference to its octets.
impl fmt::Display for Single {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Single::Boolean(value) => value.fmt(f),
            Single::DirectedPair(pair) | Single::Pair(pair) => pair.fmt(f),
            Single::Duration(number) | Single::Float(number) => f.write_str(&number.canonical()),
            Single::File(file) => file.reference.fmt(f),
            Single::Identifier(identifier) => identifier.fmt(f),
            Single::Integer(value) => value.fmt(f),
            Single::Point(point) => point.fmt(f),
            Single::String(value) | Single::Uri(value) => value.fmt(f),
        }
    }
}

impl Canonical for Single {}

/// A file a candidate gave, which its caller stores: QTI's `file` value is
/// "any sequence of octets (bytes) qualified by a content-type and an
/// optional filename" (QTI 3.0.1 information model, section 8.14), and the
/// runtime holds the qualifiers with a reference to the octets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct File {
    /// The caller's name for the stored octets. Two files match, as
    /// `qti-match` compares them, when their references are equal.
    pub reference: String,
    /// The media type of the octets.
    pub media_type: MimeType,
    /// The name given to the file, such as by the candidate who uploaded it.
    pub name: Option<String>,
}

/// The value of a variable: NULL, one value, or a container of values.
#[derive(Debug, Clone, PartialEq)]
pub enum VariableValue {
    /// No value. Empty containers and empty strings are NULL too.
    Null,
    /// The value of a variable of single cardinality.
    Single(Single),
    /// An unordered collection of values of one base type.
    Multiple(Vec<Single>),
    /// An ordered collection of values of one base type.
    Ordered(Vec<Single>),
    /// Named fields, each holding one value of its own base type.
    Record(Vec<(Identifier, Single)>),
}

impl VariableValue {
    /// The value as a variable holds it: NULL as [`VariableValue::Null`], and
    /// a zero without its sign (interpretation INT-119 of the conformance
    /// suite).
    #[must_use]
    pub fn normalized(mut self) -> Self {
        if self.is_null() {
            return VariableValue::Null;
        }
        let without_sign = |single: &mut Single| {
            if let Single::Float(number) | Single::Duration(number) = single {
                *number += 0.0;
            }
        };
        match &mut self {
            VariableValue::Null => {}
            VariableValue::Single(single) => without_sign(single),
            VariableValue::Multiple(values) | VariableValue::Ordered(values) => {
                values.iter_mut().for_each(without_sign);
            }
            VariableValue::Record(fields) => {
                for (_, single) in fields {
                    without_sign(single);
                }
            }
        }
        self
    }

    /// Whether the value is NULL: [`VariableValue::Null`], an empty
    /// container, or an empty string.
    #[must_use]
    pub fn is_null(&self) -> bool {
        match self {
            VariableValue::Null => true,
            VariableValue::Single(Single::String(text)) => text.is_empty(),
            VariableValue::Single(_) => false,
            VariableValue::Multiple(values) | VariableValue::Ordered(values) => values.is_empty(),
            VariableValue::Record(fields) => fields.is_empty(),
        }
    }

    /// The values held, in order: none for NULL, and the fields' values
    /// for a record.
    pub fn singles(&self) -> impl Iterator<Item = &Single> {
        self.entries().map(|(_, single)| single)
    }

    /// The values held, as [`VariableValue::singles`] gives them, each with
    /// its field when the value is a record.
    ///
    /// ```
    /// use provatia_qti::{Canonical, Identifier, Single, VariableValue};
    ///
    /// let field = Identifier::from_static("seconds");
    /// let record = VariableValue::Record(vec![(field.clone(), Single::Duration(60.0))]);
    /// let entries: Vec<_> = record
    ///     .entries()
    ///     .map(|(field, single)| (field, single.canonical()))
    ///     .collect();
    /// assert_eq!(entries, [(Some(&field), "60".to_owned())]);
    /// ```
    pub fn entries(&self) -> impl Iterator<Item = (Option<&Identifier>, &Single)> {
        let (one, many, fields): (Option<&Single>, &[Single], &[(Identifier, Single)]) = match self
        {
            VariableValue::Null => (None, &[], &[]),
            VariableValue::Single(single) => (Some(single), &[], &[]),
            VariableValue::Multiple(values) | VariableValue::Ordered(values) => (None, values, &[]),
            VariableValue::Record(fields) => (None, &[], fields),
        };
        one.into_iter()
            .chain(many)
            .map(|single| (None, single))
            .chain(fields.iter().map(|(field, single)| (Some(field), single)))
    }

    /// The cardinality of the value, or `None` for NULL, which has none of
    /// its own.
    #[must_use]
    pub fn cardinality(&self) -> Option<Cardinality> {
        match self {
            VariableValue::Null => None,
            VariableValue::Single(_) => Some(Cardinality::Single),
            VariableValue::Multiple(_) => Some(Cardinality::Multiple),
            VariableValue::Ordered(_) => Some(Cardinality::Ordered),
            VariableValue::Record(_) => Some(Cardinality::Record),
        }
    }

    /// The base type of the value, or `None` for NULL and for a record, whose
    /// fields each have their own.
    #[must_use]
    pub fn base_type(&self) -> Option<BaseType> {
        match self {
            VariableValue::Null | VariableValue::Record(_) => None,
            VariableValue::Single(_) | VariableValue::Multiple(_) | VariableValue::Ordered(_) => {
                self.singles().next().map(Single::base_type)
            }
        }
    }

    /// Whether the value has a cardinality and base type a variable
    /// declared with `cardinality` and `base_type` can hold.
    /// [`VariableValue::Null`] fits any variable, and a record that repeats a
    /// field name fits none.
    #[must_use]
    pub fn fits(&self, cardinality: Cardinality, base_type: Option<BaseType>) -> bool {
        let shape = match (self, cardinality) {
            (VariableValue::Null, _) => return true,
            (VariableValue::Record(fields), Cardinality::Record) => {
                return repeated_field(fields).is_none();
            }
            (VariableValue::Single(_), Cardinality::Single)
            | (VariableValue::Multiple(_), Cardinality::Multiple)
            | (VariableValue::Ordered(_), Cardinality::Ordered) => true,
            _ => false,
        };
        shape
            && self
                .singles()
                .all(|single| Some(single.base_type()) == base_type)
    }

    /// The value, normalized, when it fits `cardinality` and `base_type`,
    /// and NULL otherwise, since setting a value converts no base type to
    /// another (QTI 3.0.1 information model, section 6.39.4).
    #[must_use]
    pub fn fitted(self, cardinality: Cardinality, base_type: Option<BaseType>) -> Self {
        if self.fits(cardinality, base_type) {
            self.normalized()
        } else {
            VariableValue::Null
        }
    }

    /// `qti-match`: whether two values are the same value, or `None` when
    /// either is NULL, an empty string or container included (QTI 3.0.1
    /// information model, section 2.11.3.28). A multiple container matches
    /// another holding the same values the same number of times, in any
    /// order; a record matches one with the same fields holding matching
    /// values, and one that repeats a field name matches nothing.
    #[must_use]
    pub fn matches<'v>(&'v self, other: &'v VariableValue) -> Option<bool> {
        if self.is_null() || other.is_null() {
            return None;
        }
        match (self, other) {
            (VariableValue::Single(a), VariableValue::Single(b)) => Some(a.matches(b)),
            (VariableValue::Ordered(a), VariableValue::Ordered(b)) => {
                Some(a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.matches(y)))
            }
            (VariableValue::Multiple(a), VariableValue::Multiple(b)) => Some(
                a.len() == b.len() && sorted_keys(a).is_some_and(|x| sorted_keys(b) == Some(x)),
            ),
            (VariableValue::Record(a), VariableValue::Record(b)) => {
                let fields = |record: &'v [(Identifier, Single)]| {
                    record
                        .iter()
                        .map(|(name, value)| (name, value))
                        .collect::<BTreeMap<_, _>>()
                };
                let (a_fields, b_fields) = (fields(a), fields(b));
                Some(
                    a_fields.len() == a.len()
                        && b_fields.len() == b.len()
                        && a_fields.len() == b_fields.len()
                        && a_fields.iter().all(|(name, value)| {
                            b_fields.get(name).is_some_and(|other| value.matches(other))
                        }),
                )
            }
            _ => Some(false),
        }
    }

    /// The value of a declaration's `qti-value` children, with the
    /// declaration's cardinality.
    pub fn from_declared(cardinality: Cardinality, values: &[crate::Value]) -> Self {
        let singles = || values.iter().map(|value| value.value.value().clone());
        match cardinality {
            Cardinality::Single => singles()
                .next()
                .map_or(VariableValue::Null, VariableValue::Single),
            Cardinality::Multiple => VariableValue::Multiple(singles().collect()),
            Cardinality::Ordered => VariableValue::Ordered(singles().collect()),
            Cardinality::Record => VariableValue::Record(
                values
                    .iter()
                    .filter_map(|value| {
                        Some((value.field_identifier.clone()?, value.value.value().clone()))
                    })
                    .collect(),
            ),
        }
        .normalized()
    }
}

/// The first field name `fields`, the fields of a record, repeats.
pub(crate) fn repeated_field<T>(fields: &[(Identifier, T)]) -> Option<&Identifier> {
    let mut names = BTreeSet::new();
    fields
        .iter()
        .map(|(name, _)| name)
        .find(|name| !names.insert(*name))
}

/// The values outcome variables start with, by identifier: each declared
/// default, or else NULL, or 0 for a numeric outcome of single cardinality.
#[must_use]
pub fn initial_values(declarations: &[OutcomeDeclaration]) -> BTreeMap<Identifier, VariableValue> {
    declarations
        .iter()
        .map(|declaration| {
            let default = declaration
                .default_value
                .as_ref()
                .map_or(VariableValue::Null, |default| {
                    VariableValue::from_declared(declaration.cardinality, &default.values)
                });
            (
                declaration.identifier.clone(),
                initial_value(declaration.cardinality, declaration.base_type, default),
            )
        })
        .collect()
}

/// The value an outcome starts with: `default`, or else NULL, or 0 for a
/// numeric outcome of single cardinality.
#[must_use]
pub fn initial_value(
    cardinality: Cardinality,
    base_type: Option<BaseType>,
    default: VariableValue,
) -> VariableValue {
    if !default.is_null() || cardinality != Cardinality::Single {
        return default;
    }
    match base_type {
        Some(BaseType::Integer) => VariableValue::Single(Single::Integer(0)),
        Some(BaseType::Float) => VariableValue::Single(Single::Float(0.0)),
        _ => VariableValue::Null,
    }
}

/// `text` in Unicode Normalization Form C: some keyboards give a letter and
/// its accent as two characters, which look like the one character others give
/// (interpretation INT-122).
///
/// ```
/// assert_eq!(provatia_qti::composed("Hue\u{302}\u{301}"), "Huế");
/// ```
#[must_use]
pub fn composed(text: &str) -> Cow<'_, str> {
    if is_nfc(text) {
        Cow::Borrowed(text)
    } else {
        Cow::Owned(text.nfc().collect())
    }
}

/// `text`, [`composed`], without the characters that show nothing, such as the
/// soft hyphen of a page that a word was copied from (interpretation INT-121).
#[must_use]
pub fn shown(text: &str) -> Cow<'_, str> {
    if !text.contains(is_unseen) {
        return composed(text);
    }
    let mut shown = String::with_capacity(text.len());
    for character in text.chars() {
        let joins = matches!(character, '\u{200C}' | '\u{200D}') && shown.ends_with(is_joined);
        if joins || !is_unseen(character) {
            shown.push(character);
        }
    }
    Cow::Owned(shown.nfc().collect())
}

/// Whether `character` has no look of its own, of what Unicode names
/// `Default_Ignorable_Code_Point`: a joiner changes that of the letters beside
/// it, where they are joined at all.
fn is_unseen(character: char) -> bool {
    matches!(
        character,
        '\u{AD}'
            | '\u{61C}'
            | '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{206F}'
            | '\u{FEFF}'
    )
}

/// Whether `letter` is of a script without capitals: that of Persian or Hindi
/// joins its letters, and none with capitals does.
fn is_joined(letter: char) -> bool {
    !letter.is_ascii() && !letter.is_lowercase() && !letter.is_uppercase()
}

/// `text` in the form strings are compared in: as it is [`shown`], without the
/// white space around it, and with one plain space for that between two words,
/// but for the ideographic space, which is as wide as a letter (interpretation
/// INT-121).
///
/// ```
/// let copied = " Olympus\u{A0} Mo\u{AD}ns\n";
/// assert_eq!(provatia_qti::as_seen(copied), "Olympus Mons");
/// ```
#[must_use]
pub fn as_seen(text: &str) -> String {
    let shown = shown(text);
    let words = shown
        .trim()
        .split(|character: char| character.is_whitespace() && character != '\u{3000}');
    let words: Vec<_> = words.filter(|word| !word.is_empty()).collect();
    words.join(" ")
}

/// `text` in the form strings are compared in where case does not count: two
/// strings have one form when they are a canonical caseless match (The
/// Unicode Standard, section 3.13, D145; interpretation INT-134) [`as_seen`],
/// and the form is [`composed`], so that a letter is no part of the same
/// letter with an accent.
#[must_use]
pub fn case_folded(text: &str) -> String {
    let decomposed: String = as_seen(text).nfd().collect();
    UniCase::unicode(decomposed)
        .to_folded_case()
        .nfc()
        .collect()
}

/// A single value as `qti-match` compares it; see [`Single::match_key`].
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum MatchKey<'v> {
    /// A boolean.
    Boolean(bool),
    /// A directed pair: its source, then its destination.
    DirectedPair(&'v Identifier, &'v Identifier),
    /// A duration, by the bits of its seconds.
    Duration(u64),
    /// A file, by its octets' reference.
    File(&'v str),
    /// A float, by its bits.
    Float(u64),
    /// An identifier.
    Identifier(&'v Identifier),
    /// An integer.
    Integer(i64),
    /// A pair, its identifiers in order.
    Pair(&'v Identifier, &'v Identifier),
    /// A point.
    Point(i64, i64),
    /// A string, [`as_seen`].
    String(String),
    /// A URI.
    Uri(&'v str),
}

/// The keys of `values`, sorted, or `None` if one is NaN, which matches
/// nothing.
fn sorted_keys(values: &[Single]) -> Option<Vec<MatchKey<'_>>> {
    let mut keys = values
        .iter()
        .map(Single::match_key)
        .collect::<Option<Vec<_>>>()?;
    keys.sort_unstable();
    Some(keys)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_base_type_reads_its_lexical_form() {
        for (base_type, text, canonical) in [
            (BaseType::Boolean, "1", "true"),
            (BaseType::DirectedPair, "A\nB", "A B"),
            (BaseType::Duration, "12.5", "12.5"),
            (BaseType::Float, "1.0", "1"),
            (BaseType::Identifier, " ChoiceA ", "ChoiceA"),
            (BaseType::Integer, "-7", "-7"),
            (BaseType::Pair, "A B", "A B"),
            (BaseType::Point, "10 20", "10 20"),
            (BaseType::String, "any text", "any text"),
            (
                BaseType::Uri,
                "https://example.org/a",
                "https://example.org/a",
            ),
        ] {
            let value = Single::parse(base_type, text).expect("the text is of its base type");
            assert_eq!(
                (value.base_type(), value.canonical().as_str()),
                (base_type, canonical)
            );
        }
        for (base_type, text, expected) in [
            (BaseType::Point, "10", Point::EXPECTED),
            (BaseType::Pair, "A 1B", Pair::EXPECTED),
            (BaseType::Integer, "1.5", i64::EXPECTED),
            (
                BaseType::File,
                "x",
                "no value: a file cannot be written as the text of a value (interpretation INT-022)",
            ),
        ] {
            assert_eq!(Single::parse(base_type, text), Err(expected));
        }
    }

    /// The test of interpretation INT-119 of the conformance suite.
    #[test]
    fn a_variable_holds_a_zero_without_its_sign() {
        let (float, duration) = (Single::Float(-0.0), Single::Duration(-0.0));
        let field = Identifier::from_static("floatValue");
        for value in [
            VariableValue::Single(float.clone()),
            VariableValue::Multiple(vec![float.clone()]),
            VariableValue::Ordered(vec![duration]),
            VariableValue::Record(vec![(field, float)]),
        ] {
            let held = value.normalized();
            let written: Vec<_> = held.singles().map(Single::canonical).collect();
            assert_eq!(written, ["0"], "{held:?}");
        }
    }

    /// qti/item-processing#String base value kept as written
    /// qti/item-processing#String value with its whitespace replaced
    #[test]
    fn a_string_keeps_or_replaces_whitespace_as_its_type_states() {
        let text = "a\tb\nc\rd";
        let string = |text: &str| Ok(Single::String(text.to_owned()));
        assert_eq!(Single::parse(BaseType::String, text), string("a b c d"));
        assert_eq!(
            Single::parse_as_written(BaseType::String, text),
            string(text)
        );
    }

    #[test]
    fn a_string_is_seen_without_what_shows_nothing_and_with_what_shapes_its_letters() {
        for (text, seen) in [
            ("", ""),
            (" \n\u{3000}\u{200B} ", ""),
            ("\r\n\tNew\u{A0} \u{2003}York\n", "New York"),
            ("\u{FEFF}Ma\u{AD}rs\u{200E}", "Mars"),
            ("夏目\u{3000}漱石\u{3000}", "夏目\u{3000}漱石"),
            ("Hue\u{302}\u{200B}\u{301}", "Huế"),
            // A joiner parts the letters of Persian, and those of a German
            // word on a page that is set with care.
            ("می\u{200C}خواهم", "می\u{200C}خواهم"),
            ("Auf\u{200C}lage", "Auflage"),
            ("\u{200D}", ""),
        ] {
            assert_eq!(as_seen(text), seen, "{text:?}");
        }
    }

    fn single_identifier(text: &str) -> Single {
        Single::Identifier(text.parse().expect("the text is an identifier"))
    }

    #[test]
    fn match_follows_cardinality() {
        let a_c = VariableValue::Multiple(vec![single_identifier("A"), single_identifier("C")]);
        let c_a = VariableValue::Multiple(vec![single_identifier("C"), single_identifier("A")]);
        assert_eq!(a_c.matches(&c_a), Some(true));
        assert_eq!(
            VariableValue::Ordered(vec![single_identifier("A"), single_identifier("C")]).matches(
                &VariableValue::Ordered(vec![single_identifier("C"), single_identifier("A")])
            ),
            Some(false)
        );
        assert_eq!(
            VariableValue::Multiple(vec![single_identifier("A"), single_identifier("A")])
                .matches(&VariableValue::Multiple(vec![single_identifier("A")])),
            Some(false)
        );
        assert_eq!(
            VariableValue::Single(single_identifier("A")).matches(&VariableValue::Null),
            None
        );
        assert_eq!(
            VariableValue::Ordered(vec![single_identifier("A"), single_identifier("C")]).matches(
                &VariableValue::Ordered(vec![single_identifier("A"), single_identifier("D")])
            ),
            Some(false)
        );
        assert_eq!(
            VariableValue::Single(single_identifier("A"))
                .matches(&VariableValue::Multiple(vec![single_identifier("A")])),
            Some(false),
            "values of two cardinalities"
        );
        let empty = VariableValue::Single(Single::String(String::new()));
        assert_eq!(empty.matches(&empty), None, "an empty string is NULL");
        let moon = VariableValue::Single(Single::String("Io".to_owned()));
        assert_eq!(moon.matches(&empty), None);
        assert_eq!(empty.matches(&moon), None);
        let none = VariableValue::Multiple(Vec::new());
        assert_eq!(none.matches(&none), None, "an empty container is NULL");
    }

    #[test]
    fn match_compares_pairs_numbers_and_records_as_qti_does() {
        let pair = |first, second| {
            Single::Pair(Pair {
                first: Identifier::from_static(first),
                second: Identifier::from_static(second),
            })
        };
        assert!(pair("A", "B").matches(&pair("B", "A")));
        assert!(Single::Float(0.0).matches(&Single::Float(-0.0)));
        assert!(!Single::Float(f64::NAN).matches(&Single::Float(f64::NAN)));
        let nan = VariableValue::Multiple(vec![Single::Float(f64::NAN)]);
        assert_eq!(nan.matches(&nan.clone()), Some(false));

        let record = |fields: &[(&'static str, Single)]| {
            VariableValue::Record(
                fields
                    .iter()
                    .map(|(name, value)| (Identifier::from_static(name), value.clone()))
                    .collect(),
            )
        };
        let planets = record(&[
            ("first", single_identifier("A")),
            ("second", single_identifier("C")),
        ]);
        let reordered = record(&[
            ("second", single_identifier("C")),
            ("first", single_identifier("A")),
        ]);
        let other = record(&[
            ("first", single_identifier("A")),
            ("second", single_identifier("D")),
        ]);
        assert_eq!(planets.matches(&reordered), Some(true));
        assert_eq!(planets.matches(&other), Some(false));
    }

    #[test]
    fn a_record_repeating_a_field_name_matches_nothing_and_fits_no_variable() {
        let record = |fields: &[(&'static str, i64)]| {
            VariableValue::Record(
                fields
                    .iter()
                    .map(|(name, value)| (Identifier::from_static(name), Single::Integer(*value)))
                    .collect(),
            )
        };
        let repeated = record(&[("x", 1), ("x", 1)]);
        let distinct = record(&[("x", 1), ("y", 2)]);
        let (once, other) = (record(&[("x", 1)]), record(&[("x", 1), ("z", 2)]));
        assert_eq!(repeated.matches(&once), Some(false));
        assert_eq!(once.matches(&repeated), Some(false));
        assert_eq!(distinct.matches(&other), Some(false), "other fields");
        assert_eq!(repeated.matches(&distinct), Some(false));
        assert_eq!(distinct.matches(&repeated), Some(false));
        assert_eq!(repeated.matches(&repeated), Some(false));
        assert_eq!(distinct.matches(&distinct), Some(true));
        assert!(!repeated.fits(Cardinality::Record, None));
        assert!(distinct.fits(Cardinality::Record, None));
    }

    #[test]
    fn values_fit_their_declarations() {
        let single = VariableValue::Single(single_identifier("A"));
        assert!(single.fits(Cardinality::Single, Some(BaseType::Identifier)));
        assert!(!single.fits(Cardinality::Multiple, Some(BaseType::Identifier)));
        assert!(!single.fits(Cardinality::Single, Some(BaseType::Float)));
        let mixed = VariableValue::Multiple(vec![single_identifier("A"), Single::Integer(1)]);
        assert!(!mixed.fits(Cardinality::Multiple, Some(BaseType::Identifier)));
        assert!(VariableValue::Null.fits(Cardinality::Ordered, Some(BaseType::Point)));
    }
}
