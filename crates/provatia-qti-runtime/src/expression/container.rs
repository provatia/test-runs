//! The container operators: building, measuring, searching, and taking
//! apart multiple, ordered, and record values, with QTI's NULL semantics.

use std::collections::BTreeMap;

use provatia_qti::expression::{ContainerOperator, FieldValue, Index, Repeat};
use provatia_qti::{Identifier, MatchKey, Single, VariableValue};

use super::build::{all, one};
use super::{
    Expression, Parameter, Patterns, Scope, Variables, boolean, compared, evaluate_all,
    evaluate_both, integer,
};
use crate::unsupported::ItemSupportError;

/// The most rounds of `qti-repeat`, and the most values it builds: above
/// either it is NULL, so that a number written in content cannot ask for more
/// memory or time than these take.
pub(crate) const MAX_REPEATED_VALUES: usize = 65_536;

/// An operator on containers and records the runtime evaluates.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ContainerOperation {
    /// `qti-multiple` or `qti-ordered`.
    Collection(Collection, Vec<Expression>),
    /// `qti-container-size`.
    Size(Box<Expression>),
    Contains(Box<[Expression; 2]>),
    Member(Box<[Expression; 2]>),
    Delete(Box<[Expression; 2]>),
    Index(Parameter<i64>, Box<Expression>),
    FieldValue(Identifier, Box<Expression>),
    Repeat(Parameter<i64>, Vec<Expression>),
}

impl ContainerOperation {
    /// `qti-index` `index`, its variables resolved against `scope`.
    pub(super) fn index(
        index: &Index,
        scope: &impl Scope,
        patterns: &Patterns,
    ) -> Result<Expression, ItemSupportError> {
        Ok(Expression::Container(ContainerOperation::Index(
            Parameter::of_count(&index.n, scope)?,
            one(&index.operand, scope, patterns)?,
        )))
    }

    /// `qti-field-value` `field`, its variables resolved against `scope`.
    pub(super) fn field_value(
        field: &FieldValue,
        scope: &impl Scope,
        patterns: &Patterns,
    ) -> Result<Expression, ItemSupportError> {
        Ok(Expression::Container(ContainerOperation::FieldValue(
            field.field_identifier.clone(),
            one(&field.operand, scope, patterns)?,
        )))
    }

    /// `qti-repeat` `repeat`, its variables resolved against `scope`.
    pub(super) fn repeat(
        repeat: &Repeat,
        scope: &impl Scope,
        patterns: &Patterns,
    ) -> Result<Expression, ItemSupportError> {
        Ok(Expression::Container(ContainerOperation::Repeat(
            Parameter::of_count(&repeat.number_repeats, scope)?,
            all(&repeat.operands, scope, patterns)?,
        )))
    }

    /// The operator's value, with the session's variables `variables`.
    pub(super) fn evaluate(&self, variables: &impl Variables) -> VariableValue {
        let all = |operands| evaluate_all(operands, variables);
        let both = |operands| evaluate_both(operands, variables);
        match self {
            ContainerOperation::Collection(collection, operands) => {
                collection.apply(&all(operands))
            }
            ContainerOperation::Size(operand) => size(&operand.evaluate(variables)),
            ContainerOperation::Contains(operands) => {
                let [first, second] = both(operands);
                let searched = match &second {
                    VariableValue::Ordered(part) => part.len(),
                    _ => 0,
                };
                compared(&first, searched, variables, || contains(&first, &second))
            }
            ContainerOperation::Member(operands) => {
                let [first, second] = both(operands);
                member(&first, &second)
            }
            ContainerOperation::Delete(operands) => {
                let [first, second] = both(operands);
                delete(&first, &second)
            }
            ContainerOperation::Index(n, operand) => {
                index(n.value(variables), &operand.evaluate(variables))
            }
            ContainerOperation::FieldValue(name, operand) => {
                field(name, &operand.evaluate(variables))
            }
            ContainerOperation::Repeat(count, operands) => {
                let work = variables.work();
                repeat(count.value(variables), || {
                    (!work.spent()).then(|| all(operands))
                })
            }
        }
    }
}

/// `qti-multiple` or `qti-ordered`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Collection {
    /// `qti-multiple`: an unordered container.
    Multiple,
    /// `qti-ordered`: an ordered container.
    Ordered,
}

impl Collection {
    /// The collection `operator` builds.
    pub(crate) fn of(operator: ContainerOperator) -> Self {
        match operator {
            ContainerOperator::Multiple => Collection::Multiple,
            ContainerOperator::Ordered => Collection::Ordered,
        }
    }

    /// The container of the values of `operands`, each single or a container
    /// of the collection's own cardinality (QTI 3.0.1 information model,
    /// sections 2.11.3.8 and 2.11.3.9): NULL operands are left out, and the
    /// result is NULL when none is left, or when an operand is of another
    /// cardinality or the values are not all of one base type.
    pub(crate) fn apply(self, operands: &[VariableValue]) -> VariableValue {
        let mut values = Vec::new();
        for operand in operands {
            if !self.add(operand, &mut values) {
                return VariableValue::Null;
            }
        }
        self.of_values(values)
    }

    /// Adds the values of `operand` to `values`, none where it is NULL, or
    /// returns false when it is of a cardinality the collection does not
    /// take.
    fn add(self, operand: &VariableValue, values: &mut Vec<Single>) -> bool {
        match (self, operand) {
            (_, value) if value.is_null() => {}
            (_, VariableValue::Single(single)) => values.push(single.clone()),
            (Collection::Multiple, VariableValue::Multiple(singles))
            | (Collection::Ordered, VariableValue::Ordered(singles)) => {
                values.extend(singles.iter().cloned());
            }
            _ => return false,
        }
        true
    }

    /// The collection of `values`, or NULL when there is none or they are
    /// not all of one base type.
    fn of_values(self, values: Vec<Single>) -> VariableValue {
        if !one_base_type(&values) {
            return VariableValue::Null;
        }
        match self {
            Collection::Multiple => VariableValue::Multiple(values),
            Collection::Ordered => VariableValue::Ordered(values),
        }
        .normalized()
    }
}

/// `qti-container-size` (section 2.11.3.32): the number of values of a
/// container, 0 for NULL, an empty string included, and NULL for an operand
/// that is single or a record.
pub(crate) fn size(operand: &VariableValue) -> VariableValue {
    match operand {
        _ if operand.is_null() => integer(0),
        VariableValue::Multiple(values) | VariableValue::Ordered(values) => {
            i64::try_from(values.len()).map_or(VariableValue::Null, integer)
        }
        VariableValue::Null | VariableValue::Single(_) | VariableValue::Record(_) => {
            VariableValue::Null
        }
    }
}

/// `qti-contains` (section 2.11.3.17): whether the container `first` holds
/// the values of `second`, a container of the same cardinality and base
/// type: each value as many times, for multiple containers, and as a run
/// in the same order, for ordered ones (interpretation INT-041); NULL when
/// either is NULL or they differ in cardinality or base type.
pub(crate) fn contains(first: &VariableValue, second: &VariableValue) -> VariableValue {
    match (first, second) {
        (VariableValue::Multiple(whole), VariableValue::Multiple(part))
            if !first.is_null() && !second.is_null() && same_base_type(whole, part) =>
        {
            // A NaN matches nothing: one in `whole` is found by no value,
            // and one in `part` is not found.
            let whole = counts(whole.iter().filter_map(Single::match_key));
            let part: Option<Vec<MatchKey<'_>>> = part.iter().map(Single::match_key).collect();
            boolean(part.is_some_and(|part| {
                counts(part)
                    .iter()
                    .all(|(key, count)| whole.get(key).is_some_and(|available| available >= count))
            }))
        }
        (VariableValue::Ordered(whole), VariableValue::Ordered(part))
            if !first.is_null() && !second.is_null() && same_base_type(whole, part) =>
        {
            boolean(whole.windows(part.len()).any(|window| {
                window
                    .iter()
                    .zip(part)
                    .all(|(value, wanted)| value.matches(wanted))
            }))
        }
        _ => VariableValue::Null,
    }
}

/// `qti-member` (section 2.11.3.29): whether the single `value` is one of
/// the values of the container `container` of its base type, or NULL when
/// either is NULL or of another cardinality or base type.
pub(crate) fn member(value: &VariableValue, container: &VariableValue) -> VariableValue {
    match (value, container) {
        (
            VariableValue::Single(single),
            VariableValue::Multiple(values) | VariableValue::Ordered(values),
        ) if !value.is_null()
            && !container.is_null()
            && same_base_type(std::slice::from_ref(single), values) =>
        {
            boolean(values.iter().any(|candidate| candidate.matches(single)))
        }
        _ => VariableValue::Null,
    }
}

/// `qti-delete` (section 2.11.3.18): the container `container` without the
/// values that match the single `value`, NULL when none is left, or when
/// either is NULL or of another cardinality or base type.
pub(crate) fn delete(value: &VariableValue, container: &VariableValue) -> VariableValue {
    let (
        VariableValue::Single(single),
        VariableValue::Multiple(values) | VariableValue::Ordered(values),
    ) = (value, container)
    else {
        return VariableValue::Null;
    };
    if value.is_null()
        || container.is_null()
        || !same_base_type(std::slice::from_ref(single), values)
    {
        return VariableValue::Null;
    }
    let kept = values
        .iter()
        .filter(|candidate| !candidate.matches(single))
        .cloned()
        .collect();
    match container {
        VariableValue::Ordered(_) => VariableValue::Ordered(kept),
        _ => VariableValue::Multiple(kept),
    }
    .normalized()
}

/// `qti-index` (section 2.11.3.6): the `n`-th value of the ordered
/// container `operand`, counting from 1, or NULL when `n` is not a position
/// of it or `operand` is NULL or not ordered; an empty string is NULL.
pub(crate) fn index(n: Option<i64>, operand: &VariableValue) -> VariableValue {
    let VariableValue::Ordered(values) = operand else {
        return VariableValue::Null;
    };
    n.and_then(|n| usize::try_from(n.checked_sub(1)?).ok())
        .and_then(|position| values.get(position))
        .map_or(VariableValue::Null, |value| {
            VariableValue::Single(value.clone()).normalized()
        })
}

/// `qti-field-value` (section 2.11.3.5): the field `field` of the record
/// `operand`, or NULL when it has none or is not a record; an empty string
/// is NULL.
pub(crate) fn field(field: &Identifier, operand: &VariableValue) -> VariableValue {
    let VariableValue::Record(fields) = operand else {
        return VariableValue::Null;
    };
    fields
        .iter()
        .find(|(name, _)| name == field)
        .map_or(VariableValue::Null, |(_, value)| {
            VariableValue::Single(value.clone()).normalized()
        })
}

/// `qti-repeat` (section 2.11.3.42): the ordered container of the values
/// each round of `rounds` yields, `count` rounds in all, NULL values left
/// out; NULL when `count` is less than 1 or more than [`MAX_REPEATED_VALUES`],
/// when no value is left, when a value is a container that is not ordered
/// or the values are not all of one base type, when it would hold more than
/// [`MAX_REPEATED_VALUES`] values, or once `rounds` yields `None`, the work
/// of the run spent.
pub(crate) fn repeat(
    count: Option<i64>,
    mut rounds: impl FnMut() -> Option<Vec<VariableValue>>,
) -> VariableValue {
    let Some(count) = count
        .filter(|count| *count >= 1)
        .and_then(|count| usize::try_from(count).ok())
        .filter(|count| *count <= MAX_REPEATED_VALUES)
    else {
        return VariableValue::Null;
    };
    let mut values = Vec::new();
    for _ in 0..count {
        let Some(round) = rounds() else {
            return VariableValue::Null;
        };
        for operand in &round {
            if !Collection::Ordered.add(operand, &mut values) {
                return VariableValue::Null;
            }
        }
        if values.len() > MAX_REPEATED_VALUES {
            return VariableValue::Null;
        }
    }
    Collection::Ordered.of_values(values)
}

/// Whether `values` are all of one base type.
fn one_base_type<'v>(values: impl IntoIterator<Item = &'v Single>) -> bool {
    let mut base_types = values.into_iter().map(Single::base_type);
    let first = base_types.next();
    base_types.all(|base_type| Some(base_type) == first)
}

/// Whether the values of `first` and `second` are all of one base type.
fn same_base_type(first: &[Single], second: &[Single]) -> bool {
    one_base_type(first.iter().chain(second))
}

/// How many times each of `keys` occurs.
fn counts<'v>(keys: impl IntoIterator<Item = MatchKey<'v>>) -> BTreeMap<MatchKey<'v>, usize> {
    let mut counts = BTreeMap::new();
    for key in keys {
        *counts.entry(key).or_insert(0) += 1;
    }
    counts
}

#[cfg(test)]
mod tests {
    use super::*;

    const NULL: VariableValue = VariableValue::Null;

    fn id(text: &'static str) -> Single {
        Single::Identifier(Identifier::from_static(text))
    }

    fn single(text: &'static str) -> VariableValue {
        VariableValue::Single(id(text))
    }

    fn multiple(texts: &[&'static str]) -> VariableValue {
        VariableValue::Multiple(texts.iter().map(|text| id(text)).collect())
    }

    fn ordered(texts: &[&'static str]) -> VariableValue {
        VariableValue::Ordered(texts.iter().map(|text| id(text)).collect())
    }

    #[test]
    fn multiple_and_ordered_gather_singles_and_containers_of_their_own_kind() {
        // QTI 3.0.1 information model, sections 2.11.3.8 and 2.11.3.9.
        let cases = [
            (
                Collection::Multiple,
                vec![single("A"), single("B"), multiple(&["C", "D"])],
                multiple(&["A", "B", "C", "D"]),
            ),
            (
                Collection::Ordered,
                vec![single("A"), NULL, ordered(&["C", "D"])],
                ordered(&["A", "C", "D"]),
            ),
            (Collection::Multiple, vec![NULL, NULL], NULL),
            (Collection::Multiple, vec![], NULL),
            (
                Collection::Multiple,
                vec![single("A"), ordered(&["C"])],
                NULL,
            ),
            (Collection::Ordered, vec![single("A"), integer(1)], NULL),
        ];
        for (collection, operands, result) in cases {
            assert_eq!(
                collection.apply(&operands),
                result,
                "{collection:?} {operands:?}"
            );
        }
    }

    #[test]
    fn container_size_counts_values_and_null_counts_none() {
        assert_eq!(size(&multiple(&["A", "A", "B"])), integer(3));
        assert_eq!(size(&NULL), integer(0));
        let empty = VariableValue::Single(Single::String(String::new()));
        assert_eq!(size(&empty), integer(0), "an empty string is NULL");
        assert_eq!(size(&single("A")), NULL);
    }

    /// The test of interpretation INT-041 of the conformance suite.
    #[test]
    fn contains_compares_multisets_and_runs_of_ordered_values() {
        // QTI 3.0.1 information model, section 2.11.3.17.
        let cases = [
            (
                multiple(&["A", "B", "C"]),
                multiple(&["C", "A"]),
                boolean(true),
            ),
            (
                multiple(&["A", "B", "C"]),
                multiple(&["B", "B"]),
                boolean(false),
            ),
            (
                multiple(&["A", "B", "B", "C"]),
                multiple(&["B", "B"]),
                boolean(true),
            ),
            (
                ordered(&["A", "B", "C"]),
                ordered(&["C", "A"]),
                boolean(false),
            ),
            (
                ordered(&["A", "B", "C"]),
                ordered(&["B", "C"]),
                boolean(true),
            ),
            (multiple(&["A", "B"]), multiple(&["A", "C"]), boolean(false)),
            (
                ordered(&["A", "B", "C"]),
                ordered(&["B", "A"]),
                boolean(false),
            ),
            (
                VariableValue::Multiple(vec![Single::Float(1.0)]),
                VariableValue::Multiple(vec![Single::Float(f64::NAN)]),
                boolean(false),
            ),
            (
                VariableValue::Multiple(vec![Single::Float(f64::NAN), Single::Float(1.0)]),
                VariableValue::Multiple(vec![Single::Float(1.0)]),
                boolean(true),
            ),
            (ordered(&["A", "B", "C"]), multiple(&["B"]), NULL),
            (NULL, multiple(&["B"]), NULL),
            (multiple(&["A"]), multiple(&[]), NULL),
            (multiple(&[]), multiple(&["A"]), NULL),
            (ordered(&["A"]), ordered(&[]), NULL),
            (ordered(&[]), ordered(&["A"]), NULL),
        ];
        for (first, second, result) in cases {
            assert_eq!(contains(&first, &second), result, "{first:?} {second:?}");
        }
    }

    #[test]
    fn member_and_delete_find_a_single_value_in_a_container() {
        // QTI 3.0.1 information model, section 2.11.3.18.
        assert_eq!(member(&single("B"), &multiple(&["A", "B"])), boolean(true));
        assert_eq!(member(&single("C"), &ordered(&["A", "B"])), boolean(false));
        assert_eq!(member(&single("C"), &NULL), NULL);
        assert_eq!(member(&integer(1), &multiple(&["A"])), NULL);
        assert_eq!(
            delete(&single("A"), &multiple(&["B", "A", "C", "A"])),
            multiple(&["B", "C"])
        );
        assert_eq!(delete(&single("A"), &ordered(&["A", "A"])), NULL);
        assert_eq!(delete(&NULL, &ordered(&["A"])), NULL);
        assert_eq!(delete(&integer(1), &ordered(&["A"])), NULL);
        let string = |text: &str| VariableValue::Single(Single::String(text.to_owned()));
        let strings = VariableValue::Multiple(vec![Single::String("Io".to_owned())]);
        assert_eq!(member(&string(""), &strings), NULL, "an empty string");
        assert_eq!(delete(&string(""), &strings), NULL, "an empty string");
    }

    #[test]
    fn index_and_field_value_look_up_one_value() {
        let planets = ordered(&["Mercury", "Venus"]);
        assert_eq!(index(Some(2), &planets), single("Venus"));
        assert_eq!(index(Some(3), &planets), NULL);
        assert_eq!(index(Some(0), &planets), NULL);
        assert_eq!(index(None, &planets), NULL);
        assert_eq!(index(Some(1), &multiple(&["Mercury"])), NULL);
        let record = VariableValue::Record(vec![
            (
                Identifier::from_static("stringValue"),
                Single::String("2.5".to_owned()),
            ),
            (Identifier::from_static("floatValue"), Single::Float(2.5)),
        ]);
        let float_value = Identifier::from_static("floatValue");
        assert_eq!(
            field(&float_value, &record),
            VariableValue::Single(Single::Float(2.5))
        );
        assert_eq!(field(&Identifier::from_static("exponent"), &record), NULL);
        assert_eq!(field(&float_value, &NULL), NULL);
        let empty = || Single::String(String::new());
        let unit = Identifier::from_static("unit");
        assert_eq!(
            field(&unit, &VariableValue::Record(vec![(unit.clone(), empty())])),
            NULL
        );
        assert_eq!(index(Some(1), &VariableValue::Ordered(vec![empty()])), NULL);
    }

    #[test]
    fn repeat_fills_an_ordered_container_round_by_round() {
        // QTI 3.0.1 information model, section 2.11.3.42.
        let round = || Some(vec![single("A"), NULL, ordered(&["B", "C"])]);
        assert_eq!(
            repeat(Some(2), round),
            ordered(&["A", "B", "C", "A", "B", "C"])
        );
        assert_eq!(repeat(Some(1), round), ordered(&["A", "B", "C"]));
        assert_eq!(repeat(Some(0), round), NULL);
        assert_eq!(repeat(None, round), NULL);
        assert_eq!(repeat(Some(3), || Some(vec![NULL])), NULL);
        for other in [integer(1), multiple(&["B"])] {
            let mut rounds = 0;
            let of_two_kinds = repeat(Some(3), || {
                rounds += 1;
                let other = if rounds == 2 { other.clone() } else { NULL };
                Some(vec![single("A"), other])
            });
            assert_eq!(of_two_kinds, NULL, "{other:?}");
        }
        let too_many = i64::try_from(MAX_REPEATED_VALUES).expect("the limit fits") + 1;
        assert_eq!(repeat(Some(too_many), || Some(vec![single("A")])), NULL);
        assert_eq!(
            size(&repeat(Some(too_many - 1), || Some(vec![single("A")]))),
            integer(too_many - 1)
        );
        let mut rounds = 0;
        assert_eq!(
            repeat(Some(too_many), || {
                rounds += 1;
                Some(vec![NULL])
            }),
            NULL
        );
        assert_eq!(rounds, 0, "more rounds than the limit run none");
        let half = MAX_REPEATED_VALUES / 2 + 1;
        let two = || Some(vec![single("A"), single("B")]);
        assert_eq!(
            repeat(Some(i64::try_from(half).expect("the count fits")), two),
            NULL,
            "rounds within the limit that build more values than it are NULL"
        );
        let mut rounds = 0;
        let spent = repeat(Some(100), || {
            rounds += 1;
            (rounds < 3).then(|| vec![single("A")])
        });
        assert_eq!((spent, rounds), (NULL, 3), "no round follows the last");
    }
}
