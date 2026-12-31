//! Time limits: the time of a section counts while the candidate is in it,
//! maximum times that elapse between two inputs end their units in the
//! order they elapse, and additional and granted time extend every maximum
//! or the one of a unit.

use std::collections::BTreeMap;
use std::time::Duration;

use provatia_qti::pnp::AdditionalTime;
use provatia_qti::{BaseType, Identifier, Single, VariableValue};
use provatia_qti_runtime::{
    ItemKey, ItemState, Move, Restored, TestContent, TestInputError, TestSession, TestSetup,
    TestState,
};
use serde_json::json;

use crate::support::{
    adaptive_section, at, choice, constant, individual_with, item_ref, key, points, rule, section,
    standing, test, test_part, test_with,
};

/// A session of `content` created at the fixtures' start with the seed 5 and
/// the additional testing time `additional`.
fn with_additional(content: &TestContent, additional: AdditionalTime) -> TestSession {
    TestSession::with_setup(
        content,
        at(0),
        TestSetup {
            additional_time: Some(additional),
            ..TestSetup::new(5)
        },
    )
    .expect("the setup gives no context")
}

#[test]
fn the_time_of_a_section_counts_while_the_candidate_is_in_it() {
    let content = individual_with(|test| {
        test.replace(
            r#"<qti-assessment-section identifier="S1" title="Questions" visible="true">"#,
            r#"<qti-assessment-section identifier="S1" title="Questions" visible="true">
                 <qti-time-limits max-time="60"/>"#,
        )
        .replace(
            r#"<qti-assessment-item-ref identifier="I2" href="item.xml"/>"#,
            r#"</qti-assessment-section>
               <qti-assessment-section identifier="S2" title="More" visible="true">
                 <qti-assessment-item-ref identifier="I2" href="item.xml"/>"#,
        )
    });
    let [i1, i2, s1] = ["I1", "I2", "S1"].map(Identifier::from_static);
    let mut session = TestSession::new(&content, at(0), 5);
    session
        .begin(&content, at(0))
        .expect("the first item begins");
    session
        .navigate(&content, at(30_000), Move::To(ItemKey::from(i2.clone())))
        .expect("the second item is available");
    session
        .navigate(&content, at(90_000), Move::To(ItemKey::from(i1.clone())))
        .expect("the first item is available");
    assert_eq!(
        session.remaining(&content, at(90_000)).get(&s1),
        Some(&Some(Duration::from_secs(30))),
        "the minute spent in S2 leaves the time of S1 as it was"
    );
    session
        .respond(&content, at(125_000), &key("I1"), choice("B"))
        .expect_err("S1 ended at 120 seconds, closing its item");
    let i1_session = session
        .item_session(&content, &ItemKey::from(i1.clone()))
        .expect("the first item has a session");
    assert_eq!(i1_session.state(), ItemState::Closed);
    let i1_content = content.item(&i1).expect("the first item");
    assert_eq!(i1_session.submissions_left(i1_content), Some(0));
    let i2_session = session
        .item_session(&content, &ItemKey::from(i2))
        .expect("the second item has a session");
    assert_ne!(
        i2_session.state(),
        ItemState::Closed,
        "S2 has no time limits"
    );
    assert_eq!(
        session
            .position(&content)
            .map(|position| position.key.clone()),
        Some(ItemKey::from(i1)),
        "in a nonlinear part the candidate stays where the section ended"
    );
}

#[test]
fn maximum_times_that_elapse_between_two_inputs_end_their_units_in_order() {
    let content = test_with("time-limits/section-maximum", |test| {
        test.replace(
            r#"<qti-assessment-item-ref identifier="I1" href="item.xml"/>"#,
            r#"<qti-assessment-item-ref identifier="I1" href="item.xml">
                 <qti-time-limits max-time="20"/>
               </qti-assessment-item-ref>"#,
        )
    });
    let [i1, i3] = ["I1", "I3"].map(Identifier::from_static);
    let mut session = TestSession::new(&content, at(0), 5);
    session
        .begin(&content, at(5_000))
        .expect("the first item begins");
    session
        .begin(&content, at(100_000))
        .expect("the section ended at 65 seconds and moved the candidate to I3");
    let i1_session = session
        .item_session(&content, &ItemKey::from(i1))
        .expect("the first item has a session");
    assert_eq!(i1_session.state(), ItemState::Closed);
    assert_eq!(
        i1_session.duration(),
        Duration::from_secs(20),
        "the item closed when its own maximum elapsed, before the section's"
    );
    assert_eq!(
        session.save_test()["state"]["durationMilliseconds"],
        json!({ "P1": 100_000, "S1": 60_000, "S2": 40_000 }),
        "the time of each section ends and begins when S1 ended"
    );
    assert_eq!(
        session
            .position(&content)
            .map(|position| position.key.clone()),
        Some(ItemKey::from(i3))
    );
}

#[test]
fn additional_minutes_extend_every_maximum_time() {
    let content = test_with("time-limits/section-maximum", |test| {
        test.replace(
            r#"<qti-test-part identifier="P1""#,
            r#"<qti-time-limits max-time="600"/><qti-test-part identifier="P1""#,
        )
    });
    let session = with_additional(&content, AdditionalTime::Minutes(2));
    let remaining = session.remaining(&content, at(0));
    let left = |identifier: &'static str| remaining.get(&Identifier::from_static(identifier));
    assert_eq!(
        left("time-limits-section-maximum"),
        Some(&Some(Duration::from_mins(12)))
    );
    assert_eq!(left("S1"), Some(&Some(Duration::from_mins(3))));
    assert_eq!(left("P1"), Some(&None), "the part has no maximum to extend");
}

#[test]
fn seconds_added_to_a_unit_take_the_place_of_the_additional_time_there_alone() {
    let content = test_with("time-limits/section-maximum", |test| {
        test.replace(
            r#"<qti-test-part identifier="P1""#,
            r#"<qti-time-limits max-time="600"/><qti-test-part identifier="P1""#,
        )
    });
    let session = TestSession::with_setup(
        &content,
        at(0),
        TestSetup {
            additional_time: Some(AdditionalTime::Minutes(2)),
            unit_additional_time: BTreeMap::from([(
                Identifier::from_static("S1"),
                Duration::from_secs(30),
            )]),
            ..TestSetup::new(5)
        },
    )
    .expect("the setup gives no context");
    let restored = TestSession::restore(&content, &session.save(), Restored::All)
        .expect("the saved session restores");

    for session in [&session, &restored] {
        let remaining = session.remaining(&content, at(0));
        let left = |identifier: &'static str| remaining.get(&Identifier::from_static(identifier));
        assert_eq!(left("S1"), Some(&Some(Duration::from_secs(90))));
        assert_eq!(
            left("time-limits-section-maximum"),
            Some(&Some(Duration::from_mins(12)))
        );
    }
}

/// qti/test-processing#Time for a test and a section of one identifier
#[test]
fn time_added_or_granted_to_the_test_and_a_section_of_one_identifier_goes_to_both() {
    let content = test_with("time-limits/section-maximum", |test| {
        test.replace(
            r#"identifier="time-limits-section-maximum""#,
            r#"identifier="S1""#,
        )
        .replace(
            "<qti-test-part",
            r#"<qti-time-limits max-time="600"/><qti-test-part"#,
        )
    });
    let shared = Identifier::from_static("S1");
    let added = BTreeMap::from([(shared.clone(), Duration::from_secs(30))]);
    let setup = TestSetup {
        unit_additional_time: added,
        ..TestSetup::new(5)
    };
    let mut session =
        TestSession::with_setup(&content, at(0), setup).expect("the setup gives no context");
    session
        .grant_time(&content, at(0), &shared, Duration::from_secs(10))
        .expect("the test and its section have a maximum");
    let left: Vec<Option<Duration>> = session
        .timed_units(&content, at(0))
        .into_iter()
        .filter(|unit| unit.identifier == shared)
        .map(|unit| unit.remaining)
        .collect();
    assert_eq!(left, [640, 100].map(|left| Some(Duration::from_secs(left))));
}

#[test]
fn time_is_granted_only_to_a_timed_unit_with_a_maximum_until_the_test_ends() {
    let content = test("time-limits/section-maximum");
    let mut session = with_additional(&content, AdditionalTime::Minutes(1));
    let minute = Duration::from_secs(60);
    for (scope, failure) in [
        (
            "P1",
            TestInputError::NoMaximum(Identifier::from_static("P1")),
        ),
        (
            "S9",
            TestInputError::UnknownScope(Identifier::from_static("S9")),
        ),
    ] {
        assert_eq!(
            session.grant_time(&content, at(1_000), &Identifier::from_static(scope), minute),
            Err(failure),
            "{scope}"
        );
    }
    let s1 = Identifier::from_static("S1");
    session
        .grant_time(&content, at(1_000), &s1, minute)
        .expect("S1 has a maximum");
    assert_eq!(
        session.remaining(&content, at(1_000)).get(&s1),
        Some(&Some(Duration::from_secs(179))),
        "a minute declared, a minute added, and a minute granted, of which a second has passed"
    );
    let restored = TestSession::restore(&content, &session.save(), Restored::All)
        .expect("the session restores");
    assert_eq!(
        restored, session,
        "the additional and granted time are saved"
    );
    session
        .terminate(&content, at(2_000))
        .expect("the delivery system ends the test");
    let ended = session.clone();
    assert_eq!(
        session.grant_time(&content, at(3_000), &s1, minute),
        Err(TestInputError::Closed)
    );
    assert_eq!(session, ended);
}

/// qti/test-processing#Time for a section that has ended
#[test]
fn no_time_is_granted_to_a_unit_the_candidate_has_no_time_in_any_more() {
    let content = limited("S1", r#"max-time="60""#);
    let minute = Duration::from_secs(60);
    let s1 = Identifier::from_static("S1");
    let mut elapsed = TestSession::new(&content, at(0), 5);
    elapsed.begin(&content, at(0)).expect("I1 begins");
    elapsed
        .end_elapsed(&content, at(60_000))
        .expect("S1 ends, and the candidate is at I3");
    let mut left = TestSession::new(&content, at(0), 5);
    for now in [1_000, 2_000] {
        left.navigate(&content, at(now), Move::Next)
            .expect("the candidate moves on, to I3");
    }
    for mut session in [elapsed, left] {
        let before = session.clone();
        assert_eq!(
            session.grant_time(&content, at(61_000), &s1, minute),
            Err(TestInputError::UnitEnded(s1.clone()))
        );
        assert_eq!(session, before);
    }
}

#[test]
fn time_is_granted_to_an_item_until_it_is_closed_and_to_a_section_not_yet_reached() {
    let content = test_with("time-limits/section-maximum", |test| {
        test.replace(
            r#"title="Untimed" visible="true">"#,
            r#"title="Untimed" visible="true"><qti-time-limits max-time="30"/>"#,
        )
    });
    let minute = Duration::from_secs(60);
    let mut session = TestSession::new(&content, at(0), 5);
    let s2 = Identifier::from_static("S2");
    session
        .grant_time(&content, at(0), &s2, minute)
        .expect("the candidate comes to S2 later");
    assert_eq!(
        session.maximum_time(&content, &s2),
        Some(Duration::from_secs(90))
    );

    let content = test_with("time-limits/section-maximum", |test| {
        test.replace(
            r#"<qti-assessment-item-ref identifier="I1" href="item.xml"/>"#,
            r#"<qti-assessment-item-ref identifier="I1" href="item.xml"><qti-time-limits max-time="30"/></qti-assessment-item-ref>"#,
        )
    });
    let i1 = Identifier::from_static("I1");
    let mut session = TestSession::new(&content, at(0), 5);
    session.begin(&content, at(0)).expect("I1 begins");
    session
        .grant_time(&content, at(1_000), &i1, minute)
        .expect("I1 is open");
    session
        .submit(&content, at(2_000), &key("I1"))
        .expect("I1 is submitted");
    assert_eq!(
        session.grant_time(&content, at(3_000), &i1, minute),
        Err(TestInputError::UnitEnded(i1))
    );
}

#[test]
fn time_is_granted_to_an_adaptive_section_until_it_ends_and_to_no_unit_before_it() {
    let limits = r#"<qti-time-limits max-time="600"/>"#;
    let linear = ["linear", "individual"];
    let held = [
        section("S0", &format!("{limits}{}", item_ref("I0", ""))),
        adaptive_section("A", limits, &item_ref("Q", "")),
    ];
    let after = section("S1", &item_ref("I1", ""));
    let content = points(&[
        test_part("P1", linear, &format!("{limits}{}", held[0])),
        test_part("P2", linear, &format!("{limits}{}", held[1])),
        test_part("P3", linear, &after),
    ]);
    let grant = |session: &TestSession, unit: &'static str| {
        let unit = Identifier::from_static(unit);
        let minute = Duration::from_mins(1);
        match session.clone().grant_time(&content, at(0), &unit, minute) {
            Ok(()) => true,
            Err(TestInputError::UnitEnded(ended)) if ended == unit => false,
            Err(error) => panic!("{unit}: {error}"),
        }
    };
    let granted = |session: &TestSession| ["P1", "S0", "P2", "A"].map(|unit| grant(session, unit));
    let mut session = TestSession::new(&content, at(0), 1);
    assert_eq!(granted(&session), [true; 4], "the candidate is at I0");
    session
        .navigate(&content, at(0), Move::Next)
        .expect("A follows");
    assert!(session.awaits_stage());
    assert_eq!(granted(&session), [false, false, true, true]);
    session
        .no_stage(&content, at(0), &Identifier::from_static("A"))
        .expect("A is awaited");
    assert_eq!(granted(&session), [false; 4], "the candidate is at I1");
}

#[test]
fn time_is_granted_to_a_section_the_candidate_may_return_to() {
    let content = test_with("time-limits/section-maximum", |test| {
        test.replace(
            r#"navigation-mode="linear""#,
            r#"navigation-mode="nonlinear""#,
        )
    });
    let mut session = TestSession::new(&content, at(0), 5);
    session
        .navigate(&content, at(0), Move::To(key("I3")))
        .expect("a nonlinear part");
    session
        .grant_time(
            &content,
            at(0),
            &Identifier::from_static("S1"),
            Duration::from_mins(1),
        )
        .expect("the candidate may go back to S1");
}

#[test]
fn with_unlimited_time_no_time_can_be_granted() {
    let content = test("time-limits/section-maximum");
    let s1 = Identifier::from_static("S1");
    let mut unlimited = with_additional(&content, AdditionalTime::Unlimited);
    assert_eq!(
        unlimited.grant_time(&content, at(0), &s1, Duration::from_secs(60)),
        Err(TestInputError::NoMaximum(s1))
    );
}

#[test]
fn no_minimum_time_holds_a_session_the_delivery_system_terminates() {
    let content = test("time-limits/minimum-test");
    let mut session = TestSession::new(&content, at(0), 5);
    session
        .begin(&content, at(1_000))
        .expect("the first item begins");
    session
        .terminate(&content, at(2_000))
        .expect("the delivery system terminates the session");
    assert_eq!(session.state(), TestState::Closed);
}

#[test]
fn the_next_expiry_is_the_earliest_maximum_running_after_additional_granted_and_stopped_time() {
    let content = individual_with(|test| {
        test.replace(
            r#"<qti-test-part identifier="P1""#,
            r#"<qti-time-limits max-time="600"/>
               <qti-test-part identifier="P1""#,
        )
        .replace(
            r#"<qti-assessment-item-ref identifier="I1" href="item.xml"/>"#,
            r#"<qti-assessment-item-ref identifier="I1" href="item.xml">
                 <qti-time-limits max-time="120"/>
               </qti-assessment-item-ref>"#,
        )
    });
    let i1 = Identifier::from_static("I1");
    let mut session = with_additional(&content, AdditionalTime::Minutes(1));
    assert_eq!(
        session.next_expiry(&content),
        Some(at(660_000)),
        "the test's ten minutes and one more; I1 has not begun"
    );
    session.begin(&content, at(0)).expect("I1 begins");
    assert_eq!(session.next_expiry(&content), Some(at(180_000)));
    session
        .grant_time(&content, at(10_000), &i1, Duration::from_secs(30))
        .expect("I1 has a maximum");
    assert_eq!(session.next_expiry(&content), Some(at(210_000)));
    session
        .suspend(&content, at(20_000))
        .expect("the session suspends");
    assert_eq!(session.next_expiry(&content), None);
    session
        .resume(&content, at(50_000))
        .expect("the session resumes");
    assert_eq!(
        session.next_expiry(&content),
        Some(at(240_000)),
        "the half minute suspended does not count"
    );
}

#[test]
fn a_unit_that_allows_late_submission_is_not_among_the_units_ended() {
    let content = test_with("time-limits/late-submission-allowed", |test| {
        test.replacen(
            r#"visible="true">"#,
            r#"visible="true"><qti-time-limits max-time="600"/>"#,
            1,
        )
    });
    let mut session = TestSession::new(&content, at(0), 5);
    session.begin(&content, at(0)).expect("I1 begins");
    let late = session
        .end_elapsed(&content, at(400_000))
        .expect("every item is held");
    assert_eq!(late, Vec::<Identifier>::new(), "I1 stays open");
    let ended = session
        .end_elapsed(&content, at(601_000))
        .expect("every item is held");
    assert_eq!(ended, [Identifier::from_static("S1")]);
}

#[test]
fn ending_the_elapsed_units_ends_them_as_an_input_at_that_time_would() {
    let content = test("time-limits/test-part-maximum");
    let mut by_input = TestSession::new(&content, at(0), 5);
    by_input.begin(&content, at(0)).expect("I1 begins");
    let mut ended = by_input.clone();
    assert_eq!(ended.next_expiry(&content), Some(at(120_000)));
    let none = ended
        .end_elapsed(&content, at(119_000))
        .expect("nothing has elapsed");
    assert_eq!(none, Vec::<Identifier>::new());
    assert_eq!(ended.state(), TestState::Interacting);
    let units = ended
        .end_elapsed(&content, at(121_000))
        .expect("every item is held");
    assert_eq!(units, [Identifier::from_static("P1")], "the part is ended");
    assert_eq!(ended.next_expiry(&content), None, "P2 has no maximum");
    // An input at the same time finds the part ended, as it would have
    // ended it.
    for session in [&mut ended, &mut by_input] {
        session.begin(&content, at(121_000)).expect("I3 begins");
    }
    assert_eq!(ended, by_input);
    let keys: Vec<ItemKey> = by_input
        .presented_items(&content)
        .map(|(key, _)| key.clone())
        .collect();
    let mut saved = TestSession::new(&content, at(0), 5).save();
    saved.items.clear();
    let mut held = TestSession::restore(&content, &saved, Restored::Held(&keys))
        .expect("the session restores with no item");
    let before = held.clone();
    assert_eq!(
        held.end_elapsed(&content, at(121_000)),
        Err(TestInputError::NotRestored(keys[0].clone())),
        "ending the part closes its items"
    );
    assert_eq!(held, before);
}

/// The test of `time-limits/section-maximum`, whose linear part `P1` holds
/// the section `S1` of `I1` and `I2` and the section `S2` of `I3`, with
/// `limits` as the time limits of `holder` alone: the test, `P1`, or `S1`.
fn limited(holder: &str, limits: &str) -> TestContent {
    test_with("time-limits/section-maximum", |test| {
        let start = match holder {
            "P1" => r#"submission-mode="individual">"#,
            "S1" => r#"title="Timed" visible="true">"#,
            _ => "",
        };
        let test = test.replace(r#"<qti-time-limits max-time="60"/>"#, "");
        let limits = format!("<qti-time-limits {limits}/>");
        if start.is_empty() {
            test.replace("<qti-test-part", &format!("{limits}<qti-test-part"))
        } else {
            test.replace(start, &format!("{start}{limits}"))
        }
    })
}

/// An input that ends a part or the test.
type End = fn(&mut TestSession, &TestContent) -> Result<(), TestInputError>;

#[test]
fn a_minimum_time_holds_the_move_that_leaves_its_unit_and_no_other() {
    let held = Err(TestInputError::MinimumTime(Duration::from_millis(1)));
    for (holder, last_inside) in [
        ("S1", "I2"),
        ("P1", "I3"),
        ("time-limits-section-maximum", "I3"),
    ] {
        let content = limited(holder, r#"min-time="30""#);
        let mut session = TestSession::new(&content, at(0), 5);
        let mut now = 0;
        while session.position(&content).map(|position| position.key) != Some(&key(last_inside)) {
            now += 1_000;
            session
                .navigate(&content, at(now), Move::Next)
                .unwrap_or_else(|error| panic!("{holder} at {now}: {error}"));
        }
        assert!(!session.moves(&content, at(29_999)).next, "{holder}");
        assert_eq!(
            session.navigate(&content, at(29_999), Move::Next),
            held,
            "{holder}"
        );
        let ended: [End; 2] = [
            |session, content| session.end_test(content, at(29_999)),
            |session, content| session.end_test_part(content, at(29_999)),
        ];
        for end in ended {
            assert_eq!(end(&mut session.clone(), &content), held, "{holder}");
        }
        assert!(session.moves(&content, at(30_000)).next, "{holder}");
        session
            .navigate(&content, at(30_000), Move::Next)
            .unwrap_or_else(|error| panic!("{holder} after its minimum: {error}"));
    }
}

/// `P1`, its section, and `I1` have a minimum time each. A view, which
/// restores the current item alone, offers no move that the item holds.
///
/// qti/test-processing#Several minimum times hold a move
#[test]
fn a_move_is_told_the_longest_wait_of_the_units_it_leaves() {
    let minimum = |seconds: u64| format!(r#"<qti-time-limits min-time="{seconds}"/>"#);
    for (seconds, second, wait) in [
        ([60, 30, 0], None, 50),
        ([0, 60, 20], None, 50),
        ([0, 20, 60], None, 50),
        ([60, 60, 20], Some("I2"), 10),
    ] {
        let [of_part, of_section, of_item] = seconds.map(minimum);
        let second = second.map_or_else(String::new, |item| item_ref(item, ""));
        let held = section("S1", &(of_section + &item_ref("I1", &of_item) + &second));
        let linear = ["linear", "individual"];
        let content = points(&[
            test_part("P1", linear, &(of_part + &held)),
            test_part("P2", linear, &section("S2", &item_ref("I3", ""))),
        ]);
        let mut session = TestSession::new(&content, at(0), 1);
        session.begin(&content, at(0)).expect("I1 begins");
        let ten = at(10_000);
        assert_eq!(
            session.clone().navigate(&content, ten, Move::Next),
            Err(TestInputError::MinimumTime(Duration::from_secs(wait))),
            "{seconds:?}"
        );
        if seconds[2] > 0 {
            let keys: Vec<ItemKey> = session
                .presented_items(&content)
                .map(|(key, _)| key.clone())
                .collect();
            let mut saved = session.save();
            saved.items.retain(|position, _| *position == 0);
            let viewed = TestSession::restore(&content, &saved, Restored::Held(&keys))
                .expect("the session restores with the current item alone");
            assert!(!viewed.moves(&content, ten).next, "{seconds:?} in a view");
        }
    }
}

/// The section ends with its part, and the part's next section, which ends
/// no unit, is never entered.
#[test]
fn of_two_units_whose_maximum_elapses_at_one_moment_the_outer_ends() {
    let content = test_with("time-limits/section-maximum", |test| {
        let part = r#"submission-mode="individual">"#;
        test.replace(part, &format!(r#"{part}<qti-time-limits max-time="60"/>"#))
    });
    let mut session = TestSession::new(&content, at(0), 5);
    assert_eq!(
        session.end_elapsed(&content, at(60_000)),
        Ok(vec![Identifier::from_static("P1")])
    );
}

/// The session of the second item, which its template default creates as the
/// candidate comes to it, closes 20 seconds into its attempt, by a submission
/// or by its maximum time, and a break of an hour follows: the hour counts
/// for nothing, and what the candidate spent before the attempt neither.
#[test]
fn a_minimum_time_passes_while_the_candidate_is_at_the_closed_item() {
    for maximum in ["", r#" max-time="20""#] {
        let limits = format!(r#"<qti-time-limits min-time="60"{maximum}/>"#);
        let five = constant("integer", "5");
        let default = rule(
            "qti-template-default",
            r#"template-identifier="POINTS""#,
            &five,
        );
        let items =
            item_ref("I1", "") + &item_ref("I2", &(limits + &default)) + &item_ref("I3", "");
        let linear = ["linear", "individual"];
        let content = points(&[test_part("P1", linear, &section("S1", &items))]);
        let mut session = TestSession::new(&content, at(0), 5);
        session.begin(&content, at(0)).expect("I1 begins");
        session
            .navigate(&content, at(90_000), Move::Next)
            .expect("I1 has no minimum time");
        assert_eq!(
            session.clone().navigate(&content, at(100_000), Move::Next),
            Err(TestInputError::MinimumTime(Duration::from_secs(60))),
            "before the attempt{maximum}"
        );
        session.begin(&content, at(100_000)).expect("I2 begins");
        if maximum.is_empty() {
            session
                .submit(&content, at(120_000), &key("I2"))
                .expect("I2 is submitted");
        }
        session.suspend(&content, at(130_000)).expect("it runs");
        let hour = 3_600_000;
        session
            .resume(&content, at(130_000 + hour))
            .expect("it is suspended");
        session = TestSession::restore(&content, &session.save(), Restored::All)
            .expect("the session restores");
        let i2 = session.item_session(&content, &key("I2"));
        assert_eq!(i2.map(|item| item.state()), Some(ItemState::Closed));
        assert!(!session.moves(&content, at(159_000 + hour)).next);
        assert_eq!(
            session.navigate(&content, at(159_000 + hour), Move::Next),
            Err(TestInputError::MinimumTime(Duration::from_secs(1))),
            "59 seconds into the item{maximum}"
        );
        assert!(session.moves(&content, at(160_000 + hour)).next);
        session
            .navigate(&content, at(160_000 + hour), Move::Next)
            .expect("the minimum time has passed");
    }
}

#[test]
fn a_submission_ends_each_late_unit_whose_maximum_has_elapsed() {
    for (holder, state, second) in [
        ("S1", TestState::Interacting, ItemState::Closed),
        ("P1", TestState::Closed, ItemState::Closed),
        (
            "time-limits-section-maximum",
            TestState::Closed,
            ItemState::Closed,
        ),
    ] {
        let content = limited(holder, r#"max-time="60" allow-late-submission="true""#);
        for (seconds, state, second) in [
            (59, TestState::Interacting, ItemState::Initial),
            (60, state, second),
        ] {
            let mut session = TestSession::new(&content, at(0), 5);
            session.begin(&content, at(0)).expect("I1 begins");
            session
                .submit(&content, at(seconds * 1_000), &key("I1"))
                .expect("late submission is allowed");
            let found = session
                .item_session(&content, &key("I2"))
                .expect("the test has I2")
                .state();
            assert_eq!(
                (session.state(), found),
                (state, second),
                "{holder} after {seconds} s"
            );
        }
    }
    // A unit that allows late submission and has no maximum never ends so.
    let content = limited(
        "time-limits-section-maximum",
        r#"allow-late-submission="true""#,
    );
    let mut session = TestSession::new(&content, at(0), 5);
    session.begin(&content, at(0)).expect("I1 begins");
    session
        .submit(&content, at(60_000), &key("I1"))
        .expect("I1 is submitted");
    assert_eq!(session.state(), TestState::Interacting);
}

#[test]
fn the_end_of_a_timed_unit_scores_the_response_it_holds() {
    for holder in ["item-ref identifier=\"I1\" href=\"item.xml\"", "section"] {
        let content = individual_with(|test| {
            let limits = r#"<qti-time-limits max-time="20"/>"#;
            if holder == "section" {
                test.replace(r#"visible="true">"#, &format!(r#"visible="true">{limits}"#))
            } else {
                test.replace(
                    &format!("<qti-assessment-{holder}/>"),
                    &format!("<qti-assessment-{holder}>{limits}</qti-assessment-item-ref>"),
                )
            }
        });
        let mut session = TestSession::new(&content, at(0), 5);
        session.begin(&content, at(0)).expect("I1 begins");
        session
            .respond(&content, at(10_000), &key("I1"), choice("B"))
            .expect("I1 takes a response");
        session
            .end_elapsed(&content, at(20_000))
            .expect("every item is held");
        assert_eq!(
            session.outcome(&Identifier::from_static("SCORE")),
            Some(&VariableValue::Single(Single::Float(1.0))),
            "{holder}"
        );
    }
}

#[test]
fn the_maximum_time_of_a_unit_is_the_declared_with_the_additional_and_granted() {
    let test_itself = Identifier::from_static("time-limits-section-maximum");
    let s1 = Identifier::from_static("S1");
    for (holder, other) in [(&test_itself, &s1), (&s1, &test_itself)] {
        let content = limited(holder.as_str(), r#"max-time="60""#);
        let mut session = with_additional(&content, AdditionalTime::Minutes(1));
        for _ in 0..2 {
            session
                .grant_time(&content, at(0), holder, Duration::from_secs(5))
                .expect("the unit has a maximum");
        }
        assert_eq!(
            session.maximum_time(&content, holder),
            Some(Duration::from_secs(130)),
            "each grant adds to those before it"
        );
        assert_eq!(session.maximum_time(&content, other), None);
        assert_eq!(
            TestSession::restore(&content, &session.save(), Restored::All)
                .expect("the session restores")
                .maximum_time(&content, holder),
            session.maximum_time(&content, holder)
        );
    }
}

#[test]
fn the_timed_units_are_those_the_candidate_is_in_with_the_time_left_until_the_end() {
    let content = test_with("time-limits/section-maximum", |test| {
        test.replace(
            r#"title="Timed" visible="true""#,
            r#"title="Timed" visible="false""#,
        )
        .replace(
            r#"<qti-test-part identifier="P1""#,
            r#"<qti-time-limits max-time="90"/><qti-test-part title="Part" identifier="P1""#,
        )
        .replace(
            r#"submission-mode="individual">"#,
            r#"submission-mode="individual"><qti-time-limits max-time="80"/>"#,
        )
        .replace(
            r#"href="item.xml"/>"#,
            r#"href="item.xml"><qti-time-limits max-time="30"/></qti-assessment-item-ref>"#,
        )
    });
    let mut session = TestSession::new(&content, at(0), 5);
    session.begin(&content, at(5_000)).expect("I1 begins");
    let units = |session: &TestSession, seconds: i64| -> Vec<(String, bool, Option<u64>)> {
        session
            .timed_units(&content, at(seconds * 1_000))
            .into_iter()
            .map(|unit| {
                let named = format!("{} {}", unit.identifier, unit.title.unwrap_or_default());
                (
                    named,
                    unit.visible,
                    unit.remaining.map(|left| left.as_secs()),
                )
            })
            .collect()
    };
    let item = content.item(&Identifier::from_static("I1"));
    let title = item.expect("the test has I1").item().title.clone();
    let test_title = content.test().title.clone();
    let expected = |test: u64, part: u64, section: u64, item: u64| {
        vec![
            (
                format!("time-limits-section-maximum {test_title}"),
                true,
                Some(test),
            ),
            ("P1 Part".to_owned(), true, Some(part)),
            ("S1 Timed".to_owned(), false, Some(section)),
            (format!("I1 {title}"), true, Some(item)),
        ]
    };
    assert_eq!(units(&session, 5), expected(85, 75, 55, 30));
    assert_eq!(
        units(&session, 15),
        expected(75, 65, 45, 20),
        "ten seconds later, with no input between"
    );
    session
        .end_test(&content, at(20_000))
        .expect("the candidate ends the test");
    let test_alone = vec![(
        format!("time-limits-section-maximum {test_title}"),
        true,
        Some(70),
    )];
    assert_eq!(units(&session, 60), test_alone, "its time stands still");
}

#[test]
fn the_end_of_a_section_closes_the_items_of_the_sections_in_it() {
    let nested = section("S2", &item_ref("I2", ""));
    let limits = r#"<qti-time-limits max-time="10"/>"#;
    let held = section("S1", &format!("{limits}{}{nested}", item_ref("I1", "")));
    let parts = [held, section("S3", &item_ref("I3", ""))].concat();
    let content = points(&[test_part("P1", ["nonlinear", "individual"], &parts)]);
    let mut session = TestSession::new(&content, at(0), 5);
    session
        .end_elapsed(&content, at(10_000))
        .expect("every item is held");
    for (reference, state) in [
        ("I1", ItemState::Closed),
        ("I2", ItemState::Closed),
        ("I3", ItemState::Initial),
    ] {
        let item = session
            .item_session(&content, &key(reference))
            .expect("the test has the item");
        assert_eq!(item.state(), state, "{reference}");
    }
}

/// `S1`, for 30 seconds, and `P1`, which holds it, for 60, both allow late
/// submission, and have both run out when the candidate leaves the only item
/// of `S1` after 90. What stands behind `S1` in `P1` is passed by, and the 35
/// seconds of `S3`, in the next part, run from then on.
///
/// qti/test-processing#Late submission after a section and its part have run out
#[test]
fn a_late_submission_ends_the_section_and_its_part_and_the_time_of_the_next_part_runs() {
    let limited = |seconds: u32, late: bool, held: &str| {
        format!(r#"<qti-time-limits max-time="{seconds}" allow-late-submission="{late}"/>{held}"#)
    };
    let linear = ["linear", "individual"];
    let first = section("S1", &limited(30, true, &item_ref("I1", "")));
    let last = section("S3", &limited(35, false, &item_ref("I3", "")));
    let second = item_ref("I2", "");
    for behind in [
        String::new(),
        section("S2", &second),
        adaptive_section("A", "", &second),
    ] {
        let content = points(&[
            test_part(
                "P1",
                linear,
                &limited(60, true, &format!("{first}{behind}")),
            ),
            test_part("P2", linear, &last),
        ]);
        for submits in [true, false] {
            let mut session = TestSession::new(&content, at(0), 5);
            session.begin(&content, at(0)).expect("I1 begins");
            let left = if submits {
                session.submit(&content, at(90_000), &key("I1"))
            } else {
                session.navigate(&content, at(90_000), Move::Next)
            };
            left.expect("late submission is allowed");
            assert_eq!(
                (
                    standing(&session, &content).as_deref(),
                    session.next_expiry(&content)
                ),
                (Some("I3"), Some(at(125_000))),
                "submitted: {submits}, behind S1: {behind}"
            );
        }
    }
}

#[test]
fn an_attempt_the_candidate_ends_late_through_its_interaction_ends_the_test() {
    let content = test_with("end-attempt/hint-in-a-test", |test| {
        test.replace(
            "<qti-test-part",
            r#"<qti-time-limits max-time="60" allow-late-submission="true"/><qti-test-part"#,
        )
    });
    let item = content.item(&Identifier::from_static("I1"));
    let hint = item
        .expect("the test has I1")
        .item()
        .response_declarations
        .iter()
        .find(|declaration| declaration.base_type == Some(BaseType::Boolean))
        .expect("an end-attempt interaction is bound to a boolean")
        .identifier
        .clone();
    let mut session = TestSession::new(&content, at(0), 5);
    session.begin(&content, at(0)).expect("I1 begins");
    session
        .end_attempt(&content, at(60_000), &key("I1"), &hint)
        .expect("late submission is allowed");
    assert_eq!(session.state(), TestState::Closed);
}

/// A test part `identifier` of the item `item`, navigated in linear mode, with
/// `limits`.
fn limited_part(identifier: &str, limits: &str, item: &str) -> String {
    let held = section(&format!("S-{item}"), &item_ref(item, ""));
    test_part(
        identifier,
        ["linear", "individual"],
        &(limits.to_owned() + &held),
    )
}

/// kernel/candidate-session#End weeks after the time limits of the test parts
#[test]
fn the_time_limits_of_the_part_and_of_those_after_it_end_the_session_together() {
    let limit = |seconds: u32| format!(r#"<qti-time-limits max-time="{seconds}"/>"#);
    let content = points(&[
        limited_part("P1", &limit(100), "I1"),
        limited_part("P2", &limit(200), "I2"),
        limited_part("P3", &limit(400), "I3"),
    ]);
    let mut session = TestSession::new(&content, at(0), 5);
    session.begin(&content, at(0)).expect("I1 begins");
    assert_eq!(session.latest_end(&content, at(0)), Some(at(700_000)));
    assert_eq!(
        session.latest_end(&content, at(30_000)),
        Some(at(700_000)),
        "the time in the part has passed"
    );
    session
        .grant_time(
            &content,
            at(30_000),
            &Identifier::from_static("P3"),
            Duration::from_secs(50),
        )
        .expect("the third part is ahead");
    assert_eq!(session.latest_end(&content, at(30_000)), Some(at(750_000)));
    session
        .suspend(&content, at(40_000))
        .expect("the session is suspended");
    assert_eq!(
        session.latest_end(&content, at(90_000)),
        Some(at(800_000)),
        "were it resumed after 50 seconds"
    );
    session
        .resume(&content, at(90_000))
        .expect("the session is resumed");
    session
        .navigate(&content, at(95_000), Move::Next)
        .expect("the second part follows");
    assert_eq!(
        session.latest_end(&content, at(95_000)),
        Some(at(745_000)),
        "what was left of the first part is gone"
    );
}

/// kernel/candidate-session#End after a test part without a time limit
#[test]
fn a_part_that_nothing_ends_leaves_the_session_without_a_latest_end() {
    let limit = r#"<qti-time-limits max-time="100"/>"#;
    let late = r#"<qti-time-limits max-time="100" allow-late-submission="true"/>"#;
    for (of_the_test, second, latest) in [
        ("", "", None),
        ("", late, None),
        (late, "", None),
        (limit, "", Some(at(100_000))),
    ] {
        let named = format!("{of_the_test}, {second}");
        let content = points(&[
            of_the_test.to_owned() + &limited_part("P1", limit, "I1"),
            limited_part("P2", second, "I2"),
            limited_part("P3", limit, "I3"),
        ]);
        let mut session = TestSession::new(&content, at(0), 5);
        session.begin(&content, at(0)).expect("I1 begins");
        assert_eq!(session.latest_end(&content, at(0)), latest, "{named}");
        for item in ["I2", "I3"] {
            assert_eq!(session.latest_end(&content, at(10_000)), latest, "{named}");
            session
                .navigate(&content, at(10_000), Move::Next)
                .expect("the next part follows");
            assert_eq!(standing(&session, &content).as_deref(), Some(item));
        }
        assert_eq!(
            session.latest_end(&content, at(10_000)),
            latest.or(Some(at(110_000))),
            "{named}: in the last part"
        );
    }
}
