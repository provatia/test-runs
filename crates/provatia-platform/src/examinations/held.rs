//! What the settings of an examination and of its entries name in its test:
//! the timed units an entry gives additional seconds, and the context
//! variables whose values the examination or an entry states. They are checked
//! against the test version's description when staff save them and when the
//! examination is published, as the kernel checks them when an attempt starts
//! (`specs/kernel/accommodations` "Additional time for each timed unit",
//! `specs/kernel/attempts` "Context for the attempt"), so that a candidate's
//! start never meets them (`specs/platform/entries` "Additional time of an
//! entry" and `specs/platform/attempt-settings` "Context the kernel refuses").

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use provatia_api::{InvalidField, RequestError, json_pointer};
use provatia_kernel_client::{
    ContentDescription, ContextVariableDescription, QtiIdentifier, TestId,
};
use provatia_qti::binding;
use serde::Serialize;

use super::context::ContextValues;
use crate::api::kernel;
use crate::api::problem::ApiError;
use crate::content::outlines;
use crate::id::OrganizationId;
use crate::state::ApiState;

/// The context variable whose value the kernel sets itself.
pub(crate) const QTI_CONTEXT: &str = "QTI_CONTEXT";

/// The description of the version `version` of `test`, of the tenant of
/// `organization`, which the instance asks of the kernel once and keeps;
/// one kept is read without the credential.
///
/// # Errors
///
/// Answers as [`kernel::failure`] when the kernel does not describe it.
pub(crate) async fn described(
    state: &ApiState,
    organization: OrganizationId,
    (test, version): (&TestId, u32),
) -> Result<Arc<ContentDescription>, ApiError> {
    let kept = state
        .descriptions
        .kept_of_test(organization, (test, version));
    if let Some(kept) = kept {
        return Ok(kept);
    }
    let client = kernel::client(state, organization).await?;
    state
        .descriptions
        .of_test(&client, organization, (test, version))
        .await
        .map_err(|error| kernel::failure(&error))
}

/// Refuses `values`, an examination's context values, when the version
/// `version` of `test` does not declare them, naming each as
/// `/context_values/COHORT`.
///
/// # Errors
///
/// Refuses each fault with `invalid_request`; answers as [`described`].
pub(crate) async fn check_context(
    state: &ApiState,
    organization: OrganizationId,
    (test, version): (&TestId, u32),
    values: &ContextValues,
) -> Result<(), ApiError> {
    if values.is_empty() {
        return Ok(());
    }
    let described = described(state, organization, (test, version)).await?;
    let faults = undeclared(&described, values, &[]);
    if faults.is_empty() {
        Ok(())
    } else {
        Err(RequestError::Invalid(faults).into())
    }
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
/// an item of it declares; or that is not the binding of a value of each
/// declaration of its variable.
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
                fault(&value.0, &declared)?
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
    use serde_json::{Value, json};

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
            "items": [], "vendor_extensions": [], "misfit_rules": [], "plays_sound": false,
            "structure": {
                "time_limits": { "maximum_seconds": 3_600.0 },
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
