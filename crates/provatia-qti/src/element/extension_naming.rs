//! The Schematron rules of the QTI 3.0.1 XSD that constrain the names of
//! extension attributes: on each element a rule names, an attribute the XSD
//! does not declare must be named `data-*` (interpretation INT-013 of the
//! conformance suite). Reading rejects any other.

use crate::diagnostics::Diagnostic;
use crate::xml::{Attribute, Element, QTI, XSI};

/// The elements of the rule set `RULESET_ROOTELEMENT_DATAEXTENSIONRULES`,
/// which may also carry `xsi:schemaLocation`.
const ROOT_ELEMENTS: [&str; 4] = [
    "qti-assessment-item",
    "qti-assessment-section",
    "qti-assessment-stimulus",
    "qti-assessment-test",
];

/// The elements of the rule set `RULESET_GLOBALELEMENT_DATAEXTENSIONRULES`.
const GLOBAL_ELEMENTS: [&str; 74] = [
    "a",
    "abbr",
    "acronym",
    "address",
    "article",
    "aside",
    "audio",
    "b",
    "bdi",
    "bdo",
    "big",
    "blockquote",
    "br",
    "caption",
    "cite",
    "code",
    "col",
    "colgroup",
    "dd",
    "details",
    "dfn",
    "div",
    "dl",
    "dt",
    "em",
    "figcaption",
    "figure",
    "footer",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "header",
    "hr",
    "i",
    "img",
    "kbd",
    "label",
    "li",
    "nav",
    "object",
    "ol",
    "p",
    "picture",
    "pre",
    "q",
    "rb",
    "rp",
    "rt",
    "rtc",
    "ruby",
    "samp",
    "section",
    "small",
    "source",
    "span",
    "strong",
    "sub",
    "summary",
    "sup",
    "table",
    "tbody",
    "td",
    "tfoot",
    "th",
    "thead",
    "tr",
    "track",
    "tt",
    "ul",
    "var",
    "video",
];

/// The elements of the rule set `RULESET_LOCALELEMENT_DATAEXTENSIONRULES`.
const LOCAL_ELEMENTS: [&str; 49] = [
    "qti-assessment-item-ref",
    "qti-assessment-section-ref",
    "qti-assessment-stimulus-ref",
    "qti-associable-hotspot",
    "qti-associate-interaction",
    "qti-card-entry",
    "qti-choice-interaction",
    "qti-custom-interaction",
    "qti-drawing-interaction",
    "qti-end-attempt-interaction",
    "qti-extended-text-interaction",
    "qti-feedback-block",
    "qti-feedback-inline",
    "qti-gap",
    "qti-gap-img",
    "qti-gap-match-interaction",
    "qti-gap-text",
    "qti-graphic-associate-interaction",
    "qti-graphic-gap-match-interaction",
    "qti-graphic-order-interaction",
    "qti-hotspot-choice",
    "qti-hotspot-interaction",
    "qti-hottext",
    "qti-hottext-interaction",
    "qti-html-content",
    "qti-inline-choice",
    "qti-inline-choice-interaction",
    "qti-label",
    "qti-match-interaction",
    "qti-media-interaction",
    "qti-modal-feedback",
    "qti-order-interaction",
    "qti-portable-custom-interaction",
    "qti-position-object-interaction",
    "qti-position-object-stage",
    "qti-prompt",
    "qti-rubric-block",
    "qti-select-point-interaction",
    "qti-simple-associable-choice",
    "qti-simple-choice",
    "qti-simple-match-set",
    "qti-slider-interaction",
    "qti-stimulus-body",
    "qti-template-block",
    "qti-template-inline",
    "qti-test-feedback",
    "qti-test-part",
    "qti-text-entry-interaction",
    "qti-upload-interaction",
];

/// The diagnostic of `attribute`, the `position`-th attribute of `element`,
/// which the XSD does not declare on `element`, when a rule names `element`
/// and the attribute's name is not one the rule admits.
pub(crate) fn rejection(
    element: &Element,
    attribute: &Attribute,
    position: usize,
) -> Option<Diagnostic> {
    if element.name.namespace.as_deref() != Some(QTI) {
        return None;
    }
    let local = element.name.local.as_str();
    let rule = if ROOT_ELEMENTS.contains(&local) {
        "ROOT"
    } else if GLOBAL_ELEMENTS.contains(&local) {
        "GLOBAL"
    } else if LOCAL_ELEMENTS.contains(&local) {
        "LOCAL"
    } else {
        return None;
    };
    let admitted = attribute.qualified.starts_with("data-")
        || (rule == "ROOT"
            && attribute.name.namespace.as_deref() == Some(XSI)
            && attribute.name.local == "schemaLocation")
        // The rule of qti-custom-interaction lists an attribute `extension`,
        // which its type does not declare.
        || (local == "qti-custom-interaction" && attribute.qualified == "extension");
    (!admitted).then(|| {
        Diagnostic::new(
            attribute.position,
            format!(
                "{} does not allow the attribute {}, which the XSD does not declare and is not \
                 named data-* (RULE {rule} ELEMENT ({local}): Assertion {position})",
                element.qualified, attribute.qualified
            ),
        )
    })
}

#[cfg(test)]
mod tests {
    use crate::content::{Block, BlockInteraction};
    use crate::{AssessmentItem, AssessmentSection, ExtensionAttribute, test_support};

    /// The diagnostics of an item whose root carries `attributes` and whose
    /// body holds `body`, on line 2.
    fn diagnostics(attributes: &str, body: &str) -> Vec<String> {
        test_support::diagnostics(
            AssessmentItem::read,
            &format!(
                "<qti-assessment-item xmlns=\"http://www.imsglobal.org/xsd/imsqtiasi_v3p0\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" xmlns:v=\"urn:example:vendor\" identifier=\"i\" title=\"t\" time-dependent=\"false\"{attributes}><qti-item-body>\n{body}\n</qti-item-body></qti-assessment-item>"
            ),
        )
    }

    /// The test of interpretation INT-013 of the conformance suite.
    #[test]
    fn an_attribute_the_xsd_does_not_declare_is_named_data() {
        assert_eq!(
            diagnostics(
                " v:origin=\"atlas\"",
                "<p data-planet=\"4\" title=\"Mars\">Mars <img src=\"mars.png\" alt=\"Mars\" xsi:type=\"image\"/></p>"
            ),
            [
                "1:205: qti-assessment-item does not allow the attribute v:origin, which the XSD does not declare and is not named data-* (RULE ROOT ELEMENT (qti-assessment-item): Assertion 4)",
                "2:20: p does not allow the attribute title, which the XSD does not declare and is not named data-* (RULE GLOBAL ELEMENT (p): Assertion 2)",
                "2:69: img does not allow the attribute xsi:type, which the XSD does not declare and is not named data-* (RULE GLOBAL ELEMENT (img): Assertion 3)",
            ]
        );
    }

    /// The names of an element and of attributes in namespaces, the attributes
    /// admitted by their prefixes, one of them that of an inclusion, whose own
    /// prefix the writer binds around it.
    /// qti/content-model#Read, write, read
    #[test]
    fn an_attribute_that_its_prefix_admits_is_written_with_a_prefix_that_admits_it() {
        let paragraph = "<p data-v:origin=\"atlas\" data-xi:level=\"4\">Mars</p>";
        let item = AssessmentItem::read(&format!(
            "<qti-assessment-item xmlns=\"http://www.imsglobal.org/xsd/imsqtiasi_v3p0\" xmlns:data-v=\"urn:example:vendor\" xmlns:data-xi=\"http://www.w3.org/2001/XInclude\" identifier=\"i\" title=\"t\" time-dependent=\"false\" data-v:origin=\"atlas\"><qti-item-body>{paragraph}<data-xi:include href=\"moons.xml\"><data-xi:fallback>{paragraph}</data-xi:fallback></data-xi:include></qti-item-body></qti-assessment-item>"
        ))
        .expect("the item reads");
        let written = item.to_xml();
        assert_eq!(AssessmentItem::read(&written), Ok(item), "{written}");
    }

    /// The test of interpretation INT-013 of the conformance suite.
    #[test]
    fn a_root_may_carry_its_schema_location() {
        let section = AssessmentSection::read(
            "<qti-assessment-section xmlns=\"http://www.imsglobal.org/xsd/imsqtiasi_v3p0\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" xsi:schemaLocation=\"http://www.imsglobal.org/xsd/imsqtiasi_v3p0 qti.xsd\" identifier=\"S\" title=\"s\" visible=\"true\" data-origin=\"atlas\"/>",
        )
        .expect("the section reads");
        assert_eq!(section.extensions[0].name, "data-origin");
    }

    /// The test of interpretation INT-013 of the conformance suite.
    #[test]
    fn content_kept_as_written_keeps_its_attributes() {
        let item = AssessmentItem::read(
            "<qti-assessment-item xmlns=\"http://www.imsglobal.org/xsd/imsqtiasi_v3p0\" identifier=\"i\" title=\"t\" time-dependent=\"false\"><qti-response-declaration identifier=\"R\" cardinality=\"single\" base-type=\"string\"/><qti-item-body><qti-custom-interaction response-identifier=\"R\"><div xmlns=\"urn:example:vendor\" title=\"panel\"/></qti-custom-interaction></qti-item-body></qti-assessment-item>",
        )
        .expect("the item reads");
        let Some(Block::Interaction(BlockInteraction::Custom(custom))) = item
            .item_body
            .as_ref()
            .and_then(|body| body.content.first())
        else {
            panic!("the body holds the custom interaction");
        };
        assert_eq!(
            custom.content[0].attributes,
            [ExtensionAttribute {
                namespace: None,
                name: "title".to_owned(),
                value: "panel".to_owned(),
            }]
        );
    }
}
