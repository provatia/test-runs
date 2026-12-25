//! Companion materials and context declarations: an item and a test
//! written to hold each of them pass the round-trip check.

use provatia_qti::{AssessmentItem, AssessmentTest, ExtensionNode};

use crate::support;

/// An item that declares a context variable, refers to a stimulus, and
/// holds each companion material with its attributes.
pub(crate) const COMPANION: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="companion" title="Olympus Mons" time-dependent="false">
  <qti-context-declaration identifier="REGION" cardinality="single" base-type="identifier">
    <qti-default-value interpretation="Where the candidate sits"><qti-value>EU</qti-value></qti-default-value>
  </qti-context-declaration>
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="float"/>
  <qti-assessment-stimulus-ref identifier="red-planet" href="../passages/red-planet.xml" title="The red planet"/>
  <qti-companion-materials-info>
    <qti-calculator>
      <qti-calculator-type>scientific</qti-calculator-type>
      <qti-description>A scientific calculator</qti-description>
      <qti-calculator-info mime-type="text/html" label="Calculator"><qti-file-href>tools/calculator.html</qti-file-href></qti-calculator-info>
    </qti-calculator>
    <qti-rule>
      <qti-description>A ruler in centimetres</qti-description>
      <qti-rule-system-si><qti-minimum-length>30</qti-minimum-length><qti-minor-increment unit="Millimeter">1</qti-minor-increment><qti-major-increment unit="Centimeter">1.0</qti-major-increment></qti-rule-system-si>
    </qti-rule>
    <qti-rule>
      <qti-description>A ruler in inches</qti-description>
      <qti-rule-system-us><qti-minimum-length>12</qti-minimum-length><qti-major-increment unit="Inch">1</qti-major-increment></qti-rule-system-us>
    </qti-rule>
    <qti-protractor>
      <qti-description>A protractor in degrees</qti-description>
      <qti-increment-us><qti-minor-increment unit="Minute">30</qti-minor-increment><qti-major-increment unit="Degree">1</qti-major-increment></qti-increment-us>
    </qti-protractor>
    <qti-protractor>
      <qti-description>A protractor in radians</qti-description>
      <qti-increment-si><qti-major-increment unit="Radian">0.1</qti-major-increment></qti-increment-si>
    </qti-protractor>
    <qti-digital-material label="A map of Mars" mime-type="image/png"><qti-file-href>maps/mars.png</qti-file-href><qti-resource-icon>maps/icon.svg</qti-resource-icon></qti-digital-material>
    <qti-physical-material>A globe of Mars</qti-physical-material>
  </qti-companion-materials-info>
  <qti-item-body><p>How high is Olympus Mons, in kilometres?</p></qti-item-body>
</qti-assessment-item>
"#;

/// A test that declares a context variable and holds a stylesheet.
const TEST: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="context" title="Planets">
  <qti-context-declaration identifier="REGION" cardinality="single" base-type="identifier"/>
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
  <qti-stylesheet href="test.css" type="text/css"/>
  <qti-test-part identifier="P" navigation-mode="nonlinear" submission-mode="simultaneous">
    <qti-assessment-section identifier="S" title="Mars" visible="true">
      <qti-assessment-item-ref identifier="I" href="item.xml"/>
    </qti-assessment-section>
  </qti-test-part>
</qti-assessment-test>
"#;

/// qti/content-model#Read, write, read
/// qti/content-model#Output is schema-valid
#[test]
fn companion_materials_and_context_declarations_round_trip() {
    let item = support::round_trip(
        "the item of companion materials",
        COMPANION,
        AssessmentItem::read,
        AssessmentItem::to_xml,
    );
    let test = support::round_trip(
        "the test of a context declaration",
        TEST,
        AssessmentTest::read,
        AssessmentTest::to_xml,
    );
    support::validate(&[
        ("the item of companion materials", item),
        ("the test of a context declaration", test),
    ]);
}

#[test]
fn a_measure_names_a_unit_of_its_system() {
    let item = COMPANION.replace(
        r#"<qti-major-increment unit="Inch">"#,
        r#"<qti-major-increment unit="Meter">"#,
    );
    assert_eq!(
        support::diagnostics(AssessmentItem::read(&item)),
        [
            r#"20:91: attribute unit of qti-major-increment is "Meter"; expected one of Inch, Foot, Yard, or Mile"#
        ]
    );
}

#[test]
fn an_element_of_another_namespace_after_the_companion_materials_is_kept() {
    let item = COMPANION.replace(
        "<qti-physical-material>A globe of Mars</qti-physical-material>",
        r#"<qti-physical-material>A globe of Mars</qti-physical-material><v:material xmlns:v="urn:example:vendor" kind="model">A clay model</v:material>"#,
    );
    let written = support::round_trip(
        "the item with a vendor's material",
        &item,
        AssessmentItem::read,
        AssessmentItem::to_xml,
    );
    let read = AssessmentItem::read(&written).expect("the written item reads");
    let info = read
        .companion_materials_info
        .expect("the item has companion materials");
    let [material] = info.extensions.as_slice() else {
        panic!(
            "one element of another namespace is kept: {:?}",
            info.extensions
        )
    };
    assert_eq!(
        (
            material.namespace.as_deref(),
            material.name.as_str(),
            material.attributes[0].value.as_str(),
            &material.content,
        ),
        (
            Some("urn:example:vendor"),
            "material",
            "model",
            &vec![ExtensionNode::Text("A clay model".to_owned())],
        )
    );
}

/// qti/content-inspection#Calculator and two documents
#[test]
fn the_companion_materials_of_an_item_are_listed_by_kind_with_what_they_are_called() {
    let nameless = "<qti-digital-material><qti-file-href>maps/moons.png</qti-file-href></qti-digital-material>";
    let item = COMPANION.replace(
        "<qti-physical-material>",
        &format!("{nameless}<qti-physical-material>"),
    );
    let item = AssessmentItem::read(&item).expect("the item reads");
    let materials = item.companion_materials_info.expect("its materials");
    let listed: Vec<(&str, Option<&str>)> = materials
        .materials()
        .map(|(kind, name)| (kind.token(), name))
        .collect();
    assert_eq!(
        listed,
        [
            ("calculator", Some("A scientific calculator")),
            ("rule", Some("A ruler in centimetres")),
            ("rule", Some("A ruler in inches")),
            ("protractor", Some("A protractor in degrees")),
            ("protractor", Some("A protractor in radians")),
            ("digital_material", Some("A map of Mars")),
            ("digital_material", None),
            ("physical_material", Some("A globe of Mars")),
        ]
    );
}
