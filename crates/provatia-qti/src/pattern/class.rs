//! The sets of characters that the escapes of Appendix F, section F.1.1,
//! and its wildcard identify, each a set of XML characters, the only ones
//! Appendix F identifies.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use regex_syntax::hir::{Class, ClassUnicode, ClassUnicodeRange, Hir, HirKind};

use super::block::BLOCKS;
use crate::xml;

/// The XML characters of `ranges`, each from its first to its last.
pub(super) fn set(ranges: &[(char, char)]) -> ClassUnicode {
    let mut set = unicode(ranges);
    set.intersect(&unicode(&xml::CHARACTERS));
    set
}

/// The XML characters that `set` does not hold.
pub(super) fn complement(set: &ClassUnicode) -> ClassUnicode {
    let mut others = unicode(&xml::CHARACTERS);
    others.difference(set);
    others
}

fn unicode(ranges: &[(char, char)]) -> ClassUnicode {
    let ranges = ranges.iter();
    ClassUnicode::new(ranges.map(|&(first, last)| ClassUnicodeRange::new(first, last)))
}

/// The multi-character escapes of one lowercase letter, by that letter. A
/// pattern of 10,000 characters may hold an escape 5,000 times, so each set
/// is built once.
static MULTI_CHARACTER: LazyLock<BTreeMap<char, ClassUnicode>> = LazyLock::new(|| {
    let name_start = [&xml::NAME_START[..], &[(':', ':')]].concat();
    let name = [&name_start[..], &xml::NAME_CONTINUATION].concat();
    // `[#x0000-#x10FFFF]-[\p{P}\p{Z}\p{C}]`.
    let mut word = set(&xml::CHARACTERS);
    for category in ["P", "Z", "C"] {
        word.difference(&general_category(category));
    }
    BTreeMap::from([
        ('s', set(&[(' ', ' '), ('\t', '\n'), ('\r', '\r')])),
        ('i', set(&name_start)),
        ('c', set(&name)),
        ('d', general_category("Nd")),
        ('w', word),
    ])
});

/// The general categories of Appendix F's productions [28] to [35], by
/// name, each built once.
static CATEGORIES: LazyLock<BTreeMap<&str, ClassUnicode>> = LazyLock::new(|| {
    [
        "L", "Lu", "Ll", "Lt", "Lm", "Lo", "M", "Mn", "Mc", "Me", "N", "Nd", "Nl", "No", "P", "Pc",
        "Pd", "Ps", "Pe", "Pi", "Pf", "Po", "Z", "Zs", "Zl", "Zp", "S", "Sm", "Sc", "Sk", "So",
        "C", "Cc", "Cf", "Co", "Cn",
    ]
    .into_iter()
    .map(|name| (name, general_category(name)))
    .collect()
});

/// The multi-character escape `\letter` of a lowercase letter, or `None`
/// when no such escape exists.
pub(super) fn multi_character(letter: char) -> Option<ClassUnicode> {
    MULTI_CHARACTER.get(&letter).cloned()
}

/// The characters of the general category `name`, or `None` when Appendix
/// F's productions [28] to [35] do not name it.
pub(super) fn category(name: &str) -> Option<ClassUnicode> {
    CATEGORIES.get(name).cloned()
}

/// The characters of the block `name`, or `None` when Appendix F's table
/// does not recognise it.
pub(super) fn block(name: &str) -> Option<ClassUnicode> {
    let ranges: Vec<(char, char)> = BLOCKS
        .iter()
        .filter(|(block, _, _)| *block == name)
        .map(|&(_, first, last)| (first, last))
        .collect();
    (!ranges.is_empty()).then(|| set(&ranges))
}

/// The characters of the general category `name` in `regex_syntax`'s
/// tables.
fn general_category(name: &str) -> ClassUnicode {
    // The complement is parsed: `regex_syntax` returns a category of one
    // character, such as `Zl`, as a literal, and its complement as a class.
    // Each name Appendix F allows is a General_Category value of those
    // tables, as the test `every_category_of_appendix_f_has_characters`
    // shows, so no category is lost to the empty set.
    match regex_syntax::parse(&format!(r"\P{{{name}}}")).map(Hir::into_kind) {
        Ok(HirKind::Class(Class::Unicode(others))) => complement(&others),
        _ => ClassUnicode::empty(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_category_of_appendix_f_has_characters() {
        for (name, set) in CATEGORIES.iter() {
            assert!(!set.ranges().is_empty(), "{name} has characters");
        }
    }

    #[test]
    fn names_outside_the_productions_are_no_category() {
        for name in ["", "X", "Lx", "Cs", "Lul", "lu", "Letter"] {
            assert_eq!(category(name), None, "{name}");
        }
    }

    #[test]
    fn a_block_with_two_rows_holds_both() {
        let specials = block("Specials").expect("Appendix F recognises Specials");
        let ranges = [('\u{FEFF}', '\u{FEFF}'), ('\u{FFF0}', '\u{FFFD}')];
        assert_eq!(specials, set(&ranges));
        assert_eq!(block("basiclatin"), None);
    }
}
