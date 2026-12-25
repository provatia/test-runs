//! Whether each maximum that a format sheet states is the most its questions
//! can give. The owner publishes both, so a number copied wrongly makes them
//! disagree.

use std::collections::BTreeMap;

use provatia_qti::decimal;

use crate::Result;
use crate::format_sheet::{FormatSheet, Scale, Total, TotalRule};

/// Each maximum of `sheet`, at `path`, that differs from what its questions
/// give: that of a section, and that of a score or a total of sections that
/// every candidate is given.
pub(crate) fn problems(path: &str, sheet: &FormatSheet) -> Result<Vec<String>> {
    let mut maxima = Vec::new();
    // The most points of what every candidate is given, and the most it adds
    // to a total that names it: on its scale, where it has one.
    let mut points = BTreeMap::new();
    let mut added = BTreeMap::new();
    let on = |scale: Option<&Scale>, points| scale.map_or(points, |scale| scale.maximum);
    for (place, part) in sheet.parts.iter().enumerate() {
        for (number, section) in part.sections.iter().enumerate() {
            let most = section.most()?;
            if let Some(stated) = &section.maximum {
                let at = format!("/parts/{place}/sections/{number}/maximum");
                maxima.push((at, stated.points, most));
            }
            if sheet.is_given_to_all(part) {
                points.insert(&section.identifier, most);
                added.insert(&section.identifier, on(section.scale.as_ref(), most));
            }
        }
    }
    for (place, score) in sheet.scores.iter().enumerate() {
        if let Some(most) = together(&score.sections, &points) {
            maxima.push((format!("/scores/{place}/maximum"), score.maximum, most));
            added.insert(&score.identifier, on(score.scale.as_ref(), most));
        }
    }
    if let Some(total) = &sheet.total {
        let sections = sheet.parts.iter().flat_map(|part| &part.sections);
        let counted = sections.filter(|section| section.counted());
        let most = match &total.of {
            Some(of) => together(of, &added)
                .map(|sum| by_its_rule(total, sum, of.len()))
                .transpose()?,
            None => together(counted.map(|section| &section.identifier), &points),
        };
        maxima.extend(most.map(|most| ("/total/maximum".to_owned(), total.maximum, most)));
    }
    let differing = maxima
        .into_iter()
        .filter(|(_, stated, most)| decimal::difference(*stated, *most) != 0.0);
    Ok(differing
        .map(|(at, stated, most)| {
            format!("{path}: {at}: is {stated}, and its questions give {most} at most")
        })
        .collect())
}

/// The sum of the maxima that `maxima` holds of `names`, or none where it
/// lacks one.
fn together<'a>(
    names: impl IntoIterator<Item = &'a String>,
    maxima: &BTreeMap<&String, f64>,
) -> Option<f64> {
    let each = names.into_iter().map(|name| maxima.get(name).copied());
    Some(decimal::sum(&each.collect::<Option<Vec<_>>>()?))
}

/// What `total` gives of `count` scores that come to `sum` together.
fn by_its_rule(total: &Total, sum: f64, count: usize) -> Result<f64> {
    let scores = match total.rule {
        TotalRule::Sum => 1.0,
        TotalRule::Mean => f64::from(u32::try_from(count)?),
    };
    let share = decimal::quotient(sum, scores);
    let multiplied = decimal::product(&[share, total.multiply.unwrap_or(1.0)]);
    let exact = decimal::quotient(multiplied, total.divide.unwrap_or(1.0));
    Ok(total.round_to.map_or(exact, |step| {
        decimal::product(&[decimal::quotient(exact, step).round(), step])
    }))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::test_material::programme;

    /// The problems of `format` at `format.json`.
    fn problems_of(format: &serde_json::Value) -> Vec<String> {
        let sheet = FormatSheet::new(format).expect("a format sheet");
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
        format["scores"] = json!([
            { "identifier": "BOTH", "sections": ["listening1", "reading1"], "maximum": 99, "scale": { "minimum": 0, "maximum": 6 } },
        ]);
        format["total"] = json!({
            "rule": "mean",
            "of": ["BOTH", "listening1"],
            "multiply": 10,
            "divide": 3,
            "roundTo": 1,
            "maximum": 93,
        });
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
        section["scale"] = json!({ "minimum": 0, "maximum": 9 });
        section["conversion"] = json!({ "table": [[50, 9], [0, 0]] });
        assert_eq!(problems_of(&format), Vec::<String>::new());
        format["total"]["of"] = json!(["listening1", "reading1"]);
        assert_eq!(
            problems_of(&format),
            ["format.json: /total/maximum: is 100, and its questions give 59 at most"]
        );
    }

    #[test]
    fn a_total_over_parts_that_not_every_candidate_is_given_is_not_judged() {
        let mut format = programme().format;
        format["total"]["maximum"] = json!(50);
        assert_eq!(problems_of(&format).len(), 1);
        let mut chosen = format.clone();
        chosen["parts"][1]["chosen"] = json!({});
        assert_eq!(problems_of(&chosen), Vec::<String>::new());
        format["parts"][0]["routing"] = json!({ "atLeast": 9, "upper": "reading" });
        assert_eq!(problems_of(&format), Vec::<String>::new());
    }
}
