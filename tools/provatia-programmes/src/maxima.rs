//! Whether each maximum that a format sheet states is the most its questions
//! can give. The owner publishes both, so a number copied wrongly makes them
//! disagree.

use std::collections::BTreeMap;

use provatia_qti::decimal;

use crate::Result;
use crate::cited::Cited;
use crate::format_sheet::{FormatSheet, Positive, Scale, Total, TotalRule};
use crate::templates::total_of_choices;

/// Each maximum of `sheet`, at `path`, that differs from what its questions
/// give: that of a section, that of a score for a candidate who chose all its
/// parts, and that of a total for each form of the test it is of.
pub(crate) fn problems(path: &str, sheet: &FormatSheet) -> Result<Vec<String>> {
    let mut maxima = Vec::new();
    // The most points of each section that right answers lead to.
    let mut points = BTreeMap::new();
    // What each of them and each score adds to a total that names it: the
    // maximum of its scale, where it has one.
    let mut added = BTreeMap::new();
    let on = |scale: Option<&Cited<Scale>>, points| scale.map_or(points, |scale| scale.maximum);
    for (place, part) in sheet.parts.iter().enumerate() {
        for (number, section) in part.sections.iter().enumerate() {
            let most = section.most()?;
            if let Some(stated) = &section.maximum {
                let at = format!("/parts/{place}/sections/{number}/maximum");
                maxima.push((at, stated.points, most));
            }
            if sheet.is_reached_by_right_answers(part) {
                points.insert(&section.identifier, most);
                added.insert(&section.identifier, on(section.scale.as_ref(), most));
            }
        }
    }
    for (place, score) in sheet.scores.iter().enumerate() {
        let most = together(&score.sections, &points);
        maxima.push((format!("/scores/{place}/maximum"), score.maximum, most));
        added.insert(&score.identifier, on(score.scale.as_ref(), most));
    }
    if let Some(total) = &sheet.total {
        let mut of_total = |most| maxima.push(("/total/maximum".to_owned(), total.maximum, most));
        if let Some(forms) = &total.of {
            for form in forms {
                of_total(by_its_rule(total, form.len(), together(form, &added))?);
            }
        } else if !total_of_choices(sheet) {
            // Of choices, the sheet does not say how many a candidate takes.
            let sections = sheet.parts.iter().flat_map(|part| &part.sections);
            let counted = sections.filter(|section| section.counted());
            of_total(together(
                counted.map(|section| &section.identifier),
                &points,
            ));
        }
    }
    // What two forms of a test both give is said once.
    maxima.dedup();
    let differing = maxima
        .into_iter()
        .filter(|(_, stated, most)| decimal::difference(*stated, *most) != 0.0);
    Ok(differing
        .map(|(at, stated, most)| {
            format!("{path}: {at}: is {stated}, and its questions give {most} at most")
        })
        .collect())
}

/// The sum of the maxima that `maxima` holds of `names`.
fn together<'a>(
    names: impl IntoIterator<Item = &'a String>,
    maxima: &BTreeMap<&String, f64>,
) -> f64 {
    let each = names.into_iter().filter_map(|name| maxima.get(name));
    decimal::sum(&each.copied().collect::<Vec<_>>())
}

/// What `total` gives of `count` scores that come to `sum` together.
fn by_its_rule(total: &Total, count: usize, sum: f64) -> Result<f64> {
    let scores = match total.rule {
        TotalRule::Sum => 1.0,
        TotalRule::Mean => f64::from(u32::try_from(count)?),
    };
    let share = decimal::quotient(sum, scores);
    let or_one = |factor: Option<Positive>| factor.map_or(1.0, Positive::get);
    let multiplied = decimal::product(&[share, or_one(total.multiply)]);
    let exact = decimal::quotient(multiplied, or_one(total.divide));
    Ok(total.round_to.map_or(exact, |step| {
        let steps = decimal::quotient(exact, step.get()).round();
        decimal::product(&[steps, step.get()])
    }))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::test_material::{cited, programme, sheet};

    /// The problems of `format` at `format.json`.
    fn problems_of(format: &serde_json::Value) -> Vec<String> {
        let sheet = sheet(format);
        problems("format.json", &sheet).expect("the maxima are read")
    }

    #[test]
    fn a_number_copied_wrongly_is_found_where_the_maximum_stands() {
        // programmes/coverage#Number of questions copied wrongly
        let format = programme().format;
        assert_eq!(problems_of(&format), Vec::<String>::new());
        for (value, wrong) in [
            ("/parts/0/sections/0/questions/count", json!(49)),
            ("/parts/0/sections/0/scoring/correct", json!(0.98)),
        ] {
            let mut format = format.clone();
            *format.pointer_mut(value).expect("the value") = wrong;
            assert_eq!(
                problems_of(&format),
                [
                    "format.json: /parts/0/sections/0/maximum: is 50, and its questions give 49 at most",
                    "format.json: /total/maximum: is 100, and its questions give 99 at most",
                ],
                "{value}"
            );
        }
    }

    #[test]
    fn a_score_and_a_total_give_what_their_rule_makes_of_the_sections() {
        // programmes/coverage#Total that its sections do not reach
        let mut format = programme().format;
        format["scores"] = cited(
            json!([{ "identifier": "BOTH", "sections": ["listening1", "reading1"], "maximum": 99, "scale": cited(json!({ "minimum": 0, "maximum": 6 })) }]),
        );
        format["total"] = cited(json!({
            "rule": "mean",
            "of": ["BOTH", "listening1"],
            "multiply": 10,
            "divide": 3,
            "roundTo": 1,
            "maximum": 93 }));
        // The mean of 6 and 50 is 28, and a third of 280 is 93.3.
        assert_eq!(
            problems_of(&format),
            ["format.json: /scores/0/maximum: is 99, and its questions give 100 at most"]
        );
        format["total"]["maximum"] = json!(94);
        assert_eq!(
            problems_of(&format)[1..],
            ["format.json: /total/maximum: is 94, and its questions give 93 at most"]
        );
    }

    #[test]
    fn a_total_that_names_no_score_adds_points_and_not_what_a_scale_makes_of_them() {
        let mut format = programme().format;
        let section = &mut format["parts"][0]["sections"][0];
        section["scale"] = cited(json!({ "minimum": 0, "maximum": 9 }));
        section["conversion"] = cited(json!({ "table": [[50, 9], [0, 0]] }));
        assert_eq!(problems_of(&format), Vec::<String>::new());
        format["total"]["of"] = json!(["listening1", "reading1"]);
        assert_eq!(
            problems_of(&format),
            ["format.json: /total/maximum: is 100, and its questions give 59 at most"]
        );
    }

    #[test]
    fn a_total_is_judged_in_each_form_and_the_sum_of_what_a_candidate_chooses_is_not() {
        let mut format = programme().format;
        format["parts"][1]["chosen"] = cited(json!({}));
        format["scores"] = cited(
            json!([{ "identifier": "BOTH", "sections": ["listening1", "reading1"], "maximum": 99 }]),
        );
        format["total"]["maximum"] = json!(49);
        let score = "format.json: /scores/0/maximum: is 99, and its questions give 100 at most";
        assert_eq!(problems_of(&format), [score]);
        for (of, most) in [
            (json!(["BOTH"]), 100),
            (json!([["listening1"], ["reading1"]]), 50),
        ] {
            format["total"]["of"] = of;
            let total = format!(
                "format.json: /total/maximum: is 49, and its questions give {most} at most"
            );
            assert_eq!(problems_of(&format), [score, &total]);
        }
    }

    #[test]
    fn a_part_that_right_answers_do_not_lead_to_gives_no_points() {
        // programmes/coverage#Score of a test that routes its candidates
        let mut format = programme().format;
        let part = |identifier: &str, questions: u32, routing| {
            let mut part = format["parts"][0].clone();
            part["identifier"] = json!(identifier);
            part["routing"] = routing;
            let section = &mut part["sections"][0];
            section["identifier"] = json!(identifier.to_uppercase());
            section["questions"]["count"] = json!(questions);
            section["maximum"]["points"] = json!(questions);
            part
        };
        let parts = [
            part(
                "first",
                20,
                cited(json!({ "atLeast": 12, "upper": "upper", "lower": "lower" })),
            ),
            part(
                "lower",
                15,
                cited(json!({ "atLeast": 18, "upper": "raised" })),
            ),
            part("raised", 5, json!(null)),
            part("upper", 15, json!(null)),
        ];
        format["parts"] = json!(parts);
        format["scores"] = cited(json!([{
            "identifier": "ALL",
            "sections": ["FIRST", "LOWER", "RAISED", "UPPER"],
            "maximum": 50 }]));
        assert_eq!(
            problems_of(&format),
            [
                "format.json: /scores/0/maximum: is 50, and its questions give 35 at most",
                "format.json: /total/maximum: is 100, and its questions give 35 at most",
            ]
        );
    }
}
