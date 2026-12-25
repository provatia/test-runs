//! The scores computed over an examination's candidates: the test outcomes
//! they are written to, and what an examination states of them.

use serde_json::Value;

use crate::Result;
use crate::format_sheet::{CohortRule, FormatSheet, Section};

/// What ends the identifier of the test outcome a cohort score is written
/// to, after that of its section or score.
pub(crate) const COHORT: &str = "_COHORT";

/// The item outcomes whose default values are an item's discrimination and
/// difficulty, which an ability is estimated from.
pub(super) const DISCRIMINATION: &str = "IRT_A";
pub(super) const DIFFICULTY: &str = "IRT_B";

/// A score or a section a cohort score of a format sheet is computed for.
pub(super) struct CohortUnit<'a> {
    /// The score or the section.
    pub(super) identifier: &'a str,
    /// The test part or section an ability is estimated from, the whole
    /// test where it is `None`.
    pub(super) items_of: Option<&'a str>,
    /// The sections whose items carry the parameters an ability is
    /// estimated from; none for a standardised score.
    pub(super) estimated: Vec<&'a str>,
}

/// The sections and scores a cohort score of `sheet` is computed for: each
/// score of several sections, and each section that counts with points of
/// its own outside them; none where the sheet states no cohort score. An
/// ability is estimated from the items the kernel scores: a section's
/// alone, or, for a score of several sections, those of the whole test,
/// which is then the one ability; a score a marker gives has none.
pub(super) fn cohort_units(sheet: &FormatSheet) -> Result<Vec<CohortUnit<'_>>> {
    let Some(cohort) = &sheet.cohort_score else {
        return Ok(Vec::new());
    };
    let estimated = cohort.method.method == CohortRule::Irt2pl;
    let sections: Vec<&Section> = sheet.parts.iter().flat_map(|part| &part.sections).collect();
    let marked = |identifier: &str| {
        sections
            .iter()
            .any(|section| section.identifier == identifier && section.scoring.is_marked())
    };
    let in_scores: Vec<&str> = sheet
        .scores
        .iter()
        .flat_map(|score| score.sections.iter().map(String::as_str))
        .collect();
    let mut units = Vec::new();
    for score in &sheet.scores {
        let summed: Vec<&str> = score.sections.iter().map(String::as_str).collect();
        if summed.iter().all(|section| marked(section)) {
            // A marker gives it, which the cohort does not change.
        } else if !estimated {
            units.push(CohortUnit {
                identifier: &score.identifier,
                items_of: None,
                estimated: Vec::new(),
            });
        } else if summed.iter().any(|section| marked(section)) {
            return Err(format!(
                "{}: an ability is estimated from the items the kernel scores, and none a marker does",
                score.identifier
            )
            .into());
        } else {
            units.push(CohortUnit {
                identifier: &score.identifier,
                items_of: None,
                estimated: summed,
            });
        }
    }
    for section in sections {
        let identifier = section.identifier.as_str();
        if section.counted() && section.maximum.is_some() && !in_scores.contains(&identifier) {
            units.push(CohortUnit {
                identifier,
                items_of: estimated.then_some(identifier),
                estimated: if estimated {
                    vec![identifier]
                } else {
                    Vec::new()
                },
            });
        }
    }
    if estimated && units.len() > 1 && units.iter().any(|unit| unit.items_of.is_none()) {
        return Err(format!(
            "{}: the ability of a score of several sections is estimated from the whole test, and is its only one",
            units
                .iter()
                .find(|unit| unit.items_of.is_none())
                .map_or("", |unit| unit.identifier)
        )
        .into());
    }
    Ok(units)
}

/// The cohort scores an examination of the reference simulation of `sheet`
/// states, as `POST /v1/examinations` takes them, or none where the sheet
/// states none.
pub(crate) fn cohort_scores(sheet: &FormatSheet) -> Result<Option<String>> {
    let Some(cohort) = &sheet.cohort_score else {
        return Ok(None);
    };
    let (Some(mean), Some(standard_deviation)) = (
        cohort.scale.mean.or(cohort.method.mean),
        cohort
            .scale
            .standard_deviation
            .or(cohort.method.standard_deviation),
    ) else {
        return Err("the cohort score states no mean and standard deviation".into());
    };
    let scores: Vec<Value> = cohort_units(sheet)?
        .into_iter()
        .map(
            |CohortUnit {
                 identifier,
                 items_of,
                 ..
             }| {
                let target = format!("{identifier}{COHORT}");
                match cohort.method.method {
                    CohortRule::Standardised => serde_json::json!({
                        "method": "standardised", "source": identifier, "mean": mean,
                        "standard_deviation": standard_deviation, "target": target,
                    }),
                    CohortRule::Irt2pl => {
                        let mut score = serde_json::json!({
                            "method": "irt_2pl", "discrimination": DISCRIMINATION,
                            "difficulty": DIFFICULTY, "mean": mean,
                            "standard_deviation": standard_deviation, "target": target,
                        });
                        if let Some(items_of) = items_of {
                            score["items_of"] = items_of.into();
                        }
                        score
                    }
                }
            },
        )
        .collect();
    Ok(Some(serde_json::to_string_pretty(&scores)? + "\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::package::TEST;
    use crate::test_material::{files_error, programme, written_file};

    #[test]
    fn a_cohort_score_is_written_to_an_outcome_of_each_section_scored_outside_the_kernel() {
        let mut format = programme().format;
        format["cohortScore"] = serde_json::json!({
            "scale": { "mean": 500, "standardDeviation": 100, "decimals": 2, "demands": [] },
            "method": { "method": "standardised", "demands": [] },
        });
        let sheet = FormatSheet::new(&format).expect("the sheet is read");
        let test = written_file(&format, TEST);
        for section in ["listening1", "reading1"] {
            assert!(
                test.contains(&format!(
                    r#"  <qti-outcome-declaration identifier="{section}_COHORT" cardinality="single" base-type="float" external-scored="externalMachine"/>"#
                )),
                "{test}"
            );
        }
        let scores: Value = serde_json::from_str(
            &cohort_scores(&sheet)
                .expect("the scores are written")
                .expect("the sheet states them"),
        )
        .expect("JSON");
        assert_eq!(
            scores[0],
            serde_json::json!({
                "method": "standardised", "source": "listening1", "mean": 500.0,
                "standard_deviation": 100.0, "target": "listening1_COHORT",
            })
        );

        format["cohortScore"]["method"] = serde_json::json!({
            "method": "irt_2pl", "demands": [],
        });
        let sheet = FormatSheet::new(&format).expect("the sheet is read");
        let scores: Value = serde_json::from_str(
            &cohort_scores(&sheet)
                .expect("the scores are written")
                .expect("the sheet states them"),
        )
        .expect("JSON");
        assert_eq!(scores[1]["items_of"], "reading1");
        assert_eq!(scores[1]["discrimination"], DISCRIMINATION);
        let item = written_file(&format, "items/reading1-02.xml");
        assert!(
            item.contains(r#"<qti-outcome-declaration identifier="IRT_B" cardinality="single" base-type="float"><qti-default-value><qti-value>-1</qti-value></qti-default-value></qti-outcome-declaration>"#),
            "{item}"
        );
    }

    #[test]
    fn the_ability_of_a_score_of_several_sections_is_estimated_from_the_whole_test() {
        let mut format = programme().format;
        format["scores"] = serde_json::json!([{
            "identifier": "BOTH",
            "title": "Both",
            "sections": ["listening1", "reading1"],
            "maximum": 100,
            "demands": [],
        }]);
        format["cohortScore"] = serde_json::json!({
            "scale": { "mean": 500, "standardDeviation": 100, "decimals": 2, "demands": [] },
            "method": { "method": "irt_2pl", "demands": [] },
        });
        let sheet = FormatSheet::new(&format).expect("the sheet is read");
        let scores: Value = serde_json::from_str(
            &cohort_scores(&sheet)
                .expect("the scores are written")
                .expect("the sheet states them"),
        )
        .expect("JSON");
        assert_eq!(
            scores,
            serde_json::json!([{
                "method": "irt_2pl", "discrimination": DISCRIMINATION,
                "difficulty": DIFFICULTY, "mean": 500.0, "standard_deviation": 100.0,
                "target": "BOTH_COHORT",
            }])
        );
        for item in ["items/listening1-01.xml", "items/reading1-01.xml"] {
            assert!(
                written_file(&format, item).contains(r#"identifier="IRT_A""#),
                "{item} carries its parameters"
            );
        }

        let mut again = format["scores"][0].clone();
        again["identifier"] = serde_json::json!("AGAIN");
        format["scores"]
            .as_array_mut()
            .expect("the scores")
            .push(again);
        assert_eq!(
            files_error(&format),
            "BOTH: the ability of a score of several sections is estimated from the whole test, and is its only one"
        );
    }
}
