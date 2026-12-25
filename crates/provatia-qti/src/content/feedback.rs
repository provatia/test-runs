//! Integrated feedback, which an item's outcome variables show or hide:
//! inline and block feedback in the item body, and modal feedback after
//! response processing.

use crate::catalog::CatalogInfo;
use crate::content::walk::walk_fields;
use crate::content::{
    self, BodyPartMut, CommonAttributes, ContentModel, Flow, FlowStatic, Inline, ShowHide, Walk,
};
use crate::diagnostics::Location;
use crate::read::{Attributes, Children, Read, Reporter};
use crate::simple_types::{ExtensionAttribute, Identifier};
use crate::stylesheet::Stylesheet;
use crate::write::{self, WriteXml, Writer, WrittenAttributes};
use crate::xml::Element;

/// A `qti-feedback-inline`: inline content shown or hidden by the value of
/// an outcome variable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeedbackInline {
    /// The outcome variable whose value controls the feedback.
    pub outcome_identifier: Identifier,
    /// The value of the outcome variable that matches the feedback.
    pub identifier: Identifier,
    /// Whether a match shows or hides the feedback; absent means shows.
    pub show_hide: Option<ShowHide>,
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// The text and inline elements, in document order.
    pub content: Vec<Inline>,
    /// Where the feedback was read from.
    pub location: Location,
}

impl FeedbackInline {
    pub(crate) fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let outcome_identifier = attributes.required(reporter, "outcome-identifier");
        let identifier = attributes.required(reporter, "identifier");
        let show_hide = attributes.optional(reporter, "show-hide");
        let common = CommonAttributes::read(reporter, attributes);
        let content = content::read_mixed(reporter, element, ContentModel::FEEDBACK_INLINE_CONTENT);
        Ok(Self {
            outcome_identifier: outcome_identifier?,
            identifier: identifier?,
            show_hide: show_hide?,
            attributes: common?,
            content: content?,
            location: Location::of(element),
        })
    }
}

impl WriteXml for FeedbackInline {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .with("outcome-identifier", &self.outcome_identifier)
            .with("identifier", &self.identifier)
            .with_optional("show-hide", self.show_hide);
        content::write_mixed(
            writer,
            "qti-feedback-inline",
            attributes,
            &self.attributes,
            &self.content,
        );
    }
}

walk_fields!(part FeedbackInline { content });

/// A `qti-feedback-block`: a block shown or hidden by the value of an
/// outcome variable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeedbackBlock {
    /// The outcome variable whose value controls the feedback.
    pub outcome_identifier: Identifier,
    /// The value of the outcome variable that matches the feedback.
    pub identifier: Identifier,
    /// Whether a match shows or hides the feedback; absent means shows.
    pub show_hide: Option<ShowHide>,
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// The stylesheets that apply to the feedback.
    pub stylesheets: Vec<Stylesheet>,
    /// The content of its `qti-content-body`, when it has one.
    pub content_body: Option<Vec<Flow>>,
    /// Alternative content for elements of the block.
    pub catalog_info: Option<CatalogInfo>,
    /// Where the feedback was read from.
    pub location: Location,
}

impl FeedbackBlock {
    /// The feedback block `element`, whose content body has the content
    /// `content`: that of `FeedbackBlockDType`, or that of a template block
    /// for one of `TemplateBlockFeedbackBlockDType`.
    pub(crate) fn read(
        reporter: &mut Reporter,
        element: &Element,
        content: ContentModel,
    ) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let outcome_identifier = attributes.required(reporter, "outcome-identifier");
        let identifier = attributes.required(reporter, "identifier");
        let show_hide = attributes.optional(reporter, "show-hide");
        let common = CommonAttributes::read(reporter, attributes);
        let mut children = Children::new(reporter, element);
        let stylesheets = children.each(reporter, "qti-stylesheet", Stylesheet::read);
        let content_body = content::read_content_body(reporter, &mut children, content);
        let catalog_info = children.read_optional(reporter, "qti-catalog-info", CatalogInfo::read);
        children.finish(reporter);
        Ok(Self {
            outcome_identifier: outcome_identifier?,
            identifier: identifier?,
            show_hide: show_hide?,
            attributes: common?,
            stylesheets: stylesheets?,
            content_body: content_body.transpose()?,
            catalog_info: catalog_info?,
            location: Location::of(element),
        })
    }
}

impl WriteXml for FeedbackBlock {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .with("outcome-identifier", &self.outcome_identifier)
            .with("identifier", &self.identifier)
            .with_optional("show-hide", self.show_hide);
        writer.elements(
            "qti-feedback-block",
            self.attributes.written(attributes),
            |writer| {
                write::each(writer, &self.stylesheets);
                if let Some(content_body) = &self.content_body {
                    content::write_content_body(writer, content_body);
                }
                if let Some(catalog_info) = &self.catalog_info {
                    catalog_info.write(writer);
                }
            },
        );
    }
}

walk_fields!(part FeedbackBlock {
    stylesheets,
    content_body,
    catalog_info
});

/// A `qti-modal-feedback`: feedback shown to the candidate apart from the
/// item body, after response processing, by the value of an outcome
/// variable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModalFeedback {
    /// The outcome variable whose value controls the feedback.
    pub outcome_identifier: Identifier,
    /// Whether a match shows or hides the feedback.
    pub show_hide: ShowHide,
    /// The value of the outcome variable that matches the feedback.
    pub identifier: Identifier,
    /// The title shown with the feedback.
    pub title: Option<String>,
    /// Further attributes, kept as written.
    pub extensions: Vec<ExtensionAttribute>,
    /// The stylesheets that apply to the feedback.
    pub stylesheets: Vec<Stylesheet>,
    /// The content of its `qti-content-body`.
    pub content_body: Vec<FlowStatic>,
    /// Alternative content for elements of the feedback.
    pub catalog_info: Option<CatalogInfo>,
    /// Where the feedback was read from.
    pub location: Location,
}

impl ModalFeedback {
    /// Calls `visit` with each inline node of the feedback's content, as
    /// [`ItemBody::visit_inline_mut`](crate::ItemBody::visit_inline_mut)
    /// does for an item body.
    ///
    /// ```
    /// use provatia_qti::AssessmentItem;
    /// use provatia_qti::content::Inline;
    ///
    /// let mut item = AssessmentItem::read(r#"
    ///     <qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    ///         identifier="mars" title="Mars" time-dependent="false">
    ///       <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
    ///       <qti-outcome-declaration identifier="LEVEL" cardinality="single" base-type="identifier"/>
    ///       <qti-modal-feedback outcome-identifier="LEVEL" identifier="low" show-hide="hide">
    ///         <qti-content-body><p>You scored <qti-printed-variable identifier="SCORE"/>.</p></qti-content-body>
    ///       </qti-modal-feedback>
    ///     </qti-assessment-item>"#)?;
    /// item.modal_feedbacks[0].visit_inline_mut(|inline| {
    ///     if let Inline::PrintedVariable(_) = inline {
    ///         *inline = Inline::Text("2".to_owned());
    ///     }
    /// });
    /// assert!(item.to_xml().contains("<p>You scored 2.</p>"));
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    pub fn visit_inline_mut(&mut self, mut visit: impl FnMut(&mut Inline)) {
        self.walk_inline_mut(&mut visit);
    }

    /// Calls `visit` with each part of the feedback's content, to be
    /// changed, as [`ItemBody::visit_mut`](crate::ItemBody::visit_mut) does
    /// for an item body.
    ///
    /// ```
    /// use provatia_qti::AssessmentItem;
    /// use provatia_qti::content::BodyPartMut;
    ///
    /// let mut item = AssessmentItem::read(r#"
    ///     <qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    ///         identifier="mars" title="Mars" time-dependent="false">
    ///       <qti-outcome-declaration identifier="FEEDBACK" cardinality="single"
    ///           base-type="identifier"/>
    ///       <qti-modal-feedback outcome-identifier="FEEDBACK" identifier="wrong" show-hide="show">
    ///         <qti-content-body><p><img src="mars.png" alt="Mars"/></p></qti-content-body>
    ///       </qti-modal-feedback>
    ///     </qti-assessment-item>"#)?;
    /// item.modal_feedbacks[0].visit_mut(|part| {
    ///     if let BodyPartMut::Img(img) = part {
    ///         img.alt = "The red planet".to_owned();
    ///     }
    /// });
    /// assert!(item.to_xml().contains(r#"alt="The red planet""#));
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    pub fn visit_mut(&mut self, mut visit: impl FnMut(BodyPartMut<'_>)) {
        self.walk_mut(&mut visit);
    }

    pub(crate) fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let outcome_identifier = attributes.required(reporter, "outcome-identifier");
        let show_hide = attributes.required(reporter, "show-hide");
        let identifier = attributes.required(reporter, "identifier");
        let title = attributes.optional(reporter, "title");
        let extensions = attributes.finish_with_extensions(reporter);
        let mut children = Children::new(reporter, element);
        let stylesheets = children.each(reporter, "qti-stylesheet", Stylesheet::read);
        let content_body = content::read_required_content_body(
            reporter,
            &mut children,
            element,
            ContentModel::MODAL_FEEDBACK,
        );
        let catalog_info = children.read_optional(reporter, "qti-catalog-info", CatalogInfo::read);
        children.finish(reporter);
        Ok(Self {
            outcome_identifier: outcome_identifier?,
            show_hide: show_hide?,
            identifier: identifier?,
            title: title?,
            extensions,
            stylesheets: stylesheets?,
            content_body: content_body?,
            catalog_info: catalog_info?,
            location: Location::of(element),
        })
    }
}

impl WriteXml for ModalFeedback {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .with("outcome-identifier", &self.outcome_identifier)
            .with("show-hide", &self.show_hide)
            .with("identifier", &self.identifier)
            .with_optional("title", self.title.as_ref())
            .with_extensions(&self.extensions);
        writer.elements("qti-modal-feedback", attributes, |writer| {
            write::each(writer, &self.stylesheets);
            content::write_content_body(writer, &self.content_body);
            if let Some(catalog_info) = &self.catalog_info {
                catalog_info.write(writer);
            }
        });
    }
}

walk_fields!(ModalFeedback {
    stylesheets,
    content_body,
    catalog_info
});
