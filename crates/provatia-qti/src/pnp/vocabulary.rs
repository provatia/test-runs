//! The values of the PNP profile: its vocabularies, colours, and the
//! extension values a vocabulary admits.
//!
//! The profile derives its vocabularies, colours, and extension values from
//! `xs:string`, whose whitespace belongs to the value, so each is read from
//! its exact text.

use std::fmt;

use crate::read::FromText;
use crate::simple_types::qti_enumeration;

qti_enumeration! {
    /// A characteristic of a resource that must not be delivered to the
    /// candidate. The profile prohibits the base vocabulary's `sound` and
    /// `olfactory-hazard` (interpretation INT-009 of the conformance suite).
    Hazard {
        /// A visual pattern that flashes more than three times in any one
        /// second.
        Flashing = "flashing",
        /// A simulation of motion, which may cause nausea.
        MotionSimulation = "motion-simulation",
    }
}

qti_enumeration! {
    /// A single input system sufficient to control a resource.
    InputRequirement {
        /// A keyboard alone.
        FullKeyboardControl = "full-keyboard-control",
        /// A mouse or other pointing device alone.
        FullMouseControl = "full-mouse-control",
    }
}

qti_enumeration! {
    /// How material is read aloud.
    ReadingType {
        /// By a screen reader.
        ScreenReader = "screen-reader",
        /// By the computer's own speech, without a screen reader's
        /// navigation.
        ComputerReadAloud = "computer-read-aloud",
    }
}

qti_enumeration! {
    /// What reading aloud is restricted to.
    RestrictionType {
        /// No restriction.
        Unrestricted = "unrestricted",
        /// One word at a time.
        WordByWord = "word-by-word",
        /// Directions only.
        DirectionsOnly = "directions-only",
        /// Everything but mathematical equations.
        SkipMathEquations = "skip-math-equations",
        /// Everything but chemical equations.
        SkipChemistryEquations = "skip-chemistry-equations",
    }
}

qti_enumeration! {
    /// How speech marks a link.
    LinkIndication {
        /// A spoken code.
        SpeakLink = "speak-link",
        /// A voice other than that of the surrounding text.
        DifferentVoice = "different-voice",
        /// A sound effect.
        SoundEffect = "sound-effect",
        /// No particular mark.
        None = "none",
    }
}

qti_enumeration! {
    /// What speech repeats of the candidate's typing.
    TypingEcho {
        /// Each character.
        Characters = "characters",
        /// Each word.
        Words = "words",
        /// Each character and each word.
        CharactersAndWords = "characters-and-words",
        /// Nothing.
        None = "none",
    }
}

qti_enumeration! {
    /// The kind of braille device.
    DeliveryMode {
        /// A device whose display is refreshed.
        Refreshable = "refreshable",
        /// A device that embosses.
        Embossed = "embossed",
    }
}

qti_enumeration! {
    /// The braille grade of the encoding.
    BrailleGrade {
        /// Grade 1.
        One = "1",
        /// Grade 2.
        Two = "2",
        /// Grade 3.
        Three = "3",
    }
}

qti_enumeration! {
    /// The braille code for text.
    BrailleType {
        /// English Braille American Edition.
        Ebae = "ebae",
        /// Unified English Braille.
        Ueb = "ueb",
    }
}

qti_enumeration! {
    /// The braille code for mathematics.
    MathType {
        /// The Nemeth Braille Code for Mathematics.
        Nemeth = "nemeth",
        /// Unified English Braille.
        Ueb = "ueb",
    }
}

qti_enumeration! {
    /// A generic font face. The profile writes `sans serif` with a space.
    GenericFontFace {
        /// The generic family `serif`.
        Serif = "serif",
        /// The generic family `sans-serif`.
        SansSerif = "sans serif",
        /// The generic family `monospace`.
        Monospaced = "monospaced",
        /// The generic family `cursive`.
        Cursive = "cursive",
        /// The generic family `fantasy`.
        Fantasy = "fantasy",
    }
}

qti_enumeration! {
    /// The kind of calculator made available.
    CalculatorType {
        /// A basic calculator.
        Basic = "basic",
        /// A standard calculator.
        Standard = "standard",
        /// A scientific calculator.
        Scientific = "scientific",
        /// A graphing calculator.
        Graphing = "graphing",
    }
}

/// A value of a vocabulary, or an extension value in its place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Extensible<T> {
    /// A value the vocabulary defines.
    Defined(T),
    /// A value outside the vocabulary.
    Extension(ExtensionValue),
}

impl<T: fmt::Display> fmt::Display for Extensible<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Defined(value) => value.fmt(f),
            Self::Extension(value) => value.fmt(f),
        }
    }
}

impl<T: FromText> FromText for Extensible<T> {
    const EXPECTED: &'static str =
        "a value of the vocabulary, or ext: followed by letters, ., _, or |";

    fn from_text(text: &str) -> Option<Self> {
        T::from_text(text)
            .map(Self::Defined)
            .or_else(|| ExtensionValue::from_text(text).map(Self::Extension))
    }
}

/// A value outside a vocabulary of the profile: `ext:` followed by one or
/// more ASCII letters, `.`, `_`, or `|`. The profile's pattern,
/// `(ext:)[a-z|A-Z|.|_]+`, lists `|` inside its brackets, where it stands
/// for itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtensionValue(String);

impl ExtensionValue {
    /// The value as written, `ext:` included.
    ///
    /// ```
    /// use provatia_qti::pnp::{Extensible, PnpDocument, PnpEntry, Spoken, SpokenSetting, Support};
    ///
    /// let pnp = PnpDocument::read(r#"
    ///     <access-for-all-pnp xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0">
    ///       <spoken>
    ///         <reading-type>computer-read-aloud</reading-type>
    ///         <restriction-type>ext:iowa_reading</restriction-type>
    ///         <link-indication>none</link-indication>
    ///         <typing-echo>none</typing-echo>
    ///       </spoken>
    ///     </access-for-all-pnp>"#)?;
    /// let [PnpEntry::Support(Support::Spoken(Spoken { settings, .. }))] = &pnp.content[..] else {
    ///     panic!("the document holds spoken")
    /// };
    /// let SpokenSetting::RestrictionType(Some(Extensible::Extension(value))) = &settings[1] else {
    ///     panic!("the second setting is an extension value")
    /// };
    /// assert_eq!(value.as_str(), "ext:iowa_reading");
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ExtensionValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl FromText for ExtensionValue {
    const EXPECTED: &'static str = "ext: followed by letters, ., _, or |";

    fn from_text(text: &str) -> Option<Self> {
        let name = text.strip_prefix("ext:")?;
        (!name.is_empty()
            && name
                .bytes()
                .all(|byte| byte.is_ascii_alphabetic() || matches!(byte, b'.' | b'_' | b'|')))
        .then(|| Self(text.to_owned()))
    }
}

/// A colour: `#` followed by three or six hexadecimal digits, as written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HexColor(String);

impl HexColor {
    /// The colour as written, `#` included.
    ///
    /// ```
    /// use provatia_qti::pnp::{LineReader, PnpDocument, PnpEntry, Support};
    ///
    /// let pnp = PnpDocument::read(r##"
    ///     <access-for-all-pnp xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0">
    ///       <line-reader highlight-color="#336699"/>
    ///     </access-for-all-pnp>"##)?;
    /// let [PnpEntry::Support(Support::LineReader(LineReader { highlight_color, .. }))] =
    ///     &pnp.content[..]
    /// else {
    ///     panic!("the document holds a line reader")
    /// };
    /// assert_eq!(highlight_color.as_ref().map(|color| color.as_str()), Some("#336699"));
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for HexColor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl FromText for HexColor {
    const EXPECTED: &'static str = "# followed by three or six hexadecimal digits";

    fn from_text(text: &str) -> Option<Self> {
        let digits = text.strip_prefix('#')?;
        (matches!(digits.len(), 3 | 6) && digits.bytes().all(|byte| byte.is_ascii_hexdigit()))
            .then(|| Self(text.to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vocabulary_values_are_read_from_their_exact_text() {
        assert_eq!(
            GenericFontFace::from_text("sans serif"),
            Some(GenericFontFace::SansSerif)
        );
        assert_eq!(ReadingType::from_text(" screen-reader"), None);
        assert_eq!(BrailleGrade::from_text("2"), Some(BrailleGrade::Two));
        assert_eq!(
            ReadingType::EXPECTED,
            "one of screen-reader or computer-read-aloud"
        );
    }

    #[test]
    fn extension_values_follow_the_pattern_of_the_profile() {
        for valid in ["ext:a", "ext:Iowa.reading_aloud", "ext:a|b"] {
            assert!(ExtensionValue::from_text(valid).is_some(), "{valid}");
        }
        for invalid in ["ext:", "ext:iowa-reading", "ext:a1", "ext: a", "EXT:a", "a"] {
            assert!(ExtensionValue::from_text(invalid).is_none(), "{invalid}");
        }
    }

    #[test]
    fn an_extensible_value_is_a_defined_value_or_an_extension_value() {
        assert_eq!(
            Extensible::<Hazard>::from_text("flashing"),
            Some(Extensible::Defined(Hazard::Flashing))
        );
        assert_eq!(
            Extensible::<Hazard>::from_text("ext:noise")
                .map(|value| value.to_string())
                .as_deref(),
            Some("ext:noise")
        );
        assert_eq!(Extensible::<Hazard>::from_text("sound"), None);
    }

    #[test]
    fn colors_have_three_or_six_hexadecimal_digits() {
        for valid in ["#fff", "#336699", "#AbCdEf"] {
            assert!(HexColor::from_text(valid).is_some(), "{valid}");
        }
        for invalid in ["fff", "#ff", "#ffff", "#3366990", "#ggg", " #fff"] {
            assert!(HexColor::from_text(invalid).is_none(), "{invalid}");
        }
    }
}
