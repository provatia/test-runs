//! Presented content: the printed variables, template content, choices,
//! and feedback a session presents.

use std::collections::BTreeMap;

use provatia_qti::{Identifier, Single, VariableValue, View, xml};
use provatia_qti_runtime::{
    Feedback, InvalidResponse, ItemContent, ItemInputError, ItemSession, ItemSetup, ItemState,
    RefusedResponse, StoppedProcessing,
};

use crate::attempts::allowing;
use crate::support::{SUM, at, choice, choices, identifier, item_from, setup, variable};

/// An item whose template processing sets `MOON` to `Phobos` and `SIZE` to
/// 22.5, whose body holds `body`, and whose response processing sets
/// `TOTAL` to 7 and `FEEDBACK` to `praise`.
fn templated(body: &str) -> ItemContent {
    item_from(&format!(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="moons" title="Moons" time-dependent="false">
                 <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"/>
                 <qti-outcome-declaration identifier="TOTAL" cardinality="single" base-type="integer"/>
                 <qti-outcome-declaration identifier="FEEDBACK" cardinality="single" base-type="identifier"/>
                 <qti-template-declaration identifier="MOON" cardinality="single" base-type="identifier"/>
                 <qti-template-declaration identifier="SIZE" cardinality="single" base-type="float"/>
                 <qti-template-processing>
                   <qti-set-template-value identifier="MOON"><qti-base-value base-type="identifier">Phobos</qti-base-value></qti-set-template-value>
                   <qti-set-template-value identifier="SIZE"><qti-base-value base-type="float">22.5</qti-base-value></qti-set-template-value>
                 </qti-template-processing>
                 <qti-item-body>{body}</qti-item-body>
                 <qti-response-processing>
                   <qti-set-outcome-value identifier="TOTAL"><qti-base-value base-type="integer">7</qti-base-value></qti-set-outcome-value>
                   <qti-set-outcome-value identifier="FEEDBACK"><qti-base-value base-type="identifier">praise</qti-base-value></qti-set-outcome-value>
                 </qti-response-processing>
               </qti-assessment-item>"#
    ))
}

/// The markup of the item `content` holds as `session` presents it with
/// its feedback.
fn markup(session: &ItemSession, content: &ItemContent) -> String {
    session.presented(content, Feedback::Shown).to_xml()
}

/// qti/item-processing#Printed template variable
#[test]
fn a_printed_template_variable_shows_the_value_of_the_session() {
    let item = item_from(SUM);
    let session = ItemSession::new(&item, 1);
    let value = |name| match session.variable(&Identifier::from_static(name)) {
        Some(VariableValue::Single(Single::Integer(value))) => value,
        other => panic!("{name} is an integer, not {other:?}"),
    };
    let shown = markup(&session, &item);
    assert!(
        shown.contains(&format!("What is {} + {}?", value("A"), value("B"))),
        "{shown}"
    );
}

/// qti/item-processing#Printed answer that holds a character XML does not admit
#[test]
fn an_answer_with_a_character_xml_does_not_admit_is_printed_as_well_formed_xml() {
    let item = item_from(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="moons" title="Moons" time-dependent="false">
             <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>
             <qti-outcome-declaration identifier="ANSWER" cardinality="single" base-type="string"/>
             <qti-item-body>
               <p>You wrote <qti-printed-variable identifier="ANSWER"/>.</p>
               <qti-extended-text-interaction response-identifier="RESPONSE"/>
             </qti-item-body>
             <qti-response-processing>
               <qti-set-outcome-value identifier="ANSWER"><qti-variable identifier="RESPONSE"/></qti-set-outcome-value>
             </qti-response-processing>
           </qti-assessment-item>"#,
    );
    let mut session = ItemSession::new(&item, 1);
    session.begin(&item, at(0)).expect("the attempt begins");
    let pasted = VariableValue::Single(Single::String("Io\u{B}Europa".to_owned()));
    session
        .respond(
            &item,
            BTreeMap::from([(Identifier::from_static("RESPONSE"), pasted)]),
        )
        .expect("the text is recorded");
    session.submit(&item, at(1_000)).expect("the attempt ends");
    let shown = markup(&session, &item);
    xml::parse(&shown).expect("the item as presented is well-formed");
    assert!(shown.contains("You wrote Io\u{FFFD}Europa."), "{shown}");
}

/// The test of interpretation INT-045 of the conformance suite.
#[test]
fn a_printed_variable_without_a_format_prints_an_integer_as_i_and_a_float_as_g() {
    let item = templated(
        r#"<p>Size <qti-printed-variable identifier="SIZE"/>, score <qti-printed-variable identifier="TOTAL"/>,
             <qti-printed-variable identifier="SIZE" format="%.3f"/>, <qti-printed-variable identifier="SIZE" format="none"/>.</p>"#,
    );
    let mut session = ItemSession::new(&item, 1);
    session.begin(&item, at(0)).expect("the attempt begins");
    session.submit(&item, at(1_000)).expect("the attempt ends");
    let shown = markup(&session, &item);
    assert!(
        shown.contains("<p>Size 22.5, score 7,\n             22.500, 22.5.</p>"),
        "{shown}"
    );
}

#[test]
fn template_content_and_choices_a_template_variable_hides_are_not_presented() {
    let item = templated(
        r#"<qti-template-block template-identifier="MOON" identifier="Phobos" show-hide="show"><qti-content-body><p>Phobos orbits Mars.</p></qti-content-body></qti-template-block>
           <qti-template-block template-identifier="MOON" identifier="Deimos"><qti-content-body><p>Deimos orbits Mars.</p></qti-content-body></qti-template-block>
           <p>It is<qti-template-inline template-identifier="MOON" identifier="Phobos" show-hide="hide"> small</qti-template-inline><qti-template-inline template-identifier="MOON" identifier="Deimos" show-hide="hide"> close</qti-template-inline>.</p>
           <qti-choice-interaction response-identifier="RESPONSE">
             <qti-simple-choice identifier="Near" template-identifier="MOON" show-hide="show">Near</qti-simple-choice>
             <qti-simple-choice identifier="Far" template-identifier="MOON" show-hide="hide">Far</qti-simple-choice>
             <qti-simple-choice identifier="Phobos" template-identifier="MOON" show-hide="hide">Neither</qti-simple-choice>
           </qti-choice-interaction>"#,
    );
    let mut session = ItemSession::new(&item, 1);
    let shown = markup(&session, &item);
    assert!(shown.contains("Phobos orbits Mars."), "{shown}");
    assert!(!shown.contains("Deimos orbits Mars."), "{shown}");
    assert!(shown.contains("> close</qti-template-inline>"), "{shown}");
    assert!(!shown.contains(" small"), "{shown}");
    assert!(shown.contains(">Far<"), "{shown}");
    assert!(!shown.contains(">Neither<"), "{shown}");
    session.begin(&item, at(0)).expect("the attempt begins");
    let response = Identifier::from_static("RESPONSE");
    let choose = |choice| {
        BTreeMap::from([(
            response.clone(),
            VariableValue::Single(Single::Identifier(Identifier::from_static(choice))),
        )])
    };
    session
        .respond(&item, choose("Far"))
        .expect("Far is presented");
    assert_eq!(
        session.respond(&item, choose("Phobos")),
        Err(ItemInputError::Responses(vec![RefusedResponse {
            variable: response.clone(),
            invalid: InvalidResponse::NotAChoice(Identifier::from_static("Phobos")),
        }])),
        "a choice the template variable hides is not offered"
    );
}

#[test]
fn a_scorer_is_shown_the_values_the_content_and_the_choices_the_candidate_is_shown() {
    let item = templated(
        r#"<qti-rubric-block use="scoring" view="scorer"><qti-content-body><p>Right is <qti-printed-variable identifier="SIZE"/> km.</p></qti-content-body></qti-rubric-block>
           <p>Is it <qti-printed-variable identifier="SIZE"/> km wide?</p>
           <qti-template-block template-identifier="MOON" identifier="Phobos" show-hide="show"><qti-content-body><p><img src="phobos.svg" alt="A moon"/></p></qti-content-body></qti-template-block>
           <qti-template-block template-identifier="MOON" identifier="Deimos" show-hide="show"><qti-content-body><p><img src="deimos.svg" alt="A moon"/></p></qti-content-body></qti-template-block>
           <qti-choice-interaction response-identifier="RESPONSE" shuffle="true">
             <qti-simple-choice identifier="A">Yes</qti-simple-choice>
             <qti-simple-choice identifier="B">No</qti-simple-choice>
             <qti-simple-choice identifier="C">Nobody knows</qti-simple-choice>
             <qti-simple-choice identifier="Phobos" template-identifier="MOON" show-hide="hide">Ask Phobos</qti-simple-choice>
           </qti-choice-interaction>
           <qti-feedback-block outcome-identifier="FEEDBACK" identifier="praise" show-hide="show"><qti-content-body><p>Well done.</p></qti-content-body></qti-feedback-block>"#,
    );
    let authored = ["A", "B", "C", "Phobos"].map(Identifier::from_static);
    let session = (0..20)
        .map(|seed| ItemSession::new(&item, seed))
        .find(|session| session.choice_orders().any(|(_, order)| order != authored))
        .expect("a seed shuffles the choices");

    let candidate = session.presented(&item, Feedback::Withheld).to_xml();
    let scorer = session.presented_to(&item, View::Scorer).to_xml();

    let question = candidate
        .split_once("<p>Is it 22.5 km wide?</p>")
        .and_then(|(_, rest)| rest.split_once("</qti-choice-interaction>"))
        .map(|(question, _)| question)
        .expect("the candidate is asked");
    assert!(question.contains("phobos.svg"), "{question}");
    for hidden in ["deimos.svg", "Ask Phobos"] {
        assert!(!question.contains(hidden), "{question}");
    }
    assert!(scorer.contains(question), "{scorer}");
    for theirs in [
        "Right is 22.5 km.",
        "Well done.",
        "<qti-template-processing>",
    ] {
        assert!(scorer.contains(theirs), "{theirs}: {scorer}");
        assert!(!candidate.contains(theirs), "{theirs}: {candidate}");
    }
}

/// qti/item-processing#A choice presented since its list requires one is accepted
///
/// The test of interpretation INT-087 of the conformance suite.
#[test]
fn a_choice_presented_since_the_xsd_requires_one_is_accepted() {
    let item = templated(
        r#"<qti-choice-interaction response-identifier="RESPONSE">
             <qti-simple-choice identifier="Near" template-identifier="MOON" show-hide="show">Near</qti-simple-choice>
             <qti-simple-choice identifier="Far" template-identifier="MOON" show-hide="show">Far</qti-simple-choice>
           </qti-choice-interaction>"#,
    );
    let mut session = ItemSession::new(&item, 1);
    session.begin(&item, at(0)).expect("the attempt begins");
    session
        .respond(
            &item,
            BTreeMap::from([(
                Identifier::from_static("RESPONSE"),
                VariableValue::Single(Single::Identifier(Identifier::from_static("Far"))),
            )]),
        )
        .expect("Far is presented");
}

/// An attempt at `item` begun and submitted.
fn submitted(item: &ItemContent) -> ItemSession {
    let mut session = ItemSession::new(item, 1);
    session.begin(item, at(0)).expect("the attempt begins");
    session.submit(item, at(1_000)).expect("the attempt ends");
    session
}

#[test]
fn feedback_inside_hidden_template_content_is_not_presented_and_visible_feedback_prints_in_place() {
    let item = templated(
        r#"<qti-template-block template-identifier="MOON" identifier="Deimos"><qti-content-body>
             <qti-feedback-block outcome-identifier="FEEDBACK" identifier="praise"><qti-content-body><p>Hidden with Deimos.</p></qti-content-body></qti-feedback-block>
           </qti-content-body></qti-template-block>
           <p>Mars<qti-feedback-inline outcome-identifier="FEEDBACK" identifier="praise">, size <qti-printed-variable identifier="SIZE"/>,</qti-feedback-inline><qti-feedback-inline outcome-identifier="FEEDBACK" identifier="praise" show-hide="hide"> (try again)</qti-feedback-inline> is red.</p>"#,
    );
    let session = submitted(&item);
    let shown = markup(&session, &item);
    assert!(!shown.contains("Hidden with Deimos."), "{shown}");
    assert!(!shown.contains("try again"), "{shown}");
    assert!(
        shown.contains(r#"<p>Mars<qti-feedback-inline outcome-identifier="FEEDBACK" identifier="praise">, size 22.5,</qti-feedback-inline> is red.</p>"#),
        "the inline feedback stays where the item places it: {shown}"
    );
}

#[test]
fn nested_visible_feedback_is_presented_once() {
    let item = templated(
        r#"<qti-feedback-block outcome-identifier="FEEDBACK" identifier="praise"><qti-content-body>
             <p>Outer.</p>
             <qti-feedback-block outcome-identifier="FEEDBACK" identifier="praise"><qti-content-body><p>Inner.</p></qti-content-body></qti-feedback-block>
           </qti-content-body></qti-feedback-block>"#,
    );
    let shown = markup(&submitted(&item), &item);
    assert_eq!(shown.matches("Outer.").count(), 1, "{shown}");
    assert_eq!(shown.matches("Inner.").count(), 1, "{shown}");
}

/// qti/item-processing#Feedback beside a verdict that waits for a mark
#[test]
fn feedback_that_rests_on_a_mark_waits_for_it_and_the_feedback_around_it_does_not() {
    let item = item_from(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="essay" title="Essay" time-dependent="false">
             <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>
             <qti-outcome-declaration identifier="ESSAY" cardinality="single" base-type="float" external-scored="human"/>
             <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
             <qti-outcome-declaration identifier="VERDICT" cardinality="single" base-type="identifier"/>
             <qti-outcome-declaration identifier="RECEIVED" cardinality="single" base-type="identifier"/>
             <qti-item-body>
               <qti-extended-text-interaction response-identifier="RESPONSE"/>
               <p>Points: <qti-printed-variable identifier="SCORE"/></p>
               <qti-feedback-block outcome-identifier="RECEIVED" identifier="yes"><qti-content-body>
                 <p>Received<qti-feedback-inline outcome-identifier="VERDICT" identifier="passed" show-hide="hide"> and failed</qti-feedback-inline></p>
                 <qti-feedback-block outcome-identifier="VERDICT" identifier="failed"><qti-content-body><p>Read the text again</p></qti-content-body></qti-feedback-block>
                 <qti-feedback-block outcome-identifier="RECEIVED" identifier="yes"><qti-content-body><p>Scored <qti-printed-variable identifier="SCORE"/>, received: <qti-printed-variable identifier="RECEIVED"/></p></qti-content-body></qti-feedback-block>
               </qti-content-body></qti-feedback-block>
             </qti-item-body>
             <qti-response-processing>
               <qti-set-outcome-value identifier="RECEIVED"><qti-base-value base-type="identifier">yes</qti-base-value></qti-set-outcome-value>
               <qti-set-outcome-value identifier="SCORE"><qti-sum><qti-variable identifier="ESSAY"/><qti-base-value base-type="float">1</qti-base-value></qti-sum></qti-set-outcome-value>
               <qti-response-condition>
                 <qti-response-if><qti-gte><qti-variable identifier="SCORE"/><qti-base-value base-type="float">3</qti-base-value></qti-gte>
                   <qti-set-outcome-value identifier="VERDICT"><qti-base-value base-type="identifier">passed</qti-base-value></qti-set-outcome-value></qti-response-if>
                 <qti-response-else><qti-set-outcome-value identifier="VERDICT"><qti-base-value base-type="identifier">failed</qti-base-value></qti-set-outcome-value></qti-response-else>
               </qti-response-condition>
             </qti-response-processing>
             <qti-modal-feedback outcome-identifier="RECEIVED" identifier="yes" show-hide="show"><qti-content-body><p>Thank you</p></qti-content-body></qti-modal-feedback>
             <qti-modal-feedback outcome-identifier="VERDICT" identifier="passed" show-hide="hide"><qti-content-body><p>Not passed</p></qti-content-body></qti-modal-feedback>
             <qti-modal-feedback outcome-identifier="RECEIVED" identifier="yes" show-hide="show"><qti-content-body><p>In all <qti-printed-variable identifier="SCORE"/>, received: <qti-printed-variable identifier="RECEIVED"/></p></qti-content-body></qti-modal-feedback>
           </qti-assessment-item>"#,
    );
    let texts = |session: &ItemSession| -> Vec<String> {
        markup(session, &item)
            .split('<')
            .filter_map(|markup| markup.split_once('>'))
            .map(|(_, text)| text.trim().to_owned())
            .filter(|text| !text.is_empty())
            .collect()
    };
    let mut session = allowing(&item, 2);
    session.begin(&item, at(0)).expect("the attempt begins");
    session.submit(&item, at(1_000)).expect("the attempt ends");
    assert_eq!(texts(&session), ["Points: 0", "Received", "Thank you"]);
    session.begin(&item, at(2_000)).expect("another begins");
    assert_eq!(texts(&session), ["Points: 0", "Received"]);
    session.submit(&item, at(3_000)).expect("the attempt ends");
    assert_eq!(texts(&session), ["Points: 0", "Received", "Thank you"]);

    let mark = VariableValue::Single(Single::Float(1.0));
    session
        .score_externally(&item, &Identifier::from_static("ESSAY"), mark)
        .expect("the essay awaits its score");
    assert_eq!(
        texts(&session),
        [
            "Points: 2",
            "Received",
            "and failed",
            "Read the text again",
            "Scored 2, received: yes",
            "Thank you",
            "Not passed",
            "In all 2, received: yes",
        ]
    );
}

/// qti/item-processing#Choice inside feedback that waits for a mark
#[test]
fn a_choice_in_feedback_that_waits_for_a_mark_is_none() {
    let item = item_from(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="errors" title="Errors" time-dependent="false">
             <qti-response-declaration identifier="WORDS" cardinality="multiple" base-type="identifier"/>
             <qti-outcome-declaration identifier="MARK" cardinality="single" base-type="float" external-scored="human"/>
             <qti-outcome-declaration identifier="VERDICT" cardinality="single" base-type="identifier"/>
             <qti-item-body>
               <qti-hottext-interaction response-identifier="WORDS" max-choices="0">
                 <p>Mars <qti-hottext identifier="are">are</qti-hottext> red.</p>
                 <qti-feedback-block outcome-identifier="VERDICT" identifier="failed"><qti-content-body><p>It is <qti-hottext identifier="small">small</qti-hottext>.</p></qti-content-body></qti-feedback-block>
               </qti-hottext-interaction>
             </qti-item-body>
             <qti-response-processing>
               <qti-response-condition><qti-response-if>
                 <qti-lt><qti-variable identifier="MARK"/><qti-base-value base-type="float">3</qti-base-value></qti-lt>
                 <qti-set-outcome-value identifier="VERDICT"><qti-base-value base-type="identifier">failed</qti-base-value></qti-set-outcome-value>
               </qti-response-if></qti-response-condition>
             </qti-response-processing>
           </qti-assessment-item>"#,
    );
    let mut session = allowing(&item, 2);
    session.begin(&item, at(0)).expect("the attempt begins");
    session.submit(&item, at(1_000)).expect("the attempt ends");
    session.begin(&item, at(2_000)).expect("another begins");
    assert_eq!(variable(&session, "VERDICT"), Some(identifier("failed")));
    assert!(!markup(&session, &item).contains("small"));
    let words = Identifier::from_static("WORDS");
    let word = Identifier::from_static("small");
    let chosen = VariableValue::Multiple(vec![Single::Identifier(word.clone())]);
    assert_eq!(
        session.respond(&item, BTreeMap::from([(words.clone(), chosen)])),
        Err(ItemInputError::Responses(vec![RefusedResponse {
            variable: words,
            invalid: InvalidResponse::NotAChoice(word),
        }]))
    );
}

/// qti/item-processing#Questions inside feedback that waits for a mark
#[test]
fn an_adaptive_item_asks_by_its_outcomes_and_waits_for_a_mark_once_it_is_closed() {
    let item = item_from(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="essay" title="Essay" adaptive="true" time-dependent="false">
             <qti-response-declaration identifier="ESSAY" cardinality="single" base-type="string"/>
             <qti-response-declaration identifier="HELP" cardinality="single" base-type="identifier"/>
             <qti-outcome-declaration identifier="LEVEL" cardinality="single" base-type="identifier" external-scored="human"/>
             <qti-outcome-declaration identifier="STEP" cardinality="single" base-type="identifier"/>
             <qti-item-body>
               <qti-feedback-block outcome-identifier="LEVEL" identifier="low" show-hide="hide"><qti-content-body>
                 <qti-extended-text-interaction response-identifier="ESSAY"/>
               </qti-content-body></qti-feedback-block>
               <qti-feedback-block outcome-identifier="STEP" identifier="received"><qti-content-body>
                 <p>Your level: <qti-printed-variable identifier="LEVEL"/></p>
                 <qti-choice-interaction response-identifier="HELP" min-choices="1">
                   <qti-prompt>What would have helped you?</qti-prompt>
                   <qti-simple-choice identifier="TIME">More time</qti-simple-choice>
                   <qti-simple-choice identifier="NOTES">My notes</qti-simple-choice>
                 </qti-choice-interaction>
               </qti-content-body></qti-feedback-block>
             </qti-item-body>
             <qti-response-processing>
               <qti-response-condition>
                 <qti-response-if><qti-match><qti-variable identifier="STEP"/><qti-base-value base-type="identifier">received</qti-base-value></qti-match>
                   <qti-set-outcome-value identifier="completionStatus"><qti-base-value base-type="identifier">completed</qti-base-value></qti-set-outcome-value></qti-response-if>
                 <qti-response-else><qti-set-outcome-value identifier="STEP"><qti-base-value base-type="identifier">received</qti-base-value></qti-set-outcome-value></qti-response-else>
               </qti-response-condition>
             </qti-response-processing>
           </qti-assessment-item>"#,
    );
    let asked = |session: &ItemSession| -> Vec<&str> {
        let markup = markup(session, &item);
        let asks =
            |response: &&str| markup.contains(&format!(r#"response-identifier="{response}""#));
        ["ESSAY", "HELP"].into_iter().filter(asks).collect()
    };
    let setup = ItemSetup {
        validate_responses: true,
        ..setup()
    };
    let mut session = ItemSession::with_setup(&item, setup).expect("the setup is the item's");
    session.begin(&item, at(0)).expect("the attempt begins");
    assert_eq!(asked(&session), ["ESSAY"]);
    session
        .submit(&item, at(1_000))
        .expect("the first step ends");
    assert_eq!(asked(&session), ["ESSAY", "HELP"]);
    session.begin(&item, at(2_000)).expect("the second begins");
    assert!(matches!(
        session.submit(&item, at(3_000)),
        Err(ItemInputError::Constraints(_))
    ));
    let help = BTreeMap::from([(Identifier::from_static("HELP"), identifier("TIME"))]);
    session.respond(&item, help).expect("the question is asked");
    session
        .submit(&item, at(4_000))
        .expect("the second step ends");
    assert_eq!(session.state(), ItemState::Closed);
    assert_eq!(asked(&session), ["ESSAY"]);

    session
        .score_externally(&item, &Identifier::from_static("LEVEL"), identifier("low"))
        .expect("the essay awaits its level");
    assert_eq!(asked(&session), ["HELP"]);
}

/// The first submission shows the feedback that holds the interaction, the
/// processing of the second stops, and the third closes the item.
#[test]
fn an_adaptive_item_stays_at_its_step_when_its_processing_stops() {
    let item = item_from(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="letters" title="Letters" adaptive="true" time-dependent="false">
             <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>
             <qti-outcome-declaration identifier="STEP" cardinality="single" base-type="identifier"/>
             <qti-outcome-declaration identifier="LETTERS" cardinality="single" base-type="boolean"/>
             <qti-item-body>
               <qti-feedback-block outcome-identifier="STEP" identifier="letters"><qti-content-body>
                 <qti-extended-text-interaction response-identifier="RESPONSE"/>
               </qti-content-body></qti-feedback-block>
             </qti-item-body>
             <qti-response-processing>
               <qti-set-outcome-value identifier="STEP"><qti-base-value base-type="identifier">letters</qti-base-value></qti-set-outcome-value>
               <qti-set-outcome-value identifier="LETTERS"><qti-pattern-match pattern="([a-z]{1,500})+"><qti-variable identifier="RESPONSE"/></qti-pattern-match></qti-set-outcome-value>
               <qti-response-condition><qti-response-if><qti-variable identifier="LETTERS"/>
                 <qti-set-outcome-value identifier="completionStatus"><qti-base-value base-type="identifier">completed</qti-base-value></qti-set-outcome-value>
               </qti-response-if></qti-response-condition>
             </qti-response-processing>
           </qti-assessment-item>"#,
    );
    let typed = |letters| {
        let typed = VariableValue::Single(Single::String("a".repeat(letters)));
        BTreeMap::from([(Identifier::from_static("RESPONSE"), typed)])
    };
    let mut session = ItemSession::new(&item, 1);
    session.begin(&item, at(0)).expect("the attempt begins");
    session
        .submit(&item, at(1_000))
        .expect("the first step ends");
    session
        .respond(&item, typed(2_001))
        .expect("the text is recorded");
    session.submit(&item, at(2_000)).expect("the attempt ends");
    assert!(markup(&session, &item).contains("<qti-extended-text-interaction"));
    session
        .respond(&item, typed(5))
        .expect("the candidate answers again");
    session
        .submit(&item, at(3_000))
        .expect("the last step ends");
    assert_eq!(session.state(), ItemState::Closed);
    assert_eq!(
        session.stopped_processing(),
        Some(StoppedProcessing::Response)
    );
    assert!(markup(&session, &item).contains("<qti-extended-text-interaction"));
}

#[test]
fn the_choices_of_an_interaction_inside_visible_feedback_are_shuffled() {
    let item = item_from(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="moons" title="Moons" adaptive="true" time-dependent="false">
             <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"/>
             <qti-outcome-declaration identifier="FEEDBACK" cardinality="single" base-type="identifier"/>
             <qti-item-body>
               <qti-feedback-block outcome-identifier="FEEDBACK" identifier="retry" show-hide="hide"><qti-content-body>
                 <qti-choice-interaction response-identifier="RESPONSE" shuffle="true">
                   <qti-simple-choice identifier="A">Phobos</qti-simple-choice>
                   <qti-simple-choice identifier="B">Deimos</qti-simple-choice>
                   <qti-simple-choice identifier="C">Io</qti-simple-choice>
                   <qti-simple-choice identifier="D">Europa</qti-simple-choice>
                 </qti-choice-interaction>
               </qti-content-body></qti-feedback-block>
             </qti-item-body>
           </qti-assessment-item>"#,
    );
    let names = [
        ("A", "Phobos"),
        ("B", "Deimos"),
        ("C", "Io"),
        ("D", "Europa"),
    ];
    let authored = ["A", "B", "C", "D"].map(Identifier::from_static);
    let session = (0..20)
        .map(|seed| ItemSession::new(&item, seed))
        .find(|session| session.choice_orders().any(|(_, order)| order != authored))
        .expect("a seed shuffles the choices");
    let (_, order) = session
        .choice_orders()
        .next()
        .expect("the interaction shuffles");
    let shown = markup(&session, &item);
    let positions: Vec<usize> = order
        .iter()
        .map(|choice| {
            let (_, name) = names
                .iter()
                .find(|(identifier, _)| *identifier == choice.as_str())
                .expect("the order holds the choices");
            shown
                .find(&format!(">{name}<"))
                .expect("the choice is presented")
        })
        .collect();
    assert!(
        positions.is_sorted(),
        "the choices follow the session's order: {shown}"
    );
}

/// The test of interpretation INT-029 of the conformance suite.
/// qti/item-processing#Feedback withheld
#[test]
fn feedback_withheld_presents_the_item_as_the_attempt_started() {
    let item = item_from(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="mars" title="Mars" time-dependent="false">
             <qti-outcome-declaration identifier="FEEDBACK" cardinality="single" base-type="identifier">
               <qti-default-value><qti-value>none</qti-value></qti-default-value>
             </qti-outcome-declaration>
             <qti-item-body>
               <p>Your answer is <qti-printed-variable identifier="FEEDBACK"/>.</p>
               <p>Status: <qti-printed-variable identifier="completionStatus"/>.</p>
               <qti-feedback-block outcome-identifier="FEEDBACK" identifier="incorrect" show-hide="show"><qti-content-body><p>Mars has two moons.</p></qti-content-body></qti-feedback-block>
             </qti-item-body>
             <qti-response-processing>
               <qti-set-outcome-value identifier="FEEDBACK"><qti-base-value base-type="identifier">incorrect</qti-base-value></qti-set-outcome-value>
               <qti-set-outcome-value identifier="completionStatus"><qti-base-value base-type="identifier">completed</qti-base-value></qti-set-outcome-value>
             </qti-response-processing>
             <qti-modal-feedback outcome-identifier="FEEDBACK" identifier="incorrect" show-hide="show"><qti-content-body><p>Try again.</p></qti-content-body></qti-modal-feedback>
           </qti-assessment-item>"#,
    );
    let status = |session: &ItemSession, feedback, status: &str| {
        let shown = session.presented(&item, feedback).to_xml();
        assert!(shown.contains(&format!("Status: {status}.")), "{shown}");
    };
    let mut session = ItemSession::new(&item, 1);
    status(&session, Feedback::Withheld, "not_attempted");
    session.begin(&item, at(0)).expect("the attempt begins");
    session.submit(&item, at(1_000)).expect("the attempt ends");
    status(&session, Feedback::Withheld, "unknown");
    status(&session, Feedback::Shown, "completed");
    let shown = session.presented(&item, Feedback::Shown);
    assert_eq!(shown.modal_feedbacks.len(), 1);
    let shown = shown.to_xml();
    assert!(shown.contains("Your answer is incorrect."), "{shown}");
    assert!(shown.contains("Mars has two moons."), "{shown}");
    let withheld = session.presented(&item, Feedback::Withheld);
    assert_eq!(
        withheld.modal_feedbacks.len(),
        0,
        "no modal feedback is shown"
    );
    let withheld = withheld.to_xml();
    assert!(withheld.contains("Your answer is none."), "{withheld}");
    assert!(!withheld.contains("Mars has two moons."), "{withheld}");
}

/// The test of interpretation INT-048 of the conformance suite.
/// qti/item-processing#Template variable in MathML
/// qti/item-processing#Template variable in an object parameter
#[test]
fn template_variables_are_substituted_into_mathml_and_object_parameters() {
    let item = item_from(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" xmlns:m="http://www.w3.org/1998/Math/MathML" identifier="orbit" title="Orbit" time-dependent="false">
             <qti-template-declaration identifier="A" cardinality="single" base-type="integer" math-variable="true"/>
             <qti-template-declaration identifier="R" cardinality="single" base-type="integer" param-variable="true"/>
             <qti-template-declaration identifier="B" cardinality="single" base-type="integer"/>
             <qti-template-declaration identifier="NONE" cardinality="single" base-type="integer" param-variable="true"/>
             <qti-template-declaration identifier="MAP" cardinality="single" base-type="uri" param-variable="true">
               <qti-default-value><qti-value>mars.svg</qti-value></qti-default-value>
             </qti-template-declaration>
             <qti-template-processing>
               <qti-set-template-value identifier="A"><qti-base-value base-type="integer">7</qti-base-value></qti-set-template-value>
               <qti-set-template-value identifier="R"><qti-base-value base-type="integer">3</qti-base-value></qti-set-template-value>
               <qti-set-template-value identifier="B"><qti-base-value base-type="integer">5</qti-base-value></qti-set-template-value>
             </qti-template-processing>
             <qti-item-body>
               <p><m:math><m:mi>A</m:mi><m:mo>+</m:mo><m:mi> B </m:mi></m:math></p>
               <div><object data="orbit.svg" type="image/svg+xml"><param name="radius" value="R" valuetype="DATA"/><param name="moon" value="B" valuetype="DATA"/><param name="none" value="NONE" valuetype="DATA"/><param name="link" value="R" valuetype="REF"/><param name="map" value="MAP" valuetype="REF"/></object></div>
             </qti-item-body>
           </qti-assessment-item>"#,
    );
    let session = ItemSession::new(&item, 1);
    let of_a_scorer = session.presented_to(&item, View::Scorer).to_xml();
    for shown in [markup(&session, &item), of_a_scorer] {
        assert!(
            shown.contains(":mn>7</") && shown.contains(":mi> B </") && !shown.contains(":mi>A</"),
            "A is substituted, and B, declared without math-variable, is not: {shown}"
        );
        assert!(
            shown.contains(r#"<param name="radius" value="3" valuetype="DATA"/><param name="moon" value="B" valuetype="DATA"/>"#),
            "R is substituted, and B, declared without param-variable, is not: {shown}"
        );
        assert!(
            shown.contains(r#"<param name="none" value="" valuetype="DATA"/><param name="link" value="R" valuetype="REF"/><param name="map" value="mars.svg" valuetype="REF"/>"#),
            "NULL is nothing, and a reference takes a URI alone: {shown}"
        );
    }
}

#[test]
fn modal_feedback_is_pruned_printed_and_substituted_as_the_body_is() {
    let item = item_from(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" xmlns:m="http://www.w3.org/1998/Math/MathML" identifier="modal" title="Modal" time-dependent="false">
             <qti-outcome-declaration identifier="FEEDBACK" cardinality="multiple" base-type="identifier">
               <qti-default-value><qti-value>hint</qti-value><qti-value>praise</qti-value></qti-default-value>
             </qti-outcome-declaration>
             <qti-template-declaration identifier="A" cardinality="single" base-type="integer" math-variable="true">
               <qti-default-value><qti-value>7</qti-value></qti-default-value>
             </qti-template-declaration>
             <qti-template-declaration identifier="LEVEL" cardinality="single" base-type="identifier"/>
             <qti-modal-feedback outcome-identifier="FEEDBACK" identifier="praise" show-hide="show"><qti-content-body>
               <p>A is <qti-printed-variable identifier="A"/>, <m:math><m:mi>A</m:mi></m:math><qti-template-inline template-identifier="LEVEL" identifier="hard">, hard</qti-template-inline>.</p>
             </qti-content-body></qti-modal-feedback>
           </qti-assessment-item>"#,
    );
    let shown = markup(&submitted(&item), &item);
    assert!(
        shown.contains("A is 7, ") && shown.contains(":mn>7</") && !shown.contains("hard</"),
        "{shown}"
    );
}

#[test]
fn a_printed_variable_whose_text_passes_the_bound_prints_nothing() {
    // 1000 fields of 1100 characters pass 1 MiB, and each such text takes
    // 1 MiB of the 16 MiB of work, the sixteenth the last of it.
    let wide = r#"<qti-printed-variable identifier="ONES" format="%1100i"/>"#;
    for (count, narrow) in [(1, " 1".repeat(1000)), (16, String::new())] {
        let item = item_from(&format!(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="ones" title="Ones" time-dependent="false">
                 <qti-template-declaration identifier="ONES" cardinality="ordered" base-type="integer"/>
                 <qti-template-processing>
                   <qti-set-template-value identifier="ONES">
                     <qti-repeat number-repeats="1000"><qti-base-value base-type="integer">1</qti-base-value></qti-repeat>
                   </qti-set-template-value>
                 </qti-template-processing>
                 <qti-item-body>
                   <p>Wide: [{}]</p>
                   <p>Narrow: [<qti-printed-variable identifier="ONES" format="%2i" delimiter=""/>]</p>
                 </qti-item-body>
               </qti-assessment-item>"#,
            wide.repeat(count)
        ));
        let shown = markup(&ItemSession::new(&item, 1), &item);
        assert!(shown.contains("Wide: []"), "{count}");
        assert!(shown.contains(&format!("Narrow: [{narrow}]")), "{count}");
    }
}

/// qti/item-processing#Printed text past its bound
#[test]
fn the_texts_of_one_presentation_share_its_bound() {
    let item = item_from(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="ones" title="Ones" time-dependent="false">
             <qti-template-declaration identifier="ONES" cardinality="ordered" base-type="integer"/>
             <qti-template-processing>
               <qti-set-template-value identifier="ONES">
                 <qti-repeat number-repeats="600"><qti-base-value base-type="integer">1</qti-base-value></qti-repeat>
               </qti-set-template-value>
             </qti-template-processing>
             <qti-item-body><p>[<qti-printed-variable identifier="ONES" format="%1000i"/>][<qti-printed-variable identifier="ONES" format="%1000i"/>]</p></qti-item-body>
           </qti-assessment-item>"#,
    );
    let shown = markup(&ItemSession::new(&item, 1), &item);
    assert!(shown.contains("1]"), "the first is printed");
    assert!(shown.contains("[]"), "600,000 characters twice pass 1 MiB");
}

/// The test of interpretation INT-049 of the conformance suite.
#[test]
fn a_printed_variable_prints_each_cardinality_and_base_type() {
    let item = item_from(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="printing" title="Printing" time-dependent="false">
             <qti-template-declaration identifier="ORDERED" cardinality="ordered" base-type="integer">
               <qti-default-value><qti-value>10</qti-value><qti-value>20</qti-value><qti-value>30</qti-value></qti-default-value>
             </qti-template-declaration>
             <qti-template-declaration identifier="MULTIPLE" cardinality="multiple" base-type="identifier">
               <qti-default-value><qti-value>Io</qti-value></qti-default-value>
             </qti-template-declaration>
             <qti-template-declaration identifier="RECORD" cardinality="record">
               <qti-default-value>
                 <qti-value field-identifier="moons" base-type="integer">2</qti-value>
                 <qti-value field-identifier="name" base-type="string">Mars</qti-value>
               </qti-default-value>
             </qti-template-declaration>
             <qti-template-declaration identifier="LARGE" cardinality="single" base-type="integer">
               <qti-default-value><qti-value>2000</qti-value></qti-default-value>
             </qti-template-declaration>
             <qti-template-declaration identifier="BASE" cardinality="single" base-type="integer">
               <qti-default-value><qti-value>16</qti-value></qti-default-value>
             </qti-template-declaration>
             <qti-template-declaration identifier="NONE" cardinality="single" base-type="integer"/>
             <qti-template-declaration identifier="LINK" cardinality="single" base-type="uri">
               <qti-default-value><qti-value>https://example.org/mars</qti-value></qti-default-value>
             </qti-template-declaration>
             <qti-template-declaration identifier="TIME" cardinality="single" base-type="duration">
               <qti-default-value><qti-value>90</qti-value></qti-default-value>
             </qti-template-declaration>
             <qti-template-declaration identifier="TRUTH" cardinality="single" base-type="boolean">
               <qti-default-value><qti-value>true</qti-value></qti-default-value>
             </qti-template-declaration>
             <qti-template-declaration identifier="SPOT" cardinality="single" base-type="point">
               <qti-default-value><qti-value>3 4</qti-value></qti-default-value>
             </qti-template-declaration>
             <qti-template-declaration identifier="ORBIT" cardinality="single" base-type="pair">
               <qti-default-value><qti-value>Phobos Mars</qti-value></qti-default-value>
             </qti-template-declaration>
             <qti-item-body>
               <p id="index">[<qti-printed-variable identifier="ORDERED" index="2"/>|<qti-printed-variable identifier="ORDERED" index="4"/>|<qti-printed-variable identifier="ORDERED" index="0"/>]</p>
               <p id="containers">[<qti-printed-variable identifier="ORDERED" delimiter=", "/>|<qti-printed-variable identifier="ORDERED"/>|<qti-printed-variable identifier="MULTIPLE" index="1"/>]</p>
               <p id="record">[<qti-printed-variable identifier="RECORD" field="moons"/>|<qti-printed-variable identifier="RECORD" mapping-indicator=":" delimiter=" "/>|<qti-printed-variable identifier="RECORD"/>]</p>
               <p id="numbers">[<qti-printed-variable identifier="LARGE" format="%e" power-form="true"/>|<qti-printed-variable identifier="LARGE" format="%e"/>|<qti-printed-variable identifier="LARGE" base="BASE"/>|<qti-printed-variable identifier="LARGE" power-form="true"/>|<qti-printed-variable identifier="TIME"/>|<qti-printed-variable identifier="NONE"/>]</p>
               <p id="others">[<qti-printed-variable identifier="LINK"/>|<qti-printed-variable identifier="TRUTH"/>|<qti-printed-variable identifier="SPOT"/>|<qti-printed-variable identifier="ORBIT"/>]</p>
             </qti-item-body>
           </qti-assessment-item>"#,
    );
    let shown = markup(&ItemSession::new(&item, 1), &item);
    for line in [
        r#"<p id="index">[20||]</p>"#,
        r#"<p id="containers">[10, 20, 30|10;20;30|Io]</p>"#,
        r#"<p id="record">[2|moons:2 name:Mars|moons=2;name=Mars]</p>"#,
        r#"<p id="numbers">[2.000000 x 10 to the power 3|2.000000e+03|7d0|2000|90|]</p>"#,
        r#"<p id="others">[https://example.org/mars|true|3 4|Phobos Mars]</p>"#,
    ] {
        assert!(shown.contains(line), "{line} in {shown}");
    }
}

/// qti/item-processing#Template variable in a catalog card
#[test]
fn the_cards_of_a_catalog_hold_the_values_of_the_template_variables() {
    let item = item_from(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" xmlns:m="http://www.w3.org/1998/Math/MathML" identifier="sum" title="Sum" time-dependent="false">
             <qti-template-declaration identifier="A" cardinality="single" base-type="integer" math-variable="true">
               <qti-default-value><qti-value>7</qti-value></qti-default-value>
             </qti-template-declaration>
             <qti-item-body><p data-catalog-idref="c1">Double <m:math><m:mi>A</m:mi></m:math>.</p></qti-item-body>
             <qti-catalog-info>
               <qti-catalog id="c1">
                 <qti-card support="linguistic-guidance"><qti-html-content><p>Twice <m:math><m:mi>A</m:mi></m:math>, or <qti-printed-variable identifier="A"/> twice</p></qti-html-content></qti-card>
               </qti-catalog>
             </qti-catalog-info>
           </qti-assessment-item>"#,
    );
    let shown = markup(&ItemSession::new(&item, 1), &item);
    assert_eq!(shown.matches(":mn>7</").count(), 2, "{shown}");
    assert!(shown.contains(", or 7 twice</p>"), "{shown}");
}

#[test]
fn the_cards_of_a_catalog_hold_the_template_content_the_variables_show() {
    let item = item_from(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="moons" title="Moons" time-dependent="false">
             <qti-template-declaration identifier="MOON" cardinality="single" base-type="identifier">
               <qti-default-value><qti-value>Phobos</qti-value></qti-default-value>
             </qti-template-declaration>
             <qti-item-body><p data-catalog-idref="moons">Name a moon.</p></qti-item-body>
             <qti-catalog-info>
               <qti-catalog id="moons">
                 <qti-card support="linguistic-guidance"><qti-html-content><p>A moon<qti-template-inline template-identifier="MOON" identifier="Phobos" show-hide="show"> such as Phobos</qti-template-inline><qti-template-inline template-identifier="MOON" identifier="Deimos" show-hide="show"> such as Deimos</qti-template-inline>.</p></qti-html-content></qti-card>
               </qti-catalog>
             </qti-catalog-info>
           </qti-assessment-item>"#,
    );
    let shown = markup(&ItemSession::new(&item, 1), &item);
    assert!(
        shown.contains("such as Phobos") && !shown.contains("such as Deimos"),
        "{shown}"
    );
}

/// An item whose body is `interaction`, bound to `RESPONSE` of
/// `cardinality`, whose correct response is `C1`, and whose template
/// processing sets `MOON` to `Phobos`.
fn labelled(cardinality: &str, interaction: &str) -> ItemContent {
    item_from(&format!(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="moons" title="Moons" time-dependent="false">
             <qti-response-declaration identifier="RESPONSE" cardinality="{cardinality}" base-type="identifier">
               <qti-correct-response><qti-value>C1</qti-value></qti-correct-response>
             </qti-response-declaration>
             <qti-template-declaration identifier="MOON" cardinality="single" base-type="identifier"/>
             <qti-template-processing>
               <qti-set-template-value identifier="MOON"><qti-base-value base-type="identifier">Phobos</qti-base-value></qti-set-template-value>
             </qti-template-processing>
             <qti-item-body>{interaction}</qti-item-body>
           </qti-assessment-item>"#
    ))
}

#[test]
fn the_chosen_and_the_correct_labels_follow_the_order_the_session_presents_the_choices_in() {
    let item = labelled(
        "multiple",
        r#"<qti-choice-interaction response-identifier="RESPONSE" max-choices="2" shuffle="true" class="qti-labels-upper-alpha qti-labels-suffix-period">
             <qti-simple-choice identifier="C1">Phobos</qti-simple-choice>
             <qti-simple-choice identifier="C2">Deimos</qti-simple-choice>
             <qti-simple-choice identifier="C3">Io</qti-simple-choice>
             <qti-simple-choice identifier="C4">Europa</qti-simple-choice>
           </qti-choice-interaction>"#,
    );
    let mut session = ItemSession::new(&item, 1);
    let [(_, order)] = session.choice_orders().collect::<Vec<_>>()[..] else {
        panic!("the item has one choice interaction")
    };
    let letters = ["A", "B", "C", "D"];
    let of = |held: &[&str]| -> Vec<String> {
        let shown = order.iter().zip(letters);
        shown
            .filter(|(choice, _)| held.contains(&choice.as_str()))
            .map(|(_, letter)| letter.to_owned())
            .collect()
    };
    let (chosen, correct) = (of(&["C1", "C3"]), of(&["C1"]));
    assert_ne!(
        order,
        ["C1", "C2", "C3", "C4"].map(Identifier::from_static),
        "seed 1 shuffles the choices"
    );
    session.begin(&item, at(0)).expect("the attempt begins");
    assert_eq!(session.chosen_labels(&item), Some(vec![]));
    session
        .respond(&item, choices(&["C3", "C1"]))
        .expect("the choices are offered");
    assert_eq!(session.chosen_labels(&item), Some(chosen));
    assert_eq!(
        session.correct_labels(&item, &item),
        None,
        "the session is open"
    );
    session.submit(&item, at(1)).expect("the attempt ends");
    assert_eq!(session.correct_labels(&item, &item), Some(correct));
}

#[test]
fn a_choice_a_template_variable_hides_takes_no_label() {
    let item = labelled(
        "single",
        r#"<qti-choice-interaction response-identifier="RESPONSE" class="qti-labels-decimal">
             <qti-simple-choice identifier="C1" template-identifier="MOON" show-hide="show">Phobos</qti-simple-choice>
             <qti-simple-choice identifier="C2">Deimos</qti-simple-choice>
             <qti-simple-choice identifier="C3">Io</qti-simple-choice>
           </qti-choice-interaction>"#,
    );
    let mut session = ItemSession::new(&item, 1);
    session.begin(&item, at(0)).expect("the attempt begins");
    session
        .respond(&item, choice("C3"))
        .expect("the choice is offered");
    assert_eq!(session.chosen_labels(&item), Some(vec!["2".to_owned()]));
}

#[test]
fn choices_without_a_class_of_labels_or_beside_another_interaction_have_none() {
    let choices = r#"<qti-simple-choice identifier="C1">Phobos</qti-simple-choice>
                     <qti-simple-choice identifier="C2">Deimos</qti-simple-choice>"#;
    let plain = labelled(
        "single",
        &format!(
            r#"<qti-choice-interaction response-identifier="RESPONSE">{choices}</qti-choice-interaction>"#
        ),
    );
    let beside = item_from(&format!(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="moons" title="Moons" time-dependent="false">
             <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"/>
             <qti-response-declaration identifier="TEXT" cardinality="single" base-type="string"/>
             <qti-item-body>
               <qti-choice-interaction response-identifier="RESPONSE" class="qti-labels-lower-alpha">{choices}</qti-choice-interaction>
               <qti-extended-text-interaction response-identifier="TEXT"/>
             </qti-item-body>
           </qti-assessment-item>"#
    ));
    for item in [plain, beside] {
        let mut session = ItemSession::new(&item, 1);
        session.begin(&item, at(0)).expect("the attempt begins");
        session
            .respond(&item, choice("C1"))
            .expect("the choice is offered");
        assert_eq!(session.chosen_labels(&item), None);
    }
}
