//! The scores computed over an examination's candidates: the test outcomes
//! they are written to, and what an examination states of them.

use serde_json::{Value, json};

use crate::Result;
use crate::format_sheet::{CohortRule, FormatSheet, Placement, Section};

/// What ends the identifier of the test outcome a cohort score is written
/// to, after that of its section or score.
pub(crate) const COHORT: &str = "_COHORT";

/// The item outcomes whose default values are an item's discrimination and
/// difficulty, which an ability is estimated from.
pub(super) const DISCRIMINATION: &str = "IRT_A";
pub(super) const DIFFICULTY: &str = "IRT_B";

/// The greatest ability an estimate gives, as the least is its opposite: the
/// bounds of the platform's cohort score.
const MAX_ABILITY: f64 = 4.0;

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
    let sections: Vec<&Section> = sheet.sections().collect();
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

/// The difficulty of the item whose first question is the one at `index` of
/// its section: from -2 to 2, and round again with each fifth question. The
/// discrimination of each is 1.
#[expect(
    clippy::cast_precision_loss,
    reason = "an index below 5 is exact as a float"
)]
pub(super) fn difficulty(index: usize) -> f64 {
    (index % 5) as f64 - 2.0
}

/// Refuses a cohort score that can leave the scale its sheet states, since
/// the kernel takes no score that its outcome does not hold. A standardised
/// one leaves any.
pub(super) fn scale_refusal(sheet: &FormatSheet) -> Result<()> {
    let Some(cohort) = &sheet.cohort_score else {
        return Ok(());
    };
    let Some(scale) = &cohort.scale else {
        return Ok(());
    };
    let Placement {
        mean,
        standard_deviation,
    } = *cohort.placement;
    for unit in cohort_units(sheet)? {
        let mut difficulties = Vec::new();
        for section in sheet.sections() {
            if unit.estimated.contains(&section.identifier.as_str()) {
                difficulties.extend(section.items()?.iter().map(|item| difficulty(item.first)));
            }
        }
        // The least ability is the greatest of items as easy as these are
        // difficult, with its sign turned.
        let is_left = |distance: f64, sign: f64| {
            let end = distance / standard_deviation.get();
            unit.estimated.is_empty() || exceeds(end, difficulties.iter().map(|of| sign * of))
        };
        if is_left(scale.maximum - mean, 1.0) || is_left(mean - scale.minimum, -1.0) {
            return Err(format!(
                "{}{COHORT}: can leave its scale of {} to {}",
                unit.identifier, scale.minimum, scale.maximum
            )
            .into());
        }
    }
    Ok(())
}

/// Whether the ability of a candidate who answers every item of the
/// `difficulties` rightly lies above `end`: there the likelihood of the
/// answers still rises more steeply than the density of the prior falls
/// (`specs/platform/cohort-scoring` "Ability from a two-parameter logistic
/// model").
fn exceeds(end: f64, difficulties: impl Iterator<Item = f64>) -> bool {
    let rise: f64 = difficulties.map(|of| 1.0 / (1.0 + (end - of).exp())).sum();
    end < MAX_ABILITY && rise > end
}

/// The cohort scores an examination of the reference simulation of `sheet`
/// states, as `POST /v1/examinations` takes them, or none where the sheet
/// states none.
pub(crate) fn cohort_scores(sheet: &FormatSheet) -> Result<Option<String>> {
    let Some(cohort) = &sheet.cohort_score else {
        return Ok(None);
    };
    let mean = cohort.placement.mean;
    let standard_deviation = cohort.placement.standard_deviation.get();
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
                    CohortRule::Standardised => json!({
                        "method": "standardised", "source": identifier, "mean": mean,
                        "standard_deviation": standard_deviation, "target": target,
                    }),
                    CohortRule::Irt2pl => {
                        let mut score = json!({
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
    use crate::test_material::{changed, cited, files_error, sheet, written_file};

    /// What places each cohort score, reckoned by `method`.
    fn cohort_score(method: &str) -> Value {
        json!({
            "method": cited(json!({ "method": method })),
            "placement": cited(json!({ "mean": 500, "standardDeviation": 100 })),
        })
    }

    /// The cohort scores that the package of `format` states.
    fn stated(format: &Value) -> Value {
        let scores = cohort_scores(&sheet(format)).expect("the scores are written");
        serde_json::from_str(&scores.expect("the sheet states them")).expect("JSON")
    }

    #[test]
    fn a_cohort_score_is_written_to_an_outcome_of_each_section_scored_outside_the_kernel() {
        let format = changed(json!({ "/cohortScore": cohort_score("standardised") }));
        let test = written_file(&format, TEST);
        for section in ["listening1", "reading1"] {
            let declared = format!(
                r#"  <qti-outcome-declaration identifier="{section}_COHORT" cardinality="single" base-type="float" external-scored="externalMachine"/>"#
            );
            assert!(test.contains(&declared), "{test}");
        }
        assert_eq!(
            stated(&format)[0],
            json!({
                "method": "standardised", "source": "listening1", "mean": 500.0,
                "standard_deviation": 100.0, "target": "listening1_COHORT",
            })
        );
        let format = changed(json!({ "/cohortScore": cohort_score("irt_2pl") }));
        assert_eq!(
            stated(&format)[1],
            json!({
                "method": "irt_2pl", "items_of": "reading1",
                "discrimination": DISCRIMINATION, "difficulty": DIFFICULTY,
                "mean": 500.0, "standard_deviation": 100.0, "target": "reading1_COHORT",
            })
        );
        let item = written_file(&format, "items/reading1-02.xml");
        assert!(
            item.contains(r#"<qti-outcome-declaration identifier="IRT_B" cardinality="single" base-type="float"><qti-default-value><qti-value>-1</qti-value></qti-default-value></qti-outcome-declaration>"#),
            "{item}"
        );
    }

    #[test]
    fn a_scale_that_a_cohort_score_can_leave_is_refused_and_another_declared() {
        // programmes/coverage#Placement that leaves its scale
        let format = |method: &str, minimum: u32, maximum: u32| {
            changed(json!({
                "/cohortScore": cohort_score(method),
                "/cohortScore/scale": cited(json!({ "minimum": minimum, "maximum": maximum })),
            }))
        };
        // The 50 questions of a section, all answered rightly, give the
        // ability 3.3738, and none of them its opposite.
        assert!(written_file(&format("irt_2pl", 162, 838), TEST).contains(
            r#"identifier="reading1_COHORT" cardinality="single" base-type="float" external-scored="externalMachine" normal-minimum="162" normal-maximum="838"/>"#
        ));
        for (method, minimum, maximum) in [
            ("irt_2pl", 163, 838),
            ("irt_2pl", 162, 837),
            ("standardised", 0, 1000),
        ] {
            assert_eq!(
                files_error(&format(method, minimum, maximum)),
                format!("listening1_COHORT: can leave its scale of {minimum} to {maximum}")
            );
        }
    }

    #[test]
    fn the_ability_of_a_score_of_several_sections_is_estimated_from_the_whole_test() {
        let both = json!({
            "identifier": "BOTH", "sections": ["listening1", "reading1"], "maximum": 100,
        });
        let format = changed(json!({
            "/scores": cited(json!([both])),
            "/cohortScore": cohort_score("irt_2pl"),
        }));
        assert_eq!(
            stated(&format),
            json!([{
                "method": "irt_2pl", "discrimination": DISCRIMINATION,
                "difficulty": DIFFICULTY, "mean": 500.0, "standard_deviation": 100.0,
                "target": "BOTH_COHORT",
            }])
        );
        for item in ["items/listening1-01.xml", "items/reading1-01.xml"] {
            let written = written_file(&format, item);
            assert!(written.contains(r#"identifier="IRT_A""#), "{written}");
        }
    }
}
