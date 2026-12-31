//! Moving through a test session: the moves it reports and takes, what a
//! move submits, the pre-conditions, branch rules, and template defaults it
//! evaluates, and the end of a test part.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use provatia_qti::{Identifier, Single, VariableValue};
use provatia_qti_runtime::{
    ItemKey, ItemState, ItemsNeeded, Move, Restored, StageOutcomes, TestContent, TestInputError,
    TestSession, TestState,
};

use crate::support::{
    adaptive_section, at, choice, constant, item_ref, key, points, rule, section, standing, test,
    test_part, test_with,
};

const LINEAR: [&str; 2] = ["linear", "individual"];

const NONLINEAR: [&str; 2] = ["nonlinear", "individual"];

/// Whether the test's `TOTAL` is `operator` `value`, as an expression.
fn total(operator: &str, value: &str) -> String {
    format!(
        r#"<qti-{operator}><qti-variable identifier="TOTAL"/>{}</qti-{operator}>"#,
        constant("integer", value)
    )
}

fn pre_condition(expression: &str) -> String {
    rule("qti-pre-condition", "", expression)
}

/// The items and adaptive sections `session` stands at until it has ended,
/// the candidate answering each item with `B`, and no engine having a stage.
fn path(mut session: TestSession, content: &TestContent) -> String {
    let mut stood = Vec::new();
    let mut now = 0;
    while let Some(stands) = standing(&session, content) {
        now += 1_000;
        if let Some(request) = session.stage_request(content) {
            session.no_stage(content, at(now), &request.section)
        } else {
            session.begin(content, at(now)).expect("the item begins");
            session
                .respond(content, at(now), &key(&stands), choice("B"))
                .expect("the item takes a response");
            if session.moves(content, at(now)).next {
                session.navigate(content, at(now), Move::Next)
            } else {
                session.end_test_part(content, at(now))
            }
        }
        .unwrap_or_else(|error| panic!("{stands} is left: {error}"));
        stood.push(stands);
    }
    stood.join(" ")
}

/// The section `S`, which draws `draws` times with replacement of its members
/// `held`.
fn drill(draws: usize, held: &str) -> String {
    let selection = format!(r#"<qti-selection select="{draws}" with-replacement="true"/>"#);
    section("S", &(selection + held))
}

/// qti/test-processing#Exit from one draw of a section
#[test]
fn a_section_drawn_again_is_entered_and_left_at_each_draw() {
    let unanswered = pre_condition(&total("lt", "1"));
    let leave = |target: &str, expression: &str| {
        let target = format!(r#"target="{target}""#);
        rule("qti-branch-rule", &target, expression)
    };
    let done = leave("EXIT_SECTION", &total("gte", "1"));
    let always = leave("EXIT_SECTION", &constant("boolean", "true"));
    let never_false = pre_condition(&constant("boolean", "true"));
    let one = |held: &str| section("N", &format!("{held}{}", item_ref("I1", "")));
    for (name, drill, expected) in [
        ("no rule", drill(2, &one("")), "I1[1] I1[2] I3"),
        ("a pre-condition", drill(3, &one(&unanswered)), "I1[1] I3"),
        ("a branch rule", drill(3, &one(&done)), "I1[1] I3"),
        (
            "a branch rule to an item",
            drill(3, &one(&leave("I3", &total("gte", "1")))),
            "I1[1] I3",
        ),
        (
            "a rule of a section inside the one drawn",
            drill(3, &section("O", &one(&unanswered))),
            "I1[1] I3",
        ),
        (
            "a rule of the one drawn and of a section inside it",
            drill(3, &section("O", &(unanswered.clone() + &one(&never_false)))),
            "I1[1] I3",
        ),
        (
            "an item that leaves the section",
            drill(
                2,
                &section("N", &(item_ref("I1", &always) + &item_ref("I2", ""))),
            ),
            "I1[1] I1[2] I3",
        ),
        (
            "an item that leaves a section inside the one drawn",
            drill(
                2,
                &section(
                    "O",
                    &section("N", &(item_ref("I1", &always) + &item_ref("I2", ""))),
                ),
            ),
            "I1[1] I1[2] I3",
        ),
    ] {
        let closing = section("C", &item_ref("I3", ""));
        let content = points(&[test_part("P1", LINEAR, &(drill + &closing))]);
        let session = TestSession::new(&content, at(0), 1);
        let certain = (name == "no rule").then_some(3);
        assert_eq!(session.last_question_number(&content), certain, "{name}");
        assert_eq!(path(session, &content), expected, "{name}");
    }
}

/// Another member of the section around it may stand between two draws, and a
/// pre-condition may draw a random number.
#[test]
fn a_draw_of_a_section_is_another_wherever_it_stands_and_whatever_the_one_before_was() {
    let shuffled = r#"<qti-ordering shuffle="true"/>"#;
    let one = |held: &str| section("N", &format!("{held}{}", item_ref("I1", "")));
    let passes = |held: &str, draws: usize| {
        let selection = format!(r#"<qti-selection select="{draws}" with-replacement="true"/>"#);
        let drill = section("S", &format!("{selection}{shuffled}{held}"));
        let content = points(&[test_part("P1", LINEAR, &drill)]);
        (0..60).map(move |seed| {
            let session = TestSession::new(&content, at(0), seed);
            let presented = session.presented_items(&content);
            let plan: Vec<String> = presented.map(|(key, _)| key.to_string()).collect();
            (plan.join(" "), path(session, &content))
        })
    };
    let unanswered = pre_condition(&total("lt", "1"));
    let between: BTreeSet<String> = passes(&(one(&unanswered) + &item_ref("I2", "")), 3)
        .filter(|(plan, _)| plan == "I1[1] I2[1] I1[2]")
        .map(|(_, path)| path)
        .collect();
    assert_eq!(between, ["I1[1] I2[1]".to_owned()].into());
    let chance = pre_condition(&format!(
        r#"<qti-lt><qti-random-float max="1"/>{}</qti-lt>"#,
        constant("float", "0.5")
    ));
    let paths: BTreeSet<String> = passes(&one(&chance), 2).map(|(_, path)| path).collect();
    let every = ["", "I1[1]", "I1[1] I1[2]", "I1[2]"];
    assert_eq!(paths, every.map(str::to_owned).into());
}

#[test]
fn a_pre_condition_is_evaluated_once_where_the_session_enters_what_declares_it() {
    let first = |held: &str| section("S1", &item_ref("I1", held));
    let before = pre_condition(&total("lt", "1"));
    let after = pre_condition(&total("gte", "1"));
    let never = pre_condition(&constant("boolean", "false"));
    let both = pre_condition(&constant("boolean", "true")) + &before;
    let null = pre_condition("<qti-gt><qti-null/><qti-null/></qti-gt>");
    let two = |held: &str| {
        section(
            "S2",
            &format!("{held}{}{}", item_ref("I2", ""), item_ref("I3", "")),
        )
    };
    let outer = |held: &str| {
        let inner = section("S3", &item_ref("I2", ""));
        section("S2", &format!("{held}{}{inner}", item_ref("I1", "")))
    };
    for (name, parts, expected) in [
        (
            "a section entered is not left when its pre-condition turns false",
            vec![test_part("P1", LINEAR, &outer(&before))],
            "I1 I2",
        ),
        (
            "a section whose pre-condition is false is skipped whole",
            vec![test_part("P1", LINEAR, &(first("") + &two(&before)))],
            "I1",
        ),
        (
            "one pre-condition of two that is false skips",
            vec![test_part("P1", LINEAR, &(first("") + &two(&both)))],
            "I1",
        ),
        (
            "a pre-condition that is NULL does not skip",
            vec![test_part("P1", LINEAR, &(first("") + &two(&null)))],
            "I1 I2 I3",
        ),
        (
            "a part reads the outcomes of a part that submitted its items together",
            vec![
                test_part("P1", ["nonlinear", "simultaneous"], &first("")),
                test_part("P2", LINEAR, &(after + &two(""))),
            ],
            "I1 I2 I3",
        ),
        (
            "the first item of a linear part is skipped",
            vec![test_part(
                "P1",
                LINEAR,
                &section("S1", &(item_ref("I1", &never) + &item_ref("I2", ""))),
            )],
            "I2",
        ),
        (
            "that of a nonlinear part is not",
            vec![test_part(
                "P1",
                NONLINEAR,
                &section("S1", &(item_ref("I1", &never) + &item_ref("I2", ""))),
            )],
            "I1 I2",
        ),
        (
            "an adaptive section is skipped",
            vec![test_part(
                "P1",
                LINEAR,
                &(first("") + &adaptive_section("A", &before, &item_ref("Q", "")) + &two("")),
            )],
            "I1 I2 I3",
        ),
    ] {
        let content = points(&parts);
        assert_eq!(
            path(TestSession::new(&content, at(0), 1), &content),
            expected,
            "{name}"
        );
    }
}

/// The branch rule of `S1` leads to `S3`, whose item is `I4`. The test of
/// interpretation INT-125 of the conformance suite.
///
/// qti/test-processing#Branch rule of a section whose last item is skipped
#[test]
fn the_branch_rules_of_a_section_are_evaluated_however_the_candidate_leaves_it() {
    let never = pre_condition(&constant("boolean", "false"));
    let to = |target: &str| {
        rule(
            "qti-branch-rule",
            &format!(r#"target="{target}""#),
            &constant("boolean", "true"),
        )
    };
    let first = |held: &str| section("S1", &(to("S3") + held));
    let last_skipped = item_ref("I1", "") + &item_ref("I2", &never);
    let rest = section("S2", &item_ref("I3", "")) + &section("S3", &item_ref("I4", ""));
    let inner = section(
        "S0",
        &(first(&last_skipped) + &section("S2", &item_ref("I3", ""))),
    ) + &section("S3", &item_ref("I4", ""));
    let skipped_section = section("S5", &(never.clone() + &item_ref("I2", "")));
    let entered_empty = section("S5", &(to("I5") + &item_ref("I2", &never)));
    for (name, held, expected) in [
        (
            "its last item is skipped",
            first(&last_skipped) + &rest,
            "I1 I4",
        ),
        ("it is nested", inner, "I1 I4"),
        (
            "its last section is skipped",
            first(&(item_ref("I1", "") + &skipped_section)) + &rest,
            "I1 I4",
        ),
        (
            "a section that presented nothing has none to evaluate",
            section("S1", &item_ref("I1", ""))
                + &entered_empty
                + &rest
                + &section("S6", &item_ref("I5", "")),
            "I1 I3 I4 I5",
        ),
        (
            "its last section is left by a branch to its end",
            first(&section(
                "S5",
                &(item_ref("I1", &to("EXIT_SECTION")) + &item_ref("I2", "")),
            )) + &rest,
            "I1 I4",
        ),
        (
            "a jump out of it evaluates none of its rules",
            first(&item_ref("I1", &to("I3"))) + &rest,
            "I1 I3 I4",
        ),
        (
            "an adaptive section follows",
            first(&last_skipped) + &adaptive_section("A", "", &item_ref("Q", "")) + &rest,
            "I1 I4",
        ),
    ] {
        let content = points(&[test_part("P1", LINEAR, &held)]);
        assert_eq!(
            path(TestSession::new(&content, at(0), 1), &content),
            expected,
            "{name}"
        );
    }

    let limited = to("S3") + r#"<qti-time-limits max-time="10"/>"#;
    let item = item_ref("I1", "");
    for elapsed in [
        section("S1", &(limited.clone() + &item)),
        section(
            "S1",
            &(limited.clone() + &section("S5", &(to("S2") + &item))),
        ),
        adaptive_section("S1", &limited, &item),
    ] {
        let content = points(&[test_part("P1", LINEAR, &(elapsed + &rest))]);
        let mut session = TestSession::new(&content, at(0), 1);
        if session.awaits_stage() {
            session
                .stage(
                    &content,
                    at(0),
                    &Identifier::from_static("S1"),
                    &[Identifier::from_static("I1")],
                    StageOutcomes::default(),
                )
                .expect("I1 is in the pool");
        }
        session
            .end_elapsed(&content, at(10_000))
            .expect("every item is held");
        assert_eq!(standing(&session, &content).as_deref(), Some("I4"));
    }
}

/// The test of interpretation INT-126 of the conformance suite.
///
/// qti/test-processing#Branch rule to an item the session does not present
#[test]
fn a_branch_rule_to_what_the_session_does_not_present_ahead_is_passed_over() {
    let to = |target: &str| {
        rule(
            "qti-branch-rule",
            &format!(r#"target="{target}""#),
            &constant("boolean", "true"),
        )
    };
    let last = section("S2", &item_ref("I5", ""));
    let selected = r#"<qti-selection select="1"/>"#;
    let pool = |first: &str| {
        section("S0", &item_ref("I1", first))
            + &section(
                "S1",
                &format!("{selected}{}{}", item_ref("I2", ""), item_ref("I3", "")),
            )
            + &last
    };
    let content = |first: &str| points(&[test_part("P1", LINEAR, &pool(first))]);
    for seed in 0..10 {
        let presented = path(TestSession::new(&content(""), at(0), seed), &content(""));
        let left_out = if presented.contains("I2") { "I3" } else { "I2" };
        let alone = content(&to(left_out));
        assert_eq!(
            path(TestSession::new(&alone, at(0), seed), &alone),
            presented
        );
        let then = content(&(to(left_out) + &to("I5")));
        assert_eq!(path(TestSession::new(&then, at(0), seed), &then), "I1 I5");
    }

    let shuffled = section(
        "S1",
        &format!(
            r#"<qti-ordering shuffle="true"/>{}{}{}"#,
            item_ref("I1", &to("I3")),
            item_ref("I2", ""),
            item_ref("I3", "")
        ),
    ) + &last;
    let content = points(&[test_part("P1", LINEAR, &shuffled)]);
    for seed in 0..20 {
        let path = path(TestSession::new(&content, at(0), seed), &content);
        assert!(path.ends_with("I5"), "seed {seed}: {path}");
    }

    let none = section(
        "S1",
        &format!(r#"<qti-selection select="0"/>{}"#, item_ref("I2", "")),
    );
    let content = points(&[
        test_part(
            "P1",
            LINEAR,
            &(to("P2") + &section("S0", &item_ref("I1", ""))),
        ),
        test_part("P2", LINEAR, &none),
        test_part("P3", LINEAR, &last),
    ]);
    assert_eq!(
        path(TestSession::new(&content, at(0), 1), &content),
        "I1 I5"
    );
}

/// qti/test-processing#Section whose pre-condition draws a random number
#[test]
fn a_section_is_entered_or_skipped_whole_when_its_pre_condition_draws() {
    let even = pre_condition(&format!(
        r#"<qti-equal tolerance-mode="exact"><qti-random-integer min="0" max="1"/>{}</qti-equal>"#,
        constant("integer", "0")
    ));
    let never = pre_condition(&constant("boolean", "false"));
    let drawn = |first: &str| {
        let items = item_ref("I2", first) + &item_ref("I3", "") + &item_ref("I4", "");
        section("S2", &(even.clone() + &items))
    };
    let start = section("S1", &item_ref("I1", ""));
    for (name, sections, paths) in [
        (
            "after an item",
            start.clone() + &drawn(""),
            ["I1", "I1 I2 I3 I4"],
        ),
        (
            "after an item, its first item skipped",
            start.clone() + &drawn(&never),
            ["I1", "I1 I3 I4"],
        ),
        (
            "at the start of a part",
            drawn("") + &start,
            ["I1", "I2 I3 I4 I1"],
        ),
    ] {
        let content = points(&[test_part("P1", LINEAR, &sections)]);
        let taken: BTreeSet<String> = (0..64)
            .map(|seed| path(TestSession::new(&content, at(0), seed), &content))
            .collect();
        assert_eq!(taken, paths.map(String::from).into(), "{name}");
    }
}

/// The pre-condition holds when the session enters the section, and not
/// once the first stage was answered.
#[test]
fn an_adaptive_section_entered_asks_for_its_next_stage_whatever_its_pre_condition() {
    let pool = item_ref("Q1", "") + &item_ref("Q2", "");
    let adaptive = adaptive_section("A", &pre_condition(&total("lt", "1")), &pool);
    let content = points(&[test_part("P1", LINEAR, &adaptive)]);
    let section = Identifier::from_static("A");
    let mut session = TestSession::new(&content, at(0), 1);
    for reference in ["Q1", "Q2"] {
        let stage = [Identifier::from_static(reference)];
        session
            .stage(
                &content,
                at(1_000),
                &section,
                &stage,
                StageOutcomes::default(),
            )
            .unwrap_or_else(|error| panic!("{reference}: {error}"));
        assert_eq!(session.finished_adaptive_sections(), []);
        assert!(!session.awaits_stage(), "{reference} is presented");
        session.begin(&content, at(1_000)).expect("the item begins");
        session
            .respond(&content, at(1_000), &key(reference), choice("B"))
            .expect("the item takes a response");
        session
            .navigate(&content, at(2_000), Move::Next)
            .expect("the stage is exhausted");
        assert!(session.awaits_stage());
        let request = session.stage_request(&content).expect("A is awaited");
        assert_eq!(request.reported, [key(reference)], "the last stage alone");
    }
    let seed =
        |position| session.save_instance(position).expect("it is held")["state"]["seed"].clone();
    assert_ne!(seed(0), seed(1), "each stage draws on");
}

/// The session stands before the item while it awaits the stage.
#[test]
fn an_item_after_an_awaited_stage_takes_its_template_defaults_as_it_or_its_part_is_entered() {
    let five = rule(
        "qti-template-default",
        r#"template-identifier="POINTS""#,
        &constant("integer", "5"),
    );
    let items = item_ref("I1", &five) + &item_ref("I2", &five);
    let held = adaptive_section("A", "", &item_ref("Q", "")) + &section("S", &items);
    for (modes, awaiting) in [(LINEAR, 1), (NONLINEAR, 5)] {
        let first = test_part("P0", LINEAR, &section("S0", &item_ref("I0", "")));
        let part = test_part("P1", modes, &held);
        for parts in [vec![part.clone()], vec![first, part]] {
            let content = points(&parts);
            let mut session = TestSession::new(&content, at(0), 1);
            let drawn = |session: &TestSession| {
                ["I1", "I2"].map(|reference| {
                    let item = session.item_session(&content, &key(reference))?;
                    item.variable(&Identifier::from_static("POINTS"))
                })
            };
            if parts.len() > 1 {
                session
                    .navigate(&content, at(0), Move::Next)
                    .expect("P1 follows");
            }
            let points = |value| Some(VariableValue::Single(Single::Integer(value)));
            assert!(session.awaits_stage());
            assert_eq!(drawn(&session), [awaiting; 2].map(points), "{modes:?}");
            session
                .no_stage(&content, at(0), &Identifier::from_static("A"))
                .expect("A is awaited");
            assert_eq!(drawn(&session), [5, awaiting].map(points), "{modes:?}");
        }
    }
}

/// Each item of the stage takes the default its reference gives.
#[test]
fn the_template_defaults_of_a_stage_are_evaluated_in_a_linear_and_a_nonlinear_part() {
    let five = rule(
        "qti-template-default",
        r#"template-identifier="POINTS""#,
        &constant("integer", "5"),
    );
    for modes in [LINEAR, NONLINEAR] {
        let pool = ["Q1", "Q2"].map(|reference| item_ref(reference, &five));
        let adaptive = adaptive_section("A", "", &pool.concat());
        let content = points(&[test_part("P1", modes, &adaptive)]);
        let mut session = TestSession::new(&content, at(0), 1);
        let stage = ["Q1", "Q2"].map(Identifier::from_static);
        session
            .stage(
                &content,
                at(0),
                &Identifier::from_static("A"),
                &stage,
                StageOutcomes::default(),
            )
            .expect("Q1 and Q2 are in the pool");
        for reference in ["Q1", "Q2"] {
            assert_eq!(standing(&session, &content).as_deref(), Some(reference));
            let item = session
                .item_session(&content, &key(reference))
                .expect("the item is presented");
            assert_eq!(
                item.variable(&Identifier::from_static("POINTS")),
                Some(VariableValue::Single(Single::Integer(5))),
                "{reference} in {modes:?}"
            );
            session
                .navigate(&content, at(0), Move::Next)
                .expect("an item or a stage follows");
        }
    }
}

#[test]
fn each_expression_that_draws_moves_the_random_source_on() {
    let draws = r#"<qti-gte><qti-random-integer min="1" max="9"/>INTEGER</qti-gte>"#
        .replace("INTEGER", &constant("integer", "0"));
    let branch = rule("qti-branch-rule", r#"target="I2""#, &draws);
    let default = rule(
        "qti-template-default",
        r#"template-identifier="POINTS""#,
        r#"<qti-random-integer min="1" max="9"/>"#,
    );
    for (name, first, second) in [
        ("nothing", "", ""),
        ("a branch rule", branch.as_str(), ""),
        ("a pre-condition", "", &pre_condition(&draws)),
        ("a template default", "", &default),
    ] {
        let items = item_ref("I1", first) + &item_ref("I2", second);
        let content = points(&[test_part("P1", LINEAR, &section("S1", &items))]);
        let mut session = TestSession::new(&content, at(0), 1);
        let random = |session: &TestSession| session.save_test()["state"]["random"].clone();
        let before = random(&session);
        session
            .navigate(&content, at(0), Move::Next)
            .expect("I2 follows");
        assert_eq!(random(&session) == before, name == "nothing", "{name}");
    }
}

#[test]
fn a_test_part_after_one_that_its_pre_condition_skips_is_presented() {
    let part = |number: &str, condition: &str| {
        let held = section(&format!("S{number}"), &item_ref(&format!("I{number}"), ""));
        test_part(
            &format!("P{number}"),
            LINEAR,
            &(condition.to_owned() + &held),
        )
    };
    let skipped = pre_condition(&constant("boolean", "false"));
    let content = points(&[part("1", ""), part("2", &skipped), part("3", "")]);
    let mut session = TestSession::new(&content, at(0), 1);
    session
        .navigate(&content, at(0), Move::Next)
        .expect("P3 follows P1");
    assert_eq!(standing(&session, &content).as_deref(), Some("I3"));
}

#[test]
fn a_test_part_may_be_ended_before_the_tests_minimum_unless_it_is_the_last() {
    let parts = ["1", "2"].map(|number| {
        let held = section(&format!("S{number}"), &item_ref(&format!("I{number}"), ""));
        test_part(&format!("P{number}"), NONLINEAR, &held)
    });
    let timed = [r#"<qti-time-limits min-time="30"/>"#.to_owned()];
    let content = points(&[&timed[..], &parts[..]].concat());
    let mut session = TestSession::new(&content, at(0), 1);
    let told = |session: &TestSession, milliseconds| {
        let moves = session.moves(&content, at(milliseconds));
        (moves.end_test_part, moves.test_part_follows)
    };
    assert_eq!(told(&session, 1_000), (true, true));
    session
        .end_test_part(&content, at(1_000))
        .expect("P2 follows P1");
    assert_eq!(told(&session, 29_999), (false, false));
    assert_eq!(
        session.end_test_part(&content, at(29_999)),
        Err(TestInputError::MinimumTime(Duration::from_millis(1)))
    );
    session
        .end_test_part(&content, at(30_000))
        .expect("the minimum has passed");
    assert_eq!(session.state(), TestState::Closed);
}

/// The candidate has left `I1`, the only other item of the part, begun.
#[test]
fn an_adaptive_section_that_ends_a_nonlinear_part_leaves_the_candidate_at_the_item_before_it() {
    let held = section("S1", &item_ref("I1", "")) + &adaptive_section("A", "", &item_ref("Q", ""));
    let content = points(&[test_part("P1", NONLINEAR, &held)]);
    let mut session = TestSession::new(&content, at(0), 1);
    assert_eq!(
        session.items_needed(&content, &Move::Next),
        ItemsNeeded::Every,
        "the request for a stage reports every item"
    );
    session.begin(&content, at(0)).expect("I1 begins");
    session
        .navigate(&content, at(1_000), Move::Next)
        .expect("A asks for a stage");
    let left = session.item_session(&content, &key("I1"));
    assert_eq!(left.map(|item| item.state()), Some(ItemState::Suspended));
    session
        .no_stage(&content, at(2_000), &Identifier::from_static("A"))
        .expect("A is awaited");
    assert_eq!(standing(&session, &content).as_deref(), Some("I1"));
    let first = session.item_session(&content, &key("I1"));
    assert_eq!(first.map(|item| item.state()), Some(ItemState::Interacting));
}

/// qti/test-processing#Two adaptive sections one after the other in a nonlinear part
#[test]
fn an_adaptive_section_of_a_nonlinear_part_leads_into_the_one_directly_after_it() {
    let held = adaptive_section("A", "", &item_ref("Q1", ""))
        + &adaptive_section("B", "", &item_ref("Q2", ""))
        + &section("S", &item_ref("I1", ""));
    let content = points(&[test_part("P1", NONLINEAR, &held)]);
    let mut session = TestSession::new(&content, at(0), 1);
    let mut suspended = session.clone();
    session
        .no_stage(&content, at(1_000), &Identifier::from_static("A"))
        .expect("A is awaited");
    assert_eq!(standing(&session, &content).as_deref(), Some("B"));
    session
        .no_stage(&content, at(2_000), &Identifier::from_static("B"))
        .expect("B is awaited");
    assert_eq!(standing(&session, &content).as_deref(), Some("I1"));

    suspended
        .suspend(&content, at(500))
        .expect("the session is suspended");
    suspended
        .no_stage(&content, at(1_000), &Identifier::from_static("A"))
        .expect("A is awaited");
    suspended
        .resume(&content, at(1_500))
        .expect("the session resumes");
    assert_eq!(standing(&suspended, &content).as_deref(), Some("B"));
}

#[test]
fn in_a_linear_part_only_the_current_item_takes_inputs_and_moves_go_forward() {
    let content = test("navigation/linear");
    let mut session = TestSession::new(&content, at(0), 7);
    session
        .begin(&content, at(0))
        .expect("the first item begins");
    session
        .navigate(&content, at(1_000), Move::Next)
        .expect("the next item is available");
    let first = key("i1");
    let before = session.clone();
    assert_eq!(
        session.respond(&content, at(2_000), &first, choice("B")),
        Err(TestInputError::NotCurrent(first.clone()))
    );
    assert_eq!(
        session.navigate(&content, at(2_000), Move::To(first.clone())),
        Err(TestInputError::Move(Move::To(first.clone())))
    );
    assert_eq!(
        TestInputError::Move(Move::To(first)).to_string(),
        "the move to item i1 is not available"
    );
    assert_eq!(
        session.navigate(&content, at(2_000), Move::Previous),
        Err(TestInputError::Move(Move::Previous))
    );
    assert_eq!(session, before);
}

#[test]
fn moving_on_in_a_linear_part_with_simultaneous_submission_leaves_the_item_unsubmitted() {
    let content = test_with("branch-rule/later-item", |test| {
        test.replace(
            r#"submission-mode="individual""#,
            r#"submission-mode="simultaneous""#,
        )
    });
    let mut session = TestSession::new(&content, at(0), 1);
    session.begin(&content, at(0)).expect("I1 begins");
    session
        .respond(&content, at(1_000), &key("I1"), choice("B"))
        .expect("I1 takes a response");
    session
        .navigate(&content, at(2_000), Move::Next)
        .expect("the next item is available");
    let first = key("I1");
    let left = session
        .item_session(&content, &first)
        .expect("the test has I1");
    assert_eq!(left.state(), ItemState::Suspended);
    assert_eq!(
        session.position(&content).map(|position| position.key),
        Some(&key("I2")),
        "no outcome processing ran for the branch rule to read"
    );
}

/// qti/test-processing#Moving on with a response that breaks a validated constraint
#[test]
fn a_move_on_that_submits_a_response_breaking_a_validated_constraint_is_rejected() {
    let content = test_with("constraint-validation/not-requested", |test| {
        test.replace(
            r#"navigation-mode="nonlinear""#,
            r#"navigation-mode="linear""#,
        )
        .replace(
            r#"validate-responses="false""#,
            r#"validate-responses="true""#,
        )
    });
    let mut session = TestSession::new(&content, at(0), 1);
    session.begin(&content, at(0)).expect("I1 begins");
    let response = Identifier::from_static("RESPONSE");
    let red = Single::Identifier(Identifier::from_static("Red"));
    let blue = Single::Identifier(Identifier::from_static("Blue"));
    session
        .respond(
            &content,
            at(1_000),
            &key("I1"),
            BTreeMap::from([(response.clone(), VariableValue::Multiple(vec![red.clone()]))]),
        )
        .expect("I1 takes one choice, its interaction asking for two");
    let before = session.clone();
    let rejected = session.navigate(&content, at(2_000), Move::Next);
    assert!(
        matches!(rejected, Err(TestInputError::Item(_))),
        "the submission of I1 is refused"
    );
    assert_eq!(session, before);
    session
        .respond(
            &content,
            at(3_000),
            &key("I1"),
            BTreeMap::from([(response, VariableValue::Multiple(vec![red, blue]))]),
        )
        .expect("I1 takes two choices");
    session
        .navigate(&content, at(4_000), Move::Next)
        .expect("the move submits I1, the test's last item");
    assert_eq!(session.state(), TestState::Closed);
}

#[test]
fn an_item_left_between_attempts_closes_with_the_outcomes_of_its_last() {
    let content = test_with("item-session-control/max-attempts", |test| {
        test.replace(
            r#"navigation-mode="nonlinear""#,
            r#"navigation-mode="linear""#,
        )
    });
    let first = key("I1");
    let score = Identifier::from_static("SCORE");
    let left = |answer_again: bool| {
        let mut session = TestSession::new(&content, at(0), 1);
        session.begin(&content, at(0)).expect("I1 begins");
        session
            .respond(&content, at(1_000), &key("I1"), choice("A"))
            .expect("I1 takes a response");
        session
            .submit(&content, at(2_000), &key("I1"))
            .expect("I1 allows two attempts");
        if answer_again {
            session
                .respond(&content, at(3_000), &key("I1"), choice("B"))
                .expect("I1 takes a response in its second attempt");
        }
        session
            .navigate(&content, at(4_000), Move::Next)
            .expect("the next item is available");
        let left = session
            .item_session(&content, &first)
            .expect("the test has I1")
            .into_owned();
        assert_eq!(left.state(), ItemState::Closed);
        (left.num_attempts(), left.variable(&score))
    };
    assert_eq!(
        left(false),
        (1, Some(VariableValue::Single(Single::Float(0.0)))),
        "no second attempt began"
    );
    assert_eq!(
        left(true),
        (2, Some(VariableValue::Single(Single::Float(1.0)))),
        "the second attempt ended with the move"
    );
}

#[test]
fn the_moves_reported_are_those_the_inputs_accept() {
    let content = test_with("navigation/linear", |test| {
        test.replace(
            r#"navigation-mode="linear" submission-mode="individual">"#,
            r#"navigation-mode="linear" submission-mode="individual">
                 <qti-item-session-control allow-skipping="false"/>"#,
        )
        .replace(
            r#"<qti-assessment-item-ref identifier="i2" href="item.xml"/>"#,
            r#"<qti-assessment-item-ref identifier="i2" href="item.xml">
                 <qti-time-limits min-time="30"/>
               </qti-assessment-item-ref>"#,
        )
    });
    let mut session = TestSession::new(&content, at(0), 1);
    session.begin(&content, at(0)).expect("i1 begins");
    assert!(
        !session.moves(&content, at(0)).next,
        "i1 may not be skipped, and has no response"
    );
    assert_eq!(
        session.navigate(&content, at(0), Move::Next),
        Err(TestInputError::Skipped(key("i1")))
    );
    session
        .respond(&content, at(1_000), &key("i1"), choice("B"))
        .expect("i1 takes a response");
    assert!(session.moves(&content, at(1_000)).next);
    session
        .navigate(&content, at(2_000), Move::Next)
        .expect("the next item is available");
    session.begin(&content, at(2_000)).expect("i2 begins");
    session
        .respond(&content, at(3_000), &key("i2"), choice("B"))
        .expect("i2 takes a response");
    let moves = session.moves(&content, at(10_000));
    assert!(
        !moves.next && !moves.end_test_part && !moves.end_test,
        "the minimum time of i2 holds the candidate: {moves:?}"
    );
    assert_eq!(
        session.end_test(&content, at(10_000)),
        Err(TestInputError::MinimumTime(Duration::from_secs(22))),
        "i2 began at 2 seconds"
    );
    assert!(moves.next_submits, "the part is linear and individual");
    let moves = session.moves(&content, at(32_000));
    assert!(
        moves.next && moves.end_test_part && moves.end_test,
        "{moves:?}"
    );
}

#[test]
fn a_move_or_a_submission_in_a_nonlinear_part_needs_the_items_it_leaves_and_reaches() {
    let content = test("submission/individual");
    let session = TestSession::new(&content, at(0), 1);
    let positions = |positions: &[usize]| ItemsNeeded::Positions(positions.to_vec());
    for (to, needed) in [
        (Move::Next, positions(&[0, 1])),
        (Move::Previous, positions(&[0])),
        (Move::To(key("I2")), positions(&[0, 1])),
        (Move::To(key("I1")), positions(&[0])),
    ] {
        assert_eq!(session.items_needed(&content, &to), needed, "{to}");
    }
    for (reference, needed) in [("I1", positions(&[0])), ("I2", positions(&[0, 1]))] {
        assert_eq!(
            session.items_needed_to_submit(&content, &key(reference)),
            needed,
            "{reference}"
        );
    }
    // In a part that submits its items together, a move needs every item
    // where a rule or a template default may read them, and where it leads
    // into an adaptive section.
    let simultaneous = |second: &str| {
        let held = item_ref("I1", "") + &item_ref("I2", second) + &item_ref("I3", "");
        points(&[test_part(
            "P1",
            ["linear", "simultaneous"],
            &section("S", &held),
        )])
    };
    let default = rule(
        "qti-template-default",
        r#"template-identifier="POINTS""#,
        &constant("integer", "5"),
    );
    for (second, needed) in [
        ("", positions(&[0])),
        (&pre_condition(&total("lt", "1")), ItemsNeeded::Every),
        (&default, ItemsNeeded::Every),
    ] {
        let content = simultaneous(second);
        assert_eq!(
            TestSession::new(&content, at(0), 1).items_needed(&content, &Move::Next),
            needed,
            "{second}"
        );
    }
    let held = section("S", &(item_ref("I1", "") + &item_ref("I2", "")))
        + &adaptive_section("A", "", &item_ref("Q", ""))
        + &section("Z", &item_ref("I3", ""));
    let adaptive = points(&[test_part("P1", ["linear", "simultaneous"], &held)]);
    let mut session = TestSession::new(&adaptive, at(0), 1);
    for needed in [positions(&[0]), ItemsNeeded::Every] {
        assert_eq!(session.items_needed(&adaptive, &Move::Next), needed);
        session
            .navigate(&adaptive, at(0), Move::Next)
            .expect("an item or a stage follows");
        let state = session.state();
        assert!(state == TestState::Interacting || session.awaits_stage());
    }
    assert!(session.awaits_stage());
    let read_at_once = test("test-feedback/during");
    assert_eq!(
        TestSession::new(&read_at_once, at(0), 1).items_needed_to_submit(&read_at_once, &key("I1")),
        ItemsNeeded::Every
    );
}

#[test]
fn a_move_that_can_end_the_test_part_needs_every_item_restored() {
    let content = test_with("navigation/linear", |test| {
        test.replace(
            r#"submission-mode="individual""#,
            r#"submission-mode="simultaneous""#,
        )
    });
    let mut session = TestSession::new(&content, at(0), 1);
    assert!(!session.moves(&content, at(0)).next_submits);
    assert_eq!(
        session.items_needed(&content, &Move::Next),
        ItemsNeeded::Positions(vec![0]),
        "the move submits nothing, and leads to the next item"
    );
    let individual = test("navigation/linear");
    assert_eq!(
        TestSession::new(&individual, at(0), 1).items_needed(&individual, &Move::Next),
        ItemsNeeded::Positions(vec![0]),
        "the move submits the item left, and outcome processing may wait"
    );
    let late = test_with("navigation/linear", |test| {
        test.replace(
            "<qti-assessment-section ",
            r#"<qti-time-limits max-time="60" allow-late-submission="true"/><qti-assessment-section "#,
        )
    });
    assert_eq!(
        TestSession::new(&late, at(0), 1).items_needed(&late, &Move::Next),
        ItemsNeeded::Every,
        "the submission may end the part"
    );
    let conditioned = test("branch-rule/later-item");
    assert_eq!(
        TestSession::new(&conditioned, at(0), 1).items_needed(&conditioned, &Move::Next),
        ItemsNeeded::Every,
        "a branch rule may lead out of the part"
    );
    for (step, seconds) in [0, 10].into_iter().enumerate() {
        session
            .navigate(&content, at(seconds * 1_000), Move::Next)
            .unwrap_or_else(|error| panic!("move {step} is available: {error}"));
    }
    let keys: Vec<ItemKey> = session
        .presented_items(&content)
        .map(|(key, _)| key.clone())
        .collect();
    let mut saved = session.save();
    saved.items.retain(|position, _| *position == 2);
    let mut restored = TestSession::restore(&content, &saved, Restored::Held(&keys))
        .expect("the session restores with its last item");
    assert_eq!(
        restored.items_needed(&content, &Move::Next),
        ItemsNeeded::Every
    );
    let before = restored.clone();
    assert_eq!(
        restored.navigate(&content, at(20_000), Move::Next),
        Err(TestInputError::NotRestored(keys[0].clone())),
        "the move from the last item ends the part"
    );
    assert_eq!(restored, before);
}

/// kernel/candidate-session#Last item of a linear test
/// kernel/candidate-session#Last item of a stage
#[test]
fn the_moves_say_what_the_next_ends_and_which_test_part_is_the_last() {
    let content = points(&[
        test_part(
            "P1",
            LINEAR,
            &section("S1", &(item_ref("I1", "") + &item_ref("I2", ""))),
        ),
        test_part(
            "P2",
            LINEAR,
            &(section("S2", &item_ref("I3", ""))
                + &adaptive_section("A", "", &(item_ref("Q", "") + &item_ref("R", "")))),
        ),
    ]);
    let adaptive = Identifier::from_static("A");
    let mut session = TestSession::new(&content, at(0), 1);
    let said = |session: &TestSession, content: &TestContent| {
        let moves = session.moves(content, at(0));
        (
            moves.next_ends_test_part,
            moves.next_leaves_stage,
            moves.next_ends_test,
            moves.test_part_follows,
            (moves.questions_follow, moves.questions_follow_in_part),
        )
    };
    assert_eq!(
        said(&session, &content),
        (false, false, false, true, (true, true)),
        "I2 follows"
    );
    session
        .navigate(&content, at(0), Move::Next)
        .expect("I2 follows");
    assert_eq!(
        said(&session, &content),
        (true, false, false, true, (true, false)),
        "P1 ends, and I3 follows"
    );
    session
        .navigate(&content, at(0), Move::Next)
        .expect("I3 follows");
    assert_eq!(
        said(&session, &content),
        (false, false, false, false, (true, true)),
        "a stage of A may follow I3, which is in none"
    );
    session
        .navigate(&content, at(0), Move::Next)
        .expect("A follows");
    session
        .stage(
            &content,
            at(0),
            &adaptive,
            &[Identifier::from_static("Q"), Identifier::from_static("R")],
            StageOutcomes::default(),
        )
        .expect("Q and R are in the pool");
    assert_eq!(
        said(&session, &content),
        (false, false, false, false, (true, true)),
        "R follows Q"
    );
    session
        .navigate(&content, at(0), Move::Next)
        .expect("R follows Q");
    assert_eq!(
        said(&session, &content),
        (false, true, false, false, (true, true)),
        "a stage may follow R"
    );

    let content = points(&[test_part(
        "P1",
        NONLINEAR,
        &section("S1", &item_ref("I1", "")),
    )]);
    assert_eq!(
        said(&TestSession::new(&content, at(0), 1), &content),
        (false, false, false, false, (false, false)),
        "no next item ends a nonlinear part, whose items are all in reach"
    );
    let content = points(&[
        test_part(
            "P1",
            LINEAR,
            &(pre_condition(&constant("boolean", "false"))
                + &adaptive_section("A", "", &item_ref("Q", ""))),
        ),
        test_part("P2", LINEAR, &section("S1", &item_ref("I1", ""))),
    ]);
    assert_eq!(
        said(&TestSession::new(&content, at(0), 1), &content),
        (true, false, true, false, (false, false)),
        "no stage of A follows, whose part is skipped"
    );
}

#[test]
fn no_question_follows_once_an_engine_has_ended_the_last_section_but_one() {
    let content = points(&[test_part(
        "P1",
        LINEAR,
        &(adaptive_section("A", "", &item_ref("Q", "")) + &section("S1", &item_ref("I1", ""))),
    )]);
    let mut session = TestSession::new(&content, at(0), 1);
    let mut follow = |stage: &[Identifier]| {
        session
            .stage(
                &content,
                at(0),
                &Identifier::from_static("A"),
                stage,
                StageOutcomes::default(),
            )
            .expect("the session awaits a stage of A");
        let moves = session.moves(&content, at(0));
        session
            .navigate(&content, at(0), Move::Next)
            .expect("the way on is open");
        moves.questions_follow
    };
    assert!(follow(&[Identifier::from_static("Q")]), "I1 follows A");
    assert!(!follow(&[]), "the engine ends A, and I1 is the last");
}

#[test]
fn an_item_has_the_position_the_session_presents_it_at() {
    let content = test("submission/individual");
    let session = TestSession::new(&content, at(0), 1);
    assert_eq!(
        ["I1", "I2", "I9"].map(|item| session.position_of(&key(item))),
        [Some(0), Some(1), None]
    );
}
