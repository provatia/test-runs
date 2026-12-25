//! The format sheets the writer cannot write.

use std::collections::BTreeSet;

use super::cohort_scores::{COHORT, cohort_units};
use super::scores::SCALED;
use crate::Result;
use crate::format_sheet::{Conversion, FormatSheet, Scale, Section, TotalRule};

/// Refuses what the writer cannot write: a score of several sections that
/// names one that does not count, a maximum of a section that does not
/// count, a threshold or a decisive trait of a section without a maximum, a
/// conversion that [`conversion_refusal`] refuses, a mean of no scores named, a total of a
/// score the test does not declare, levels that [`levels_refusal`] refuses,
/// and a router whose sections have no score or that routes to a part that
/// does not follow it.
pub(super) fn refusal(sheet: &FormatSheet, sections: &[&Section]) -> Result<()> {
    if let Some((score, section)) = sheet.scores.iter().find_map(|score| {
        let unknown = score.sections.iter().find(|named| {
            !sections
                .iter()
                .any(|section| section.identifier == **named && section.counted())
        })?;
        Some((score, unknown))
    }) {
        return Err(format!(
            "score {}: no section {section} that counts",
            score.identifier
        )
        .into());
    }
    if let Some(section) = sections.iter().find(|section| {
        (section.maximum.is_some() && !section.counted())
            || (section.maximum.is_none()
                && (section.threshold.is_some() || section.scoring.has_decisive_trait()))
    }) {
        return Err(format!(
            "section {}: a maximum only for a section that counts, and a threshold or a decisive trait only with a maximum",
            section.identifier
        )
        .into());
    }
    for section in sections {
        if let Some(conversion) = &section.conversion {
            conversion_refusal(
                &section.identifier,
                section.maximum.is_some(),
                section.scale.as_ref(),
                conversion,
            )?;
        }
    }
    for score in &sheet.scores {
        if let Some(conversion) = &score.conversion {
            conversion_refusal(&score.identifier, true, score.scale.as_ref(), conversion)?;
        }
    }
    let total = sheet.total.as_ref();
    if total.is_some_and(|total| matches!(total.rule, TotalRule::Mean) && total.of.is_none()) {
        return Err("total: a mean only of the scores it names".into());
    }
    let combined = total.and_then(|total| total.of.as_ref());
    if let Some(unknown) = combined.into_iter().flatten().flatten().find(|named| {
        !sections
            .iter()
            .any(|section| section.identifier == **named && section.maximum.is_some())
            && !sheet.scores.iter().any(|score| score.identifier == **named)
    }) {
        return Err(format!("total: no section with a maximum, and no score, {unknown}").into());
    }
    let mut choices = BTreeSet::new();
    let mut forms = combined.into_iter().flatten();
    if !forms.all(|form| choices.insert(sheet.choices(form))) {
        return Err("total: two forms of the same chosen parts".into());
    }
    levels_refusal(sheet, sections)?;
    routing_refusal(sheet)
}

/// Refuses levels of a score the test does not declare, and levels whose
/// least scores do not fall.
fn levels_refusal(sheet: &FormatSheet, sections: &[&Section]) -> Result<()> {
    let mut declared = BTreeSet::from(["SCORE".to_owned()]);
    for section in sections {
        if section.maximum.is_some() {
            declared.insert(section.identifier.clone());
        }
        if section.conversion.is_some() {
            declared.insert(format!("{}{SCALED}", section.identifier));
        }
    }
    for score in &sheet.scores {
        declared.insert(score.identifier.clone());
        if score.conversion.is_some() {
            declared.insert(format!("{}{SCALED}", score.identifier));
        }
    }
    for unit in cohort_units(sheet)? {
        declared.insert(format!("{}{COHORT}", unit.identifier));
    }
    for levels in &sheet.levels {
        if let Some(unknown) = levels.of.iter().find(|score| !declared.contains(*score)) {
            return Err(format!("levels: {unknown} is no score the test declares").into());
        }
        if levels.table.windows(2).any(|rows| rows[0].0 <= rows[1].0) {
            return Err(format!(
                "levels of {}: their least scores fall from row to row",
                levels.of.join(", ")
            )
            .into());
        }
    }
    Ok(())
}

/// Refuses a router whose sections have no score, or that routes to a part
/// that does not follow it.
fn routing_refusal(sheet: &FormatSheet) -> Result<()> {
    for (place, router) in sheet.parts.iter().enumerate() {
        let Some(routing) = &router.routing else {
            continue;
        };
        if router
            .sections
            .iter()
            .any(|section| section.maximum.is_none())
        {
            return Err(format!(
                "part {}: routes by the scores of its sections, and one has no maximum",
                router.identifier
            )
            .into());
        }
        for named in [Some(&routing.upper), routing.lower.as_ref()]
            .into_iter()
            .flatten()
        {
            if !sheet.parts[place + 1..]
                .iter()
                .any(|later| &later.identifier == named)
            {
                return Err(format!(
                    "part {}: routes to {named}, which does not follow it",
                    router.identifier
                )
                .into());
            }
        }
    }
    Ok(())
}

/// Refuses the conversion of the score `identifier` where it has no
/// maximum or no scale, where its least points do not fall from row to row
/// to 0, or where it gives a score outside the scale, as a line does whose
/// step does not divide it.
fn conversion_refusal(
    identifier: &str,
    maximum: bool,
    scale: Option<&Scale>,
    conversion: &Conversion,
) -> Result<()> {
    let Some(scale) = scale.filter(|_| maximum) else {
        return Err(format!("{identifier}: a conversion only with a maximum and a scale").into());
    };
    let table = &conversion.table;
    let falling = table.windows(2).all(|rows| rows[0].0 > rows[1].0)
        && table.last().is_some_and(|(points, _)| *points == 0.0);
    let inside = table
        .iter()
        .all(|(_, score)| (scale.minimum..=scale.maximum).contains(score));
    if falling && inside {
        Ok(())
    } else {
        Err(format!(
            "{identifier}: a conversion's least points fall from row to row to 0, and its scores lie on the scale"
        )
        .into())
    }
}

#[cfg(test)]
mod tests {
    use crate::test_material::{files_error, programme};

    #[test]
    fn a_conversion_without_a_scale_or_with_a_table_that_does_not_fall_to_0_is_refused() {
        let refusal = "listening1: a conversion only with a maximum and a scale";
        let mut format = programme().format;
        let section = &mut format["parts"][0]["sections"][0];
        section["conversion"] = serde_json::json!({ "table": [[0, 31]], "demands": [] });
        assert_eq!(files_error(&format), refusal);
        let section = &mut format["parts"][0]["sections"][0];
        section["scale"] = serde_json::json!({ "minimum": 31, "maximum": 68, "demands": [] });
        for conversion in [
            serde_json::json!({ "table": [[10, 40], [20, 50], [0, 31]] }),
            serde_json::json!({ "table": [[20, 50], [10, 40]] }),
            serde_json::json!({ "table": [[20, 70], [0, 31]] }),
            serde_json::json!({ "roundTo": 2 }),
        ] {
            format["parts"][0]["sections"][0]["conversion"] = conversion;
            assert_eq!(
                files_error(&format),
                "listening1: a conversion's least points fall from row to row to 0, and its scores lie on the scale"
            );
        }
    }
}
