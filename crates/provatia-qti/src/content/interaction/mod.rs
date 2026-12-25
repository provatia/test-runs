//! Interactions: the parts of an item a candidate responds through, each
//! bound to a response variable by its `response-identifier`, and the
//! choices they offer.
//!
//! A maximum of choices, associations, or plays has an accessor that applies
//! the default of the QTI 3.0.1 XSD, which differs between interactions, or
//! no limit where the XSD gives none. A minimum is kept only as written:
//! absent, it is all the choices in an order or graphic order interaction,
//! and 0 in any other.

mod associate;
mod choice;
mod custom;
mod drawing;
mod end_attempt;
mod gap_match;
mod graphic;
mod hottext;
mod inline_choice;
mod media;
mod portable_custom;
mod position_object;
mod slider;
mod text_entry;
mod upload;

pub use associate::{
    AssociateInteraction, MatchInteraction, SimpleAssociableChoice, SimpleMatchSet,
};
pub use choice::{ChoiceInteraction, OrderInteraction, SimpleChoice};
pub use custom::CustomInteraction;
pub use drawing::DrawingInteraction;
pub use end_attempt::EndAttemptInteraction;
pub use gap_match::{Gap, GapChoice, GapImg, GapMatchInteraction, GapText};
pub use graphic::{
    AssociableHotspot, Graphic, GraphicAssociateInteraction, GraphicGapMatchInteraction,
    GraphicOrderInteraction, HotspotChoice, HotspotInteraction, SelectPointInteraction,
};
pub use hottext::{Hottext, HottextInteraction};
pub use inline_choice::{InlineChoice, InlineChoiceInteraction, Label};
pub use media::{Media, MediaInteraction};
pub use portable_custom::{
    ContextVariable, InteractionMarkup, InteractionModule, InteractionModules,
    PortableCustomInteraction, Template, TemplateVariable,
};
pub use position_object::{PositionObjectInteraction, PositionObjectStage};
pub use slider::SliderInteraction;
pub use text_entry::{ExtendedTextInteraction, TextEntryInteraction, TextFormat};
pub use upload::UploadInteraction;

use crate::content::walk::{walk_fields, walk_variants};
use crate::content::{
    self, BlockStatic, CommonAttributes, ContentModel, FlowStatic, Recognized, ShowHide,
};
use crate::read::{self, Attributes, Children, Read, Reporter};
use crate::simple_types::{Identifier, Identifiers, Lexical};
use crate::write::{WriteXml, Writer, WrittenAttributes};
use crate::xml::Element;

/// The attributes every choice of an interaction has, from a simple choice
/// to a hotspot: the binding repeats them in the type of each.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChoiceAttributes {
    /// The value the choice contributes to the response.
    pub identifier: Identifier,
    /// The template variable that shows or hides the choice.
    pub template_identifier: Option<Identifier>,
    /// Whether a match with the template variable shows or hides the choice;
    /// absent means shows.
    pub show_hide: Option<ShowHide>,
}

impl ChoiceAttributes {
    /// Reads the attributes of a choice from `attributes`.
    fn read(reporter: &mut Reporter, attributes: &mut Attributes<'_>) -> Read<Self> {
        let identifier = attributes.required(reporter, "identifier");
        let template_identifier = attributes.optional(reporter, "template-identifier");
        let show_hide = attributes.optional(reporter, "show-hide");
        Ok(Self {
            identifier: identifier?,
            template_identifier: template_identifier?,
            show_hide: show_hide?,
        })
    }

    /// The attributes of a choice as written, which open its element's.
    fn written(&self) -> WrittenAttributes<'_> {
        WrittenAttributes::new()
            .with("identifier", &self.identifier)
            .with_optional("template-identifier", self.template_identifier.as_ref())
            .with_optional("show-hide", self.show_hide)
    }
}

/// The attributes of a choice the candidate associates with others a
/// bounded number of times: a simple associable choice, a gap text, a gap
/// image, or an associable hotspot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssociableAttributes {
    /// The choices it may be associated with; absent means any.
    pub match_group: Option<Identifiers>,
    /// The number of associations it may be in, 0 meaning no limit.
    pub match_max: Lexical<u64>,
    /// The number of associations it must be in for a valid response;
    /// absent means 0.
    pub match_min: Option<Lexical<u64>>,
}

impl AssociableAttributes {
    /// Reads the attributes of an associable choice from `attributes`.
    fn read(reporter: &mut Reporter, attributes: &mut Attributes<'_>) -> Read<Self> {
        let match_group = attributes.optional(reporter, "match-group");
        let match_max = attributes.required(reporter, "match-max");
        let match_min = attributes.optional(reporter, "match-min");
        Ok(Self {
            match_group: match_group?,
            match_max: match_max?,
            match_min: match_min?,
        })
    }

    /// `attributes`, followed by those of an associable choice as written.
    fn written<'a>(&'a self, attributes: WrittenAttributes<'a>) -> WrittenAttributes<'a> {
        attributes
            .with_optional("match-group", self.match_group.as_ref())
            .with("match-max", &self.match_max)
            .with_optional("match-min", self.match_min.as_ref())
    }
}

/// Expands the macro `$callback` with the tokens `$passed`, followed by the
/// table of every interaction, in the order of its element's name: its kind,
/// its type, its element, the identifier the QTI 3 Conformance Certification
/// Guide gives its feature, and the classes of content it belongs to. The
/// position object interaction belongs to neither class: only a position
/// object stage holds it.
macro_rules! interactions {
    ($callback:ident { $($passed:tt)* }) => {
        $callback! {
            $($passed)*
            interactions {
                Associate(AssociateInteraction) = "qti-associate-interaction" "Q-1" [block],
                Choice(ChoiceInteraction) = "qti-choice-interaction" "Q-2" [block],
                Custom(CustomInteraction) = "qti-custom-interaction" "Q-31" [block inline],
                Drawing(DrawingInteraction) = "qti-drawing-interaction" "Q-3" [block],
                EndAttempt(EndAttemptInteraction) = "qti-end-attempt-interaction" "Q-4" [inline],
                ExtendedText(ExtendedTextInteraction) =
                    "qti-extended-text-interaction" "Q-5" [block],
                GapMatch(GapMatchInteraction) = "qti-gap-match-interaction" "Q-6" [block],
                GraphicAssociate(GraphicAssociateInteraction) =
                    "qti-graphic-associate-interaction" "Q-7" [block],
                GraphicGapMatch(GraphicGapMatchInteraction) =
                    "qti-graphic-gap-match-interaction" "Q-8" [block],
                GraphicOrder(GraphicOrderInteraction) =
                    "qti-graphic-order-interaction" "Q-9" [block],
                Hotspot(HotspotInteraction) = "qti-hotspot-interaction" "Q-10" [block],
                Hottext(HottextInteraction) = "qti-hottext-interaction" "Q-11" [block],
                InlineChoice(InlineChoiceInteraction) =
                    "qti-inline-choice-interaction" "Q-12" [inline],
                Match(MatchInteraction) = "qti-match-interaction" "Q-13" [block],
                Media(MediaInteraction) = "qti-media-interaction" "Q-14" [block],
                Order(OrderInteraction) = "qti-order-interaction" "Q-15" [block],
                PortableCustom(PortableCustomInteraction) =
                    "qti-portable-custom-interaction" "Q-16" [block],
                PositionObject(PositionObjectInteraction) =
                    "qti-position-object-interaction" "Q-17" [],
                SelectPoint(SelectPointInteraction) = "qti-select-point-interaction" "Q-18" [block],
                Slider(SliderInteraction) = "qti-slider-interaction" "Q-19" [block],
                TextEntry(TextEntryInteraction) = "qti-text-entry-interaction" "Q-20" [inline],
                Upload(UploadInteraction) = "qti-upload-interaction" "Q-21" [block],
            }
        }
    };
}

pub(crate) use interactions;

/// Defines [`BlockInteraction`] and [`InlineInteraction`] from the table of
/// [`interactions!`], sorting its entries into the two classes.
macro_rules! interaction_classes {
    (interactions {
        $($kind:ident($type:ident) = $element:literal $feature:literal [$($class:ident)*],)+
    }) => {
        interaction_classes!(@sort [] [] $($kind $type $element [$($class)*])+);
    };
    (@sort [$($block:tt)*] [$($inline:tt)*]
        $kind:ident $type:ident $element:literal [block] $($rest:tt)*) => {
        interaction_classes!(@sort [$($block)* ($kind $type $element)] [$($inline)*] $($rest)*);
    };
    (@sort [$($block:tt)*] [$($inline:tt)*]
        $kind:ident $type:ident $element:literal [inline] $($rest:tt)*) => {
        interaction_classes!(@sort [$($block)*] [$($inline)* ($kind $type $element)] $($rest)*);
    };
    (@sort [$($block:tt)*] [$($inline:tt)*]
        $kind:ident $type:ident $element:literal [block inline] $($rest:tt)*) => {
        interaction_classes!(
            @sort [$($block)* ($kind $type $element)] [$($inline)* ($kind $type $element)]
            $($rest)*
        );
    };
    (@sort [$($block:tt)*] [$($inline:tt)*]
        $kind:ident $type:ident $element:literal [] $($rest:tt)*) => {
        interaction_classes!(@sort [$($block)*] [$($inline)*] $($rest)*);
    };
    (@sort [$($block:tt)*] [$($inline:tt)*]) => {
        interaction_classes! {
            @class
            /// An interaction that occupies a block of its own: the QTI class
            /// `blockInteraction`.
            BlockInteraction $($block)*
        }
        interaction_classes! {
            @class
            /// An interaction that flows within a line: the QTI class
            /// `inlineInteraction`.
            InlineInteraction $($inline)*
        }
    };
    (@class $(#[$meta:meta])* $name:ident $(($kind:ident $type:ident $element:literal))+) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub enum $name {
            $(#[doc = concat!("`", $element, "`.")] $kind(Box<$type>),)+
        }

        impl $name {
            pub(super) fn recognize(
                reporter: &mut Reporter,
                element: &Element,
            ) -> Recognized<Self> {
                Recognized::Read(match read::qti_local(&element.name) {
                    $(Some($element) => $type::read(reporter, element).map(|interaction| {
                        $name::$kind(Box::new(interaction))
                    }),)+
                    _ => return Recognized::Other,
                })
            }
        }

        impl WriteXml for $name {
            fn write(&self, writer: &mut Writer) {
                match self {
                    $($name::$kind(interaction) => interaction.write(writer),)+
                }
            }
        }

        walk_variants!($name { $($kind),+ });
    };
}

interactions!(interaction_classes {});

/// Defines an enum of HTML elements, one of which a content model requires
/// next, a variant for each, holding the model of the element's type in the
/// XSD, with the reading of the element, its writing, and the walk over it.
/// `$needs` names the elements in the message on their absence. The
/// interactions of this module expand it in their own files, so it names
/// each item by its `$crate` path.
macro_rules! html_alternatives {
    (
        $(#[$meta:meta])*
        $kind:ident needs $needs:literal {
            $($variant:ident($type:ident) = $name:literal,)+
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub enum $kind {
            $(#[doc = concat!("`", $name, "`.")] $variant(Box<$type>),)+
        }

        impl $kind {
            /// Reads the element `children` must hold next, within `parent`.
            pub(super) fn read(
                reporter: &mut $crate::read::Reporter,
                children: &mut $crate::read::Children<'_>,
                parent: &$crate::xml::Element,
            ) -> $crate::read::Read<Self> {
                type ReadVariant =
                    fn(&mut $crate::read::Reporter, &$crate::xml::Element) -> $crate::read::Read<$kind>;
                let next = children.next_with(|name| -> Option<ReadVariant> {
                    match $crate::read::qti_local(name)? {
                        $($name => Some(|reporter, element| {
                            <$type as $crate::content::html::HtmlElement>::read(reporter, element)
                                .map(|read| $kind::$variant(Box::new(read)))
                        }),)+
                        _ => None,
                    }
                });
                match next {
                    Some((element, read)) => read(reporter, element),
                    None => reporter.reject(
                        parent.position,
                        format!("{} needs {}", parent.qualified, $needs),
                    ),
                }
            }
        }

        impl $crate::write::WriteXml for $kind {
            fn write(&self, writer: &mut $crate::write::Writer) {
                match self {
                    $($kind::$variant(element) => {
                        <$type as $crate::content::html::HtmlElement>::write(element, writer, $name);
                    })+
                }
            }
        }

        $crate::content::walk::walk_variants!($kind { $($variant),+ });
    };
}

use html_alternatives;

/// A `qti-prompt`: the question or instruction of an interaction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prompt {
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// The blocks and inline content, in document order.
    pub content: Vec<FlowStatic>,
}

impl Prompt {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let attributes = CommonAttributes::read(reporter, Attributes::new(element));
        let content = content::read_mixed(reporter, element, ContentModel::PROMPT);
        Ok(Self {
            attributes: attributes?,
            content: content?,
        })
    }
}

impl WriteXml for Prompt {
    fn write(&self, writer: &mut Writer) {
        content::write_mixed(
            writer,
            "qti-prompt",
            WrittenAttributes::new(),
            &self.attributes,
            &self.content,
        );
    }
}

walk_fields!(part Prompt { content });

/// Reads the children left in `children`, which the content model of
/// `parent` admits only as one or more blocks other than interactions.
fn read_block_statics(
    reporter: &mut Reporter,
    children: Children<'_>,
    parent: &Element,
) -> Read<Vec<BlockStatic>> {
    let blocks = content::read_remaining(reporter, children, parent, ContentModel::BLOCK_STATIC)?;
    if blocks.is_empty() {
        return reporter.reject(
            parent.position,
            format!("{} needs at least one block of content", parent.qualified),
        );
    }
    Ok(blocks)
}
