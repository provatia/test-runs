//! Catalogs: alternative content for the elements of a document, in cards
//! that each serve one support a candidate may need, such as a sign
//! language video or a glossary entry.

use std::collections::BTreeSet;
use std::fmt;

use crate::content::{self, BodyPartMut, ContentModel, FlowStatic, Inline, Walk as _, walk_fields};
use crate::pnp::{LanguageSupport, OnScreenTool, SimpleSupport, SupportName};
use crate::read::{self, Attributes, Children, FromText, Read, Reporter};
use crate::simple_types::{
    ExtensionAttribute, ExtensionName, Identifier, Language, Lexical, MimeType, qti_enumeration,
};
use crate::validate::unsafe_markup::Url;
use crate::write::{self, WriteXml, Writer, WrittenAttributes};
use crate::xml::Element;

qti_enumeration! {
    /// A support of a card that QTI defines.
    DefinedSupport {
        /// Directions beyond those of the content.
        AdditionalDirections = "additional-directions",
        /// A description of the visual content, read aloud.
        AudioDescription = "audio-description",
        /// The content in braille.
        Braille = "braille",
        /// Definitions of terms, shown on the screen.
        GlossaryOnScreen = "glossary-on-screen",
        /// The content in high contrast.
        HighContrast = "high-contrast",
        /// Directions for operating the content by keyboard.
        KeyboardDirections = "keyboard-directions",
        /// Translations of keywords.
        KeywordTranslation = "keyword-translation",
        /// Guidance on the language of the content.
        LinguisticGuidance = "linguistic-guidance",
        /// A long description of the content.
        LongDescription = "long-description",
        /// The content in sign language.
        SignLanguage = "sign-language",
        /// Portions of the content in simplified language.
        SimplifiedLanguagePortions = "simplified-language-portions",
        /// The graphics of the content, simplified.
        SimplifiedGraphics = "simplified-graphics",
        /// The content as spoken.
        Spoken = "spoken",
        /// The content in a tactile form.
        Tactile = "tactile",
        /// A transcript of the content.
        Transcript = "transcript",
    }
}

impl DefinedSupport {
    /// The support of a PNP document that a card for this support serves:
    /// the one whose element has this support's token as its name.
    pub(crate) fn pnp_support(self) -> SupportName {
        match self {
            Self::AdditionalDirections => SupportName::Simple(SimpleSupport::AdditionalDirections),
            Self::AudioDescription => SupportName::Simple(SimpleSupport::AudioDescription),
            Self::Braille => SupportName::Braille,
            Self::GlossaryOnScreen => SupportName::OnScreenTool(OnScreenTool::Glossary),
            Self::HighContrast => SupportName::Simple(SimpleSupport::HighContrast),
            Self::KeyboardDirections => SupportName::Simple(SimpleSupport::KeyboardDirections),
            Self::KeywordTranslation => SupportName::Language(LanguageSupport::KeywordTranslation),
            Self::LinguisticGuidance => SupportName::Simple(SimpleSupport::LinguisticGuidance),
            Self::LongDescription => SupportName::LongDescription,
            Self::SignLanguage => SupportName::Language(LanguageSupport::SignLanguage),
            Self::SimplifiedLanguagePortions => {
                SupportName::Simple(SimpleSupport::SimplifiedLanguagePortions)
            }
            Self::SimplifiedGraphics => SupportName::Simple(SimpleSupport::SimplifiedGraphics),
            Self::Spoken => SupportName::Spoken,
            Self::Tactile => SupportName::Simple(SimpleSupport::Tactile),
            Self::Transcript => SupportName::Simple(SimpleSupport::Transcript),
        }
    }
}

/// The support a card serves: one QTI defines, or a custom support, as the
/// union of `support` in the QTI 3.0.1 XSD admits.
///
/// ```
/// use provatia_qti::{AssessmentItem, Support};
///
/// let item = AssessmentItem::read(r#"
///     <qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
///         identifier="max" title="Max" time-dependent="false">
///       <qti-item-body><p data-catalog-idref="dirigible">A dirigible.</p></qti-item-body>
///       <qti-catalog-info>
///         <qti-catalog id="dirigible">
///           <qti-card support="ext:kxztesting-illustrated-glossary-on-screen">
///             <qti-html-content>A lighter-than-air aircraft.</qti-html-content>
///           </qti-card>
///         </qti-catalog>
///       </qti-catalog-info>
///     </qti-assessment-item>"#)?;
/// let catalogs = &item.catalog_info.expect("the item has catalogs").catalogs;
/// let Support::Extension(support) = &catalogs[0].cards[0].support else {
///     panic!("the card serves a custom support")
/// };
/// assert_eq!(support.as_str(), "ext:kxztesting-illustrated-glossary-on-screen");
/// # Ok::<(), provatia_qti::DocumentError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Support {
    /// A support QTI defines.
    Defined(DefinedSupport),
    /// A custom support.
    Extension(ExtensionName),
}

impl fmt::Display for Support {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Support::Defined(defined) => defined.fmt(f),
            Support::Extension(extension) => extension.fmt(f),
        }
    }
}

impl FromText for Support {
    const EXPECTED: &'static str = concat!(
        "a support QTI defines, such as sign-language, or ext: followed by letters, digits, _, ",
        "., or -"
    );

    fn from_text(text: &str) -> Option<Self> {
        DefinedSupport::from_text(text)
            .map(Support::Defined)
            .or_else(|| ExtensionName::from_text(text).map(Support::Extension))
    }
}

/// A `qti-catalog-info`: the catalogs of a document or of a block of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogInfo {
    /// Its catalogs, at least one.
    pub catalogs: Vec<Catalog>,
}

impl CatalogInfo {
    /// Calls `visit` with each part of the cards' content, to be changed, as
    /// [`ItemBody::visit_mut`](crate::ItemBody::visit_mut) does for an item
    /// body.
    pub fn visit_mut(&mut self, mut visit: impl FnMut(BodyPartMut<'_>)) {
        self.walk_mut(&mut visit);
    }

    /// Calls `visit` with each inline node of the cards' content, to be
    /// changed or replaced, as
    /// [`ItemBody::visit_inline_mut`](crate::ItemBody::visit_inline_mut)
    /// does for an item body.
    pub fn visit_inline_mut(&mut self, mut visit: impl FnMut(&mut Inline)) {
        self.walk_inline_mut(&mut visit);
    }

    pub(crate) fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        Attributes::new(element).finish(reporter);
        let mut children = Children::new(reporter, element);
        let catalogs = children.at_least_one(reporter, "qti-catalog", Catalog::read);
        children.finish(reporter);
        Ok(Self {
            catalogs: catalogs?,
        })
    }
}

impl WriteXml for CatalogInfo {
    fn write(&self, writer: &mut Writer) {
        writer.elements("qti-catalog-info", WrittenAttributes::new(), |writer| {
            write::each(writer, &self.catalogs);
        });
    }
}

walk_fields!(part CatalogInfo { catalogs });

/// A `qti-catalog`: the cards of the content that refers to it by its
/// `id`, through `data-catalog-idref`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Catalog {
    /// Its identifier, unique in the document.
    pub id: Identifier,
    /// Its cards, at least one.
    pub cards: Vec<Card>,
}

impl Catalog {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let id = attributes.required(reporter, "id");
        attributes.finish(reporter);
        let mut children = Children::new(reporter, element);
        let cards = children.at_least_one(reporter, "qti-card", Card::read);
        children.finish(reporter);
        if let Ok(cards) = &cards {
            let mut supports = BTreeSet::new();
            for Card { support, .. } in cards {
                if !supports.insert(support.to_string()) {
                    reporter.report(
                        element.position,
                        format!("qti-catalog has more than one qti-card of the support {support}"),
                    );
                }
            }
        }
        Ok(Self {
            id: id?,
            cards: cards?,
        })
    }
}

impl WriteXml for Catalog {
    fn write(&self, writer: &mut Writer) {
        writer.elements(
            "qti-catalog",
            WrittenAttributes::new().with("id", &self.id),
            |writer| write::each(writer, &self.cards),
        );
    }
}

walk_fields!(Catalog { cards });

/// A `qti-card`: the alternative content that serves one support.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card {
    /// The support the card serves.
    pub support: Support,
    /// The language of its content, as `xml:lang`.
    pub xml_lang: Option<Language>,
    /// Its content.
    pub content: CardContent,
}

impl Card {
    /// Writes the card as an XML element that declares the QTI namespace.
    ///
    /// ```
    /// use provatia_qti::AssessmentItem;
    ///
    /// let item = AssessmentItem::read(r#"
    ///     <qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    ///         identifier="mars" title="Mars" time-dependent="false">
    ///       <qti-item-body><p data-catalog-idref="red">Mars is red.</p></qti-item-body>
    ///       <qti-catalog-info>
    ///         <qti-catalog id="red">
    ///           <qti-card support="linguistic-guidance">
    ///             <qti-html-content>Red is the colour of blood.</qti-html-content>
    ///           </qti-card>
    ///         </qti-catalog>
    ///       </qti-catalog-info>
    ///     </qti-assessment-item>"#)?;
    /// let info = item.catalog_info.as_ref().expect("the item has a catalog");
    /// let card = &info.catalogs[0].cards[0];
    /// assert_eq!(
    ///     card.to_xml(),
    ///     r#"<qti-card xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" support="linguistic-guidance">
    ///   <qti-html-content>Red is the colour of blood.</qti-html-content>
    /// </qti-card>"#
    /// );
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    #[must_use]
    pub fn to_xml(&self) -> String {
        Writer::element(self)
    }

    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let support = attributes.required(reporter, "support");
        let xml_lang = attributes.optional_xml(reporter, "lang");
        attributes.finish(reporter);
        let mut children = Children::new(reporter, element);
        let entries = children.each(reporter, "qti-card-entry", CardEntry::read);
        let content = match entries {
            Ok(entries) if entries.is_empty() => {
                CardResources::read(reporter, &mut children).map(CardContent::Resources)
            }
            entries => entries.map(CardContent::Entries),
        };
        children.finish(reporter);
        if let Ok(CardContent::Entries(entries)) = &content
            && entries
                .iter()
                .filter(|entry| entry.default.as_ref().is_some_and(|flag| *flag.value()))
                .count()
                > 1
        {
            reporter.report(
                element.position,
                "qti-card has more than one qti-card-entry whose default is true",
            );
        }
        Ok(Self {
            support: support?,
            xml_lang: xml_lang?,
            content: content?,
        })
    }
}

impl WriteXml for Card {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .with("support", &self.support)
            .with_optional("xml:lang", self.xml_lang.as_ref());
        writer.elements("qti-card", attributes, |writer| match &self.content {
            CardContent::Resources(resources) => resources.write(writer),
            CardContent::Entries(entries) => write::each(writer, entries),
        });
    }
}

walk_fields!(part Card { content });

/// The content of a card: its resources, or entries that each hold
/// resources.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CardContent {
    /// The resources of the card.
    Resources(CardResources),
    /// The `qti-card-entry` elements, at least one.
    Entries(Vec<CardEntry>),
}

content::walk_variants!(CardContent { Resources, Entries });

/// A `qti-card-entry`: one form of a card's content, such as one of the
/// languages it is given in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardEntry {
    /// The language of its content, as `xml:lang`.
    pub xml_lang: Option<Language>,
    /// Whether it is the entry used when no preference selects another;
    /// absent means false.
    pub default: Option<Lexical<bool>>,
    /// Further attributes, kept as written.
    pub extensions: Vec<ExtensionAttribute>,
    /// Its resources.
    pub resources: CardResources,
}

impl CardEntry {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let xml_lang = attributes.optional_xml(reporter, "lang");
        let default = attributes.optional(reporter, "default");
        let extensions = attributes.finish_with_extensions(reporter);
        let mut children = Children::new(reporter, element);
        let resources = CardResources::read(reporter, &mut children);
        children.finish(reporter);
        Ok(Self {
            xml_lang: xml_lang?,
            default: default?,
            extensions,
            resources: resources?,
        })
    }
}

impl WriteXml for CardEntry {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .with_optional("xml:lang", self.xml_lang.as_ref())
            .with_optional("default", self.default.as_ref())
            .with_extensions(&self.extensions);
        writer.elements("qti-card-entry", attributes, |writer| {
            self.resources.write(writer);
        });
    }
}

walk_fields!(CardEntry { resources });

/// The resources of a card or a card entry: content to show, and files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardResources {
    /// Its `qti-html-content`.
    pub html_content: Option<HtmlContent>,
    /// Its `qti-file-href` elements.
    pub file_hrefs: Vec<FileHref>,
}

impl CardResources {
    fn read(reporter: &mut Reporter, children: &mut Children<'_>) -> Read<Self> {
        let html_content = children.read_optional(reporter, "qti-html-content", HtmlContent::read);
        let file_hrefs = children.each(reporter, "qti-file-href", FileHref::read);
        Ok(Self {
            html_content: html_content?,
            file_hrefs: file_hrefs?,
        })
    }

    fn write(&self, writer: &mut Writer) {
        if let Some(html_content) = &self.html_content {
            html_content.write(writer);
        }
        write::each(writer, &self.file_hrefs);
    }
}

walk_fields!(CardResources {
    html_content,
    file_hrefs
});

/// A `qti-html-content`: content of a card, shown to the candidate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HtmlContent {
    /// The language of its content, as `xml:lang`.
    pub xml_lang: Option<Language>,
    /// Further attributes, kept as written.
    pub extensions: Vec<ExtensionAttribute>,
    /// The blocks and inline content, in document order.
    pub content: Vec<FlowStatic>,
}

impl HtmlContent {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let xml_lang = attributes.optional_xml(reporter, "lang");
        let extensions = attributes.finish_with_extensions(reporter);
        let content = content::read_mixed(reporter, element, ContentModel::HTML_CONTENT);
        Ok(Self {
            xml_lang: xml_lang?,
            extensions,
            content: content?,
        })
    }
}

impl WriteXml for HtmlContent {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .with_optional("xml:lang", self.xml_lang.as_ref())
            .with_extensions(&self.extensions);
        writer.mixed("qti-html-content", attributes, |writer| {
            write::each(writer, &self.content);
        });
    }
}

walk_fields!(HtmlContent { content });

/// A `qti-file-href` of a card: a file of the content, such as a recording
/// of it spoken.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileHref {
    /// The file's media type.
    pub mime_type: MimeType,
    /// The URI of the file.
    pub href: String,
}

impl FileHref {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let mime_type = attributes.required(reporter, "mime-type");
        attributes.finish(reporter);
        let href = read::text_value(reporter, element).map(|Url(href)| href);
        Ok(Self {
            mime_type: mime_type?,
            href: href?,
        })
    }
}

impl WriteXml for FileHref {
    fn write(&self, writer: &mut Writer) {
        writer.text_element(
            "qti-file-href",
            WrittenAttributes::new().with("mime-type", &self.mime_type),
            &self.href,
        );
    }
}

walk_fields!(part FileHref {});

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_defined_support_serves_the_pnp_support_of_its_token() {
        for support in DefinedSupport::ALL {
            assert_eq!(support.pnp_support().token(), support.token());
        }
    }

    #[test]
    fn a_support_is_defined_by_qti_or_an_extension() {
        assert_eq!(
            Support::from_text("braille"),
            Some(Support::Defined(DefinedSupport::Braille))
        );
        assert_eq!(
            Support::from_text("ext:sound-alike")
                .map(|support| support.to_string())
                .as_deref(),
            Some("ext:sound-alike")
        );
        for invalid in ["ext:", "ext:two words", "sound-alike", "EXT:a"] {
            assert_eq!(Support::from_text(invalid), None, "{invalid}");
        }
    }
}
