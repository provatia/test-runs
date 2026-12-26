//! The re-evaluation of a closed item session.

use std::collections::BTreeMap;

use provatia_qti::{Identifier, Single, VariableValue};
use provatia_qti_runtime::{
    Context, Feedback, ItemContent, ItemInput, ItemInputError, ItemSession, ItemSetup, ItemState,
    StageOutcomes, TestContent, TestInputError, TestSession,
};

use crate::support::{self, SUM, at, integer, variable};

#[test]
fn re_evaluation_runs_the_template_processing_of_the_version_from_the_sessions_seed() {
    let corrected = support::item_from(SUM);
    let mistaken = sum(mistaken);
    let mut session = ItemSession::new(&mistaken, 7);
    let drawn = variable(&session, "A");
    let operand = |name| match variable(&session, name) {
        Some(VariableValue::Single(Single::Integer(value))) => value,
        other => panic!("{name} is an integer, not {other:?}"),
    };
    let sum = operand("A") + operand("B");
    session.begin(&mistaken, at(0)).expect("the attempt begins");
    session
        .respond(
            &mistaken,
            BTreeMap::from([(Identifier::from_static("RESPONSE"), integer(sum))]),
        )
        .expect("the sum is recorded");
    session
        .submit(&mistaken, at(2_000))
        .expect("the attempt ends");
    assert_eq!(
        variable(&session, "SCORE"),
        Some(VariableValue::Single(Single::Float(0.0)))
    );

    let left = session.save()["state"]["stoppedInteracting"].clone();
    session
        .reevaluate(&mistaken, &mistaken, &corrected)
        .expect("the corrected version re-evaluates the session");
    assert_eq!(variable(&session, "A"), drawn);
    assert_eq!(
        session.save()["state"]["stoppedInteracting"],
        left,
        "the time the candidate left the item"
    );
    assert_eq!(
        variable(&session, "SCORE"),
        Some(VariableValue::Single(Single::Float(1.0)))
    );
    assert_eq!(session.duration(), std::time::Duration::from_secs(2));
    assert_eq!(
        ItemSession::restore(&corrected, &session.save()).expect("the session restores"),
        session
    );
}

/// The seeds of the sessions whose draws a version moves: enough for each to
/// come out otherwise in most.
const SEEDS: std::ops::Range<u64> = 0..200;

/// The item [`SUM`] with `edit` applied to its text.
fn sum(edit: impl Fn(&str) -> String) -> ItemContent {
    support::item_from(&edit(SUM))
}

/// `item`, a [`sum`], whose operands are drawn from 1 to 12.
fn wider(item: &str) -> String {
    item.replace(r#"max="9""#, r#"max="12""#)
}

/// `item`, a [`sum`], with a number drawn before its operands.
fn one_more_drawn(item: &str) -> String {
    item.replace(
        "<qti-template-processing>",
        r#"<qti-template-declaration identifier="C" cardinality="single" base-type="integer"/>
        <qti-template-processing>
          <qti-set-template-value identifier="C"><qti-random-integer min="1" max="9"/></qti-set-template-value>"#,
    )
}

/// `item`, a [`sum`], whose answer key is one more than the sum.
fn mistaken(item: &str) -> String {
    item.replace(
        "</qti-sum>",
        r#"<qti-base-value base-type="integer">1</qti-base-value></qti-sum>"#,
    )
}

/// The integers `session` holds of its variables `names`.
fn integers<const COUNT: usize>(
    session: &ItemSession,
    names: [&'static str; COUNT],
) -> [i64; COUNT] {
    names.map(|name| match variable(session, name) {
        Some(VariableValue::Single(Single::Integer(value))) => value,
        other => panic!("{name} is an integer, not {other:?}"),
    })
}

/// A session of `item`, a [`sum`], drawn from `seed`, closed with the sum of
/// the operands it prints as its answer.
fn summed(item: &ItemContent, seed: u64) -> ItemSession {
    let mut session = ItemSession::new(item, seed);
    let sum = integers(&session, ["A", "B"]).iter().sum();
    session.begin(item, at(0)).expect("the attempt begins");
    session
        .respond(
            item,
            BTreeMap::from([(Identifier::from_static("RESPONSE"), integer(sum))]),
        )
        .expect("the sum is recorded");
    session.submit(item, at(1_000)).expect("the attempt ends");
    session
}

/// qti/item-processing#Version that draws otherwise
#[test]
fn re_evaluation_scores_an_answer_by_the_values_the_candidate_received() {
    let delivered = sum(mistaken);
    let right = Some(VariableValue::Single(Single::Float(1.0)));
    for (name, version) in [
        ("wider", sum(wider)),
        ("one more drawn", sum(one_more_drawn)),
        ("both", sum(|item| one_more_drawn(&wider(item)))),
    ] {
        for seed in SEEDS {
            let mut session = summed(&delivered, seed);
            let received = integers(&session, ["A", "B"]);
            session
                .reevaluate(&delivered, &delivered, &version)
                .unwrap_or_else(|error| panic!("{name}, seed {seed}: {error}"));
            assert_eq!(
                integers(&session, ["A", "B"]),
                received,
                "{name}, seed {seed}"
            );
            assert_eq!(variable(&session, "SCORE"), right, "{name}, seed {seed}");
            assert_eq!(
                ItemSession::restore(&version, &session.save()).expect("the session restores"),
                session
            );
        }
    }
}

/// qti/item-processing#Version after one that renames a draw
#[test]
fn a_re_evaluation_reads_a_value_drawn_that_the_version_before_does_not_hold() {
    let doubling = |item: &str| {
        item.replace(
            "<qti-template-processing>",
            r#"<qti-template-declaration identifier="DOUBLE" cardinality="single" base-type="integer"/>
            <qti-template-processing>"#,
        )
        .replace(
            r#"<qti-set-template-value identifier="SUM">"#,
            r#"<qti-set-template-value identifier="DOUBLE">
              <qti-sum><qti-variable identifier="A"/><qti-variable identifier="A"/></qti-sum>
            </qti-set-template-value>
            <qti-set-template-value identifier="SUM">"#,
        )
        .replace(
            r#"<qti-printed-variable identifier="A"/>"#,
            r#"<qti-printed-variable identifier="DOUBLE"/>"#,
        )
    };
    let delivered = sum(|item| doubling(&mistaken(item)));
    let renamed = |item: &str| doubling(item).replace(r#""A""#, r#""HALF""#);
    let reused = |item: &str| {
        renamed(item).replace(
            "<qti-template-processing>",
            r#"<qti-template-declaration identifier="A" cardinality="single" base-type="integer"/>
            <qti-template-processing>"#,
        )
    };
    let between = [sum(renamed), sum(reused)];
    let last = sum(|item| wider(&doubling(item)));
    for (seed, version) in SEEDS.flat_map(|seed| between.iter().map(move |version| (seed, version)))
    {
        let mut session = summed(&delivered, seed);
        let received = integers(&session, ["A", "B"]);
        session
            .reevaluate(&delivered, &delivered, version)
            .unwrap_or_else(|error| panic!("seed {seed}: {error}"));
        let mut session =
            ItemSession::restore(version, &session.save()).expect("the session restores");
        session
            .reevaluate(version, &delivered, &last)
            .unwrap_or_else(|error| panic!("seed {seed}: {error}"));
        assert_eq!(integers(&session, ["A", "B"]), received, "seed {seed}");
        assert_eq!(
            variable(&session, "SCORE"),
            Some(VariableValue::Single(Single::Float(1.0))),
            "seed {seed}"
        );
    }
}

/// The value a corrected rule gives a variable is not taken for a draw that
/// came out otherwise, though the variable first held one.
#[test]
fn re_evaluation_corrects_a_variable_that_held_a_draw_the_candidate_was_shown() {
    let reused = |item: &str| {
        item.replacen(
            r#"<qti-random-integer min="1" max="9"/>"#,
            r#"<qti-variable identifier="SUM"/>"#,
            1,
        )
        .replace(
            "<qti-template-processing>",
            r#"<qti-template-processing>
              <qti-set-template-value identifier="SUM"><qti-random-integer min="1" max="9"/></qti-set-template-value>"#,
        )
    };
    let (delivered, version) = (sum(|item| mistaken(&reused(item))), sum(reused));
    let mut session = summed(&delivered, 1);
    session
        .reevaluate(&delivered, &delivered, &version)
        .expect("it draws the same");
    assert_eq!(
        variable(&session, "SCORE"),
        Some(VariableValue::Single(Single::Float(1.0)))
    );
}

/// The session holds twice the draw of `A`, from which a version that draws
/// otherwise cannot compute it again, and one that draws alike does, however
/// often the constraint had the operands drawn.
///
/// qti/item-processing#Version that shows other values
#[test]
fn re_evaluation_against_a_version_whose_draw_the_session_does_not_hold_is_rejected() {
    let doubled = |item: &str| {
        item.replace(
            r#"<qti-set-template-value identifier="B">"#,
            r#"<qti-set-template-value identifier="A">
              <qti-product><qti-variable identifier="A"/><qti-base-value base-type="integer">2</qti-base-value></qti-product>
            </qti-set-template-value>
            <qti-set-template-value identifier="B">"#,
        )
        .replace(
            r#"<qti-set-template-value identifier="SUM">"#,
            r#"<qti-template-constraint>
              <qti-lt><qti-variable identifier="A"/><qti-variable identifier="B"/></qti-lt>
            </qti-template-constraint>
            <qti-set-template-value identifier="SUM">"#,
        )
    };
    let delivered = sum(|item| mistaken(&doubled(item)));
    let (same_draws, other_draws) = (sum(doubled), sum(|item| one_more_drawn(&doubled(item))));
    let mut rejected = 0;
    for seed in SEEDS {
        let closed = summed(&delivered, seed);
        let mut session = closed.clone();
        session
            .reevaluate(&delivered, &delivered, &same_draws)
            .unwrap_or_else(|error| panic!("seed {seed}: {error}"));
        assert_eq!(
            variable(&session, "SCORE"),
            Some(VariableValue::Single(Single::Float(1.0)))
        );
        let mut session = closed.clone();
        match session.reevaluate(&delivered, &delivered, &other_draws) {
            Ok(()) => assert_eq!(
                integers(&session, ["A", "B"]),
                integers(&closed, ["A", "B"]),
                "seed {seed}"
            ),
            Err(error) => {
                assert_eq!(error, ItemInputError::OtherValues);
                assert_eq!(session, closed);
                rejected += 1;
            }
        }
    }
    assert!(rejected > 0);
}

/// An item whose template processing sets `NUMBER` to `number` and `WORD` to
/// `word` and runs `rules` after, whose context variable `PLANETS` is `number`
/// by default, with `body` in its item body, and `feedback` after that.
fn templated((number, word): (i64, &str), [rules, body, feedback]: [&str; 3]) -> ItemContent {
    support::item_from(&format!(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" xmlns:m="http://www.w3.org/1998/Math/MathML" identifier="orbit" title="Orbit" time-dependent="false">
             <qti-context-declaration identifier="PLANETS" cardinality="single" base-type="integer">
               <qti-default-value><qti-value>{number}</qti-value></qti-default-value>
             </qti-context-declaration>
             <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"/>
             <qti-response-declaration identifier="TEXT" cardinality="single" base-type="integer"/>
             <qti-outcome-declaration identifier="SCENE" cardinality="single" base-type="identifier"/>
             <qti-template-declaration identifier="NUMBER" cardinality="single" base-type="integer" math-variable="true" param-variable="true"/>
             <qti-template-declaration identifier="WORD" cardinality="single" base-type="identifier"/>
             <qti-template-declaration identifier="MOONS" cardinality="ordered" base-type="string">
               <qti-default-value><qti-value>Phobos</qti-value><qti-value>Deimos</qti-value></qti-default-value>
             </qti-template-declaration>
             <qti-template-processing>
               <qti-set-template-value identifier="NUMBER"><qti-base-value base-type="integer">{number}</qti-base-value></qti-set-template-value>
               <qti-set-template-value identifier="WORD"><qti-base-value base-type="identifier">{word}</qti-base-value></qti-set-template-value>
               {rules}
             </qti-template-processing>
             <qti-item-body>{body}</qti-item-body>
             {feedback}
           </qti-assessment-item>"#
    ))
}

/// The outcome of a re-evaluation of a session of `parts`, whose variables
/// are 1 and `one`, against the same item with 2 and `two`, once an attempt
/// has begun and ended.
fn renumbered(parts: [&str; 3]) -> Result<(), ItemInputError> {
    reevaluated(&templated((1, "one"), parts), &templated((2, "two"), parts))
}

/// The outcome of a re-evaluation against `version` of a session of
/// `delivered`, once an attempt has begun and ended.
fn reevaluated(delivered: &ItemContent, version: &ItemContent) -> Result<(), ItemInputError> {
    let mut session = ItemSession::new(delivered, 1);
    session.begin(delivered, at(0)).expect("the attempt begins");
    session.submit(delivered, at(0)).expect("the attempt ends");
    session.reevaluate(delivered, delivered, version)
}

/// qti/item-processing#Version that shows other values
#[test]
fn re_evaluation_against_a_version_that_shows_the_candidate_otherwise_is_rejected() {
    let text = r#"<p><qti-text-entry-interaction response-identifier="TEXT"/></p>"#;
    for parts in [
        [
            "",
            r#"<p><qti-printed-variable identifier="NUMBER"/></p>"#,
            "",
        ],
        [
            "",
            r#"<p><qti-printed-variable identifier="MOONS" index="NUMBER"/></p>"#,
            "",
        ],
        ["", "<p><m:math><m:mi>NUMBER</m:mi></m:math></p>", ""],
        [
            "",
            r#"<div><object data="orbit.svg" type="image/svg+xml"><param name="moons" value="NUMBER" valuetype="DATA"/></object></div>"#,
            "",
        ],
        [
            "",
            r#"<qti-template-block template-identifier="WORD" identifier="one" show-hide="show"><qti-content-body><img src="one.png" alt="One moon"/></qti-content-body></qti-template-block>"#,
            "",
        ],
        [
            "",
            r#"<p><qti-template-inline template-identifier="WORD" identifier="two" show-hide="hide">No moon</qti-template-inline></p>"#,
            "",
        ],
        [
            "",
            r#"<qti-choice-interaction response-identifier="RESPONSE"><qti-simple-choice identifier="Mars">Mars</qti-simple-choice><qti-simple-choice identifier="two" template-identifier="WORD" show-hide="show">Two</qti-simple-choice></qti-choice-interaction>"#,
            "",
        ],
        [
            "",
            r#"<qti-portable-custom-interaction response-identifier="RESPONSE" module="dial" custom-interaction-type-identifier="urn:example:dial"><qti-interaction-markup><div/></qti-interaction-markup><qti-template-variable template-identifier="NUMBER"/></qti-portable-custom-interaction>"#,
            "",
        ],
        [
            "",
            r#"<qti-portable-custom-interaction response-identifier="RESPONSE" module="dial" custom-interaction-type-identifier="urn:example:dial"><qti-interaction-markup><div/></qti-interaction-markup><qti-context-variable identifier="PLANETS"/></qti-portable-custom-interaction>"#,
            "",
        ],
        [
            r#"<qti-set-default-value identifier="TEXT"><qti-variable identifier="NUMBER"/></qti-set-default-value>"#,
            text,
            "",
        ],
        [
            r#"<qti-set-default-value identifier="SCENE"><qti-variable identifier="WORD"/></qti-set-default-value>"#,
            r#"<qti-feedback-block outcome-identifier="SCENE" identifier="one" show-hide="show"><qti-content-body><p>One moon</p></qti-content-body></qti-feedback-block>"#,
            "",
        ],
    ] {
        assert_eq!(
            renumbered(parts),
            Err(ItemInputError::OtherValues),
            "{parts:?}"
        );
    }
}

/// qti/item-processing#Version that sets no default response
#[test]
fn a_field_that_a_rule_leaves_empty_shows_the_same_as_one_without_a_rule() {
    let field = r#"<p><qti-text-entry-interaction response-identifier="TEXT"/></p>"#;
    let emptied = templated(
        (1, "one"),
        [
            r#"<qti-set-default-value identifier="TEXT"><qti-null/></qti-set-default-value>"#,
            field,
            "",
        ],
    );
    let without = templated((1, "one"), ["", field, ""]);
    assert_eq!(reevaluated(&emptied, &without), Ok(()));
    assert_eq!(reevaluated(&without, &emptied), Ok(()));
}

/// qti/item-processing#Version that corrects what was not shown
#[test]
fn re_evaluation_against_a_version_that_corrects_what_the_candidate_did_not_see_is_accepted() {
    let feedback = r#"<qti-modal-feedback outcome-identifier="SCENE" identifier="none" show-hide="hide"><qti-content-body><p>It has <qti-printed-variable identifier="NUMBER"/>.</p></qti-content-body></qti-modal-feedback>"#;
    for parts in [
        ["", "<p>How many moons?</p>", ""],
        ["", "<p>How many moons?</p>", feedback],
        [
            "",
            r#"<qti-template-block template-identifier="WORD" identifier="three" show-hide="show"><qti-content-body><p><qti-printed-variable identifier="NUMBER"/></p></qti-content-body></qti-template-block>"#,
            "",
        ],
    ] {
        assert_eq!(renumbered(parts), Ok(()), "{parts:?}");
    }

    let content = tested(&printed((1, "one")));
    let mut session = TestSession::new(&content, at(0), 1);
    session
        .end_test(&content, at(1_000))
        .expect("the test ends before an item begins");
    assert_eq!(
        session.reevaluate(
            &content,
            at(2_000),
            &support::key("I1"),
            &printed((2, "two"))
        ),
        Ok(()),
        "an item no attempt began at showed nothing"
    );
}

/// The [`templated`] item of `values` that prints its number.
fn printed(values: (i64, &str)) -> ItemContent {
    templated(
        values,
        [
            "",
            r#"<p><qti-printed-variable identifier="NUMBER"/></p>"#,
            "",
        ],
    )
}

/// The test of the fixture `submission/individual` with `item` for each of
/// its items.
fn tested(item: &ItemContent) -> TestContent {
    let test = support::individual();
    TestContent::new(
        test.test().clone(),
        &BTreeMap::new(),
        test.test()
            .item_refs()
            .map(|item_ref| (item_ref.identifier.clone(), item.item().clone()))
            .collect(),
    )
    .expect("every reference has an item")
}

#[test]
fn a_later_re_evaluation_is_checked_against_the_version_delivered() {
    let content = tested(&printed((1, "one")));
    let first = support::key("I1");
    let mut session = TestSession::new(&content, at(0), 1);
    session.begin(&content, at(0)).expect("I1 begins");
    session
        .end_test(&content, at(1_000))
        .expect("the test ends");
    let silent = templated((1, "one"), ["", "<p>How many moons?</p>", ""]);
    let mut versioned = content.clone();
    for _ in 0..2 {
        session
            .reevaluate(&versioned, at(2_000), &first, &silent)
            .expect("it gives the values the candidate was shown");
        versioned = versioned
            .with_item_version(&first.reference, silent.clone())
            .expect("the test has I1");
    }
    assert_eq!(
        session.reevaluate(&versioned, at(3_000), &first, &printed((2, "two"))),
        Err(TestInputError::Item(ItemInputError::OtherValues))
    );
}

/// A review shows the item delivered in the order of the session, and a
/// scorer reads the labels chosen by it.
///
/// qti/item-processing#Version with another choice
#[test]
fn re_evaluation_keeps_the_order_the_choices_were_presented_in() {
    let of = |added: &str| {
        let body = format!(
            r#"<qti-choice-interaction class="qti-labels-upper-alpha" response-identifier="RESPONSE" shuffle="true">
                 {added}
                 <qti-simple-choice identifier="Mars">Mars</qti-simple-choice>
                 <qti-simple-choice identifier="Venus">Venus</qti-simple-choice>
                 <qti-simple-choice identifier="Earth">Earth</qti-simple-choice>
                 <qti-simple-choice identifier="Saturn">Saturn</qti-simple-choice>
               </qti-choice-interaction>"#
        );
        templated((1, "one"), ["", &body, ""])
    };
    let delivered = of("");
    let version = of(r#"<qti-simple-choice identifier="Pluto">Pluto</qti-simple-choice>"#);
    for seed in SEEDS {
        let mut session = ItemSession::new(&delivered, seed);
        session
            .begin(&delivered, at(0))
            .expect("the attempt begins");
        session
            .respond(&delivered, support::choice("Earth"))
            .expect("the choice is recorded");
        session.submit(&delivered, at(0)).expect("the attempt ends");
        let before = session.clone();
        session
            .reevaluate(&delivered, &delivered, &version)
            .expect("the version declares the same responses");
        assert_eq!(
            session.presented(&delivered, Feedback::Withheld),
            before.presented(&delivered, Feedback::Withheld),
            "seed {seed}"
        );
        assert_eq!(
            session.chosen_labels(&version),
            before.chosen_labels(&delivered),
            "seed {seed}"
        );
        assert_eq!(
            ItemSession::restore(&version, &session.save()).expect("the session restores"),
            session
        );
    }
}

/// qti/item-processing#Different response variable
#[test]
fn re_evaluation_against_a_version_whose_response_variables_differ_is_rejected() {
    let item = support::item("choice/single-selection");
    let mut session = ItemSession::new(&item, 1);
    session.begin(&item, at(0)).expect("the attempt begins");
    assert_eq!(
        session.reevaluate(&item, &item, &item),
        Err(ItemInputError::WrongState {
            input: ItemInput::Reevaluate,
            state: ItemState::Interacting,
        })
    );
    session.submit(&item, at(1_000)).expect("the attempt ends");
    let before = session.clone();
    let multiple = support::item_with("choice/single-selection", |text| {
        text.replace(
            r#"identifier="RESPONSE" cardinality="single""#,
            r#"identifier="RESPONSE" cardinality="multiple""#,
        )
    });
    let extra = support::item_with("choice/single-selection", |text| {
        text.replace(
            "<qti-outcome-declaration",
            r#"<qti-response-declaration identifier="ZONE" cardinality="single" base-type="identifier"/><qti-outcome-declaration"#,
        )
    });
    let both = support::item_with("choice/single-selection", |text| {
        text.replace(
            r#"identifier="RESPONSE" cardinality="single""#,
            r#"identifier="RESPONSE" cardinality="multiple""#,
        )
        .replace(
            "<qti-outcome-declaration",
            r#"<qti-response-declaration identifier="ZONE" cardinality="single" base-type="identifier"/><qti-outcome-declaration"#,
        )
    });
    for (version, variable) in [
        (&multiple, "RESPONSE"),
        (&extra, "ZONE"),
        (&both, "RESPONSE"),
    ] {
        assert_eq!(
            session.reevaluate(&item, &item, version),
            Err(ItemInputError::DifferentResponse(Identifier::from_static(
                variable
            )))
        );
        assert_eq!(session, before);
    }
}

/// qti/item-processing#Adaptive item of several attempts
#[test]
fn re_evaluation_of_several_attempts_against_an_adaptive_version_is_rejected() {
    let item = support::item("adaptive/hint-then-completion");
    let evaluated = |answers: &[&'static str]| {
        let mut session = ItemSession::new(&item, 1);
        for answer in answers {
            session.begin(&item, at(0)).expect("the attempt begins");
            session
                .respond(&item, support::choice(answer))
                .expect("the choice is recorded");
            session.submit(&item, at(0)).expect("the attempt ends");
        }
        session
    };
    let mut several = evaluated(&["Venus", "Mars"]);
    let before = several.clone();
    assert_eq!(
        several.reevaluate(&item, &item, &item),
        Err(ItemInputError::EarlierAttempts)
    );
    assert_eq!(several, before);
    let mut one = evaluated(&["Mars"]);
    one.reevaluate(&item, &item, &item)
        .expect("one attempt is evaluated whole");
    assert_eq!(
        variable(&one, "SCORE"),
        Some(VariableValue::Single(Single::Float(1.0)))
    );
}

/// qti/item-processing#Adaptive item with a hint taken
#[test]
fn re_evaluation_after_an_attempt_not_counted_against_an_adaptive_version_is_rejected() {
    let item = support::item_with("end-attempt/response-variables", |item| {
        item.replace(r#"title="Hint""#, r#"title="Hint" count-attempt="false""#)
            .replace(
                r#""ENDED_AS"><qti-base-value base-type="identifier">Default<"#,
                r#""completionStatus"><qti-base-value base-type="identifier">completed<"#,
            )
    });
    let mut session = ItemSession::new(&item, 1);
    session.begin(&item, at(0)).expect("the attempt begins");
    session
        .end_attempt(&item, at(0), &Identifier::from_static("HINT"))
        .expect("the hint is given");
    session
        .respond(
            &item,
            BTreeMap::from([(
                Identifier::from_static("RESPONSE"),
                VariableValue::Single(Single::String("Mars".to_owned())),
            )]),
        )
        .expect("the answer is recorded");
    session.submit(&item, at(0)).expect("the attempt ends");
    assert_eq!(session.num_attempts(), 1);
    assert_eq!(
        session.reevaluate(&item, &item, &item),
        Err(ItemInputError::EarlierAttempts)
    );
}

#[test]
fn re_evaluation_keeps_what_the_session_was_set_up_with_and_the_version_declares() {
    let version = |declarations: &str| {
        support::item_from(&format!(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="t" time-dependent="false">{declarations}</qti-assessment-item>"#
        ))
    };
    let a =
        r#"<qti-template-declaration identifier="A" cardinality="single" base-type="integer"/>"#;
    let b =
        r#"<qti-template-declaration identifier="B" cardinality="single" base-type="integer"/>"#;
    let first = version(&format!("{a}{b}"));
    let mut session = ItemSession::with_setup(
        &first,
        ItemSetup {
            seed: 9,
            context: Context {
                test_identifier: Some("t".to_owned()),
                ..Context::default()
            },
            template_defaults: ["A", "B"]
                .map(|name| (Identifier::from_static(name), integer(5)))
                .into(),
            validate_responses: true,
            max_attempts: 3,
        },
    )
    .expect("the setup is the item's");
    session.begin(&first, at(0)).expect("the attempt begins");
    session.submit(&first, at(1_000)).expect("the attempt ends");
    let mut saved = session.save();
    saved["state"]["state"] = "closed".into();
    saved["state"]["interactingSince"] = serde_json::Value::Null;
    saved["state"]["endedAttempt"] = serde_json::Value::Null;
    saved["state"]["comment"] = "I was unsure".into();
    let mut session = ItemSession::restore(&first, &saved).expect("the session restores");
    let second = version(b);
    session
        .reevaluate(&first, &first, &second)
        .expect("the version declares the same responses");
    let reevaluated = session.save();
    for member in [
        "numAttempts",
        "completionStatus",
        "durationMilliseconds",
        "stoppedInteracting",
        "validateResponses",
        "maxAttempts",
        "comment",
        "seed",
        "qtiContext",
    ] {
        assert_eq!(
            reevaluated["state"][member], saved["state"][member],
            "{member}"
        );
    }
    assert_eq!(variable(&session, "B"), Some(integer(5)));
    assert_eq!(
        ItemSession::restore(&second, &reevaluated).expect("the session restores"),
        session
    );
}

#[test]
fn re_evaluation_keeps_the_outcome_of_an_engine_only_when_the_version_declares_it_alike() {
    let content = support::test("adaptive-section/item-outcomes");
    let weight = Identifier::from_static("WEIGHT");
    let q1 = support::key("Q1");
    let mut session = TestSession::new(&content, at(0), 1);
    let engine = VariableValue::Single(Single::Float(2.5));
    session
        .stage(
            &content,
            at(0),
            &Identifier::from_static("A"),
            &support::identifiers(&["Q1"]),
            StageOutcomes {
                items: BTreeMap::from([(
                    q1.reference.clone(),
                    BTreeMap::from([(weight.clone(), engine.clone())]),
                )]),
                ..StageOutcomes::default()
            },
        )
        .expect("Q1 is in the pool");
    session.begin(&content, at(0)).expect("Q1 begins");
    session
        .end_test(&content, at(1_000))
        .expect("the test ends");
    let declared = r#"base-type="float" external-scored="externalMachine""#;
    let delivered = content.item(&q1.reference).expect("the test has Q1");
    let authored = delivered.item().to_xml();
    assert!(authored.contains(declared), "{authored}");
    for (now, kept, awaits) in [
        (declared, Some(&engine), false),
        (
            r#"base-type="float" external-scored="externalMachine" normal-maximum="2""#,
            Some(&engine),
            true,
        ),
        (r#"base-type="float""#, None, false),
        (
            r#"base-type="integer" external-scored="externalMachine""#,
            None,
            true,
        ),
    ] {
        let version = support::item_from(&authored.replace(declared, now));
        let mut item = session
            .item_session(&content, &q1)
            .expect("the test has Q1")
            .into_owned();
        item.reevaluate(delivered, delivered, &version)
            .expect("the version declares the same responses");
        let engine_outcomes: Vec<_> = item.engine_outcomes().map(|(_, value)| value).collect();
        assert_eq!(engine_outcomes, Vec::from_iter(kept), "{now}");
        let awaiting = item.awaiting_external_scores(&version);
        assert_eq!(!awaiting.is_empty(), awaits, "{now}");
    }
}
