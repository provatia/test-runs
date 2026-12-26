//! What each step of ending an attempt of 100 answered questions takes.
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use provatia_qti::{AssessmentItem, AssessmentTest, Identifier, Single, VariableValue};
use provatia_qti_runtime::{ItemKey, Move, Restored, SavedItem, SavedTestSession, TestContent, TestSession, Timestamp};
use serde_json::Value;

const QTI: &str = r#"xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"
    xsi:schemaLocation="http://www.imsglobal.org/xsd/imsqtiasi_v3p0 https://purl.imsglobal.org/spec/qti/v3p0/schema/xsd/imsqti_asiv3p0p1_v1p0.xsd""#;

fn item(number: usize) -> String {
    format!(r#"<?xml version="1.0" encoding="UTF-8"?>
<qti-assessment-item {QTI}
    identifier="generated-item-{number}" title="Item {number}" adaptive="false" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier">
    <qti-correct-response><qti-value>ChoiceA</qti-value></qti-correct-response>
  </qti-response-declaration>
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
  <qti-item-body>
    <qti-choice-interaction response-identifier="RESPONSE" max-choices="1">
      <qti-prompt>Question {number}</qti-prompt>
      <qti-simple-choice identifier="ChoiceA">Answer A</qti-simple-choice>
      <qti-simple-choice identifier="ChoiceB">Answer B</qti-simple-choice>
      <qti-simple-choice identifier="ChoiceC">Answer C</qti-simple-choice>
    </qti-choice-interaction>
  </qti-item-body>
  <qti-response-processing template="https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/match_correct.xml"/>
</qti-assessment-item>"#)
}

fn test(items: usize) -> String {
    let references: String = (1..=items).map(|n| format!(r#"<qti-assessment-item-ref identifier="I{n}" href="items/{n}.xml"/>"#)).collect();
    format!(r#"<?xml version="1.0" encoding="UTF-8"?>
<qti-assessment-test {QTI} identifier="generated-test" title="Generated test">
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
  <qti-test-part identifier="P1" navigation-mode="nonlinear" submission-mode="individual">
    <qti-assessment-section identifier="S1" title="Items" visible="true">{references}</qti-assessment-section>
  </qti-test-part>
  <qti-outcome-processing>
    <qti-set-outcome-value identifier="SCORE"><qti-sum><qti-test-variables variable-identifier="SCORE"/></qti-sum></qti-set-outcome-value>
  </qti-outcome-processing>
</qti-assessment-test>"#)
}

struct Steps(Vec<(&'static str, Duration)>);
impl Steps {
    fn time<T>(&mut self, name: &'static str, work: impl FnOnce() -> T) -> T {
        let begun = Instant::now();
        let done = work();
        let took = begun.elapsed();
        match self.0.iter_mut().find(|(known, _)| *known == name) {
            Some((_, sum)) => *sum += took,
            None => self.0.push((name, took)),
        }
        done
    }
}

fn main() {
    let items: usize = std::env::args().nth(1).map_or(100, |n| n.parse().unwrap());
    let rounds: u32 = std::env::args().nth(2).map_or(300, |n| n.parse().unwrap());
    let documents: BTreeMap<Identifier, AssessmentItem> = (1..=items)
        .map(|n| (format!("I{n}").parse().unwrap(), AssessmentItem::read(&item(n)).unwrap()))
        .collect();
    let content = TestContent::new(AssessmentTest::read(&test(items)).unwrap(), &BTreeMap::new(), documents).unwrap();
    let mut session = TestSession::new(&content, Timestamp::from_unix_milliseconds(1_790_000_000_000), 7_812_312_312_312_312_312);
    let mut at = 1_790_000_000_000_i64;
    let mut now = || { at += 30_000; Timestamp::from_unix_milliseconds(at) };
    session.begin(&content, now()).unwrap();
    for n in 1..=items {
        let key = ItemKey::from(format!("I{n}").parse::<Identifier>().unwrap());
        let given = BTreeMap::from([(
            Identifier::from_static("RESPONSE"),
            VariableValue::Single(Single::Identifier(Identifier::from_static(if n % 3 == 0 { "ChoiceB" } else { "ChoiceA" }))),
        )]);
        session.respond(&content, now(), &key, given).unwrap();
        if n < items {
            session.navigate(&content, now(), Move::Next).unwrap();
            session.begin(&content, now()).unwrap();
        }
    }
    let end = now();
    let saved = session.save();
    let test_text = saved.test.to_string();
    let texts: Vec<(usize, String, String, String)> = saved.items.iter()
        .map(|(index, item)| (*index, item.reference.to_string(), item.instance.to_string(), item.session.as_ref().unwrap().to_string()))
        .collect();
    println!("a session: {}", texts[50].3);
    println!("an instance: {}", texts[50].2);
    println!("the test's part ({} bytes): {:.600}", test_text.len(), test_text);
    println!("sessions: {} bytes", texts.iter().map(|(_, _, _, session)| session.len()).sum::<usize>());
    let mut steps = Steps(Vec::new());
    let mut ended = String::new();
    for _ in 0..rounds {
        let parsed = steps.time("parse the rows' JSON", || {
            texts.iter().map(|(index, reference, instance, session)| (*index, reference.parse::<Identifier>().unwrap(),
                serde_json::from_str::<Value>(instance).unwrap(), serde_json::from_str::<Value>(session).unwrap())).collect::<Vec<_>>()
        });
        let test: Value = serde_json::from_str(&test_text).unwrap();
        let saved = SavedTestSession { test, items: parsed.into_iter().map(|(index, reference, instance, session)|
            (index, SavedItem { reference, instance, session: Some(session) })).collect() };
        let mut session = steps.time("restore", || TestSession::restore(&content, &saved, Restored::All).unwrap());
        steps.time("save all, as before a change", || std::hint::black_box(session.save()));
        steps.time("terminate", || session.terminate(&content, end).unwrap());
        steps.time("read each item's session", || {
            for n in 1..=items {
                let key = ItemKey::from(format!("I{n}").parse::<Identifier>().unwrap());
                std::hint::black_box(session.item_session(&content, &key).unwrap().answered(content.item(&key.reference).unwrap()));
            }
        });
        let sessions = steps.time("save each item's session", || (0..items).map(|index| session.save_item_session(index).unwrap()).collect::<Vec<_>>());
        let written = steps.time("write the JSON", || sessions.iter().map(Value::to_string).collect::<Vec<_>>());
        ended = written[50].clone();
        steps.time("drop", || drop((saved, session, sessions, written)));
    }
    println!("ended: {ended}");
    let mut total = Duration::ZERO;
    for (name, took) in &steps.0 {
        total += *took;
        println!("{:>8.1} us  {name}", took.as_secs_f64() * 1e6 / f64::from(rounds));
    }
    println!("{:>8.1} us  in all", total.as_secs_f64() * 1e6 / f64::from(rounds));
}
