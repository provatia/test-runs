//! The last report of an adaptive section that the session leaves otherwise
//! than as its CAT engine ends it, and the outcomes the engine answers.

use std::collections::BTreeMap;

use provatia_qti::{Identifier, Single, VariableValue};
use provatia_qti_runtime::{
    ExternalScore, Move, Restored, StageOutcomes, TestContent, TestInputError, TestSession,
};
use serde_json::{Value as Json, json};

use crate::support::{
    adaptive_section, at, choice, identifiers, item_ref, item_with, key, section, standing, test,
    test_part, test_with, unsettled,
};

/// `THETA` at `value`, as a CAT engine reports it.
fn theta(value: f64) -> StageOutcomes {
    StageOutcomes {
        test: BTreeMap::from([(
            Identifier::from_static("THETA"),
            VariableValue::Single(Single::Float(value)),
        )]),
        ..StageOutcomes::default()
    }
}

/// The value of `THETA` in `session`, and whether it awaits a score.
fn estimate(session: &TestSession, content: &TestContent) -> (Option<f64>, bool) {
    let theta = Identifier::from_static("THETA");
    let value = match session.outcome(&theta) {
        Some(VariableValue::Single(Single::Float(value))) => Some(*value),
        _ => None,
    };
    let awaiting = session.awaiting_external_test_scores(content);
    (value, awaiting.contains(&&theta))
}

/// The candidate answers the item they stand at with `B` and moves on.
fn answer(session: &mut TestSession, content: &TestContent, item: &str) {
    session.begin(content, at(0)).expect("the item begins");
    session
        .respond(content, at(0), &key(item), choice("B"))
        .expect("the item takes a response");
    session
        .navigate(content, at(0), Move::Next)
        .expect("the candidate moves on");
}

/// What each last report that `session` owes tells its engine: the section,
/// and of each item its identifier, status, and place.
fn told(session: &TestSession, content: &TestContent) -> Vec<(String, Json)> {
    session
        .last_reports(content)
        .iter()
        .map(|report| {
            let results = session
                .item_results(content, report)
                .expect("the times are in range");
            let told: Json = results
                .as_array()
                .into_iter()
                .flatten()
                .map(|result| {
                    json!([
                        result["identifier"],
                        result["sessionStatus"],
                        result["sequenceIndex"]
                    ])
                })
                .collect();
            (report.section.to_string(), told)
        })
        .collect()
}

/// `adaptive-section/two-stages`, navigated in `mode`, with ten seconds for
/// its adaptive section `S1`, which allows comments, and with `SCALED`, which
/// its outcome processing sets to `THETA`: the engine gave `q1` and set `THETA`
/// to 0.4 with it, the candidate answered it, and the engine set `THETA` to 0.5
/// with `q2` and `q3`.
fn in_the_second_stage(mode: &str) -> (TestContent, TestSession) {
    let content = test_with("adaptive-section/two-stages", |test| {
        test.replace(
            "<qti-adaptive-selection>",
            r#"<qti-item-session-control allow-comment="true"/>
               <qti-time-limits max-time="10"/><qti-adaptive-selection>"#,
        )
        .replace(r#""linear""#, &format!(r#""{mode}""#))
        .replace(
            "<qti-test-part ",
            r#"<qti-outcome-declaration identifier="SCALED" cardinality="single" base-type="float"/>
               <qti-test-part "#,
        )
        .replace(
            "</qti-test-part>",
            r#"</qti-test-part>
               <qti-outcome-processing>
                 <qti-set-outcome-value identifier="SCALED"><qti-variable identifier="THETA"/></qti-set-outcome-value>
               </qti-outcome-processing>"#,
        )
    });
    let s1 = Identifier::from_static("S1");
    let mut session = TestSession::new(&content, at(0), 1);
    session
        .stage(&content, at(0), &s1, &identifiers(&["q1"]), theta(0.4))
        .expect("q1 is in the pool");
    answer(&mut session, &content, "q1");
    session
        .stage(
            &content,
            at(0),
            &s1,
            &identifiers(&["q2", "q3"]),
            theta(0.5),
        )
        .expect("q2 and q3 are in the pool");
    (content, session)
}

/// The test of interpretation INT-156 of the conformance suite.
///
/// qti/test-processing#Test ended in the middle of a stage
/// qti/test-processing#Time of an adaptive section over
/// qti/test-processing#Last report after an engine failure
#[test]
fn a_section_left_before_its_engine_ends_it_owes_a_report_of_the_items_begun_since_the_last() {
    type Leave = fn(&mut TestSession, &TestContent) -> Result<(), TestInputError>;
    let terminate: Leave = |session, content| session.terminate(content, at(1_000));
    let time_over: Leave = |session, content| session.end_elapsed(content, at(10_000)).map(drop);
    let no_stage: Leave =
        |session, content| session.no_stage(content, at(1_000), &Identifier::from_static("S1"));
    let q2 = json!(["q2", "final", 2]);
    for (name, answered, begins_q3, leave, reported, standing_at) in [
        ("terminated", 1, false, terminate, json!([q2]), None),
        (
            "terminated with q3 open",
            1,
            true,
            terminate,
            json!([q2, ["q3", "initial", 3]]),
            None,
        ),
        (
            "terminated while a stage is awaited",
            2,
            false,
            terminate,
            json!([q2, ["q3", "final", 3]]),
            None,
        ),
        ("out of time", 1, false, time_over, json!([q2]), Some("z1")),
        (
            "given no stage",
            2,
            false,
            no_stage,
            json!([q2, ["q3", "final", 3]]),
            Some("z1"),
        ),
    ] {
        let (content, mut session) = in_the_second_stage("linear");
        for item in ["q2", "q3"].into_iter().take(answered) {
            answer(&mut session, &content, item);
        }
        if begins_q3 {
            session.begin(&content, at(0)).expect("q3 begins");
        }
        assert_eq!(told(&session, &content), [], "{name}");
        assert_eq!(estimate(&session, &content), (Some(0.5), false), "{name}");
        leave(&mut session, &content).expect(name);
        assert_eq!(standing(&session, &content).as_deref(), standing_at);
        assert_eq!(
            told(&session, &content),
            [("S1".to_owned(), reported)],
            "{name}"
        );
        assert_eq!(estimate(&session, &content), (Some(0.5), true), "{name}");
        assert_eq!(unsettled(&session, &content), ["THETA", "SCALED"], "{name}");
        let restored = TestSession::restore(&content, &session.save(), Restored::All)
            .expect("the session restores with its report owed");
        assert_eq!(restored, session, "{name}");

        let s1 = Identifier::from_static("S1");
        let of_item = VariableValue::Single(Single::Float(0.2));
        let answered = StageOutcomes {
            items: BTreeMap::from([(
                Identifier::from_static("q2"),
                BTreeMap::from([(Identifier::from_static("EXPOSURE"), of_item.clone())]),
            )]),
            ..theta(0.7)
        };
        session
            .last_outcomes(&content, at(20_000), &s1, answered)
            .expect(name);
        assert_eq!(estimate(&session, &content), (Some(0.7), false), "{name}");
        assert_eq!(unsettled(&session, &content), [""; 0], "{name}");
        let q2 = session
            .item_session(&content, &key("q2"))
            .expect("q2 was presented");
        assert_eq!(
            q2.engine_outcomes().map(|(_, value)| value).next(),
            Some(&of_item),
            "{name}"
        );
        assert_eq!(told(&session, &content), [], "{name}");
        assert_eq!(standing(&session, &content).as_deref(), standing_at);
        assert_eq!(
            session.last_outcomes(&content, at(20_000), &s1, theta(0.9)),
            Err(TestInputError::NotAwaiting(s1)),
            "{name}: the report was answered"
        );
    }
}

/// A comment is no answer, and no engine is told of one.
///
/// qti/test-processing#Section left with nothing to report
#[test]
fn a_section_its_engine_ended_or_with_nothing_answered_since_the_last_report_owes_none() {
    let s1 = Identifier::from_static("S1");
    for (mode, commented) in [("linear", "q2"), ("nonlinear", "q1")] {
        let (content, mut unopened) = in_the_second_stage(mode);
        let mut ended = unopened.clone();
        unopened
            .comment(&content, at(0), &key(commented), "Is this 3 or 4?")
            .expect("S1 allows comments");
        for item in ["q2", "q3"] {
            answer(&mut ended, &content, item);
        }
        ended
            .stage(&content, at(0), &s1, &[], theta(0.6))
            .expect("the engine ends the section");
        let awaiting = TestSession::new(&content, at(0), 1);
        for (mut session, last) in [
            (unopened, (0.5, false)),
            (ended, (0.6, false)),
            (awaiting, (0.0, true)),
        ] {
            session
                .terminate(&content, at(1_000))
                .expect("the delivery system ends the test");
            assert_eq!(told(&session, &content), [], "{mode}, {last:?}");
            assert_eq!(
                estimate(&session, &content),
                (Some(last.0), last.1),
                "{mode}"
            );
        }
    }
}

/// The candidate changes the answer to `q1`, which the engine has a report of,
/// and never opens `q3`.
///
/// qti/test-processing#Last report in nonlinear mode
/// qti/test-processing#Answer changed since the last report
#[test]
fn the_last_report_of_a_nonlinear_part_holds_every_item_begun_as_it_stands() {
    let q1 = json!(["q1", "final", 1]);
    for (name, opens_q2, goes_back, reported) in [
        (
            "back from q2, which they opened",
            true,
            true,
            json!([q1, ["q2", "initial", 2]]),
        ),
        ("back from q2, unopened", false, true, json!([q1])),
        ("from another window", false, false, json!([q1])),
    ] {
        let (content, mut session) = in_the_second_stage("nonlinear");
        if opens_q2 {
            session.begin(&content, at(0)).expect("q2 begins");
        }
        if goes_back {
            session
                .navigate(&content, at(0), Move::To(key("q1")))
                .expect("q1 is open still");
        }
        session
            .respond(&content, at(0), &key("q1"), choice("A"))
            .expect("q1 takes another response");
        session
            .end_elapsed(&content, at(10_000))
            .expect("every item is held");
        assert_eq!(
            told(&session, &content),
            [("S1".to_owned(), reported)],
            "{name}"
        );
        assert_eq!(estimate(&session, &content), (Some(0.5), true), "{name}");
        let reports = session.last_reports(&content);
        let results = session
            .item_results(&content, &reports[0])
            .expect("the times are in range");
        assert_eq!(
            results[0]["responseVariables"][0]["candidateResponse"],
            json!({ "value": [{ "value": "A" }] }),
            "{name}"
        );
    }
}

/// The engine reports `THETA`, its standard error `SE`, which the test
/// declares too, and `VERSION`, which it does not declare.
///
/// qti/test-processing#Standard error of an estimate that a scorer replaces
/// qti/test-processing#Score given before the answer to a last report
#[test]
fn a_score_given_for_an_outcome_of_a_cat_engine_takes_the_place_of_all_it_reported_of_the_test() {
    let content = test_with("adaptive-section/two-stages", |test| {
        let error = r#"<qti-outcome-declaration identifier="SE" cardinality="single" base-type="float" external-scored="externalMachine"/>"#;
        test.replace("<qti-test-part ", &format!("{error}<qti-test-part "))
    });
    let [s1, theta, error, version] = ["S1", "THETA", "SE", "VERSION"].map(Identifier::from_static);
    let float = |value| VariableValue::Single(Single::Float(value));
    let reported = |value| StageOutcomes {
        test: [&theta, &error, &version]
            .map(|outcome| (outcome.clone(), float(value)))
            .into(),
        ..StageOutcomes::default()
    };
    let mut session = TestSession::new(&content, at(0), 1);
    session
        .stage(&content, at(0), &s1, &identifiers(&["q1"]), reported(0.5))
        .expect("q1 is in the pool");
    session.begin(&content, at(0)).expect("q1 begins");
    session
        .terminate(&content, at(1_000))
        .expect("the delivery system ends the test");
    assert_eq!(session.outcome(&version), Some(&float(0.5)));

    let give = |session: &mut TestSession, outcome: &Identifier| {
        let given = ExternalScore {
            key: None,
            outcome: outcome.clone(),
            value: float(1.5),
        };
        session
            .score_externally(&content, at(2_000), [given])
            .expect("the outcome takes a score");
    };
    give(&mut session, &theta);
    for answered in [false, true] {
        if answered {
            session
                .last_outcomes(&content, at(3_000), &s1, reported(0.7))
                .expect("the report is owed still");
        }
        assert_eq!(session.outcome(&theta), Some(&float(1.5)));
        assert_eq!(session.outcome(&error), Some(&float(0.0)));
        assert_eq!(session.outcome(&version), None);
        assert_eq!(session.awaiting_external_test_scores(&content), [&error]);
        let restored = TestSession::restore(&content, &session.save(), Restored::All)
            .expect("the session restores without what the engine reported");
        assert_eq!(restored, session);
    }
    give(&mut session, &error);
    assert_eq!(session.awaiting_external_test_scores(&content), [&error; 0]);
}

/// The engine reports `WEIGHT`, an outcome of `Q1`, which the test's outcome
/// processing reads.
///
/// qti/test-processing#Score in the place of an item's outcome
#[test]
fn a_score_given_for_an_outcome_of_an_item_takes_the_place_of_what_a_cat_engine_reported() {
    let content = test("adaptive-section/item-outcomes");
    let [section, weight, read] = ["A", "WEIGHT", "WEIGHT_OF_Q1"].map(Identifier::from_static);
    let q1 = key("Q1");
    let float = |value| VariableValue::Single(Single::Float(value));
    let reported = |value| StageOutcomes {
        items: BTreeMap::from([(
            q1.reference.clone(),
            BTreeMap::from([(weight.clone(), float(value))]),
        )]),
        ..StageOutcomes::default()
    };
    let mut session = TestSession::new(&content, at(0), 1);
    session
        .stage(
            &content,
            at(0),
            &section,
            &identifiers(&["Q1"]),
            reported(2.5),
        )
        .expect("Q1 is in the pool");
    session.begin(&content, at(0)).expect("Q1 begins");
    session
        .terminate(&content, at(1_000))
        .expect("the delivery system ends the test");
    assert_eq!(session.outcome(&read), Some(&float(2.5)));

    let given = ExternalScore {
        key: Some(q1.clone()),
        outcome: weight.clone(),
        value: float(1.5),
    };
    session
        .score_externally(&content, at(2_000), [given])
        .expect("the outcome takes a score");
    assert_eq!(session.outcome(&read), Some(&float(1.5)));
    session
        .last_outcomes(&content, at(3_000), &section, reported(0.7))
        .expect("the report is owed still");
    assert_eq!(session.outcome(&read), Some(&float(1.5)));
}

/// Re-evaluates the item of `reference` in `session` against a version with
/// `now` in the place of `was`, and gives the content that carries it.
fn revised(
    session: &mut TestSession,
    content: &TestContent,
    reference: &str,
    (was, now): (&str, &str),
) -> TestContent {
    let version = item_with("adaptive-section/two-stages", |item| item.replace(was, now));
    let key = key(reference);
    session
        .reevaluate(content, at(2_000), &key, &version)
        .expect("the version scores the answer");
    content
        .with_item_version(&key.reference, version)
        .expect("the content takes the version")
}

/// A version of the item by whose key `A` is right, in the place of `B`.
const OTHER_KEY: (&str, &str) = ("<qti-value>B</qti-value>", "<qti-value>A</qti-value>");

/// qti/test-processing#Key corrected after the engine counted the answer
/// qti/test-processing#Version that scores an answer as before
#[test]
fn an_estimate_is_outdated_while_an_answer_that_the_engine_counted_scores_otherwise() {
    let s1 = Identifier::from_static("S1");
    let theta_of = Identifier::from_static("THETA");
    let (content, mut session) = in_the_second_stage("linear");
    for item in ["q2", "q3"] {
        answer(&mut session, &content, item);
    }
    session
        .stage(&content, at(1_000), &s1, &[], theta(0.5))
        .expect("the engine ends the section");
    session
        .terminate(&content, at(1_000))
        .expect("the test ends");

    let retitled = revised(
        &mut session,
        &content,
        "q1",
        (r#"title="2 + 1""#, r#"title="Sum""#),
    );
    assert_eq!(session.outdated_outcomes(&retitled), [&theta_of; 0]);
    let corrected = revised(&mut session, &retitled, "q1", OTHER_KEY);
    assert_eq!(session.outdated_outcomes(&corrected), [&theta_of]);
    assert_eq!(estimate(&session, &corrected), (Some(0.5), false));
    let restored = TestSession::restore(&corrected, &session.save(), Restored::All)
        .expect("the session restores");
    assert_eq!(restored, session);

    for value in [0.5, 0.9] {
        let mut scored = session.clone();
        let given = ExternalScore {
            key: None,
            outcome: theta_of.clone(),
            value: VariableValue::Single(Single::Float(value)),
        };
        scored
            .score_externally(&corrected, at(3_000), [given])
            .expect("the estimate takes a score");
        assert_eq!(
            scored.outdated_outcomes(&corrected),
            [&theta_of; 0],
            "{value}"
        );
        assert_eq!(estimate(&scored, &corrected), (Some(value), false));
        let delivered = revised(&mut scored, &corrected, "q1", ("", ""));
        assert_eq!(
            scored.outdated_outcomes(&delivered),
            [&theta_of],
            "the scorer counted the corrected answer"
        );
    }
    let delivered = revised(&mut session, &corrected, "q1", ("", ""));
    assert_eq!(session.outdated_outcomes(&delivered), [&theta_of; 0]);
}

/// qti/test-processing#Key corrected before the last report is answered
#[test]
fn an_estimate_awaited_is_not_outdated_by_an_answer_that_its_last_report_holds() {
    let theta_of = Identifier::from_static("THETA");
    for (reference, outdated) in [("q2", vec![]), ("q1", vec![&theta_of])] {
        let (content, mut session) = in_the_second_stage("linear");
        answer(&mut session, &content, "q2");
        session
            .terminate(&content, at(1_000))
            .expect("the test ends");
        let content = revised(&mut session, &content, reference, OTHER_KEY);
        assert_eq!(estimate(&session, &content), (Some(0.5), true));
        assert_eq!(session.outdated_outcomes(&content), [&theta_of; 0]);
        session
            .last_outcomes(
                &content,
                at(3_000),
                &Identifier::from_static("S1"),
                theta(0.7),
            )
            .expect("the engine is owed the report");
        assert_eq!(estimate(&session, &content), (Some(0.7), false));
        assert_eq!(
            session.outdated_outcomes(&content),
            outdated,
            "{reference}: the report held q2 alone"
        );
    }
}

/// The time of `A1` is over with `I2` open, and the candidate goes on with
/// `A2`, a section of the same engine.
///
/// qti/test-processing#Two adaptive sections that report one outcome
#[test]
fn a_last_report_answered_late_changes_no_outcome_a_later_section_has_set() {
    let pool = |items: [&str; 2]| items.map(|item| item_ref(item, "")).concat();
    let limit = r#"<qti-time-limits max-time="10"/>"#;
    let sections = [
        adaptive_section("A1", limit, &pool(["q1", "q2"])),
        adaptive_section("A2", "", &pool(["q3", "q4"])),
        section("S2", &item_ref("z1", "")),
    ];
    let content = test_with("adaptive-section/two-stages", |test| {
        let (head, _) = test
            .split_once("<qti-test-part")
            .expect("the test has a part");
        let part = test_part("P1", ["linear", "individual"], &sections.concat());
        format!("{head}{part}</qti-assessment-test>")
    });
    let [a1, a2] = ["A1", "A2"].map(Identifier::from_static);
    let mut session = TestSession::new(&content, at(0), 1);
    for (item, value) in [("q1", 0.1), ("q2", 0.2)] {
        session
            .stage(&content, at(0), &a1, &identifiers(&[item]), theta(value))
            .expect("the item is in the pool");
        if item == "q1" {
            answer(&mut session, &content, item);
        }
    }
    session.begin(&content, at(0)).expect("q2 begins");
    session
        .end_elapsed(&content, at(10_000))
        .expect("every item is held");
    assert_eq!(standing(&session, &content).as_deref(), Some("A2"));
    assert_eq!(estimate(&session, &content), (Some(0.2), true));

    let mut early = session.clone();
    early
        .last_outcomes(&content, at(11_000), &a1, theta(0.3))
        .expect("the report of A1 is owed");
    assert_eq!(estimate(&early, &content), (Some(0.3), false));

    session
        .stage(&content, at(11_000), &a2, &identifiers(&["q3"]), theta(0.9))
        .expect("q3 is in the pool");
    assert_eq!(estimate(&session, &content), (Some(0.9), false));
    session
        .last_outcomes(&content, at(12_000), &a1, theta(0.3))
        .expect("the report of A1 is owed");
    assert_eq!(estimate(&session, &content), (Some(0.9), false));
}

/// `adaptive-section/two-stages`, whose items have response processing where
/// `processed`, and whose outcome processing sets `SUM` to the `POINTS` of its
/// items, which none declares: the engine gave `q1` and `q2` 3 each, and the
/// candidate answered both and `z1`, of the section after.
fn with_points_of_the_engine(processed: bool) -> (TestContent, TestSession) {
    let edited = test_with("adaptive-section/two-stages", |test| {
        test.replace(
            "<qti-test-part ",
            r#"<qti-outcome-declaration identifier="SUM" cardinality="single" base-type="float"/>
               <qti-test-part "#,
        )
        .replace(
            "</qti-test-part>",
            r#"</qti-test-part>
               <qti-outcome-processing>
                 <qti-set-outcome-value identifier="SUM">
                   <qti-sum><qti-test-variables variable-identifier="POINTS"/></qti-sum>
                 </qti-set-outcome-value>
               </qti-outcome-processing>"#,
        )
    });
    let item = item_with("adaptive-section/two-stages", |item| {
        if processed {
            return item;
        }
        let (before, _) = item
            .split_once("<qti-response-processing")
            .expect("the item has response processing");
        format!("{before}</qti-assessment-item>")
    });
    let test = edited.test().clone();
    let items = test
        .item_refs()
        .map(|reference| (reference.identifier.clone(), item.item().clone()))
        .collect();
    let content = TestContent::new(test, &BTreeMap::new(), items).expect("the test takes the item");

    let points = |item| StageOutcomes {
        items: BTreeMap::from([(
            Identifier::from_static(item),
            BTreeMap::from([(
                Identifier::from_static("POINTS"),
                VariableValue::Single(Single::Float(3.0)),
            )]),
        )]),
        ..theta(0.4)
    };
    let s1 = Identifier::from_static("S1");
    let mut session = TestSession::new(&content, at(0), 1);
    session
        .stage(&content, at(0), &s1, &identifiers(&["q1"]), theta(0.1))
        .expect("q1 is in the pool");
    answer(&mut session, &content, "q1");
    session
        .stage(&content, at(0), &s1, &identifiers(&["q2"]), points("q1"))
        .expect("q2 is in the pool");
    answer(&mut session, &content, "q2");
    session
        .stage(&content, at(0), &s1, &[], points("q2"))
        .expect("the engine ends the section");
    answer(&mut session, &content, "z1");
    (content, session)
}

/// qti/test-processing#Lost outcome of a CAT engine
#[test]
fn a_sum_of_what_an_engine_gave_an_item_is_awaited_where_the_item_is_lost() {
    let sum = Identifier::from_static("SUM");
    for processed in [true, false] {
        let (content, session) = with_points_of_the_engine(processed);
        assert_eq!(unsettled(&session, &content), Vec::<&str>::new());
        for (position, points, awaited) in [(0, 3.0, vec!["SUM"]), (2, 6.0, vec![])] {
            let mut saved = session.save();
            let item = saved.items.get_mut(&position).expect("the item is held");
            item.session = Some(json!({ "version": 0 }));
            let (ended, lost) =
                TestSession::restore_ended(&content, &saved).expect("the test session restores");
            assert_eq!(lost.len(), 1);
            assert_eq!(
                (ended.outcome(&sum), unsettled(&ended, &content)),
                (Some(&VariableValue::Single(Single::Float(points))), awaited),
                "the item at {position}, processed: {processed}"
            );
        }
    }
}
