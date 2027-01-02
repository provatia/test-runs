//! The entries of a lookup table that no number reaches. QTI takes the first
//! entry that matches a number, so that a table of lower bounds which begins
//! with the lowest gives every number it matches the value of its first entry.
//! QTI does not forbid it, and an author learns of it here.

use std::collections::HashMap;

use crate::variables::{InterpolationTableEntry, LookupTable};

impl LookupTable {
    /// The source value, as written, of each entry that no number reaches, in
    /// document order: an entry before it matches every number that it
    /// matches, and gives another value.
    pub(super) fn unreached_entries(&self) -> Vec<String> {
        match self {
            Self::MatchTable(table) => {
                let mut first = HashMap::new();
                let entries = table.entries.iter().filter(|entry| {
                    let target = &entry.target_value;
                    first.entry(entry.source_value.value()).or_insert(target) != &target
                });
                entries
                    .map(|entry| entry.source_value.text().to_owned())
                    .collect()
            }
            Self::InterpolationTable(table) => {
                // Each entry that matches a number which none before it does,
                // and so begins below them all.
                let mut reached: Vec<&InterpolationTableEntry> = Vec::new();
                let entries = table.entries.iter().filter(|entry| {
                    let from = beginning(entry);
                    let first = reached.partition_point(|before| from < beginning(before));
                    if let Some(before) = reached.get(first) {
                        before.target_value != entry.target_value
                    } else {
                        reached.push(entry);
                        false
                    }
                });
                entries
                    .map(|entry| entry.source_value.text().to_owned())
                    .collect()
            }
        }
    }
}

/// Where the numbers that `entry` matches begin: its bound, and whether it
/// leaves that out. Not a number matches none, as infinity left out does.
pub(super) fn beginning(entry: &InterpolationTableEntry) -> (f64, bool) {
    let bound = *entry.source_value.value();
    let includes = entry.include_boundary.as_ref();
    (
        bound.min(f64::INFINITY),
        bound.is_nan() || includes.is_some_and(|includes| !includes.value()),
    )
}
