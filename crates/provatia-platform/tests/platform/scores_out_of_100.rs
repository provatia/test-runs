//! Scores out of 100: what the document of an assembled test gives, run by the
//! kernel's engine, beside the same share computed in whole numbers.

use std::collections::BTreeMap;
use std::sync::Arc;

use proptest::prelude::*;
use provatia_qti::{
    AssessmentItem, AssessmentTest, Identifier, OutcomeDeclaration, Single, VariableValue,
};
use provatia_qti_runtime::{
    ExternalScore, ItemContent, ItemKey, Move, TestContent, TestSession, TestState, Timestamp,
};
use serde_json::{Value, json};

use crate::assembled_tests::{ITEM, document_of, written};

/// When every answer of this module is given.
const NOW: Timestamp = Timestamp::from_unix_milliseconds(0);

/// When the time of each of its tests, a minute, is over.
const TIME_OVER: Timestamp = Timestamp::from_unix_milliseconds(60_000);

/// How a test ends before its last question.
#[derive(Debug, Clone, Copy)]
enum End {
    /// The candidate ends it.
    Candidate,
    /// Its time does.
    Time,
}

fn identifier(text: &str) -> Identifier {
    text.parse().expect("a QTI identifier")
}

/// An item of `most` points, which scores the number typed, or, where a marker
/// scores it, what they give.
fn item(most: f64, is_marked: bool) -> Arc<ItemContent> {
    let marked = if is_marked {
        r#" external-scored="human""#
    } else {
        ""
    };
    let processing = if is_marked {
        ""
    } else {
        r#"<qti-response-processing>
    <qti-response-condition>
      <qti-response-if>
        <qti-not><qti-is-null><qti-variable identifier="RESPONSE"/></qti-is-null></qti-not>
        <qti-set-outcome-value identifier="SCORE"><qti-variable identifier="RESPONSE"/></qti-set-outcome-value>
      </qti-response-if>
    </qti-response-condition>
  </qti-response-processing>"#
    };
    let document = format!(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="points" title="Points" adaptive="false" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="float"/>
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float" normal-maximum="{most}"{marked}/>
  <qti-item-body><p><qti-text-entry-interaction response-identifier="RESPONSE"/></p></qti-item-body>
  {processing}
</qti-assessment-item>"#
    );
    let item = AssessmentItem::read(&document).expect("an item");
    Arc::new(ItemContent::new(item).expect("an item that runs"))
}

/// Items of these points, which score the number typed.
fn items(most: &[f64]) -> Vec<Arc<ItemContent>> {
    most.iter().map(|most| item(*most, false)).collect()
}

/// A section of `count` items.
fn section(count: usize) -> Value {
    json!({ "title": "Questions", "items": vec![json!({ "item": ITEM }); count] })
}

/// An assembly of `parts` whose score is out of 100, for a minute.
fn out_of_100(parts: &Value) -> Value {
    json!({
        "title": "Out of 100",
        "navigation_mode": "nonlinear",
        "time_limit_seconds": 60,
        "score_scale": "out_of_100",
        "parts": parts,
    })
}

/// A test part of `sections`, whose answers are scored when it ends.
fn part(sections: &Value) -> Value {
    json!({ "title": "Questions", "sections": sections })
}

/// A test in progress.
struct Taken {
    content: TestContent,
    session: TestSession,
}

impl Taken {
    /// The test of the assembly `stated`, whose items are `items`, begun with
    /// the draws of `seed`.
    fn begun(stated: &Value, items: &[Arc<ItemContent>], seed: u64) -> Self {
        let maxima: Vec<Option<f64>> = items
            .iter()
            .map(|item| most(&item.item().outcome_declarations, "SCORE"))
            .collect();
        let test = AssessmentTest::read(&written(stated, &maxima)).expect("a test");
        let references = test.item_refs().map(|held| held.identifier.clone());
        let items = references.zip(items.iter().cloned()).collect();
        let content =
            TestContent::with_items(test, &BTreeMap::new(), items).expect("a test that runs");
        let session = TestSession::new(&content, NOW, seed);
        Self { content, session }
    }

    /// Goes through as many items as `answers` holds, in the order presented,
    /// and types each of them that is given.
    fn answer(&mut self, answers: impl IntoIterator<Item = Option<f64>>) {
        for (place, points) in answers.into_iter().enumerate() {
            if place > 0 {
                self.go_on();
            }
            let position = self.session.position(&self.content).expect("an item");
            let key = position.key.clone();
            self.session.begin(&self.content, NOW).expect("it begins");
            if let Some(points) = points {
                let typed = VariableValue::Single(Single::Float(points));
                let responses = [(identifier("RESPONSE"), typed)].into_iter().collect();
                self.session
                    .respond(&self.content, NOW, &key, responses)
                    .expect("the answer is taken");
            }
        }
    }

    /// Goes to the next item, of the next test part after the last of one.
    fn go_on(&mut self) {
        if self.session.moves(&self.content, NOW).next {
            self.session.navigate(&self.content, NOW, Move::Next)
        } else {
            self.session.end_test_part(&self.content, NOW)
        }
        .expect("a next item");
    }

    fn end(&mut self, end: End) {
        match end {
            End::Candidate => self.session.end_test(&self.content, NOW),
            End::Time => self
                .session
                .end_elapsed(&self.content, TIME_OVER)
                .map(|_| ()),
        }
        .expect("the test ends");
        assert_eq!(self.session.state(), TestState::Closed);
    }

    /// The number that `outcome` holds.
    fn number(&self, outcome: &str) -> f64 {
        match self.session.outcome(&identifier(outcome)) {
            Some(VariableValue::Single(Single::Float(number))) => *number,
            other => panic!("{outcome} holds {other:?}"),
        }
    }

    /// The value of `outcome` and the most that it declares.
    fn of_most(&self, outcome: &str) -> (f64, Option<f64>) {
        let declared = &self.content.test().outcome_declarations;
        (self.number(outcome), most(declared, outcome))
    }

    /// Whether the candidate is given the item at `place` of the assembly.
    fn is_given(&self, place: usize) -> bool {
        self.place(place).is_some()
    }

    /// Where the item at `place` of the assembly stands among those given.
    fn place(&self, place: usize) -> Option<usize> {
        let mut references = self.content.test().item_refs();
        let reference = references.nth(place).expect("an item").identifier.clone();
        self.session.position_of(&ItemKey {
            reference,
            occurrence: None,
        })
    }
}

/// The maximum that `outcome` declares among `declared`.
fn most(declared: &[OutcomeDeclaration], outcome: &str) -> Option<f64> {
    let declared = declared
        .iter()
        .find(|declared| declared.identifier.as_str() == outcome);
    let maximum = declared.expect("the outcome").normal_maximum.as_ref();
    maximum.map(|maximum| *maximum.value())
}

/// platform/test-assembly#Thirty-five questions
#[test]
fn twenty_six_of_thirty_five_right_fall_short_of_75_and_twenty_seven_reach_it() {
    let mut stated = out_of_100(&json!([part(&json!([section(35)]))]));
    stated["pass_score"] = json!(75);
    stated["pass_label"] = json!("Passed");
    document_of(&stated, &[Some(1.0); 35]);
    for (right, score, is_passed) in [(26, 74.29, false), (27, 77.14, true)] {
        let mut taken = Taken::begun(&stated, &items(&[1.0; 35]), 1);
        taken.answer((0..35).map(|place| Some(if place < right { 1.0 } else { 0.0 })));
        taken.end(End::Candidate);
        assert_eq!(taken.of_most("SCORE"), (score, Some(100.0)));
        assert_eq!(
            taken.session.outcome(&identifier("PASS")),
            Some(&VariableValue::Single(Single::Boolean(is_passed)))
        );
    }
}

/// platform/test-assembly#Time over after 5 of 35 questions
#[test]
fn the_questions_never_seen_count_however_the_test_ends() {
    let sections = [
        json!([part(&json!([section(35)]))]),
        // The other 30 are in a test part that is never begun.
        json!([part(&json!([section(5)])), part(&json!([section(30)]))]),
    ];
    for parts in &sections {
        for mode in ["linear", "nonlinear"] {
            for shown in ["after_test", "after_each_item"] {
                for end in [End::Candidate, End::Time] {
                    let mut stated = out_of_100(parts);
                    stated["navigation_mode"] = json!(mode);
                    stated["explanations_shown"] = json!(shown);
                    let mut taken = Taken::begun(&stated, &items(&[1.0; 35]), 1);
                    taken.answer([Some(1.0); 5]);
                    taken.end(end);
                    assert_eq!(taken.number("SCORE"), 14.29, "{stated} {end:?}");
                }
            }
        }
    }
}

/// platform/test-assembly#Questions of unequal points
#[test]
fn the_scores_of_sections_stay_points() {
    let mut algebra = section(2);
    algebra["qti_identifier"] = json!("ALJABAR");
    let mut geometry = section(3);
    geometry["qti_identifier"] = json!("GEOMETRI");
    let stated = out_of_100(&json!([part(&json!([algebra, geometry]))]));
    let mut taken = Taken::begun(&stated, &items(&[12.0, 8.0, 5.0, 10.0, 15.0]), 1);
    taken.answer([12.0, 6.0, 5.0, 3.0, 15.0].map(Some));
    taken.end(End::Candidate);
    assert_eq!(taken.of_most("SCORE"), (82.0, Some(100.0)));
    assert_eq!(taken.of_most("ALJABAR"), (18.0, Some(20.0)));
    assert_eq!(taken.of_most("GEOMETRI"), (23.0, Some(30.0)));
}

/// platform/test-assembly#Selected questions
#[test]
fn a_selection_counts_the_questions_given_alone() {
    let mut selecting = section(3);
    selecting["select"] = json!(2);
    let stated = out_of_100(&json!([part(&json!([selecting]))]));
    let mut taken = (0..100)
        .map(|seed| Taken::begun(&stated, &items(&[1.0, 2.0, 3.0]), seed))
        .find(|taken| taken.is_given(0) && taken.is_given(2))
        .expect("a draw of the first and the third");
    let third = Move::To(ItemKey {
        reference: identifier("I3"),
        occurrence: None,
    });
    taken
        .session
        .navigate(&taken.content, NOW, third)
        .expect("the third is given");
    taken.answer([Some(3.0)]);
    taken.end(End::Time);
    assert_eq!(taken.number("SCORE"), 75.0);
}

/// platform/test-assembly#Essay still to be marked
#[test]
fn an_essay_counts_with_its_maximum_before_it_is_marked() {
    let stated = out_of_100(&json!([part(&json!([section(3)]))]));
    let items = [item(2.0, false), item(2.0, false), item(6.0, true)];
    let mut taken = Taken::begun(&stated, &items, 1);
    taken.answer([Some(2.0), Some(0.0), Some(1.0)]);
    taken.end(End::Candidate);
    let is_final = |taken: &Taken| {
        let unsettled = taken.session.unsettled_outcomes(&taken.content);
        !unsettled.contains(&&identifier("SCORE"))
    };
    assert_eq!((taken.number("SCORE"), is_final(&taken)), (20.0, false));

    let mark = ExternalScore {
        key: Some("I3".parse().expect("a key")),
        outcome: identifier("SCORE"),
        value: VariableValue::Single(Single::Float(4.0)),
    };
    taken
        .session
        .score_externally(&taken.content, NOW, [mark])
        .expect("the mark is taken");
    assert_eq!((taken.number("SCORE"), is_final(&taken)), (60.0, true));
}

#[test]
fn a_half_is_rounded_upwards() {
    // 0.625, and 1.005, whose nearest float is below it.
    for (got, most, score) in [(1.0, 160.0, 0.63), (2.01, 200.0, 1.01)] {
        let stated = out_of_100(&json!([part(&json!([section(1)]))]));
        let mut taken = Taken::begun(&stated, &items(&[most]), 1);
        taken.answer([Some(got)]);
        taken.end(End::Candidate);
        assert_eq!(taken.number("SCORE"), score);
    }
}

/// platform/test-assembly#Wrong answers that cost points
#[test]
fn a_score_is_no_less_than_0() {
    let stated = out_of_100(&json!([part(&json!([section(3)]))]));
    let mut taken = Taken::begun(&stated, &items(&[1.0; 3]), 1);
    taken.answer([Some(1.0), Some(-1.0), Some(-1.0)]);
    taken.end(End::Candidate);
    assert_eq!(taken.of_most("SCORE"), (0.0, Some(100.0)));
    assert_eq!(taken.number("S1"), -1.0);
}

/// An item in hundredths of a point: the most it gives, and what the candidate
/// gets for it, if they answer it.
type Points = (i64, Option<i64>);

/// A section: its items, and how many of them it selects, where it does.
type Drawn = (Vec<Points>, Option<prop::sample::Index>);

prop_compose! {
    fn any_points()(most in 1..=1_000_i64)(
        most in Just(most),
        got in prop::option::weighted(0.8, prop_oneof![Just(most), -300..=most]),
    ) -> Points {
        (most, got)
    }
}

fn any_section() -> impl Strategy<Value = Drawn> {
    (
        prop::collection::vec(any_points(), 1..=6),
        prop::option::of(any::<prop::sample::Index>()),
    )
}

/// The share that `points` are of `most`, out of 100 and in hundredths, a half
/// rounded upwards.
fn share(points: i64, most: i64) -> i64 {
    // The greatest whole number at most 10,000 × points ÷ most + 1/2.
    (20_000 * points + most).div_euclid(2 * most).max(0)
}

proptest! {
    /// The number of the last item reached says where the test ends.
    #[test]
    fn a_score_is_the_share_of_the_points_of_all_questions_given(
        parts in prop::collection::vec(
            prop::collection::vec(any_section(), 1..=3),
            1..=3,
        ),
        mode in prop::sample::select(vec!["linear", "nonlinear"]),
        shown in prop::sample::select(vec!["after_test", "after_each_item"]),
        seed in any::<u64>(),
        reached in any::<prop::sample::Index>(),
        ends_by_time in any::<bool>(),
    ) {
        let hundredths = |number: i64| f64::from(i32::try_from(number).expect("a few")) / 100.0;
        let stated: Vec<Value> = parts
            .iter()
            .map(|sections| {
                let sections: Vec<Value> = sections
                    .iter()
                    .map(|(items, select)| {
                        let mut stated = section(items.len());
                        stated["shuffle"] = json!(true);
                        if let Some(select) = select {
                            stated["select"] = json!(select.index(items.len()) + 1);
                        }
                        stated
                    })
                    .collect();
                part(&json!(sections))
            })
            .collect();
        let points: Vec<Points> = parts
            .iter()
            .flatten()
            .flat_map(|(items, _)| items.iter().copied())
            .collect();
        let most: Vec<f64> = points.iter().map(|(most, _)| hundredths(*most)).collect();
        let mut stated = out_of_100(&json!(stated));
        stated["navigation_mode"] = json!(mode);
        stated["explanations_shown"] = json!(shown);
        let mut taken = Taken::begun(&stated, &items(&most), seed);

        let mut given: Vec<(usize, Points)> = points
            .iter()
            .enumerate()
            .filter_map(|(place, points)| Some((taken.place(place)?, *points)))
            .collect();
        given.sort_unstable();
        let last = reached.index(given.len());
        let answers = given[..=last].iter().map(|(_, (_, got))| got.map(hundredths));
        taken.answer(answers);
        taken.end(if ends_by_time { End::Time } else { End::Candidate });

        let got = given[..=last].iter().filter_map(|(_, (_, got))| *got).sum();
        let most = given.iter().map(|(_, (most, _))| *most).sum();
        let score = (hundredths(share(got, most)), Some(100.0));
        prop_assert_eq!(taken.of_most("SCORE"), score, "{} of {}", got, most);
    }
}
