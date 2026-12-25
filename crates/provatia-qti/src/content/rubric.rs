//! Rubric blocks: instructions and guidance for the views of an item body,
//! a test, a test part, or a section.

use std::fmt;

use crate::catalog::CatalogInfo;
use crate::content::template::PrintedVariable;
use crate::content::walk::walk_fields;
use crate::content::{self, CommonAttributes, ContentModel, FlowStatic};
use crate::content_inspection::Views;
use crate::read::{Attributes, Children, FromText, Read, Reporter};
use crate::simple_types::{ExtensionName, qti_enumeration};
use crate::stylesheet::Stylesheet;
use crate::write::{self, WriteXml, Writer, WrittenAttributes};
use crate::xml::Element;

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

impl RubricBlock {
    pub(crate) fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let rubric_use = attributes.required(reporter, "use");
        let view = attributes.required(reporter, "view");
        let common = CommonAttributes::read(reporter, attributes);
        let mut children = Children::new(reporter, element);
        let stylesheets = children.each(reporter, "qti-stylesheet", Stylesheet::read);
        let content_body = content::read_required_content_body(
            reporter,
            &mut children,
            element,
            ContentModel::RUBRIC_BLOCK_CONTENT,
        );
        let catalog_info = children.read_optional(reporter, "qti-catalog-info", CatalogInfo::read);
        children.finish(reporter);
        Ok(Self {
            rubric_use: rubric_use?,
            view: view?,
            attributes: common?,
            stylesheets: stylesheets?,
            content_body: content_body?,
            catalog_info: catalog_info?,
        })
    }
}

impl WriteXml for RubricBlock {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .with("use", &self.rubric_use)
            .with("view", &self.view);
        writer.elements(
            "qti-rubric-block",
            self.attributes.written(attributes),
            |writer| {
                write::each(writer, &self.stylesheets);
                content::write_content_body(writer, &self.content_body);
                if let Some(catalog_info) = &self.catalog_info {
                    catalog_info.write(writer);
                }
            },
        );
    }
}

walk_fields!(part RubricBlock {
    stylesheets,
    content_body,
    catalog_info
});

/// A `qti-rubric-block` of a test, a test part, or a section, whose content
/// holds HTML, MathML, and SSML but no QTI element.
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

    pub(crate) fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let view = attributes.required(reporter, "view");
        let rubric_use = attributes.optional(reporter, "use");
        let common = CommonAttributes::read(reporter, attributes);
        let mut children = Children::new(reporter, element);
        let stylesheets = children.each(reporter, "qti-stylesheet", Stylesheet::read);
        let content_body = content::read_required_content_body(
            reporter,
            &mut children,
            element,
            ContentModel::TEST_RUBRIC_BLOCK,
        );
        let catalog_info = children.read_optional(reporter, "qti-catalog-info", CatalogInfo::read);
        let printed_variable =
            children.read_optional(reporter, "qti-printed-variable", PrintedVariable::read);
        children.finish(reporter);
        Ok(Self {
            view: view?,
            rubric_use: rubric_use?,
            attributes: common?,
            stylesheets: stylesheets?,
            content_body: content_body?,
            catalog_info: catalog_info?,
            printed_variable: printed_variable?,
        })
    }
}

impl WriteXml for TestRubricBlock {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .with("view", &self.view)
            .with_optional("use", self.rubric_use.as_ref());
        writer.elements(
            "qti-rubric-block",
            self.attributes.written(attributes),
            |writer| {
                write::each(writer, &self.stylesheets);
                content::write_content_body(writer, &self.content_body);
                if let Some(catalog_info) = &self.catalog_info {
                    catalog_info.write(writer);
                }
                if let Some(printed_variable) = &self.printed_variable {
                    printed_variable.write(writer);
                }
            },
        );
    }
}

walk_fields!(part TestRubricBlock {
    stylesheets,
    content_body,
    catalog_info,
    printed_variable
});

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
