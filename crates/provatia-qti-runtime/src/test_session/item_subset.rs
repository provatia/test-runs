//! The values of the expressions of outcome processing that read a subset
//! of the items of a test session (QTI 3.0.1 information model, sections
//! 2.11.2, 7.27, 7.28, and 7.39), each item variable they name read through
//! the variable mappings of its reference (section 7.48).

use std::borrow::Cow;
use std::cell::Cell;
use std::collections::BTreeSet;

use provatia_qti::expression::ItemSubset;
use provatia_qti::{
    BaseType, Cardinality, Identifier, Identifiers, Single, VariableValue, decimal,
};

use super::{Place, TestContent, TestSession};
use crate::expression::{Count, ItemSubsetExpression, Number};
use crate::item_session::ItemSession;
use crate::processing::Rule;

/// The value of `expression` over the items of `session`, a session of
/// `content`, with `reads_unsettled` set where it reads a score still
/// awaited.
pub(super) fn value(
    session: &TestSession,
    content: &TestContent,
    expression: &ItemSubsetExpression,
    reads_unsettled: &Cell<bool>,
) -> VariableValue {
    match expression {
        ItemSubsetExpression::Count(count, items) => {
            let counted = selected(session, content, items)
                .filter(|(item, place)| counts(*count, item, place))
                .count();
            VariableValue::Single(Single::Integer(i64::try_from(counted).unwrap_or(i64::MAX)))
        }
        ItemSubsetExpression::Bound {
            maximum,
            items,
            outcome,
            weight,
        } => bounds(session, content, items, outcome, weight.as_ref(), *maximum),
        ItemSubsetExpression::Values {
            items,
            variable,
            weight,
            base_type,
        } => values(
            session,
            content,
            items,
            variable,
            weight.as_ref(),
            *base_type,
            reads_unsettled,
        ),
    }
}

/// The outcomes of the item of `place`, whose session is `item`, that await a
/// score: an external one, their own or one that a rule reads for them
/// (interpretation INT-044), or, where the item's processing stopped, that of
/// a run which ends. None of an item never attempted does.
pub(super) fn awaited<'p>(item: &ItemSession, place: &'p Place) -> BTreeSet<&'p Identifier> {
    if item.num_attempts() == 0 {
        return BTreeSet::new();
    }
    let external = item.awaiting_external_scores(&place.item).into_iter();
    let mut awaited: BTreeSet<_> = external.map(|(outcome, _)| outcome).collect();
    if item.stopped_processing().is_some() {
        let processed = place.item.item().outcome_declarations.iter();
        let processed = processed.filter(|outcome| outcome.external_scored.is_none());
        awaited.extend(processed.map(|outcome| &outcome.identifier));
    } else if !awaited.is_empty() {
        Rule::follow(place.item.rules(), &mut awaited, false);
    }
    awaited
}

/// The weight `weight` the item reference of `place` declares, 1 where it
/// declares none (section 7.47.2).
pub(super) fn weight_of(place: &Place, weight: &Identifier) -> f64 {
    place.weights.get(weight).copied().unwrap_or(1.0)
}

/// `value` multiplied by `weight` when it is a single integer or float, the
/// product a float; any other value is left as it is (section 7.47.2).
pub(super) fn weighted(value: VariableValue, weight: f64) -> VariableValue {
    match Number::of(&value) {
        Some(number) => VariableValue::Single(Single::Float(decimal::product(&[
            number.as_float(),
            weight,
        ]))),
        None => value,
    }
}

/// The variable of the item of `place` that a test names `variable`, as
/// the variable mappings of its reference map it.
pub(super) fn mapped<'p>(place: &'p Place, variable: &'p Identifier) -> &'p Identifier {
    place.mappings.get(variable).unwrap_or(variable)
}

/// The items of `session` in the subset `items`, in the order presented, each
/// with its session, derived where the item holds none, and its place: those
/// in the section it names, its sub-sections included, in one of the
/// categories it includes, and in none it excludes.
fn selected<'s>(
    session: &'s TestSession,
    content: &'s TestContent,
    items: &'s ItemSubset,
) -> impl Iterator<Item = (Cow<'s, ItemSession>, &'s Place)> {
    let include = categories(items.include_category.as_ref());
    let exclude = categories(items.exclude_category.as_ref());
    let section = items.section_identifier.as_ref();
    let section = section.map(|section| content.section(section).unwrap_or(section));
    session
        .items
        .iter()
        .filter_map(move |(&position, instance)| {
            let place = session.place_at(content, position)?;
            let in_section = section.is_none_or(|section| place.sections.contains(section));
            let in_any = |categories: &BTreeSet<&Identifier>| {
                place
                    .categories
                    .iter()
                    .any(|category| categories.contains(category))
            };
            let chosen = in_section
                && include.as_ref().is_none_or(in_any)
                && !exclude.as_ref().is_some_and(in_any);
            if !chosen {
                return None;
            }
            let item = match &instance.session {
                Some(item) => Cow::Borrowed(item),
                None => Cow::Owned(session.derived_session(content, place, instance)),
            };
            Some((item, place))
        })
}

/// The identifiers of `categories`, if a subset names any.
fn categories(categories: Option<&Identifiers>) -> Option<BTreeSet<&Identifier>> {
    categories.map(|categories| categories.0.iter().collect())
}

/// Whether `count` counts the item of `place`, whose session is `item`.
fn counts(count: Count, item: &ItemSession, place: &Place) -> bool {
    let attempted = item.num_attempts() > 0;
    match count {
        Count::Selected => true,
        Count::Presented => attempted,
        Count::Responded => attempted && item.responded(&place.item),
        Count::Correct => correctness(item, place) == Some(true),
        Count::Incorrect => attempted && correctness(item, place) == Some(false),
    }
}

/// Whether every response variable of the item of `place`, whose session
/// is `item`, matches its correct response, or `None` when one has no
/// correct response or the item declares none, which leaves the item out
/// of a count of correct and incorrect items (sections 2.11.2.1 and
/// 2.11.2.2, and interpretation INT-080).
fn correctness(item: &ItemSession, place: &Place) -> Option<bool> {
    place.item.response_identifiers().next()?;
    let mut correct = true;
    for response in place.item.response_identifiers() {
        let expected = item.correct_response(&place.item, response);
        if expected.is_null() {
            return None;
        }
        let given = item.submitted(response);
        correct &= given.matches(&expected) == Some(true);
    }
    Some(correct)
}

/// `qti-outcome-maximum` or, unless `maximum`, `qti-outcome-minimum`: the
/// declared normal bound of `outcome` in each item of the subset `items`
/// that declares it with single cardinality, multiplied by the weight
/// `weight`, as a multiple container of floats. An item with no declared
/// minimum is left out; one with no declared maximum makes the maximum NULL
/// (sections 2.11.2.6 and 2.11.2.7).
fn bounds(
    session: &TestSession,
    content: &TestContent,
    items: &ItemSubset,
    outcome: &Identifier,
    weight: Option<&Identifier>,
    maximum: bool,
) -> VariableValue {
    let mut bounds = Vec::new();
    for (_, place) in selected(session, content, items) {
        let declaration = place.item.outcome_declaration(mapped(place, outcome));
        let Some(declaration) =
            declaration.filter(|declaration| declaration.cardinality == Cardinality::Single)
        else {
            continue;
        };
        let bound = if maximum {
            &declaration.normal_maximum
        } else {
            &declaration.normal_minimum
        };
        match bound {
            Some(bound) => {
                let factor = weight.map_or(1.0, |weight| weight_of(place, weight));
                bounds.push(Single::Float(decimal::product(&[*bound.value(), factor])));
            }
            None if maximum => return VariableValue::Null,
            None => {}
        }
    }
    VariableValue::Multiple(bounds).normalized()
}

/// `qti-test-variables`: the single, non-NULL values of `variable` in the
/// items of the subset `items`, of the base type `base_type`, or integers
/// and floats when it gives none, as a multiple container (section
/// 2.11.2.8). The weight `weight` multiplies each integer or float, the
/// product a float, and integers among floats are promoted to floats
/// (section 7.39).
fn values(
    session: &TestSession,
    content: &TestContent,
    items: &ItemSubset,
    variable: &Identifier,
    weight: Option<&Identifier>,
    base_type: Option<BaseType>,
    reads_unsettled: &Cell<bool>,
) -> VariableValue {
    let mut values: Vec<Single> = selected(session, content, items)
        .filter_map(|(item, place)| {
            let variable = mapped(place, variable);
            if awaited(&item, place).contains(variable) {
                reads_unsettled.set(true);
            }
            let VariableValue::Single(single) = item.submitted(variable) else {
                return None;
            };
            let wanted = match base_type {
                Some(wanted) => single.base_type() == wanted,
                None => Number::of_single(&single).is_some(),
            };
            if !wanted {
                return None;
            }
            Some(match weight {
                Some(weight) => match weighted(
                    VariableValue::Single(single.clone()),
                    weight_of(place, weight),
                ) {
                    VariableValue::Single(weighted) => weighted,
                    _ => single,
                },
                None => single,
            })
        })
        .collect();
    if values.iter().any(|value| matches!(value, Single::Float(_))) {
        for value in &mut values {
            if let Some(number @ Number::Integer(_)) = Number::of_single(value) {
                *value = Single::Float(number.as_float());
            }
        }
    }
    VariableValue::Multiple(values).normalized()
}
