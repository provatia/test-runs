//! Which elements and attributes of a document the model reads.

use provatia_qti::xml::{self, Element, XSI};
use provatia_qti::{ModeledElement, modeled};

use crate::support;
use crate::{catalog, companion, content};

/// Each element `modeled` returns, as its qualified name and the qualified
/// names of the attributes read from it.
fn names<'a>(modeled: &[ModeledElement<'a>]) -> Vec<(&'a str, Vec<&'a str>)> {
    modeled
        .iter()
        .map(|read| {
            let attributes = read
                .attributes
                .iter()
                .map(|attribute| attribute.qualified.as_str())
                .collect();
            (read.element.qualified.as_str(), attributes)
        })
        .collect()
}

/// Every element of the tree under `element`, in document order, with its
/// attributes other than those of the XML Schema instance namespace.
fn every_element(element: &Element) -> Vec<(&str, Vec<&str>)> {
    let attributes = element
        .attributes
        .iter()
        .filter(|attribute| attribute.name.namespace.as_deref() != Some(XSI))
        .map(|attribute| attribute.qualified.as_str())
        .collect();
    let mut elements = vec![(element.qualified.as_str(), attributes)];
    for child in element.elements() {
        elements.extend(every_element(child));
    }
    elements
}

/// The test of interpretation INT-011 of the conformance suite.
#[test]
fn every_element_and_attribute_of_a_valid_document_is_read() {
    for path in [
        "conformance/fixtures/runtime/choice/single-selection/item.xml",
        "conformance/fixtures/runtime/outcome-processing/total-score/test.xml",
    ] {
        let root = xml::parse(&support::document(path)).expect("the fixture is well-formed");
        assert_eq!(names(&modeled(&root)), every_element(&root), "{path}");
    }
    for document in [
        content::HTML_SUBSET,
        content::ARIA,
        content::FEEDBACK,
        catalog::CATALOG,
        companion::COMPANION,
    ] {
        let root = xml::parse(document).expect("the item is well-formed");
        assert_eq!(names(&modeled(&root)), every_element(&root));
    }
}

#[test]
fn an_attribute_whose_value_is_rejected_is_read() {
    let root = xml::parse(
        r#"<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
               identifier="t" title="t" tool-version="1" data-sample-extension="kept">
             <qti-test-part identifier="p" navigation-mode="sideways" submission-mode="simultaneous">
               <qti-sample-unknown-element/>
             </qti-test-part>
           </qti-assessment-test>"#,
    )
    .expect("the document is well-formed");
    assert_eq!(
        names(&modeled(&root)),
        [
            (
                "qti-assessment-test",
                vec!["identifier", "title", "tool-version"]
            ),
            (
                "qti-test-part",
                vec!["identifier", "navigation-mode", "submission-mode"]
            ),
        ]
    );
}

#[test]
fn a_section_document_is_read_from_its_root() {
    let root = xml::parse(
        r#"<qti-assessment-section xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
               identifier="moons" title="Moons" visible="true">
             <qti-ordering shuffle="true"/>
             <qti-assessment-section-ref identifier="R" href="rings.xml"/>
           </qti-assessment-section>"#,
    )
    .expect("the document is well-formed");
    assert_eq!(names(&modeled(&root)), every_element(&root));
}

#[test]
fn a_root_of_no_document_the_model_reads_gives_no_element() {
    let root = xml::parse(r#"<qti-assessment-item identifier="i" title="t"/>"#)
        .expect("the document is well-formed");
    assert!(modeled(&root).is_empty());
}
