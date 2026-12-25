//! Comparison of what an implementation reports with what a fixture
//! expects, by the rules of the Expectations and Random choices sections of
//! `conformance/README.md`.

use std::collections::{HashMap, HashSet};
use std::fmt;

use serde_json::{Map, Value, json};

use super::value::{
    duration_lengths, field_value, identifiers, integers, list, null_or, pair, record,
    single_number, strings,
};

/// Members of an item or a test expectation whose arrays match as
/// multisets, each element by the rules of any other value.
const SET_MEMBERS: [&str; 2] = ["feedback", "awaitingExternalScore"];

/// Members of an item result of a test's stage request whose arrays match
/// as multisets: CAT 1.0 gives the variables of a result no order.
const RESULT_SET_MEMBERS: [&str; 3] =
    ["responseVariables", "templateVariables", "outcomeVariables"];

/// Values recorded by `$capture`, by name.
#[derive(Clone, Default)]
pub(crate) struct Captures(HashMap<String, Value>);

/// A place in an expectation, and in the report checked against it: the
/// members and array positions that lead to it. A QTI identifier may hold
/// `.`, so places are compared by their steps, and written with `.` and
/// `[n]` only in messages.
#[derive(Clone, Default, PartialEq, Eq, Hash)]
pub(crate) struct Location(Vec<Step>);

impl Location {
    /// The place of the member `name` of the value at this place.
    pub(crate) fn member(&self, name: &str) -> Self {
        self.with(Step::Member(name.to_owned()))
    }

    /// Whether this is the place of a member of [`SET_MEMBERS`] of an item
    /// or a test expectation: under `item`, `test`, or an entry of
    /// `test.items`, and not a key of a map such as `variables`; or of a
    /// member of [`RESULT_SET_MEMBERS`] of an item result.
    fn is_set_member(&self) -> bool {
        let names: Vec<Option<&str>> = self
            .0
            .iter()
            .map(|step| match step {
                Step::Member(name) => Some(name.as_str()),
                Step::Index(_) => None,
            })
            .collect();
        match names.as_slice() {
            [Some("item" | "test"), Some(member)]
            | [Some("test"), Some("items"), Some(_), Some(member)] => SET_MEMBERS.contains(member),
            [
                Some("test"),
                Some("stageRequest"),
                Some("itemResults"),
                None,
                Some(member),
            ] => RESULT_SET_MEMBERS.contains(member),
            _ => false,
        }
    }

    fn index(&self, index: usize) -> Self {
        self.with(Step::Index(index))
    }

    fn with(&self, step: Step) -> Self {
        let mut steps = self.0.clone();
        steps.push(step);
        Location(steps)
    }
}

impl fmt::Display for Location {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (position, step) in self.0.iter().enumerate() {
            match step {
                Step::Member(name) if position == 0 => f.write_str(name)?,
                Step::Member(name) => write!(f, ".{name}")?,
                Step::Index(index) => write!(f, "[{index}]")?,
            }
        }
        Ok(())
    }
}

/// The places of an expectation at which a value of multiple cardinality is
/// stated: an unordered container, which the JSON binding writes as a
/// `list`, as it writes an ordered one.
#[derive(Default)]
pub(crate) struct Unordered(HashSet<Location>);

impl Unordered {
    /// Records that the value at `location` is of multiple cardinality.
    pub(crate) fn insert(&mut self, location: Location) {
        self.0.insert(location);
    }
}

/// Checks `actual` against `expected` at `location`, comparing the values
/// at the places of `unordered` as multisets and recording captures. The
/// error describes the first mismatch found.
pub(crate) fn check(
    expected: &Value,
    actual: Option<&Value>,
    location: &Location,
    unordered: &Unordered,
    captures: &mut Captures,
) -> Result<(), String> {
    if let Some(matcher) = expected.as_object().filter(|object| is_matcher(object)) {
        return check_matcher(matcher, actual, location, unordered, captures);
    }
    let actual = actual.ok_or_else(|| not_reported(location, expected))?;
    let (expected, actual) = (null_or(expected), null_or(actual));
    let (expected, actual): (&Value, &Value) = (&expected, &actual);
    if unordered.0.contains(location)
        && let (Some(expected_list), Some(actual_list)) = (list(expected), list(actual))
    {
        return check_list(expected_list, actual_list, location, captures)
            .then_some(())
            .ok_or_else(|| mismatch(location, expected, actual));
    }
    if let (Some(expected_pair), Some(actual_pair)) = (pair(expected), pair(actual)) {
        return check_pairs(expected_pair, actual_pair)
            .ok_or_else(|| mismatch(location, expected, actual));
    }
    if let (Some(expected_fields), Some(actual_fields)) = (record(expected), record(actual)) {
        return check_record(
            expected_fields,
            actual_fields,
            location,
            unordered,
            captures,
        )
        .map_err(|problem| problem.unwrap_or_else(|| mismatch(location, expected, actual)));
    }
    if let Some(expected_integers) = integers(expected) {
        return (integers(actual) == Some(expected_integers))
            .then_some(())
            .ok_or_else(|| mismatch(location, expected, actual));
    }
    if let Some(expected_lengths) = duration_lengths(expected) {
        return match duration_lengths(actual) {
            Some(actual_lengths)
                if expected_lengths.len() == actual_lengths.len()
                    && expected_lengths
                        .iter()
                        .zip(&actual_lengths)
                        .all(|(a, b)| floats_match(*a, *b)) =>
            {
                Ok(())
            }
            _ => Err(mismatch(location, expected, actual)),
        };
    }
    match (expected, actual) {
        (Value::Object(expected_members), Value::Object(actual_members)) => {
            for (key, expected_member) in expected_members {
                let member_location = location.member(key);
                let actual_member = actual_members.get(key);
                if member_location.is_set_member() {
                    check_set(expected_member, actual_member, &member_location, captures)?;
                } else {
                    check(
                        expected_member,
                        actual_member,
                        &member_location,
                        unordered,
                        captures,
                    )?;
                }
            }
            Ok(())
        }
        (Value::Array(expected_items), Value::Array(actual_items)) => {
            if expected_items.len() != actual_items.len() {
                return Err(mismatch(location, expected, actual));
            }
            for (index, (expected_item, actual_item)) in
                expected_items.iter().zip(actual_items).enumerate()
            {
                check(
                    expected_item,
                    Some(actual_item),
                    &location.index(index),
                    unordered,
                    captures,
                )?;
            }
            Ok(())
        }
        (Value::Number(_), Value::Number(_)) if numbers_match(expected, actual) => Ok(()),
        _ if expected == actual => Ok(()),
        _ => Err(mismatch(location, expected, actual)),
    }
}

/// Replaces every `{"$captured": name}` in an input by the recorded value.
pub(crate) fn substitute(value: &Value, captures: &Captures) -> Result<Value, String> {
    match value {
        Value::Object(object) => {
            if let Some(name) = captured_name(object) {
                return captures
                    .0
                    .get(name)
                    .cloned()
                    .ok_or_else(|| format!("no value was captured as \"{name}\""));
            }
            object
                .iter()
                .map(|(key, member)| Ok((key.clone(), substitute(member, captures)?)))
                .collect::<Result<Map<_, _>, String>>()
                .map(Value::Object)
        }
        Value::Array(items) => items
            .iter()
            .map(|item| substitute(item, captures))
            .collect::<Result<_, _>>()
            .map(Value::Array),
        _ => Ok(value.clone()),
    }
}

/// One step of a [`Location`].
#[derive(Clone, PartialEq, Eq, Hash)]
enum Step {
    Member(String),
    Index(usize),
}

fn is_matcher(object: &Map<String, Value>) -> bool {
    !object.is_empty() && object.keys().all(|key| key.starts_with('$'))
}

fn check_matcher(
    matcher: &Map<String, Value>,
    actual: Option<&Value>,
    location: &Location,
    unordered: &Unordered,
    captures: &mut Captures,
) -> Result<(), String> {
    let actual = actual.ok_or_else(|| {
        not_reported(
            location,
            format_args!("a value matching {}", Value::Object(matcher.clone())),
        )
    })?;
    if let Some(Value::String(name)) = matcher.get("$captured") {
        let recorded = captures
            .0
            .get(name)
            .cloned()
            .ok_or_else(|| format!("{location}: no value was captured as \"{name}\""))?;
        // Each side is checked as the expectation of the other, so that a
        // member either adds, which one check alone passes over, fails.
        check(&recorded, Some(actual), location, unordered, captures)?;
        check(actual, Some(&recorded), location, unordered, captures)?;
    }
    if let Some(range) = matcher.get("$range") {
        let (low, high) = match range.as_array().map(Vec::as_slice) {
            Some([low, high]) => (low.as_f64(), high.as_f64()),
            _ => (None, None),
        };
        let (Some(low), Some(high)) = (low, high) else {
            return Err(format!("{location}: $range must be two numbers"));
        };
        let number = single_number(actual).ok_or_else(|| {
            format!("{location}: expected a single number in [{low}, {high}], reported {actual}")
        })?;
        if !(low..=high).contains(&number) {
            return Err(format!(
                "{location}: expected a number in [{low}, {high}], reported {number}"
            ));
        }
    }
    if let Some(candidates) = matcher.get("$permutationOf") {
        check_permutation(
            candidates,
            matcher.get("$fixed"),
            matcher.contains_key("$reordered"),
            actual,
            location,
        )?;
    }
    if let Some(candidates) = matcher.get("$subsetOf") {
        check_subset(
            candidates,
            matcher.get("$size"),
            matcher.get("$includes"),
            actual,
            location,
        )?;
    }
    if let Some(Value::String(name)) = matcher.get("$capture") {
        captures.0.insert(name.clone(), actual.clone());
    }
    Ok(())
}

fn check_permutation(
    candidates: &Value,
    fixed: Option<&Value>,
    reordered: bool,
    actual: &Value,
    location: &Location,
) -> Result<(), String> {
    let candidates = strings(candidates);
    let reported = identifiers(actual)
        .ok_or_else(|| format!("{location}: expected a list of identifiers, reported {actual}"))?;
    let mut sorted_candidates = candidates.clone();
    let mut sorted_reported = reported.clone();
    sorted_candidates.sort_unstable();
    sorted_reported.sort_unstable();
    if sorted_candidates != sorted_reported {
        return Err(format!(
            "{location}: expected a permutation of {candidates:?}, reported {reported:?}"
        ));
    }
    for identifier in fixed.map_or_default(strings) {
        let authored = candidates
            .iter()
            .position(|candidate| *candidate == identifier);
        let presented = reported
            .iter()
            .position(|candidate| *candidate == identifier);
        if authored != presented {
            return Err(format!(
                "{location}: {identifier} is fixed at position {} of {candidates:?}, reported {reported:?}",
                authored.map_or_else(|| "?".to_owned(), |index| index.to_string())
            ));
        }
    }
    if reordered && reported == candidates {
        return Err(format!(
            "{location}: expected another order than {candidates:?}"
        ));
    }
    Ok(())
}

fn check_subset(
    candidates: &Value,
    size: Option<&Value>,
    includes: Option<&Value>,
    actual: &Value,
    location: &Location,
) -> Result<(), String> {
    let candidates = strings(candidates);
    let reported = identifiers(actual)
        .ok_or_else(|| format!("{location}: expected a list of identifiers, reported {actual}"))?;
    let mut distinct = reported.clone();
    distinct.sort_unstable();
    distinct.dedup();
    if distinct.len() != reported.len() || !reported.iter().all(|item| candidates.contains(item)) {
        return Err(format!(
            "{location}: expected distinct identifiers drawn from {candidates:?}, reported {reported:?}"
        ));
    }
    if let Some(size) = size.and_then(Value::as_u64)
        && u64::try_from(reported.len()).ok() != Some(size)
    {
        return Err(format!(
            "{location}: expected {size} identifiers, reported {reported:?}"
        ));
    }
    for required in includes.map_or_default(strings) {
        if !reported.contains(&required) {
            return Err(format!(
                "{location}: expected {required} among {reported:?}"
            ));
        }
    }
    Ok(())
}

/// Whether two `list` values hold the same values, each as often, in any
/// order: a value of multiple cardinality is an unordered container (QTI
/// 3.0.1 information model, 8.17 `CardinalityEnum`). Each value is compared
/// as the single value of its base type.
fn check_list(
    (expected_type, expected): (&String, &Vec<Value>),
    (actual_type, actual): (&String, &Vec<Value>),
    location: &Location,
    captures: &mut Captures,
) -> bool {
    let single = |items: &[Value]| -> Vec<Value> {
        items
            .iter()
            .map(|item| json!({ "base": { expected_type.as_str(): item } }))
            .collect()
    };
    expected_type == actual_type
        && check_multiset(&single(expected), &single(actual), location, captures)
}

/// Whether each value of `expected` matches a distinct value of `actual`,
/// with none left over, in any order. Values are paired by augmenting
/// paths, which find a pairing whenever one exists, since a match by
/// tolerance or by matcher is not an equivalence; the captures of the
/// pairing found are then recorded.
fn check_multiset(
    expected: &[Value],
    actual: &[Value],
    location: &Location,
    captures: &mut Captures,
) -> bool {
    if expected.len() != actual.len() {
        return false;
    }
    let matches: Vec<Vec<bool>> = expected
        .iter()
        .map(|expected_item| {
            actual
                .iter()
                .map(|actual_item| {
                    check(
                        expected_item,
                        Some(actual_item),
                        location,
                        &Unordered::default(),
                        &mut captures.clone(),
                    )
                    .is_ok()
                })
                .collect()
        })
        .collect();
    let mut partner: Vec<Option<usize>> = vec![None; actual.len()];
    for expected_index in 0..expected.len() {
        let mut visited = vec![false; actual.len()];
        if !augment(expected_index, &matches, &mut partner, &mut visited) {
            return false;
        }
    }
    partner
        .iter()
        .zip(actual)
        .all(|(expected_index, actual_item)| {
            expected_index.is_some_and(|expected_index| {
                check(
                    &expected[expected_index],
                    Some(actual_item),
                    location,
                    &Unordered::default(),
                    captures,
                )
                .is_ok()
            })
        })
}

/// Pairs the expected value `expected_index` with a reported value it
/// matches, moving earlier pairings where that frees one.
fn augment(
    expected_index: usize,
    matches: &[Vec<bool>],
    partner: &mut [Option<usize>],
    visited: &mut [bool],
) -> bool {
    for actual_index in 0..partner.len() {
        if matches[expected_index][actual_index] && !visited[actual_index] {
            visited[actual_index] = true;
            let free = match partner[actual_index] {
                None => true,
                Some(other) => augment(other, matches, partner, visited),
            };
            if free {
                partner[actual_index] = Some(expected_index);
                return true;
            }
        }
    }
    false
}

/// Whether two `pair` contents hold the same pairs, each pair in either
/// order: "The association is undirected so (A,B) and (B,A) are equivalent"
/// (QTI 3.0.1 information model, 8.14 `BaseTypeEnum`).
fn check_pairs(expected: &[Value], actual: &[Value]) -> Option<()> {
    if expected.len() != actual.len() {
        return None;
    }
    let identifiers = |items: &[Value]| -> Option<Vec<String>> {
        let mut identifiers: Vec<String> = items
            .iter()
            .map(|item| item.as_str().map(str::to_owned))
            .collect::<Option<_>>()?;
        identifiers.sort_unstable();
        Some(identifiers)
    };
    match (identifiers(expected), identifiers(actual)) {
        (Some(expected), Some(actual)) => (expected == actual).then_some(()),
        _ => expected
            .iter()
            .zip(actual)
            .try_for_each(|(expected, actual)| {
                check_pairs(expected.as_array()?, actual.as_array()?)
            }),
    }
}

/// Checks the fields of a record by their names, in any order, each as the
/// value it holds: a record holds "a set of independent values each
/// identified by its own identifier" (QTI 3.0.1 information model, 8.17
/// `CardinalityEnum`). A record that lacks a field or has another is
/// `Err(None)`.
fn check_record(
    expected: &[Value],
    actual: &[Value],
    location: &Location,
    unordered: &Unordered,
    captures: &mut Captures,
) -> Result<(), Option<String>> {
    if expected.len() != actual.len() {
        return Err(None);
    }
    for field in expected {
        let (name, value) = field_value(field).ok_or(None)?;
        let (_, reported) = actual
            .iter()
            .filter_map(field_value)
            .find(|(candidate, _)| *candidate == name)
            .ok_or(None)?;
        check(
            &value,
            Some(&reported),
            &location.member(name),
            unordered,
            captures,
        )
        .map_err(Some)?;
    }
    Ok(())
}

fn check_set(
    expected: &Value,
    actual: Option<&Value>,
    location: &Location,
    captures: &mut Captures,
) -> Result<(), String> {
    let actual = actual.ok_or_else(|| not_reported(location, expected))?;
    match (expected.as_array(), actual.as_array()) {
        (Some(expected_items), Some(actual_items))
            if check_multiset(expected_items, actual_items, location, captures) =>
        {
            Ok(())
        }
        _ => Err(mismatch(location, expected, actual)),
    }
}

fn numbers_match(expected: &Value, actual: &Value) -> bool {
    match (expected.as_f64(), actual.as_f64()) {
        (Some(a), Some(b)) => floats_match(a, b),
        _ => false,
    }
}

fn floats_match(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * 1f64.max(a.abs()).max(b.abs())
}

fn captured_name(object: &Map<String, Value>) -> Option<&str> {
    match object.get("$captured") {
        Some(Value::String(name)) if object.len() == 1 => Some(name),
        _ => None,
    }
}

fn mismatch(location: &Location, expected: &Value, actual: &Value) -> String {
    format!("{location}: expected {expected}, reported {actual}")
}

fn not_reported(location: &Location, expected: impl fmt::Display) -> String {
    format!("{location}: expected {expected}, but it was not reported")
}

#[cfg(test)]
mod tests;
