//! Test feedback: when that of the test and of a test part is visible.

use std::collections::BTreeMap;

use provatia_qti::{AssessmentSection, AssessmentTest, Identifier};
use provatia_qti_runtime::{TestContent, TestSession};

use crate::support::{at, choice, individual, key};

/// A test of two parts: `P1`, whose section `S1` holds `I1`, with `during`
/// feedback hidden when `LEVEL` is `high` and `atEnd` feedback shown when it
/// is, each printing `SCORE`; and `P2`, whose section document `S2` holds
/// `I2`. Outcome processing sets `LEVEL` to `high` once the items score 1 in
/// all.
fn content() -> TestContent {
    let test = AssessmentTest::read(
        r#"<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="t" title="Feedback">
             <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
             <qti-outcome-declaration identifier="LEVEL" cardinality="single" base-type="identifier"/>
             <qti-test-part identifier="P1" navigation-mode="nonlinear" submission-mode="individual">
               <qti-assessment-section identifier="S1" title="One" visible="true">
                 <qti-assessment-item-ref identifier="I1" href="item-1.xml"/>
               </qti-assessment-section>
               <qti-test-feedback access="during" outcome-identifier="LEVEL" show-hide="hide" identifier="high">
                 <qti-content-body><p>Keep going: <qti-printed-variable identifier="SCORE"/></p></qti-content-body>
               </qti-test-feedback>
               <qti-test-feedback access="atEnd" outcome-identifier="LEVEL" show-hide="show" identifier="high">
                 <qti-content-body><p>Your score: <qti-printed-variable identifier="SCORE"/></p></qti-content-body>
               </qti-test-feedback>
             </qti-test-part>
             <qti-test-part identifier="P2" navigation-mode="nonlinear" submission-mode="individual">
               <qti-assessment-section-ref identifier="S2" href="s2.xml"/>
             </qti-test-part>
             <qti-outcome-processing>
               <qti-set-outcome-value identifier="SCORE">
                 <qti-sum><qti-test-variables variable-identifier="SCORE"/></qti-sum>
               </qti-set-outcome-value>
               <qti-outcome-condition>
                 <qti-outcome-if>
                   <qti-gte><qti-variable identifier="SCORE"/><qti-base-value base-type="float">1</qti-base-value></qti-gte>
                   <qti-set-outcome-value identifier="LEVEL"><qti-base-value base-type="identifier">high</qti-base-value></qti-set-outcome-value>
                 </qti-outcome-if>
               </qti-outcome-condition>
             </qti-outcome-processing>
           </qti-assessment-test>"#,
    )
    .expect("the test reads");
    let section = AssessmentSection::read(
        r#"<qti-assessment-section xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="S2" title="Two" visible="true">
             <qti-assessment-item-ref identifier="I2" href="item-2.xml"/>
           </qti-assessment-section>"#,
    )
    .expect("the section reads");
    let fixture = individual();
    let items = ["I1", "I2"].map(Identifier::from_static).map(|reference| {
        let item = fixture
            .item(&reference)
            .expect("submission/individual has the reference")
            .item()
            .clone();
        (reference, item)
    });
    TestContent::new(
        test,
        &BTreeMap::from([(Identifier::from_static("S2"), section)]),
        BTreeMap::from(items),
    )
    .expect("the runtime runs the test")
}

/// The identifiers of the feedback of `session` visible now.
fn feedback(session: &TestSession, content: &TestContent) -> Vec<String> {
    session
        .feedback(content)
        .iter()
        .map(|feedback| format!("{}:{}", feedback.access, feedback.show_hide))
        .collect()
}

#[test]
fn the_at_end_feedback_of_a_part_stays_visible_once_the_part_has_ended() {
    let content = content();
    let mut session = TestSession::new(&content, at(0), 3);
    session.begin(&content, at(0)).expect("I1 begins");
    session
        .respond(&content, at(1_000), &key("I1"), choice("B"))
        .expect("I1 takes a response");
    session
        .submit(&content, at(2_000), &key("I1"))
        .expect("I1 is submitted");
    assert!(
        feedback(&session, &content).is_empty(),
        "LEVEL is high, which hides the during feedback"
    );
    session
        .end_test_part(&content, at(3_000))
        .expect("the candidate ends P1");
    assert_eq!(feedback(&session, &content), ["atEnd:show"]);
    session
        .end_test(&content, at(4_000))
        .expect("the candidate ends the test");
    assert_eq!(feedback(&session, &content), ["atEnd:show"]);
}

/// The text of the feedback of `session` visible now, each as one line.
fn feedback_text(session: &TestSession, content: &TestContent) -> Vec<String> {
    session
        .feedback(content)
        .iter()
        .map(|feedback| {
            let xml = feedback.to_xml();
            let start = xml.find("<p>").map_or(0, |start| start + 3);
            let end = xml.find("</p>").unwrap_or(xml.len());
            xml[start..end].to_owned()
        })
        .collect()
}

#[test]
fn the_at_end_feedback_of_a_part_goes_once_a_later_one_has_ended() {
    let parts = [1, 2, 3].map(|part| {
        format!(
            r#"<qti-test-part identifier="P{part}" navigation-mode="nonlinear" submission-mode="individual">
                 <qti-assessment-section identifier="S{part}" title="{part}" visible="true">
                   <qti-assessment-item-ref identifier="I{part}" href="item-1.xml"/>
                 </qti-assessment-section>
                 <qti-test-feedback access="atEnd" outcome-identifier="MISSED" show-hide="hide" identifier="P{part}">
                   <qti-content-body><p>{part}</p></qti-content-body>
                 </qti-test-feedback>
               </qti-test-part>"#
        )
    });
    let parts = parts.concat();
    let test = AssessmentTest::read(&format!(
        r#"<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="t" title="Parts">
             <qti-outcome-declaration identifier="MISSED" cardinality="multiple" base-type="identifier"/>{parts}
           </qti-assessment-test>"#
    ))
    .expect("the test reads");
    let fixture = individual();
    let item = fixture
        .item(&Identifier::from_static("I1"))
        .expect("submission/individual has the reference")
        .item();
    let items =
        ["I1", "I2", "I3"].map(|reference| (Identifier::from_static(reference), item.clone()));
    let content = TestContent::new(test, &BTreeMap::new(), BTreeMap::from(items))
        .expect("the runtime runs the test");
    let mut session = TestSession::new(&content, at(0), 3);
    session.begin(&content, at(0)).expect("I1 begins");
    for (part, seconds) in [("1", 1_000), ("2", 2_000)] {
        session
            .end_test_part(&content, at(seconds))
            .expect("the candidate ends the part");
        assert_eq!(feedback_text(&session, &content), [part]);
    }
    assert_eq!(session.part_start(&content), 2);
    session
        .end_test(&content, at(3_000))
        .expect("the candidate ends the test");
    assert_eq!(feedback_text(&session, &content), ["1", "2", "3"]);
}

/// The printed variables of test feedback print the test's outcomes as
/// they are when it is reported (QTI 3.0.1 information model, section
/// 7.30, whose parents of `PrintedVariable` include the
/// `FeedbackFlowStaticGroup` of test feedback).
///
/// qti/test-processing#Score printed during the test
/// qti/test-processing#Score printed at the end of the test
#[test]
fn the_printed_variables_of_test_feedback_print_the_outcomes_as_they_are_when_it_is_reported() {
    let content = content();
    let mut session = TestSession::new(&content, at(0), 3);
    session.begin(&content, at(0)).expect("I1 begins");
    session
        .respond(&content, at(1_000), &key("I1"), choice("A"))
        .expect("I1 takes a response");
    session
        .submit(&content, at(2_000), &key("I1"))
        .expect("I1 is submitted");
    assert_eq!(feedback_text(&session, &content), ["Keep going: 0"]);

    let mut session = TestSession::new(&content, at(0), 3);
    session.begin(&content, at(0)).expect("I1 begins");
    session
        .respond(&content, at(1_000), &key("I1"), choice("B"))
        .expect("I1 takes a response");
    session
        .end_test(&content, at(2_000))
        .expect("the candidate ends the test in P1");
    assert_eq!(feedback_text(&session, &content), ["Your score: 1"]);
}
