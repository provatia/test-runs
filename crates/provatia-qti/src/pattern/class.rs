//! The sets of characters that the escapes of Appendix F, section F.1.1,
//! and its wildcard identify.

use std::collections::BTreeMap;
use std::sync::{Arc, LazyLock};

use regex_syntax::hir::{Class, Hir, HirKind};

use super::CharacterClass;
use super::block::BLOCKS;
use super::name::{BASE_CHAR, COMBINING_CHAR, DIGIT, EXTENDER, IDEOGRAPHIC};

/// The characters from `first` to `last`, inclusive.
pub(super) fn range(first: char, last: char) -> CharacterClass {
    CharacterClass::of(&[(first, last)])
}

/// The wildcard `.`, which is `[^\n\r]`.
pub(super) fn wildcard() -> CharacterClass {
    CharacterClass::of(&[('\n', '\n'), ('\r', '\r')]).complement()
}

/// The multi-character escapes, by their letter. A pattern of 10,000
/// characters may hold an escape 5,000 times, so each set is built once, and
/// shared.
static MULTI_CHARACTER: LazyLock<BTreeMap<char, CharacterClass>> = LazyLock::new(|| {
    let nd = general_category("Nd");
    [
        ('s', 'S', spaces()),
        ('i', 'I', name_start()),
        ('c', 'C', name()),
        ('d', 'D', nd),
        ('w', 'W', word()),
    ]
    .into_iter()
    .flat_map(|(letter, complement, set)| [(complement, set.clone().complement()), (letter, set)])
    .collect()
});

/// The general categories of Appendix F's productions [28] to [35], by
/// name, each built once.
static CATEGORIES: LazyLock<BTreeMap<&str, CharacterClass>> = LazyLock::new(|| {
    [
        "L", "Lu", "Ll", "Lt", "Lm", "Lo", "M", "Mn", "Mc", "Me", "N", "Nd", "Nl", "No", "P", "Pc",
        "Pd", "Ps", "Pe", "Pi", "Pf", "Po", "Z", "Zs", "Zl", "Zp", "S", "Sm", "Sc", "Sk", "So",
        "C", "Cc", "Cf", "Co", "Cn",
    ]
    .into_iter()
    .map(|name| (name, general_category(name)))
    .collect()
});

/// The multi-character escape `\letter`, or `None` when no such escape
/// exists.
pub(super) fn multi_character(letter: char) -> Option<CharacterClass> {
    MULTI_CHARACTER.get(&letter).cloned()
}

/// The characters of the general category `name`, or `None` when Appendix
/// F's productions [28] to [35] do not name it.
pub(super) fn category(name: &str) -> Option<CharacterClass> {
    CATEGORIES.get(name).cloned()
}

/// The characters of the block `name`, or `None` when Appendix F's table
/// does not recognise it.
pub(super) fn block(name: &str) -> Option<CharacterClass> {
    let ranges: Vec<(char, char)> = BLOCKS
        .iter()
        .filter(|(block, _, _)| *block == name)
        .map(|&(_, first, last)| (first, last))
        .collect();
    (!ranges.is_empty()).then(|| CharacterClass::of(&ranges))
}

/// `\s`, which is `[#x20\t\n\r]`.
fn spaces() -> CharacterClass {
    CharacterClass::of(&[(' ', ' '), ('\t', '\n'), ('\r', '\r')])
}

/// `\i`: `Letter | '_' | ':'`, where `Letter` is `BaseChar | Ideographic`.
fn name_start() -> CharacterClass {
    CharacterClass::of(BASE_CHAR)
        .union(&CharacterClass::of(IDEOGRAPHIC))
        .union(&CharacterClass::of(&[('_', '_'), (':', ':')]))
}

/// `\c`: `NameChar`, which is `Letter | Digit | '.' | '-' | '_' | ':' |
/// CombiningChar | Extender`.
fn name() -> CharacterClass {
    name_start()
        .union(&CharacterClass::of(DIGIT))
        .union(&CharacterClass::of(&[('.', '.'), ('-', '-')]))
        .union(&CharacterClass::of(COMBINING_CHAR))
        .union(&CharacterClass::of(EXTENDER))
}

/// `\w`, which is `[#x0000-#x10FFFF]-[\p{P}\p{Z}\p{C}]`.
fn word() -> CharacterClass {
    ["P", "Z", "C"]
        .into_iter()
        .fold(range('\0', char::MAX), |set, category| {
            set.difference(&general_category(category))
        })
}

/// The characters of the general category `name` in `regex_syntax`'s
/// tables.
fn general_category(name: &str) -> CharacterClass {
    // The complement is parsed: `regex_syntax` returns a category of one
    // character, such as `Zl`, as a literal, and its complement as a class.
    // Each name Appendix F allows is a General_Category value of those
    // tables, as the test `every_category_of_appendix_f_has_characters`
    // shows, so no category is lost to the empty set.
    match regex_syntax::parse(&format!(r"\P{{{name}}}")).map(Hir::into_kind) {
        Ok(HirKind::Class(Class::Unicode(set))) => CharacterClass(Arc::new(set)).complement(),
        _ => CharacterClass::of(&[]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_category_of_appendix_f_has_characters() {
        for (name, set) in CATEGORIES.iter() {
            assert!(set.ranges().next().is_some(), "{name} has characters");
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
        let ranges: Vec<(char, char)> = specials.ranges().collect();
        assert_eq!(ranges, [('\u{FEFF}', '\u{FEFF}'), ('\u{FFF0}', '\u{FFFD}')]);
        assert_eq!(block("basiclatin"), None);
    }
}
