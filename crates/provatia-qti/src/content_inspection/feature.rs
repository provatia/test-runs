//! The features of the QTI 3 Conformance Certification Guide, by their
//! identifiers.

use crate::content::interaction::InteractionKind;
use crate::content::interactions;

crate::enumeration! {
    /// A feature of the QTI 3 Conformance Certification Guide, Appendix A,
    /// whose token is its identifier. Each value's documentation names the
    /// construct by which a document uses the feature, as interpretation
    /// INT-024 of the conformance suite reads the guide, which also says why
    /// the guide's other identifiers are absent.
    pub Feature {
        /// `T-1`: a `qti-outcome-declaration` of a test.
        TestOutcomeDeclaration = "T-1",
        /// `T-2`: the `qti-time-limits` of a test.
        TestTimeLimits = "T-2",
        /// `T-3`: a `qti-stylesheet` in a test or a section document.
        TestStylesheet = "T-3",
        /// `T-4`: a test, which holds at least one `qti-test-part`.
        TestPart = "T-4",
        /// `T-5`: the `qti-item-session-control` of a test part.
        TestPartItemSessionControl = "T-5",
        /// `T-6`: the `qti-time-limits` of a test part.
        TestPartTimeLimits = "T-6",
        /// `T-7`: a test, whose test parts hold sections.
        SectionsInTestPart = "T-7",
        /// `T-8`: a `qti-test-feedback` of a test part.
        TestPartFeedback = "T-8",
        /// `T-9`: the `qti-outcome-processing` of a test.
        TestOutcomeProcessing = "T-9",
        /// `T-10`: a `qti-test-feedback` of a test itself.
        TestFeedback = "T-10",
        /// `T-11`: more than one `qti-test-part` in a test.
        MultipleTestParts = "T-11",
        /// `T-12`: more than one section, inline or by reference, in a test
        /// part.
        MultipleSectionsInTestPart = "T-12",
        /// `T-13`: a `qti-rubric-block` of a test or of a test part.
        TestRubricBlock = "T-13",
        /// `S-0`: a section document, whose root is `qti-assessment-section`.
        SectionRoot = "S-0",
        /// `S-1`: the `qti-item-session-control` of a section.
        SectionItemSessionControl = "S-1",
        /// `S-2`: the `qti-time-limits` of a section.
        SectionTimeLimits = "S-2",
        /// `S-3`: a `qti-selection`.
        Selection = "S-3",
        /// `S-4`: a `qti-ordering`.
        Ordering = "S-4",
        /// `S-5`: a `qti-rubric-block` of a section.
        SectionRubricBlock = "S-5",
        /// `S-6`: an `xi:include` inside a section.
        SectionInclude = "S-6",
        /// `S-7`: a `qti-assessment-item-ref`.
        ItemReference = "S-7",
        /// `S-8`: a section inside a section.
        NestedSection = "S-8",
        /// `S-9`: a `qti-assessment-section-ref`.
        SectionReference = "S-9",
        /// `I-0`: an item, whose root is `qti-assessment-item`.
        ItemRoot = "I-0",
        /// `I-1`: a `qti-response-declaration`.
        ResponseDeclaration = "I-1",
        /// `I-2`: a `qti-outcome-declaration` of an item.
        ItemOutcomeDeclaration = "I-2",
        /// `I-3`: a `qti-template-declaration`.
        TemplateDeclaration = "I-3",
        /// `I-4`: a `qti-assessment-stimulus-ref`.
        StimulusReference = "I-4",
        /// `I-5`: a `qti-template-processing`.
        TemplateProcessing = "I-5",
        /// `I-6`: a `qti-stylesheet` in an item or a shared stimulus.
        ItemStylesheet = "I-6",
        /// `I-7`: a `qti-item-body`.
        ItemBody = "I-7",
        /// `I-8`: an element of the QTI subset of HTML, the elements of the
        /// QTI namespace whose name does not begin with `qti-`.
        Html = "I-8",
        /// `I-9a`: a `qti-response-processing` that holds rules.
        ResponseProcessingRules = "I-9a",
        /// `I-9b`: a `qti-response-processing` that holds no rule and names
        /// a template by `template` or `template-location`.
        ResponseProcessingTemplate = "I-9b",
        /// `I-10`: a `qti-modal-feedback`.
        ModalFeedback = "I-10",
        /// `I-11`: a `qti-rubric-block` in an item.
        ItemRubricBlock = "I-11",
        /// `I-12`: an `xi:include` in an item or a shared stimulus.
        ItemInclude = "I-12",
        /// `I-13`: a `qti-companion-materials-info`.
        CompanionMaterials = "I-13",
        /// `I-14`: a `qti-catalog-info`.
        CatalogResources = "I-14",
        /// `I-15`: a `qti-context-declaration` of an item or a test.
        ContextDeclaration = "I-15",
        /// `I-16`: the `qti-time-limits` of an item reference, which limit
        /// the time of one item.
        ItemTimeLimits = "I-16",
        /// `I-17`: more than one interaction in an item.
        CompositeItem = "I-17",
        /// `I-18`: a MathML `math` element.
        MathMl = "I-18",
        /// `I-19`: on an interaction or an element inside one, a class whose
        /// name begins with `qti-`, or an attribute the shared vocabulary
        /// gives interactions, such as `data-max-selections-message`.
        SharedInteractionVocabulary = "I-19",
        /// `I-20`: on an element outside interactions, a class whose name
        /// begins with `qti-`.
        SharedCssClasses = "I-20",
        /// `Q-1`: a `qti-associate-interaction`.
        AssociateInteraction = "Q-1",
        /// `Q-2`: a `qti-choice-interaction`.
        ChoiceInteraction = "Q-2",
        /// `Q-3`: a `qti-drawing-interaction`.
        DrawingInteraction = "Q-3",
        /// `Q-4`: a `qti-end-attempt-interaction`.
        EndAttemptInteraction = "Q-4",
        /// `Q-5`: a `qti-extended-text-interaction`.
        ExtendedTextInteraction = "Q-5",
        /// `Q-6`: a `qti-gap-match-interaction`.
        GapMatchInteraction = "Q-6",
        /// `Q-7`: a `qti-graphic-associate-interaction`.
        GraphicAssociateInteraction = "Q-7",
        /// `Q-8`: a `qti-graphic-gap-match-interaction`.
        GraphicGapMatchInteraction = "Q-8",
        /// `Q-9`: a `qti-graphic-order-interaction`.
        GraphicOrderInteraction = "Q-9",
        /// `Q-10`: a `qti-hotspot-interaction`.
        HotspotInteraction = "Q-10",
        /// `Q-11`: a `qti-hottext-interaction`.
        HottextInteraction = "Q-11",
        /// `Q-12`: a `qti-inline-choice-interaction`.
        InlineChoiceInteraction = "Q-12",
        /// `Q-13`: a `qti-match-interaction`.
        MatchInteraction = "Q-13",
        /// `Q-14`: a `qti-media-interaction`.
        MediaInteraction = "Q-14",
        /// `Q-15`: a `qti-order-interaction`.
        OrderInteraction = "Q-15",
        /// `Q-16`: a `qti-portable-custom-interaction`.
        PortableCustomInteraction = "Q-16",
        /// `Q-17`: a `qti-position-object-interaction`.
        PositionObjectInteraction = "Q-17",
        /// `Q-18`: a `qti-select-point-interaction`.
        SelectPointInteraction = "Q-18",
        /// `Q-19`: a `qti-slider-interaction`.
        SliderInteraction = "Q-19",
        /// `Q-20`: a `qti-text-entry-interaction`.
        TextEntryInteraction = "Q-20",
        /// `Q-21`: a `qti-upload-interaction`.
        UploadInteraction = "Q-21",
        /// `Q-31`: a `qti-custom-interaction`, whose behaviour a vendor
        /// defines.
        CustomInteraction = "Q-31",
        /// `A-1`: an `img` whose `alt` is not empty.
        AlternativeTextForGraphics = "A-1",
        /// `A-2a`: one of the ARIA attributes `aria-describedby`,
        /// `aria-hidden`, `aria-label`, `aria-labelledby`, `aria-live`, and
        /// `role`.
        AriaSubset = "A-2a",
        /// `A-2b`: an ARIA attribute other than those of
        /// [`Feature::AriaSubset`].
        AriaFull = "A-2b",
        /// `A-3a`: an SSML element.
        NamespacedSsml = "A-3a",
        /// `A-3b`: a `data-ssml` attribute, which holds SSML as JSON.
        JsonSsml = "A-3b",
        /// `A-4a`: a `dir` attribute, a `bdo`, or a `bdi`.
        BidirectionalText = "A-4a",
        /// `A-4b`: a `ruby`.
        Ruby = "A-4b",
        /// `A-5`: a card for `additional-directions`, or the support in a
        /// PNP document.
        AdditionalDirections = "A-5",
        /// `A-6`: `additional-testing-time` in a PNP document.
        AdditionalTestingTime = "A-6",
        /// `A-7`: `alternative-text` in a PNP document.
        AlternativeText = "A-7",
        /// `A-8`: `answer-masking` in a PNP document.
        AnswerMasking = "A-8",
        /// `A-9`: a card for `audio-description`, or the support in a PNP
        /// document.
        AudioDescription = "A-9",
        /// `A-10a`: a card for `braille`, or the support in a PNP document.
        Braille = "A-10a",
        /// `A-10b`: a `braille` support of a PNP document with a
        /// `delivery-mode`, `grade`, `braille-type`, or `math-type`.
        BraillePreferences = "A-10b",
        /// `A-11`: an `environment` of a PNP document whose `breaks` is
        /// true.
        Breaks = "A-11",
        /// `A-12`: `calculator-on-screen` in a PNP document.
        CalculatorOnScreen = "A-12",
        /// `A-13a`: `captions` in a PNP document.
        CaptionsPreference = "A-13a",
        /// `A-13b`: a `track` whose `kind` is `captions`.
        CaptionsTrack = "A-13b",
        /// `A-15`: a card for `glossary-on-screen`, or the support in a PNP
        /// document.
        GlossaryOnScreen = "A-15",
        /// `A-16`: `hazard-avoidance` in a PNP document.
        HazardAvoidance = "A-16",
        /// `A-17`: a card for `high-contrast`, or the support in a PNP
        /// document.
        HighContrast = "A-17",
        /// `A-18`: `homophone-checker-on-screen` in a PNP document.
        HomophoneChecker = "A-18",
        /// `A-19`: `input-requirements` in a PNP document.
        InputRequirements = "A-19",
        /// `A-20`: `invert-display-polarity` in a PNP document.
        InvertDisplayPolarity = "A-20",
        /// `A-21`: `item-translation` in a PNP document.
        ItemTranslation = "A-21",
        /// `A-22`: a card for `keyboard-directions`, or the support in a PNP
        /// document.
        KeyboardDirections = "A-22",
        /// `A-23`: the class `qti-keyword-emphasis`, or `keyword-emphasis`
        /// in a PNP document.
        KeywordEmphasis = "A-23",
        /// `A-24`: a card for `keyword-translation`, or the support in a PNP
        /// document.
        KeywordTranslation = "A-24",
        /// `A-25`: `language-of-interface` in a PNP document.
        LanguageOfInterface = "A-25",
        /// `A-26`: `layout-single-column` in a PNP document.
        LayoutSingleColumn = "A-26",
        /// `A-27`: `line-reader` in a PNP document.
        LineReader = "A-27",
        /// `A-28`: a card for `linguistic-guidance`, or the support in a PNP
        /// document.
        LinguisticGuidance = "A-28",
        /// `A-29`: a card for `long-description`, or the support in a PNP
        /// document.
        LongDescription = "A-29",
        /// `A-30a`: `magnification` in a PNP document.
        Magnification = "A-30a",
        /// `A-30b`: a `zoom-amount` of the `magnification` of a PNP
        /// document.
        MagnificationZoomAmount = "A-30b",
        /// `A-31`: `note-taking-on-screen` in a PNP document.
        NoteTaking = "A-31",
        /// `A-32`: `outliner-on-screen` in a PNP document.
        Outliner = "A-32",
        /// `A-33`: `peer-interaction-on-screen` in a PNP document.
        PeerInteraction = "A-33",
        /// `A-34`: the `prohibit-set` of a PNP document.
        ProhibitSet = "A-34",
        /// `A-36`: a card for `sign-language`, or the support in a PNP
        /// document.
        SignLanguage = "A-36",
        /// `A-37`: a card for `simplified-graphics`, or the support in a PNP
        /// document.
        SimplifiedGraphics = "A-37",
        /// `A-38`: a card for `simplified-language-portions`, or the support
        /// in a PNP document.
        SimplifiedLanguagePortions = "A-38",
        /// `A-39`: `spell-checker-on-screen` in a PNP document.
        SpellChecker = "A-39",
        /// `A-40a`: a `spoken` support of a PNP document whose
        /// `reading-type` is `screen-reader`, its default, or `spoken` named
        /// in an activation set of a PNP document that assigns no `spoken`.
        SpokenScreenReader = "A-40a",
        /// `A-40b`: a `spoken` support of a PNP document whose
        /// `reading-type` is `computer-read-aloud`.
        SpokenComputerReadAloud = "A-40b",
        /// `A-40c`: a `restriction-type` of a `spoken` support.
        SpokenRestriction = "A-40c",
        /// `A-40d`: a `speech-rate`, `pitch`, `volume`, or
        /// `link-indication` of a `spoken` support.
        SpokenPreferences = "A-40d",
        /// `A-40e`: a `typing-echo` of a `spoken` support.
        TypingEcho = "A-40e",
        /// `A-40f`: a `data-qti-suppress-tts` attribute.
        TextToSpeechSuppression = "A-40f",
        /// `A-41`: a card for `tactile`, or the support in a PNP document.
        Tactile = "A-41",
        /// `A-42a`: `text-appearance` in a PNP document.
        TextAppearanceColors = "A-42a",
        /// `A-42b`: a `text-appearance` of a PNP document with a preference
        /// other than `font-color` and `background-color`.
        TextAppearanceOther = "A-42b",
        /// `A-43`: `thesaurus-on-screen` in a PNP document.
        Thesaurus = "A-43",
        /// `A-44`: a card for `transcript`, or the support in a PNP
        /// document.
        Transcript = "A-44",
        /// `A-45`: `visual-organizer-on-screen` in a PNP document.
        VisualOrganizer = "A-45",
        /// `A-46`: the `activate-as-option-set` of a PNP document.
        ActivateAsOption = "A-46",
        /// `A-47`: the `activate-at-initialization-set` of a PNP document.
        ActivateAtInitialization = "A-47",
    }
}

/// Defines [`InteractionKind::feature`] from the table of interactions.
macro_rules! interaction_features {
    (interactions {
        $($kind:ident($interaction:ident) = $element:literal $feature:literal [$($class:ident)*],)+
    }) => {
        impl InteractionKind {
            /// The feature of the QTI 3 Conformance Certification Guide that
            /// an interaction of this kind uses, the `Q-` identifier the guide
            /// gives it.
            ///
            /// ```
            /// use provatia_qti::{Feature, InteractionKind};
            ///
            /// let kind = InteractionKind::from_token("qti-choice-interaction");
            /// assert_eq!(kind.map(InteractionKind::feature), Some(Feature::ChoiceInteraction));
            /// ```
            #[must_use]
            pub fn feature(self) -> Feature {
                match self {
                    $(InteractionKind::$kind => const { Feature::identified($feature) },)+
                }
            }
        }
    };
}

interactions!(interaction_features {});

impl Feature {
    /// The feature whose identifier is `identifier`, which a constant
    /// evaluates when the crate compiles, so an identifier that names no
    /// feature fails the build.
    const fn identified(identifier: &str) -> Feature {
        let wanted = identifier.as_bytes();
        let mut index = 0;
        while index < Feature::ALL.len() {
            let token = Feature::ALL[index].token().as_bytes();
            let mut same = token.len() == wanted.len();
            let mut byte = 0;
            while same && byte < token.len() {
                same = token[byte] == wanted[byte];
                byte += 1;
            }
            if same {
                return Feature::ALL[index];
            }
            index += 1;
        }
        panic!("no feature of the guide has the identifier");
    }
}
