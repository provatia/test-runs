//! What a fixture states in place of a value that an implementation chooses
//! at random, by the Random choices section of `conformance/README.md`.

use std::collections::BTreeSet;

use serde::Deserialize;
use serde_json::Value;

use super::super::value::single_number;

/// The properties that every valid random choice has, with the members the
/// JSON Schema of runtime fixtures describes.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Matcher {
    #[serde(rename = "$capture")]
    pub(super) capture: Option<String>,
    #[serde(rename = "$captured")]
    pub(super) captured: Option<String>,
    #[serde(rename = "$range")]
    range: Option<(f64, f64)>,
    #[serde(rename = "$permutationOf")]
    permutation_of: Option<Vec<String>>,
    #[serde(default, rename = "$fixed")]
    fixed: Vec<String>,
    #[serde(default, rename = "$reordered")]
    reordered: bool,
    #[serde(rename = "$subsetOf")]
    subset_of: Option<Vec<String>>,
    #[serde(rename = "$size")]
    size: Option<usize>,
    #[serde(default, rename = "$includes")]
    includes: Vec<String>,
}

impl Matcher {
    /// The matcher `value` writes: an object whose members begin with `$`.
    pub(super) fn read(value: &Value) -> Option<Result<Self, String>> {
        value
            .as_object()
            .filter(|object| !object.is_empty() && object.keys().all(|key| key.starts_with('$')))?;
        Some(Self::deserialize(value).map_err(|error| format!("cannot read the matcher: {error}")))
    }

    /// Checks what is stated of the choice itself; the error describes what
    /// `actual` lacks.
    pub(super) fn check(&self, actual: &Value) -> Result<(), String> {
        if let Some((low, high)) = self.range {
            let number = single_number(actual).ok_or_else(|| {
                format!("expected a single number in [{low}, {high}], reported {actual}")
            })?;
            if !(low..=high).contains(&number) {
                return Err(format!(
                    "expected a number in [{low}, {high}], reported {number}"
                ));
            }
        }
        if let Some(candidates) = &self.permutation_of {
            self.check_permutation(candidates, &reported_identifiers(actual)?)?;
        }
        if let Some(candidates) = &self.subset_of {
            self.check_subset(candidates, &reported_identifiers(actual)?)?;
        }
        Ok(())
    }

    fn check_permutation(&self, candidates: &[String], reported: &[String]) -> Result<(), String> {
        let sorted = |identifiers: &[String]| {
            let mut identifiers = identifiers.to_vec();
            identifiers.sort_unstable();
            identifiers
        };
        if sorted(candidates) != sorted(reported) {
            return Err(format!(
                "expected a permutation of {candidates:?}, reported {reported:?}"
            ));
        }
        for identifier in &self.fixed {
            let place =
                |identifiers: &[String]| identifiers.iter().position(|other| other == identifier);
            let authored = place(candidates);
            if authored.is_none() || place(reported) != authored {
                return Err(format!(
                    "expected {identifier} in its place of {candidates:?}, reported {reported:?}"
                ));
            }
        }
        if self.reordered && reported == candidates {
            return Err(format!("expected another order than {candidates:?}"));
        }
        Ok(())
    }

    fn check_subset(&self, candidates: &[String], reported: &[String]) -> Result<(), String> {
        let distinct: BTreeSet<_> = reported.iter().collect();
        if distinct.len() != reported.len()
            || !reported
                .iter()
                .all(|identifier| candidates.contains(identifier))
        {
            return Err(format!(
                "expected distinct identifiers drawn from {candidates:?}, reported {reported:?}"
            ));
        }
        let places = reported
            .iter()
            .map(|identifier| candidates.iter().position(|other| other == identifier));
        if !places.is_sorted() {
            return Err(format!(
                "expected the order of {candidates:?}, reported {reported:?}"
            ));
        }
        if let Some(size) = self.size.filter(|size| *size != reported.len()) {
            return Err(format!(
                "expected {size} identifiers, reported {reported:?}"
            ));
        }
        match self
            .includes
            .iter()
            .find(|required| !reported.contains(required))
        {
            Some(required) => Err(format!("expected {required} among {reported:?}")),
            None => Ok(()),
        }
    }
}

fn reported_identifiers(actual: &Value) -> Result<Vec<String>, String> {
    actual
        .as_array()
        .and_then(|items| {
            items
                .iter()
                .map(|item| item.as_str().map(str::to_owned))
                .collect()
        })
        .ok_or_else(|| format!("expected a list of identifiers, reported {actual}"))
}
