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
mod pairs;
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
pub(crate) use pairs::{Pairs, unlimited};
pub use portable_custom::{
    ContextVariable, InteractionMarkup, InteractionModule, InteractionModules,
    PortableCustomInteraction, Template, TemplateVariable,
};
pub use position_object::{PositionObjectInteraction, PositionObjectStage};
pub use slider::SliderInteraction;
pub use text_entry::{ExtendedTextInteraction, TextEntryInteraction, TextFormat};
pub use upload::UploadInteraction;

use crate::content::walk::walk_variants;
use crate::content::{CommonAttributes, FlowStatic, Recognized, ShowHide};
use crate::element::read::{self, Reporter};
use crate::element::write::{WriteXml, Writer};
use crate::element::{ElementType, attribute_group, element};
use crate::simple_types::{Identifier, Identifiers, Lexical};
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

attribute_group!(ChoiceAttributes [identifier, template_identifier, show_hide]);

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

attribute_group!(AssociableAttributes [match_group, match_max, match_min]);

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

/// Defines [`InteractionKind`] from the table of interactions.
macro_rules! interaction_kinds {
    (interactions {
        $($kind:ident($interaction:ident) = $element:literal $feature:literal [$($class:ident)*],)+
    }) => {
        crate::enumeration! {
            /// A kind of interaction, whose token is the name of its element.
            pub InteractionKind {
                $(#[doc = concat!("`", $element, "`.")] $kind = $element,)+
            }
        }
    };
}

interactions!(interaction_kinds {});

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

/// A `qti-prompt`: the question or instruction of an interaction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prompt {
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// The blocks and inline content, in document order.
    pub content: Vec<FlowStatic>,
}

element!(part Prompt = "qti-prompt" [..attributes] mixed { content in PROMPT });
