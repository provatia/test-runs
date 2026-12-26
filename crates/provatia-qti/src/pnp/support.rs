//! The supports a PNP document requests, each with its parameters.
//!
//! Most supports extend the profile's `ReplacesAccessModeDType`: their
//! element opens with the `replace-access-mode-*` elements of the access
//! modes the support replaces, before any parameter of its own. Parameters
//! that the profile lets an author write in any order are kept in the order
//! written.

use crate::element::read::{self, Attributes, Children, Read, Reporter};
use crate::element::write::{WriteXml, Writer, WrittenAttributes};
use crate::element::{Child, ChildField, ElementType, NamedElement, element};
use crate::simple_types::{Language, Lexical};
use crate::xml::Element;

use super::braille::Braille;
use super::spoken::Spoken;
use super::text_appearance::TextAppearance;
use super::vocabulary::{CalculatorType, Extensible, Hazard, HexColor, InputRequirement};
use super::{SettingValue, choice, empty, pnp_local, unordered};

crate::enumeration! {
    /// An access mode a support replaces, whose token is the name of its
    /// element.
    pub AccessMode {
        /// Information that requires hearing.
        Auditory = "replace-access-mode-auditory",
        /// Information that requires perceiving colour.
        Color = "replace-access-mode-color",
        /// Information that requires telling the relative sizes of items by
        /// sight.
        ItemSize = "replace-access-mode-item-size",
        /// Information that requires smell.
        Olfactory = "replace-access-mode-olfactory",
        /// Information that requires telling by sight the direction in which
        /// an item points.
        Orientation = "replace-access-mode-orientation",
        /// Information that requires telling the relative locations of items
        /// by sight.
        Position = "replace-access-mode-position",
        /// Information that requires touch.
        Tactile = "replace-access-mode-tactile",
        /// Text embedded in an image.
        TextOnImage = "replace-access-mode-text-on-image",
        /// Information that requires processing text.
        Textual = "replace-access-mode-textual",
        /// Information that requires sight.
        Visual = "replace-access-mode-visual",
    }
}

/// The `replace-access-mode-*` elements that open the content of a support,
/// each at most once.
impl ChildField for Vec<AccessMode> {
    fn read_from(reporter: &mut Reporter, children: &mut Children<'_>) -> Read<Self> {
        let parent = children.parent();
        let mut modes = Vec::new();
        let mode = |child: &Element| AccessMode::from_token(pnp_local(&child.name)?);
        for (child, mode) in children.take(|child| Some((child, mode(child)?))) {
            empty(reporter, child);
            if modes.contains(&mode) {
                reporter.report(
                    child.position,
                    format!(
                        "{} allows at most one {}",
                        parent.qualified, child.qualified
                    ),
                );
            } else {
                modes.push(mode);
            }
        }
        Ok(modes)
    }
}

impl WriteXml for AccessMode {
    fn write(&self, writer: &mut Writer) {
        writer.empty(self.token(), WrittenAttributes::new());
    }
}

crate::enumeration! {
    /// A support whose element holds no parameter but the access modes it
    /// replaces, whose token is the name of its element.
    pub SimpleSupport {
        /// Definitions or explanations for a reader not fluent in the
        /// language of the content.
        LinguisticGuidance = "linguistic-guidance",
        /// Emphasis of the words the content marks as key words.
        KeywordEmphasis = "keyword-emphasis",
        /// A version of an item in simpler language.
        SimplifiedLanguagePortions = "simplified-language-portions",
        /// A version of an item with simpler graphics.
        SimplifiedGraphics = "simplified-graphics",
        /// Expressions of encouragement during the test.
        Encouragement = "encouragement",
        /// Tactile devices.
        Tactile = "tactile",
        /// Masking of answers when an item is first presented.
        AnswerMasking = "answer-masking",
        /// Directions for controlling an interaction with a keyboard.
        KeyboardDirections = "keyboard-directions",
        /// Supplemental directions.
        AdditionalDirections = "additional-directions",
        /// Captions of audio-visual material.
        Captions = "captions",
        /// Transcripts of time-based media.
        Transcript = "transcript",
        /// Alternative text of non-text content.
        AlternativeText = "alternative-text",
        /// Audio descriptions of video.
        AudioDescription = "audio-description",
        /// High-contrast alternatives.
        HighContrast = "high-contrast",
        /// Content laid out in a single column of text.
        LayoutSingleColumn = "layout-single-column",
    }
}

crate::enumeration! {
    /// A support in a language its element names with `xml:lang`, whose
    /// token is the name of its element.
    pub LanguageSupport {
        /// The language of the user interface; a PNP document may hold
        /// several.
        LanguageOfInterface = "language-of-interface",
        /// Translations of selected words.
        KeywordTranslation = "keyword-translation",
        /// A version of an item in another language.
        ItemTranslation = "item-translation",
        /// Recordings of an item in a sign language.
        SignLanguage = "sign-language",
    }
}

crate::enumeration! {
    /// A tool made available on screen, other than the calculator, whose
    /// token is the name of its element.
    pub OnScreenTool {
        /// A dictionary.
        Dictionary = "dictionary-on-screen",
        /// A glossary.
        Glossary = "glossary-on-screen",
        /// A thesaurus.
        Thesaurus = "thesaurus-on-screen",
        /// A homophone checker.
        HomophoneChecker = "homophone-checker-on-screen",
        /// A tool for taking notes.
        NoteTaking = "note-taking-on-screen",
        /// A visual organizer.
        VisualOrganizer = "visual-organizer-on-screen",
        /// An outliner.
        Outliner = "outliner-on-screen",
        /// A tool for interacting with peers.
        PeerInteraction = "peer-interaction-on-screen",
        /// A spell checker.
        SpellChecker = "spell-checker-on-screen",
    }
}

/// A support named by the name of its element, as a support set names it:
/// any kind of [`Support`] but `hazard-avoidance` and `environment`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SupportName {
    /// [`Support::InputRequirements`].
    InputRequirements,
    /// [`Support::Language`].
    Language(LanguageSupport),
    /// [`Support::Simple`].
    Simple(SimpleSupport),
    /// [`Support::AdditionalTestingTime`].
    AdditionalTestingTime,
    /// [`Support::LineReader`].
    LineReader,
    /// [`Support::InvertDisplayPolarity`].
    InvertDisplayPolarity,
    /// [`Support::Magnification`].
    Magnification,
    /// [`Support::Spoken`].
    Spoken,
    /// [`Support::Braille`].
    Braille,
    /// [`Support::LongDescription`].
    LongDescription,
    /// [`Support::TextAppearance`].
    TextAppearance,
    /// [`Support::CalculatorOnScreen`].
    CalculatorOnScreen,
    /// [`Support::OnScreenTool`].
    OnScreenTool(OnScreenTool),
}

impl SupportName {
    /// The names of the supports of one kind each.
    const SINGLE: [Self; 10] = [
        Self::InputRequirements,
        Self::AdditionalTestingTime,
        Self::LineReader,
        Self::InvertDisplayPolarity,
        Self::Magnification,
        Self::Spoken,
        Self::Braille,
        Self::LongDescription,
        Self::TextAppearance,
        Self::CalculatorOnScreen,
    ];

    /// The name of the support's element.
    ///
    /// ```
    /// use provatia_qti::pnp::{OnScreenTool, SupportName};
    ///
    /// let name = SupportName::OnScreenTool(OnScreenTool::Glossary);
    /// assert_eq!(name.token(), "glossary-on-screen");
    /// ```
    #[must_use]
    pub const fn token(self) -> &'static str {
        match self {
            Self::InputRequirements => "input-requirements",
            Self::Language(support) => support.token(),
            Self::Simple(support) => support.token(),
            Self::AdditionalTestingTime => AdditionalTestingTime::NAME,
            Self::LineReader => LineReader::NAME,
            Self::InvertDisplayPolarity => InvertDisplayPolarity::NAME,
            Self::Magnification => Magnification::NAME,
            Self::Spoken => Spoken::NAME,
            Self::Braille => Braille::NAME,
            Self::LongDescription => LongDescription::NAME,
            Self::TextAppearance => TextAppearance::NAME,
            Self::CalculatorOnScreen => CalculatorOnScreen::NAME,
            Self::OnScreenTool(tool) => tool.token(),
        }
    }

    /// The support whose element is named `token`, if one is.
    pub(crate) fn from_token(token: &str) -> Option<Self> {
        LanguageSupport::from_token(token)
            .map(Self::Language)
            .or_else(|| SimpleSupport::from_token(token).map(Self::Simple))
            .or_else(|| OnScreenTool::from_token(token).map(Self::OnScreenTool))
            .or_else(|| Self::SINGLE.into_iter().find(|name| name.token() == token))
    }
}

/// A support a PNP document requests, with its parameters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Support {
    /// `hazard-avoidance`: a characteristic of the resources that must not
    /// be delivered. A PNP document may hold several.
    HazardAvoidance(Extensible<Hazard>),
    /// `input-requirements`: the input system that must suffice to control
    /// a resource.
    InputRequirements(Extensible<InputRequirement>),
    /// A support in a language.
    Language(LanguageSupport, LanguageMode),
    /// A support with no parameter but the access modes it replaces, which
    /// the list holds in the order written.
    Simple(SimpleSupport, Vec<AccessMode>),
    /// `additional-testing-time`: more time than a test's limits give.
    AdditionalTestingTime(AdditionalTestingTime),
    /// `line-reader`: a guide along the line being read.
    LineReader(LineReader),
    /// `invert-display-polarity`: text and background colours swapped.
    InvertDisplayPolarity(InvertDisplayPolarity),
    /// `magnification`: content enlarged by a factor.
    Magnification(Magnification),
    /// `spoken`: speech devices.
    Spoken(Spoken),
    /// `braille`: braille devices.
    Braille(Braille),
    /// `long-description`: a longer description of what content shows.
    LongDescription(LongDescription),
    /// `environment`: the physical space the candidate occupies.
    Environment(Environment),
    /// `text-appearance`: how text is displayed.
    TextAppearance(TextAppearance),
    /// `calculator-on-screen`: a calculator on screen.
    CalculatorOnScreen(CalculatorOnScreen),
    /// An on-screen tool other than the calculator.
    OnScreenTool(OnScreenTool),
}

impl Support {
    /// The name a support set names the support by, or `None` for
    /// `hazard-avoidance` and `environment`, which no set names.
    #[must_use]
    pub fn name(&self) -> Option<SupportName> {
        Some(match self {
            Self::InputRequirements(_) => SupportName::InputRequirements,
            Self::Language(support, _) => SupportName::Language(*support),
            Self::Simple(support, _) => SupportName::Simple(*support),
            Self::AdditionalTestingTime(_) => SupportName::AdditionalTestingTime,
            Self::LineReader(_) => SupportName::LineReader,
            Self::InvertDisplayPolarity(_) => SupportName::InvertDisplayPolarity,
            Self::Magnification(_) => SupportName::Magnification,
            Self::Spoken(_) => SupportName::Spoken,
            Self::Braille(_) => SupportName::Braille,
            Self::LongDescription(_) => SupportName::LongDescription,
            Self::TextAppearance(_) => SupportName::TextAppearance,
            Self::CalculatorOnScreen(_) => SupportName::CalculatorOnScreen,
            Self::OnScreenTool(tool) => SupportName::OnScreenTool(*tool),
            Self::HazardAvoidance(_) | Self::Environment(_) => return None,
        })
    }

    /// Reads the support that `element` is, or returns `None` when the
    /// profile names no support so.
    pub(super) fn read(reporter: &mut Reporter, element: &Element) -> Option<Read<Self>> {
        let local = pnp_local(&element.name)?;
        if local == "hazard-avoidance" {
            return Some(read::simple_value(reporter, element).map(Self::HazardAvoidance));
        }
        if local == Environment::NAME {
            return Some(ElementType::read(reporter, element).map(Self::Environment));
        }
        Some(match SupportName::from_token(local)? {
            SupportName::InputRequirements => {
                read::simple_value(reporter, element).map(Self::InputRequirements)
            }
            SupportName::Language(support) => {
                ElementType::read(reporter, element).map(|mode| Self::Language(support, mode))
            }
            SupportName::Simple(support) => ElementType::read(reporter, element)
                .map(|Replacing { replaces }| Self::Simple(support, replaces)),
            SupportName::AdditionalTestingTime => {
                ElementType::read(reporter, element).map(Self::AdditionalTestingTime)
            }
            SupportName::LineReader => ElementType::read(reporter, element).map(Self::LineReader),
            SupportName::InvertDisplayPolarity => {
                ElementType::read(reporter, element).map(Self::InvertDisplayPolarity)
            }
            SupportName::Magnification => {
                ElementType::read(reporter, element).map(Self::Magnification)
            }
            SupportName::Spoken => ElementType::read(reporter, element).map(Self::Spoken),
            SupportName::Braille => ElementType::read(reporter, element).map(Self::Braille),
            SupportName::LongDescription => {
                ElementType::read(reporter, element).map(Self::LongDescription)
            }
            SupportName::TextAppearance => {
                ElementType::read(reporter, element).map(Self::TextAppearance)
            }
            SupportName::CalculatorOnScreen => {
                ElementType::read(reporter, element).map(Self::CalculatorOnScreen)
            }
            SupportName::OnScreenTool(tool) => {
                empty(reporter, element);
                Ok(Self::OnScreenTool(tool))
            }
        })
    }
}

impl WriteXml for Support {
    fn write(&self, writer: &mut Writer) {
        match self {
            Self::HazardAvoidance(hazard) => hazard.write_as(writer, "hazard-avoidance"),
            Self::InputRequirements(input) => input.write_as(writer, "input-requirements"),
            Self::Language(support, mode) => mode.write_as(writer, support.token()),
            Self::Simple(support, replaces) => {
                writer.children(support.token(), WrittenAttributes::new(), &[replaces]);
            }
            Self::AdditionalTestingTime(time) => time.write(writer),
            Self::LineReader(line_reader) => line_reader.write(writer),
            Self::InvertDisplayPolarity(polarity) => polarity.write(writer),
            Self::Magnification(magnification) => magnification.write(writer),
            Self::Spoken(spoken) => spoken.write(writer),
            Self::Braille(braille) => braille.write(writer),
            Self::LongDescription(description) => description.write(writer),
            Self::Environment(environment) => environment.write(writer),
            Self::TextAppearance(appearance) => appearance.write(writer),
            Self::CalculatorOnScreen(calculator) => calculator.write(writer),
            Self::OnScreenTool(tool) => writer.empty(tool.token(), WrittenAttributes::new()),
        }
    }
}

/// The element of a [`SimpleSupport`].
struct Replacing {
    replaces: Vec<AccessMode>,
}

element!(Replacing [] { replaces });

/// The parameters of a support in a language.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LanguageMode {
    /// The access modes the support replaces, in the order written.
    pub replaces: Vec<AccessMode>,
    /// The language, as `xml:lang`, such as `es` or `ase`.
    pub xml_lang: Language,
}

element!(LanguageMode [xml_lang = "xml:lang"] { replaces });

/// `additional-testing-time`: more time than a test's limits give.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdditionalTestingTime {
    /// The access modes the support replaces, in the order written.
    pub replaces: Vec<AccessMode>,
    /// How much more time.
    pub time: DeclaredTime,
}

element!(AdditionalTestingTime = "additional-testing-time" [] { replaces, time });

/// How much more time `additional-testing-time` gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeclaredTime {
    /// `time-multiplier`: the factor by which a time limit is multiplied.
    Multiplier(Lexical<f64>),
    /// `fixed-minutes`: the minutes added to a time limit.
    FixedMinutes(Lexical<i64>),
    /// `unlimited`: no time limit applies.
    Unlimited,
}

choice!(DeclaredTime {
    Multiplier(multiplier) = "time-multiplier",
    FixedMinutes(minutes) = "fixed-minutes",
    Unlimited = "unlimited",
});

impl Child for DeclaredTime {
    const NAMES: &'static str = "one of time-multiplier, fixed-minutes, or unlimited";

    fn read_child(reporter: &mut Reporter, child: &Element, _: &Element) -> Option<Read<Self>> {
        Self::read(reporter, child)
    }
}

/// `line-reader`: a guide that follows the line being read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineReader {
    /// The access modes the support replaces, in the order written.
    pub replaces: Vec<AccessMode>,
    /// The colour of the highlight, as `highlight-color`.
    pub highlight_color: Option<HexColor>,
}

element!(LineReader = "line-reader" [highlight_color] { replaces });

/// `invert-display-polarity`: the colours of text and its background.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvertDisplayPolarity {
    /// The access modes the support replaces, in the order written.
    pub replaces: Vec<AccessMode>,
    /// The colour of text.
    pub foreground: Option<HexColor>,
    /// The colour behind text.
    pub background: Option<HexColor>,
}

element!(InvertDisplayPolarity = "invert-display-polarity" [foreground, background] { replaces });

/// `magnification`: content enlarged on screen by a factor, alike or
/// separately for text and other content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Magnification {
    /// The access modes the support replaces, in the order written.
    pub replaces: Vec<AccessMode>,
    /// What is magnified, and by how much.
    pub scope: MagnificationScope,
}

element!(Magnification = "magnification" [] { replaces, scope });

/// What `magnification` magnifies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MagnificationScope {
    /// `all-content`: all content alike.
    AllContent(ZoomAmount),
    /// Text, as `text`, and other content, as `non-text`, each when present;
    /// a `magnification` with neither names no amount.
    Separately {
        /// The magnification of text.
        text: Option<ZoomAmount>,
        /// The magnification of content other than text.
        non_text: Option<ZoomAmount>,
    },
}

impl ChildField for MagnificationScope {
    fn read_from(reporter: &mut Reporter, children: &mut Children<'_>) -> Read<Self> {
        let first = children.first_of(&["all-content", "text", "non-text"]);
        let mut zoom = |local: &str| {
            let named = |child: &Element| pnp_local(&child.name) == Some(local);
            children
                .take(|child| named(child).then(|| ZoomAmount::read(reporter, child)))
                .next()
                .transpose()
        };
        if first == Some("all-content")
            && let Some(all_content) = zoom("all-content")?
        {
            return Ok(Self::AllContent(all_content));
        }
        let text = zoom("text");
        let non_text = zoom("non-text");
        Ok(Self::Separately {
            text: text?,
            non_text: non_text?,
        })
    }
}

impl WriteXml for MagnificationScope {
    fn write(&self, writer: &mut Writer) {
        match self {
            Self::AllContent(zoom) => zoom.write_as(writer, "all-content"),
            Self::Separately { text, non_text } => {
                for (zoom, name) in [(text, "text"), (non_text, "non-text")] {
                    if let Some(zoom) = zoom {
                        zoom.write_as(writer, name);
                    }
                }
            }
        }
    }
}

/// An amount of magnification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZoomAmount {
    /// The factor, as `zoom-amount`, such as `1.5`.
    pub zoom_amount: Option<Lexical<f64>>,
}

impl ElementType for ZoomAmount {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let zoom_amount = attributes.optional(reporter, "zoom-amount");
        attributes.finish(reporter);
        read::empty_content(reporter, element);
        Ok(Self {
            zoom_amount: zoom_amount?,
        })
    }

    fn write_as(&self, writer: &mut Writer, name: &str) {
        let attributes =
            WrittenAttributes::new().with_optional("zoom-amount", self.zoom_amount.as_ref());
        writer.empty(name, attributes);
    }
}

/// `long-description`: a longer description of what an image or other
/// content shows, for a candidate who cannot see it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LongDescription {
    /// The access modes the support replaces, in the order written.
    pub replaces: Vec<AccessMode>,
    /// Whether long descriptions stay hidden from sight and reach only
    /// assistive technology, as `hide-visually`; absent means true.
    pub hide_visually: Option<Lexical<bool>>,
}

element!(LongDescription = "long-description" [hide_visually] { replaces });

/// `environment`: the physical space the candidate occupies, described for
/// the people who prepare it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Environment {
    /// The access modes the support replaces, in the order written.
    pub replaces: Vec<AccessMode>,
    /// The details, in the order written, at most one of each.
    pub details: Vec<EnvironmentDetail>,
}

element!(Environment = "environment" [] { replaces, details });

/// A detail of `environment`, each text written for a person to read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EnvironmentDetail {
    /// `description`: the space and what it must or must not hold.
    Description(String),
    /// `medical`: the medical support available.
    Medical(String),
    /// `software`: the accessibility software available.
    Software(String),
    /// `hardware`: the accessibility hardware available.
    Hardware(String),
    /// `breaks`: whether the candidate takes breaks.
    Breaks(Lexical<bool>),
}

choice!(EnvironmentDetail {
    Description(text) = "description",
    Medical(text) = "medical",
    Software(text) = "software",
    Hardware(text) = "hardware",
    Breaks(breaks) = "breaks",
});

impl ChildField for Vec<EnvironmentDetail> {
    fn read_from(reporter: &mut Reporter, children: &mut Children<'_>) -> Read<Self> {
        unordered(reporter, children, &[], &[], EnvironmentDetail::read)
    }
}

/// `calculator-on-screen`: a calculator made available on screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalculatorOnScreen {
    /// The kind of calculator, as `calculator-type`.
    pub calculator_type: Option<Extensible<CalculatorType>>,
}

impl ElementType for CalculatorOnScreen {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let calculator_type = attributes.optional(reporter, "calculator-type");
        attributes.finish(reporter);
        read::empty_content(reporter, element);
        Ok(Self {
            calculator_type: calculator_type?,
        })
    }

    fn write_as(&self, writer: &mut Writer, name: &str) {
        let attributes = WrittenAttributes::new()
            .with_optional("calculator-type", self.calculator_type.as_ref());
        writer.empty(name, attributes);
    }
}

impl NamedElement for CalculatorOnScreen {
    const NAME: &'static str = "calculator-on-screen";
}
