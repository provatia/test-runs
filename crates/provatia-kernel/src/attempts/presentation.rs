//! What a candidate is shown with an item besides its markup: the shared
//! stimuli it presents, in the versions its test version pins, read with
//! their parts; the rubric blocks shown to candidates that apply at its
//! position; and the test feedback visible. Each has its asset references
//! replaced by asset URLs, and each document a candidate is shown, the item
//! included, is shown without its catalogs: the catalog cards an attempt's
//! PNP document selects reach the candidate apart from them.

use provatia_qti::content::TestRubricBlock;
use provatia_qti::pnp::PnpDocument;
use provatia_qti::{
    AssessmentItem, AssessmentStimulus, AssetHref, AssetKind, Identifier, TestFeedback,
};
use provatia_qti_package::{MANIFEST, resolve_href};
use provatia_qti_runtime::TestSession;
use serde::Serialize;
use utoipa::ToSchema;

use crate::api::problem::ApiError;
use crate::asset_urls;
use crate::content::cache::ContentCache;
use crate::content::cached_test::{CachedItem, CachedTest};
use crate::content::test_content;
use crate::database::Transaction;
use crate::id::TenantId;

/// A shared stimulus as a candidate is shown it with an item.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct PresentedStimulus {
    /// The identifier of the item's stimulus reference that names it.
    #[schema(value_type = String)]
    identifier: Identifier,
    /// The stimulus as QTI XML, without its catalogs, each asset reference
    /// replaced by a path-absolute asset URL, which the player resolves
    /// against the kernel's origin.
    markup: String,
}

/// A catalog card that an attempt's PNP document selects in a document of
/// an item view or of a review.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct CatalogCard {
    /// The document of the item view or review whose content refers to the
    /// catalog.
    document: CardDocument,
    /// The `id` of the catalog that holds the card, by which the document's
    /// content refers to the catalog in `data-catalog-idref`.
    catalog: String,
    /// The card, as the XML of its `qti-card`, whose asset references are
    /// replaced as the document's are.
    card: String,
}

/// The document of an item view or a review that holds a catalog card: the
/// item, or the one at `index`, counted from 0, in the `stimuli`,
/// `rubric_blocks`, or `test_feedback` beside the card.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum CardDocument {
    /// The item of `markup`.
    Item,
    /// A shared stimulus.
    Stimulus { index: usize },
    /// A rubric block.
    RubricBlock { index: usize },
    /// Test feedback.
    TestFeedback { index: usize },
}

/// The catalogs of documents shown to a candidate together, those of an
/// item view or of one item or the test feedback of a review: removed from
/// their markup, after the cards a PNP document selects in them are
/// collected, when there is one.
pub(crate) struct Catalogs<'a> {
    /// The PNP document whose cards are collected.
    pnp_document: Option<&'a PnpDocument>,
    cards: Vec<CatalogCard>,
}

impl<'a> Catalogs<'a> {
    /// The catalogs of documents shown together, whose cards
    /// `pnp_document` selects; with none, no card is collected.
    pub(crate) fn new(pnp_document: Option<&'a PnpDocument>) -> Self {
        Self {
            pnp_document,
            cards: Vec::new(),
        }
    }

    /// `shown`, the document `document` of those shown together, as QTI
    /// XML without its catalogs, once the cards the PNP document selects in
    /// it are collected.
    pub(crate) fn markup(
        &mut self,
        document: CardDocument,
        mut shown: impl ShownDocument,
    ) -> String {
        if let Some(pnp_document) = self.pnp_document {
            self.cards.extend(
                shown
                    .catalog_cards(pnp_document)
                    .into_iter()
                    .map(|selected| CatalogCard {
                        document,
                        catalog: selected.catalog.to_string(),
                        card: selected.card.to_xml(),
                    }),
            );
        }
        shown.remove_catalogs();
        shown.to_xml()
    }

    /// The cards collected, in the order their documents were shown; `None`
    /// without a PNP document.
    pub(crate) fn into_cards(self) -> Option<Vec<CatalogCard>> {
        self.pnp_document.map(|_| self.cards)
    }
}

/// A document a candidate is shown, which may hold catalogs.
pub(crate) trait ShownDocument {
    /// The cards of the document's catalogs that `pnp_document` selects.
    fn catalog_cards<'a>(
        &'a self,
        pnp_document: &PnpDocument,
    ) -> Vec<provatia_qti::CatalogCard<'a>>;

    /// Removes the document's catalogs.
    fn remove_catalogs(&mut self);

    /// The document as QTI XML.
    fn to_xml(&self) -> String;
}

/// Implements [`ShownDocument`] for documents by their inherent functions of
/// the same names.
macro_rules! shown_document {
    ($($document:ty),+) => {
        $(
            impl ShownDocument for $document {
                fn catalog_cards<'a>(
                    &'a self,
                    pnp_document: &PnpDocument,
                ) -> Vec<provatia_qti::CatalogCard<'a>> {
                    <$document>::catalog_cards(self, pnp_document)
                }

                fn remove_catalogs(&mut self) {
                    <$document>::remove_catalogs(self);
                }

                fn to_xml(&self) -> String {
                    <$document>::to_xml(self)
                }
            }
        )+
    };
}

shown_document!(
    AssessmentItem,
    AssessmentStimulus,
    TestRubricBlock,
    TestFeedback
);

/// The function that rewrites an asset reference of the document at
/// `path` to the asset's URL under `assets`, the URL of the document's
/// root: a module location resolved from the root, as interpretation
/// INT-026 of the conformance suite reads a package, and every other
/// reference from the document. A reference that names no path within the
/// root is kept.
pub(crate) fn asset_url<'a>(
    assets: &'a str,
    path: &'a str,
) -> impl FnMut(AssetHref<'_>) -> String + 'a {
    move |reference| {
        let base = match reference.kind {
            AssetKind::Module => MANIFEST,
            AssetKind::File => path,
        };
        resolve_href(base, reference.href).map_or_else(
            || reference.href.to_owned(),
            |resolved| format!("{assets}{resolved}"),
        )
    }
}

/// The stimuli `item`, a version `test` pins, presents, in the order of its
/// stimulus references, with their asset URLs under the grant
/// `signed_grant` and their catalogs handled by `catalogs`.
///
/// # Errors
///
/// Fails as [`test_content::stimuli`] does, which reads them.
pub(crate) async fn stimuli(
    transaction: &mut Transaction,
    cache: (&ContentCache, TenantId),
    (test, item): (&CachedTest, &CachedItem),
    signed_grant: &str,
    catalogs: &mut Catalogs<'_>,
) -> Result<Vec<PresentedStimulus>, ApiError> {
    let assets = asset_urls::root_url(signed_grant, item.location.root);
    let stored = test_content::stimuli(transaction, cache, (test, item)).await?;
    let references = &item.content.item().stimulus_refs;
    Ok(references
        .iter()
        .zip(stored)
        .enumerate()
        .map(|(index, (reference, stored))| {
            let mut shown = stored.stimulus.clone();
            shown.rewrite_asset_references(asset_url(&assets, &stored.location.path));
            PresentedStimulus {
                identifier: reference.identifier.clone(),
                markup: catalogs.markup(CardDocument::Stimulus { index }, shown),
            }
        })
        .collect())
}

/// The rubric blocks that `test` shows candidates at the item reference
/// `reference`, as QTI XML, with the outcomes of `session` they print, their
/// asset URLs under the grant `signed_grant`, and their catalogs handled by
/// `catalogs`.
pub(crate) fn rubric_blocks(
    session: &TestSession,
    test: &CachedTest,
    reference: &Identifier,
    signed_grant: &str,
    catalogs: &mut Catalogs<'_>,
) -> Vec<String> {
    test.candidate_rubric_blocks_at(reference)
        .into_iter()
        .enumerate()
        .map(|(index, (block, holder))| {
            let assets = asset_urls::root_url(signed_grant, holder.root);
            let mut shown = block.clone();
            session.print_in_rubric_block(&mut shown);
            shown.rewrite_asset_references(asset_url(&assets, &holder.path));
            catalogs.markup(CardDocument::RubricBlock { index }, shown)
        })
        .collect()
}

/// `feedback`, test feedback of `test`, as QTI XML in its order, with their
/// asset URLs under the grant `signed_grant` and their catalogs handled by
/// `catalogs`.
pub(crate) fn test_feedback(
    test: &CachedTest,
    feedback: Vec<TestFeedback>,
    signed_grant: &str,
    catalogs: &mut Catalogs<'_>,
) -> Vec<String> {
    let location = test.location();
    let assets = asset_urls::root_url(signed_grant, location.root);
    feedback
        .into_iter()
        .enumerate()
        .map(|(index, mut shown)| {
            shown.rewrite_asset_references(asset_url(&assets, &location.path));
            catalogs.markup(CardDocument::TestFeedback { index }, shown)
        })
        .collect()
}
