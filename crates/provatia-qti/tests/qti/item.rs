//! Assessment items read into their model: the choice fixtures of the
//! conformance suite and the items of the planets package.

use provatia_qti::content::{
    Block, BlockInteraction, BlockStatic, ChoiceAttributes, ChoiceInteraction, CommonAttributes,
    Flow, FlowStatic, HtmlBlock, HtmlInline, Inline, Length, Prompt, SimpleChoice,
};
use provatia_qti::expression::Expression;
use provatia_qti::{
    AssessmentItem, AssessmentSection, AssessmentStimulus, AssessmentTest, BaseType, Cardinality,
    CorrectResponse, DocumentError, ExtensionAttribute, ExtensionElement, ExtensionNode,
    Identifier, ItemBody, Lexical, Location, MAX_DIAGNOSTICS_REPORTED, MAX_QUOTED_BYTES,
    OutcomeDeclaration, ResponseDeclaration, ResponseProcessing, ResponseRule, SetValue, Single,
    Value,
};

use crate::support;

const SINGLE: &str = "conformance/fixtures/runtime/choice/single-selection/item.xml";
const MULTIPLE: &str = "conformance/fixtures/runtime/choice/multiple-selection/item.xml";
const MATCH_CORRECT: &str =
    "https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/match_correct.xml";

fn identifier_value(text: &'static str) -> Value {
    Value {
        field_identifier: None,
        base_type: None,
        value: Lexical::new(Single::Identifier(Identifier::from_static(text))),
    }
}

fn choice(choice_identifier: &'static str, text: &str) -> SimpleChoice {
    SimpleChoice {
        choice: ChoiceAttributes {
            identifier: Identifier::from_static(choice_identifier),
            template_identifier: None,
            show_hide: None,
        },
        fixed: None,
        attributes: CommonAttributes::default(),
        content: vec![FlowStatic::Inline(Inline::Text(text.to_owned()))],
        location: Location::default(),
    }
}

fn item(
    item_identifier: &'static str,
    title: &str,
    cardinality: Cardinality,
    correct: &[&'static str],
    prompt: &str,
    max_choices: u64,
    choices: Vec<SimpleChoice>,
) -> AssessmentItem {
    AssessmentItem {
        identifier: Identifier::from_static(item_identifier),
        title: title.to_owned(),
        label: None,
        xml_lang: None,
        tool_name: None,
        tool_version: None,
        adaptive: Some(Lexical::new(false)),
        time_dependent: Lexical::new(false),
        extensions: Vec::new(),
        context_declarations: Vec::new(),
        response_declarations: vec![ResponseDeclaration {
            identifier: Identifier::from_static("RESPONSE"),
            cardinality,
            base_type: Some(BaseType::Identifier),
            default_value: None,
            correct_response: Some(CorrectResponse {
                interpretation: None,
                values: correct.iter().copied().map(identifier_value).collect(),
            }),
            mapping: None,
            area_mapping: None,
            location: Location::default(),
        }],
        outcome_declarations: vec![OutcomeDeclaration {
            identifier: Identifier::from_static("SCORE"),
            cardinality: Cardinality::Single,
            base_type: Some(BaseType::Float),
            view: None,
            interpretation: None,
            long_interpretation: None,
            normal_maximum: None,
            normal_minimum: None,
            mastery_value: None,
            external_scored: None,
            variable_identifier_ref: None,
            default_value: None,
            lookup_table: None,
            location: Location::default(),
        }],
        template_declarations: Vec::new(),
        template_processing: None,
        stimulus_refs: Vec::new(),
        companion_materials_info: None,
        stylesheets: Vec::new(),
        item_body: Some(ItemBody {
            id: None,
            class: None,
            xml_lang: None,
            label: None,
            dir: None,
            data_catalog_idref: None,
            content: vec![Block::Interaction(BlockInteraction::Choice(Box::new(
                ChoiceInteraction {
                    response_identifier: Identifier::from_static("RESPONSE"),
                    shuffle: None,
                    max_choices: Some(Lexical::new(max_choices)),
                    min_choices: None,
                    orientation: None,
                    data_min_selections_message: None,
                    data_max_selections_message: None,
                    attributes: CommonAttributes::default(),
                    prompt: Some(Prompt {
                        attributes: CommonAttributes::default(),
                        content: vec![FlowStatic::Inline(Inline::Text(prompt.to_owned()))],
                    }),
                    choices,
                    location: Location::default(),
                },
            )))],
        }),
        catalog_info: None,
        response_processing: Some(ResponseProcessing {
            template: Some(MATCH_CORRECT.to_owned()),
            template_location: None,
            rules: Vec::new(),
            location: Location::default(),
        }),
        modal_feedbacks: Vec::new(),
    }
}

/// qti/content-model#Item document
#[test]
fn single_selection_item_reads_into_its_model() {
    let expected = item(
        "choice-single-selection",
        "Red planet",
        Cardinality::Single,
        &["ChoiceB"],
        "Which planet is known as the red planet?",
        1,
        vec![
            choice("ChoiceA", "Venus"),
            choice("ChoiceB", "Mars"),
            choice("ChoiceC", "Jupiter"),
        ],
    );
    assert_eq!(
        AssessmentItem::read(&support::document(SINGLE)).expect("the item reads"),
        expected
    );
}

/// qti/content-model#Item document
#[test]
fn multiple_selection_item_reads_into_its_model() {
    let expected = item(
        "choice-multiple-selection",
        "Gas giants",
        Cardinality::Multiple,
        &["ChoiceA", "ChoiceC"],
        "Which two of these planets are gas giants?",
        2,
        vec![
            choice("ChoiceA", "Jupiter"),
            choice("ChoiceB", "Mars"),
            choice("ChoiceC", "Saturn"),
            choice("ChoiceD", "Venus"),
        ],
    );
    let read = AssessmentItem::read(&support::document(MULTIPLE)).expect("the item reads");
    assert_eq!(read, expected);
    let Some(ItemBody { content, .. }) = &read.item_body else {
        panic!("the item has a body")
    };
    let Block::Interaction(BlockInteraction::Choice(interaction)) = &content[0] else {
        panic!("the body holds the interaction")
    };
    assert_eq!(
        (
            interaction.max_choices(),
            interaction.min_choices.as_ref(),
            interaction.shuffles()
        ),
        (2, None, false)
    );
}

#[test]
fn locations_point_at_the_elements_read() {
    let read = AssessmentItem::read(&support::document(SINGLE)).expect("the item reads");
    let position = read.response_declarations[0]
        .location
        .position()
        .expect("the declaration was read from the document");
    assert_eq!((position.line(), position.column()), (5, 3));
}

#[test]
fn an_item_reads_its_stylesheet_and_image() {
    let item = AssessmentItem::read(&support::document("content/planets/items/item-1.xml"))
        .expect("the item reads");
    assert_eq!(item.stylesheets[0].href, "../styles/planets.css");
    assert_eq!(item.stylesheets[0].mime_type.as_str(), "text/css");
    let Some(ItemBody { content, .. }) = &item.item_body else {
        panic!("the item has a body")
    };
    let Block::Static(BlockStatic::Html(HtmlBlock::Div(div))) = &content[0] else {
        panic!("the body starts with a div")
    };
    assert_eq!(div.attributes.class.as_deref(), Some("backdrop"));
    let image = div.content.iter().find_map(|flow| match flow {
        Flow::Block(Block::Static(BlockStatic::Html(HtmlBlock::P(p)))) => {
            p.content.iter().find_map(|inline| match inline {
                Inline::Html(HtmlInline::Img(img)) => Some(img),
                _ => None,
            })
        }
        _ => None,
    });
    let image = image.expect("the item has an image");
    assert_eq!(
        (image.src.as_str(), image.width.as_ref().map(Length::as_str)),
        ("../images/mars.png", Some("160"))
    );
}

#[test]
fn an_interaction_in_a_prompt_or_a_choice_is_rejected() {
    const NESTED: &str = r#"<qti-choice-interaction response-identifier="RESPONSE"><qti-simple-choice identifier="B">Venus</qti-simple-choice></qti-choice-interaction>"#;
    for (prompt, choice, parent) in [
        (NESTED, "Mars", "qti-prompt"),
        ("Choose one.", NESTED, "qti-simple-choice"),
    ] {
        let before = format!(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="Planets" time-dependent="false"><qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"/><qti-item-body><qti-choice-interaction response-identifier="RESPONSE"><qti-prompt>{prompt}</qti-prompt><qti-simple-choice identifier="A">{choice}"#
        );
        let item = format!(
            "{before}</qti-simple-choice></qti-choice-interaction></qti-item-body></qti-assessment-item>"
        );
        assert_eq!(
            support::diagnostics(AssessmentItem::read(&item)),
            [format!(
                "1:{}: qti-choice-interaction is not allowed here in {parent}",
                support::column(&item, NESTED)
            )]
        );
    }
}

/// qti/content-model#Item of QTI 2.1
#[test]
fn a_document_of_qti_2_is_told_by_its_version() {
    for (namespace, version) in [
        ("http://www.imsglobal.org/xsd/imsqti_v2p1", "2.1"),
        (
            "http://www.imsglobal.org/xsd/apip/apipv1p0/qtiitem/imsqti_v2p2",
            "2.2",
        ),
    ] {
        let document = format!(r#"<assessmentItem xmlns="{namespace}" identifier="mars"/>"#);
        let error = AssessmentItem::read(&document).expect_err("only QTI 3 is read");
        assert_eq!(
            error.to_string(),
            format!(
                "1:1: this is a QTI {version} document, and Provatia reads QTI 3: convert it to QTI 3 first"
            )
        );
    }
}

/// qti/content-model#More than a hundred violations
#[test]
fn a_document_with_more_violations_than_are_reported_counts_the_rest() {
    let declarations: Vec<String> = (0..150)
        .map(|index| {
            format!(
                "<qti-outcome-declaration identifier=\"O{index}\" cardinality=\"single\" color=\"red\"/>"
            )
        })
        .collect();
    let declarations = format!("\n{}", declarations.join("\n"));
    let error = AssessmentItem::read(&format!(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="Planets" time-dependent="false">{declarations}</qti-assessment-item>"#
    ))
    .expect_err("the declarations carry an unknown attribute");
    assert_eq!(MAX_DIAGNOSTICS_REPORTED, 100);
    assert_eq!((error.diagnostics().len(), error.omitted()), (100, 50));
    for (index, diagnostic) in error.diagnostics().iter().enumerate() {
        assert_eq!(
            diagnostic.to_string(),
            format!(
                "{}:{}: qti-outcome-declaration does not allow the attribute color",
                index + 2,
                62 + index.to_string().len()
            )
        );
    }
    assert!(
        error
            .to_string()
            .ends_with("\n50 more violations were found"),
        "{error}"
    );
}

/// qti/content-model#Title too long
#[test]
fn a_document_has_a_title_of_at_most_1024_characters() {
    let longest = "é".repeat(1_024);
    let longer = format!("{longest}é");
    let root = |name: &str, title: &str, rest: &str| {
        format!(
            r#"<{name} xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="a" title="{title}" {rest}</{name}>"#
        )
    };
    let item = |title: &str| {
        let item = root("qti-assessment-item", title, r#"time-dependent="false">"#);
        AssessmentItem::read(&item).map(drop)
    };
    let stimulus = |title: &str| {
        let rest = "><qti-stimulus-body><p>Mars</p></qti-stimulus-body>";
        AssessmentStimulus::read(&root("qti-assessment-stimulus", title, rest)).map(drop)
    };
    let section = |title: &str| {
        let section = root("qti-assessment-section", title, r#"visible="true">"#);
        AssessmentSection::read(&section).map(drop)
    };
    let test = |title: &str| {
        let rest = r#"><qti-test-part identifier="P" navigation-mode="linear"
            submission-mode="individual"><qti-assessment-section identifier="S" title="S"
            visible="true"/></qti-test-part>"#;
        AssessmentTest::read(&root("qti-assessment-test", title, rest)).map(drop)
    };
    for (name, read) in [
        ("item", &item as &dyn Fn(&str) -> Result<(), DocumentError>),
        ("stimulus", &stimulus),
        ("section", &section),
        ("test", &test),
    ] {
        read(&longest).unwrap_or_else(|error| panic!("{name}: {error}"));
        let refused = read(&longer).expect_err("the title is beyond the limit");
        assert_eq!(
            refused.to_string(),
            format!("1:1: the title of qti-assessment-{name} has more than 1024 characters")
        );
    }
}

/// qti/content-model#Value longer than a kilobyte
#[test]
fn a_diagnostic_quotes_the_first_kilobyte_of_a_long_value() {
    let long = "x".repeat(1_000_000);
    let error = AssessmentItem::read(&format!(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="Planets" time-dependent="{long}"><qti-item-body><p>Mars</p></qti-item-body></qti-assessment-item>"#
    ))
    .expect_err("time-dependent is a boolean");
    assert_eq!(
        error.to_string(),
        format!(
            "1:105: attribute time-dependent of qti-assessment-item is \"{}…\"; expected true, \
             false, 1, or 0",
            &long[..MAX_QUOTED_BYTES]
        )
    );
}

#[test]
fn each_value_a_diagnostic_quotes_is_cut() {
    let long = "x".repeat(100_000);
    let item = |declarations: &str, body: &str| {
        format!(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="Planets" time-dependent="false">{declarations}<qti-item-body>{body}</qti-item-body></qti-assessment-item>"#
        )
    };
    let string =
        r#"<qti-response-declaration identifier="R" cardinality="single" base-type="string"/>"#;
    // A number is quoted as written, however many zeros it begins with.
    let zeros = "0".repeat(100_000);
    let processed = |expression: &str| {
        format!(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="Planets" time-dependent="false">{string}<qti-outcome-declaration identifier="O" cardinality="single" base-type="boolean"/><qti-response-processing><qti-set-outcome-value identifier="O">{expression}</qti-set-outcome-value></qti-response-processing></qti-assessment-item>"#
        )
    };
    let documents = [
        item(
            &format!(
                r#"<qti-outcome-declaration identifier="O" cardinality="single" base-type="float" normal-maximum="1" mastery-value="{zeros}2"/>"#
            ),
            "<p>Mars</p>",
        ),
        item(
            r#"<qti-response-declaration identifier="R" cardinality="multiple" base-type="identifier"/>"#,
            &format!(
                r#"<qti-choice-interaction response-identifier="R" max-choices="1" min-choices="{zeros}2"><qti-simple-choice identifier="A">Mars</qti-simple-choice></qti-choice-interaction>"#
            ),
        ),
        item(
            r#"<qti-response-declaration identifier="R" cardinality="single" base-type="float"/>"#,
            &format!(
                r#"<qti-slider-interaction response-identifier="R" lower-bound="{zeros}2" upper-bound="1"/>"#
            ),
        ),
        processed(&format!(
            r#"<qti-inside shape="circle" coords="50%,50%,{zeros}1"><qti-base-value base-type="point">1 1</qti-base-value></qti-inside>"#
        )),
        processed(&format!(
            r#"<qti-equal tolerance-mode="absolute" tolerance="-{zeros}1"><qti-null/><qti-null/></qti-equal>"#
        )),
        item("", &format!("<p>&{long};</p>")),
        item("", &format!(r#"<p class="&{long};">Mars</p>"#)),
        item("", &format!("<p>&#x{long};</p>")),
        item("", &format!("<p>Mars</p{long}>")),
        item("", &format!("<{long}:p>Mars</{long}:p>")),
        item("", &format!(r#"<p dir="{long}">Mars</p>"#)),
        item("", &format!(r#"<p aria-labelledby="{long}">Mars</p>"#)),
        item(
            "",
            &format!(r#"<p><a href="javascript:{long}">Mars</a></p>"#),
        ),
        item(
            "",
            &format!(
                r#"<p><math xmlns="http://www.w3.org/1998/Math/MathML" display="{long}"><mi>x</mi></math></p>"#
            ),
        ),
        item(
            string,
            &format!(
                r#"<p><qti-text-entry-interaction response-identifier="R" pattern-mask="{long}"/></p>"#
            ),
        ),
        item(
            &format!(
                r#"<qti-response-declaration identifier="R" cardinality="single" base-type="integer"><qti-mapping default-value="0"><qti-map-entry map-key="{long}" mapped-value="1"/></qti-mapping></qti-response-declaration>"#
            ),
            "<p>Mars</p>",
        ),
        item(
            &format!(
                r#"<qti-outcome-declaration identifier="O" cardinality="single" base-type="integer"><qti-default-value><qti-value>{long}</qti-value></qti-default-value></qti-outcome-declaration>"#
            ),
            "<p>Mars</p>",
        ),
    ];
    for document in documents {
        let error = AssessmentItem::read(&document).expect_err("a value is invalid");
        for diagnostic in error.diagnostics() {
            let message = diagnostic.message();
            assert!(
                message.len() < 2 * MAX_QUOTED_BYTES && message.contains('…'),
                "{message}"
            );
        }
    }
}

#[test]
fn the_earliest_violations_are_reported_whatever_order_they_are_found_in() {
    // Reading reports the attribute of each declaration, and validation,
    // which follows it, the repeated identifier on line 3.
    let declarations: Vec<String> = (0..150)
        .map(|index| {
            let identifier = index.max(1) - 1;
            format!(
                "<qti-outcome-declaration identifier=\"O{identifier}\" cardinality=\"single\" color=\"red\"/>"
            )
        })
        .collect();
    let declarations = format!("\n{}", declarations.join("\n"));
    let error = AssessmentItem::read(&format!(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="Planets" time-dependent="false">{declarations}</qti-assessment-item>"#
    ))
    .expect_err("the declarations carry an unknown attribute");
    let lines: Vec<usize> = error
        .diagnostics()
        .iter()
        .map(|diagnostic| diagnostic.position().line())
        .collect();
    assert_eq!(lines[..4], [2, 3, 3, 4]);
    assert_eq!(
        error.diagnostics()[1].to_string(),
        "3:1: qti-outcome-declaration has the identifier O0, which the qti-outcome-declaration \
         at 2:1 already has; it must be unique among the item's variables"
    );
    assert_eq!((lines.len(), error.omitted()), (100, 51));
}

/// qti/content-model#Schema instance attribute below the root
#[test]
fn a_schema_instance_attribute_is_rejected_below_the_root() {
    let item = r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"
    xsi:schemaLocation="http://www.imsglobal.org/xsd/imsqtiasi_v3p0 imsqti_asiv3p0p1_v1p0.xsd"
    identifier="i" title="Planets" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"
      xsi:type="identifier"/>
  <qti-response-declaration identifier="SECOND" cardinality="single" base-type="identifier"
      xsi:schemaLocation="a b"/>
</qti-assessment-item>"#;
    assert_eq!(
        support::diagnostics(AssessmentItem::read(item)),
        [
            "6:7: qti-response-declaration does not allow the attribute xsi:type",
            "8:7: qti-response-declaration does not allow the attribute xsi:schemaLocation",
        ]
    );
}

/// qti/content-model#Entity declared in the document type
#[test]
fn an_entity_the_document_type_declares_is_rejected() {
    let item = r#"<!DOCTYPE qti-assessment-item [<!ENTITY planet "Mars">]>
<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    identifier="i" title="Planets" time-dependent="false">
  <qti-item-body><p>The red &planet;</p></qti-item-body>
</qti-assessment-item>"#;
    assert_eq!(
        AssessmentItem::read(item)
            .expect_err("the body refers to an entity the reader does not expand")
            .to_string(),
        "4:29: undefined entity &planet;"
    );
}

/// qti/content-model#Values no delivery can use
///
/// The test of interpretations INT-086, INT-088, INT-089, and INT-094 of the
/// conformance suite.
#[test]
fn values_no_delivery_can_use_are_rejected_where_they_are_written() {
    let item = r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="Mars" time-dependent="false">
  <qti-response-declaration identifier="PLACE" cardinality="single" base-type="identifier"/>
  <qti-response-declaration identifier="LEVEL" cardinality="single" base-type="float"/>
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="integer"/>
  <qti-stylesheet href="mars.css" type="text/ css"/>
  <qti-item-body>
    <qti-hotspot-interaction response-identifier="PLACE"><img src="mars.png" alt="Mars"/>
      <qti-hotspot-choice identifier="A" shape="circle" coords="1,2,2147483648"/>
    </qti-hotspot-interaction>
    <qti-slider-interaction response-identifier="LEVEL" lower-bound="0" upper-bound="10" step="0"/>
  </qti-item-body>
  <qti-response-processing>
    <qti-set-outcome-value identifier="SCORE">
      <qti-random-integer min="0" max="9223372036854775808"/>
    </qti-set-outcome-value>
  </qti-response-processing>
</qti-assessment-item>"#;
    assert_eq!(
        support::diagnostics(AssessmentItem::read(item)),
        [
            r#"5:35: attribute type of qti-stylesheet is "text/ css"; expected a media type such as text/css"#,
            r#"8:57: attribute coords of qti-hotspot-choice is "1,2,2147483648"; expected 3, 4, or an even number of at least 6 comma-separated lengths, each digits of at most 2147483647 with an optional %"#,
            r#"10:90: attribute step of qti-slider-interaction is "0"; expected a number greater than 0"#,
            r#"14:35: attribute max of qti-random-integer is "9223372036854775808"; expected an integer, or the identifier of a variable"#,
        ]
    );
}

#[test]
fn an_item_body_holds_at_least_one_block() {
    let item = r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    identifier="i" title="Planets" time-dependent="false">
  <qti-item-body/>
</qti-assessment-item>"#;
    assert_eq!(
        AssessmentItem::read(item)
            .expect_err("the body is empty")
            .to_string(),
        "3:3: qti-item-body needs at least one block of content"
    );
}

/// The test of interpretation INT-022 of the conformance suite.
#[test]
fn a_value_of_base_type_file_is_rejected() {
    let item = r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    identifier="i" title="Report" time-dependent="false">
  <qti-response-declaration identifier="REPORT" cardinality="single" base-type="file">
    <qti-correct-response><qti-value>report.pdf</qti-value></qti-correct-response>
  </qti-response-declaration>
</qti-assessment-item>"#;
    assert_eq!(
        AssessmentItem::read(item)
            .expect_err("the correct response is a file")
            .to_string(),
        "4:27: qti-value of base type file is \"report.pdf\"; expected no value: a file cannot \
         be written as the text of a value (interpretation INT-022)"
    );
}

#[test]
fn a_custom_operator_keeps_the_vendor_elements_after_its_operands() {
    let item = r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    xmlns:v="urn:example:vendor" identifier="i" title="Planets" time-dependent="false">
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
  <qti-response-processing>
    <qti-set-outcome-value identifier="SCORE">
      <qti-custom-operator class="org.example.Cas">
        <qti-base-value base-type="float">1</qti-base-value>
        <v:engine version="2">maxima</v:engine>
      </qti-custom-operator>
    </qti-set-outcome-value>
  </qti-response-processing>
</qti-assessment-item>"#;
    let read = AssessmentItem::read(item).expect("the item reads");
    let Some(ResponseProcessing { rules, .. }) = &read.response_processing else {
        panic!("the item has response processing");
    };
    let [
        ResponseRule::SetOutcomeValue(SetValue {
            expression: Expression::CustomOperator(custom),
            ..
        }),
    ] = rules.as_slice()
    else {
        panic!("the rule sets SCORE to the custom operator");
    };
    assert_eq!(
        custom.content,
        [ExtensionElement {
            namespace: Some("urn:example:vendor".into()),
            name: "engine".to_owned(),
            attributes: vec![ExtensionAttribute {
                namespace: None,
                name: "version".to_owned(),
                value: "2".to_owned(),
            }],
            content: vec![ExtensionNode::Text("maxima".to_owned())],
            location: Location::default(),
        }]
    );
    assert_eq!(AssessmentItem::read(&read.to_xml()), Ok(read));
    let misplaced = item
        .replace(r#"<v:engine version="2">maxima</v:engine>"#, "")
        .replace(
            r#"<qti-custom-operator class="org.example.Cas">"#,
            r#"<qti-custom-operator class="org.example.Cas"><v:engine/>"#,
        );
    assert_eq!(
        AssessmentItem::read(&misplaced)
            .expect_err("an operand follows the vendor element")
            .to_string(),
        "7:9: qti-base-value is not allowed here in qti-custom-operator"
    );
}
