//! Vendor-defined extensions of items, tests, and section documents: custom
//! interactions, custom operators, and the selections and orderings a vendor
//! extends, each reported with its position.

use provatia_qti::{
    AssessmentItem, AssessmentSection, AssessmentTest, VendorExtension, VendorExtensionKind,
};

use crate::support;

/// The kind of each of `extensions`, and its position as line and column.
fn reported(extensions: Vec<VendorExtension>) -> Vec<(VendorExtensionKind, String)> {
    extensions
        .into_iter()
        .map(|extension| {
            let position = extension
                .location
                .position()
                .expect("a read model has positions");
            (extension.kind, position.to_string())
        })
        .collect()
}

/// The kind and position of each vendor-defined extension of the item
/// `text`.
fn reported_in_item(text: &str) -> Vec<(VendorExtensionKind, String)> {
    reported(
        AssessmentItem::read(text)
            .expect("the item reads")
            .vendor_extensions(),
    )
}

/// qti/content-inspection#Custom operator in response processing
#[test]
fn a_custom_interaction_and_the_operators_of_both_processings_are_reported_in_document_order() {
    let item = r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="orbit" title="Orbit" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
  <qti-template-declaration identifier="RADIUS" cardinality="single" base-type="float"/>
  <qti-template-processing>
    <qti-set-template-value identifier="RADIUS"><qti-custom-operator class="org.example.Radius"/></qti-set-template-value>
  </qti-template-processing>
  <qti-item-body>
    <p>Draw the orbit of Mars.</p>
    <qti-custom-interaction response-identifier="RESPONSE" xmlns:v="urn:example:vendor"><v:canvas width="400"/></qti-custom-interaction>
  </qti-item-body>
  <qti-response-processing>
    <qti-response-condition>
      <qti-response-if>
        <qti-custom-operator class="org.example.Closed"><qti-variable identifier="RESPONSE"/></qti-custom-operator>
        <qti-set-outcome-value identifier="SCORE"><qti-sum><qti-base-value base-type="float">1</qti-base-value><qti-custom-operator class="org.example.Bonus"/></qti-sum></qti-set-outcome-value>
      </qti-response-if>
    </qti-response-condition>
  </qti-response-processing>
</qti-assessment-item>"#;
    assert_eq!(
        reported_in_item(item),
        [
            (VendorExtensionKind::CustomOperator, "6:49".to_owned()),
            (VendorExtensionKind::CustomInteraction, "10:5".to_owned()),
            (VendorExtensionKind::CustomOperator, "15:9".to_owned()),
            (VendorExtensionKind::CustomOperator, "16:112".to_owned()),
        ]
    );
}

#[test]
fn the_custom_operators_of_a_test_and_a_section_document_are_reported() {
    let test = AssessmentTest::read(
        r#"<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="planets" title="Planets">
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
  <qti-test-part identifier="P" navigation-mode="linear" submission-mode="individual">
    <qti-pre-condition><qti-custom-operator class="org.example.Open"/></qti-pre-condition>
    <qti-assessment-section identifier="S" title="Planets" visible="true">
      <qti-assessment-item-ref identifier="I1" href="items/mars.xml">
        <qti-branch-rule target="EXIT_TEST"><qti-custom-operator class="org.example.Done"/></qti-branch-rule>
      </qti-assessment-item-ref>
    </qti-assessment-section>
  </qti-test-part>
  <qti-outcome-processing>
    <qti-set-outcome-value identifier="SCORE"><qti-custom-operator class="org.example.Total"/></qti-set-outcome-value>
  </qti-outcome-processing>
</qti-assessment-test>"#,
    )
    .expect("the test reads");
    assert_eq!(
        reported(test.vendor_extensions()),
        [
            (VendorExtensionKind::CustomOperator, "4:24".to_owned()),
            (VendorExtensionKind::CustomOperator, "7:45".to_owned()),
            (VendorExtensionKind::CustomOperator, "12:47".to_owned()),
        ]
    );
    let section = AssessmentSection::read(
        r#"<qti-assessment-section xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="moons" title="Moons" visible="true">
  <qti-assessment-section identifier="phobos" title="Phobos" visible="false">
    <qti-assessment-item-ref identifier="I2" href="items/phobos.xml">
      <qti-template-default template-identifier="RADIUS"><qti-custom-operator class="org.example.Radius"/></qti-template-default>
    </qti-assessment-item-ref>
  </qti-assessment-section>
</qti-assessment-section>"#,
    )
    .expect("the section document reads");
    assert_eq!(
        reported(section.vendor_extensions()),
        [(VendorExtensionKind::CustomOperator, "4:58".to_owned())]
    );
}

/// qti/content-inspection#Selection by a vendor's algorithm
///
/// The test of interpretation INT-132 of the conformance suite.
#[test]
fn a_selection_and_an_ordering_are_reported_where_they_carry_what_is_a_vendors() {
    use VendorExtensionKind::{Ordering, Selection};
    // Each pair stands on the lines 4 and 5 of the test, from column 7 on.
    for (selection, ordering, expected) in [
        (
            r#"<qti-selection select="1" v:strategy="balanced"/>"#,
            r#"<qti-ordering shuffle="true"/>"#,
            vec![(Selection, "4:7")],
        ),
        (
            r#"<qti-selection select="1"/>"#,
            r#"<qti-ordering shuffle="true" v:by="topic"/>"#,
            vec![(Ordering, "5:7")],
        ),
        (
            r#"<qti-selection select="1"><v:strategy/></qti-selection>"#,
            "<qti-ordering><v:by-topic/></qti-ordering>",
            vec![(Selection, "4:7"), (Ordering, "5:7")],
        ),
        (
            r#"<qti-selection select="1" xml:lang="en"/>"#,
            r#"<qti-ordering shuffle="true" xml:lang="en"/>"#,
            vec![],
        ),
    ] {
        let test = AssessmentTest::read(&format!(
            r#"<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" xmlns:v="urn:example:vendor" identifier="planets" title="Planets">
  <qti-test-part identifier="P" navigation-mode="linear" submission-mode="individual">
    <qti-assessment-section identifier="S" title="Planets" visible="true">
      {selection}
      {ordering}
      <qti-assessment-item-ref identifier="I1" href="items/mars.xml"/>
    </qti-assessment-section>
  </qti-test-part>
</qti-assessment-test>"#
        ))
        .expect("the test reads");
        let reported = reported(test.vendor_extensions());
        let reported: Vec<(VendorExtensionKind, &str)> = reported
            .iter()
            .map(|(kind, position)| (*kind, position.as_str()))
            .collect();
        assert_eq!(reported, expected, "{selection} {ordering}");
    }
}

#[test]
fn a_document_without_vendor_defined_elements_reports_none() {
    let text = support::document("conformance/fixtures/runtime/choice/single-selection/item.xml");
    assert_eq!(reported_in_item(&text), []);
}
