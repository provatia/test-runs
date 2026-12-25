//! The catalogs of a document, which hold what stands for a sound or a
//! video, and the help with words, for candidates whose access needs or
//! whose examination ask for it.

use super::tree::{Element, Node};

/// The attribute by which an element refers to its catalog.
pub(super) const REFERENCE: &str = "data-catalog-idref";

/// The element that holds the catalogs of a document.
pub(super) const INFO: &str = "qti-catalog-info";

/// The element of a catalog.
const CATALOG: &str = "qti-catalog";

/// The element of a card, which holds what a catalog says for one support.
const CARD: &str = "qti-card";

/// The element that holds what `catalogs` say, if there are any.
pub(super) fn info(catalogs: impl Iterator<Item = Element>) -> Option<Element> {
    let catalogs: Vec<_> = catalogs.map(Node::Element).collect();
    (!catalogs.is_empty()).then(|| Element::new(INFO).children(catalogs))
}

/// The catalog `id` of `cards`.
pub(super) fn catalog(id: &str, cards: impl IntoIterator<Item = Element>) -> Element {
    Element::new(CATALOG)
        .with("id", id)
        .children(cards.into_iter().map(Node::Element))
}

/// The card for `support`.
pub(super) fn card(support: &str) -> Element {
    Element::new(CARD).with("support", support)
}

/// The card of `catalog` for `support`.
pub(super) fn card_of<'a>(catalog: &'a Element, support: &str) -> Option<&'a Element> {
    catalog
        .all(CARD)
        .find(|card| card.attribute("support") == Some(support))
}

/// The catalog of `info` that `element` refers to.
pub(super) fn referred<'a>(element: &Element, info: Option<&'a Element>) -> Option<&'a Element> {
    let reference = element.attribute(REFERENCE)?;
    info?
        .all(CATALOG)
        .find(|catalog| catalog.attribute("id") == Some(reference))
}

/// The catalogs of `info`.
pub(super) fn all(info: Option<&Element>) -> impl Iterator<Item = &Element> {
    info.into_iter().flat_map(|info| info.all(CATALOG))
}
