//! Catalogs: an item written to hold each form of card passes the
//! round-trip check, and a card holds either resources or entries.

use provatia_qti::AssessmentItem;

use crate::support;

/// An item with a catalog of each form of card: resources, entries, and
/// none, each with its attributes, a card of a custom support, and
/// catalogs in feedback, a rubric block, and a template block.
pub(crate) const CATALOG: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="catalog" title="Mars" time-dependent="false">
  <qti-outcome-declaration identifier="FEEDBACK" cardinality="single" base-type="identifier"/>
  <qti-template-declaration identifier="T" cardinality="single" base-type="identifier"/>
  <qti-item-body>
    <qti-rubric-block use="instructions" view="candidate">
      <qti-content-body><p data-catalog-idref="rubric">Read the passage.</p></qti-content-body>
      <qti-catalog-info><qti-catalog id="rubric"><qti-card support="spoken"><qti-html-content>Read the passage aloud.</qti-html-content></qti-card></qti-catalog></qti-catalog-info>
    </qti-rubric-block>
    <p data-catalog-idref="mars">Mars has two moons.</p>
    <qti-feedback-block outcome-identifier="FEEDBACK" identifier="A">
      <qti-content-body>Phobos and Deimos.</qti-content-body>
      <qti-catalog-info><qti-catalog id="moons"><qti-card support="transcript"><qti-html-content>Two moons.</qti-html-content></qti-card></qti-catalog></qti-catalog-info>
    </qti-feedback-block>
    <qti-template-block template-identifier="T" identifier="A">
      <qti-content-body>Deimos is the smaller.</qti-content-body>
      <qti-catalog-info><qti-catalog id="deimos"><qti-card support="braille"/></qti-catalog></qti-catalog-info>
    </qti-template-block>
  </qti-item-body>
  <qti-catalog-info>
    <qti-catalog id="mars">
      <qti-card support="sign-language" xml:lang="ase">
        <qti-html-content xml:lang="en">A video: <video controls="controls"><source src="mars-asl.mp4" type="video/mp4"/></video><img src="mars-asl.png" alt="Signing"/></qti-html-content>
        <qti-file-href mime-type="video/mp4">mars-asl.mp4</qti-file-href>
      </qti-card>
      <qti-card support="keyword-translation">
        <qti-card-entry xml:lang="es" default="true"><qti-html-content>Marte tiene dos lunas.</qti-html-content></qti-card-entry>
        <qti-card-entry xml:lang="de"><qti-file-href mime-type="audio/mpeg">mars-de.mp3</qti-file-href></qti-card-entry>
      </qti-card>
      <qti-card support="high-contrast"/>
      <qti-card support="ext:kxztesting-sound-alike"/>
    </qti-catalog>
  </qti-catalog-info>
</qti-assessment-item>
"#;

/// qti/content-model#Read, write, read
/// qti/content-model#Output is schema-valid
#[test]
fn an_item_with_each_form_of_card_round_trips() {
    let written = support::round_trip(
        "the item of catalogs",
        CATALOG,
        AssessmentItem::read,
        AssessmentItem::to_xml,
    );
    support::validate(&[("the item of catalogs", written)]);
}

#[test]
fn a_card_holds_either_resources_or_entries() {
    let item = CATALOG.replace(
        r#"<qti-card support="high-contrast"/>"#,
        r#"<qti-card support="high-contrast"><qti-card-entry/><qti-html-content>a</qti-html-content></qti-card>"#,
    );
    assert_eq!(
        support::diagnostics(AssessmentItem::read(&item)),
        ["30:58: qti-html-content is not allowed here in qti-card"]
    );
}

/// qti/content-model#Two cards of one support
#[test]
fn a_catalog_has_one_card_of_a_support_and_a_card_one_default() {
    let item = CATALOG
        .replace(
            "support=\"ext:kxztesting-sound-alike\"",
            "support=\"high-contrast\"",
        )
        .replace(
            "<qti-card-entry xml:lang=\"de\">",
            "<qti-card-entry xml:lang=\"de\" default=\"true\">",
        );
    assert_eq!(
        support::diagnostics(AssessmentItem::read(&item)),
        [
            "21:5: qti-catalog has more than one qti-card of the support high-contrast",
            "26:7: qti-card has more than one qti-card-entry whose default is true",
        ]
    );
}
