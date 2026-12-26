//! The values an item session records, as the API returns them.

use std::collections::BTreeMap;
use std::slice;

use provatia_qti::binding::to_json;
use provatia_qti::{
    AssessmentItem, BaseType, Cardinality, Identifier, OutcomeDeclaration, Single, VariableValue,
};
use provatia_qti_runtime::{ItemContent, ItemSession};
use serde_json::Value;

/// The responses recorded in `session` of `item`, by response identifier,
/// each in the JSON binding of QTI values, in which a file, bound by its
/// media type and name, also carries the `id` of the candidate file it is.
pub(super) fn responses(
    item: &AssessmentItem,
    session: &ItemSession,
) -> BTreeMap<Identifier, Value> {
    item.response_declarations
        .iter()
        .filter_map(|declaration| {
            let value = session.variable(&declaration.identifier)?;
            let mut bound = to_json(&value, declaration.cardinality);
            if declaration.base_type == Some(BaseType::File) {
                name_files(&mut bound, &value);
            }
            Some((declaration.identifier.clone(), bound))
        })
        .collect()
}

/// The outcomes of `session` of `item`, those a CAT engine set that the item
/// does not declare included, in the form of [`declared_outcomes`].
pub(super) fn outcomes(
    item: &AssessmentItem,
    session: &ItemSession,
) -> BTreeMap<Identifier, Value> {
    let mut outcomes = declared_outcomes(item, session);
    for (identifier, value) in session.engine_outcomes() {
        outcomes
            .entry(identifier.clone())
            .or_insert_with(|| to_json(value, value.cardinality().unwrap_or(Cardinality::Single)));
    }
    outcomes
}

/// The outcomes `item` declares, as `session` holds them, by outcome
/// identifier, each in the JSON binding of QTI values, NULL for an outcome
/// the session does not hold.
pub(super) fn declared_outcomes(
    item: &AssessmentItem,
    session: &ItemSession,
) -> BTreeMap<Identifier, Value> {
    recorded(
        session,
        item.outcome_declarations
            .iter()
            .map(|declaration| (&declaration.identifier, declaration.cardinality)),
    )
}

/// The correct responses of `session` of `content`, by response identifier,
/// each in the JSON binding of QTI values, NULL where a response has none;
/// `None` before the session is closed.
pub(super) fn correct_responses(
    content: &ItemContent,
    session: &ItemSession,
) -> Option<BTreeMap<Identifier, Value>> {
    let solution = session.solution(content)?;
    let declared = content.item().response_declarations.iter();
    Some(
        declared
            .filter_map(|declaration| {
                let correct = solution.get(&declaration.identifier)?;
                let bound = to_json(correct, declaration.cardinality);
                Some((declaration.identifier.clone(), bound))
            })
            .collect(),
    )
}

/// The outcomes `content` declares externally scored that await their score in
/// `session`, in the order declared.
pub(super) fn awaiting_scores(content: &ItemContent, session: &ItemSession) -> Vec<Identifier> {
    session
        .awaiting_external_scores(content)
        .into_iter()
        .map(|(outcome, _)| outcome.clone())
        .collect()
}

/// The outcomes `content` declares whose value in `session` rests on a score
/// still awaited or on processing that stopped, in the order declared.
pub(super) fn unsettled_outcomes(content: &ItemContent, session: &ItemSession) -> Vec<Identifier> {
    let unsettled = session.unsettled_outcomes(content);
    let declared = content.item().outcome_declarations.iter();
    declared
        .map(|declaration| &declaration.identifier)
        .filter(|outcome| unsettled.contains(outcome))
        .cloned()
        .collect()
}

/// The template variables of `session` of `item`, by identifier, each in
/// the JSON binding of QTI values: the values template processing drew for
/// the attempt, NULL for a variable the session does not hold.
pub(super) fn template_values(
    item: &AssessmentItem,
    session: &ItemSession,
) -> BTreeMap<Identifier, Value> {
    recorded(
        session,
        item.template_declarations
            .iter()
            .map(|declaration| (&declaration.identifier, declaration.cardinality)),
    )
}

/// Why `value` lies outside the range of the outcome `declaration`: a float
/// that is not finite (`NaN`, `INF`, `-INF`), or a number beyond its
/// `normal-minimum` or `normal-maximum`; `None` when it lies within it or
/// the outcome is not numeric.
pub(super) fn outside_normal_range(
    declaration: &OutcomeDeclaration,
    value: &VariableValue,
) -> Option<String> {
    let singles = match value {
        VariableValue::Single(single) => slice::from_ref(single),
        VariableValue::Multiple(singles) | VariableValue::Ordered(singles) => singles,
        VariableValue::Null | VariableValue::Record(_) => &[],
    };
    singles.iter().find_map(|single| {
        let number = match single {
            Single::Integer(integer) => {
                #[expect(
                    clippy::cast_precision_loss,
                    reason = "an integer score is compared with the bounds, which are floats"
                )]
                let number = *integer as f64;
                number
            }
            Single::Float(float) if !float.is_finite() => {
                return Some(format!("{float} is not a finite number"));
            }
            Single::Float(float) => *float,
            _ => return None,
        };
        if let Some(maximum) = declaration
            .normal_maximum
            .as_ref()
            .filter(|maximum| number > *maximum.value())
        {
            return Some(format!("{number} exceeds the declared maximum {maximum}"));
        }
        declaration
            .normal_minimum
            .as_ref()
            .filter(|minimum| number < *minimum.value())
            .map(|minimum| format!("{number} is below the declared minimum {minimum}"))
    })
}

/// Adds to each file of `bound`, the binding of `value`, a single or
/// container value of base type file, the identifier of the candidate file
/// it holds by reference, as `id`.
fn name_files(bound: &mut Value, value: &VariableValue) {
    let files = match bound {
        Value::Object(binding) => match binding.values_mut().next() {
            Some(Value::Object(by_type)) => match by_type.get_mut("file") {
                Some(Value::Array(files)) => files.iter_mut().collect(),
                Some(file) => vec![file],
                None => Vec::new(),
            },
            _ => Vec::new(),
        },
        _ => Vec::new(),
    };
    for (bound, single) in files.into_iter().zip(value.singles()) {
        if let (Value::Object(file), Single::File(held)) = (bound, single) {
            file.insert("id".to_owned(), Value::String(held.reference.clone()));
        }
    }
}

/// The values `session` holds of the variables `declared`, given by
/// identifier and cardinality, each in the JSON binding of QTI values, NULL
/// for a variable the session does not hold.
fn recorded<'d>(
    session: &ItemSession,
    declared: impl Iterator<Item = (&'d Identifier, Cardinality)>,
) -> BTreeMap<Identifier, Value> {
    declared
        .map(|(identifier, cardinality)| {
            let value = session.variable(identifier).unwrap_or(VariableValue::Null);
            (identifier.clone(), to_json(&value, cardinality))
        })
        .collect()
}
