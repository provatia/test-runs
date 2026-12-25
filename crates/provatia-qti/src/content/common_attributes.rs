//! The attributes that the elements of content share.

use super::{AriaAttributes, Direction, SuppressTts, aria};
use crate::element::AttributeGroup;
use crate::element::read::{Attributes, Read, Reporter};
use crate::element::unsafe_markup::Url;
use crate::element::write::WrittenAttributes;
use crate::simple_types::{ExtensionAttribute, Identifier, Language};

/// The attributes that the elements of content share, from those of the
/// HTML subset to interactions, feedback, rubric blocks, and template
/// content, and the further attributes their declarations accept without
/// naming them, such as `data-*` attributes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CommonAttributes {
    /// The element's identifier, unique in the document.
    pub id: Option<Identifier>,
    /// Its classes, as written.
    pub class: Option<String>,
    /// Its language, as the HTML `lang` attribute.
    pub lang: Option<String>,
    /// Its language, as `xml:lang`.
    pub xml_lang: Option<Language>,
    /// A label for authoring tools.
    pub label: Option<String>,
    /// The URI against which the relative URIs inside it resolve, as
    /// `xml:base`.
    pub xml_base: Option<String>,
    /// The direction of its text.
    pub dir: Option<Direction>,
    /// The `id` of the catalog that holds alternative content for it.
    pub data_catalog_idref: Option<Identifier>,
    /// The read-aloud its content is kept from.
    pub data_qti_suppress_tts: Option<SuppressTts>,
    /// The value of `data-ssml`, which the XSD declares as text and gives no
    /// further meaning.
    pub data_ssml: Option<String>,
    /// Its role, states, and properties for assistive technology, when it
    /// has any.
    pub aria: Option<Box<AriaAttributes>>,
    /// The further attributes, kept as written.
    pub extensions: Vec<ExtensionAttribute>,
}

impl AttributeGroup for CommonAttributes {
    /// Reads the common attributes from what remains of `attributes` once
    /// the element's own have been taken.
    fn read(reporter: &mut Reporter, attributes: &mut Attributes<'_>) -> Read<Self> {
        let id = attributes.optional(reporter, "id");
        let class = attributes.optional(reporter, "class");
        let lang = attributes.optional(reporter, "lang");
        let xml_lang = attributes.optional(reporter, "xml:lang");
        let label = attributes.optional(reporter, "label");
        let element = attributes.element().name.local.as_str();
        let xml_base = if ELEMENTS_WITHOUT_XML_BASE.contains(&element) {
            Ok(None)
        } else {
            attributes
                .optional(reporter, "xml:base")
                .map(|base| base.map(|Url(base)| base))
        };
        let dir = attributes.optional(reporter, "dir");
        let data_catalog_idref = attributes.optional(reporter, "data-catalog-idref");
        let data_qti_suppress_tts = attributes.optional(reporter, "data-qti-suppress-tts");
        let data_ssml = attributes.optional(reporter, "data-ssml");
        let undeclared_aria = if EMPTY_ELEMENTS.contains(&element) {
            "aria-keyshortcuts"
        } else {
            "aria-keyshorts"
        };
        let aria = AriaAttributes::read(reporter, attributes, undeclared_aria);
        if let Ok(Some(aria)) = &aria {
            aria::check_role(reporter, attributes.element(), aria.role);
        }
        let extensions = attributes.finish_with_extensions(reporter);
        Ok(Self {
            id: id?,
            class: class?,
            lang: lang?,
            xml_lang: xml_lang?,
            label: label?,
            xml_base: xml_base?,
            dir: dir?,
            data_catalog_idref: data_catalog_idref?,
            data_qti_suppress_tts: data_qti_suppress_tts?,
            data_ssml: data_ssml?,
            aria: aria?,
            extensions,
        })
    }

    /// Adds the common attributes to those of an element being written.
    fn written<'a>(&'a self, attributes: WrittenAttributes<'a>) -> WrittenAttributes<'a> {
        let attributes = attributes
            .with_optional("id", self.id.as_ref())
            .with_optional("class", self.class.as_ref())
            .with_optional("lang", self.lang.as_ref())
            .with_optional("xml:lang", self.xml_lang.as_ref())
            .with_optional("label", self.label.as_ref())
            .with_optional("xml:base", self.xml_base.as_ref())
            .with_optional("dir", self.dir)
            .with_optional("data-catalog-idref", self.data_catalog_idref.as_ref())
            .with_optional("data-qti-suppress-tts", self.data_qti_suppress_tts)
            .with_optional("data-ssml", self.data_ssml.as_ref());
        let attributes = match &self.aria {
            Some(aria) => aria.written(attributes),
            None => attributes,
        };
        attributes.with_extensions(&self.extensions)
    }
}

impl CommonAttributes {
    /// Its `data-` attributes in no namespace, each by name with its value
    /// as written: `data-catalog-idref`, `data-qti-suppress-tts`, and
    /// `data-ssml`, then those kept among its further attributes.
    pub(crate) fn data_attributes(&self) -> Vec<(&str, String)> {
        let declared = [
            (
                "data-catalog-idref",
                self.data_catalog_idref.as_ref().map(ToString::to_string),
            ),
            (
                "data-qti-suppress-tts",
                self.data_qti_suppress_tts
                    .map(|suppress| suppress.to_string()),
            ),
            ("data-ssml", self.data_ssml.clone()),
        ];
        let further = self
            .extensions
            .iter()
            .filter(|attribute| {
                attribute.namespace.is_none() && attribute.name.starts_with("data-")
            })
            .map(|attribute| (attribute.name.as_str(), attribute.value.clone()));
        declared
            .into_iter()
            .filter_map(|(name, value)| Some((name, value?)))
            .chain(further)
            .collect()
    }
}

/// The content elements whose types derive from `ARIABaseEmptyDType`, which
/// the XSD gives `aria-keyshorts` where it gives the others
/// `aria-keyshortcuts` (interpretation INT-011 of the conformance suite).
const EMPTY_ELEMENTS: [&str; 11] = [
    "br",
    "col",
    "hr",
    "img",
    "qti-associable-hotspot",
    "qti-end-attempt-interaction",
    "qti-gap",
    "qti-hotspot-choice",
    "qti-text-entry-interaction",
    "source",
    "track",
];

/// The content elements whose types the XSD declares no `xml:base` on.
const ELEMENTS_WITHOUT_XML_BASE: [&str; 40] = [
    "article",
    "aside",
    "audio",
    "bdi",
    "bdo",
    "caption",
    "colgroup",
    "details",
    "figcaption",
    "figure",
    "footer",
    "header",
    "label",
    "li",
    "nav",
    "picture",
    "qti-gap-img",
    "qti-gap-text",
    "qti-inline-choice",
    "qti-position-object-interaction",
    "qti-prompt",
    "qti-simple-associable-choice",
    "qti-simple-choice",
    "qti-stimulus-body",
    "rb",
    "rp",
    "rt",
    "rtc",
    "ruby",
    "section",
    "source",
    "summary",
    "tbody",
    "td",
    "tfoot",
    "th",
    "thead",
    "tr",
    "track",
    "video",
];

#[cfg(test)]
mod tests {
    use crate::{AssessmentItem, test_support};

    /// The test of interpretation INT-011 of the conformance suite.
    #[test]
    fn xml_base_and_keyboard_shortcuts_are_rejected_where_the_xsd_does_not_declare_them() {
        let diagnostics = test_support::diagnostics(
            AssessmentItem::read,
            "<qti-assessment-item xmlns=\"http://www.imsglobal.org/xsd/imsqtiasi_v3p0\" identifier=\"i\" title=\"t\" time-dependent=\"false\"><qti-item-body>
<article xml:base=\"mars/\"><p xml:base=\"mars/\" aria-keyshortcuts=\"M\" aria-keyshorts=\"M\">Mars <img src=\"mars.png\" alt=\"Mars\" aria-keyshorts=\"M\" aria-keyshortcuts=\"M\"/></p></article>
</qti-item-body></qti-assessment-item>",
        );
        assert_eq!(
            diagnostics,
            [
                "2:10: article does not allow the attribute xml:base, which the XSD does not declare and is not named data-* (RULE GLOBAL ELEMENT (article): Assertion 1)",
                "2:69: p does not allow the attribute aria-keyshorts, which the XSD does not declare and is not named data-* (RULE GLOBAL ELEMENT (p): Assertion 3)",
                "2:143: img does not allow the attribute aria-keyshortcuts, which the XSD does not declare and is not named data-* (RULE GLOBAL ELEMENT (img): Assertion 4)",
            ]
        );
    }
}
