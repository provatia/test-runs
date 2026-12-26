//! What the settings of an examination and of its entries name in its test:
//! the timed units an entry gives additional seconds, the context variables
//! whose values the examination or an entry states, the test parts that are
//! scheduled, and the test outcomes that rank. They are checked against the
//! test version's description when staff save them and when the examination is
//! published, as the kernel checks the first three when an attempt starts
//! (`specs/kernel/accommodations` "Additional time for each timed unit",
//! `specs/kernel/attempts` "Context for the attempt"), so that a candidate's
//! start never meets them (`specs/platform/entries` "Additional time of an
//! entry" and `specs/platform/attempt-settings` "Context the kernel refuses").

use std::collections::{BTreeMap, BTreeSet};

use provatia_api::{InvalidField, RequestError, json_pointer};
use provatia_kernel_client::{ContentDescription, ContextVariableDescription, QtiIdentifier};
use provatia_qti::binding;
use serde::Serialize;

use super::context::ContextValues;
use super::offered_test::read_description;
use super::{ExaminationSettings, part_schedule, rank};
use crate::api::problem::ApiError;
use crate::content::outlines;
use crate::id::OrganizationId;
use crate::state::ApiState;

/// The context variable whose value the kernel sets itself.
pub(crate) const QTI_CONTEXT: &str = "QTI_CONTEXT";

/// Refuses `settings`, of an examination of `organization`, while they name
/// what its test does not hold, as [`unfit`] says.
///
/// # Errors
///
/// Refuses each fault with `invalid_request`; answers as [`read_description`].
pub(crate) async fn check(
    state: &ApiState,
    organization: OrganizationId,
    settings: &ExaminationSettings,
) -> Result<(), ApiError> {
    if settings.context_values.is_empty()
        && settings.part_schedule.is_empty()
        && settings.rank.is_none()
    {
        return Ok(());
    }
    let described = read_description(state, organization, settings).await?;
    let faults = unfit(&described, settings);
    if faults.is_empty() {
        Ok(())
    } else {
        Err(RequestError::Invalid(faults).into())
    }
}

/// The faults of the context values, the schedule of test parts, and the rank
/// of `settings` that name what the test `described` does not hold.
pub(crate) fn unfit(
    described: &ContentDescription,
    settings: &ExaminationSettings,
) -> Vec<InvalidField> {
    let mut faults = undeclared(described, &settings.context_values, &[]);
    faults.extend(part_schedule::unscheduled(
        described,
        &settings.part_schedule,
    ));
    faults.extend(
        settings
            .rank
            .iter()
            .flat_map(|rank| rank::unranked(described, rank)),
    );
    faults
}

/// The fault of each unit of `seconds` whose time the test `described` does
/// not limit, named as `/additional_seconds/P3` below the members `at`: a unit
/// it does not hold, and the test, a test part, or a section without a time
/// limit. An item reference it holds is no fault, since the description gives
/// no time limit of one.
pub(crate) fn untimed(
    described: &ContentDescription,
    seconds: &BTreeMap<String, u32>,
    at: &[&str],
) -> Vec<InvalidField> {
    let parts = described.structure.iter().flat_map(|test| &test.parts);
    let references = parts
        .flat_map(|part| &part.sections)
        .flat_map(|section| &section.item_references);
    let units = outlines::timed_units(described);
    let timed: BTreeSet<&str> = units
        .iter()
        .map(|unit| unit.identifier.as_str())
        .chain(references.map(QtiIdentifier::as_str))
        .collect();
    seconds
        .keys()
        .filter(|unit| !timed.contains(unit.as_str()))
        .map(|unit| {
            InvalidField::new(
                json_pointer(&[at, &["additional_seconds", unit]].concat()),
                "is neither the test, a test part, or a section of it that has a time limit, nor an \
                 item reference it holds",
            )
        })
        .collect()
}

/// The fault of each of `values` that the test `described` does not take,
/// named as `/context_values/COHORT` below the members `at`: a value of
/// `QTI_CONTEXT`, which the kernel sets; of a variable neither the test nor
/// an item of it declares; that is not the binding of a value of each
/// declaration of its variable; or that names a part the test lacks.
pub(crate) fn undeclared(
    described: &ContentDescription,
    values: &ContextValues,
    at: &[&str],
) -> Vec<InvalidField> {
    values
        .by_variable()
        .into_iter()
        .filter_map(|(variable, value)| {
            let field = json_pointer(&[at, &["context_values", variable]].concat());
            let declared: Vec<&ContextVariableDescription> = described
                .context_variables
                .iter()
                .filter(|declared| declared.identifier.as_str() == variable)
                .collect();
            let detail = if variable == QTI_CONTEXT {
                "is set by the kernel, from the test, the candidate, and the entry's room"
                    .to_owned()
            } else if declared.is_empty() {
                "neither the test nor an item of it declares this context variable".to_owned()
            } else {
                fault(&value.0, &declared).or_else(|| misnamed(described, variable, &value.0))?
            };
            Some(InvalidField::new(field, detail))
        })
        .collect()
}

/// Why `value` is not the binding of a value of each of `declared`, the
/// declarations of one variable, read as the kernel reads it: against the
/// first, and then checked against every other; `None` when it is.
fn fault(value: &serde_json::Value, declared: &[&ContextVariableDescription]) -> Option<String> {
    let types: Vec<_> = declared
        .iter()
        .filter_map(|declared| typed(declared))
        .collect();
    let (cardinality, base_type) = *types.first()?;
    let read = match binding::from_json(value, cardinality, base_type) {
        Ok(read) => read.normalized(),
        Err(error) => return Some(error.to_string()),
    };
    let fits = types
        .iter()
        .all(|(cardinality, base_type)| read.fits(*cardinality, *base_type));
    (!fits).then(|| {
        "is not a value of the cardinality and base type of each declaration of the variable"
            .to_owned()
    })
}

/// Which names `value`, of the context variable `variable`, holds that are none
/// of the test parts the variable chooses in the test `described`; `None` when
/// it holds none, or when the variable chooses no part. The kernel takes such a
/// name, for which it presents nothing.
fn misnamed(
    described: &ContentDescription,
    variable: &str,
    value: &serde_json::Value,
) -> Option<String> {
    let parts: Vec<&str> = described
        .structure
        .iter()
        .flat_map(|test| &test.parts)
        .filter(|part| (part.chosen_by.as_ref()).is_some_and(|by| by.as_str() == variable))
        .map(|part| part.identifier.as_str())
        .collect();
    let names = value["list"]["identifier"].as_array()?;
    let misnamed: Vec<&str> = names
        .iter()
        .filter_map(serde_json::Value::as_str)
        .filter(|name| !parts.contains(name))
        .collect();
    (!parts.is_empty() && !misnamed.is_empty()).then(|| {
        format!(
            "names {}, and takes the identifiers of these test parts alone: {}",
            misnamed.join(", "),
            parts.join(", ")
        )
    })
}

/// The cardinality and base type of `declared`, as `provatia_qti` names
/// them, from the QTI tokens the kernel's client reads.
fn typed(
    declared: &ContextVariableDescription,
) -> Option<(provatia_qti::Cardinality, Option<provatia_qti::BaseType>)> {
    let cardinality = provatia_qti::Cardinality::from_token(&token(declared.cardinality)?)?;
    let base_type = match declared.base_type {
        Some(base_type) => Some(provatia_qti::BaseType::from_token(&token(base_type)?)?),
        None => None,
    };
    Some((cardinality, base_type))
}

/// The QTI token of `value`, a cardinality or a base type as the kernel's
/// client reads it.
fn token(value: impl Serialize) -> Option<String> {
    match serde_json::to_value(value) {
        Ok(serde_json::Value::String(token)) => Some(token),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Map, Value, json};

    use super::*;

    /// The description of a test `planets` of 3,600 seconds and the part `P1`,
    /// whose section `S1` holds `I1`, declaring `variables`.
    fn planets(variables: &Value) -> ContentDescription {
        serde_json::from_value(json!({
            "title": "Planets",
            "qti_identifier": "planets",
            "root": "rot_01m92px12qfcma3avvey6jgs5a",
            "path": "test.xml",
            "outcomes": [],
            "interactions": [],
            "context_variables": variables,
            "adaptive_sections": [],
            "features": [],
            "items": [], "vendor_extensions": [], "plays_sound": false,
            "structure": {
                "time_limits": { "maximum_seconds": 3_600.0 },
                "shows_solutions": false,
                "parts": [{
                    "identifier": "P1",
                    "navigation_mode": "nonlinear",
                    "submission_mode": "individual",
                    "time_limits": {},
                    "sections": [{
                        "depth": 0,
                        "identifier": "S1",
                        "title": "Planets",
                        "time_limits": {},
                        "item_references": ["I1"],
                    }],
                }],
            },
        }))
        .expect("a description")
    }

    /// The fields at fault of the values `values` of a test that declares
    /// `variables`.
    fn faults(variables: &Value, values: &Value) -> Vec<String> {
        let values = ContextValues::read(values.as_object().expect("an object").clone())
            .expect("values of the binding");
        undeclared(&planets(variables), &values, &[])
            .into_iter()
            .map(|fault| fault.field)
            .collect()
    }

    /// platform/entries#Section without a time limit
    #[test]
    fn a_unit_whose_time_the_test_does_not_limit_takes_no_additional_seconds() {
        let seconds = ["planets", "P1", "S1", "I1", "P3"]
            .into_iter()
            .map(|unit| (unit.to_owned(), 60))
            .collect();
        let faults = untimed(&planets(&json!([])), &seconds, &["entries", "ent_1"]);
        let fields: Vec<&str> = faults.iter().map(|fault| fault.field.as_str()).collect();
        assert_eq!(
            fields,
            ["P1", "P3", "S1"].map(|unit| format!("/entries/ent_1/additional_seconds/{unit}"))
        );
    }

    /// platform/attempt-settings#Subject misspelt
    /// platform/attempt-settings#Variable that chooses no part
    #[test]
    fn a_value_names_only_the_parts_that_its_variable_chooses() {
        let mut test = planets(&json!([
            { "identifier": "SUBJECTS", "cardinality": "multiple", "base_type": "identifier" },
            { "identifier": "INTERESTS", "cardinality": "multiple", "base_type": "identifier" },
        ]));
        let parts = &mut test.structure.as_mut().expect("the structure").parts;
        parts[0].chosen_by = Some("SUBJECTS".to_owned().into());
        let faults = |variable: &str, value: Value| -> Vec<(String, String)> {
            let values = Map::from_iter([(variable.to_owned(), value)]);
            let values = ContextValues::read(values).expect("values of the binding");
            let faults = undeclared(&test, &values, &[]).into_iter();
            faults.map(|fault| (fault.field, fault.detail)).collect()
        };
        let named = |names: &[&str]| json!({ "list": { "identifier": names } });

        let misspelt = faults("SUBJECTS", named(&["P1", "biologi"]));
        assert_eq!(
            misspelt,
            [(
                "/context_values/SUBJECTS".to_owned(),
                "names biologi, and takes the identifiers of these test parts alone: P1".to_owned()
            )]
        );
        for taken in [named(&["P1"]), named(&[]), json!({ "list": null })] {
            assert_eq!(faults("SUBJECTS", taken), []);
        }
        assert_eq!(faults("INTERESTS", named(&["biologi"])), []);
    }

    #[test]
    fn a_value_must_be_of_each_declaration_of_its_variable() {
        let string = json!({ "base": { "string": "B2" } });
        let cohort =
            json!([{ "identifier": "COHORT", "cardinality": "single", "base_type": "string" }]);
        assert_eq!(
            faults(&cohort, &json!({ "COHORT": string })),
            [] as [&str; 0]
        );
        assert_eq!(
            faults(
                &cohort,
                &json!({
                    "COHRT": string,
                    "QTI_CONTEXT": string,
                    "COHORT": { "base": { "integer": 2 } },
                })
            ),
            [
                "/context_values/COHORT",
                "/context_values/COHRT",
                "/context_values/QTI_CONTEXT"
            ]
        );
        let twice = json!([
            { "identifier": "COHORT", "cardinality": "single", "base_type": "string" },
            { "identifier": "COHORT", "cardinality": "multiple", "base_type": "string" },
        ]);
        assert_eq!(
            faults(&twice, &json!({ "COHORT": string })),
            ["/context_values/COHORT"]
        );
        let subjects = json!([{ "identifier": "SUBJECTS", "cardinality": "multiple", "base_type": "identifier" }]);
        assert_eq!(
            faults(
                &subjects,
                &json!({ "SUBJECTS": { "list": { "identifier": ["physics", "1 biology"] } } })
            ),
            ["/context_values/SUBJECTS"],
            "an identifier of the binding is checked as the kernel checks it"
        );
    }
}
