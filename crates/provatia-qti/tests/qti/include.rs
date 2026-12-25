//! Inclusions: an `xi:include` in each place the XSD admits one passes the
//! round-trip check unresolved, and one that XInclude 1.0 or the model
//! forbids is rejected with a located diagnostic.

use provatia_qti::{AssessmentItem, AssessmentTest};

use crate::support::{self, BEFORE_BODY};

/// An item with an inclusion among the blocks of its body, in a paragraph,
/// in a prompt, and among the rules of its response processing, one of
/// them with a fallback that holds QTI content, text, an element of
/// another namespace, and an inclusion of its own.
const ITEM: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" xmlns:xi="http://www.w3.org/2001/XInclude" xmlns:v="urn:example:vendor" identifier="included" title="Included content" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"/>
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
  <qti-item-body>
    <xi:include href="passage.xml" parse="xml" v:source="atlas">
      <xi:fallback v:kind="short"><p>No passage</p> or <xi:include href="summary.txt" parse="text" encoding="UTF-8"/><v:note>kept</v:note></xi:fallback>
    </xi:include>
    <p>The planet is <xi:include href="planet.txt" parse="text" accept="text/plain" accept-language="en"/>.</p>
    <qti-choice-interaction response-identifier="RESPONSE">
      <qti-prompt><xi:include href="prompt.xml"/></qti-prompt>
      <qti-simple-choice identifier="A">Mars</qti-simple-choice>
    </qti-choice-interaction>
  </qti-item-body>
  <qti-response-processing>
    <xi:include href="scoring.xml"/>
    <qti-response-condition>
      <qti-response-if>
        <qti-is-null><qti-variable identifier="RESPONSE"/></qti-is-null>
        <xi:include href="no-response.xml"/>
      </qti-response-if>
    </qti-response-condition>
  </qti-response-processing>
</qti-assessment-item>
"#;

/// A test with an inclusion among the members of a section and among the
/// rules of its outcome processing.
const TEST: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" xmlns:xi="http://www.w3.org/2001/XInclude" identifier="included" title="Included sections">
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
  <qti-test-part identifier="P" navigation-mode="linear" submission-mode="individual">
    <qti-assessment-section identifier="S" title="Planets" visible="true">
      <qti-assessment-item-ref identifier="I1" href="mars.xml">
        <qti-branch-rule target="I7">
          <qti-base-value base-type="boolean">true</qti-base-value>
        </qti-branch-rule>
      </qti-assessment-item-ref>
      <xi:include href="moons.xml"/>
    </qti-assessment-section>
  </qti-test-part>
  <qti-outcome-processing>
    <xi:include href="totals.xml"/>
  </qti-outcome-processing>
</qti-assessment-test>
"#;

/// qti/content-model#Read, write, read
/// qti/content-model#Output is schema-valid
#[test]
fn inclusions_round_trip_where_the_xsd_admits_them() {
    let item = support::round_trip(
        "the item",
        ITEM,
        AssessmentItem::read,
        AssessmentItem::to_xml,
    );
    let test = support::round_trip(
        "the test",
        TEST,
        AssessmentTest::read,
        AssessmentTest::to_xml,
    );
    support::validate(&[("the item", item), ("the test", test)]);
}

#[test]
fn a_section_holding_an_inclusion_may_branch_to_a_target_it_does_not_hold() {
    // The target I7 may be in moons.xml, which reading does not resolve.
    assert_eq!(AssessmentTest::read(TEST).map(drop), Ok(()));
    let without = TEST.replace(r#"<xi:include href="moons.xml"/>"#, "");
    assert_eq!(
        support::diagnostics(AssessmentTest::read(&without)),
        [
            "7:9: qti-branch-rule targets I7, which names no test part, section, or item reference of the test"
        ]
    );
}

#[test]
fn an_inclusion_by_pointer_is_rejected() {
    assert_eq!(
        support::body_diagnostics(
            BEFORE_BODY,
            r#"<xi:include href="passages.xml" xpointer="p2"/>"#
        ),
        [(
            1,
            "xi:include carries an xpointer; only whole files are included".to_owned()
        )]
    );
}

#[test]
fn an_inclusion_names_its_file_without_a_fragment_identifier() {
    assert_eq!(
        support::body_diagnostics(BEFORE_BODY, r#"<xi:include href="passage.xml#p2"/>"#),
        [(
            1,
            "the href of xi:include holds a fragment identifier, which XInclude forbids".to_owned()
        )]
    );
}

#[test]
fn an_inclusion_accepts_only_printable_ascii() {
    let body = concat!(
        "<xi:include href=\"passage.xml\" accept=\"text/plain;\u{e9}\"/>",
        "<xi:include href=\"passage.xml\" accept-language=\"fr-\u{e9}\"/>",
    );
    let second = support::column(body, "<xi:include href=\"passage.xml\" accept-");
    assert_eq!(
        support::body_diagnostics(BEFORE_BODY, body),
        [
            (
                1,
                "the accept of xi:include holds a character outside space to ~, which XInclude \
                 forbids"
                    .to_owned()
            ),
            (
                body[..second - 1].chars().count() + 1,
                "the accept-language of xi:include holds a character outside space to ~, which \
                 XInclude forbids"
                    .to_owned()
            ),
        ]
    );
}

#[test]
fn an_inclusion_of_its_own_document_as_xml_is_rejected() {
    let body = r#"<xi:include href=""/><p><xi:include href="" parse="text"/></p><xi:include/>"#;
    let message = "xi:include names no file, which includes the document in itself; XInclude \
                   forbids that where a file is included as XML";
    assert_eq!(
        support::body_diagnostics(BEFORE_BODY, body),
        [
            (1, message.to_owned()),
            (support::column(body, "<xi:include/>"), message.to_owned()),
        ]
    );
}

/// XInclude 1.0, section 3.1, makes an absent `href` name the document
/// itself, and section 4.2.7 lets an inclusion as text include it.
#[test]
fn an_inclusion_of_its_own_document_as_text_needs_no_href() {
    let item = format!(
        "{BEFORE_BODY}<p>This item reads: <xi:include parse=\"text\"/></p>\
         </qti-item-body></qti-assessment-item>"
    );
    let written = support::round_trip(
        "the item",
        &item,
        AssessmentItem::read,
        AssessmentItem::to_xml,
    );
    support::validate(&[("the item", written)]);
}

/// The test of interpretation INT-012 of the conformance suite.
#[test]
fn a_fallback_holds_what_the_place_of_its_inclusion_holds() {
    let interaction = concat!(
        r#"<xi:include href="a.xml"><xi:fallback>"#,
        r#"<qti-choice-interaction response-identifier="NONE"><qti-simple-choice identifier="A">Mars</qti-simple-choice></qti-choice-interaction>"#,
        "</xi:fallback></xi:include>",
    );
    assert_eq!(
        support::body_diagnostics(BEFORE_BODY, interaction),
        [(
            support::column(interaction, "<qti-choice-interaction"),
            "qti-choice-interaction is bound to NONE, which no qti-response-declaration declares"
                .to_owned()
        )]
    );
    let other = concat!(
        r#"<xi:include href="a.xml"><xi:fallback>"#,
        r#"<span>a</span><iframe src="a.html"/><frame xmlns="" src="a.html"/>"#,
        "</xi:fallback></xi:include>",
    );
    assert_eq!(
        support::body_diagnostics(BEFORE_BODY, other),
        [
            (
                support::column(other, "<span>"),
                "span is not allowed here in xi:fallback".to_owned()
            ),
            (
                support::column(other, "<iframe"),
                "iframe is not allowed here in xi:fallback".to_owned()
            ),
            (
                support::column(other, "<frame"),
                "frame is not allowed: content kept as written holds no element that opens or \
                 navigates a browsing context"
                    .to_owned()
            ),
        ]
    );
}

#[test]
fn the_rules_and_members_of_a_fallback_are_checked_where_they_stand() {
    let item = r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" xmlns:xi="http://www.w3.org/2001/XInclude" identifier="i" title="t" time-dependent="false">
  <qti-response-processing>
    <xi:include href="scoring.xml"><xi:fallback><qti-set-outcome-value identifier="SCORE"><qti-null/></qti-set-outcome-value></xi:fallback></xi:include>
  </qti-response-processing>
</qti-assessment-item>"#;
    assert_eq!(
        support::diagnostics(AssessmentItem::read(item)),
        ["3:49: qti-set-outcome-value names SCORE, which the item does not declare"]
    );
    let test = TEST.replace(
        r#"<xi:include href="moons.xml"/>"#,
        r#"<xi:include href="moons.xml"><xi:fallback><qti-assessment-item-ref identifier="I1" href="phobos.xml"/></xi:fallback></xi:include>"#,
    );
    assert_eq!(
        support::diagnostics(AssessmentTest::read(&test)),
        [
            "11:49: qti-assessment-item-ref has the identifier I1, which the \
             qti-assessment-item-ref at 6:7 already has; it must be unique in the document"
        ]
    );
}

#[test]
fn an_inclusion_holds_one_fallback_and_no_other_element_of_its_namespace() {
    let body = concat!(
        r#"<xi:include href="a.xml"><xi:fallback/><xi:fallback/><xi:other/></xi:include>"#,
        r#"<xi:include href="b.xml"><xi:fallback><xi:fallback/></xi:fallback></xi:include>"#,
    );
    assert_eq!(
        support::body_diagnostics(BEFORE_BODY, body),
        [
            (
                support::column(body, "<xi:fallback/><xi:other/>"),
                "xi:fallback is not allowed here in xi:include".to_owned()
            ),
            (
                support::column(body, "<xi:other/>"),
                "xi:other is not allowed here in xi:include".to_owned()
            ),
            (
                support::column(body, "<xi:fallback/></xi:fallback>"),
                "xi:fallback is not allowed here in xi:fallback".to_owned()
            ),
        ]
    );
}

#[test]
fn an_inclusion_is_rejected_where_the_xsd_does_not_admit_one() {
    let body = r#"<blockquote><xi:include href="quote.xml"/></blockquote>"#;
    assert_eq!(
        support::body_diagnostics(BEFORE_BODY, body),
        [(
            13,
            "xi:include is not allowed here in blockquote".to_owned()
        )]
    );
}
