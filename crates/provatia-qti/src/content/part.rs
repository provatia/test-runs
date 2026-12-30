//! The parts of an item body, and of any content: each element of content,
//! from the interactions and their choices, feedback, rubric blocks, template
//! content, and printed variables to the elements of the HTML subset, the
//! MathML and SSML trees, and the inclusions.

use crate::catalog::{Card, CatalogInfo, FileHref};
use crate::content::interaction::InteractionKind;
use crate::content::interactions;
use crate::content::{
    A, AssociableHotspot, AssociateInteraction, Audio, Bdi, Bdo, BlockQuote, ChoiceAttributes,
    ChoiceInteraction, Col, ColGroup, CommonAttributes, CustomInteraction, DescriptionList,
    Details, Div, DrawingInteraction, EmptyElement, EndAttemptInteraction, ExtendedTextInteraction,
    FeedbackBlock, FeedbackInline, Figure, Flow, FlowElement, Gap, GapImg, GapMatchInteraction,
    GapText, GraphicAssociateInteraction, GraphicGapMatchInteraction, GraphicOrderInteraction,
    HotspotChoice, HotspotInteraction, Hottext, HottextInteraction, HtmlText, Img, InlineChoice,
    InlineChoiceInteraction, InteractionModules, Label, List, MatchInteraction, MediaInteraction,
    Object, OrderInteraction, Param, PhrasingElement, Picture, PortableCustomInteraction,
    PositionObjectInteraction, PositionObjectStage, PrintedVariable, Prompt, Q, Rtc, RubricBlock,
    Ruby, SelectPointInteraction, SimpleAssociableChoice, SimpleChoice, SliderInteraction, Source,
    Table, TableCell, TableRow, TableSection, TemplateBlock, TemplateInline, TestRubricBlock,
    TextEntryInteraction, Track, UploadInteraction, Video, Walk,
};
use crate::diagnostics::Location;
use crate::extension::{ExtensionElement, Include};
use crate::simple_types::Identifier;
use crate::stylesheet::Stylesheet;

/// Implements [`Part`] for a type met as the part of its name, or, after
/// `html`, as the part of its name of [`HtmlPart`].
macro_rules! is_part {
    ($type:ident) => {
        impl Part for $type {
            fn part(&self) -> BodyPart<'_> {
                BodyPart::$type(self)
            }

            fn part_mut(&mut self) -> BodyPartMut<'_> {
                BodyPartMut::$type(self)
            }
        }
    };
    (html $type:ident) => {
        impl Part for $type {
            fn part(&self) -> BodyPart<'_> {
                BodyPart::Html(HtmlPart::$type(self))
            }

            fn part_mut(&mut self) -> BodyPartMut<'_> {
                BodyPartMut::Html(HtmlPartMut::$type(self))
            }
        }
    };
}

/// Defines [`BodyPart`] and [`BodyPartMut`], a variant of each for every
/// part, the interactions of the table of [`interactions!`] first, and
/// [`HtmlPart`] and [`HtmlPartMut`] for the elements of the HTML subset that
/// load no resource; [`Part`] for the type of each part that
/// [`walk_fields!`](super::walk_fields) walks; [`BodyPart::visit_content`],
/// which walks the content of such a part; [`BodyPart::interaction`]; and
/// [`BodyPart::attributes`], to be changed [`BodyPartMut::attributes`]. A part
/// of `qti`, `resources`, or `html` carries the common attributes in its field
/// `attributes`, and one of `leaves` holds no part.
macro_rules! body_parts {
    (
        qti { $($(#[$qti_meta:meta])* $qti:ident,)+ }
        qti_plain { $($(#[$plain_meta:meta])* $plain:ident,)+ }
        resources { $($(#[$resource_meta:meta])* $resource:ident,)+ }
        html { $($(#[$html_meta:meta])* $html:ident,)+ }
        html_plain { $($(#[$html_plain_meta:meta])* $html_plain:ident,)+ }
        leaves { $($(#[$leaf_meta:meta])* $leaf:ident($leaf_type:ty),)+ }
        interactions {
            $($kind:ident($interaction:ident) = $element:literal [$($class:ident)*],)+
        }
    ) => {
        /// A part of an item body, or of other content, that
        /// [`ItemBody::visit`](crate::ItemBody::visit) meets.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum BodyPart<'a> {
            $(#[doc = concat!("A `", $element, "`.")] $interaction(&'a $interaction),)+
            $($(#[$qti_meta])* $qti(&'a $qti),)+
            $($(#[$plain_meta])* $plain(&'a $plain),)+
            $($(#[$resource_meta])* $resource(&'a $resource),)+
            /// An element of the HTML subset other than those that load a
            /// resource.
            Html(HtmlPart<'a>),
            /// An `xi:include`, whose fallback holds the content it stands in
            /// for.
            Include(&'a Include<Flow>),
            $($(#[$leaf_meta])* $leaf(&'a $leaf_type),)+
        }

        /// A part of an item body that
        /// [`ItemBody::visit_mut`](crate::ItemBody::visit_mut) meets, to be
        /// changed.
        #[derive(Debug)]
        pub enum BodyPartMut<'a> {
            $(#[doc = concat!("A `", $element, "`.")] $interaction(&'a mut $interaction),)+
            $($(#[$qti_meta])* $qti(&'a mut $qti),)+
            $($(#[$plain_meta])* $plain(&'a mut $plain),)+
            $($(#[$resource_meta])* $resource(&'a mut $resource),)+
            /// An element of the HTML subset other than those that load a
            /// resource.
            Html(HtmlPartMut<'a>),
            /// An `xi:include`, whose fallback holds the content it stands in
            /// for.
            Include(&'a mut Include<Flow>),
            $($(#[$leaf_meta])* $leaf(&'a mut $leaf_type),)+
        }

        /// An element of the HTML subset that
        /// [`ItemBody::visit`](crate::ItemBody::visit) meets, other than
        /// those that load a resource, which are parts of their own.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum HtmlPart<'a> {
            $($(#[$html_meta])* $html(&'a $html),)+
            $($(#[$html_plain_meta])* $html_plain(&'a $html_plain),)+
        }

        /// An element of the HTML subset that
        /// [`ItemBody::visit_mut`](crate::ItemBody::visit_mut) meets, to be
        /// changed.
        #[derive(Debug)]
        pub enum HtmlPartMut<'a> {
            $($(#[$html_meta])* $html(&'a mut $html),)+
            $($(#[$html_plain_meta])* $html_plain(&'a mut $html_plain),)+
        }

        $(is_part!($interaction);)+
        $(is_part!($qti);)+
        $(is_part!($plain);)+
        $(is_part!($resource);)+
        $(is_part!(html $html);)+
        $(is_part!(html $html_plain);)+

        impl<'a> BodyPart<'a> {
            /// Calls `visit` with each part inside this one, wherever it is,
            /// in the order of [`ItemBody::visit`](crate::ItemBody::visit);
            /// the part itself is not met.
            ///
            /// ```
            /// use provatia_qti::AssessmentItem;
            /// use provatia_qti::content::BodyPart;
            ///
            /// let item = AssessmentItem::read(r#"
            ///     <qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
            ///         identifier="moons" title="Moons" time-dependent="false">
            ///       <qti-response-declaration identifier="RESPONSE" cardinality="single"
            ///           base-type="identifier"/>
            ///       <qti-item-body>
            ///         <qti-choice-interaction response-identifier="RESPONSE">
            ///           <qti-simple-choice identifier="P">Phobos</qti-simple-choice>
            ///           <qti-simple-choice identifier="D">Deimos</qti-simple-choice>
            ///         </qti-choice-interaction>
            ///       </qti-item-body>
            ///     </qti-assessment-item>"#)?;
            /// let mut choices = Vec::new();
            /// item.item_body.as_ref().expect("the item has a body").visit(|part| {
            ///     if let BodyPart::ChoiceInteraction(_) = part {
            ///         part.visit_content(&mut |inner| {
            ///             choices.extend(inner.choice().map(|choice| choice.identifier.as_str()));
            ///         });
            ///     }
            /// });
            /// assert_eq!(choices, ["P", "D"]);
            /// # Ok::<(), provatia_qti::DocumentError>(())
            /// ```
            pub fn visit_content(self, visit: &mut impl FnMut(BodyPart<'a>)) {
                match self {
                    $(BodyPart::$interaction(part) => part.walk_content(visit),)+
                    $(BodyPart::$qti(part) => part.walk_content(visit),)+
                    $(BodyPart::$plain(part) => part.walk_content(visit),)+
                    $(BodyPart::$resource(part) => part.walk_content(visit),)+
                    BodyPart::Html(html) => match html {
                        $(HtmlPart::$html(part) => part.walk_content(visit),)+
                        $(HtmlPart::$html_plain(part) => part.walk_content(visit),)+
                    },
                    BodyPart::Include(include) => include.walk_content(visit),
                    $(BodyPart::$leaf(_) => {})+
                }
            }

            /// The kind of interaction the part is, or `None` for a part
            /// that is no interaction.
            #[must_use]
            pub fn interaction_kind(self) -> Option<InteractionKind> {
                self.interaction().map(|interaction| interaction.kind)
            }

            /// The interaction the part is, or `None` for a part that is no
            /// interaction.
            pub(crate) fn interaction(self) -> Option<Interaction<'a>> {
                match self {
                    $(BodyPart::$interaction(part) => Some(Interaction {
                        kind: InteractionKind::$kind,
                        response: &part.response_identifier,
                        location: part.location,
                    }),)+
                    $(BodyPart::$qti(_))|+
                    | $(BodyPart::$plain(_))|+
                    | $(BodyPart::$resource(_))|+
                    | BodyPart::Html(_)
                    | BodyPart::Include(_)
                    | $(BodyPart::$leaf(_))|+ => None,
                }
            }

            /// The common attributes of the part, or `None` for a part that
            /// carries none.
            pub(crate) fn attributes(self) -> Option<&'a CommonAttributes> {
                match self {
                    $(BodyPart::$interaction(part) => Some(&part.attributes),)+
                    $(BodyPart::$qti(part) => Some(&part.attributes),)+
                    $(BodyPart::$resource(part) => Some(&part.attributes),)+
                    BodyPart::Html(html) => match html {
                        $(HtmlPart::$html(part) => Some(&part.attributes),)+
                        $(HtmlPart::$html_plain(_))|+ => None,
                    },
                    $(BodyPart::$plain(_))|+
                    | BodyPart::Include(_)
                    | $(BodyPart::$leaf(_))|+ => None,
                }
            }
        }

        impl<'a> BodyPartMut<'a> {
            /// The common attributes of the part, to be changed, or `None`
            /// for a part that carries none.
            pub(crate) fn attributes(self) -> Option<&'a mut CommonAttributes> {
                match self {
                    $(BodyPartMut::$interaction(part) => Some(&mut part.attributes),)+
                    $(BodyPartMut::$qti(part) => Some(&mut part.attributes),)+
                    $(BodyPartMut::$resource(part) => Some(&mut part.attributes),)+
                    BodyPartMut::Html(html) => match html {
                        $(HtmlPartMut::$html(part) => Some(&mut part.attributes),)+
                        $(HtmlPartMut::$html_plain(_))|+ => None,
                    },
                    $(BodyPartMut::$plain(_))|+
                    | BodyPartMut::Include(_)
                    | $(BodyPartMut::$leaf(_))|+ => None,
                }
            }
        }
    };
}

interactions!(body_parts {
    qti {
        /// An associable hotspot of a graphic associate or graphic gap match
        /// interaction.
        AssociableHotspot,
        /// A gap of a gap match interaction.
        Gap,
        /// A gap image of a gap match or graphic gap match interaction.
        GapImg,
        /// A gap text of a gap match or graphic gap match interaction.
        GapText,
        /// A hotspot choice of a hotspot or graphic order interaction.
        HotspotChoice,
        /// A hottext of a hottext interaction.
        Hottext,
        /// An inline choice of an inline choice interaction.
        InlineChoice,
        /// A simple associable choice of an associate or match interaction.
        SimpleAssociableChoice,
        /// A simple choice of a choice or order interaction.
        SimpleChoice,
        /// The `qti-prompt` of an interaction.
        Prompt,
        /// The `qti-label` of an inline choice interaction.
        Label,
        /// A block of content shown when an outcome variable matches its
        /// identifier.
        FeedbackBlock,
        /// Content within a line, shown when an outcome variable matches its
        /// identifier.
        FeedbackInline,
        /// Content of an item body shown to the views it names.
        RubricBlock,
        /// Content of a test, a test part, or a section shown to the views it
        /// names.
        TestRubricBlock,
        /// A block of content shown when a template variable matches its
        /// identifier.
        TemplateBlock,
        /// Content within a line, shown when a template variable matches its
        /// identifier.
        TemplateInline,
    }
    qti_plain {
        /// The value of a variable, presented in the content.
        PrintedVariable,
        /// The `qti-interaction-modules` of a portable custom interaction.
        InteractionModules,
        /// A `qti-catalog-info`, which holds the catalogs of a document or a
        /// block of it.
        CatalogInfo,
        /// A `qti-card` of a catalog.
        Card,
        /// A `qti-file-href` of a catalog card.
        FileHref,
        /// The stage of position object interactions: the image on which
        /// they place their objects.
        PositionObjectStage,
        /// An element kept as written, of a custom interaction, of an
        /// inclusion, or inside another.
        ExtensionElement,
    }
    resources {
        /// An `audio`, which loads its `src`.
        Audio,
        /// An `object`, which loads its `data`.
        Object,
        /// A `video`, which loads its `src` and its `poster`.
        Video,
        /// A `source` of a picture, an audio, or a video.
        Source,
        /// A `track` of an audio or a video.
        Track,
        /// An `img`, which loads its `src`.
        Img,
    }
    html {
        /// A `picture`.
        Picture,
        /// An `a`.
        A,
        /// A `q`.
        Q,
        /// A `bdo`.
        Bdo,
        /// A `bdi`.
        Bdi,
        /// A `ruby`.
        Ruby,
        /// An `rtc`.
        Rtc,
        /// An `rb`, an `rp`, an `rt`, or a `summary`.
        PhrasingElement,
        /// An element whose content is text and inline elements, such as a
        /// `p`, a `span`, or an `h1`.
        HtmlText,
        /// An element whose content is blocks and inline content, such as a
        /// `section`, a `label`, an `li`, or a `caption`.
        FlowElement,
        /// A `div`.
        Div,
        /// A `figure`.
        Figure,
        /// A `blockquote`.
        BlockQuote,
        /// A `details`.
        Details,
        /// An `ol` or a `ul`.
        List,
        /// A `dl`.
        DescriptionList,
        /// A `br` or an `hr`.
        EmptyElement,
        /// A `table`.
        Table,
        /// A `thead`, a `tbody`, or a `tfoot`.
        TableSection,
        /// A `tr`.
        TableRow,
        /// A `td` or a `th`.
        TableCell,
        /// A `colgroup`.
        ColGroup,
        /// A `col`.
        Col,
    }
    html_plain {
        /// A `param` of an `object`.
        Param,
    }
    leaves {
        /// A stylesheet of a block of content, such as feedback.
        Stylesheet(Stylesheet),
        /// A `math` element of MathML, kept as written.
        Math(ExtensionElement),
        /// An element of SSML, kept as written.
        Ssml(ExtensionElement),
    }
});

impl<'a> BodyPart<'a> {
    /// The response variable the part is bound to, when it is an
    /// interaction.
    #[must_use]
    pub fn response_identifier(self) -> Option<&'a Identifier> {
        self.interaction().map(|interaction| interaction.response)
    }

    /// The attributes of the part as a choice of an interaction, when it is
    /// one: a simple, simple associable, or inline choice, a hotspot or an
    /// associable hotspot, a hottext, a gap, a gap text, or a gap image.
    /// The example of [`BodyPart::visit_content`] reads them.
    #[must_use]
    pub fn choice(self) -> Option<&'a ChoiceAttributes> {
        Some(match self {
            BodyPart::SimpleChoice(choice) => &choice.choice,
            BodyPart::SimpleAssociableChoice(choice) => &choice.choice,
            BodyPart::InlineChoice(choice) => &choice.choice,
            BodyPart::HotspotChoice(choice) => &choice.choice,
            BodyPart::AssociableHotspot(choice) => &choice.choice,
            BodyPart::Hottext(choice) => &choice.choice,
            BodyPart::Gap(choice) => &choice.choice,
            BodyPart::GapText(choice) => &choice.choice,
            BodyPart::GapImg(choice) => &choice.choice,
            _ => return None,
        })
    }
}

/// A type of which each value is a [`BodyPart`].
pub(crate) trait Part {
    fn part(&self) -> BodyPart<'_>;

    fn part_mut(&mut self) -> BodyPartMut<'_>;
}

/// An interaction met as a part of an item body: its kind, the response
/// variable it is bound to, and where it was read from.
#[derive(Clone, Copy)]
pub(crate) struct Interaction<'a> {
    pub(crate) kind: InteractionKind,
    pub(crate) response: &'a Identifier,
    pub(crate) location: Location,
}

impl Part for Stylesheet {
    fn part(&self) -> BodyPart<'_> {
        BodyPart::Stylesheet(self)
    }

    fn part_mut(&mut self) -> BodyPartMut<'_> {
        BodyPartMut::Stylesheet(self)
    }
}

impl Part for Include<Flow> {
    fn part(&self) -> BodyPart<'_> {
        BodyPart::Include(self)
    }

    fn part_mut(&mut self) -> BodyPartMut<'_> {
        BodyPartMut::Include(self)
    }
}
