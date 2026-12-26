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

/// `set`, and the XML characters that it does not hold. Building the second
/// takes longer than reading the escape that names it, so each is built once.
fn both(set: ClassUnicode) -> [ClassUnicode; 2] {
    let others = complement(&set);
    [set, others]
}

fn unicode(ranges: &[(char, char)]) -> ClassUnicode {
    let ranges = ranges.iter();
    ClassUnicode::new(ranges.map(|&(first, last)| ClassUnicodeRange::new(first, last)))
}

/// The multi-character escapes of one lowercase letter, by that letter, each
/// with its complement.
static MULTI_CHARACTER: LazyLock<BTreeMap<char, [ClassUnicode; 2]>> = LazyLock::new(|| {
    let name_start = [&xml::NAME_START[..], &[(':', ':')]].concat();
    let name = [&name_start[..], &xml::NAME_CONTINUATION].concat();
    // `[#x0000-#x10FFFF]-[\p{P}\p{Z}\p{C}]`.
    let mut word = set(&xml::CHARACTERS);
    for category in ["P", "Z", "C"] {
        word.difference(&general_category(category));
    }
    BTreeMap::from([
        ('s', both(set(&[(' ', ' '), ('\t', '\n'), ('\r', '\r')]))),
        ('i', both(set(&name_start))),
        ('c', both(set(&name))),
        ('d', both(general_category("Nd"))),
        ('w', both(word)),
    ])
});

/// The general categories of Appendix F's productions \[28\] to \[35\], by
/// name, each with its complement.
static CATEGORIES: LazyLock<BTreeMap<&str, [ClassUnicode; 2]>> = LazyLock::new(|| {
    [
        "L", "Lu", "Ll", "Lt", "Lm", "Lo", "M", "Mn", "Mc", "Me", "N", "Nd", "Nl", "No", "P", "Pc",
        "Pd", "Ps", "Pe", "Pi", "Pf", "Po", "Z", "Zs", "Zl", "Zp", "S", "Sm", "Sc", "Sk", "So",
        "C", "Cc", "Cf", "Co", "Cn",
    ]
    .into_iter()
    .map(|name| (name, both(general_category(name))))
    .collect()
});

/// The blocks of Appendix F's table, by name, each with its complement.
static BLOCK_SETS: LazyLock<BTreeMap<&str, [ClassUnicode; 2]>> = LazyLock::new(|| {
    let mut ranges: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for &(name, first, last) in BLOCKS {
        ranges.entry(name).or_default().push((first, last));
    }
    let sets = ranges.into_iter();
    sets.map(|(name, ranges)| (name, both(set(&ranges))))
        .collect()
});

/// The multi-character escape `\letter` of a lowercase letter, with its
/// complement, that of the uppercase one, or `None` when no such escape
/// exists.
pub(super) fn multi_character(letter: char) -> Option<&'static [ClassUnicode; 2]> {
    MULTI_CHARACTER.get(&letter)
}

/// The characters of the general category `name`, and the others, or `None`
/// when Appendix F's productions \[28\] to \[35\] do not name it.
pub(super) fn category(name: &str) -> Option<&'static [ClassUnicode; 2]> {
    CATEGORIES.get(name)
}

/// The characters of the block `name`, and the others, or `None` when
/// Appendix F's table does not recognise it.
pub(super) fn block(name: &str) -> Option<&'static [ClassUnicode; 2]> {
    BLOCK_SETS.get(name)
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
        for (name, [set, _]) in CATEGORIES.iter() {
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
        let [specials, _] = block("Specials").expect("Appendix F recognises Specials");
        let ranges = [('\u{FEFF}', '\u{FEFF}'), ('\u{FFF0}', '\u{FFFD}')];
        assert_eq!(*specials, set(&ranges));
        assert_eq!(block("basiclatin"), None);
    }
}
