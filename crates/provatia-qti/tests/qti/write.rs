//! Writing: the documents of the conformance fixtures and the planets package
//! pass the round-trip check, and content nested as deep as reading allows
//! is written so that it reads again.

use provatia_qti::xml::MAX_DEPTH;
use provatia_qti::{AssessmentItem, AssessmentTest};

use crate::support;

const ITEMS: [&str; 7] = [
    "conformance/fixtures/runtime/choice/single-selection/item.xml",
    "conformance/fixtures/runtime/choice/multiple-selection/item.xml",
    "conformance/fixtures/runtime/response-processing/wrong-response/item.xml",
    "conformance/fixtures/runtime/outcome-processing/total-score/item.xml",
    "content/planets/items/item-1.xml",
    "content/planets/items/item-2.xml",
    "content/planets/items/item-3.xml",
];

const TESTS: [&str; 2] = [
    "conformance/fixtures/runtime/outcome-processing/total-score/test.xml",
    "content/planets/test.xml",
];

/// An item whose body holds `data-*` attributes on HTML, an interaction, its
/// prompt, and its choices, and text mixed with inline elements in each.
const MIXED: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="mixed" title="Mixed content" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"/>
  <qti-item-body>
    <div class="stem" data-source="planets" data-level="2">Read this. <img src="olympus.png" alt="Olympus Mons" data-scale="1:1000"/> It is <img src="mars.png" alt="Mars" width="40"/> tall.
      <p data-role="question">Which planet has <img src="tharsis.png" alt="Tharsis" data-region="north"/> the <em data-tone="strong">tallest</em> volcano?</p>
    </div>
    <qti-choice-interaction response-identifier="RESPONSE" data-max-selections-message="Choose one planet" data-layout="row">
      <qti-prompt data-hint="one">Choose <img src="hint.png" alt="A hint"/> one.</qti-prompt>
      <qti-simple-choice identifier="A" data-color="red">Mars <img src="red.png" alt="Red"/> the red planet</qti-simple-choice>
      <qti-simple-choice identifier="B" data-color="yellow">Venus</qti-simple-choice>
    </qti-choice-interaction>
  </qti-item-body>
</qti-assessment-item>
"#;

/// An item whose prompt holds a paragraph, as the QTI 3.0.1 XSD allows.
const PROMPT_PARAGRAPH: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="prompt-paragraph" title="Red planet" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"/>
  <qti-item-body>
    <qti-choice-interaction response-identifier="RESPONSE">
      <qti-prompt><p>Choose <em>one</em>.</p></qti-prompt>
      <qti-simple-choice identifier="A">Mars</qti-simple-choice>
      <qti-simple-choice identifier="B">Venus</qti-simple-choice>
    </qti-choice-interaction>
  </qti-item-body>
</qti-assessment-item>
"#;

/// qti/content-model#Read, write, read
/// qti/content-model#Output is schema-valid
#[test]
fn item_documents_round_trip() {
    let written: Vec<(&str, String)> = ITEMS
        .iter()
        .map(|path| {
            (
                *path,
                support::round_trip(
                    path,
                    &support::document(path),
                    AssessmentItem::read,
                    AssessmentItem::to_xml,
                ),
            )
        })
        .collect();
    support::validate(&written);
}

/// qti/content-model#Read, write, read
/// qti/content-model#Output is schema-valid
#[test]
fn assessment_test_documents_round_trip() {
    let written: Vec<(&str, String)> = TESTS
        .iter()
        .map(|path| {
            (
                *path,
                support::round_trip(
                    path,
                    &support::document(path),
                    AssessmentTest::read,
                    AssessmentTest::to_xml,
                ),
            )
        })
        .collect();
    support::validate(&written);
}

/// qti/content-model#Vendor's attribute that no schema declares
/// qti/content-model#Vendor's element that no schema declares
/// qti/content-model#Address that is not a URI
/// qti/content-model#Prefix of a role that nothing declares
/// qti/content-model#Name of letters that XML admits since its fifth edition
/// qti/content-model#Number in a match table
#[test]
fn what_reading_leaves_to_a_validator_is_written_as_read() {
    const TEST: &str = r#"<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="t" title="t"><qti-test-part identifier="p" navigation-mode="linear" submission-mode="individual"><qti-assessment-section identifier="s" title="s" visible="true"><qti-selection select="1" xmlns:v="urn:example:vendor" v:seed="4"/><qti-assessment-item-ref identifier="i" href="i.xml"/></qti-assessment-section></qti-test-part></qti-assessment-test>"#;
    support::round_trip(
        "the vendor's attribute",
        TEST,
        AssessmentTest::read,
        AssessmentTest::to_xml,
    );
    for (name, before_body, body) in [
        (
            "the vendor's element",
            r#"<qti-companion-materials-info><qti-physical-material>A globe of Mars</qti-physical-material><v:notes xmlns:v="urn:example:vendor"/></qti-companion-materials-info>"#,
            "<p>Mars</p>",
        ),
        (
            "the number",
            r#"<qti-outcome-declaration identifier="SCALED" cardinality="single" base-type="float"><qti-match-table><qti-match-table-entry source-value="1" target-value="0.5"/></qti-match-table></qti-outcome-declaration>"#,
            "<p>Mars</p>",
        ),
        (
            "the address",
            "",
            r#"<p><a href="planets/100%.html">Mars</a></p>"#,
        ),
        ("the name", "", r#"<p id="ꦗꦮ">Mars</p>"#),
        (
            "the role",
            "",
            r#"<p><speak xmlns="http://www.w3.org/2001/10/synthesis" version="1.1" xml:lang="en"><token role="pos:noun">Mars</token></speak></p>"#,
        ),
    ] {
        let item = format!(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="t" time-dependent="false">{before_body}<qti-item-body>{body}</qti-item-body></qti-assessment-item>"#
        );
        support::round_trip(name, &item, AssessmentItem::read, AssessmentItem::to_xml);
    }
}

/// qti/content-model#Equivalent output
#[test]
fn data_attributes_and_mixed_text_are_written_as_read() {
    let written = support::round_trip(
        "the mixed-content item",
        MIXED,
        AssessmentItem::read,
        AssessmentItem::to_xml,
    );
    support::validate(&[("the mixed-content item", written)]);
}

#[test]
fn a_prompt_holding_a_paragraph_is_written_as_read() {
    let written = support::round_trip(
        "the item whose prompt holds a paragraph",
        PROMPT_PARAGRAPH,
        AssessmentItem::read,
        AssessmentItem::to_xml,
    );
    support::validate(&[("the item whose prompt holds a paragraph", written)]);
}

#[test]
fn content_nested_to_the_limit_reads_and_writes() {
    const START: &str = r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="t" time-dependent="false"><qti-item-body>"#;
    let item = |divs: usize| {
        let (open, close) = ("<div>".repeat(divs), "</div>".repeat(divs));
        format!("{START}{open}{close}</qti-item-body></qti-assessment-item>")
    };
    // The item and its body are the first two levels.
    let divs = MAX_DEPTH - 2;
    let read = AssessmentItem::read(&item(divs)).expect("the item reads");
    assert_eq!(AssessmentItem::read(&read.to_xml()), Ok(read));
    assert_eq!(
        support::diagnostics(AssessmentItem::read(&item(divs + 1))),
        [format!(
            "1:{}: the document nests elements deeper than {MAX_DEPTH} levels",
            START.len() + divs * "<div>".len() + 1
        )]
    );
}

#[test]
fn a_namespace_is_declared_once_where_it_is_in_scope() {
    const START: &str = r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="t" time-dependent="false"><qti-response-declaration identifier="R" cardinality="single" base-type="string"/><qti-item-body><qti-custom-interaction response-identifier="R""#;
    const END: &str = "</qti-custom-interaction></qti-item-body></qti-assessment-item>";
    // Elements of two namespaces by turns, nested as deep as reading allows,
    // inside an element with an attribute of each of 40 others: written with a
    // declaration on each element, they would put more namespace declarations in
    // scope than reading allows.
    let pairs = (MAX_DEPTH - 4) / 2;
    let each = |part: fn(usize) -> String| (0..40).map(part).collect::<String>();
    let item = format!(
        "{START} xmlns:v='urn:example:v' xmlns:w='urn:example:w'{}><v:all{}>{}{}</v:all>{END}",
        each(|index| format!(" xmlns:n{index}='urn:example:{index}'")),
        each(|index| format!(" n{index}:weight='1'")),
        "<w:part v:of='1'><v:part>".repeat(pairs),
        "</v:part></w:part>".repeat(pairs),
    );
    let read = AssessmentItem::read(&item).expect("the item reads");
    let written = read.to_xml();
    assert_eq!(AssessmentItem::read(&written), Ok(read));
    // One declaration for each of the 42 namespaces, and that of `xsi`.
    assert_eq!(written.matches("xmlns:").count(), 43, "{written}");
}

#[test]
fn an_element_of_the_xml_namespace_is_written_with_its_prefix() {
    let item = r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="t" time-dependent="false"><qti-response-declaration identifier="R" cardinality="single" base-type="string"/><qti-item-body><qti-custom-interaction response-identifier="R"><xml:note xml:space="preserve"/></qti-custom-interaction></qti-item-body></qti-assessment-item>"#;
    let read = AssessmentItem::read(item).expect("the item reads");
    assert_eq!(AssessmentItem::read(&read.to_xml()), Ok(read));
}

#[test]
fn the_comparison_detects_a_change_the_model_would_not_show() {
    let input = support::document("content/planets/items/item-1.xml");
    let changed_text = input.replace("Which planet", "Which  planet");
    assert_eq!(
        support::equivalent(&input, &changed_text),
        Err(r#"/qti-assessment-item/qti-item-body/div/qti-choice-interaction/qti-prompt: expected Text("Which planet is known as the red planet?"), found Text("Which  planet is known as the red planet?")"#.to_owned())
    );
    let changed_attribute = input.replace("width=\"160\"", "width=\"161\"");
    assert!(
        support::equivalent(&input, &changed_attribute).is_err_and(|difference| difference
            .starts_with("/qti-assessment-item/qti-item-body/div/p/img: expected attributes")),
    );
    let reindented = input.replace(
        "\n  <qti-outcome-declaration",
        "\n\n      <qti-outcome-declaration",
    );
    assert_eq!(support::equivalent(&input, &reindented), Ok(()));
}
