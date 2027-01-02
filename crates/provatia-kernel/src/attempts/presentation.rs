//! What a candidate is shown with an item besides its markup: the shared
//! stimuli it presents, in the versions pinned by the test version of the
//! last rescoring with one before the attempt started, or else by the
//! delivered one, read with their parts; the rubric blocks shown to
//! candidates that apply at its position; and the test feedback visible.
//! Each has its asset references replaced by asset URLs, and each document a
//! candidate is shown, the item included, is shown without its catalogs: the
//! catalog cards an attempt's PNP document selects reach the candidate apart
//! from them.

use std::ops::RangeInclusive;
use std::sync::Arc;

use provatia_qti::content::TestRubricBlock;
use provatia_qti::pnp::PnpDocument;
use provatia_qti::{
    AssessmentItem, AssessmentStimulus, AssetHref, AssetKind, Identifier, TestFeedback,
    TestFeedbackAccess,
};
use provatia_qti_package::{MANIFEST, resolve_href};
use provatia_qti_runtime::{ItemContent, ItemKey, TestSession};
use serde::Serialize;
use utoipa::ToSchema;

use super::plan::stored_index;
use super::session::{AttemptSession, Following};
use crate::api::problem::ApiError;
use crate::asset_urls::grant::Grant;
use crate::asset_urls::{self, AssetUrls};
use crate::content::cache::ContentCache;
use crate::content::cached_test::{CachedItem, CachedTest};
use crate::content::{Location, test_content};
use crate::database::Transaction;
use crate::id::{RootId, TenantId};
use crate::tenancy;

/// A shared stimulus as a candidate is shown it with an item.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct PresentedStimulus {
    /// The identifier of the item's stimulus reference that names it.
    #[schema(value_type = String)]
    identifier: Identifier,
    /// The stimulus as QTI XML, its title, which may tell the answer, left
    /// empty, without its catalogs, and each asset reference replaced by a
    /// path-absolute asset URL, which the player resolves against the
    /// kernel's origin.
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

/// The stimuli `item`, a version `test` pins, presents, in the order of its
/// stimulus references, as a candidate is to see them, with the asset URLs of
/// `grant` and their catalogs handled by `catalogs`.
///
/// # Errors
///
/// Fails as [`test_content::stimuli`] does, which reads them.
pub(crate) async fn stimuli(
    transaction: &mut Transaction,
    cache: (&ContentCache, TenantId),
    (test, item): (&CachedTest, &CachedItem),
    grant: &AssetGrant,
    catalogs: &mut Catalogs<'_>,
) -> Result<Vec<PresentedStimulus>, ApiError> {
    let stored = test_content::stimuli(transaction, cache, (test, item)).await?;
    let references = &item.content.item().stimulus_refs;
    Ok(references
        .iter()
        .zip(stored)
        .enumerate()
        .map(|(index, (reference, stored))| {
            let mut shown = stored.stimulus.candidate_view();
            shown.rewrite_asset_references(grant.urls_in(&stored.location));
            PresentedStimulus {
                identifier: reference.identifier.clone(),
                markup: catalogs.markup(CardDocument::Stimulus { index }, shown),
            }
        })
        .collect())
}

/// The rubric blocks that `test` shows candidates at the item reference
/// `reference`, as QTI XML, as the outcomes of `session` present them, with the
/// asset URLs of `grant` and their catalogs handled by `catalogs`.
pub(crate) fn rubric_blocks(
    session: &TestSession,
    test: &CachedTest,
    reference: &Identifier,
    grant: &AssetGrant,
    catalogs: &mut Catalogs<'_>,
) -> Vec<String> {
    test.candidate_rubric_blocks_at(reference)
        .into_iter()
        .enumerate()
        .map(|(index, (block, holder))| {
            let mut shown = block.clone();
            session.present_rubric_block(&mut shown);
            shown.rewrite_asset_references(grant.urls_in(holder));
            catalogs.markup(CardDocument::RubricBlock { index }, shown)
        })
        .collect()
}

/// `feedback`, test feedback of `test`, as QTI XML in its order, with the asset
/// URLs of `grant` and their catalogs handled by `catalogs`.
pub(crate) fn test_feedback(
    test: &CachedTest,
    feedback: Vec<TestFeedback>,
    grant: &AssetGrant,
    catalogs: &mut Catalogs<'_>,
) -> Vec<String> {
    feedback
        .into_iter()
        .enumerate()
        .map(|(index, mut shown)| {
            shown.rewrite_asset_references(grant.urls_in(test.location()));
            catalogs.markup(CardDocument::TestFeedback { index }, shown)
        })
        .collect()
}

/// The grant of access to assets for an attempt's delivery that the asset URLs
/// of a response carry, each signed for its asset.
pub(crate) struct AssetGrant {
    grant: Grant,
    /// The tenant's key, which signs them.
    key: Arc<[u8]>,
    /// How many seconds after the request its asset URLs remain valid.
    pub(super) valid_seconds: u64,
}

impl AssetGrant {
    /// The grant for `attempt`'s delivery, issued at the time of the request.
    pub(super) async fn current(
        transaction: &mut Transaction,
        asset_urls: &AssetUrls,
        attempt: &AttemptSession<impl Following>,
    ) -> Result<Self, ApiError> {
        let key = asset_urls
            .key(attempt.record.tenant, tenancy::load_asset_key(transaction))
            .await?;
        let now = attempt.record.now;
        let grant = Grant::current(attempt.record.tenant, attempt.record.delivery, now);
        Ok(Self {
            valid_seconds: grant.seconds_valid_at(now),
            grant,
            key,
        })
    }

    /// The URL of the asset at `asset`, which a document names as `kind`.
    pub(super) fn url(&self, (root, path): (RootId, &str), kind: AssetKind) -> String {
        asset_urls::url((&self.grant, &self.key), (root, path), kind)
    }

    /// The function that rewrites an asset reference of the document at
    /// `document` to the asset's URL: a module location resolved from the
    /// root, as interpretation INT-026 of the conformance suite reads a
    /// package, and every other reference from the document. The URL keeps the
    /// reference's fragment, which names a part of a recording or a picture. A
    /// reference that names no path within the root is kept.
    pub(super) fn urls_in(&self, document: &Location) -> impl FnMut(AssetHref<'_>) -> String {
        move |AssetHref { href, kind }| {
            let base = match kind {
                AssetKind::ModuleConfiguration | AssetKind::Module => MANIFEST,
                AssetKind::File | AssetKind::Download => &document.path,
            };
            let Some(path) = resolve_href(base, href) else {
                return href.to_owned();
            };
            let fragment = href.find('#').and_then(|at| href.get(at..));
            self.url((document.root, path.as_str()), kind) + fragment.unwrap_or_default()
        }
    }
}

/// The item of `key`, stored at `location`, as the candidate is shown it,
/// with the asset URLs of `grant`, presented with the feedback the
/// candidate may see now; `None` where the item is not shown
/// ([`AttemptSession::is_shown`]).
pub(super) fn presented_item(
    attempt: &AttemptSession,
    key: &ItemKey,
    location: &Location,
    grant: &AssetGrant,
) -> Option<AssessmentItem> {
    let mut shown = attempt.session.presented(&attempt.record.content, key)?;
    shown.rewrite_asset_references(grant.urls_in(location));
    Some(shown)
}

/// An item of a completed attempt as `present` presents a version of it, with
/// the asset URLs of `grant`: `delivered`, explained by the version that scored
/// it, `scored`, where that is another ([`AssessmentItem::explained_by`]).
pub(super) fn explained_item(
    (delivered, scored): (&CachedItem, Option<&CachedItem>),
    grant: &AssetGrant,
    present: impl Fn(&ItemContent) -> AssessmentItem,
) -> AssessmentItem {
    let mut shown = present(&delivered.content);
    let asked = grant.urls_in(&delivered.location);
    if let Some(scored) = scored {
        let explained = grant.urls_in(&scored.location);
        return shown.explained_by(present(&scored.content), asked, explained);
    }
    shown.rewrite_asset_references(asked);
    shown
}

/// The test feedback that the outcomes of `attempt` make visible beside the
/// item at the plan index `index`, as QTI XML with the asset URLs of `grant`
/// and its catalogs handled by `catalogs`: that for the end of an earlier
/// test part only until the attempt has been at another item of this one,
/// whose session then has a row.
pub(super) async fn visible_test_feedback(
    transaction: &mut Transaction,
    (attempt, index): (&AttemptSession, usize),
    grant: &AssetGrant,
    catalogs: &mut Catalogs<'_>,
) -> Result<Vec<String>, ApiError> {
    let content = &attempt.record.content;
    let mut visible = attempt.session.feedback(content);
    let is_for_an_end = |feedback: &TestFeedback| feedback.access == TestFeedbackAccess::AtEnd;
    if visible.iter().any(is_for_an_end) {
        let went_on: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT FROM item_sessions
                            WHERE attempt_id = $1 AND plan_index >= $2 AND plan_index <> $3)",
        )
        .bind(attempt.record.id)
        .bind(stored_index(attempt.session.part_start(content))?)
        .bind(stored_index(index)?)
        .fetch_one(&mut **transaction)
        .await?;
        if went_on {
            visible.retain(|feedback| !is_for_an_end(feedback));
        }
    }
    Ok(test_feedback(content, visible, grant, catalogs))
}

/// The number of the last of the questions `numbers` of an item, where it
/// stands for several.
pub(super) fn last_number(numbers: &RangeInclusive<usize>) -> Option<usize> {
    (numbers.start() != numbers.end()).then_some(*numbers.end())
}
