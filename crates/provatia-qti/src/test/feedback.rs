//! Test feedback: content a test or a test part shows the candidate as its
//! outcomes direct.

use crate::catalog::CatalogInfo;
use crate::content::{self, ContentModel, FlowStatic, Inline, ShowHide, Walk, walk_fields};
use crate::diagnostics::Location;
use crate::read::{Attributes, Children, Read, Reporter};
use crate::simple_types::{ExtensionAttribute, Identifier, qti_enumeration};
use crate::stylesheet::Stylesheet;
use crate::write::{self, WriteXml, Writer, WrittenAttributes};
use crate::xml::Element;

qti_enumeration! {
    /// When test feedback is available to the candidate.
    TestFeedbackAccess {
        /// At the end of the test part or the test that holds it.
        AtEnd = "atEnd",
        /// Directly after outcome processing, during the test.
        During = "during",
    }
}

/// A `qti-test-feedback`: content shown to the candidate, or hidden, by the
/// value of a test outcome.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestFeedback {
    /// When the feedback is available.
    pub access: TestFeedbackAccess,
    /// The test's outcome variable whose value controls the feedback. Reading
    /// requires the test to declare it, of base type identifier and single
    /// or multiple cardinality.
    pub outcome_identifier: Identifier,
    /// Whether the feedback is shown or hidden when that variable holds
    /// [`TestFeedback::identifier`].
    pub show_hide: ShowHide,
    /// The value of the outcome variable that matches the feedback.
    pub identifier: Identifier,
    /// The title shown with the feedback.
    pub title: Option<String>,
    /// Further attributes, kept as written.
    pub extensions: Vec<ExtensionAttribute>,
    /// The stylesheets that apply to the feedback.
    pub stylesheets: Vec<Stylesheet>,
    /// The content of its `qti-content-body`, when it has one.
    pub content_body: Option<Vec<FlowStatic>>,
    /// Alternative content for elements of the feedback.
    pub catalog_info: Option<CatalogInfo>,
    /// Where the feedback was read from.
    pub location: Location,
}

impl TestFeedback {
    /// Writes the feedback as an element of its own, in the QTI namespace,
    /// which it declares as the default: content to present, written
    /// without an XML declaration or a schema location, since the QTI 3.0.1
    /// XSD declares `qti-test-feedback` only inside a test or a test part.
    ///
    /// ```
    /// use provatia_qti::AssessmentTest;
    ///
    /// # let text = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/doc/planets-test.xml"));
    /// let text = text.replace(
    ///     "</qti-test-part>",
    ///     r#"<qti-test-feedback access="during" outcome-identifier="FEEDBACK" show-hide="show" identifier="halfway"><qti-content-body><p>Halfway there.</p></qti-content-body></qti-test-feedback></qti-test-part>"#,
    /// ).replace(
    ///     "<qti-test-part ",
    ///     r#"<qti-outcome-declaration identifier="FEEDBACK" cardinality="single" base-type="identifier"/><qti-test-part "#,
    /// );
    /// let test = AssessmentTest::read(&text)?;
    /// assert_eq!(
    ///     test.test_parts[0].test_feedbacks[0].to_xml(),
    ///     r#"<qti-test-feedback xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" access="during" outcome-identifier="FEEDBACK" show-hide="show" identifier="halfway">
    ///   <qti-content-body><p>Halfway there.</p></qti-content-body>
    /// </qti-test-feedback>"#
    /// );
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    #[must_use]
    pub fn to_xml(&self) -> String {
        Writer::element(self)
    }

    /// Calls `visit` with each inline node of the feedback's content, as
    /// [`ItemBody::visit_inline_mut`](crate::ItemBody::visit_inline_mut)
    /// does for an item body.
    ///
    /// ```
    /// use provatia_qti::AssessmentTest;
    /// use provatia_qti::content::Inline;
    ///
    /// # let text = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/doc/planets-test.xml"));
    /// let text = text.replace(
    ///     "</qti-test-part>",
    ///     r#"<qti-test-feedback access="atEnd" outcome-identifier="FEEDBACK" show-hide="show" identifier="done"><qti-content-body><p>You scored <qti-printed-variable identifier="SCORE"/>.</p></qti-content-body></qti-test-feedback></qti-test-part>"#,
    /// ).replace(
    ///     "<qti-test-part ",
    ///     r#"<qti-outcome-declaration identifier="FEEDBACK" cardinality="single" base-type="identifier"/><qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/><qti-test-part "#,
    /// );
    /// let mut test = AssessmentTest::read(&text)?;
    /// let feedback = &mut test.test_parts[0].test_feedbacks[0];
    /// feedback.visit_inline_mut(|inline| {
    ///     if let Inline::PrintedVariable(_) = inline {
    ///         *inline = Inline::Text("2".to_owned());
    ///     }
    /// });
    /// assert!(feedback.to_xml().contains("<p>You scored 2.</p>"));
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    pub fn visit_inline_mut(&mut self, mut visit: impl FnMut(&mut Inline)) {
        self.walk_inline_mut(&mut visit);
    }

    pub(crate) fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let access = attributes.required(reporter, "access");
        let outcome_identifier = attributes.required(reporter, "outcome-identifier");
        let show_hide = attributes.required(reporter, "show-hide");
        let identifier = attributes.required(reporter, "identifier");
        let title = attributes.optional(reporter, "title");
        let extensions = attributes.finish_with_extensions(reporter);
        let mut children = Children::new(reporter, element);
        let stylesheets = children.each(reporter, "qti-stylesheet", Stylesheet::read);
        let content_body =
            content::read_content_body(reporter, &mut children, ContentModel::TEST_FEEDBACK);
        let catalog_info = children.read_optional(reporter, "qti-catalog-info", CatalogInfo::read);
        children.finish(reporter);
        Ok(Self {
            access: access?,
            outcome_identifier: outcome_identifier?,
            show_hide: show_hide?,
            identifier: identifier?,
            title: title?,
            extensions,
            stylesheets: stylesheets?,
            content_body: content_body.transpose()?,
            catalog_info: catalog_info?,
            location: Location::of(element),
        })
    }
}

impl WriteXml for TestFeedback {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .with("access", &self.access)
            .with("outcome-identifier", &self.outcome_identifier)
            .with("show-hide", &self.show_hide)
            .with("identifier", &self.identifier)
            .with_optional("title", self.title.as_ref())
            .with_extensions(&self.extensions);
        writer.elements("qti-test-feedback", attributes, |writer| {
            write::each(writer, &self.stylesheets);
            if let Some(content_body) = &self.content_body {
                content::write_content_body(writer, content_body);
            }
            if let Some(catalog_info) = &self.catalog_info {
                catalog_info.write(writer);
            }
        });
    }
}

walk_fields!(TestFeedback {
    stylesheets,
    content_body,
    catalog_info
});
