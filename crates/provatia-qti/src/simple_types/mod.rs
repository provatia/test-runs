//! Simple types of the QTI 3.0.1 binding: identifiers, lists of them, and
//! references to IDs; languages; numbers and booleans that keep the text
//! they were written as, decimals among them; numbers that a variable or an
//! identifier may give instead; media types; shapes and their coordinates;
//! the images of a `srcset`; views; attributes kept as written; and the
//! definition of enumerations.
//!
//! The binding's types read their text as XML Schema does: whitespace is
//! the four characters XML names so (space, tab, carriage return, and line
//! feed), and a token type ignores it around the token.

mod enumeration;
mod identifier;
mod number;
mod shape;
pub(crate) mod srcset;
mod view;

pub(crate) use enumeration::qti_enumeration;
pub use identifier::{IdReferences, Identifier, IdentifierError, Identifiers};
pub(crate) use identifier::{is_name_continuation, is_ncname};
pub use number::{Canonical, Decimal, IntOrIdentifier, Lexical, NumberOrVariable, parse_double};
pub(crate) use number::{NonNegative, Positive, Sealed, signed_digits};
pub use shape::{Coords, Shape};
pub use view::{View, Views};

use std::fmt;
use std::str::FromStr;
use std::sync::Arc;
use thiserror::Error;

use crate::xml;

/// A value read from the text of an attribute or of a simple element.
pub(crate) trait FromText: Sized {
    /// What a valid text looks like, completing "expected ...".
    const EXPECTED: &'static str;

    fn from_text(text: &str) -> Option<Self>;
}

/// An attribute in another namespace, or one an element accepts without
/// declaring it, kept as written. Reading keeps none that would run script
/// in the candidate's browser (interpretation INT-003 of the conformance
/// suite).
///
/// ```
/// use provatia_qti::{AssessmentItem, content::{Block, BlockStatic, HtmlBlock}};
///
/// // The item of `doc/mars-item.xml`, whose paragraph carries
/// // data-planet="4" and data-moons="2".
/// # let item = AssessmentItem::read(include_str!(concat!(
/// #     env!("CARGO_MANIFEST_DIR"),
/// #     "/doc/mars-item.xml"
/// # )))?;
/// let first = item.item_body.and_then(|body| body.content.into_iter().next());
/// let Some(Block::Static(BlockStatic::Html(HtmlBlock::P(p)))) = first else {
///     panic!("the body holds a paragraph")
/// };
/// let [planet, moons] = &p.attributes.extensions[..] else { panic!("the paragraph has two") };
/// assert_eq!(planet.namespace, None);
/// assert_eq!((planet.name.as_str(), planet.value.as_str()), ("data-planet", "4"));
/// assert_eq!((moons.name.as_str(), moons.value.as_str()), ("data-moons", "2"));
/// # Ok::<(), provatia_qti::DocumentError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtensionAttribute {
    /// The attribute's namespace, or `None` for an unqualified attribute.
    pub namespace: Option<Arc<str>>,
    /// The attribute's local name.
    pub name: String,
    /// The attribute's value.
    pub value: String,
}

/// A value outside one of QTI's vocabularies, as the use of a rubric block
/// or the support of a catalog card: `ext:` followed by one or more ASCII
/// letters, digits, `_`, `.`, or `-`, the pattern
/// `(ext:)[a-zA-Z0-9_\.\-]+` of `UseExtensionStringDType` and
/// `SupportExtStringDType`.
///
/// ```
/// use provatia_qti::AssessmentTest;
/// use provatia_qti::content::RubricUse;
///
/// # let text = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/doc/planets-test.xml"));
/// let text = text.replace(r#"<qti-test-part "#, r#"<qti-rubric-block view="candidate" use="ext:briefing"><qti-content-body><p>Read each question twice.</p></qti-content-body></qti-rubric-block><qti-test-part "#);
/// let test = AssessmentTest::read(&text)?;
/// let Some(RubricUse::Extension(extension)) = &test.rubric_blocks[0].rubric_use else {
///     panic!("the block has an extension use")
/// };
/// assert_eq!(extension.as_str(), "ext:briefing");
/// # Ok::<(), provatia_qti::DocumentError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtensionName(String);

impl ExtensionName {
    /// The value as written, `ext:` included.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The value without its `ext:`, which every value starts with.
    pub(crate) fn name(&self) -> &str {
        self.0.strip_prefix("ext:").unwrap_or_default()
    }
}

impl fmt::Display for ExtensionName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl FromText for ExtensionName {
    const EXPECTED: &'static str = "ext: followed by letters, digits, _, ., or -";

    fn from_text(text: &str) -> Option<Self> {
        let name = text.strip_prefix("ext:")?;
        (!name.is_empty()
            && name
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.' | b'-')))
        .then(|| Self(text.to_owned()))
    }
}

/// A media type such as `text/css`: two parts separated by `/`, each made of
/// ASCII characters other than `()<>@,;:\"/[]?=`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MimeType(String);

impl MimeType {
    /// The media type as written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for MimeType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl FromStr for MimeType {
    type Err = MimeTypeError;

    /// Accepts what a `type` attribute takes: a type and a subtype separated
    /// by `/`, each a `token` of RFC 2045, section 5.1: visible ASCII
    /// characters other than its `tspecials` (interpretation INT-094).
    ///
    /// ```
    /// use provatia_qti::{MimeType, MimeTypeError};
    /// assert_eq!("application/pdf".parse::<MimeType>()?.as_str(), "application/pdf");
    /// assert_eq!("pdf".parse::<MimeType>(), Err(MimeTypeError));
    /// assert_eq!("text/plain; charset=utf-8".parse::<MimeType>(), Err(MimeTypeError));
    /// assert_eq!("text/ css".parse::<MimeType>(), Err(MimeTypeError));
    /// # Ok::<(), MimeTypeError>(())
    /// ```
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::from_text(text).ok_or(MimeTypeError)
    }
}

impl FromText for MimeType {
    const EXPECTED: &'static str = "a media type such as text/css";

    fn from_text(text: &str) -> Option<Self> {
        let part = |part: &str| {
            !part.is_empty()
                && part.chars().all(|character| {
                    character.is_ascii_graphic() && !"()<>@,;:\\\"/[]?=".contains(character)
                })
        };
        let (kind, subtype) = text.split_once('/')?;
        (part(kind) && part(subtype)).then(|| Self(text.to_owned()))
    }
}

/// The language `xml:lang` gives content: an `xs:language`, a tag such as
/// `en-GB`, whose lexical space XML Schema Part 2, section 3.3.3, gives as
/// the pattern `[a-zA-Z]{1,8}(-[a-zA-Z0-9]{1,8})*`, or the empty string,
/// which undeclares the language the content inherits (the XML namespace's
/// schema, `xml.xsd`). It keeps the text it was written as.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Language(String);

impl Language {
    /// The language as written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Language {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl FromStr for Language {
    type Err = LanguageError;

    /// Accepts a language tag as `xs:language` writes one, and not the empty
    /// string, which names no language.
    ///
    /// ```
    /// use provatia_qti::{Language, LanguageError};
    /// assert_eq!("zh-Hans-CN".parse::<Language>()?.as_str(), "zh-Hans-CN");
    /// assert_eq!("".parse::<Language>(), Err(LanguageError));
    /// assert_eq!("in Arabic".parse::<Language>(), Err(LanguageError));
    /// # Ok::<(), LanguageError>(())
    /// ```
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        if is_language_tag(text) {
            Ok(Self(text.to_owned()))
        } else {
            Err(LanguageError)
        }
    }
}

impl FromText for Language {
    const EXPECTED: &'static str = "a language tag such as en-GB, or nothing";

    fn from_text(text: &str) -> Option<Self> {
        (text.is_empty() || is_language_tag(trimmed(text))).then(|| Self(text.to_owned()))
    }
}

/// The text is not a language tag of the form `xml:lang` takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("not a language tag such as en-GB")]
pub struct LanguageError;

/// The text is not a media type of the form QTI writes, two parts separated
/// by `/`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("not a media type")]
pub struct MimeTypeError;

/// Text as written: any string.
impl FromText for String {
    const EXPECTED: &'static str = "text";

    fn from_text(text: &str) -> Option<Self> {
        Some(text.to_owned())
    }
}

/// An `xs:boolean`, which [`parse_boolean`] reads.
impl FromText for bool {
    const EXPECTED: &'static str = "true, false, 1, or 0";

    fn from_text(text: &str) -> Option<Self> {
        parse_boolean(text)
    }
}

/// Reads an `xs:boolean`: `true` or `1`, or `false` or `0`, with
/// surrounding whitespace collapsed.
///
/// ```
/// assert_eq!(provatia_qti::parse_boolean(" 1\n"), Some(true));
/// assert_eq!(provatia_qti::parse_boolean("TRUE"), None);
/// ```
#[must_use]
pub fn parse_boolean(text: &str) -> Option<bool> {
    match trimmed(text) {
        "true" | "1" => Some(true),
        "false" | "0" => Some(false),
        _ => None,
    }
}

/// A list of media types, separated by whitespace.
impl FromText for Vec<MimeType> {
    const EXPECTED: &'static str = "a space-separated list of media types such as image/png";

    fn from_text(text: &str) -> Option<Self> {
        list(text)
    }
}

/// `text` without the XML whitespace around it.
pub(crate) fn trimmed(text: &str) -> &str {
    text.trim_matches(xml::is_whitespace)
}

/// The tokens of a list type: the runs of `text` between XML whitespace.
pub(crate) fn tokens(text: &str) -> impl Iterator<Item = &str> {
    text.split(xml::is_whitespace)
        .filter(|token| !token.is_empty())
}

/// Writes `items` separated by single spaces, the form of a list type.
pub(crate) fn write_list(f: &mut fmt::Formatter<'_>, items: &[impl fmt::Display]) -> fmt::Result {
    for (index, item) in items.iter().enumerate() {
        if index > 0 {
            f.write_str(" ")?;
        }
        write!(f, "{item}")?;
    }
    Ok(())
}

/// The items of a list type, each read from one of the tokens of `text`.
fn list<T: FromText>(text: &str) -> Option<Vec<T>> {
    tokens(text).map(T::from_text).collect()
}

/// Whether `tag` is an `xs:language`, whose lexical space XML Schema Part 2,
/// section 3.3.3, gives as the pattern `[a-zA-Z]{1,8}(-[a-zA-Z0-9]{1,8})*`.
pub(crate) fn is_language_tag(tag: &str) -> bool {
    let mut subtags = tag.split('-');
    let primary = subtags.next().unwrap_or_default();
    let is_subtag = |subtag: &str, character: fn(&char) -> bool| {
        (1..=8).contains(&subtag.len()) && subtag.chars().all(|c| character(&c))
    };
    is_subtag(primary, char::is_ascii_alphabetic)
        && subtags.all(|subtag| is_subtag(subtag, char::is_ascii_alphanumeric))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_language_is_a_language_tag_or_nothing() {
        for tag in [
            "en",
            "en-GB",
            "zh-Hant-TW",
            " fr ",
            "",
            "x-klingon",
            "abcdefgh-12345678",
        ] {
            let language = Language::from_text(tag).expect("the tag is an xs:language");
            assert_eq!(language.as_str(), tag);
        }
        for tag in [
            "en_GB",
            "e n",
            "abcdefghi",
            "en-",
            "-GB",
            "1en",
            "en-123456789",
            "ü",
        ] {
            assert_eq!(Language::from_text(tag), None, "{tag}");
        }
    }

    #[test]
    fn a_language_outside_the_lexical_space_is_rejected_where_it_is() {
        let error = crate::AssessmentItem::read(
            "<qti-assessment-item xmlns=\"http://www.imsglobal.org/xsd/imsqtiasi_v3p0\" identifier=\"i\" title=\"t\" time-dependent=\"false\">\n<qti-item-body><p xml:lang=\"en_GB\">Mars</p></qti-item-body></qti-assessment-item>",
        )
        .expect_err("the language is not an xs:language");
        assert_eq!(
            error.to_string(),
            "2:19: attribute xml:lang of p is \"en_GB\"; expected a language tag such as en-GB, or nothing"
        );
    }

    #[test]
    fn whitespace_is_xml_whitespace_only() {
        assert_eq!(bool::from_text("\u{A0}1"), None);
        assert_eq!(i64::from_text("1\u{2003}"), None);
        assert_eq!(f64::from_text("\u{85}1.5"), None);
        assert_eq!(Identifier::from_text("\u{A0}A"), None);
        assert_eq!(
            Identifiers::from_text("A\u{A0}B"),
            None,
            "a no-break space joins two names into one, which is no identifier"
        );
        assert_eq!(
            Identifiers::from_text("\r\nA\tB "),
            Some(Identifiers(vec![
                Identifier::from_static("A"),
                Identifier::from_static("B")
            ]))
        );
    }

    #[test]
    fn simple_types_read_their_xsd_lexical_spaces() {
        assert_eq!(
            Identifier::from_text(" \tRESPONSE\n"),
            Some(Identifier::from_static("RESPONSE"))
        );
        assert_eq!(Identifier::from_text("RES PONSE"), None);
        assert_eq!(bool::from_text(" 1 "), Some(true));
        assert_eq!(bool::from_text("TRUE"), None);
        assert_eq!(i64::from_text("+42"), Some(42));
        assert_eq!(i64::from_text("-0"), Some(0));
        for text in ["4.2", "", "+", "-", "+-1", "1_000", "\u{661}"] {
            assert_eq!(i64::from_text(text), None, "{text}");
        }
        assert_eq!(i64::from_text("-9223372036854775808"), Some(i64::MIN));
        assert_eq!(i64::from_text("9223372036854775808"), None);
        assert_eq!(i32::from_text(" -2147483648"), Some(i32::MIN));
        assert_eq!(i32::from_text("2147483648"), None);
        assert_eq!(u64::from_text("-1"), None);
        assert_eq!(u64::from_text("-0"), Some(0));
        assert_eq!(u64::from_text("18446744073709551615"), Some(u64::MAX));
        assert_eq!(f64::from_text("1e3"), Some(1000.0));
        assert_eq!(f64::from_text("-INF"), Some(f64::NEG_INFINITY));
        assert_eq!(f64::from_text("+INF"), None);
        assert!(Language::from_text("").is_some());
        assert!(Language::from_text(" ").is_none());
        assert_eq!(f64::from_text("inf"), None);
        assert_eq!(f64::from_text("."), None);
        assert!(f64::from_text("NaN").is_some_and(f64::is_nan));
    }
}
