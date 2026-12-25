//! Content inspection: what a document declares, and the conformance
//! features and vendor-defined extensions it uses, read without executing
//! it; a document as one role is to see it, and the catalog cards a PNP
//! document selects in it; and the resources a document loads.

mod asset_references;
mod catalog_cards;
mod describe;
mod feature;
mod inventory;
mod misfit_rules;
mod vendor_extensions;
mod view;

pub(crate) use asset_references::carries_reference;
pub use asset_references::{AssetHref, AssetKind, rewrite_file_references, visit_asset_references};
pub use catalog_cards::CatalogCard;
pub use describe::{
    AdaptiveSection, ContextVariable, Description, DocumentKind, InteractionKind, Outcome,
    PartStructure, SectionStructure, SectionsDescription, TestStructure, TimeLimitsDescription,
    UsedInteraction,
};
pub use feature::Feature;
pub use misfit_rules::{MisfitRule, ValueType};
pub use vendor_extensions::{VendorExtension, VendorExtensionKind};
pub use view::{View, Views};

use crate::catalog::CatalogInfo;
use crate::content::{BodyPart, TestRubricBlock, Walk};
use crate::item::{AssessmentItem, AssessmentStimulus};
use crate::test::{AssessmentSection, AssessmentTest, TestFeedback};

/// A document whose content inspection reads part by part.
trait Content {
    /// Calls `visit` with each part of the document's content, in document
    /// order.
    fn visit_parts<'a>(&'a self, visit: &mut impl FnMut(BodyPart<'a>));
}

/// An item's content: its body, its catalogs, and its modal feedback.
impl Content for AssessmentItem {
    fn visit_parts<'a>(&'a self, visit: &mut impl FnMut(BodyPart<'a>)) {
        if let Some(body) = &self.item_body {
            body.content.walk(visit);
        }
        self.catalog_info.walk(visit);
        self.modal_feedbacks.walk(visit);
    }
}

/// A shared stimulus's content: its body and its catalogs.
impl Content for AssessmentStimulus {
    fn visit_parts<'a>(&'a self, visit: &mut impl FnMut(BodyPart<'a>)) {
        self.stimulus_body.content.walk(visit);
        self.catalog_info.walk(visit);
    }
}

/// A test's content: the rubric blocks of the test, then those of each test
/// part and of the sections of [`AssessmentSection::sections`] it defines,
/// followed by the part's feedback, then the test's feedback.
impl Content for AssessmentTest {
    fn visit_parts<'a>(&'a self, visit: &mut impl FnMut(BodyPart<'a>)) {
        self.rubric_blocks.walk(visit);
        for part in &self.test_parts {
            part.rubric_blocks.walk(visit);
            for section in part.inline_sections() {
                section.visit_parts(visit);
            }
            part.test_feedbacks.walk(visit);
        }
        self.test_feedbacks.walk(visit);
    }
}

/// A section's content: the rubric blocks of the sections of
/// [`AssessmentSection::sections`].
impl Content for AssessmentSection {
    fn visit_parts<'a>(&'a self, visit: &mut impl FnMut(BodyPart<'a>)) {
        for section in self.sections() {
            section.rubric_blocks.walk(visit);
        }
    }
}

/// A rubric block's content: its content body and its catalog.
impl Content for TestRubricBlock {
    fn visit_parts<'a>(&'a self, visit: &mut impl FnMut(BodyPart<'a>)) {
        self.walk_content(visit);
    }
}

/// Test feedback's content: its content body and its catalog.
impl Content for TestFeedback {
    fn visit_parts<'a>(&'a self, visit: &mut impl FnMut(BodyPart<'a>)) {
        self.walk(visit);
    }
}

/// The `qti-catalog-info` elements of `document`'s content, in document
/// order.
fn catalogs(document: &impl Content) -> Vec<&CatalogInfo> {
    let mut catalogs = Vec::new();
    document.visit_parts(&mut |part| {
        if let BodyPart::CatalogInfo(info) = part {
            catalogs.push(info);
        }
    });
    catalogs
}
