//! Catalogs: alternative content for the elements of a document, in cards
//! that each serve one support a candidate may need, such as a sign
//! language video or a glossary entry.

use std::collections::BTreeSet;
use std::fmt;

use crate::content::{self, BodyPartMut, FlowStatic, Inline, Walk as _, walk_fields};
use crate::element::read::{self, Attributes, Children, Read, Reporter};
use crate::element::unsafe_markup::Url;
use crate::element::write::{WriteXml, Writer, WrittenAttributes};
use crate::element::{self, ChildField, ElementType, NamedElement, element};
use crate::pnp::{LanguageSupport, OnScreenTool, SimpleSupport, SupportName};
use crate::simple_types::{
    ExtensionAttribute, ExtensionName, FromText, Identifier, Language, Lexical, MimeType,
    qti_enumeration,
};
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

element!(part CatalogInfo = "qti-catalog-info" [] { #[non_empty] catalogs });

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
}

/// A `qti-catalog`: the cards of the content that refers to it by its
/// `id`, through `data-catalog-idref`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Catalog {
    /// Its identifier, unique in the document.
    pub id: Identifier,
    /// Its cards, at least one.
    pub cards: Vec<Card>,
}

impl ElementType for Catalog {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let id = attributes.required(reporter, "id");
        attributes.finish(reporter);
        let mut children = Children::new(reporter, element);
        let cards = element::at_least_one(reporter, &mut children);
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

    fn write_as(&self, writer: &mut Writer, name: &str) {
        let attributes = WrittenAttributes::new().with("id", &self.id);
        writer.children(name, attributes, &[&self.cards]);
    }
}

impl NamedElement for Catalog {
    const NAME: &'static str = "qti-catalog";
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

element!(part Card = "qti-card" [support, xml_lang = "xml:lang"] { content });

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
}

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

impl ChildField for CardContent {
    fn read_from(reporter: &mut Reporter, children: &mut Children<'_>) -> Read<Self> {
        let entries: Vec<CardEntry> = ChildField::read_from(reporter, children)?;
        if entries.is_empty() {
            return ChildField::read_from(reporter, children).map(CardContent::Resources);
        }
        let defaults = entries
            .iter()
            .filter(|entry| entry.default.as_ref().is_some_and(|flag| *flag.value()));
        if defaults.count() > 1 {
            reporter.report(
                children.parent().position,
                "qti-card has more than one qti-card-entry whose default is true",
            );
        }
        Ok(CardContent::Entries(entries))
    }
}

impl WriteXml for CardContent {
    fn write(&self, writer: &mut Writer) {
        match self {
            CardContent::Resources(resources) => resources.write(writer),
            CardContent::Entries(entries) => entries.write(writer),
        }
    }
}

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

element!(CardEntry = "qti-card-entry" [
    xml_lang = "xml:lang", default, ..extensions
] { resources });

walk_fields!(CardEntry { resources });

/// The resources of a card or a card entry: content to show, and files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardResources {
    /// Its `qti-html-content`.
    pub html_content: Option<HtmlContent>,
    /// Its `qti-file-href` elements.
    pub file_hrefs: Vec<FileHref>,
}

impl ChildField for CardResources {
    fn read_from(reporter: &mut Reporter, children: &mut Children<'_>) -> Read<Self> {
        let html_content = ChildField::read_from(reporter, children);
        let file_hrefs = ChildField::read_from(reporter, children);
        Ok(Self {
            html_content: html_content?,
            file_hrefs: file_hrefs?,
        })
    }
}

impl WriteXml for CardResources {
    fn write(&self, writer: &mut Writer) {
        self.html_content.write(writer);
        self.file_hrefs.write(writer);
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

element!(HtmlContent = "qti-html-content" [
    xml_lang = "xml:lang", ..extensions
] mixed { content in HTML_CONTENT });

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

impl ElementType for FileHref {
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

    fn write_as(&self, writer: &mut Writer, name: &str) {
        let attributes = WrittenAttributes::new().with("mime-type", &self.mime_type);
        writer.text_element(name, attributes, &self.href);
    }
}

impl NamedElement for FileHref {
    const NAME: &'static str = "qti-file-href";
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
