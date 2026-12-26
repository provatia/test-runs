//! The numbers of a session's questions: those it gave the candidate and no
//! others, in the order it gave them, and the last of a test part where
//! nothing ahead can change it.

use std::collections::BTreeMap;

use provatia_qti::{AssessmentItem, Identifier};
use provatia_qti_runtime::{
    Move, PartWindow, StageOutcomes, TestContent, TestInputError, TestSession, TestSetup,
};

use crate::support::{
    adaptive_section, adaptive_subtests, at, choice, constant, identifiers, item_ref, key, points,
    rule, section, standing, subtests, test, test_part,
};

const LINEAR: [&str; 2] = ["linear", "individual"];

const TOGETHER: [&str; 2] = ["linear", "simultaneous"];

const NONLINEAR: [&str; 2] = ["nonlinear", "individual"];

const TIMED: &str = r#"<qti-time-limits max-time="10"/>"#;

fn never() -> String {
    rule("qti-pre-condition", "", &constant("boolean", "false"))
}

/// A branch rule to `target` that holds.
fn to(target: &str) -> String {
    let holds = constant("boolean", "true");
    rule("qti-branch-rule", &format!(r#"target="{target}""#), &holds)
}

/// The items `references`, one after the other.
fn items(references: &[&str]) -> String {
    let items = references.iter();
    items.map(|reference| item_ref(reference, "")).collect()
}

/// The number of each item of `session` that has one, as `I1:1 I3:2`, in
/// the order presented.
fn numbers(session: &TestSession, content: &TestContent) -> String {
    let numbers = session.question_numbers(content);
    let presented = session.presented_items(content).zip(numbers);
    let numbered = presented.filter_map(|((key, _), questions)| {
        let questions = questions?;
        assert_eq!(questions.clone().count(), 1, "{key} is one question");
        Some(format!("{key}:{}", questions.start()))
    });
    numbered.collect::<Vec<_>>().join(" ")
}

/// Where the candidate reads they are at each item, going on from one to the
/// next, as `I1 1/2`, or `I1 1` where the last number is not stated.
fn read(content: &TestContent) -> String {
    let mut session = TestSession::new(content, at(0), 1);
    let mut read = Vec::new();
    while let Some(standing) = standing(&session, content) {
        let position = session
            .position_of(&key(&standing))
            .expect("the session presents the item");
        let number = session.question_numbers(content)[position]
            .clone()
            .unwrap_or_else(|| panic!("{standing} has a number"));
        let last = session.last_question_number(content);
        let last = last.map_or_else(String::new, |last| format!("/{last}"));
        read.push(format!("{standing} {}{last}", number.start()));
        go_on(&mut session, content).unwrap_or_else(|error| panic!("{standing}: {error}"));
    }
    read.join(", ")
}

/// Goes on from the current item, or ends the test part at its last.
fn go_on(session: &mut TestSession, content: &TestContent) -> Result<(), TestInputError> {
    if session.moves(content, at(0)).next {
        session.navigate(content, at(0), Move::Next)
    } else {
        session.end_test_part(content, at(0))
    }
}

fn stage(session: &mut TestSession, content: &TestContent, items: &[&'static str]) {
    let section = session
        .stage_request(content)
        .expect("the session awaits a stage")
        .section;
    session
        .stage(
            content,
            at(0),
            &section,
            &identifiers(items),
            StageOutcomes::default(),
        )
        .expect("the pool holds the items");
}

/// The test of interpretation INT-124 of the conformance suite.
#[test]
fn the_questions_are_numbered_through_those_each_item_stands_for() {
    let plain = test("submission/individual");
    let stated = |questions: usize| {
        let items = ["I1", "I2"]
            .map(Identifier::from_static)
            .map(|reference| {
                let item = plain.item(&reference).expect("the test holds the item");
                let text = item.item().to_xml().replacen(
                    "<qti-assessment-item ",
                    &format!(r#"<qti-assessment-item data-questions="{questions}" "#),
                    usize::from(reference.as_str() == "I1"),
                );
                let item = AssessmentItem::read(&text).expect("the item reads");
                (reference, item)
            })
            .into_iter()
            .collect();
        TestContent::new(plain.test().clone(), &BTreeMap::new(), items)
            .expect("every reference has an item")
    };
    let numbers = |content: &TestContent| {
        let session = TestSession::new(content, at(0), 1);
        let last = session.last_question_number(content);
        (session.question_numbers(content), last)
    };
    assert_eq!(numbers(&plain), (vec![Some(1..=1), Some(2..=2)], Some(2)));
    assert_eq!(
        numbers(&stated(10)),
        (vec![Some(1..=10), Some(11..=11)], Some(11))
    );
    assert_eq!(numbers(&stated(0)), (vec![None, Some(1..=1)], Some(1)));
}

/// kernel/candidate-session#Question of a linear part
/// kernel/candidate-session#Test part passed over
/// kernel/candidate-session#Linear part that may pass over an item
#[test]
fn a_question_passed_over_is_not_counted_and_a_part_that_may_pass_over_one_has_no_last() {
    let plain = |identifier, modes, references: &[&str]| {
        let held = section(&format!("S{identifier}"), &items(references));
        test_part(identifier, modes, &held)
    };
    let passed = test_part(
        "P2",
        NONLINEAR,
        &(never() + &section("S2", &items(&["I3", "I4"]))),
    );
    let left_by = test_part("P1", LINEAR, &(to("P3") + &section("S1", &items(&["I1"]))));
    let one_part = |held: &str| vec![test_part("P1", LINEAR, held)];
    let two_sections = |of_first: &str, of_second: &str| {
        let first = section("S1", &(of_first.to_owned() + &items(&["I1", "I2"])));
        first + &section("S2", &(of_second.to_owned() + &items(&["I3", "I4"])))
    };
    for (name, parts, expected) in [
        (
            "a linear part, and one after a part passed over",
            vec![
                plain("P1", LINEAR, &["I1", "I2"]),
                passed.clone(),
                plain("P3", NONLINEAR, &["I5", "I6"]),
            ],
            "I1 1/2, I2 2/2, I5 3/4, I6 4/4",
        ),
        (
            "a part that a branch rule leads past",
            vec![
                left_by,
                plain("P2", NONLINEAR, &["I2", "I3"]),
                plain("P3", TOGETHER, &["I4", "I5"]),
            ],
            "I1 1/1, I4 2/3, I5 3/3",
        ),
        (
            "an item whose pre-condition is false",
            one_part(&section(
                "S1",
                &(items(&["I1"]) + &item_ref("I2", &never()) + &items(&["I3"])),
            )),
            "I1 1, I3 2/2",
        ),
        (
            "a section whose pre-condition is false",
            one_part(&two_sections("", &never())),
            "I1 1, I2 2",
        ),
        (
            "a section whose pre-condition is behind the candidate",
            one_part(&two_sections(
                &rule("qti-pre-condition", "", &constant("boolean", "true")),
                "",
            )),
            "I1 1/4, I2 2/4, I3 3/4, I4 4/4",
        ),
        (
            "an item with a branch rule",
            one_part(&section(
                "S1",
                &(items(&["I1"]) + &item_ref("I2", &to("I4")) + &items(&["I3", "I4"])),
            )),
            "I1 1, I2 2, I4 3/3",
        ),
        (
            "a section with a branch rule",
            one_part(&(two_sections(&to("S3"), "") + &section("S3", &items(&["I5"])))),
            "I1 1, I2 2, I5 3/3",
        ),
        (
            "a rule of the last item, which leads past none",
            one_part(&section(
                "S1",
                &(items(&["I1"]) + &item_ref("I2", &to("EXIT_TEST"))),
            )),
            "I1 1/2, I2 2/2",
        ),
        (
            "rules that a nonlinear part ignores",
            vec![test_part(
                "P1",
                NONLINEAR,
                &section(
                    "S1",
                    &(item_ref("I1", &to("I3")) + &item_ref("I2", &never()) + &items(&["I3"])),
                ),
            )],
            "I1 1/3, I2 2/3, I3 3/3",
        ),
    ] {
        assert_eq!(read(&points(&parts)), expected, "{name}");
    }
}

/// kernel/candidate-session#Adaptive section in a linear part
#[test]
fn a_stage_is_numbered_when_it_arrives_and_a_part_that_awaits_one_has_no_last() {
    let content = adaptive_subtests();
    let mut session = TestSession::new(&content, at(0), 1);
    assert_eq!(session.last_question_number(&content), None);
    assert_eq!(numbers(&session, &content), "");
    stage(&mut session, &content, &["I2", "I1"]);
    assert_eq!(session.last_question_number(&content), None);
    assert_eq!(numbers(&session, &content), "I2:1");
    for _ in 0..2 {
        go_on(&mut session, &content).expect("the candidate goes on");
    }
    assert_eq!(numbers(&session, &content), "I2:1 I1:2");
    stage(&mut session, &content, &[]);
    assert_eq!(standing(&session, &content).as_deref(), Some("I3"));
    assert_eq!(numbers(&session, &content), "I2:1 I1:2 I3:3");
    assert_eq!(session.last_question_number(&content), Some(3));
    session
        .end_test(&content, at(0))
        .expect("the candidate ends the test");
    assert_eq!(session.last_question_number(&content), None, "at no item");
}

#[test]
fn a_part_before_an_adaptive_one_has_a_last_question() {
    let adaptive = adaptive_section("A", "", &items(&["Q1", "Q2"]));
    let content = points(&[
        test_part("P1", LINEAR, &section("S1", &items(&["I1", "I2"]))),
        test_part("P2", LINEAR, &adaptive),
    ]);
    let session = TestSession::new(&content, at(0), 1);
    assert_eq!(session.last_question_number(&content), Some(2));
}

/// kernel/candidate-session#Stage between questions already listed
#[test]
fn a_stage_between_questions_already_listed_is_numbered_after_them() {
    let listed = section("S1", &items(&["I1"]))
        + &adaptive_section("A", "", &items(&["Q1", "Q2", "Q3"]))
        + &section("S2", &items(&["I2"]));
    let content = points(&[
        test_part("P1", NONLINEAR, &listed),
        test_part("P2", LINEAR, &section("S3", &items(&["I3"]))),
    ]);
    let mut session = TestSession::new(&content, at(0), 1);
    assert_eq!(numbers(&session, &content), "I1:1 I2:2");
    assert_eq!(session.last_question_number(&content), None);
    go_on(&mut session, &content).expect("the section follows I1");
    stage(&mut session, &content, &["Q1", "Q2"]);
    assert_eq!(numbers(&session, &content), "I1:1 Q1:3 Q2:4 I2:2");
    assert_eq!(
        session.moves(&content, at(0)).items,
        ["I1", "I2", "Q1", "Q2"].map(key),
        "the items follow in the order of their numbers"
    );
    for _ in 0..2 {
        go_on(&mut session, &content).expect("the candidate goes on");
    }
    stage(&mut session, &content, &["Q3"]);
    assert_eq!(numbers(&session, &content), "I1:1 Q1:3 Q2:4 Q3:5 I2:2");
    assert_eq!(session.last_question_number(&content), None);
    go_on(&mut session, &content).expect("the section follows Q3");
    stage(&mut session, &content, &[]);
    assert_eq!(session.last_question_number(&content), Some(5));
    session
        .end_test_part(&content, at(0))
        .expect("the candidate ends the part");
    assert_eq!(numbers(&session, &content), "I1:1 Q1:3 Q2:4 Q3:5 I2:2 I3:6");
}

/// The items `I2` and `I3` follow the current one, `I4` is passed over, and
/// `I5` is in a section of its own.
///
/// kernel/candidate-session#Test part ended at its first question
/// kernel/review#Linear part left early
#[test]
fn an_end_no_rule_asks_for_counts_what_the_candidate_would_have_been_given() {
    let first = section(
        "S1",
        &(TIMED.to_owned() + &items(&["I1", "I2", "I3"]) + &item_ref("I4", &never())),
    );
    let content = |modes, limits: &str| {
        let held = limits.to_owned() + &first + &section("S2", &items(&["I5"]));
        let passed = never() + &section("S3", &items(&["I6"]));
        points(&[
            test_part("P1", modes, &held),
            test_part("P2", LINEAR, &passed),
            test_part("P3", LINEAR, &section("S4", &items(&["I7", "I8"]))),
        ])
    };
    let through_the_part = "I1:1 I2:2 I3:3 I5:4 I7:5";
    let through_the_test = "I1:1 I2:2 I3:3 I5:4 I7:5 I8:6";
    for modes in [LINEAR, TOGETHER] {
        let content = content(modes, "");
        let created = TestSession::new(&content, at(0), 1);
        let mut session = created.clone();
        session
            .end_test_part(&content, at(1_000))
            .expect("the candidate ends the part");
        assert_eq!(numbers(&session, &content), through_the_part);

        let mut session = created.clone();
        session
            .end_test(&content, at(1_000))
            .expect("the candidate ends the test");
        assert_eq!(numbers(&session, &content), through_the_test);

        let mut session = created.clone();
        session
            .suspend(&content, at(1_000))
            .expect("the session suspends");
        session
            .terminate(&content, at(2_000))
            .expect("the session is terminated");
        assert_eq!(numbers(&session, &content), through_the_test);

        let mut session = created;
        session
            .end_elapsed(&content, at(10_000))
            .expect("every item is held");
        assert_eq!(standing(&session, &content).as_deref(), Some("I5"));
        assert_eq!(numbers(&session, &content), "I1:1 I2:2 I3:3 I5:4");
        assert_eq!(session.last_question_number(&content), Some(4));
    }

    let content = content(LINEAR, r#"<qti-time-limits max-time="5"/>"#);
    let mut session = TestSession::new(&content, at(0), 1);
    session
        .end_elapsed(&content, at(5_000))
        .expect("every item is held");
    assert_eq!(numbers(&session, &content), through_the_part);
}

#[test]
fn a_section_whose_time_ends_gives_no_question_after_the_one_it_leads_to() {
    let timed = section("S1", &(TIMED.to_owned() + &items(&["I1", "I2"])));
    let held = timed + &section("S2", &items(&["I3", "I4"]));
    let content = points(&[test_part("P1", LINEAR, &held)]);
    let mut session = TestSession::new(&content, at(0), 1);
    session
        .end_elapsed(&content, at(10_000))
        .expect("every item is held");
    assert_eq!(numbers(&session, &content), "I1:1 I2:2 I3:3");
    assert_eq!(session.last_question_number(&content), Some(4));
}

/// The rule that leads past `I2` reads the response left unsubmitted at the
/// end, which a test part of simultaneous submission takes only with all its
/// others.
#[test]
fn an_end_counts_what_would_have_followed_the_response_it_submits() {
    let answered = r#"<qti-gte><qti-variable identifier="TOTAL"/><qti-base-value base-type="integer">1</qti-base-value></qti-gte>"#;
    let past = rule("qti-branch-rule", r#"target="I3""#, answered);
    let held = section("S1", &(item_ref("I1", &past) + &items(&["I2", "I3"])));
    for (modes, answer, expected) in [
        (LINEAR, "A", "I1:1 I2:2 I3:3"),
        (LINEAR, "B", "I1:1 I3:2"),
        (TOGETHER, "B", "I1:1 I2:2 I3:3"),
    ] {
        let content = points(&[test_part("P1", modes, &held)]);
        let mut session = TestSession::new(&content, at(0), 1);
        session.begin(&content, at(0)).expect("I1 begins");
        session
            .respond(&content, at(0), &key("I1"), choice(answer))
            .expect("I1 takes a response");
        session
            .end_test(&content, at(0))
            .expect("the candidate ends the test");
        assert_eq!(numbers(&session, &content), expected, "{modes:?} {answer}");
    }
}

/// Of a test part whose items are all open, a candidate who goes on opens the
/// first alone.
#[test]
fn an_end_counts_what_would_have_followed_the_items_opened_on_the_way() {
    let opened = |item: &str| {
        let attempts = format!(r#"<qti-variable identifier="{item}.numAttempts"/>"#);
        let one = constant("integer", "1");
        rule(
            "qti-pre-condition",
            "",
            &format!("<qti-gte>{attempts}{one}</qti-gte>"),
        )
    };
    let read = item_ref("I3", &opened("I1")) + &item_ref("I4", &opened("I2"));
    let content = points(&[
        test_part("P1", NONLINEAR, &section("S1", &items(&["I1", "I2"]))),
        test_part("P2", LINEAR, &section("S2", &read)),
    ]);
    let mut session = TestSession::new(&content, at(0), 1);
    session
        .end_test(&content, at(0))
        .expect("the candidate ends the test");
    assert_eq!(numbers(&session, &content), "I1:1 I2:2 I3:3");

    let timed = TIMED.to_owned() + &items(&["I1", "I2"]) + &item_ref("I3", &opened("I2"));
    let held = section("S1", &timed) + &section("S2", &items(&["I4"]));
    let content = points(&[test_part("P1", LINEAR, &held)]);
    let mut session = TestSession::new(&content, at(0), 1);
    session
        .end_elapsed(&content, at(10_000))
        .expect("every item is held");
    assert_eq!(numbers(&session, &content), "I1:1 I2:2 I3:3 I4:4");
}

/// On the way stand the template default of `I2`, which the pre-condition of
/// `I3` reads, and an adaptive section, whose branch rule leads past `I4`.
#[test]
fn an_end_counts_what_would_have_followed_a_default_and_an_adaptive_section() {
    let five = constant("integer", "5");
    let default = rule(
        "qti-template-default",
        r#"template-identifier="POINTS""#,
        &five,
    );
    let reads = rule(
        "qti-pre-condition",
        "",
        &format!(r#"<qti-gte><qti-variable identifier="I2.POINTS"/>{five}</qti-gte>"#),
    );
    let first = items(&["I1"]) + &item_ref("I2", &default) + &item_ref("I3", &reads);
    let held = section("S1", &first)
        + &adaptive_section("A", &to("S3"), &items(&["Q1"]))
        + &section("S2", &items(&["I4"]))
        + &section("S3", &items(&["I5"]));
    let content = points(&[test_part("P1", LINEAR, &held)]);
    let mut session = TestSession::new(&content, at(0), 1);
    session
        .end_test(&content, at(0))
        .expect("the candidate ends the test");
    assert_eq!(numbers(&session, &content), "I1:1 I2:2 I3:3 I5:4");
}

#[test]
fn an_end_while_a_stage_is_awaited_counts_what_follows_its_section() {
    let content = adaptive_subtests();
    let created = TestSession::new(&content, at(0), 1);
    let mut suspended = created.clone();
    suspended
        .suspend(&content, at(0))
        .expect("the session suspends");
    for mut session in [created, suspended] {
        session
            .terminate(&content, at(0))
            .expect("the session is terminated");
        assert_eq!(numbers(&session, &content), "I3:1");
    }

    let held = adaptive_section("A", "", &items(&["Q1"])) + &section("S2", &items(&["I1", "I2"]));
    let content = points(&[
        test_part("P1", NONLINEAR, &held),
        test_part("P2", LINEAR, &section("S3", &items(&["I3"]))),
    ]);
    let mut session = TestSession::new(&content, at(0), 1);
    assert_eq!(numbers(&session, &content), "");
    session
        .terminate(&content, at(0))
        .expect("the session is terminated");
    assert_eq!(numbers(&session, &content), "I1:1 I2:2 I3:3");
}

/// kernel/candidate-session#Test part closed before the attempt started
#[test]
fn the_questions_of_a_part_closed_before_the_start_are_counted() {
    let content = subtests();
    let window = |opens: i64| PartWindow {
        opens: at(opens),
        closes: at(opens + 1_000),
    };
    let started = |start| {
        let part_schedule = BTreeMap::from([
            (Identifier::from_static("math"), window(0)),
            (Identifier::from_static("english"), window(1_000)),
        ]);
        let setup = TestSetup {
            part_schedule,
            ..TestSetup::new(1)
        };
        TestSession::with_setup(&content, at(start), setup).expect("the setup gives no context")
    };
    let late = started(1_500);
    assert_eq!(standing(&late, &content).as_deref(), Some("I3"));
    assert_eq!(numbers(&late, &content), "I1:1 I2:2 I3:3");
    let mut waiting = started(0);
    waiting
        .end_test_part(&content, at(500))
        .expect("the candidate ends math");
    waiting
        .terminate(&content, at(600))
        .expect("the session is terminated");
    assert_eq!(numbers(&waiting, &content), "I1:1 I2:2 I3:3");
}
