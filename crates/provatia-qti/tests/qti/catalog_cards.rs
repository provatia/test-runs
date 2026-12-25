//! Catalog cards for a PNP document: which cards of a document's catalogs
//! a PNP document selects, where in an item and a test they are found, and
//! a document without its catalogs.

use provatia_qti::pnp::PnpDocument;
use provatia_qti::{AssessmentItem, AssessmentTest, CatalogCard, View};

use crate::support;

/// A card for `support`, holding the support's name.
fn card(support: &str) -> String {
    format!(
        r#"<qti-card support="{support}"><qti-html-content>Mars, for {support}.</qti-html-content></qti-card>"#
    )
}

/// An item whose prompt refers to a catalog with a card for each of
/// `supports`, in order.
fn item_with_cards(supports: &[&str]) -> AssessmentItem {
    let cards: String = supports.iter().copied().map(card).collect();
    AssessmentItem::read(&format!(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="mars" title="Mars" time-dependent="false">
  <qti-item-body><p data-catalog-idref="mars">Mars is the fourth planet.</p></qti-item-body>
  <qti-catalog-info><qti-catalog id="mars">{cards}</qti-catalog></qti-catalog-info>
</qti-assessment-item>"#
    ))
    .expect("the item reads")
}

/// A `qti-catalog-info` of one catalog, identified by `id`, with a card for
/// `spoken`.
fn spoken_catalog(id: &str) -> String {
    format!(
        r#"<qti-catalog-info><qti-catalog id="{id}"><qti-card support="spoken"><qti-html-content>{id}</qti-html-content></qti-card></qti-catalog></qti-catalog-info>"#
    )
}

/// The PNP document whose content, after its root start tag, is `content`.
fn pnp(content: &str) -> PnpDocument {
    PnpDocument::read(&support::pnp_document(content)).expect("the PNP document reads")
}

/// The support of each card of `item` that `pnp` selects, in order, as
/// written.
fn selected(item: &AssessmentItem, pnp: &PnpDocument) -> Vec<String> {
    item.catalog_cards(pnp)
        .iter()
        .map(|selected| selected.card.support.to_string())
        .collect()
}

/// The catalog of each of `cards`, in order.
fn catalogs(cards: &[CatalogCard<'_>]) -> Vec<String> {
    cards
        .iter()
        .map(|selected| selected.catalog.to_string())
        .collect()
}

/// An item with a catalog of a card for `spoken` in each place an item
/// holds one: a rubric block, a portable custom interaction, a template
/// block, a feedback block, the item, and its modal feedback, each catalog
/// identified by its place.
fn item_with_every_catalog() -> AssessmentItem {
    AssessmentItem::read(&format!(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="mars" title="Mars" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>
  <qti-outcome-declaration identifier="FEEDBACK" cardinality="single" base-type="identifier"/>
  <qti-template-declaration identifier="UNIT" cardinality="single" base-type="identifier"/>
  <qti-item-body>
    <qti-rubric-block use="instructions" view="candidate"><qti-content-body><p data-catalog-idref="rubric">Read carefully.</p></qti-content-body>{rubric}</qti-rubric-block>
    <qti-portable-custom-interaction response-identifier="RESPONSE" custom-interaction-type-identifier="urn:example:orbit" module="orbit">
      <qti-interaction-markup><p data-catalog-idref="interaction">Draw the orbit.</p></qti-interaction-markup>{interaction}
    </qti-portable-custom-interaction>
    <qti-template-block template-identifier="UNIT" identifier="KM" show-hide="show"><qti-content-body><p data-catalog-idref="template">In kilometres.</p></qti-content-body>{template}</qti-template-block>
    <qti-feedback-block outcome-identifier="FEEDBACK" identifier="RIGHT" show-hide="show"><qti-content-body><p data-catalog-idref="feedback">Right.</p></qti-content-body>{feedback}</qti-feedback-block>
  </qti-item-body>
  {item}
  <qti-modal-feedback outcome-identifier="FEEDBACK" identifier="RIGHT" show-hide="show"><qti-content-body><p data-catalog-idref="modal">Well done.</p></qti-content-body>{modal}</qti-modal-feedback>
</qti-assessment-item>"#,
        rubric = spoken_catalog("rubric"),
        interaction = spoken_catalog("interaction"),
        template = spoken_catalog("template"),
        feedback = spoken_catalog("feedback"),
        item = spoken_catalog("item"),
        modal = spoken_catalog("modal"),
    ))
    .expect("the item reads")
}

/// A test with a catalog of a card for `spoken` in each place a test holds
/// one: the rubric blocks of the test, its part, a section, and a section in
/// the fallback of an inclusion, and the feedback of the part and the test,
/// each catalog identified by its place.
fn test_with_every_catalog() -> AssessmentTest {
    let rubric_block = |catalog: &str| {
        format!(
            r#"<qti-rubric-block view="candidate"><qti-content-body><p data-catalog-idref="{catalog}">Read carefully.</p></qti-content-body>{}</qti-rubric-block>"#,
            spoken_catalog(catalog)
        )
    };
    let feedback = |catalog: &str| {
        format!(
            r#"<qti-test-feedback access="atEnd" outcome-identifier="FEEDBACK" show-hide="show" identifier="{catalog}"><qti-content-body><p data-catalog-idref="{catalog}">Done.</p></qti-content-body>{}</qti-test-feedback>"#,
            spoken_catalog(catalog)
        )
    };
    AssessmentTest::read(&format!(
        r#"<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" xmlns:xi="http://www.w3.org/2001/XInclude" identifier="planets" title="Planets">
  <qti-outcome-declaration identifier="FEEDBACK" cardinality="single" base-type="identifier"/>
  {test_rubric}
  <qti-test-part identifier="P" navigation-mode="linear" submission-mode="individual">
    {part_rubric}
    <qti-assessment-section identifier="S" title="Planets" visible="true">
      {section_rubric}
      <qti-assessment-item-ref identifier="I1" href="items/mars.xml"/>
      <xi:include href="moons.xml"><xi:fallback><qti-assessment-section identifier="S2" title="Moons" visible="true">{fallback_rubric}<qti-assessment-item-ref identifier="I2" href="items/phobos.xml"/></qti-assessment-section></xi:fallback></xi:include>
    </qti-assessment-section>
    {part_feedback}
  </qti-test-part>
  {test_feedback}
</qti-assessment-test>"#,
        test_rubric = rubric_block("test"),
        part_rubric = rubric_block("part"),
        section_rubric = rubric_block("section"),
        fallback_rubric = rubric_block("fallback"),
        part_feedback = feedback("partFeedback"),
        test_feedback = feedback("testFeedback"),
    ))
    .expect("the test reads")
}

/// qti/content-inspection#Sign language requested
#[test]
fn a_support_activated_at_initialization_selects_its_cards_alone() {
    let item = item_with_cards(&["sign-language", "braille"]);
    let pnp = pnp(r#"<sign-language xml:lang="ase"/>
        <activate-at-initialization-set><sign-language/></activate-at-initialization-set>"#);
    assert_eq!(
        selected(&item.view(View::Candidate), &pnp),
        ["sign-language"]
    );
}

/// qti/content-inspection#Support offered as an option
#[test]
fn a_support_offered_as_an_option_selects_its_cards_alone() {
    let item = item_with_cards(&["glossary-on-screen", "keyword-translation"]);
    let pnp = pnp("<activate-as-option-set><glossary-on-screen/></activate-as-option-set>");
    assert_eq!(
        selected(&item.view(View::Candidate), &pnp),
        ["glossary-on-screen"]
    );
}

/// The test of interpretation INT-023 of the conformance suite.
/// qti/content-inspection#Prohibited support
#[test]
fn a_prohibited_support_selects_no_card_though_activated() {
    let item = item_with_cards(&["audio-description", "sign-language"]);
    let pnp = pnp(r#"<sign-language xml:lang="ase"/>
        <activate-at-initialization-set><audio-description/><sign-language/></activate-at-initialization-set>
        <prohibit-set><audio-description/></prohibit-set>"#);
    assert_eq!(
        selected(&item.view(View::Candidate), &pnp),
        ["sign-language"]
    );
}

/// The test of interpretation INT-023 of the conformance suite.
#[test]
fn a_card_of_a_support_assigned_in_no_set_is_omitted() {
    let item = item_with_cards(&["sign-language", "keyword-translation"]);
    let pnp = pnp(r#"<sign-language xml:lang="ase"/>
        <activate-as-option-set><keyword-translation/></activate-as-option-set>
        <keyword-translation xml:lang="es"/>"#);
    assert_eq!(selected(&item, &pnp), ["keyword-translation"]);
}

/// The test of interpretation INT-025 of the conformance suite.
#[test]
fn a_custom_support_is_selected_by_the_extension_element_of_its_name() {
    let item = item_with_cards(&[
        "ext:kxztesting-illustrated-glossary-on-screen",
        "ext:kxztesting-sound-alike",
        "glossary-on-screen",
    ]);
    let pnp = pnp(
        r#"<activate-as-option-set xmlns:kxz="http://www.kxztesting.com/2019/pnp-extensions"><kxz:kxztesting-illustrated-glossary-on-screen/><kxz:kxztesting-sound-alike/></activate-as-option-set>
        <prohibit-set xmlns:kxz="http://www.kxztesting.com/2019/pnp-extensions"><kxz:kxztesting-sound-alike/></prohibit-set>"#,
    );
    assert_eq!(
        selected(&item, &pnp),
        ["ext:kxztesting-illustrated-glossary-on-screen"]
    );
}

#[test]
fn the_cards_of_every_catalog_of_an_item_are_selected_in_order() {
    let item = item_with_every_catalog();
    let pnp = pnp("<activate-as-option-set><spoken/></activate-as-option-set>");
    assert_eq!(
        catalogs(&item.catalog_cards(&pnp)),
        [
            "rubric",
            "interaction",
            "template",
            "feedback",
            "item",
            "modal"
        ]
    );
    assert_eq!(
        catalogs(&item.view(View::Candidate).catalog_cards(&pnp)),
        ["rubric", "interaction", "template", "item"],
        "the candidate view holds no feedback, and so none of its cards"
    );
}

#[test]
fn the_cards_of_every_catalog_of_a_test_are_selected_in_order() {
    let test = test_with_every_catalog();
    let pnp = pnp("<activate-at-initialization-set><spoken/></activate-at-initialization-set>");
    assert_eq!(
        catalogs(&test.catalog_cards(&pnp)),
        [
            "test",
            "part",
            "section",
            "fallback",
            "partFeedback",
            "testFeedback"
        ]
    );
}

#[test]
fn the_cards_of_a_rubric_block_and_of_test_feedback_are_selected_alone() {
    let test = test_with_every_catalog();
    let pnp = pnp("<activate-as-option-set><spoken/></activate-as-option-set>");
    assert_eq!(
        (
            catalogs(&test.test_parts[0].rubric_blocks[0].catalog_cards(&pnp)),
            catalogs(&test.test_feedbacks[0].catalog_cards(&pnp))
        ),
        (vec!["part".to_owned()], vec!["testFeedback".to_owned()])
    );
}

#[test]
fn removing_a_documents_catalogs_removes_each_of_them() {
    let pnp = pnp("<activate-as-option-set><spoken/></activate-as-option-set>");
    let mut item = item_with_every_catalog();
    item.remove_catalogs();
    assert!(item.catalog_cards(&pnp).is_empty());
    let xml = item.to_xml();
    assert!(!xml.contains("qti-catalog"), "{xml}");
    assert!(
        xml.contains("Draw the orbit.") && xml.contains("Well done."),
        "the content around the catalogs stays: {xml}"
    );
    let test = test_with_every_catalog();
    let mut block = test.rubric_blocks[0].clone();
    block.remove_catalogs();
    let mut feedback = test.test_feedbacks[0].clone();
    feedback.remove_catalogs();
    assert_eq!((block.catalog_info, feedback.catalog_info), (None, None));
}
