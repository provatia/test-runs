//! Scores beside a second computation of them: those
//! `second_engine/scores.json` holds, which another implementation of QTI 3
//! computed, and the totals of the programmes by the rules of their owners.

use std::collections::BTreeMap;

use provatia_qti::{BaseType, BaseValue, Identifier, Single, VariableValue};
use provatia_qti_runtime::ItemSession;
use serde::Deserialize;

use crate::support::{at, item_from, repository, variable};

#[derive(Deserialize)]
struct Computed {
    cases: Vec<Case>,
}

/// An item of one response: scored by a template of the standard, or by an
/// expression without a response, whose value is the score or which gives
/// 1 where it is true and 0 elsewhere.
#[derive(Deserialize)]
#[serde(untagged)]
enum Case {
    Template {
        template: String,
        cardinality: String,
        base_type: String,
        /// What the response declaration holds.
        declares: String,
        response: Vec<String>,
        score: Option<f64>,
    },
    Expression {
        expression: String,
        score: Option<f64>,
    },
    Condition {
        condition: String,
        score: Option<f64>,
    },
}

/// The `SCORE` of the item of a declaration, the interaction that gives
/// its variable, and `processing`, for `response`.
fn scored(
    ((declaration, interaction), processing): ((&str, &str), &str),
    response: BTreeMap<Identifier, VariableValue>,
) -> Option<f64> {
    let item = item_from(&format!(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="t" time-dependent="false">
             {declaration}
             <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
             <qti-item-body>{interaction}</qti-item-body>
             {processing}
           </qti-assessment-item>"#
    ));
    let mut session = ItemSession::new(&item, 1);
    session.begin(&item, at(0)).expect("the attempt begins");
    session
        .respond(&item, response)
        .expect("the response is recorded");
    session.submit(&item, at(1_000)).expect("the attempt ends");
    match variable(&session, "SCORE") {
        Some(VariableValue::Single(Single::Float(score))) => Some(score),
        _ => None,
    }
}

fn declaration(cardinality: &str, base_type: BaseType, declares: &str) -> String {
    format!(
        r#"<qti-response-declaration identifier="RESPONSE" cardinality="{cardinality}" base-type="{base_type}">{declares}</qti-response-declaration>"#
    )
}

/// The interaction that gives `RESPONSE` a value of `cardinality` and
/// `base_type`.
fn interaction(cardinality: &str, base_type: BaseType) -> String {
    let choices = ["A", "B", "C", "D"]
        .map(|choice| format!(r#"<qti-simple-choice identifier="{choice}">.</qti-simple-choice>"#))
        .concat();
    match (base_type, cardinality) {
        (BaseType::Point, _) => format!(
            r#"<qti-select-point-interaction response-identifier="RESPONSE" max-choices="{}"><object data="a.png" type="image/png" width="80" height="80">.</object></qti-select-point-interaction>"#,
            u8::from(cardinality == "single")
        ),
        (BaseType::String, _) => {
            r#"<p><qti-text-entry-interaction response-identifier="RESPONSE"/></p>"#.to_owned()
        }
        (_, "ordered") => format!(
            r#"<qti-order-interaction response-identifier="RESPONSE">{choices}</qti-order-interaction>"#
        ),
        _ => format!(
            r#"<qti-choice-interaction response-identifier="RESPONSE" max-choices="{}">{choices}</qti-choice-interaction>"#,
            u8::from(cardinality == "single")
        ),
    }
}

fn by_template(template: &str) -> String {
    format!(
        r#"<qti-response-processing template="https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/{template}.xml"/>"#
    )
}

fn setting_score(expression: &str) -> String {
    format!(r#"<qti-set-outcome-value identifier="SCORE">{expression}</qti-set-outcome-value>"#)
}

#[test]
fn a_second_engine_scores_the_same_items_alike() {
    let computed: Computed =
        serde_json::from_str(include_str!("second_engine/scores.json")).expect("the scores read");
    let mut different = Vec::new();
    for case in computed.cases {
        let processing =
            |actions: &str| format!("<qti-response-processing>{actions}</qti-response-processing>");
        let (ours, theirs, item) = match case {
            Case::Template {
                template,
                cardinality,
                base_type,
                declares,
                response,
                score,
            } => {
                let base_type = match base_type.as_str() {
                    "identifier" => BaseType::Identifier,
                    "point" => BaseType::Point,
                    _ => BaseType::String,
                };
                let mut values = response.iter().map(|text| {
                    Single::from(&BaseValue::parse(base_type, text).expect("the value reads"))
                });
                let value = match cardinality.as_str() {
                    "single" => values
                        .next()
                        .map_or(VariableValue::Null, VariableValue::Single),
                    "ordered" => VariableValue::Ordered(values.collect()),
                    _ => VariableValue::Multiple(values.collect()),
                };
                let given = BTreeMap::from([(Identifier::from_static("RESPONSE"), value)]);
                let declaration = declaration(&cardinality, base_type, &declares);
                let interaction = interaction(&cardinality, base_type);
                let item = (
                    (declaration.as_str(), interaction.as_str()),
                    by_template(&template),
                );
                let ours = scored((item.0, &item.1), given);
                (ours, score, format!("{template} {declares} {response:?}"))
            }
            Case::Expression { expression, score } => {
                let processing = processing(&setting_score(&expression));
                (
                    scored((("", "<p>.</p>"), &processing), BTreeMap::new()),
                    score,
                    expression,
                )
            }
            Case::Condition { condition, score } => {
                let give = |score: &str| {
                    setting_score(&format!(
                        r#"<qti-base-value base-type="float">{score}</qti-base-value>"#
                    ))
                };
                let processing = processing(&format!(
                    "<qti-response-condition><qti-response-if>{condition}{}</qti-response-if>
                     <qti-response-else>{}</qti-response-else></qti-response-condition>",
                    give("1"),
                    give("0")
                ));
                (
                    scored((("", "<p>.</p>"), &processing), BTreeMap::new()),
                    score,
                    condition,
                )
            }
        };
        let alike = match (ours, theirs) {
            (Some(ours), Some(theirs)) => (ours - theirs).abs() <= 1e-12 * theirs.abs().max(1.0),
            (ours, theirs) => ours.is_none() && theirs.is_none(),
        };
        if !alike {
            different.push(format!("{ours:?}, not {theirs:?}: {item}"));
        }
    }
    assert!(different.is_empty(), "{}", different.join("\n"));
}

/// The `SCORE` that the outcome processing of the test of `programme` gives
/// for `scaled`, the scaled score of each of its parts.
fn total(programme: &str, scaled: &[(&str, f64)]) -> f64 {
    let path = repository().join(format!("programmes/{programme}/package/test.xml"));
    let test = std::fs::read_to_string(path).expect("the test reads");
    let (_, rule) = test
        .split_once(r#"<qti-set-outcome-value identifier="SCORE">"#)
        .expect("the test sets its score");
    let (expression, _) = rule
        .split_once("</qti-set-outcome-value>")
        .expect("the rule ends");
    let expression = scaled
        .iter()
        .fold(expression.to_owned(), |text, (part, value)| {
            text.replace(
                &format!(r#"<qti-variable identifier="{part}_SCALED"/>"#),
                &format!(r#"<qti-base-value base-type="float">{value}</qti-base-value>"#),
            )
        });
    let processing = format!(
        "<qti-response-processing>{}</qti-response-processing>",
        setting_score(&expression)
    );
    scored((("", "<p>.</p>"), &processing), BTreeMap::new()).expect("the test has a score")
}

/// The bands are counted in halves and the sections of TOEFL ITP in points,
/// so that the expected total is a division of whole numbers, the half up.
/// `programmes/<programme>/format.json` cites the rule of each owner.
#[test]
fn the_total_of_each_programme_that_rounds_one_is_that_of_its_owner_for_every_sum() {
    for halves in 0..=54_u32 {
        let each = [
            halves.min(18),
            halves.saturating_sub(18).min(18),
            halves.saturating_sub(36),
        ];
        let [listening, reading, writing] = each.map(|band| f64::from(band) / 2.0);
        let parts = [
            ("LISTENING", listening),
            ("READING", reading),
            ("WRITING", writing),
        ];
        let expected = f64::from((2 * halves + 3) / 6) / 2.0;
        for programme in ["ielts-academic", "ielts-general-training"] {
            assert_eq!(total(programme, &parts), expected, "{programme}: {parts:?}");
        }
        // The paper of the form not taken gives band 0.
        let of_both_forms = [
            ("LISTENING", listening),
            ("READING_ACADEMIC", reading),
            ("READING_GENERAL", 0.0),
            ("WRITING_ACADEMIC", 0.0),
            ("WRITING_GENERAL", writing),
        ];
        assert_eq!(
            total("ielts-for-ukvi", &of_both_forms),
            expected,
            "{of_both_forms:?}"
        );
    }
    for halves in 8..=48_u32 {
        let over = halves - 8;
        let band = |part: u32| f64::from(2 + over.saturating_sub(part * 10).min(10)) / 2.0;
        let parts = [
            ("READING", band(0)),
            ("LISTENING", band(1)),
            ("WRITING", band(2)),
            ("SPEAKING", band(3)),
        ];
        let expected = f64::from((halves + 2) / 4) / 2.0;
        assert_eq!(total("toefl-ibt", &parts), expected, "toefl-ibt: {parts:?}");
    }
    for points in 93..=203_u32 {
        let over = points - 93;
        let part = |start: u32, most: u32| f64::from(31 + over.saturating_sub(start).min(most));
        let parts = [
            ("LISTENING", part(0, 37)),
            ("STRUCTURE", part(37, 37)),
            ("READING", part(74, 36)),
        ];
        let expected = f64::from((20 * points + 3) / 6);
        assert_eq!(total("toefl-itp", &parts), expected, "toefl-itp: {parts:?}");
    }
    let examples = [([5.0, 5.0, 5.0, 5.5], 5.0), ([5.0, 5.0, 5.5, 5.5], 5.5)];
    for ([reading, listening, writing, speaking], published) in examples {
        let parts = [
            ("READING", reading),
            ("LISTENING", listening),
            ("WRITING", writing),
            ("SPEAKING", speaking),
        ];
        assert_eq!(total("toefl-ibt", &parts), published, "an example of ETS");
    }
}
