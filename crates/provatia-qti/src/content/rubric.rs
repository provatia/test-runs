//! Rubric blocks: instructions and guidance for the views of an item body,
//! a test, a test part, or a section.

use crate::element::element;
use std::fmt;

use crate::catalog::CatalogInfo;
use crate::content::template::PrintedVariable;
use crate::content::{CommonAttributes, FlowStatic, Inline, Walk};
use crate::element::write::Writer;
use crate::simple_types::{ExtensionName, FromText, Views, qti_enumeration};
use crate::stylesheet::Stylesheet;

qti_enumeration! {
    /// A use of a rubric block that QTI defines.
    DefinedRubricUse {
        /// Instructions for the candidate or another view.
        Instructions = "instructions",
        /// Guidance on scoring.
        Scoring = "scoring",
        /// Guidance on navigation.
        Navigation = "navigation",
    }
}

/// What a rubric block is for: a use QTI defines, or an extension, as the
/// union of `use` in the QTI 3.0.1 XSD admits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RubricUse {
    /// A use QTI defines.
    Defined(DefinedRubricUse),
    /// A use outside QTI's.
    Extension(ExtensionName),
}

impl fmt::Display for RubricUse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RubricUse::Defined(defined) => defined.fmt(f),
            RubricUse::Extension(extension) => extension.fmt(f),
        }
    }
}

impl FromText for RubricUse {
    const EXPECTED: &'static str =
        "instructions, scoring, navigation, or ext: followed by letters, digits, _, ., or -";

    fn from_text(text: &str) -> Option<Self> {
        DefinedRubricUse::from_token(text)
            .map(RubricUse::Defined)
            .or_else(|| ExtensionName::from_text(text).map(RubricUse::Extension))
    }
}

/// A `qti-rubric-block` of an item body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RubricBlock {
    /// What the block is for.
    pub rubric_use: RubricUse,
    /// The views the block is shown to.
    pub view: Views,
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// The stylesheets that apply to the block.
    pub stylesheets: Vec<Stylesheet>,
    /// The content of its `qti-content-body`.
    pub content_body: Vec<FlowStatic>,
    /// Alternative content for elements of the block.
    pub catalog_info: Option<CatalogInfo>,
}

element!(part RubricBlock = "qti-rubric-block" [rubric_use = "use", view, ..attributes] {
    stylesheets, content_body in RUBRIC_BLOCK_CONTENT, catalog_info
});

/// A `qti-rubric-block` of a test, a test part, or a section, whose content
/// holds HTML, MathML, and SSML, and a QTI element only inside theirs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestRubricBlock {
    /// The views the block is shown to.
    pub view: Views,
    /// What the block is for.
    pub rubric_use: Option<RubricUse>,
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// The stylesheets that apply to the block.
    pub stylesheets: Vec<Stylesheet>,
    /// The content of its `qti-content-body`.
    pub content_body: Vec<FlowStatic>,
    /// Alternative content for elements of the block.
    pub catalog_info: Option<CatalogInfo>,
    /// The `qti-printed-variable` the XSD admits after the content body.
    pub printed_variable: Option<PrintedVariable>,
}

element!(part TestRubricBlock = "qti-rubric-block" [view, rubric_use = "use", ..attributes] {
    stylesheets, content_body in TEST_RUBRIC_BLOCK, catalog_info, printed_variable
});

impl TestRubricBlock {
    /// Writes the rubric block as an element of its own, in the QTI
    /// namespace, which it declares as the default. The QTI 3.0.1 XSD
    /// declares `qti-rubric-block` only inside a test, a test part, or a
    /// section, so the element is content to present, written without an
    /// XML declaration or a schema location, and not a document that
    /// validates.
    ///
    /// ```
    /// use provatia_qti::AssessmentSection;
    ///
    /// let section = AssessmentSection::read(r#"
    ///     <qti-assessment-section xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    ///         identifier="moons" title="Moons" visible="true">
    ///       <qti-rubric-block view="candidate">
    ///         <qti-content-body><p>Mars has two moons.</p></qti-content-body>
    ///       </qti-rubric-block>
    ///       <qti-assessment-item-ref identifier="I2" href="items/phobos.xml"/>
    ///     </qti-assessment-section>"#)?;
    /// assert_eq!(
    ///     section.rubric_blocks[0].to_xml(),
    ///     r#"<qti-rubric-block xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" view="candidate">
    ///   <qti-content-body><p>Mars has two moons.</p></qti-content-body>
    /// </qti-rubric-block>"#
    /// );
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    #[must_use]
    pub fn to_xml(&self) -> String {
        Writer::element(self)
    }

    /// Calls `visit` with each inline node of the rubric block's content, as
    /// [`ItemBody::visit_inline_mut`](crate::ItemBody::visit_inline_mut)
    /// does for an item body.
    pub fn visit_inline_mut(&mut self, mut visit: impl FnMut(&mut Inline)) {
        self.walk_inline_mut(&mut visit);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::AssessmentItem;

    #[test]
    fn a_use_is_defined_by_qti_or_an_extension() {
        assert_eq!(
            RubricUse::from_text("scoring"),
            Some(RubricUse::Defined(DefinedRubricUse::Scoring))
        );
        assert_eq!(
            RubricUse::from_text("ext:exam-room_2.b"),
            ExtensionName::from_text("ext:exam-room_2.b").map(RubricUse::Extension)
        );
        for invalid in [" scoring ", "ext:", "ext:two words", "extra", "EXT:a"] {
            assert_eq!(RubricUse::from_text(invalid), None, "{invalid}");
        }
        let item = r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    identifier="i" title="Planets" time-dependent="false">
  <qti-item-body>
    <qti-rubric-block use="ext:" view="scorer"><qti-content-body>a</qti-content-body></qti-rubric-block>
  </qti-item-body>
</qti-assessment-item>"#;
        assert_eq!(
            AssessmentItem::read(item)
                .expect_err("the use is an empty extension")
                .to_string(),
            format!(
                "4:23: attribute use of qti-rubric-block is \"ext:\"; expected {}",
                RubricUse::EXPECTED
            )
        );
    }
}
