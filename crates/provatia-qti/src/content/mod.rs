//! Content presented to the candidate: the QTI subset of HTML, the MathML
//! and SSML in it, WAI-ARIA attributes, the interactions, feedback, rubric
//! blocks, template content, and printed variables, and a walk over the
//! parts of an item body.
//!
//! Five types hold content: [`Block`], [`Inline`], [`Flow`], which holds
//! either, [`BlockStatic`], a block other than an interaction, and
//! [`FlowStatic`], which holds a [`BlockStatic`] or an [`Inline`]. The XSD
//! gives almost every element its own selection of elements, such as a
//! `blockquote`, which holds HTML but no QTI element; the kinds hold the
//! union, and reading admits in each element only what its content model in
//! the XSD admits, rejecting the rest as not allowed there.
//!
//! Text in mixed content is kept exactly as written, whitespace included.
//! Elements in content are boxed, so that a node of content takes the space
//! of a `String`, not that of the largest element.

mod aria;
mod common_attributes;
mod embedded;
mod feedback;
mod grouping;
mod html;
pub(crate) mod interaction;
mod model;
mod part;
mod rubric;
mod table;
mod template;
mod text;
mod vocabulary;
mod walk;

pub use aria::{
    AriaAttributes, Autocomplete, Current, Invalid, Live, Relevant, RelevantChanges, Role, Sort,
    Tristate, TrueFalseUndefined,
};
pub use common_attributes::CommonAttributes;
pub use embedded::{
    Audio, Autoplay, Controls, CrossOrigin, Img, Loop, MediaAttributes, MediaContent, Muted,
    Object, Param, Picture, Preload, Source, Track, TrackDefault, TrackKind, ValueType, Video,
};
pub use feedback::{FeedbackBlock, FeedbackInline, ModalFeedback};
pub use grouping::{
    Bdi, BlockQuote, DescriptionList, DescriptionListItem, Details, Div, Figure, FlowElement, List,
};
pub use html::{EmptyElement, HtmlBlock, HtmlInline};
pub(crate) use interaction::interactions;
pub use interaction::{
    AssociableAttributes, AssociableHotspot, AssociateInteraction, BlockInteraction,
    ChoiceAttributes, ChoiceInteraction, ContextVariable, CustomInteraction, DrawingInteraction,
    EndAttemptInteraction, ExtendedTextInteraction, Gap, GapChoice, GapImg, GapMatchInteraction,
    GapText, Graphic, GraphicAssociateInteraction, GraphicGapMatchInteraction,
    GraphicOrderInteraction, HotspotChoice, HotspotInteraction, Hottext, HottextInteraction,
    InlineChoice, InlineChoiceInteraction, InlineInteraction, InteractionMarkup, InteractionModule,
    InteractionModules, Label, MatchInteraction, Media, MediaInteraction, OrderInteraction,
    PortableCustomInteraction, PositionObjectInteraction, PositionObjectStage, Prompt,
    SelectPointInteraction, SimpleAssociableChoice, SimpleChoice, SimpleMatchSet,
    SliderInteraction, Template, TemplateVariable, TextEntryInteraction, TextFormat,
    UploadInteraction,
};
pub use part::{BodyPart, BodyPartMut, HtmlPart, HtmlPartMut};
pub use rubric::{DefinedRubricUse, RubricBlock, RubricUse, TestRubricBlock};
pub use table::{
    CellAlign, Col, ColGroup, Scope, Table, TableBody, TableCell, TableCellElement, TableRow,
    TableSection, VerticalAlign,
};
pub use template::{PrintedVariable, TemplateBlock, TemplateInline};
pub use text::{A, Bdo, HtmlText, PhrasingElement, Q, Rtc, Ruby};

pub(crate) use model::ContentModel;
pub(crate) use part::{Interaction, Part};
pub(crate) use vocabulary::{MATHML, SSML};
pub(crate) use walk::{Walk, prune_field, walk_fields, walk_variants};

use crate::element::{Child, ElementType};
use std::fmt;

use crate::diagnostics::DocumentError;
use crate::element::read::{self, Attributes, Children, Read, Reporter};
use crate::element::write::{WriteXml, Writer, WrittenAttributes};
use crate::extension::{ExtensionElement, Include, is_include};
use crate::simple_types::{FromText, qti_enumeration};
use crate::xml::{self, Element, Node, QTI};
use vocabulary::Vocabulary;

qti_enumeration! {
    /// The read-aloud that content is kept from.
    SuppressTts {
        /// Kept from the delivery system's read-aloud.
        ComputerReadAloud = "computer-read-aloud",
        /// Kept from screen readers.
        ScreenReader = "screen-reader",
        /// Kept from both.
        All = "all",
    }
}

qti_enumeration! {
    /// How content is laid out, horizontally or vertically: the choices of
    /// an interaction, the scale of a slider, or an element of
    /// `aria-orientation`.
    Orientation {
        /// Arranged horizontally.
        Horizontal = "horizontal",
        /// Arranged vertically.
        Vertical = "vertical",
    }
}

qti_enumeration! {
    /// Whether matching a value shows or hides an element.
    ShowHide {
        /// Shown when the value matches.
        Show = "show",
        /// Hidden when the value matches.
        Hide = "hide",
    }
}

qti_enumeration! {
    /// The direction of text.
    Direction {
        /// Left to right.
        Ltr = "ltr",
        /// Right to left.
        Rtl = "rtl",
        /// Determined from the content.
        Auto = "auto",
    }
}

/// A length in pixels or, ending in `%`, a percentage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Length(String);

impl Length {
    /// The length as written, such as `160` or `50%`.
    ///
    /// ```
    /// use provatia_qti::AssessmentItem;
    /// use provatia_qti::content::{Block, BlockStatic, HtmlBlock, HtmlInline, Inline};
    ///
    /// let item = AssessmentItem::read(r#"
    ///     <qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    ///         identifier="mars" title="Mars" time-dependent="false">
    ///       <qti-item-body><p><img src="mars.png" alt="Mars" width="50%"/></p></qti-item-body>
    ///     </qti-assessment-item>"#)?;
    /// let first = item.item_body.and_then(|body| body.content.into_iter().next());
    /// let Some(Block::Static(BlockStatic::Html(HtmlBlock::P(p)))) = first else {
    ///     panic!("the body holds a paragraph")
    /// };
    /// let Inline::Html(HtmlInline::Img(img)) = &p.content[0] else {
    ///     panic!("the paragraph holds an image")
    /// };
    /// assert_eq!(img.width.as_ref().map(|width| width.as_str()), Some("50%"));
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Length {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl FromText for Length {
    const EXPECTED: &'static str = "digits, optionally followed by %";

    fn from_text(text: &str) -> Option<Self> {
        let digits = text.strip_suffix('%').unwrap_or(text);
        (!digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit()))
            .then(|| Self(text.to_owned()))
    }
}

/// Content that occupies a block of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    /// A block other than an interaction.
    Static(BlockStatic),
    /// An interaction.
    Interaction(BlockInteraction),
    /// `qti-position-object-stage`.
    PositionObjectStage(Box<PositionObjectStage>),
}

impl Kind for Block {
    fn recognize(
        reporter: &mut Reporter,
        element: &Element,
        model: ContentModel,
    ) -> Recognized<Self> {
        if model.admits(ContentModel::BLOCK_INTERACTION)
            && let Recognized::Read(interaction) = BlockInteraction::recognize(reporter, element)
        {
            return Recognized::Read(interaction.map(Block::Interaction));
        }
        if model.admits(ContentModel::POSITION_OBJECT_STAGE)
            && read::qti_local(&element.name) == Some("qti-position-object-stage")
        {
            return Recognized::Read(
                PositionObjectStage::read(reporter, element)
                    .map(|stage| Block::PositionObjectStage(Box::new(stage))),
            );
        }
        BlockStatic::recognize(reporter, element, model).map(Block::Static)
    }
}

impl WriteXml for Block {
    fn write(&self, writer: &mut Writer) {
        match self {
            Block::Static(block) => block.write(writer),
            Block::Interaction(interaction) => interaction.write(writer),
            Block::PositionObjectStage(stage) => stage.write(writer),
        }
    }
}

/// A block other than an interaction: the QTI class `blockStatic`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlockStatic {
    /// A block element of HTML.
    Html(HtmlBlock),
    /// A `math` element of MathML.
    Math(Box<ExtensionElement>),
    /// An `xi:include`.
    Include(Box<Include<Flow>>),
    /// `qti-feedback-block`.
    FeedbackBlock(Box<FeedbackBlock>),
    /// `qti-template-block`.
    TemplateBlock(Box<TemplateBlock>),
    /// `qti-rubric-block`.
    RubricBlock(Box<RubricBlock>),
}

impl Kind for BlockStatic {
    fn recognize(
        reporter: &mut Reporter,
        element: &Element,
        model: ContentModel,
    ) -> Recognized<Self> {
        let template_block = |reporter: &mut Reporter, content| {
            TemplateBlock::read(reporter, element, content)
                .map(|block| BlockStatic::TemplateBlock(Box::new(block)))
        };
        Recognized::Read(match read::qti_local(&element.name) {
            Some("qti-feedback-block") if model.admits(ContentModel::FEEDBACK_BLOCK) => {
                FeedbackBlock::read(reporter, element, ContentModel::FEEDBACK_BLOCK_CONTENT)
                    .map(|block| BlockStatic::FeedbackBlock(Box::new(block)))
            }
            Some("qti-feedback-block") if model.admits(ContentModel::TEMPLATE_FEEDBACK_BLOCK) => {
                FeedbackBlock::read(reporter, element, ContentModel::TEMPLATE_BLOCK_CONTENT)
                    .map(|block| BlockStatic::FeedbackBlock(Box::new(block)))
            }
            Some("qti-template-block") if model.admits(ContentModel::TEMPLATE_BLOCK) => {
                template_block(reporter, ContentModel::TEMPLATE_BLOCK_CONTENT)
            }
            Some("qti-template-block") if model.admits(ContentModel::RUBRIC_TEMPLATES) => {
                template_block(reporter, ContentModel::RUBRIC_TEMPLATE_BLOCK_CONTENT)
            }
            Some("qti-rubric-block") if model.admits(ContentModel::RUBRIC_BLOCK) => {
                RubricBlock::read(reporter, element)
                    .map(|block| BlockStatic::RubricBlock(Box::new(block)))
            }
            _ if model.admits(ContentModel::INCLUDE) && is_include(&element.name) => {
                read_include(reporter, element, model)
                    .map(|include| BlockStatic::Include(Box::new(include)))
            }
            _ => {
                return match vocabulary::recognize_math(reporter, element, model) {
                    Some(math) => Recognized::Read(Ok(BlockStatic::Math(Box::new(math)))),
                    None => HtmlBlock::recognize(reporter, element, model).map(BlockStatic::Html),
                };
            }
        })
    }
}

impl WriteXml for BlockStatic {
    fn write(&self, writer: &mut Writer) {
        match self {
            BlockStatic::Html(block) => block.write(writer),
            BlockStatic::Math(math) => math.write(writer),
            BlockStatic::Include(include) => include.write(writer),
            BlockStatic::FeedbackBlock(block) => block.write(writer),
            BlockStatic::TemplateBlock(block) => block.write(writer),
            BlockStatic::RubricBlock(block) => block.write(writer),
        }
    }
}

/// The blocks of an item body.
impl Child for Block {
    const NAMES: &'static str = "element";

    fn read_next(reporter: &mut Reporter, children: &mut Children<'_>) -> Option<Read<Self>> {
        let block = children.next_element()?;
        let model = ContentModel::ITEM_BODY;
        Some(recognize_or_reject(
            reporter,
            block,
            children.parent(),
            model,
        ))
    }
}

/// The blocks that a gap match or a hottext interaction holds last.
impl Child for BlockStatic {
    const NAMES: &'static str = "block of content";

    fn read_next(reporter: &mut Reporter, children: &mut Children<'_>) -> Option<Read<Self>> {
        let block = children.next_element()?;
        let model = ContentModel::BLOCK_STATIC;
        Some(recognize_or_reject(
            reporter,
            block,
            children.parent(),
            model,
        ))
    }
}

/// Content that flows within a line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Inline {
    /// Text.
    Text(String),
    /// An inline element of HTML.
    Html(HtmlInline),
    /// A `math` element of MathML.
    Math(Box<ExtensionElement>),
    /// An element of SSML.
    Ssml(Box<ExtensionElement>),
    /// An `xi:include`.
    Include(Box<Include<Flow>>),
    /// `qti-printed-variable`.
    PrintedVariable(Box<PrintedVariable>),
    /// `qti-feedback-inline`.
    FeedbackInline(Box<FeedbackInline>),
    /// `qti-template-inline`.
    TemplateInline(Box<TemplateInline>),
    /// An interaction.
    Interaction(InlineInteraction),
    /// `qti-hottext`.
    Hottext(Box<Hottext>),
    /// `qti-gap`.
    Gap(Box<Gap>),
}

impl Kind for Inline {
    fn recognize(
        reporter: &mut Reporter,
        element: &Element,
        model: ContentModel,
    ) -> Recognized<Self> {
        let template_inline = |reporter: &mut Reporter, content| {
            TemplateInline::read(reporter, element, content)
                .map(|inline| Inline::TemplateInline(Box::new(inline)))
        };
        Recognized::Read(match read::qti_local(&element.name) {
            Some("qti-printed-variable") if model.admits(ContentModel::PRINTED_VARIABLE) => {
                PrintedVariable::read(reporter, element)
                    .map(|printed| Inline::PrintedVariable(Box::new(printed)))
            }
            Some("qti-feedback-inline") if model.admits(ContentModel::FEEDBACK_INLINE) => {
                FeedbackInline::read(reporter, element)
                    .map(|feedback| Inline::FeedbackInline(Box::new(feedback)))
            }
            Some("qti-template-inline") if model.admits(ContentModel::TEMPLATE_INLINE) => {
                template_inline(reporter, ContentModel::TEMPLATE_INLINE_CONTENT)
            }
            Some("qti-template-inline") if model.admits(ContentModel::RUBRIC_TEMPLATES) => {
                template_inline(reporter, ContentModel::RUBRIC_TEMPLATE_INLINE_CONTENT)
            }
            Some("qti-hottext") if model.admits(ContentModel::HOTTEXT) => {
                Hottext::read(reporter, element).map(|hottext| Inline::Hottext(Box::new(hottext)))
            }
            Some("qti-gap") if model.admits(ContentModel::GAP) => {
                Gap::read(reporter, element).map(|gap| Inline::Gap(Box::new(gap)))
            }
            _ if model.admits(ContentModel::INCLUDE) && is_include(&element.name) => {
                read_include(reporter, element, model)
                    .map(|include| Inline::Include(Box::new(include)))
            }
            _ => {
                if model.admits(ContentModel::INLINE_INTERACTION)
                    && let Recognized::Read(interaction) =
                        InlineInteraction::recognize(reporter, element)
                {
                    return Recognized::Read(interaction.map(Inline::Interaction));
                }
                return match vocabulary::recognize(reporter, element, model) {
                    Some(Vocabulary::Math(math)) => {
                        Recognized::Read(Ok(Inline::Math(Box::new(math))))
                    }
                    Some(Vocabulary::Ssml(ssml)) => {
                        Recognized::Read(Ok(Inline::Ssml(Box::new(ssml))))
                    }
                    None => HtmlInline::recognize(reporter, element, model).map(Inline::Html),
                };
            }
        })
    }
}

impl Mixed for Inline {
    fn text(text: String) -> Self {
        Inline::Text(text)
    }
}

impl WriteXml for Inline {
    fn write(&self, writer: &mut Writer) {
        match self {
            Inline::Text(text) => writer.text(text),
            Inline::Html(inline) => inline.write(writer),
            Inline::Math(math) => math.write(writer),
            Inline::Ssml(ssml) => ssml.write(writer),
            Inline::Include(include) => include.write(writer),
            Inline::PrintedVariable(printed) => printed.write(writer),
            Inline::FeedbackInline(feedback) => feedback.write(writer),
            Inline::TemplateInline(template) => template.write(writer),
            Inline::Interaction(interaction) => interaction.write(writer),
            Inline::Hottext(hottext) => hottext.write(writer),
            Inline::Gap(gap) => gap.write(writer),
        }
    }
}

/// Content that may be either blocks or inline content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Flow {
    /// A block.
    Block(Block),
    /// Inline content.
    Inline(Inline),
}

impl Kind for Flow {
    fn recognize(
        reporter: &mut Reporter,
        element: &Element,
        model: ContentModel,
    ) -> Recognized<Self> {
        match Inline::recognize(reporter, element, model) {
            Recognized::Read(inline) => Recognized::Read(inline.map(Flow::Inline)),
            Recognized::Other => Block::recognize(reporter, element, model).map(Flow::Block),
        }
    }
}

impl Mixed for Flow {
    fn text(text: String) -> Self {
        Flow::Inline(Inline::Text(text))
    }
}

impl WriteXml for Flow {
    fn write(&self, writer: &mut Writer) {
        match self {
            Flow::Block(block) => block.write(writer),
            Flow::Inline(inline) => inline.write(writer),
        }
    }
}

/// Content that may be either blocks other than interactions or inline
/// content: the QTI class `flowStatic`, which a prompt and a choice hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FlowStatic {
    /// A block other than an interaction.
    Block(BlockStatic),
    /// Inline content.
    Inline(Inline),
}

impl FlowStatic {
    /// Reads `markup`, the content of an element that holds what a prompt
    /// does, such as `<p>Which planet is <em>red</em>?</p>`, rejecting it
    /// with every violation found, each at its position in a document whose
    /// root is a `qti-prompt` that holds `markup`. A reference by ID may name
    /// an element of the document the markup is for, such as a catalog.
    ///
    /// ```
    /// use provatia_qti::content::FlowStatic;
    ///
    /// let markup = "<p>Is 1 &lt; <strong>2</strong>?</p>";
    /// assert_eq!(FlowStatic::write_all(&FlowStatic::read_all(markup)?), markup);
    /// let helped = r#"<span data-catalog-idref="orbit">orbit</span>"#;
    /// assert!(FlowStatic::read_all(helped).is_ok());
    /// assert!(FlowStatic::read_all("<script>alert(1)</script>").is_err());
    /// assert!(FlowStatic::read_all("<p>One</p></qti-prompt><qti-prompt>").is_err());
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Returns the diagnostics of markup that is not well-formed or holds
    /// what a prompt does not.
    pub fn read_all(markup: &str) -> Result<Vec<Self>, DocumentError> {
        let root = xml::parse(&format!(
            "<qti-prompt xmlns=\"{QTI}\">{markup}</qti-prompt>"
        ))?;
        read::tree(
            &root,
            QTI,
            "qti-prompt",
            |reporter, element| {
                let read = read_mixed(reporter, element, ContentModel::PROMPT);
                reporter.leave_references();
                read
            },
            |_, _, _| {},
        )
    }

    /// Writes `content` as the markup [`FlowStatic::read_all`] reads.
    #[must_use]
    pub fn write_all(content: &[Self]) -> String {
        Writer::content(content)
    }
}

impl Kind for FlowStatic {
    fn recognize(
        reporter: &mut Reporter,
        element: &Element,
        model: ContentModel,
    ) -> Recognized<Self> {
        match Inline::recognize(reporter, element, model) {
            Recognized::Read(inline) => Recognized::Read(inline.map(FlowStatic::Inline)),
            Recognized::Other => {
                BlockStatic::recognize(reporter, element, model).map(FlowStatic::Block)
            }
        }
    }
}

impl Mixed for FlowStatic {
    fn text(text: String) -> Self {
        FlowStatic::Inline(Inline::Text(text))
    }
}

impl WriteXml for FlowStatic {
    fn write(&self, writer: &mut Writer) {
        match self {
            FlowStatic::Block(block) => block.write(writer),
            FlowStatic::Inline(inline) => inline.write(writer),
        }
    }
}

/// A kind of content: the elements one enum of the model holds.
pub(crate) trait Kind: Sized {
    /// Reads `element` if it is of this kind and `model` admits it.
    fn recognize(
        reporter: &mut Reporter,
        element: &Element,
        model: ContentModel,
    ) -> Recognized<Self>;
}

/// A kind of content that holds text too.
pub(crate) trait Mixed: Kind {
    /// The content of a run of text.
    fn text(text: String) -> Self;
}

/// The result of reading an element as one kind of content: either it is
/// not of that kind or not admitted (`Other`), or it is, with the result of
/// reading it (`Read`).
pub(crate) enum Recognized<T> {
    Other,
    Read(Read<T>),
}

impl<T> Recognized<T> {
    pub(crate) fn map<U>(self, convert: impl FnOnce(T) -> U) -> Recognized<U> {
        match self {
            Recognized::Other => Recognized::Other,
            Recognized::Read(read) => Recognized::Read(read.map(convert)),
        }
    }
}

/// Reads element-only content of one kind, as `model` admits it.
pub(crate) fn read_elements<T: Kind>(
    reporter: &mut Reporter,
    parent: &Element,
    model: ContentModel,
) -> Read<Vec<T>> {
    let children = Children::new(reporter, parent);
    read_remaining(reporter, children, parent, model)
}

/// Reads element-only content of one kind, as `model` admits it, of which
/// the content model of `parent` requires at least one element: its
/// absence is reported.
pub(crate) fn read_non_empty_elements<T: Kind>(
    reporter: &mut Reporter,
    parent: &Element,
    model: ContentModel,
) -> Read<Vec<T>> {
    let content = read_elements(reporter, parent, model)?;
    if content.is_empty() {
        return reporter.reject(
            parent.position,
            format!("{} needs at least one element", parent.qualified),
        );
    }
    Ok(content)
}

/// Reads the children of `parent` that `children` has left unmatched as
/// content of one kind, as `model` admits it.
pub(crate) fn read_remaining<T: Kind>(
    reporter: &mut Reporter,
    mut children: Children<'_>,
    parent: &Element,
    model: ContentModel,
) -> Read<Vec<T>> {
    let mut content = Vec::new();
    while let Some(element) = children.next_element() {
        content.push(recognize_or_reject(reporter, element, parent, model));
    }
    children.finish(reporter);
    read::all(content)
}

/// Reads mixed content: text, and the elements of one kind that `model`
/// admits.
pub(crate) fn read_mixed<T: Mixed>(
    reporter: &mut Reporter,
    parent: &Element,
    model: ContentModel,
) -> Read<Vec<T>> {
    let content = parent
        .content
        .iter()
        .map(|node| match node {
            Node::Text { text, .. } => Ok(T::text(text.clone())),
            Node::Element(element) => recognize_or_reject(reporter, element, parent, model),
        })
        .collect();
    read::all(content)
}

/// A field that holds the content of a `qti-content-body`: a `Vec` where the
/// element requires one, and an `Option` where it does not.
pub(crate) trait BodyField: Sized {
    /// Reads the next child, if it is a `qti-content-body`, as mixed content
    /// that `model` admits.
    fn read_body(
        reporter: &mut Reporter,
        children: &mut Children<'_>,
        model: ContentModel,
    ) -> Read<Self>;

    fn write_body(&self, writer: &mut Writer);
}

impl<T: Mixed + WriteXml> BodyField for Option<Vec<T>> {
    fn read_body(
        reporter: &mut Reporter,
        children: &mut Children<'_>,
        model: ContentModel,
    ) -> Read<Self> {
        let body = children.optional("qti-content-body").map(|body| {
            Attributes::new(body).finish(reporter);
            read_mixed(reporter, body, model)
        });
        body.transpose()
    }

    fn write_body(&self, writer: &mut Writer) {
        if let Some(content) = self {
            content.write_body(writer);
        }
    }
}

impl<T: Mixed + WriteXml> BodyField for Vec<T> {
    fn read_body(
        reporter: &mut Reporter,
        children: &mut Children<'_>,
        model: ContentModel,
    ) -> Read<Self> {
        let content = Option::read_body(reporter, children, model)?;
        match content {
            Some(content) => Ok(content),
            None => children.reject_parent(reporter, "needs a qti-content-body"),
        }
    }

    fn write_body(&self, writer: &mut Writer) {
        writer.mixed("qti-content-body", WrittenAttributes::new(), self);
    }
}

/// A [`BodyField`], to be written.
pub(crate) struct Body<'a, T>(pub(crate) &'a T);

impl<T: BodyField> WriteXml for Body<'_, T> {
    fn write(&self, writer: &mut Writer) {
        self.0.write_body(writer);
    }
}

/// Reads `element`, an `xi:include` in content that `model` admits, whose
/// fallback holds content `model` admits.
fn read_include(
    reporter: &mut Reporter,
    element: &Element,
    model: ContentModel,
) -> Read<Include<Flow>> {
    Include::read(
        reporter,
        element,
        &|reporter, child, _| match Flow::recognize(reporter, child, model) {
            Recognized::Read(content) => Some(content),
            Recognized::Other => None,
        },
    )
}

/// Reads `element` as content of kind `T` in `parent`, reporting it as not
/// allowed there when it is not of that kind or `model` does not admit it.
fn recognize_or_reject<T: Kind>(
    reporter: &mut Reporter,
    element: &Element,
    parent: &Element,
    model: ContentModel,
) -> Read<T> {
    match T::recognize(reporter, element, model) {
        Recognized::Read(content) => content,
        Recognized::Other => read::not_allowed(reporter, element, parent),
    }
}
