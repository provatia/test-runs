//! Which elements and attributes of a document the model reads, whether or
//! not the document is valid.

use std::collections::HashMap;

use crate::diagnostics::Position;
use crate::element::ElementType;
use crate::element::read::{self, Reporter};
use crate::item::{AssessmentItem, AssessmentStimulus};
use crate::pnp::{self, PnpDocument};
use crate::test::{AssessmentSection, AssessmentTest};
use crate::xml::{Attribute, Element};

/// An element that the model reads, with the attributes it reads into
/// fields.
#[derive(Debug)]
pub struct ModeledElement<'a> {
    /// The element, borrowed from the tree the document was parsed into.
    pub element: &'a Element,
    /// Its attributes that the model reads into fields, in the order
    /// written. An attribute the model keeps only as an extension
    /// attribute, or rejects, is absent; one whose value it rejects is
    /// present.
    pub attributes: Vec<&'a Attribute>,
}

/// The elements of the document whose root is `root` that the model reads,
/// in document order, each with the attributes it reads into fields.
///
/// The document is read as [`AssessmentItem::read`], [`AssessmentTest::read`],
/// [`AssessmentSection::read`], [`AssessmentStimulus::read`], or
/// [`PnpDocument::read`] reads it, chosen by its root element, and its
/// violations do not stop the reading: an element is present once the
/// model has read it, so an element rejected where it stands, and everything
/// inside it, is absent. A root element that names none of these documents
/// gives no element.
///
/// ```
/// use provatia_qti::{modeled, xml};
///
/// // The item lacks the required `title`, which does not prevent reading.
/// let root = xml::parse(r#"
///     <qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
///         identifier="mars" data-level="2">
///       <qti-item-body><script/></qti-item-body>
///     </qti-assessment-item>"#)?;
/// let read: Vec<_> = modeled(&root)
///     .iter()
///     .map(|read| {
///         let attributes: Vec<_> =
///             read.attributes.iter().map(|attribute| attribute.qualified.as_str()).collect();
///         (read.element.qualified.as_str(), attributes)
///     })
///     .collect();
/// // `data-level` is kept as an extension attribute, and `script` is rejected.
/// assert_eq!(read, [("qti-assessment-item", vec!["identifier"]), ("qti-item-body", vec![])]);
/// # Ok::<(), provatia_qti::DocumentError>(())
/// ```
#[must_use]
pub fn modeled(root: &Element) -> Vec<ModeledElement<'_>> {
    let mut reporter = Reporter::recording(root);
    // Only the record of what was read is wanted; the model, or the
    // violations that prevented it, are not.
    let _ = match read::qti_local(&root.name) {
        Some("qti-assessment-item") => {
            <AssessmentItem as ElementType>::read(&mut reporter, root).map(drop)
        }
        Some("qti-assessment-test") => {
            <AssessmentTest as ElementType>::read(&mut reporter, root).map(drop)
        }
        Some("qti-assessment-section") => {
            <AssessmentSection as ElementType>::read(&mut reporter, root).map(drop)
        }
        Some("qti-assessment-stimulus") => {
            <AssessmentStimulus as ElementType>::read(&mut reporter, root).map(drop)
        }
        _ if root.name.is(Some(pnp::NAMESPACE), "access-for-all-pnp") => {
            <PnpDocument as ElementType>::read(&mut reporter, root).map(drop)
        }
        _ => return Vec::new(),
    };
    let record = reporter.into_record();
    let mut modeled = Vec::new();
    collect(root, &record, &mut modeled);
    modeled
}

/// Adds `element` and the elements inside it that `record` holds to
/// `modeled`, in document order. An element the model did not read holds
/// none that it read.
fn collect<'a>(
    element: &'a Element,
    record: &HashMap<Position, Vec<bool>>,
    modeled: &mut Vec<ModeledElement<'a>>,
) {
    let Some(taken) = record.get(&element.position) else {
        return;
    };
    let attributes = element
        .attributes
        .iter()
        .zip(taken)
        .filter(|(_, taken)| **taken)
        .map(|(attribute, _)| attribute)
        .collect();
    modeled.push(ModeledElement {
        element,
        attributes,
    });
    for child in element.elements() {
        collect(child, record, modeled);
    }
}
