//! The content a test session runs with: one that presents no item, one that
//! is not the session's, the context its items declare, and an included
//! section.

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

/// qti/test-processing#Test whose only section references no item
#[test]
fn a_test_that_presents_no_item_has_no_content_and_so_no_session() {
    let test = AssessmentTest::read(
        r#"<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="empty" title="Empty">
             <qti-test-part identifier="P1" navigation-mode="nonlinear" submission-mode="individual">
               <qti-assessment-section identifier="S1" title="Empty" visible="true"/>
             </qti-test-part>
           </qti-assessment-test>"#,
    )
    .expect("the test reads");
    assert_eq!(
        TestContent::new(test, &BTreeMap::new(), BTreeMap::new()).map(drop),
        Err(TestContentError::NoItems)
    );
}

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
    let [i1, i2] = [1, 2]
        .map(|n| format!(r#"<qti-assessment-item-ref identifier="I{n}" href="item-{n}.xml"/>"#));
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
            include_str!(
                "../../../../conformance/fixtures/runtime/submission/individual/item-1.xml"
            ),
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
            seed: 3,
            context: Context {
                variables: BTreeMap::from([(region.clone(), supplied.clone())]),
                ..Context::default()
            },
            additional_time: None,
            unit_additional_time: BTreeMap::new(),
            exposure: None,
            part_schedule: BTreeMap::new(),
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
        seed: 3,
        context: Context {
            candidate_identifier: Some("candidate-17".to_owned()),
            variables,
            ..Context::default()
        },
        additional_time: None,
        unit_additional_time: BTreeMap::new(),
        exposure: None,
        part_schedule: BTreeMap::new(),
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

/// The reference `M` includes a section document whose section is `S2`, so
/// its item is in both, and what limits either limits the item.
#[test]
fn an_item_of_an_included_section_is_in_the_section_and_in_its_reference() {
    let test = AssessmentTest::read(
        &include_str!("../../../../conformance/fixtures/runtime/submission/individual/test.xml")
            .replace(
                r#"<qti-assessment-item-ref identifier="I2" href="item-2.xml"/>"#,
                r#"<qti-assessment-section-ref identifier="M" href="s2.xml"/>
                   <qti-assessment-item-ref identifier="I3" href="item-1.xml"/>"#,
            ),
    )
    .expect("the test reads");
    let section = AssessmentSection::read(
        r#"<qti-assessment-section xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="S2" title="Two" visible="true">
             <qti-assessment-item-ref identifier="I2" href="item-2.xml"/>
           </qti-assessment-section>"#,
    )
    .expect("the section reads");
    let fixture = individual();
    let item = |reference: &'static str, of: &'static str| {
        let item = fixture
            .item(&Identifier::from_static(of))
            .expect("the fixture has the item");
        (Identifier::from_static(reference), item.item().clone())
    };
    let items = [item("I1", "I1"), item("I2", "I2"), item("I3", "I1")];
    let content = TestContent::new(
        test,
        &BTreeMap::from([(Identifier::from_static("M"), section)]),
        BTreeMap::from(items),
    )
    .expect("the runtime runs the test");
    let mut session = TestSession::new(&content, at(0), 3);
    let parent = ("S1", Some("Questions"), true);
    let included = [parent, ("M", None, true), ("S2", Some("Two"), true)];
    for expected in [&included[..1], &included, &included[..1]] {
        let units = session.timed_units(&content, at(0));
        let sections: Vec<(&str, Option<&str>, bool)> = units[2..units.len() - 1]
            .iter()
            .map(|unit| (unit.identifier.as_str(), unit.title, unit.visible))
            .collect();
        assert_eq!(sections, expected);
        // The last item has none after it.
        let _moved = session.navigate(&content, at(0), Move::Next);
    }
}

/// A percentage of an area is of the image its response is given on, whose
/// size its file gives.
#[test]
fn an_area_in_percentages_needs_the_image_file_of_its_graphic_interaction() {
    let image = r#"<img src="mars.png" alt="Mars"/>"#;
    let spot = r#"<qti-hotspot-choice identifier="H" shape="circle" coords="1,1,1"/>"#;
    let associable =
        r#"<qti-associable-hotspot identifier="H" shape="circle" coords="1,1,1" match-max="1"/>"#;
    let gap = r#"<qti-gap-text identifier="G" match-max="1">Olympus</qti-gap-text>"#;
    for (kind, cardinality, base_type, held) in [
        ("hotspot", "single", "identifier", spot.to_owned()),
        ("select-point", "multiple", "point", String::new()),
        ("graphic-order", "ordered", "identifier", spot.to_owned()),
        ("graphic-associate", "single", "pair", associable.to_owned()),
        (
            "graphic-gap-match",
            "multiple",
            "directedPair",
            format!("{gap}{associable}"),
        ),
        (
            "position-object",
            "single",
            "point",
            r#"<img src="rover.png" alt="A rover"/>"#.to_owned(),
        ),
    ] {
        let interaction = |held: &str| {
            format!(
                r#"<qti-{kind}-interaction response-identifier="RESPONSE">{held}</qti-{kind}-interaction>"#
            )
        };
        let body = if kind == "position-object" {
            let stage = image.to_owned() + &interaction(&held);
            format!("<qti-position-object-stage>{stage}</qti-position-object-stage>")
        } else {
            interaction(&(image.to_owned() + &held))
        };
        let item = AssessmentItem::read(&format!(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="area" title="Mars" time-dependent="false">
                 <qti-response-declaration identifier="RESPONSE" cardinality="{cardinality}" base-type="{base_type}"/>
                 <qti-item-body>{body}</qti-item-body>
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
