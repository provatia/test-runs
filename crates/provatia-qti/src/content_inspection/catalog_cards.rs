//! Catalog cards for a PNP document: of the cards of a document's
//! catalogs, those that serve a support the PNP document activates at
//! initialisation or offers as an option and does not prohibit, as
//! [`NamedSupports::selects`] reads the PNP sets; and a document without its
//! catalogs, so that the cards selected are the only ones it is shown with.
//!
//! [`NamedSupports::selects`]: crate::pnp::NamedSupports::selects

use super::catalogs;
use crate::catalog::{Card, CatalogInfo};
use crate::content::{BodyPart, TestRubricBlock, Walk};
use crate::item::{AssessmentItem, AssessmentStimulus};
use crate::pnp::PnpDocument;
use crate::simple_types::Identifier;
use crate::test::{AssessmentSection, AssessmentTest, TestFeedback};

/// A card, with the identifier of its catalog, by which content refers to
/// the catalog in `data-catalog-idref`.
#[derive(Debug)]
pub struct CatalogCard<'a> {
    /// The `id` of the catalog that holds the card.
    pub catalog: &'a Identifier,
    /// The card, whose support the PNP document selects.
    pub card: &'a Card,
}

impl AssessmentItem {
    /// The cards of the item's catalogs that `pnp` selects, wherever a
    /// catalog is: those of the catalogs in its body, in the order of
    /// [`ItemBody::visit`], then those of its own catalogs and of its modal
    /// feedback's. Called on a view, such as [`AssessmentItem::view`] gives,
    /// it selects among the cards of that view.
    ///
    /// [`ItemBody::visit`]: crate::ItemBody::visit
    #[must_use]
    pub fn catalog_cards<'a>(&'a self, pnp: &PnpDocument) -> Vec<CatalogCard<'a>> {
        selected_cards(catalogs(self), pnp)
    }

    /// Removes the item's catalogs, wherever they are: those that
    /// [`AssessmentItem::catalog_cards`] selects among.
    pub fn remove_catalogs(&mut self) {
        let mut keep = not_catalog;
        if let Some(body) = &mut self.item_body {
            body.content.prune(&mut keep);
        }
        self.catalog_info.prune(&mut keep);
        self.modal_feedbacks.prune(&mut keep);
    }
}

impl AssessmentStimulus {
    /// The cards of the stimulus's catalogs that `pnp` selects, in document
    /// order.
    ///
    /// ```
    /// use provatia_qti::AssessmentStimulus;
    /// use provatia_qti::pnp::PnpDocument;
    ///
    /// let stimulus = AssessmentStimulus::read(r#"
    ///     <qti-assessment-stimulus xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    ///         identifier="passage" title="The red planet">
    ///       <qti-stimulus-body><p data-catalog-idref="mars">Mars has two moons.</p></qti-stimulus-body>
    ///       <qti-catalog-info>
    ///         <qti-catalog id="mars">
    ///           <qti-card support="sign-language">
    ///             <qti-file-href mime-type="video/mp4">signs/moons.mp4</qti-file-href>
    ///           </qti-card>
    ///         </qti-catalog>
    ///       </qti-catalog-info>
    ///     </qti-assessment-stimulus>"#)?;
    /// let pnp = PnpDocument::read(r#"
    ///     <access-for-all-pnp xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0">
    ///       <sign-language xml:lang="ase"/>
    ///     </access-for-all-pnp>"#)?;
    /// // The PNP document assigns sign language, but names it in no set.
    /// assert!(stimulus.catalog_cards(&pnp).is_empty());
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    #[must_use]
    pub fn catalog_cards<'a>(&'a self, pnp: &PnpDocument) -> Vec<CatalogCard<'a>> {
        selected_cards(catalogs(self), pnp)
    }

    /// Removes the stimulus's catalogs, wherever they are.
    ///
    /// ```
    /// use provatia_qti::AssessmentStimulus;
    ///
    /// let mut stimulus = AssessmentStimulus::read(r#"
    ///     <qti-assessment-stimulus xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    ///         identifier="passage" title="The red planet">
    ///       <qti-stimulus-body><p data-catalog-idref="mars">Mars has two moons.</p></qti-stimulus-body>
    ///       <qti-catalog-info>
    ///         <qti-catalog id="mars">
    ///           <qti-card support="sign-language">
    ///             <qti-file-href mime-type="video/mp4">signs/moons.mp4</qti-file-href>
    ///           </qti-card>
    ///         </qti-catalog>
    ///       </qti-catalog-info>
    ///     </qti-assessment-stimulus>"#)?;
    /// stimulus.remove_catalogs();
    /// assert_eq!(stimulus.catalog_info, None);
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    pub fn remove_catalogs(&mut self) {
        let mut keep = not_catalog;
        self.stimulus_body.content.prune(&mut keep);
        self.catalog_info.prune(&mut keep);
    }
}

impl AssessmentTest {
    /// The cards of the test's catalogs that `pnp` selects, in document
    /// order: those of the rubric blocks of the test, then for each test
    /// part those of its rubric blocks, of the sections of
    /// [`AssessmentSection::catalog_cards`] it defines, and of its feedback,
    /// then those of the test's feedback.
    #[must_use]
    pub fn catalog_cards<'a>(&'a self, pnp: &PnpDocument) -> Vec<CatalogCard<'a>> {
        selected_cards(catalogs(self), pnp)
    }
}

impl AssessmentSection {
    /// The cards that `pnp` selects of the catalogs of the rubric blocks of
    /// the section and of its inline sub-sections, those in the fallbacks of
    /// its inclusions included, a section's before those of the sections
    /// inside it.
    ///
    /// ```
    /// use provatia_qti::AssessmentSection;
    /// use provatia_qti::pnp::PnpDocument;
    ///
    /// let section = AssessmentSection::read(r#"
    ///     <qti-assessment-section xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    ///         identifier="moons" title="Moons" visible="true">
    ///       <qti-rubric-block view="candidate">
    ///         <qti-content-body><p data-catalog-idref="moons">Mars has two moons.</p></qti-content-body>
    ///         <qti-catalog-info>
    ///           <qti-catalog id="moons">
    ///             <qti-card support="transcript">
    ///               <qti-html-content>Phobos and Deimos.</qti-html-content>
    ///             </qti-card>
    ///           </qti-catalog>
    ///         </qti-catalog-info>
    ///       </qti-rubric-block>
    ///       <qti-assessment-item-ref identifier="I2" href="items/phobos.xml"/>
    ///     </qti-assessment-section>"#)?;
    /// let pnp = PnpDocument::read(r#"
    ///     <access-for-all-pnp xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0">
    ///       <activate-as-option-set><transcript/></activate-as-option-set>
    ///       <prohibit-set><transcript/></prohibit-set>
    ///     </access-for-all-pnp>"#)?;
    /// // The prohibition prevails over the option.
    /// assert!(section.catalog_cards(&pnp).is_empty());
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    #[must_use]
    pub fn catalog_cards<'a>(&'a self, pnp: &PnpDocument) -> Vec<CatalogCard<'a>> {
        selected_cards(catalogs(self), pnp)
    }
}

impl TestRubricBlock {
    /// The cards of the rubric block's catalogs that `pnp` selects, in
    /// document order.
    #[must_use]
    pub fn catalog_cards<'a>(&'a self, pnp: &PnpDocument) -> Vec<CatalogCard<'a>> {
        selected_cards(catalogs(self), pnp)
    }

    /// Removes the rubric block's catalogs, wherever they are.
    pub fn remove_catalogs(&mut self) {
        self.prune(&mut not_catalog);
    }
}

impl TestFeedback {
    /// The cards of the feedback's catalogs that `pnp` selects, in document
    /// order.
    #[must_use]
    pub fn catalog_cards<'a>(&'a self, pnp: &PnpDocument) -> Vec<CatalogCard<'a>> {
        selected_cards(catalogs(self), pnp)
    }

    /// Removes the feedback's catalogs, wherever they are.
    pub fn remove_catalogs(&mut self) {
        self.prune(&mut not_catalog);
    }
}

/// The cards of `catalogs` that `pnp` selects, in order.
fn selected_cards<'a>(
    catalogs: impl IntoIterator<Item = &'a CatalogInfo>,
    pnp: &PnpDocument,
) -> Vec<CatalogCard<'a>> {
    let supports = pnp.named_supports();
    catalogs
        .into_iter()
        .flat_map(|info| &info.catalogs)
        .flat_map(|catalog| {
            catalog
                .cards
                .iter()
                .filter(|card| supports.selects(&card.support))
                .map(|card| CatalogCard {
                    catalog: &catalog.id,
                    card,
                })
        })
        .collect()
}

/// Whether `part` is other than a `qti-catalog-info`, which removing a
/// document's catalogs removes.
fn not_catalog(part: BodyPart<'_>) -> bool {
    !matches!(part, BodyPart::CatalogInfo(_))
}
