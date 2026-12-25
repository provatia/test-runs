//! Assessment tests and section documents: their structure and outcome
//! processing as read, and the round-trip check of each construct of their
//! structure.

use provatia_qti::content::{FlowStatic, ShowHide};
use provatia_qti::{
    AssessmentItem, AssessmentSection, AssessmentTest, Controls, ExtensionNode, Identifier,
    SectionAssembly, SectionMember, TestFeedbackAccess, TestPartSection, xml,
};

use crate::support;

/// The start of every test document of this module, to its root's start
/// tag.
const TEST_START: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="planets" title="Planets">"#;

/// A test of two test parts: a linear one that submits its items
/// individually, and a nonlinear one that submits them together.
const TWO_TEST_PARTS: &str = r#"
  <qti-test-part identifier="P1" title="Inner planets" class="first" navigation-mode="linear" submission-mode="individual">
    <qti-assessment-section identifier="S1" title="Mars" visible="true">
      <qti-assessment-item-ref identifier="I1" href="items/mars.xml"/>
    </qti-assessment-section>
  </qti-test-part>
  <qti-test-part identifier="P2" navigation-mode="nonlinear" submission-mode="simultaneous">
    <qti-assessment-section identifier="S2" title="Jupiter" visible="true">
      <qti-assessment-item-ref identifier="I2" href="items/jupiter.xml"/>
    </qti-assessment-section>
  </qti-test-part>
</qti-assessment-test>
"#;

/// A test whose sections nest three deep, the inner ones invisible, one
/// keeping its items together and one not, among item references.
const NESTED_SECTIONS: &str = r#"
  <qti-test-part identifier="P" navigation-mode="nonlinear" submission-mode="individual">
    <qti-assessment-section identifier="S" title="Planets" visible="true">
      <qti-assessment-item-ref identifier="I1" href="items/mercury.xml"/>
      <qti-assessment-section identifier="S1" title="Rocky" required="true" fixed="false" visible="false" keep-together="false">
        <qti-assessment-item-ref identifier="I2" href="items/venus.xml" required="1" fixed="0" category="rocky inner"/>
        <qti-assessment-section identifier="S11" title="Red" visible="false" keep-together="true">
          <qti-assessment-item-ref identifier="I3" href="items/mars.xml"/>
        </qti-assessment-section>
      </qti-assessment-section>
      <qti-assessment-item-ref identifier="I4" href="items/jupiter.xml"/>
    </qti-assessment-section>
  </qti-test-part>
</qti-assessment-test>
"#;

/// A test that includes section documents by reference, in a test part and
/// in a section.
const SECTION_REFERENCES: &str = r#"
  <qti-test-part identifier="P" navigation-mode="nonlinear" submission-mode="individual">
    <qti-assessment-section-ref identifier="R1" href="sections/moons.xml" class="moons" data-source="atlas"/>
    <qti-assessment-section identifier="S" title="Planets" visible="true">
      <qti-assessment-item-ref identifier="I1" href="items/mars.xml"/>
      <qti-assessment-section-ref identifier="R2" href="sections/moons.xml"/>
    </qti-assessment-section>
  </qti-test-part>
</qti-assessment-test>
"#;

/// A section that selects two of its members with replacement, by a rule a
/// vendor extends with content of its own namespace.
const SELECTION: &str = r#"
  <qti-test-part identifier="P" navigation-mode="linear" submission-mode="individual">
    <qti-assessment-section identifier="S" title="Planets" visible="true" xmlns:v="urn:example:vendor">
      <qti-selection select="2" with-replacement="true">
        <v:strategy v:weighting="balanced" level="2">Pick by <v:topic>orbit</v:topic> <plain xmlns="">first</plain></v:strategy>
        <v:seed/>
      </qti-selection>
      <qti-assessment-item-ref identifier="I1" href="items/mars.xml"/>
      <qti-assessment-item-ref identifier="I2" href="items/venus.xml" required="true"/>
      <qti-assessment-item-ref identifier="I3" href="items/jupiter.xml"/>
    </qti-assessment-section>
  </qti-test-part>
</qti-assessment-test>
"#;

/// Sections that order their members, one after selecting them, with a
/// vendor's content.
const ORDERING: &str = r#"
  <qti-test-part identifier="P" navigation-mode="nonlinear" submission-mode="individual">
    <qti-assessment-section identifier="S" title="Planets" visible="true">
      <qti-selection select="1"/>
      <qti-ordering shuffle="true">
        <v:groups xmlns:v="urn:example:vendor">rocky, gaseous</v:groups>
      </qti-ordering>
      <qti-assessment-item-ref identifier="I1" href="items/mars.xml" fixed="true"/>
      <qti-assessment-section identifier="S1" title="Moons" visible="true">
        <qti-ordering/>
        <qti-assessment-item-ref identifier="I2" href="items/phobos.xml"/>
      </qti-assessment-section>
    </qti-assessment-section>
  </qti-test-part>
</qti-assessment-test>
"#;

/// Sections whose items a CAT engine chooses, one with every reference the
/// engine may be given and one with only the required one.
const ADAPTIVE_SELECTION: &str = r#"
  <qti-test-part identifier="P" navigation-mode="linear" submission-mode="individual">
    <qti-assessment-section identifier="S1" title="Stage one" visible="true">
      <qti-adaptive-selection>
        <qti-adaptive-engine-ref identifier="engine" href="https://cat.example.org/engine"/>
        <qti-adaptive-settings-ref identifier="settings" href="cat/settings.json"/>
        <qti-usagedata-ref identifier="usage" href="cat/usage.xml"/>
        <qti-metadata-ref identifier="metadata" href="cat/metadata.xml"/>
      </qti-adaptive-selection>
      <qti-assessment-item-ref identifier="I1" href="items/mars.xml"/>
      <qti-assessment-item-ref identifier="I2" href="items/venus.xml"/>
    </qti-assessment-section>
    <qti-assessment-section identifier="S2" title="Stage two" visible="true">
      <qti-adaptive-selection>
        <qti-adaptive-engine-ref identifier="engine" href="https://cat.example.org/engine"/>
      </qti-adaptive-selection>
      <qti-assessment-item-ref identifier="I3" href="items/jupiter.xml"/>
    </qti-assessment-section>
  </qti-test-part>
</qti-assessment-test>
"#;

/// A section document, as a `qti-assessment-section-ref` names one.
const SECTION_DOCUMENT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<qti-assessment-section xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="moons" title="Moons" visible="true" keep-together="false">
  <qti-ordering shuffle="true"/>
  <qti-assessment-item-ref identifier="I5" href="../items/phobos.xml"/>
  <qti-assessment-section identifier="moons-of-jupiter" title="Jupiter" visible="false">
    <qti-assessment-item-ref identifier="I6" href="../items/io.xml"/>
  </qti-assessment-section>
  <qti-assessment-section-ref identifier="R3" href="rings.xml"/>
</qti-assessment-section>
"#;

/// Item session control declared by a test part, overridden by a section
/// and by an item reference, with every constraint.
const ITEM_SESSION_CONTROL: &str = r#"
  <qti-test-part identifier="P" navigation-mode="linear" submission-mode="individual">
    <qti-item-session-control max-attempts="1" show-feedback="true" allow-review="false" show-solution="false" allow-comment="true" allow-skipping="false" validate-responses="true"/>
    <qti-assessment-section identifier="S" title="Planets" visible="true">
      <qti-item-session-control max-attempts="0"/>
      <qti-assessment-item-ref identifier="I1" href="items/mars.xml">
        <qti-item-session-control allow-review="1" validate-responses="0"/>
      </qti-assessment-item-ref>
    </qti-assessment-section>
  </qti-test-part>
</qti-assessment-test>
"#;

/// Time limits on the test, a test part, a section, and an item reference.
const TIME_LIMITS: &str = r#"
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
  <qti-time-limits max-time="3600" min-time="600"/>
  <qti-test-part identifier="P" navigation-mode="linear" submission-mode="individual">
    <qti-time-limits max-time="1800.5" allow-late-submission="true"/>
    <qti-assessment-section identifier="S" title="Planets" visible="true">
      <qti-time-limits min-time="0"/>
      <qti-assessment-item-ref identifier="I1" href="items/mars.xml">
        <qti-time-limits max-time="1.2E2" allow-late-submission="false"/>
      </qti-assessment-item-ref>
    </qti-assessment-section>
  </qti-test-part>
</qti-assessment-test>
"#;

/// Pre-conditions on a test part, a section, and an item reference.
const PRE_CONDITIONS: &str = r#"
  <qti-outcome-declaration identifier="PASSED" cardinality="single" base-type="boolean"/>
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
  <qti-test-part identifier="P" navigation-mode="linear" submission-mode="individual">
    <qti-pre-condition>
      <qti-match><qti-variable identifier="PASSED"/><qti-base-value base-type="boolean">true</qti-base-value></qti-match>
    </qti-pre-condition>
    <qti-assessment-section identifier="S" title="Planets" visible="true">
      <qti-pre-condition>
        <qti-gte><qti-variable identifier="SCORE"/><qti-base-value base-type="float">1</qti-base-value></qti-gte>
      </qti-pre-condition>
      <qti-pre-condition>
        <qti-not><qti-is-null><qti-variable identifier="PASSED"/></qti-is-null></qti-not>
      </qti-pre-condition>
      <qti-assessment-item-ref identifier="I1" href="items/mars.xml">
        <qti-pre-condition>
          <qti-gt><qti-variable identifier="SCORE"/><qti-base-value base-type="float">0</qti-base-value></qti-gt>
        </qti-pre-condition>
      </qti-assessment-item-ref>
    </qti-assessment-section>
  </qti-test-part>
</qti-assessment-test>
"#;

/// Branch rules on test parts, a section, and item references, to an item,
/// a section, a test part, and each reserved target.
const BRANCH_RULES: &str = r#"
  <qti-outcome-declaration identifier="FAILED" cardinality="single" base-type="boolean"/>
  <qti-outcome-declaration identifier="SKIP" cardinality="single" base-type="boolean"/>
  <qti-outcome-declaration identifier="DONE" cardinality="single" base-type="boolean"/>
  <qti-test-part identifier="P1" navigation-mode="linear" submission-mode="individual">
    <qti-branch-rule target="P2">
      <qti-match><qti-variable identifier="FAILED"/><qti-base-value base-type="boolean">true</qti-base-value></qti-match>
    </qti-branch-rule>
    <qti-assessment-section identifier="S1" title="Mars" visible="true">
      <qti-branch-rule target="EXIT_TEST">
        <qti-match><qti-variable identifier="SKIP"/><qti-base-value base-type="boolean">true</qti-base-value></qti-match>
      </qti-branch-rule>
      <qti-assessment-item-ref identifier="I1" href="items/mars.xml">
        <qti-branch-rule target="I3">
          <qti-duration-lt><qti-variable identifier="I1.duration"/><qti-base-value base-type="duration">30</qti-base-value></qti-duration-lt>
        </qti-branch-rule>
        <qti-branch-rule target="EXIT_SECTION">
          <qti-match><qti-variable identifier="DONE"/><qti-base-value base-type="boolean">true</qti-base-value></qti-match>
        </qti-branch-rule>
      </qti-assessment-item-ref>
      <qti-assessment-item-ref identifier="I2" href="items/phobos.xml">
        <qti-branch-rule target="EXIT_TESTPART">
          <qti-match><qti-variable identifier="DONE"/><qti-base-value base-type="boolean">true</qti-base-value></qti-match>
        </qti-branch-rule>
      </qti-assessment-item-ref>
      <qti-assessment-item-ref identifier="I3" href="items/deimos.xml"/>
    </qti-assessment-section>
  </qti-test-part>
  <qti-test-part identifier="P2" navigation-mode="linear" submission-mode="individual">
    <qti-assessment-section identifier="S2" title="Jupiter" visible="true">
      <qti-assessment-item-ref identifier="I4" href="items/jupiter.xml"/>
    </qti-assessment-section>
  </qti-test-part>
</qti-assessment-test>
"#;

/// Item references that declare weights, variable mappings, and template
/// defaults.
const ITEM_REFERENCE_DECLARATIONS: &str = r#"
  <qti-test-part identifier="P" navigation-mode="nonlinear" submission-mode="individual">
    <qti-assessment-section identifier="S" title="Planets" visible="true">
      <qti-assessment-item-ref identifier="I1" href="items/mars.xml">
        <qti-variable-mapping source-identifier="RAW" target-identifier="SCORE"/>
        <qti-variable-mapping source-identifier="TRIES" target-identifier="ATTEMPTS"/>
        <qti-weight identifier="W1" value="2"/>
        <qti-weight identifier="W2" value="0.5e0"/>
        <qti-template-default template-identifier="ORBIT">
          <qti-base-value base-type="integer">4</qti-base-value>
        </qti-template-default>
      </qti-assessment-item-ref>
      <qti-assessment-item-ref identifier="I2" href="items/venus.xml">
        <qti-weight identifier="W1" value="-1"/>
      </qti-assessment-item-ref>
    </qti-assessment-section>
  </qti-test-part>
</qti-assessment-test>
"#;

/// Test feedback of a test part and of the test, available during the test
/// and at its end, with stylesheets and content.
const TEST_FEEDBACK: &str = r#"
  <qti-outcome-declaration identifier="BAND" cardinality="multiple" base-type="identifier"/>
  <qti-test-part identifier="P" navigation-mode="nonlinear" submission-mode="individual">
    <qti-assessment-section identifier="S" title="Planets" visible="true">
      <qti-assessment-item-ref identifier="I1" href="items/mars.xml"/>
    </qti-assessment-section>
    <qti-test-feedback access="during" outcome-identifier="BAND" show-hide="hide" identifier="LOW" title="Keep going" data-tone="warm">
      <qti-content-body>Review <em>orbits</em> before the next part.</qti-content-body>
    </qti-test-feedback>
  </qti-test-part>
  <qti-test-feedback access="atEnd" outcome-identifier="BAND" show-hide="show" identifier="HIGH">
    <qti-stylesheet href="styles/feedback.css" type="text/css"/>
    <qti-content-body>
      <p>Well done.</p>
      <div class="badge"><img src="images/star.png" alt="A star"/></div>
    </qti-content-body>
  </qti-test-feedback>
  <qti-test-feedback access="atEnd" outcome-identifier="BAND" show-hide="show" identifier="NONE"/>
</qti-assessment-test>
"#;

/// The test document made of [`TEST_START`] and `rest`.
fn test_document(rest: &str) -> String {
    format!("{TEST_START}{rest}")
}

/// qti/content-model#Read, write, read
/// qti/content-model#Output is schema-valid
#[test]
fn each_construct_of_a_test_structure_round_trips() {
    let documents = [
        ("two test parts", test_document(TWO_TEST_PARTS)),
        ("nested sections", test_document(NESTED_SECTIONS)),
        ("section references", test_document(SECTION_REFERENCES)),
        ("selection", test_document(SELECTION)),
        ("ordering", test_document(ORDERING)),
        ("adaptive selection", test_document(ADAPTIVE_SELECTION)),
        ("item session control", test_document(ITEM_SESSION_CONTROL)),
        ("time limits", test_document(TIME_LIMITS)),
        ("pre-conditions", test_document(PRE_CONDITIONS)),
        ("branch rules", test_document(BRANCH_RULES)),
        (
            "weights, variable mappings, and template defaults",
            test_document(ITEM_REFERENCE_DECLARATIONS),
        ),
        ("test feedback", test_document(TEST_FEEDBACK)),
    ];
    let mut written: Vec<(&str, String)> = documents
        .iter()
        .map(|(name, document)| {
            let output =
                support::round_trip(name, document, AssessmentTest::read, AssessmentTest::to_xml);
            (*name, output)
        })
        .collect();
    written.push((
        "the section document",
        support::round_trip(
            "the section document",
            SECTION_DOCUMENT,
            AssessmentSection::read,
            AssessmentSection::to_xml,
        ),
    ));
    support::validate(&written);
}

#[test]
fn a_test_part_holds_sections_inline_and_by_reference() {
    let test = AssessmentTest::read(&test_document(SECTION_REFERENCES)).expect("the test reads");
    let [
        TestPartSection::SectionRef(by_reference),
        TestPartSection::Section(inline),
    ] = test.test_parts[0].sections.as_slice()
    else {
        panic!("the part holds a reference, then a section")
    };
    assert_eq!(
        (by_reference.identifier.as_str(), by_reference.href.as_str()),
        ("R1", "sections/moons.xml")
    );
    assert!(
        matches!(&inline.members[1], SectionMember::SectionRef(inner) if inner.identifier.as_str() == "R2")
    );
    let references: Vec<&str> = test
        .item_refs()
        .map(|item_ref| item_ref.identifier.as_str())
        .collect();
    assert_eq!(references, ["I1"], "a section document's items are its own");
}

#[test]
fn a_refused_element_is_named_as_the_document_writes_it() {
    let test = r#"<q:qti-assessment-test xmlns:q="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="planets" title="Planets">
  <q:qti-test-part identifier="P" navigation-mode="linear" submission-mode="individual"/>
</q:qti-assessment-test>"#;
    let refused = AssessmentTest::read(test).expect_err("a test part holds a section");
    assert_eq!(
        refused.to_string(),
        "2:3: q:qti-test-part needs at least one qti-assessment-section or qti-assessment-section-ref"
    );
    let item = r#"<q:qti-assessment-item xmlns:q="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="mars" title="Mars" time-dependent="false">
  <q:qti-template-processing/>
</q:qti-assessment-item>"#;
    let refused = AssessmentItem::read(item).expect_err("template processing holds a rule");
    assert_eq!(
        refused.to_string(),
        "2:3: q:qti-template-processing needs at least one rule"
    );
}

#[test]
fn the_item_references_in_the_fallback_of_an_inclusion_are_listed_in_its_place() {
    let test = AssessmentTest::read(&test_document(
        r#"
  <qti-test-part identifier="P" navigation-mode="linear" submission-mode="individual">
    <qti-assessment-section identifier="S" title="Planets" visible="true" xmlns:xi="http://www.w3.org/2001/XInclude">
      <qti-assessment-item-ref identifier="I1" href="items/mars.xml"/>
      <xi:include href="moons.xml"><xi:fallback><qti-assessment-section identifier="S2" title="Moons" visible="true"><qti-assessment-item-ref identifier="I2" href="items/phobos.xml"/></qti-assessment-section><xi:include href="deimos.xml"><xi:fallback><qti-assessment-item-ref identifier="I3" href="items/deimos.xml"/></xi:fallback></xi:include></xi:fallback></xi:include>
      <qti-assessment-item-ref identifier="I4" href="items/venus.xml"/>
    </qti-assessment-section>
  </qti-test-part>
</qti-assessment-test>"#,
    ))
    .expect("the test reads");
    let references: Vec<&str> = test
        .item_refs()
        .map(|item_ref| item_ref.identifier.as_str())
        .collect();
    assert_eq!(references, ["I1", "I2", "I3", "I4"]);
}

/// qti/content-model#Section without item references
#[test]
fn a_test_whose_only_section_references_no_item_reads() {
    let test = AssessmentTest::read(&test_document(
        r#"
  <qti-test-part identifier="P" navigation-mode="linear" submission-mode="individual">
    <qti-assessment-section identifier="S" title="Planets" visible="true"/>
  </qti-test-part>
</qti-assessment-test>"#,
    ))
    .expect("the test reads");
    let [TestPartSection::Section(section)] = test.test_parts[0].sections.as_slice() else {
        panic!("the part holds one section")
    };
    assert_eq!(section.members, []);
    assert_eq!(test.item_refs().next(), None);
}

#[test]
fn a_selection_keeps_its_vendor_content() {
    let test = AssessmentTest::read(&test_document(SELECTION)).expect("the test reads");
    let TestPartSection::Section(section) = &test.test_parts[0].sections[0] else {
        panic!("the part holds a section")
    };
    let SectionAssembly::Rules {
        selection: Some(selection),
        ordering: None,
    } = &section.assembly
    else {
        panic!("the section selects without ordering")
    };
    assert_eq!(*selection.select.value(), 2);
    assert_eq!(
        selection
            .with_replacement
            .as_ref()
            .map(|value| *value.value()),
        Some(true)
    );
    let strategy = &selection.content[0];
    assert_eq!(strategy.name, "strategy");
    let [
        ExtensionNode::Text(pick),
        ExtensionNode::Element(topic),
        ExtensionNode::Text(space),
        ExtensionNode::Element(plain),
    ] = strategy.content.as_slice()
    else {
        panic!(
            "the strategy mixes text and elements: {:?}",
            strategy.content
        )
    };
    assert_eq!((pick.as_str(), space.as_str()), ("Pick by ", " "));
    assert_eq!(topic.namespace.as_deref(), Some("urn:example:vendor"));
    assert_eq!(
        (plain.namespace.as_deref(), plain.name.as_str()),
        (None, "plain")
    );
}

#[test]
fn a_selection_admits_no_element_or_attribute_of_its_own_namespace() {
    let text = test_document(
        r#"
  <qti-test-part identifier="P" navigation-mode="linear" submission-mode="individual">
    <qti-assessment-section identifier="S" title="Planets" visible="true">
      <qti-selection select="1" mode="fast"><qti-ordering/></qti-selection>
      <qti-assessment-item-ref identifier="I1" href="items/mars.xml"/>
    </qti-assessment-section>
  </qti-test-part>
</qti-assessment-test>"#,
    );
    assert_eq!(
        support::diagnostics(AssessmentTest::read(&text)),
        [
            "5:33: qti-selection does not allow the attribute mode",
            "5:45: qti-ordering is not allowed here in qti-selection",
        ]
    );
}

#[test]
fn an_adaptive_selection_needs_its_engine() {
    let text = test_document(
        r#"
  <qti-test-part identifier="P" navigation-mode="linear" submission-mode="individual">
    <qti-assessment-section identifier="S" title="Planets" visible="true">
      <qti-adaptive-selection>
        <qti-adaptive-settings-ref identifier="settings" href="cat/settings.json"/>
      </qti-adaptive-selection>
    </qti-assessment-section>
  </qti-test-part>
</qti-assessment-test>"#,
    );
    assert_eq!(
        support::diagnostics(AssessmentTest::read(&text)),
        ["5:7: qti-adaptive-selection lacks the required element qti-adaptive-engine-ref"]
    );
}

#[test]
fn item_session_control_is_read_where_it_is_declared() {
    let test = AssessmentTest::read(&test_document(ITEM_SESSION_CONTROL)).expect("the test reads");
    let part = &test.test_parts[0];
    let TestPartSection::Section(section) = &part.sections[0] else {
        panic!("the part holds a section")
    };
    let SectionMember::ItemRef(item_ref) = &section.members[0] else {
        panic!("the section holds an item reference")
    };
    let max_attempts = |controls: &Controls| {
        controls
            .item_session_control
            .as_ref()
            .and_then(|control| control.max_attempts.as_ref())
            .map(|attempts| *attempts.value())
    };
    assert_eq!(
        (
            max_attempts(&part.controls),
            max_attempts(&section.controls),
            max_attempts(&item_ref.controls)
        ),
        (Some(1), Some(0), None)
    );
    let item_control = item_ref
        .controls
        .item_session_control
        .as_ref()
        .expect("the item reference declares item session control");
    assert_eq!(
        item_control
            .allow_review
            .as_ref()
            .map(|value| *value.value()),
        Some(true)
    );
}

#[test]
fn a_negative_time_limit_is_rejected() {
    let text = test_document(
        r#"
  <qti-time-limits max-time="-1"/>
  <qti-test-part identifier="P" navigation-mode="linear" submission-mode="individual">
    <qti-assessment-section identifier="S" title="Planets" visible="true"/>
  </qti-test-part>
</qti-assessment-test>"#,
    );
    assert_eq!(
        support::diagnostics(AssessmentTest::read(&text)),
        ["3:20: attribute max-time of qti-time-limits is \"-1\"; expected a number of at least 0"]
    );
}

#[test]
fn a_template_default_needs_its_expression() {
    let text = test_document(
        r#"
  <qti-test-part identifier="P" navigation-mode="linear" submission-mode="individual">
    <qti-assessment-section identifier="S" title="Planets" visible="true">
      <qti-assessment-item-ref identifier="I1" href="items/mars.xml">
        <qti-template-default template-identifier="ORBIT"/>
      </qti-assessment-item-ref>
    </qti-assessment-section>
  </qti-test-part>
</qti-assessment-test>"#,
    );
    assert_eq!(
        support::diagnostics(AssessmentTest::read(&text)),
        ["6:9: qti-template-default needs an expression"]
    );
}

#[test]
fn test_feedback_is_read_with_its_access_and_content() {
    let test = AssessmentTest::read(&test_document(TEST_FEEDBACK)).expect("the test reads");
    let during = &test.test_parts[0].test_feedbacks[0];
    assert_eq!(
        (during.access, during.show_hide, during.identifier.as_str()),
        (TestFeedbackAccess::During, ShowHide::Hide, "LOW")
    );
    let at_end: Vec<(&str, usize, Option<usize>)> = test
        .test_feedbacks
        .iter()
        .map(|feedback| {
            (
                feedback.identifier.as_str(),
                feedback.stylesheets.len(),
                feedback.content_body.as_ref().map(Vec::len),
            )
        })
        .collect();
    assert_eq!(at_end, [("HIGH", 1, Some(5)), ("NONE", 0, None)]);
    let Some(body) = &test.test_feedbacks[0].content_body else {
        panic!("the feedback has a content body")
    };
    assert!(matches!(body[1], FlowStatic::Block(_)), "{body:?}");
}

/// Section documents that each name the next twice, as one that reading the
/// test with them would reject may.
#[test]
fn each_section_document_is_searched_once_for_rubric_blocks() {
    let test = AssessmentTest::read(&format!(
        r#"{TEST_START}
  <qti-test-part identifier="P" navigation-mode="linear" submission-mode="individual">
    <qti-assessment-section-ref identifier="A" href="0"/>
  </qti-test-part>
</qti-assessment-test>"#
    ))
    .expect("the test reads");
    let documents: Vec<(usize, AssessmentSection)> = (0..40)
        .map(|index| {
            let next = index + 1;
            let document = AssessmentSection::read(&format!(
                r#"<qti-assessment-section xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="S" title="s" visible="true"><qti-assessment-section-ref identifier="A" href="{next}"/><qti-assessment-section-ref identifier="B" href="{next}"/></qti-assessment-section>"#
            ))
            .expect("the section document reads");
            (index, document)
        })
        .collect();
    let mut resolved = 0;
    let blocks = test.rubric_blocks_at(
        &Identifier::from_static("missing"),
        |_: Option<&usize>, section_ref| {
            resolved += 1;
            let index: usize = section_ref.href.parse().expect("the href is a number");
            documents
                .get(index)
                .map(|(index, document)| (index, document))
        },
    );
    assert_eq!(blocks, []);
    assert_eq!(
        resolved, 81,
        "once for the test and twice for each document"
    );
}

#[test]
fn rubric_blocks_end_at_a_cycle_of_section_documents() {
    let test = AssessmentTest::read(&format!(
        r#"{TEST_START}
  <qti-test-part identifier="P" navigation-mode="linear" submission-mode="individual">
    <qti-assessment-section-ref identifier="A" href="a.xml"/>
  </qti-test-part>
</qti-assessment-test>"#
    ))
    .expect("the test reads");
    let section = |identifier: &str, href: &str| {
        AssessmentSection::read(&format!(
            r#"<qti-assessment-section xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="{identifier}" title="s" visible="true">
  <qti-rubric-block view="candidate"><qti-content-body><p>{identifier}</p></qti-content-body></qti-rubric-block>
  <qti-assessment-section-ref identifier="{identifier}-ref" href="{href}"/>
  <qti-assessment-item-ref identifier="{identifier}-item" href="item.xml"/>
</qti-assessment-section>"#
        ))
        .expect("the section document reads")
    };
    let documents = [
        ("a.xml".to_owned(), section("A1", "b.xml")),
        ("b.xml".to_owned(), section("B1", "a.xml")),
    ];
    let resolve = |_: Option<&String>, section_ref: &provatia_qti::AssessmentSectionRef| {
        documents
            .iter()
            .find(|(href, _)| *href == section_ref.href)
            .map(|(href, section)| (href, section))
    };
    assert!(
        test.rubric_blocks_at(&Identifier::from_static("missing"), resolve)
            .is_empty(),
        "no document of the cycle holds the reference"
    );
    let blocks = test.rubric_blocks_at(&Identifier::from_static("B1-item"), resolve);
    let documents: Vec<Option<&String>> = blocks.iter().map(|held| held.document).collect();
    assert_eq!(
        documents,
        [Some(&"a.xml".to_owned()), Some(&"b.xml".to_owned())]
    );
}

/// qti/content-model#Condition of a section document
#[test]
fn the_conditions_of_a_section_document_are_checked_with_the_test_that_includes_it() {
    let section = AssessmentSection::read(
        r#"<qti-assessment-section xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="moons" title="Moons" visible="true">
  <qti-assessment-item-ref identifier="I1" href="items/phobos.xml">
    <qti-pre-condition><qti-is-null><qti-variable identifier="LEVEL"/></qti-is-null></qti-pre-condition>
  </qti-assessment-item-ref>
</qti-assessment-section>"#,
    )
    .expect("a section document read alone names no test");
    let test = xml::parse(&format!(
        r#"{TEST_START}
  <qti-test-part identifier="P" navigation-mode="linear" submission-mode="individual">
    <qti-assessment-section-ref identifier="M" href="moons.xml"/>
  </qti-test-part>
</qti-assessment-test>"#
    ))
    .expect("the test is well-formed");
    let error = AssessmentTest::read_tree_with_sections(&test, |_, href| {
        (href == "moons.xml").then_some(("moons.xml", &section))
    })
    .expect_err("the test declares no LEVEL");
    assert_eq!(
        error.to_string(),
        "4:5: in the section document moons.xml that qti-assessment-section-ref M includes, at 3:37: \
         qti-variable names LEVEL, which the test does not declare"
    );
}
