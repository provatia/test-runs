//! The references of a test or a section document to other documents and to
//! the files of its CAT engine.

use provatia_qti::{
    AdaptiveRef, AssessmentItemRef, AssessmentSection, AssessmentSectionRef, AssessmentTest,
    SectionAssembly,
};

/// The item and section references of a test or a section document, and
/// the references of its adaptive sections to the files of their CAT
/// engine, with those of the sections inline in it, in document order.
pub(super) struct References<'d> {
    pub(super) items: Vec<&'d AssessmentItemRef>,
    pub(super) sections: Vec<&'d AssessmentSectionRef>,
    adaptive: Vec<&'d AdaptiveRef>,
}

impl<'d> References<'d> {
    pub(super) fn of_test(test: &'d AssessmentTest) -> Self {
        Self {
            items: test.item_refs().collect(),
            sections: test.section_refs(),
            adaptive: adaptive_refs(test.sections()),
        }
    }

    pub(super) fn of_section(section: &'d AssessmentSection) -> Self {
        Self {
            items: section.item_refs(),
            sections: section.section_refs(),
            adaptive: adaptive_refs(section.sections()),
        }
    }

    /// The `href` of each reference of an adaptive section to the engine
    /// settings, the usage data, or the metadata of its CAT engine.
    pub(super) fn adaptive_hrefs(&self) -> impl Iterator<Item = &'d str> + use<'_, 'd> {
        self.adaptive
            .iter()
            .map(|reference| reference.href.as_str())
    }
}

/// The references of the adaptive sections among `sections` to the engine
/// settings, the usage data, and the metadata of their CAT engine.
fn adaptive_refs(sections: Vec<&AssessmentSection>) -> Vec<&AdaptiveRef> {
    sections
        .into_iter()
        .filter_map(|section| match &section.assembly {
            SectionAssembly::Adaptive(selection) => Some(selection),
            SectionAssembly::Rules { .. } => None,
        })
        .flat_map(|selection| {
            [
                &selection.adaptive_settings_ref,
                &selection.usagedata_ref,
                &selection.metadata_ref,
            ]
        })
        .flatten()
        .collect()
}
