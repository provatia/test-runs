//! What a test needs of each candidate beside their answers, by the names it
//! gives (`specs/platform/access` "What a test needs of each candidate"): the
//! scores that come from elsewhere, as that of an earlier stage, and which of
//! its chosen parts they take.

use provatia_api::{InvalidField, json_pointer};
use provatia_authoring::CohortScore;
use provatia_kernel_client::{ContentDescription, ExternalScored, OutcomeDescription, QtiValue};
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use utoipa::ToSchema;

use super::entries::GivenScores;
use super::{Examination, entries};
use crate::content::outcome_labels::label_of;
use crate::marking::outcome_values::{least, number, outcome_value};
use crate::results::is_target;
use crate::results::outcomes::NumberType;

/// What a test needs of each candidate beside their answers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub(crate) struct CandidateNeeds {
    /// The scores that come from elsewhere, in the order the test declares
    /// them: each test outcome declared `externalMachine`, a single number,
    /// that no cohort score targets, in a test without adaptive sections.
    pub(crate) scores: Vec<NeededScore>,
    /// The test parts of which a candidate takes those they chose, in order.
    pub(crate) parts: Vec<ChosenPart>,
    /// Whether the test has no part but these, so that a candidate who chose
    /// none may have nothing to start; absent without such parts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    every_part_chosen: Option<bool>,
    /// How many entries of the examination take how many of the parts, the
    /// most parts first; absent of a test alone, and without such parts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    parts_taken: Option<Vec<PartsTaken>>,
}

/// A score that comes from elsewhere.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub(crate) struct NeededScore {
    /// The test outcome's identifier, such as `SKD`.
    pub(crate) identifier: String,
    /// What the test says it means, its `interpretation`, when it does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    label: Option<String>,
    /// The numbers it takes.
    number_type: NumberType,
    /// The least value it takes: the one declared, or 0 where only a
    /// greatest is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    minimum: Option<f64>,
    /// The greatest value it takes, when declared.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    maximum: Option<f64>,
    /// How many entries of the examination that are not withdrawn hold none;
    /// absent of a test alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false, minimum = 0)]
    missing: Option<i64>,
}

/// How many entries take a number of the chosen parts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub(crate) struct PartsTaken {
    /// The number of chosen parts, 0 for a candidate without a choice.
    #[schema(minimum = 0)]
    parts: i64,
    /// The entries, not withdrawn, that take so many.
    #[schema(minimum = 1)]
    entries: i64,
}

/// A test part that is presented to whoever chose it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub(crate) struct ChosenPart {
    /// Its QTI identifier, which the value of the variable holds.
    identifier: String,
    /// Its title, when it declares one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    title: Option<String>,
    /// The context variable, a list of identifiers, whose value names the
    /// parts chosen, such as `CHOSEN_PARTS`.
    variable: String,
}

impl CandidateNeeds {
    /// What the test `described` needs, some of whose outcomes `scores`, the
    /// cohort scores of an examination or a template, target.
    pub(crate) fn of(described: &ContentDescription, scores: &[CohortScore]) -> Self {
        let parts: Vec<_> = (described.structure.iter())
            .flat_map(|test| &test.parts)
            .collect();
        let chosen: Vec<ChosenPart> = parts
            .iter()
            .filter_map(|part| {
                Some(ChosenPart {
                    identifier: part.identifier.as_str().to_owned(),
                    title: part.title.clone(),
                    variable: part.chosen_by.as_ref()?.as_str().to_owned(),
                })
            })
            .collect();
        Self {
            scores: described
                .outcomes
                .iter()
                .filter(|outcome| is_needed(described, outcome, scores))
                .filter_map(|outcome| {
                    Some(NeededScore {
                        identifier: outcome.identifier.as_str().to_owned(),
                        label: label_of(outcome),
                        number_type: NumberType::of(outcome)?,
                        minimum: least(outcome),
                        maximum: outcome.maximum,
                        missing: None,
                    })
                })
                .collect(),
            every_part_chosen: (!chosen.is_empty()).then_some(chosen.len() == parts.len()),
            parts: chosen,
            parts_taken: None,
        }
    }

    /// What the test `described` needs in `examination`, of the organisation
    /// `transaction` acts for, with who has it.
    pub(crate) async fn in_examination(
        transaction: &mut PgConnection,
        examination: &Examination,
        described: &ContentDescription,
    ) -> Result<Self, sqlx::Error> {
        let mut needs = Self::of(described, &examination.settings.cohort_scores);
        let outcomes: Vec<&str> = (needs.scores.iter())
            .map(|score| score.identifier.as_str())
            .collect();
        if !outcomes.is_empty() {
            let counts = entries::count_without(transaction, examination.id, &outcomes).await?;
            for (score, missing) in needs.scores.iter_mut().zip(counts) {
                score.missing = Some(missing);
            }
        }
        if !needs.parts.is_empty() {
            let parts: Vec<_> = (needs.parts.iter())
                .map(|part| (part.variable.as_str(), part.identifier.as_str()))
                .collect();
            let values = &examination.settings.context_values;
            let taken =
                entries::count_by_parts(transaction, examination.id, values, &parts).await?;
            needs.parts_taken = Some(
                taken
                    .into_iter()
                    .map(|(parts, entries)| PartsTaken { parts, entries })
                    .collect(),
            );
        }
        Ok(needs)
    }

    /// Takes out the scores that `scores` target.
    pub(crate) fn remove_targets(&mut self, scores: &[CohortScore]) {
        self.scores
            .retain(|needed| !is_target(&needed.identifier, scores));
    }
}

/// Whether `outcome`, of the test `described` describes, is a score that
/// comes from elsewhere: a single number declared `externalMachine` that none
/// of `scores` targets and no CAT engine can set, since the test has no
/// adaptive section.
pub(crate) fn is_needed(
    described: &ContentDescription,
    outcome: &OutcomeDescription,
    scores: &[CohortScore],
) -> bool {
    outcome.external_scored == Some(ExternalScored::ExternalMachine)
        && described.adaptive_sections.is_empty()
        && NumberType::of(outcome).is_some()
        && !is_target(outcome.identifier.as_str(), scores)
}

/// The fault of each of `given`, the scores an entry holds, that the test
/// `described` does not need, or not of that value, in an examination that
/// states `scores`, named as `/outcomes/SKD` below the members `at`.
pub(crate) fn unneeded(
    described: &ContentDescription,
    given: &GivenScores,
    scores: &[CohortScore],
    at: &[&str],
) -> Vec<InvalidField> {
    given
        .iter()
        .filter_map(|(identifier, given)| {
            let given = number(&given.value);
            let detail = needed_value(described, identifier, &given, scores).err()?;
            let field = json_pointer(&[at, &["outcomes", identifier]].concat());
            Some(InvalidField::new(field, detail))
        })
        .collect()
}

/// `given` as a value of the score `identifier` that the test `described`
/// needs in an examination that states `scores`, or why it is none.
pub(crate) fn needed_value(
    described: &ContentDescription,
    identifier: &str,
    given: &serde_json::Value,
    scores: &[CohortScore],
) -> Result<QtiValue, String> {
    let needed = described
        .outcome(identifier)
        .filter(|outcome| is_needed(described, outcome, scores))
        .ok_or_else(|| "is no score that the test needs from elsewhere".to_owned())?;
    value_of(needed, least(needed), given)
}

/// `given` as a value of `outcome`, a single number: a number it takes, of
/// which `minimum` is the least, or NULL.
pub(crate) fn value_of(
    outcome: &OutcomeDescription,
    minimum: Option<f64>,
    given: &serde_json::Value,
) -> Result<QtiValue, String> {
    if given.is_null() {
        Ok(QtiValue(serde_json::json!({ "base": null })))
    } else {
        outcome_value(outcome, minimum, given)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// platform/access#Score of an earlier stage, and a part that some take
    #[test]
    fn a_test_needs_the_scores_from_elsewhere_and_the_choice_among_its_parts() {
        let part = |identifier: &str, title: &str| {
            json!({
                "identifier": identifier, "title": title, "navigation_mode": "nonlinear",
                "submission_mode": "individual", "time_limits": {}, "sections": [],
            })
        };
        let mut chosen = part("PSI", "Psikotes tambahan");
        chosen["chosen_by"] = json!("CHOSEN_PARTS");
        let described = |parts: &[&serde_json::Value],
                         adaptive_sections: serde_json::Value|
         -> ContentDescription {
            serde_json::from_value(json!({
                "title": "SKB CPNS", "qti_identifier": "skb", "root": "rot_1", "path": "test.xml",
                "outcomes": [
                    { "identifier": "SCORE", "cardinality": "single", "base_type": "float" },
                    { "identifier": "SKD", "interpretation": "Nilai SKD", "cardinality": "single",
                      "base_type": "float", "external_scored": "externalMachine",
                      "minimum": 0.0, "maximum": 550.0 },
                    { "identifier": "BANDS", "cardinality": "ordered", "base_type": "float",
                      "external_scored": "externalMachine" },
                    { "identifier": "INTERVIEW", "cardinality": "single", "base_type": "float",
                      "external_scored": "human" },
                ],
                "structure": { "time_limits": {}, "shows_solutions": false, "parts": parts },
                "interactions": [], "context_variables": [], "adaptive_sections": adaptive_sections,
                "features": [], "items": [], "vendor_extensions": [],
                "plays_sound": false,
            }))
            .expect("a description")
        };

        let needs = |parts: &[&serde_json::Value], adaptive_sections| {
            serde_json::to_value(CandidateNeeds::of(
                &described(parts, adaptive_sections),
                &[],
            ))
            .expect("the needs are written")
        };
        let everyones = part("SKB", "Bidang");

        assert_eq!(
            needs(&[&everyones, &chosen], json!([])),
            json!({
                "scores": [{ "identifier": "SKD", "label": "Nilai SKD", "number_type": "float",
                             "minimum": 0.0, "maximum": 550.0 }],
                "parts": [{ "identifier": "PSI", "title": "Psikotes tambahan",
                            "variable": "CHOSEN_PARTS" }],
                "every_part_chosen": false,
            })
        );
        // The engine of an adaptive section can set the score.
        let adaptive = json!([{ "identifier": "S1", "parameters": [] }]);
        let chosen_alone = needs(&[&chosen], adaptive);
        assert_eq!(chosen_alone["scores"], json!([]));
        assert_eq!(chosen_alone["every_part_chosen"], true);
        assert_eq!(
            needs(&[&everyones], json!([])).get("every_part_chosen"),
            None
        );
    }

    /// platform/entries#Score below 0
    #[test]
    fn a_score_from_elsewhere_begins_at_0_where_a_greatest_value_alone_is_declared() {
        let refusals = |minimum: Option<f64>, maximum: Option<f64>| {
            let described: ContentDescription = serde_json::from_value(json!({
                "title": "SKB CPNS", "qti_identifier": "skb", "root": "rot_1", "path": "test.xml",
                "outcomes": [{
                    "identifier": "SKD", "cardinality": "single", "base_type": "float",
                    "external_scored": "externalMachine", "minimum": minimum, "maximum": maximum,
                }],
                "interactions": [], "context_variables": [], "adaptive_sections": [],
                "features": [], "items": [], "vendor_extensions": [],
                "plays_sound": false,
            }))
            .expect("a description");
            [-5, 0, 550, 4_400]
                .map(|given| needed_value(&described, "SKD", &json!(given), &[]).err())
        };
        let refused = |least: &str| Some(format!("must be from {least} to 550"));

        assert_eq!(
            refusals(None, Some(550.0)),
            [refused("0"), None, None, refused("0")]
        );
        assert_eq!(
            refusals(Some(-10.0), Some(550.0)),
            [None, None, None, refused("-10")]
        );
        assert_eq!(refusals(None, None), [None, None, None, None]);
    }
}
