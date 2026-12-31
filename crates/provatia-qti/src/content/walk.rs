//! Walks over content: each part of it met, changed, or removed, in document
//! order.

use crate::content::{Block, BlockStatic, BodyPart, BodyPartMut, Flow, FlowStatic, Inline};
use crate::item::ItemBody;
use crate::stylesheet::Stylesheet;

impl ItemBody {
    /// Calls `visit` with each part of the body, wherever it is, in document
    /// order: a part before the parts inside it, such as an interaction
    /// before its choices and the content of its prompt.
    ///
    /// ```
    /// use provatia_qti::AssessmentItem;
    /// use provatia_qti::content::{BodyPart, HtmlPart};
    ///
    /// let item = AssessmentItem::read(r#"
    ///     <qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    ///         identifier="planets" title="Planets" time-dependent="false">
    ///       <qti-response-declaration identifier="RESPONSE" cardinality="single"
    ///           base-type="identifier"/>
    ///       <qti-response-declaration identifier="MOONS" cardinality="single"
    ///           base-type="integer"/>
    ///       <qti-item-body>
    ///         <qti-choice-interaction response-identifier="RESPONSE">
    ///           <qti-simple-choice identifier="A">
    ///             <img src="mars.png" alt="Mars"/>
    ///           </qti-simple-choice>
    ///         </qti-choice-interaction>
    ///         <p>It has <qti-text-entry-interaction response-identifier="MOONS"/> moons.</p>
    ///       </qti-item-body>
    ///     </qti-assessment-item>"#)?;
    /// let mut met = Vec::new();
    /// item.item_body.as_ref().expect("the item has a body").visit(|node| {
    ///     met.push(match node {
    ///         BodyPart::ChoiceInteraction(interaction) => {
    ///             interaction.response_identifier.to_string()
    ///         }
    ///         BodyPart::TextEntryInteraction(interaction) => {
    ///             interaction.response_identifier.to_string()
    ///         }
    ///         BodyPart::SimpleChoice(simple) => simple.choice.identifier.to_string(),
    ///         BodyPart::Img(img) => img.src.clone(),
    ///         BodyPart::Html(HtmlPart::HtmlText(paragraph)) => {
    ///             format!("a paragraph of {}", paragraph.content.len())
    ///         }
    ///         _ => unreachable!("the body holds no other part"),
    ///     });
    /// });
    /// assert_eq!(met, ["RESPONSE", "A", "mars.png", "a paragraph of 3", "MOONS"]);
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    pub fn visit<'a>(&'a self, mut visit: impl FnMut(BodyPart<'a>)) {
        self.content.walk(&mut visit);
    }

    /// Calls `visit` with each part of the body, to be changed, in the order
    /// of [`ItemBody::visit`].
    pub fn visit_mut(&mut self, mut visit: impl FnMut(BodyPartMut<'_>)) {
        self.content.walk_mut(&mut visit);
    }

    /// Removes each part of the body that `keep` refuses, with the parts
    /// inside it. `keep` is called on each part of a list, in document order,
    /// before it is called on the parts inside those that stay. A part a
    /// field holds where the model requires one, such as the image of a
    /// graphic interaction, is kept. A list the XSD requires to hold one part
    /// or more, such as the choices of a choice interaction or the cells of a
    /// `tr`, keeps its parts when `keep` refuses them all, each pruned inside.
    /// Only the blocks of a gap match and of a hottext interaction, which may
    /// be feedback the candidate may not see, are kept by `keep` alone.
    pub fn retain(&mut self, mut keep: impl FnMut(BodyPart<'_>) -> bool) {
        self.content.prune(&mut keep);
    }

    /// Calls `visit` with each inline node of the body, to be changed or
    /// replaced, in document order, each before the nodes inside what it
    /// becomes: those inside a node replaced are not visited, those inside
    /// its replacement are.
    pub fn visit_inline_mut(&mut self, mut visit: impl FnMut(&mut Inline)) {
        self.content.walk_inline_mut(&mut visit);
    }
}

/// A node of content: it is a part of an item body or not, and holds other
/// nodes. A walk follows from the two, and [`walk_fields!`] and
/// [`walk_variants!`] implement both for a type.
pub(crate) trait Walk {
    /// The part the node is, if it is one.
    fn part(&self) -> Option<BodyPart<'_>> {
        None
    }

    /// The part the node is, if it is one, to be changed.
    fn part_mut(&mut self) -> Option<BodyPartMut<'_>> {
        None
    }

    /// The node as inline content, if it is that.
    fn inline_mut(&mut self) -> Option<&mut Inline> {
        None
    }

    /// Calls `each` with each node directly inside this one, in document
    /// order.
    fn children<'a>(&'a self, _each: &mut dyn FnMut(&'a dyn Walk)) {}

    /// Calls `each` with each node directly inside this one, to be changed,
    /// in document order.
    fn children_mut(&mut self, _each: &mut dyn FnMut(&mut dyn Walk)) {}

    /// Removes each part inside the node that `keep` refuses, with the
    /// parts inside it. A part a field holds where the model requires one,
    /// such as the image of a graphic interaction, is kept, and so is each
    /// part of a list marked `#[non_empty]` when `keep` refuses them all.
    fn prune(&mut self, keep: &mut dyn FnMut(BodyPart<'_>) -> bool) {
        self.children_mut(&mut |child| child.prune(keep));
    }

    /// Whether `keep` accepts the node, or the node that this one wraps; it
    /// refuses only a part.
    fn kept(&self, keep: &mut dyn FnMut(BodyPart<'_>) -> bool) -> bool {
        self.part().is_none_or(keep)
    }

    /// Passes to `visit` the part the node is, then each part inside it, in
    /// document order.
    fn walk<'a>(&'a self, visit: &mut dyn FnMut(BodyPart<'a>)) {
        if let Some(part) = self.part() {
            visit(part);
        }
        self.walk_content(visit);
    }

    /// Passes to `visit` each part inside the node, in document order.
    fn walk_content<'a>(&'a self, visit: &mut dyn FnMut(BodyPart<'a>)) {
        self.children(&mut |child| child.walk(visit));
    }

    /// Passes to `visit`, to be changed, the parts of [`Walk::walk`].
    fn walk_mut(&mut self, visit: &mut dyn FnMut(BodyPartMut<'_>)) {
        if let Some(part) = self.part_mut() {
            visit(part);
        }
        self.children_mut(&mut |child| child.walk_mut(visit));
    }

    /// Passes to `visit`, to be changed or replaced, the node when it is
    /// inline content, then each inline node inside what it has become, in
    /// document order.
    fn walk_inline_mut(&mut self, visit: &mut dyn FnMut(&mut Inline)) {
        if let Some(inline) = self.inline_mut() {
            visit(inline);
        }
        self.children_mut(&mut |child| child.walk_inline_mut(visit));
    }
}

/// Implements [`Walk`] for a struct whose fields named, in order, hold its
/// content. A field marked `#[non_empty]` is a list the XSD requires to
/// hold one part or more, none of which is feedback or a rubric block,
/// pruned by [`prune_non_empty`]. A struct named after `part` is the
/// part that [`Part`](super::part::Part) gives.
macro_rules! walk_fields {
    (part $type:ident $(<$held:ident>)? { $($fields:tt)* }) => {
        $crate::content::walk_fields!(@implement $type $(<$held>)? { $($fields)* } {
            fn part(&self) -> Option<$crate::content::BodyPart<'_>> {
                Some($crate::content::Part::part(self))
            }

            fn part_mut(&mut self) -> Option<$crate::content::BodyPartMut<'_>> {
                Some($crate::content::Part::part_mut(self))
            }
        });
    };
    (@implement $type:ident $(<$held:ident>)? {} { $($as_part:tt)* }) => {
        impl $crate::content::Walk for $type $(<$held>)? {
            $($as_part)*
        }
    };
    (
        @implement $type:ident $(<$held:ident>)?
        { $(
            $(#[$non_empty:ident])? $field:ident
            $(in $body:ident)? $(of $left:ident)? $(= $name:literal)?
        ),+ }
        { $($as_part:tt)* }
    ) => {
        impl $crate::content::Walk for $type $(<$held>)? {
            $($as_part)*

            fn children<'a>(&'a self, each: &mut dyn FnMut(&'a dyn $crate::content::Walk)) {
                $(each(&self.$field);)+
            }

            fn children_mut(&mut self, each: &mut dyn FnMut(&mut dyn $crate::content::Walk)) {
                $(each(&mut self.$field);)+
            }

            fn prune(&mut self, keep: &mut dyn FnMut($crate::content::BodyPart<'_>) -> bool) {
                $($crate::content::prune_field!($($non_empty)? self.$field, keep);)+
            }
        }
    };
    ($type:ident $(<$held:ident>)? { $($fields:tt)* }) => {
        $crate::content::walk_fields!(@implement $type $(<$held>)? { $($fields)* } {});
    };
}

pub(crate) use walk_fields;

/// Prunes a field [`walk_fields!`] names, by [`prune_non_empty`] when
/// the field is marked `#[non_empty]`.
macro_rules! prune_field {
    ($field:expr, $keep:ident) => {
        $crate::content::Walk::prune(&mut $field, $keep)
    };
    (non_empty $field:expr, $keep:ident) => {
        $crate::content::prune_non_empty(&mut $field, $keep)
    };
}

pub(crate) use prune_field;

/// Implements [`Walk`] for an enum whose variants each hold one node. The
/// variants named after `parts` hold a node met as the part of the variant's
/// name, which holds no part; those named after `else` hold no part. The
/// methods after `with` take the place of those [`Walk`] provides.
macro_rules! walk_variants {
    (
        $type:ident $(<$held:ident>)? { $($variant:ident),+ }
        $(parts { $($part:ident),+ })?
        $(else { $($empty:ident),+ })?
        $(with { $($method:item)+ })?
    ) => {
        impl $crate::content::Walk for $type $(<$held>)? {
            $(fn part(&self) -> Option<$crate::content::BodyPart<'_>> {
                match self {
                    $($type::$part(node) => Some($crate::content::BodyPart::$part(node)),)+
                    _ => None,
                }
            }

            fn part_mut(&mut self) -> Option<$crate::content::BodyPartMut<'_>> {
                match self {
                    $($type::$part(node) => Some($crate::content::BodyPartMut::$part(node)),)+
                    _ => None,
                }
            })?

            fn children<'a>(&'a self, each: &mut dyn FnMut(&'a dyn $crate::content::Walk)) {
                match self {
                    $($type::$variant(node) => each(node),)+
                    $($($type::$part(_))|+ => {})?
                    $($($type::$empty(_))|+ => {})?
                }
            }

            fn children_mut(&mut self, each: &mut dyn FnMut(&mut dyn $crate::content::Walk)) {
                match self {
                    $($type::$variant(node) => each(node),)+
                    $($($type::$part(_))|+ => {})?
                    $($($type::$empty(_))|+ => {})?
                }
            }

            fn kept(&self, keep: &mut dyn FnMut($crate::content::BodyPart<'_>) -> bool) -> bool {
                match self {
                    $($type::$variant(node) => node.kept(keep),)+
                    $($($type::$part(node) => keep($crate::content::BodyPart::$part(node)),)+)?
                    $($($type::$empty(_))|+ => true,)?
                }
            }

            $($($method)+)?
        }
    };
}

pub(crate) use walk_variants;

walk_fields!(part Stylesheet {});

impl<T: Walk> Walk for Vec<T> {
    fn children<'a>(&'a self, each: &mut dyn FnMut(&'a dyn Walk)) {
        for item in self {
            each(item);
        }
    }

    fn children_mut(&mut self, each: &mut dyn FnMut(&mut dyn Walk)) {
        for item in self {
            each(item);
        }
    }

    fn prune(&mut self, keep: &mut dyn FnMut(BodyPart<'_>) -> bool) {
        self.retain(|item| item.kept(keep));
        self.children_mut(&mut |item| item.prune(keep));
    }
}

/// Prunes `list`, which the XSD requires to hold one part or more: when
/// `keep` refuses them all it keeps them, and is pruned inside them.
pub(crate) fn prune_non_empty<T: Walk>(
    list: &mut Vec<T>,
    keep: &mut dyn FnMut(BodyPart<'_>) -> bool,
) {
    let kept: Vec<bool> = list.iter().map(|item| item.kept(keep)).collect();
    if kept.contains(&true) {
        let mut kept = kept.into_iter();
        list.retain(|_| kept.next().unwrap_or(true));
    }
    list.children_mut(&mut |item| item.prune(keep));
}

impl<T: Walk, const N: usize> Walk for [T; N] {
    fn children<'a>(&'a self, each: &mut dyn FnMut(&'a dyn Walk)) {
        for item in self {
            each(item);
        }
    }

    fn children_mut(&mut self, each: &mut dyn FnMut(&mut dyn Walk)) {
        for item in self {
            each(item);
        }
    }
}

impl<T: Walk> Walk for Box<T> {
    fn children<'a>(&'a self, each: &mut dyn FnMut(&'a dyn Walk)) {
        each(&**self);
    }

    fn children_mut(&mut self, each: &mut dyn FnMut(&mut dyn Walk)) {
        each(&mut **self);
    }

    fn kept(&self, keep: &mut dyn FnMut(BodyPart<'_>) -> bool) -> bool {
        T::kept(self, keep)
    }
}

impl<T: Walk> Walk for Option<T> {
    fn children<'a>(&'a self, each: &mut dyn FnMut(&'a dyn Walk)) {
        if let Some(item) = self {
            each(item);
        }
    }

    fn children_mut(&mut self, each: &mut dyn FnMut(&mut dyn Walk)) {
        if let Some(item) = self {
            each(item);
        }
    }

    fn prune(&mut self, keep: &mut dyn FnMut(BodyPart<'_>) -> bool) {
        if self.as_ref().is_some_and(|item| !item.kept(keep)) {
            *self = None;
        }
        self.children_mut(&mut |item| item.prune(keep));
    }
}

walk_variants!(Block {
    Static,
    Interaction,
    PositionObjectStage
});

walk_variants!(BlockStatic {
    Html,
    FeedbackBlock,
    TemplateBlock,
    RubricBlock
} parts {
    Math
});

walk_variants!(Inline {
    PrintedVariable,
    Gap,
    Html,
    FeedbackInline,
    TemplateInline,
    Interaction,
    Hottext
} parts {
    Math,
    Ssml
} else {
    Text
} with {
    fn inline_mut(&mut self) -> Option<&mut Inline> {
        Some(self)
    }
});

walk_variants!(Flow { Block, Inline });

walk_variants!(FlowStatic { Block, Inline });

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::{HtmlInline, HtmlPart};
    use crate::item::AssessmentItem;

    /// An item whose prompt holds an image in emphasis in a paragraph, whose
    /// choice holds an image in a `div`, and whose match sets hold one each.
    const NESTED_IMAGES: &str = r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="Planets" time-dependent="false"><qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"/><qti-response-declaration identifier="MATCH" cardinality="single" base-type="directedPair"/><qti-item-body><qti-choice-interaction response-identifier="RESPONSE"><qti-prompt><p>Choose <em><img src="one.png" alt="one"/></em>.</p></qti-prompt><qti-simple-choice identifier="A"><div><img src="mars.png" alt="Mars"/></div></qti-simple-choice></qti-choice-interaction><qti-match-interaction response-identifier="MATCH"><qti-simple-match-set><qti-simple-associable-choice identifier="M" match-max="1"><img src="moon.png" alt="Phobos"/></qti-simple-associable-choice></qti-simple-match-set><qti-simple-match-set><qti-simple-associable-choice identifier="P" match-max="1"><img src="planet.png" alt="Mars"/></qti-simple-associable-choice></qti-simple-match-set></qti-match-interaction></qti-item-body></qti-assessment-item>"#;

    /// An item whose images are in a table cell, a list item, a picture, an
    /// object's fallback content, and a figure.
    const IMAGES_IN_HTML: &str = r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="Planets" time-dependent="false"><qti-item-body><table><tr><td><img src="cell.png" alt="a"/></td></tr></table><ul><li><img src="item.png" alt="b"/></li></ul><p><picture><source srcset="large.png"/><img src="picture.png" alt="c"/></picture><object data="globe.svg" type="image/svg+xml"><img src="fallback.png" alt="d"/></object></p><figure><img src="figure.png" alt="e"/><figcaption>A figure</figcaption></figure></qti-item-body></qti-assessment-item>"#;

    /// The response identifier of each choice interaction, and the source
    /// of each image and stylesheet, of `body`, in the order met; the other
    /// parts of these bodies are left out.
    fn sources(body: &ItemBody) -> Vec<String> {
        let mut met = Vec::new();
        body.visit(|part| {
            met.push(match part {
                BodyPart::ChoiceInteraction(interaction) => {
                    interaction.response_identifier.to_string()
                }
                BodyPart::Img(img) => img.src.clone(),
                BodyPart::Stylesheet(stylesheet) => stylesheet.href.clone(),
                BodyPart::SimpleChoice(_)
                | BodyPart::Prompt(_)
                | BodyPart::MatchInteraction(_)
                | BodyPart::SimpleAssociableChoice(_)
                | BodyPart::Object(_)
                | BodyPart::Source(_)
                | BodyPart::Html(_) => return,
                _ => panic!("the bodies of these tests hold no other part"),
            });
        });
        met
    }

    /// An item with a list the XSD requires to hold one part or more of
    /// each kind: two choices, a table without row groups, a row group, a
    /// row's cells, a picture's sources, a gap match interaction's choices,
    /// and a position object stage's interactions; and a gap match and a
    /// hottext interaction whose only block is feedback.
    const REQUIRED_LISTS: &str = r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="Planets" time-dependent="false"><qti-response-declaration identifier="CHOICE" cardinality="single" base-type="identifier"/><qti-response-declaration identifier="GAP" cardinality="single" base-type="directedPair"/><qti-response-declaration identifier="HOTTEXT" cardinality="single" base-type="identifier"/><qti-response-declaration identifier="POSITION" cardinality="single" base-type="point"/><qti-outcome-declaration identifier="FEEDBACK" cardinality="single" base-type="identifier"/><qti-item-body><qti-choice-interaction response-identifier="CHOICE"><qti-simple-choice identifier="A">Mars</qti-simple-choice><qti-simple-choice identifier="B">Venus</qti-simple-choice></qti-choice-interaction><table><tr><td>Phobos</td></tr></table><table><tbody><tr><td>Deimos</td></tr></tbody></table><p><picture><source srcset="large.png"/><img src="mars.png" alt="Mars"/></picture></p><qti-gap-match-interaction response-identifier="GAP"><qti-gap-text identifier="T" match-max="1">Phobos</qti-gap-text><qti-feedback-block outcome-identifier="FEEDBACK" identifier="F" show-hide="show"><qti-content-body><p>Mars has the moon <qti-gap identifier="G"/>.</p></qti-content-body></qti-feedback-block></qti-gap-match-interaction><qti-hottext-interaction response-identifier="HOTTEXT"><qti-feedback-block outcome-identifier="FEEDBACK" identifier="H" show-hide="show"><qti-content-body><p>The <qti-hottext identifier="R">red</qti-hottext> planet.</p></qti-content-body></qti-feedback-block></qti-hottext-interaction><qti-position-object-stage><img src="mars.png" alt="Mars"/><qti-position-object-interaction response-identifier="POSITION"><img src="phobos.png" alt="Phobos"/></qti-position-object-interaction></qti-position-object-stage></qti-item-body></qti-assessment-item>"#;

    /// qti/item-processing#Pruning every part of a required list
    #[test]
    fn a_list_the_xsd_requires_to_hold_a_part_keeps_its_parts_when_all_are_refused() {
        let mut item = AssessmentItem::read(REQUIRED_LISTS).expect("the item reads");
        let written = item.to_xml();
        item.item_body
            .as_mut()
            .expect("the item has a body")
            .retain(|part| {
                !matches!(
                    part,
                    BodyPart::SimpleChoice(_)
                        | BodyPart::Html(HtmlPart::TableRow(_) | HtmlPart::TableCell(_))
                        | BodyPart::Source(_)
                        | BodyPart::GapText(_)
                        | BodyPart::PositionObjectInteraction(_)
                )
            });
        assert_eq!(item.to_xml(), written);
    }

    /// qti/item-processing#Hidden feedback that is the only block of an interaction
    #[test]
    fn the_only_block_of_an_interaction_is_not_kept_when_it_is_refused() {
        let mut item = AssessmentItem::read(REQUIRED_LISTS).expect("the item reads");
        item.item_body
            .as_mut()
            .expect("the item has a body")
            .retain(|part| !matches!(part, BodyPart::FeedbackBlock(_)));
        let written = item.to_xml();
        assert!(written.contains("qti-gap-text") && written.contains("qti-hottext-interaction"));
        assert!(!written.contains("qti-feedback-block"), "{written}");
    }

    #[test]
    fn a_list_the_xsd_requires_to_hold_a_part_loses_the_parts_refused_when_one_is_kept() {
        let mut item = AssessmentItem::read(REQUIRED_LISTS).expect("the item reads");
        item.item_body
            .as_mut()
            .expect("the item has a body")
            .retain(|part| {
                !matches!(part, BodyPart::SimpleChoice(choice) if choice.choice.identifier.as_str() == "A")
            });
        let written = item.to_xml();
        assert!(!written.contains("Mars</qti-simple-choice>"));
        assert!(written.contains("Venus</qti-simple-choice>"));
    }

    #[test]
    fn an_inline_node_is_met_before_those_inside_it_and_one_replaced_hides_them() {
        let mut item = AssessmentItem::read(r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="Planets" time-dependent="false"><qti-item-body><p><b><i>Mars</i></b><i><b>Venus</b></i></p></qti-item-body></qti-assessment-item>"#)
            .expect("the item reads");
        let mut met = Vec::new();
        let body = item.item_body.as_mut().expect("the item has a body");
        body.visit_inline_mut(|inline| match inline {
            Inline::Html(HtmlInline::B(_)) => {
                met.push("b");
                *inline = Inline::Text("a planet".to_owned());
            }
            Inline::Html(HtmlInline::I(_)) => met.push("i"),
            _ => met.push("text"),
        });
        assert_eq!(met, ["b", "i", "b"]);
        assert!(item.to_xml().contains("<p>a planet<i>a planet</i></p>"));
    }

    #[test]
    fn images_in_the_blocks_and_emphasis_of_prompts_and_choices_are_met() {
        let mut item = AssessmentItem::read(NESTED_IMAGES).expect("the item reads");
        let body = item.item_body.as_mut().expect("the item has a body");
        body.visit_mut(|part| {
            if let BodyPartMut::Img(img) = part {
                img.src.insert_str(0, "images/");
            }
        });
        assert_eq!(
            sources(body),
            [
                "RESPONSE",
                "images/one.png",
                "images/mars.png",
                "images/moon.png",
                "images/planet.png",
            ]
        );
    }

    #[test]
    fn images_inside_tables_lists_pictures_objects_and_figures_are_met() {
        let mut item = AssessmentItem::read(IMAGES_IN_HTML).expect("the item reads");
        let body = item.item_body.as_mut().expect("the item has a body");
        body.visit_mut(|part| {
            if let BodyPartMut::Img(img) = part {
                img.src.insert_str(0, "images/");
            }
        });
        assert_eq!(
            sources(body),
            [
                "images/cell.png",
                "images/item.png",
                "images/picture.png",
                "images/fallback.png",
                "images/figure.png",
            ]
        );
    }
}
