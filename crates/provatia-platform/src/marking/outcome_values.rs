//! The values that a marker gives the outcomes of a response, or a correction
//! one of them: single floats and integers, each within the range that the
//! version of the item which scores the response declares.

use std::collections::BTreeMap;
use std::sync::Arc;

use provatia_api::{InvalidField, RequestError, json_pointer};
use provatia_kernel_client::{
    BaseType, Cardinality, Client, ContentDescription, ItemVersion, OutcomeDescription, QtiValue,
    ScoredItem,
};
use serde_json::{Map, Value, json};

use super::HeldResponse;
use crate::api::kernel;
use crate::api::problem::ApiError;
use crate::id::OrganizationId;
use crate::state::ApiState;

/// A value for each outcome of a response, by its identifier, each in the
/// JSON binding of QTI values.
pub type OutcomeValues = BTreeMap<String, QtiValue>;

/// Whether a marker can give `outcome` a value: a single `float` or
/// `integer`.
pub(crate) fn is_markable(outcome: &OutcomeDescription) -> bool {
    outcome.cardinality == Cardinality::Single
        && matches!(outcome.base_type, Some(BaseType::Float | BaseType::Integer))
}

/// The outcome `identifier` of `described`, when a marker can give it a
/// value.
pub(crate) fn markable<'d>(
    described: &'d ContentDescription,
    identifier: &str,
) -> Option<&'d OutcomeDescription> {
    let outcome = described.outcome(identifier);
    outcome.filter(|outcome| is_markable(outcome))
}

/// The item of `held`, of `organization`, as the kernel's result holds it now,
/// and the description of the version whose range its scores keep to
/// ([`version_of_scores`]). The result names the version of a rescoring only
/// once that has reached the attempt, so the delivery is asked.
pub(crate) async fn described_item(
    state: &ApiState,
    client: &Client,
    organization: OrganizationId,
    held: &HeldResponse,
) -> Result<(ScoredItem, Arc<ContentDescription>), ApiError> {
    let failed = |error| kernel::failure(&error);
    let result = client.get_result_scores(&held.attempt).await;
    let result = result.map_err(failed)?;
    let item = super::item_of(&result, &held.key).map_err(failed)?;
    let delivery = client.get_delivery(&result.delivery).await;
    let delivery = delivery.map_err(failed)?;
    let version = version_of_scores(item, &delivery.replacements);
    let described = state
        .descriptions
        .of_item(client, organization, (&item.item, version))
        .await
        .map_err(failed)?;
    Ok((item.clone(), described))
}

/// The version of `item`, of a delivery whose rescorings put `replacements` in
/// place, that scores of it keep to the range of: the replacement, whose
/// rescoring lets go a score outside its range, or the version that scores the
/// item, where there is none or it was left out.
fn version_of_scores(item: &ScoredItem, replacements: &[ItemVersion]) -> u32 {
    replacements
        .iter()
        .find(|replacement| replacement.item == item.item)
        .map(|replacement| replacement.version)
        .filter(|version| {
            item.left_out
                .as_ref()
                .is_none_or(|by| by.version != *version)
        })
        .unwrap_or(item.scored_version)
}

/// The value given for each outcome of `held`, as a QTI value of the type
/// `described` declares, or each value that is missing, not of its
/// outcome's type, outside its range, or of no outcome to mark.
pub(super) fn checked_values(
    held: &HeldResponse,
    described: &ContentDescription,
    values: &Map<String, Value>,
) -> Result<OutcomeValues, ApiError> {
    let mut checked = BTreeMap::new();
    let mut invalid = Vec::new();
    let field = |identifier: &str| json_pointer(&["values", identifier]);
    for identifier in &held.outcomes {
        let Some(outcome) = markable(described, identifier) else {
            return Err(ApiError::internal(
                "an outcome to mark is not a single float or integer",
                [("outcome", json!(identifier)), ("response", json!(held.id))],
            ));
        };
        let Some(given) = values.get(identifier) else {
            invalid.push(InvalidField::new(field(identifier), "is required"));
            continue;
        };
        match outcome_value(outcome, least(outcome), given) {
            Ok(value) => {
                checked.insert(identifier.clone(), value);
            }
            Err(detail) => invalid.push(InvalidField::new(field(identifier), detail)),
        }
    }
    for given in values.keys() {
        if !held.outcomes.contains(given) {
            invalid.push(InvalidField::new(field(given), "is no outcome to mark"));
        }
    }
    if invalid.is_empty() {
        Ok(checked)
    } else {
        Err(RequestError::Invalid(invalid).into())
    }
}

/// The least value of `outcome` that a person gives: the one it declares, or
/// QTI's default of 0 where it declares a greatest alone.
pub(crate) fn least(outcome: &OutcomeDescription) -> Option<f64> {
    outcome.minimum.or(outcome.maximum.map(|_| 0.0))
}

/// `given` as a value of `outcome`, a single float or integer, from `minimum`
/// to its greatest, each where there is one.
pub(crate) fn outcome_value(
    outcome: &OutcomeDescription,
    minimum: Option<f64>,
    given: &Value,
) -> Result<QtiValue, String> {
    let (value, number) = if outcome.base_type == Some(BaseType::Integer) {
        let integer = given
            .as_i64()
            .ok_or_else(|| "must be a whole number".to_owned())?;
        let number = given.as_f64().expect("a whole number is a number");
        (json!({ "base": { "integer": integer } }), number)
    } else {
        let number = given
            .as_f64()
            .ok_or_else(|| "must be a number".to_owned())?;
        (json!({ "base": { "float": number } }), number)
    };
    if is_within(number, minimum, outcome.maximum) {
        return Ok(QtiValue(value));
    }
    Err(match (minimum, outcome.maximum) {
        (Some(minimum), Some(maximum)) => format!("must be from {minimum} to {maximum}"),
        (Some(minimum), None) => format!("must be at least {minimum}"),
        (None, Some(maximum)) => format!("must be at most {maximum}"),
        (None, None) => unreachable!("a value with no bound is within its range"),
    })
}

/// Whether `number` lies from `minimum` to `maximum`, each where there is one.
fn is_within(number: f64, minimum: Option<f64>, maximum: Option<f64>) -> bool {
    minimum.is_none_or(|minimum| number >= minimum)
        && maximum.is_none_or(|maximum| number <= maximum)
}

/// Whether each of `scores` lies within the range that `described` declares of
/// its outcome.
pub(super) fn within_ranges(described: &ContentDescription, scores: &OutcomeValues) -> bool {
    scores.iter().all(|(outcome, score)| {
        let declared = markable(described, outcome).zip(score.number());
        declared.is_some_and(|(outcome, number)| is_within(number, least(outcome), outcome.maximum))
    })
}

/// The number `values` gives each outcome, as a request gives it.
pub(crate) fn numbers(values: &OutcomeValues) -> Map<String, Value> {
    values
        .iter()
        .map(|(outcome, value)| (outcome.clone(), number(value)))
        .collect()
}

/// The number `value`, a single float or integer, holds, as a request gives
/// it.
pub(crate) fn number(value: &QtiValue) -> Value {
    let base = &value.0["base"];
    base.get("integer")
        .or_else(|| base.get("float"))
        .cloned()
        .unwrap_or_default()
}
