//! The work one run of template, response, or outcome processing may do.

use std::cell::Cell;

use provatia_qti::{Single, VariableValue};

/// The work one run may do, in units: each expression evaluated takes 1, and
/// the [`units`] of the value it gives and of each variable that an attribute
/// of it names; a pattern matched, the bytes of its string times the
/// pattern's positions; a mapping, its entries, or the corners of its areas,
/// times the values it maps; `qti-inside`, the corners of its area times the
/// points; and `qti-contains` of ordered containers, the product of their
/// sizes. In a release build, `(a{1,999})*b` matched against 2,000 bytes of
/// `a` in a `qti-repeat` took 1.36 s for 100 rounds without this bound; with
/// it, 2 rounds took 25 to 27 ms, and 65,536 rounds stopped after 27 ms
/// (interpretation INT-054).
///
/// The most a run took was 3,340 units over the runtime fixtures, 3,066 over
/// the scripts of the reference simulations, and 410 over the items of
/// 1EdTech's `qti-examples` given their right answers; with 10,000
/// characters typed in every text field, 12,561.
pub(super) const MAX_WORK: u64 = 5_000_000;

/// The bytes of text that copying or comparing takes one unit for.
const TEXT_BYTES_PER_UNIT: usize = 16;

/// The work left to one run of processing, of the [`MAX_WORK`] it starts
/// with: once an expression would take more than is left, the work is
/// spent, and every expression evaluated after is NULL.
#[derive(Debug)]
pub(crate) struct Work(Cell<Option<u64>>);

impl Work {
    /// The work of a run that has done none.
    pub(crate) fn new() -> Self {
        Self(Cell::new(Some(MAX_WORK)))
    }

    /// Whether the run has spent its work, so that it stops.
    pub(crate) fn spent(&self) -> bool {
        self.0.get().is_none()
    }

    /// Takes `units` from the work left, or spends it all and returns
    /// false when less is left.
    pub(crate) fn spend(&self, units: usize) -> bool {
        let units = u64::try_from(units).unwrap_or(u64::MAX);
        let left = self.0.get().and_then(|left| left.checked_sub(units));
        self.0.set(left);
        left.is_some()
    }
}

/// The units copying `value` takes: 1 for each value of a container or
/// field of a record, and 1 for each [`TEXT_BYTES_PER_UNIT`] of its text,
/// so that no run builds more text than its work allows, however often a
/// `qti-repeat` repeats one long string.
pub(super) fn units(value: &VariableValue) -> usize {
    let text: usize = value.singles().map(text_bytes).sum();
    let values = match value {
        VariableValue::Null | VariableValue::Single(_) => 0,
        _ => value.singles().count(),
    };
    values.saturating_add(text / TEXT_BYTES_PER_UNIT)
}

/// The bytes of the text `single` holds.
fn text_bytes(single: &Single) -> usize {
    match single {
        Single::String(text) | Single::Uri(text) => text.len(),
        Single::Identifier(identifier) => identifier.as_str().len(),
        Single::Pair(pair) | Single::DirectedPair(pair) => {
            pair.first.as_str().len() + pair.second.as_str().len()
        }
        Single::File(file) => file.reference.len() + file.name.as_ref().map_or(0, String::len),
        Single::Boolean(_)
        | Single::Duration(_)
        | Single::Float(_)
        | Single::Integer(_)
        | Single::Point(_) => 0,
    }
}

#[cfg(test)]
mod tests {
    use provatia_qti::{File, Identifier, Pair};

    use super::*;

    /// Counted otherwise, the names of an item's pairs and files could spend
    /// the work of a run that is within it, and leave the item unscored.
    #[test]
    fn text_takes_the_same_work_in_a_string_a_pair_and_a_file() {
        let part = "a".repeat(800);
        let identifier = || Identifier::from_xml(&part).expect("an identifier");
        let string = Single::String(part.repeat(2));
        let pair = Single::Pair(Pair {
            first: identifier(),
            second: identifier(),
        });
        let file = Single::File(File {
            reference: part.clone(),
            media_type: "text/plain".parse().expect("a media type"),
            name: Some(part.clone()),
        });
        for value in [string, pair, file] {
            assert_eq!(units(&VariableValue::Single(value)), 100);
        }
    }
}
