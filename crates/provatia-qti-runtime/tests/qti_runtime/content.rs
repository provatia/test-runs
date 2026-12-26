//! The content a test session runs with: one that is not the session's, the
//! context its items declare, and an included section.

use std::collections::BTreeMap;

use provatia_qti::{
    AssessmentItem, AssessmentSection, AssessmentTest, Identifier, Single, VariableValue,
};
use provatia_qti_runtime::{
    Context, ImageFile, ImageSize, ItemContent, ItemImages, Move, RestoreError, Restored,
    TestContent, TestContentError, TestInputError, TestSession, TestSetup, image_files,
};

use serde_json::json;

use crate::support::{at, choice, individual, individual_with, key};

/// Reading a test with its section documents rejects one that includes
/// itself; a caller may build the content without that.
#[test]
fn a_section_document_that_includes_itself_gives_no_content() {
    let test = AssessmentTest::read(
        r#"<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="planets" title="Planets">
             <qti-test-part identifier="P1" navigation-mode="nonlinear" submission-mode="individual">
               <qti-assessment-section-ref identifier="MOONS" href="moons.xml"/>
             </qti-test-part>
           </qti-assessment-test>"#,
    )
    .expect("the test reads");
    let moons = AssessmentSection::read(
        r#"<qti-assessment-section xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="S" title="Moons" visible="true">
             <qti-assessment-section-ref identifier="MOONS" href="moons.xml"/>
           </qti-assessment-section>"#,
    )
    .expect("the section document reads");
    let reference = Identifier::from_static("MOONS");
    let sections = BTreeMap::from([(reference.clone(), moons)]);
    assert_eq!(
        TestContent::new(test, &sections, BTreeMap::new()).map(drop),
        Err(TestContentError::NestedInItself(reference))
    );
}

#[test]
fn an_input_with_content_that_is_not_the_sessions_is_rejected_and_changes_nothing() {
    let content = individual();
    let [i1, i2] =
        [1, 2].map(|n| format!(r#"<qti-assessment-item-ref identifier="I{n}" href="item.xml"/>"#));
    let first_only = individual_with(|test| test.replace(&i2, ""));
    let reordered =
        individual_with(|test| test.replace(&i1, "@").replace(&i2, &i1).replace('@', &i2));
    let mut session = TestSession::new(&content, at(0), 7);
    session.begin(&content, at(0)).expect("the item begins");
    session
        .respond(&content, at(1_000), &key("I1"), choice("A"))
        .expect("the response is recorded");
    let first = key("I1");
    let before = session.clone();
    let other = Err(TestInputError::OtherContent);
    assert_eq!(session.begin(&reordered, at(2_000)), other);
    assert_eq!(
        session.respond(&reordered, at(2_000), &first, choice("B")),
        other
    );
    assert_eq!(session.submit(&reordered, at(2_000), &first), other);
    assert_eq!(session.end_test(&reordered, at(2_000)), other);
    assert!(session.item_session(&reordered, &first).is_none());
    assert_eq!(session, before);

    session
        .navigate(&content, at(2_000), Move::To(key("I2")))
        .expect("the test has I2");
    let before = session.clone();
    assert!(session.position(&first_only).is_none());
    assert_eq!(session.begin(&first_only, at(3_000)), other);
    assert_eq!(
        session.respond(&first_only, at(3_000), &first, choice("B")),
        other
    );
    assert_eq!(
        session.navigate(&first_only, at(3_000), Move::Previous),
        other
    );
    assert_eq!(session.submit(&first_only, at(3_000), &first), other);
    assert_eq!(session.end_test(&first_only, at(3_000)), other);
    assert_eq!(session, before);
}

/// The context declarations of the test and of its items name `REGION`.
#[test]
fn an_item_takes_the_context_value_supplied_for_a_variable_it_declares() {
    let declare = |text: &str, base_type: &str, next: &str| {
        text.replacen(
            next,
            &format!(
                r#"<qti-context-declaration identifier="REGION" cardinality="single" base-type="{base_type}"/>{next}"#
            ),
            1,
        )
    };
    let content = |base_type: &str| {
        let test = individual_with(|test| declare(&test, "string", "<qti-outcome-declaration"));
        let item = declare(
            include_str!("../../../../conformance/fixtures/runtime/submission/individual/item.xml"),
            base_type,
            "<qti-response-declaration",
        );
        let items = ["I1", "I2"].map(|reference| {
            let item = AssessmentItem::read(&item).expect("the item reads");
            (Identifier::from_static(reference), item)
        });
        TestContent::new(test.test().clone(), &BTreeMap::new(), BTreeMap::from(items))
            .expect("the runtime runs the test")
    };
    let region = Identifier::from_static("REGION");
    let supplied = VariableValue::Single(Single::String("EU".to_owned()));
    let created = |content: &TestContent| {
        let setup = TestSetup {
            context: Context {
                variables: BTreeMap::from([(region.clone(), supplied.clone())]),
                ..Context::default()
            },
            ..TestSetup::new(3)
        };
        TestSession::with_setup(content, at(0), setup)
    };
    let same = content("string");
    let session = created(&same).expect("each declaration is of a string");
    let item = session
        .item_session(&same, &key("I1"))
        .expect("the test has I1");
    assert_eq!(item.variable(&region), Some(supplied.clone()));
    assert_eq!(
        created(&content("integer")).map(drop),
        Err(TestInputError::ContextVariable(region.clone())),
        "the items declare an integer"
    );
}

#[test]
fn a_test_session_gives_its_items_its_context_and_takes_only_declared_variables() {
    let content = individual_with(|test| {
        test.replacen(
            "<qti-outcome-declaration",
            r#"<qti-context-declaration identifier="REGION" cardinality="single" base-type="string"/>
               <qti-outcome-declaration"#,
            1,
        )
    });
    let region = Identifier::from_static("REGION");
    let string = |text: &str| VariableValue::Single(Single::String(text.to_owned()));
    let setup = |variables: BTreeMap<Identifier, VariableValue>| TestSetup {
        context: Context {
            candidate_identifier: Some("candidate-17".to_owned()),
            variables,
            ..Context::default()
        },
        ..TestSetup::new(3)
    };
    let session = TestSession::with_setup(
        &content,
        at(0),
        setup(BTreeMap::from([(region.clone(), string("EU"))])),
    )
    .expect("the test declares REGION");
    let first = key("I1");
    let item = session
        .item_session(&content, &first)
        .expect("the test has I1");
    assert_eq!(
        item.variable(&Identifier::from_static("QTI_CONTEXT")),
        Some(VariableValue::Record(vec![(
            Identifier::from_static("candidateIdentifier"),
            Single::String("candidate-17".to_owned())
        )]))
    );
    let mut saved = session.save();
    assert_eq!(
        TestSession::restore(&content, &saved, Restored::All).expect("the context restores"),
        session
    );
    let named = TestSession::with_setup(&content, at(0), setup(BTreeMap::new()))
        .expect("a context may supply no variable");
    assert_eq!(
        named.save().test["state"]["context"]["qtiContext"],
        saved.test["state"]["context"]["qtiContext"],
        "the candidate is held without a variable beside"
    );
    saved.test["state"]["context"]["values"] =
        json!({ "COHORT": { "single": { "string": "B2" } } });
    let undeclared = TestSession::restore(&content, &saved, Restored::All)
        .map(|_| ())
        .expect_err("no document declares COHORT");
    assert!(matches!(
        undeclared,
        RestoreError::UndeclaredVariable(variable) if variable.as_str() == "COHORT"
    ));
    saved.test["state"]["context"]["values"] = json!({ "REGION": { "single": { "integer": 1 } } });
    let mistyped = TestSession::restore(&content, &saved, Restored::All)
        .map(|_| ())
        .expect_err("REGION is a string");
    assert!(matches!(
        mistyped,
        RestoreError::MistypedVariable(variable) if variable == region
    ));
    let cohort = Identifier::from_static("COHORT");
    assert_eq!(
        TestSession::with_setup(
            &content,
            at(0),
            setup(BTreeMap::from([(cohort.clone(), string("B2"))]))
        )
        .map(|_| ()),
        Err(TestInputError::ContextVariable(cohort))
    );
    assert_eq!(
        TestSession::with_setup(
            &content,
            at(0),
            setup(BTreeMap::from([(
                region.clone(),
                VariableValue::Single(Single::Integer(1))
            )]))
        )
        .map(|_| ()),
        Err(TestInputError::ContextVariable(region)),
        "REGION is a string"
    );
}

/// A percentage of an area is of the image that takes the points of its
/// response, whose size its file gives.
#[test]
fn an_area_in_percentages_needs_the_image_file_of_its_graphic_interaction() {
    for (kind, body) in [
        (
            "select-point",
            r#"<qti-select-point-interaction response-identifier="RESPONSE" max-choices="1"><img src="mars.png" alt="Mars"/></qti-select-point-interaction>"#,
        ),
        (
            "position-object",
            r#"<qti-position-object-stage><img src="mars.png" alt="Mars"/><qti-position-object-interaction response-identifier="RESPONSE" max-choices="1"><img src="rover.png" alt="A rover"/></qti-position-object-interaction></qti-position-object-stage>"#,
        ),
    ] {
        let item = AssessmentItem::read(&format!(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="area" title="Mars" time-dependent="false">
                 <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="point"/>
                 <qti-item-body><p><img src="olympus.png" alt="Olympus Mons"/></p>{body}</qti-item-body>
                 <qti-response-processing><qti-response-condition><qti-response-if>
                   <qti-inside shape="rect" coords="0,0,50%,50%"><qti-variable identifier="RESPONSE"/></qti-inside>
                   <qti-exit-response/>
                 </qti-response-if></qti-response-condition></qti-response-processing>
               </qti-assessment-item>"#
        ))
        .unwrap_or_else(|error| panic!("{kind}: {error}"));
        let read: Vec<&str> = image_files(&item).into_iter().collect();
        assert_eq!(read, ["mars.png"], "{kind}");
        let file = |size| {
            let media_type = "image/png";
            ItemImages::from([("mars.png".to_owned(), ImageFile { media_type, size })])
        };
        let sized = file(Some(ImageSize {
            width: 400,
            height: 200,
        }));
        assert!(
            ItemContent::with_images(item.clone(), &file(None)).is_err(),
            "{kind}: the size of the image is not known"
        );
        ItemContent::with_images(item, &sized).unwrap_or_else(|error| panic!("{kind}: {error}"));
    }
}

#[test]
fn an_item_says_what_the_automata_of_its_patterns_take() {
    let bytes = |patterns: &[&str]| {
        let rules = patterns.iter().map(|pattern| {
            format!(
                r#"<qti-set-outcome-value identifier="NAMED"><qti-pattern-match pattern="{pattern}"><qti-variable identifier="RESPONSE"/></qti-pattern-match></qti-set-outcome-value>"#
            )
        });
        let item = AssessmentItem::read(&format!(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="name" title="Name" time-dependent="false">
                 <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>
                 <qti-outcome-declaration identifier="NAMED" cardinality="single" base-type="boolean"/>
                 <qti-template-declaration identifier="MASK" cardinality="single" base-type="string"/>
                 <qti-item-body><qti-extended-text-interaction response-identifier="RESPONSE"/></qti-item-body>
                 <qti-response-processing>{}</qti-response-processing>
               </qti-assessment-item>"#,
            rules.collect::<String>()
        ))
        .expect("the item reads");
        ItemContent::new(item)
            .expect("the runtime runs the item")
            .pattern_bytes()
    };
    let one = bytes(&[r"\p{L}{1,20}"]);
    assert!(one > 250_000, "{one}");
    assert_eq!(bytes(&[r"\p{L}{1,20}", "{MASK}", r"\p{L}{1,20}"]), 2 * one);
    assert_eq!(bytes(&["{MASK}"]), 0);
}
