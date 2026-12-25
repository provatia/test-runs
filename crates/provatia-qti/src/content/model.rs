//! The content models of the XSD, each as the elements it admits.

/// The elements one content model of the XSD admits, as a set of groups of
/// elements that the XSD's content models admit or leave out together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ContentModel(u32);

impl ContentModel {
    /// The phrasing elements of HTML5 other than `audio` and `video`: `a`,
    /// `abbr`, `b`, `bdi`, `bdo`, `br`, `cite`, `code`, `dfn`, `em`, `i`,
    /// `img`, `kbd`, `label`, `object`, `picture`, `q`, `ruby`, `samp`,
    /// `small`, `span`, `strong`, `sub`, `sup`, and `var`.
    pub(crate) const PHRASING: Self = Self(1);
    /// `acronym`, `big`, and `tt`, phrasing elements of HTML 4 that HTML5
    /// made obsolete.
    pub(crate) const OBSOLETE: Self = Self(1 << 1);
    /// `audio` and `video`.
    pub(crate) const MEDIA: Self = Self(1 << 2);
    /// The block elements of HTML: `address`, `article`, `aside`,
    /// `blockquote`, `div`, `dl`, `figure`, `footer`, `h1` to `h6`,
    /// `header`, `hr`, `nav`, `ol`, `p`, `pre`, `section`, `table`, and
    /// `ul`.
    pub(crate) const BLOCK: Self = Self(1 << 3);
    /// `details`.
    pub(crate) const DETAILS: Self = Self(1 << 4);
    /// `figcaption`.
    pub(crate) const FIGCAPTION: Self = Self(1 << 5);
    /// `param`.
    pub(crate) const PARAM: Self = Self(1 << 6);
    /// `rb`, `rp`, and `rtc`.
    pub(crate) const RUBY: Self = Self(1 << 7);
    /// `rt`.
    pub(crate) const RUBY_TEXT: Self = Self(1 << 8);
    /// `math` of MathML.
    pub(crate) const MATH: Self = Self(1 << 9);
    /// The elements of SSML that the XSD admits in QTI content.
    pub(crate) const SSML: Self = Self(1 << 10);
    /// `qti-printed-variable`.
    pub(crate) const PRINTED_VARIABLE: Self = Self(1 << 11);
    /// `qti-feedback-inline`.
    pub(crate) const FEEDBACK_INLINE: Self = Self(1 << 12);
    /// `qti-template-inline` of `TemplateInlineDType`.
    pub(crate) const TEMPLATE_INLINE: Self = Self(1 << 13);
    /// `qti-feedback-block`.
    pub(crate) const FEEDBACK_BLOCK: Self = Self(1 << 14);
    /// `qti-template-block` of `TemplateBlockDType`.
    pub(crate) const TEMPLATE_BLOCK: Self = Self(1 << 15);
    /// `qti-template-block` and `qti-template-inline` of a rubric block, of
    /// `RubricBlockTemplateBlockDType` and `RubricBlockTemplateInlineDType`.
    pub(crate) const RUBRIC_TEMPLATES: Self = Self(1 << 16);
    /// `qti-rubric-block` of an item body.
    pub(crate) const RUBRIC_BLOCK: Self = Self(1 << 17);
    /// The interactions that occupy a block of their own.
    pub(crate) const BLOCK_INTERACTION: Self = Self(1 << 18);
    /// The interactions that flow within a line.
    pub(crate) const INLINE_INTERACTION: Self = Self(1 << 19);
    /// `qti-hottext`.
    pub(crate) const HOTTEXT: Self = Self(1 << 20);
    /// `qti-gap`.
    pub(crate) const GAP: Self = Self(1 << 21);
    /// `qti-position-object-stage`.
    pub(crate) const POSITION_OBJECT_STAGE: Self = Self(1 << 22);
    /// `xi:include`, which the XSD admits wherever it admits `math`, except
    /// in the content of a catalog's card.
    pub(crate) const INCLUDE: Self = Self(1 << 23);
    /// `qti-feedback-block` of a template block's content body, of
    /// `TemplateBlockFeedbackBlockDType`, whose content body is that of the
    /// template block.
    pub(crate) const TEMPLATE_FEEDBACK_BLOCK: Self = Self(1 << 24);

    /// `source` and `track`, the content of `AudioDType` and `VideoDType`.
    pub(crate) const MEDIA_CONTENT: Self = Self(1 << 25);

    /// Any element, the content of `CustomInteractionDType` and
    /// `TemplateDType`.
    pub(crate) const ANY: Self = Self(u32::MAX);

    /// The content of `BDODType`.
    pub(crate) const BDO: Self = Self::PHRASING.with(Self::OBSOLETE).with(Self::SSML);
    /// The content of `RubricBlockTemplateInlineDType`.
    pub(crate) const RUBRIC_TEMPLATE_INLINE_CONTENT: Self = Self::BDO
        .with(Self::MATH)
        .with(Self::INCLUDE)
        .with(Self::PRINTED_VARIABLE);
    /// The content of `FeedbackInlineDType`.
    pub(crate) const FEEDBACK_INLINE_CONTENT: Self =
        Self::RUBRIC_TEMPLATE_INLINE_CONTENT.with(Self::TEMPLATE_INLINE);
    /// The content of `InlineChoiceDType`, and of `LabelDType`,
    /// `GapTextDType`, and `HotTextDType`, which a choice made of a run of
    /// text holds.
    pub(crate) const INLINE_CHOICE: Self =
        Self::FEEDBACK_INLINE_CONTENT.with(Self::FEEDBACK_INLINE);
    /// The content of `TemplateInlineDType`.
    pub(crate) const TEMPLATE_INLINE_CONTENT: Self =
        Self::INLINE_CHOICE.with(Self::HOTTEXT).with(Self::GAP);
    /// The content of `HTMLTextDType`, the type of `p`, `em`, and the other
    /// elements of text, and of `ADType`, `DTDType`, and `QDType`.
    pub(crate) const TEXT: Self = Self::TEMPLATE_INLINE_CONTENT.with(Self::INLINE_INTERACTION);
    /// The content of `HTMLContentDType`, the content of a catalog's card.
    pub(crate) const HTML_CONTENT: Self = Self::BDO
        .with(Self::MATH)
        .with(Self::MEDIA)
        .with(Self::BLOCK)
        .with(Self::DETAILS);
    /// The content of `PromptDType`.
    pub(crate) const PROMPT: Self = Self::HTML_CONTENT.with(Self::INCLUDE);
    /// The content body of test feedback, `TestFeedbackFlowContentBodyDType`.
    pub(crate) const TEST_FEEDBACK: Self = Self::PROMPT;
    /// The content body of a rubric block of a test, a test part, or a
    /// section, `TestRubricBlockContentBodyDType`.
    pub(crate) const TEST_RUBRIC_BLOCK: Self = Self::PROMPT;
    /// The content of `RubricBlockTemplateBlockContentBodyDType`.
    pub(crate) const RUBRIC_TEMPLATE_BLOCK_CONTENT: Self =
        Self::PROMPT.with(Self::PRINTED_VARIABLE);
    /// The content of `RubricBlockContentBodyDType`, the content body of a
    /// rubric block of an item body.
    pub(crate) const RUBRIC_BLOCK_CONTENT: Self =
        Self::RUBRIC_TEMPLATE_BLOCK_CONTENT.with(Self::RUBRIC_TEMPLATES);
    /// The content of `FeedbackFlowContentBodyDType`, the content body of
    /// modal feedback.
    pub(crate) const MODAL_FEEDBACK: Self = Self::RUBRIC_TEMPLATE_BLOCK_CONTENT
        .with(Self::TEMPLATE_INLINE)
        .with(Self::TEMPLATE_BLOCK)
        .with(Self::HOTTEXT);
    /// The content of `SimpleChoiceDType`, and that of
    /// `InteractionMarkupDType` before its templates.
    pub(crate) const CHOICE: Self = Self::RUBRIC_TEMPLATE_BLOCK_CONTENT
        .with(Self::TEMPLATE_INLINE)
        .with(Self::TEMPLATE_BLOCK)
        .with(Self::FEEDBACK_INLINE)
        .with(Self::FEEDBACK_BLOCK);
    /// The content of `TemplateBlockContentBodyDType`, the content body of
    /// a template block of an item body: that of a choice, with its
    /// feedback blocks of `TemplateBlockFeedbackBlockDType`.
    pub(crate) const TEMPLATE_BLOCK_CONTENT: Self = Self::RUBRIC_TEMPLATE_BLOCK_CONTENT
        .with(Self::TEMPLATE_INLINE)
        .with(Self::TEMPLATE_BLOCK)
        .with(Self::FEEDBACK_INLINE)
        .with(Self::TEMPLATE_FEEDBACK_BLOCK);
    /// The content of `FeedbackContentBodyDType`, the content body of
    /// feedback in a block.
    pub(crate) const FEEDBACK_BLOCK_CONTENT: Self = Self::INLINE_CHOICE
        .with(Self::MEDIA)
        .with(Self::BLOCK)
        .with(Self::FEEDBACK_BLOCK)
        .with(Self::TEMPLATE_BLOCK)
        .with(Self::BLOCK_INTERACTION)
        .with(Self::POSITION_OBJECT_STAGE);
    /// The content of `BaseHTML5FlowDType`, the type of `article`,
    /// `section`, and the other sectioning elements, and of `CaptionDType`,
    /// `DDDType`, `LIDType`, and `TDHDType`.
    pub(crate) const FLOW: Self = Self::INLINE_CHOICE
        .with(Self::MEDIA)
        .with(Self::BLOCK)
        .with(Self::FEEDBACK_BLOCK)
        .with(Self::TEMPLATE_BLOCK)
        .with(Self::BLOCK_INTERACTION)
        .with(Self::DETAILS)
        .with(Self::INLINE_INTERACTION)
        .with(Self::HOTTEXT);
    /// The content of `DivDType`.
    pub(crate) const DIV: Self = Self::FLOW.with(Self::POSITION_OBJECT_STAGE);
    /// The content of `StimulusBodyDType`.
    pub(crate) const STIMULUS_BODY: Self = Self::BLOCK
        .with(Self::MEDIA)
        .with(Self::MATH)
        .with(Self::INCLUDE);
    /// The blocks other than interactions of the `blockStaticGroup` of the
    /// QTI 3.0.1 information model, the content of a gap match or hottext
    /// interaction after its choices.
    pub(crate) const BLOCK_STATIC: Self = Self::BLOCK
        .with(Self::MEDIA)
        .with(Self::MATH)
        .with(Self::INCLUDE)
        .with(Self::FEEDBACK_BLOCK)
        .with(Self::TEMPLATE_BLOCK);
    /// The content of `ItemBodyDType`.
    pub(crate) const ITEM_BODY: Self = Self::BLOCK_STATIC
        .with(Self::RUBRIC_BLOCK)
        .with(Self::BLOCK_INTERACTION)
        .with(Self::POSITION_OBJECT_STAGE);
    /// The content of `BDIDType`, `BlockQuoteDType`, and `DetailsDType`
    /// after its `summary`.
    pub(crate) const GROUPING: Self = Self::BDO
        .with(Self::MEDIA)
        .with(Self::BLOCK)
        .with(Self::DETAILS);
    /// The content of `FigureDType`.
    pub(crate) const FIGURE: Self = Self::GROUPING.with(Self::FIGCAPTION);
    /// The content of `ObjectDType`.
    pub(crate) const OBJECT: Self = Self::PROMPT.with(Self::PARAM);
    /// The content of `BaseHTML5PhrasingDType`, the type of `rb`, `rp`,
    /// `rt`, and `summary`.
    pub(crate) const PHRASING_CONTENT: Self = Self::PHRASING.with(Self::MEDIA);
    /// The content of `RubyDType`.
    pub(crate) const RUBY_CONTENT: Self = Self::PHRASING_CONTENT
        .with(Self::RUBY)
        .with(Self::RUBY_TEXT);
    /// The content of `RTCDType`, which holds either phrasing elements or
    /// `rt` elements.
    pub(crate) const RTC: Self = Self::PHRASING_CONTENT.with(Self::RUBY_TEXT);

    pub(super) const fn with(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Whether the model admits the elements of `group`.
    pub(crate) fn admits(self, group: Self) -> bool {
        self.0 & group.0 != 0
    }
}
