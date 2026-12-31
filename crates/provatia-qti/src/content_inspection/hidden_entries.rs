//! The entries of a mapping that no answer reaches. An answer is mapped by the
//! first entry that matches it (interpretation INT-159 of the conformance
//! suite), so that an entry for a word in any case takes every answer from one
//! for the same word in its exact case after it. QTI does not forbid it, and an
//! author learns of it here.

use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap};

use crate::item::AssessmentItem;
use crate::simple_types::Identifier;
use crate::variable_value::{MatchKey, Single, case_folded};
use crate::variables::ResponseDeclaration;

/// The entries that no answer reaches in the mapping of a response variable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HiddenEntries {
    /// The response variable.
    pub variable: Identifier,
    /// The key of each such entry, as written, in document order.
    pub keys: Vec<String>,
}

impl AssessmentItem {
    /// The response variables, in document order, whose mapping holds entries
    /// that no answer reaches: an entry before each matches every answer that
    /// it matches, and gives another value.
    #[must_use]
    pub fn hidden_entries(&self) -> Vec<HiddenEntries> {
        self.response_declarations
            .iter()
            .filter_map(|declaration| {
                let keys = hidden_keys(declaration);
                (!keys.is_empty()).then(|| HiddenEntries {
                    variable: declaration.identifier.clone(),
                    keys,
                })
            })
            .collect()
    }
}

/// The key of each entry of the mapping of `declaration` that no answer
/// reaches.
fn hidden_keys(declaration: &ResponseDeclaration) -> Vec<String> {
    let (Some(mapping), Some(base_type)) = (&declaration.mapping, declaration.base_type) else {
        return Vec::new();
    };
    // Reading rejects a key that is no value of the base type.
    let entries: Vec<_> = mapping
        .entries
        .iter()
        .filter_map(|entry| Some((entry, Single::parse(base_type, &entry.map_key).ok()?)))
        .collect();
    // What the entries that an answer reaches give: those of one value, and
    // those of a text in any case.
    let mut of_value: BTreeMap<MatchKey<'_>, f64> = BTreeMap::new();
    let mut of_text: HashMap<String, f64> = HashMap::new();
    let mut hidden = Vec::new();
    for (entry, key) in &entries {
        let Some(value) = key.match_key() else {
            continue;
        };
        let given = *entry.mapped_value.value();
        let folded = match key {
            Single::String(text) => Some(case_folded(text)),
            _ => None,
        };
        // A text without letters is the same in any case.
        let is_one_value = folded.as_ref().is_none_or(|text| {
            let asks_for_case = entry.case_sensitive.as_ref();
            asks_for_case.is_some_and(|asks| *asks.value()) && text.contains(char::is_alphabetic)
        });
        let of_any_case = folded.as_ref().and_then(|text| of_text.get(text));
        let before = if is_one_value {
            of_value.get(&value).or(of_any_case)
        } else {
            of_any_case
        };
        match (before, folded) {
            (Some(before), _) if before.partial_cmp(&given).is_some_and(Ordering::is_eq) => {}
            (Some(_), _) => hidden.push(entry.map_key.clone()),
            (None, Some(text)) if !is_one_value => {
                of_text.insert(text, given);
            }
            (None, _) => {
                of_value.insert(value, given);
            }
        }
    }
    hidden
}
