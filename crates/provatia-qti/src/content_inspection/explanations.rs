//! An item as one version of it asked, explained by the version that scores
//! the answer.

use std::collections::HashSet;

use super::asset_references::{AssetHref, rewrite_part};
use super::view::is_catalog_reference;
use crate::content::{Block, BodyPart, BodyPartMut, Walk};
use crate::item::AssessmentItem;
use crate::simple_types::{Identifier, View};

/// What begins the identifiers of the catalogs of the version that scores,
/// beside which stand those of the version that asked.
const SCORED: &str = "scored-";

impl AssessmentItem {
    /// The item as this version asked it, explained by `scored`, the version
    /// that scores the answer, where one role is shown both in one way.
    ///
    /// Of `scored` it has the feedback; the rubric blocks that no candidate
    /// sees; and the declarations and the processing. All else is of this
    /// version. Feedback with an interaction that asks is a part of the
    /// question. Each version's asset references become what `asked_href` and
    /// `scored_href` return for them, as
    /// [`AssessmentItem::rewrite_asset_references`] says.
    ///
    /// Where both ask the same, but for what the files hold that they name,
    /// what explains stands where `scored` has it. Where they do not, each
    /// block directly in the body of `scored` stands after the answer that it
    /// follows there, or first where it follows none, and any other is left
    /// out with the inline feedback: nothing says where it belongs.
    #[must_use]
    pub fn explained_by(
        mut self,
        mut scored: AssessmentItem,
        mut asked_href: impl FnMut(AssetHref<'_>) -> String,
        mut scored_href: impl FnMut(AssetHref<'_>) -> String,
    ) -> AssessmentItem {
        self.retain(|part| !explains(part), |_| false);
        let asks_alike = self.asks_as(&scored);
        let mut asked = HashSet::new();
        self.rewrite_asset_references(|reference| {
            asked.insert(reference.href.to_owned());
            asked_href(reference)
        });
        if asks_alike {
            let mut rewrite = |reference: AssetHref<'_>, explains: bool| {
                if !explains && asked.contains(reference.href) {
                    asked_href(reference)
                } else {
                    scored_href(reference)
                }
            };
            rewrite_by_use(&mut scored.item_body, false, &mut rewrite);
            rewrite_by_use(&mut scored.catalog_info, false, &mut rewrite);
            rewrite_by_use(&mut scored.modal_feedbacks, true, &mut rewrite);
            scored.stimulus_refs = self.stimulus_refs;
            scored.stylesheets = self.stylesheets;
            scored.companion_materials_info = self.companion_materials_info;
            return scored;
        }
        scored.rewrite_asset_references(scored_href);
        let places = scored.keep_explanations();
        scored.walk_mut(&mut set_catalogs_apart);
        let explanations = scored.item_body.map(|body| body.content);
        if let Some(body) = &mut self.item_body {
            for (after, block) in places.into_iter().zip(explanations.into_iter().flatten()) {
                let place = place_of_next(&body.content, after.as_ref());
                body.content.insert(place, block);
            }
        }
        match (&mut self.catalog_info, scored.catalog_info) {
            (Some(asked), Some(scored)) => asked.catalogs.extend(scored.catalogs),
            (asked @ None, scored) => *asked = scored,
            (Some(_), None) => {}
        }
        self.modal_feedbacks = scored.modal_feedbacks;
        self.response_declarations = scored.response_declarations;
        self.outcome_declarations = scored.outcome_declarations;
        self.template_declarations = scored.template_declarations;
        self.context_declarations = scored.context_declarations;
        self.template_processing = scored.template_processing;
        self.response_processing = scored.response_processing;
        self
    }

    /// Whether a candidate is asked by this item, without what explains, as by
    /// `other`.
    fn asks_as(&self, other: &AssessmentItem) -> bool {
        let mut other = other.clone();
        other.retain(|part| !explains(part), |_| false);
        let asked = |item: &AssessmentItem| item.candidate_view_with_feedback().to_xml();
        asked(self) == asked(&other)
    }

    /// Leaves of the content what explains and stands directly in the body, and
    /// the modal feedback, with the catalogs that they refer to: returns the
    /// response asked for before each block left, or `None` before the first.
    fn keep_explanations(&mut self) -> Vec<Option<Identifier>> {
        let mut places = Vec::new();
        if let Some(body) = &mut self.item_body {
            let mut asked = None;
            body.data_catalog_idref = None;
            body.content.retain(|block| {
                let is_explaining = is_explanation(block);
                if is_explaining {
                    places.push(asked.clone());
                } else {
                    asked = responses_of(block).pop().cloned().or(asked.take());
                }
                is_explaining
            });
        }
        self.retain(|_| true, |_| true);
        places
    }
}

/// Whether `part` explains the scoring of an item, and is no part of what the
/// item asks.
pub(super) fn explains(part: BodyPart<'_>) -> bool {
    let explains = match part {
        BodyPart::FeedbackBlock(_) | BodyPart::FeedbackInline(_) => true,
        BodyPart::RubricBlock(block) => !block.view.0.contains(&View::Candidate),
        _ => false,
    };
    let mut asks = false;
    if explains {
        part.visit_content(&mut |inner| asks |= inner.response_asked_for().is_some());
    }
    explains && !asks
}

/// Whether `block` as a whole [`explains`].
fn is_explanation(block: &Block) -> bool {
    !block.kept(&mut |part| !explains(part))
}

/// The responses that `block` asks for, in document order.
fn responses_of(block: &Block) -> Vec<&Identifier> {
    let mut responses = Vec::new();
    block.walk(&mut |part| responses.extend(part.response_asked_for()));
    responses
}

/// The place in `body` after the block that asks for `after`, or the first
/// where there is none, and after what explains there already.
fn place_of_next(body: &[Block], after: Option<&Identifier>) -> usize {
    let asks =
        |block: &Block| after.is_some_and(|response| responses_of(block).contains(&response));
    let behind = body.iter().position(asks).map_or(0, |asking| asking + 1);
    let explaining = body
        .iter()
        .skip(behind)
        .take_while(|block| is_explanation(block));
    behind + explaining.count()
}

/// Rewrites each asset reference in `node` to what `rewrite` returns for it
/// and for whether it stands in what explains, as all of `node` does where
/// `is_explaining` holds.
fn rewrite_by_use(
    node: &mut dyn Walk,
    is_explaining: bool,
    rewrite: &mut dyn FnMut(AssetHref<'_>, bool) -> String,
) {
    let is_explaining = is_explaining || node.part().is_some_and(explains);
    if let Some(part) = node.part_mut() {
        rewrite_part(part, &mut |reference: AssetHref<'_>| {
            rewrite(reference, is_explaining)
        });
    }
    node.children_mut(&mut |child| rewrite_by_use(child, is_explaining, rewrite));
}

/// Puts [`SCORED`] before the identifier of each catalog that `part` holds
/// itself, and of the one that it refers to.
fn set_catalogs_apart(part: BodyPartMut<'_>) {
    let set_apart = |id: &mut Identifier| {
        if let Ok(apart) = format!("{SCORED}{id}").parse() {
            *id = apart;
        }
    };
    match part {
        BodyPartMut::CatalogInfo(info) => {
            info.catalogs
                .iter_mut()
                .for_each(|catalog| set_apart(&mut catalog.id));
        }
        BodyPartMut::Math(tree) | BodyPartMut::Ssml(tree) => tree.walk_mut(&mut set_catalogs_apart),
        BodyPartMut::ExtensionElement(element) => {
            for attribute in &mut element.attributes {
                if is_catalog_reference(attribute)
                    && let Ok(mut id) = Identifier::from_xml(&attribute.value)
                {
                    set_apart(&mut id);
                    attribute.value = id.to_string();
                }
            }
        }
        part => {
            let attributes = part.attributes();
            if let Some(id) = attributes.and_then(|held| held.data_catalog_idref.as_mut()) {
                set_apart(id);
            }
        }
    }
}
