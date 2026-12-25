//! The regular expressions of XML Schema Part 2: Datatypes (Second
//! Edition), Appendix F (<https://www.w3.org/TR/xmlschema-2/#regexs>), in
//! which a schema's pattern facets, `qti-pattern-match`, and the
//! `pattern-mask` attribute are written, read into a tree that a matcher is
//! built from.
//!
//! The grammar is read here, so that a construct of another dialect, such
//! as a lazy quantifier or `\b`, is rejected rather than given that
//! dialect's meaning, and `^` and `$` are normal characters, as production
//! \[10\] makes them, rather than anchors. `\p{..}` takes its general
//! categories from `regex_syntax`'s tables, of a later Unicode version than
//! the 3.1 that Appendix F cites, which Appendix F encourages implementors to
//! support (interpretation INT-050). `regex_syntax` has no block property,
//! so a block escape takes the ranges of Appendix F's own table, and `\i`
//! and `\c` take those of the XML 1.0 character classes Appendix F names.

mod block;
mod class;
mod name;
mod parse;

use std::str::FromStr;
use std::sync::Arc;

use regex_syntax::hir::{ClassUnicode, ClassUnicodeRange};
use thiserror::Error;

use crate::xml;

use parse::{MAX_CHARACTERS, MAX_NESTING};

/// A regular expression of Appendix F, as a tree: the language it denotes
/// is the set of whole strings it matches, since Appendix F anchors every
/// regular expression at both ends.
///
/// ```
/// use provatia_qti::RegularExpression;
///
/// let expression: RegularExpression = "[0-9]{4}".parse()?;
/// let RegularExpression::Repeat { expression: digit, min: 4, max: Some(4) } = expression else {
///     panic!("a counted repetition");
/// };
/// let RegularExpression::Class(digits) = *digit else {
///     panic!("a character class");
/// };
/// assert_eq!(digits.ranges().collect::<Vec<_>>(), [('0', '9')]);
///
/// let error = "a**".parse::<RegularExpression>().expect_err("* quantifies nothing");
/// assert_eq!(error.to_string(), "the pattern breaks the syntax of XML Schema regular expressions at character offset 2");
/// # Ok::<(), provatia_qti::RegularExpressionError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegularExpression {
    /// One character of the class: a normal character, a character class
    /// escape or expression, or the wildcard `.`.
    Class(CharacterClass),
    /// The pieces of a branch, matched one after another; none, the empty
    /// string. A branch of one piece is that piece.
    Sequence(Vec<RegularExpression>),
    /// The branches of a regular expression, at least two, any one of which
    /// matches.
    Choice(Vec<RegularExpression>),
    /// An atom with a quantifier.
    Repeat {
        /// The atom: a class, or the expression of a group.
        expression: Box<RegularExpression>,
        /// The least number of times it is matched.
        min: u32,
        /// The greatest, never less than `min`, or `None` when the
        /// repetition has no end.
        max: Option<u32>,
    },
}

impl FromStr for RegularExpression {
    type Err = RegularExpressionError;

    /// Reads `source`, failing at the first character that breaks Appendix
    /// F's grammar or a bound on the tree.
    fn from_str(source: &str) -> Result<Self, Self::Err> {
        parse::parse(source)
    }
}

/// A set of characters, which a character class identifies.
///
/// Appendix F identifies XML characters only: a negative character group
/// "contains all XML characters that are not" in its group. A set here
/// spans every Unicode scalar value instead, so that a complement holds the
/// other characters too; the two agree on a string of XML characters, which
/// a document's attribute values are, and [`CharacterClass::within_xml`]
/// gives a set as Appendix F identifies it, for a string that may hold
/// other characters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CharacterClass(Arc<ClassUnicode>);

impl CharacterClass {
    /// The set's characters, as ranges from the first to the last
    /// character, inclusive, in ascending order, none overlapping or
    /// adjacent to another.
    pub fn ranges(&self) -> impl Iterator<Item = (char, char)> + '_ {
        self.0.iter().map(|range| (range.start(), range.end()))
    }

    /// The XML characters of the set: production \[2\] `Char` of XML 1.0
    /// (Second Edition), which Appendix F cites.
    #[must_use]
    pub fn within_xml(&self) -> CharacterClass {
        let mut set = self.clone();
        Arc::make_mut(&mut set.0).intersect(&CharacterClass::of(&xml::CHARACTERS).0);
        set
    }

    /// The characters of `ranges`, each from its first to its last
    /// character.
    fn of(ranges: &[(char, char)]) -> CharacterClass {
        CharacterClass(Arc::new(ClassUnicode::new(
            ranges
                .iter()
                .map(|&(first, last)| ClassUnicodeRange::new(first, last)),
        )))
    }

    /// The characters of `self` and of `other`.
    fn union(mut self, other: &CharacterClass) -> CharacterClass {
        Arc::make_mut(&mut self.0).union(&other.0);
        self
    }

    /// The characters of `self` that are not in `other`.
    fn difference(mut self, other: &CharacterClass) -> CharacterClass {
        Arc::make_mut(&mut self.0).difference(&other.0);
        self
    }

    /// The characters not in `self`.
    fn complement(mut self) -> CharacterClass {
        Arc::make_mut(&mut self.0).negate();
        self
    }
}

/// Why a text is not a regular expression this module reads, the first
/// reason found: its syntax, or a bound on the tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum RegularExpressionError {
    /// A character breaks Appendix F's grammar.
    #[error(
        "the pattern breaks the syntax of XML Schema regular expressions at character offset {position}"
    )]
    Syntax {
        /// The character's offset in characters from the text's start; the
        /// text's length when the text ends early.
        position: usize,
    },
    /// The text is longer than 10,000 characters.
    #[error("the pattern is longer than {} characters", MAX_CHARACTERS)]
    Length,
    /// Groups and character class subtractions nest deeper than 32 levels.
    /// The reader recurses once for each level, so this bounds the stack it
    /// takes and the depth of the tree.
    #[error(
        "the pattern nests groups and class subtractions deeper than {} levels",
        MAX_NESTING
    )]
    Nesting,
    /// A quantifier's count exceeds `u32::MAX`, the greatest a
    /// [`RegularExpression::Repeat`] holds.
    #[error("a quantifier of the pattern counts beyond {}", u32::MAX)]
    Count,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(source: &str) -> RegularExpression {
        source.parse().expect("the pattern is read")
    }

    fn failure(source: &str) -> RegularExpressionError {
        match source.parse::<RegularExpression>() {
            Ok(_) => panic!("{source} is rejected"),
            Err(error) => error,
        }
    }

    /// The class of the pattern `source`, one character class.
    fn class(source: &str) -> CharacterClass {
        match read(source) {
            RegularExpression::Class(class) => class,
            other => panic!("{source} is one character class, not {other:?}"),
        }
    }

    /// Asserts that the class of each pattern holds the characters of the
    /// first string of its case and none of the second.
    fn assert_classes(cases: &[(&str, &str, &str)]) {
        for (source, members, others) in cases {
            let class = class(source).within_xml();
            let holds = |character: char| {
                class
                    .ranges()
                    .any(|(first, last)| (first..=last).contains(&character))
            };
            for character in members.chars() {
                assert!(holds(character), "{source} holds {character:?}");
            }
            for character in others.chars() {
                assert!(!holds(character), "{source} does not hold {character:?}");
            }
        }
    }

    fn character(character: char) -> RegularExpression {
        RegularExpression::Class(CharacterClass::of(&[(character, character)]))
    }

    fn repeat(expression: RegularExpression, min: u32, max: Option<u32>) -> RegularExpression {
        RegularExpression::Repeat {
            expression: Box::new(expression),
            min,
            max,
        }
    }

    #[test]
    fn branches_pieces_and_groups_form_the_tree() {
        use RegularExpression::{Choice, Sequence};
        let cases = [
            ("", Sequence(vec![])),
            ("a", character('a')),
            ("ab", Sequence(vec![character('a'), character('b')])),
            ("a|", Choice(vec![character('a'), Sequence(vec![])])),
            (
                "a|bc",
                Choice(vec![
                    character('a'),
                    Sequence(vec![character('b'), character('c')]),
                ]),
            ),
            ("(a)", character('a')),
            ("()", Sequence(vec![])),
            ("a?", repeat(character('a'), 0, Some(1))),
            ("a*", repeat(character('a'), 0, None)),
            ("a+", repeat(character('a'), 1, None)),
            ("a{2}", repeat(character('a'), 2, Some(2))),
            ("a{2,}", repeat(character('a'), 2, None)),
            ("a{0,3}", repeat(character('a'), 0, Some(3))),
            (
                "(ab){4294967295}",
                repeat(
                    Sequence(vec![character('a'), character('b')]),
                    u32::MAX,
                    Some(u32::MAX),
                ),
            ),
            // `^`, `$`, and `-` are normal characters.
            ("^", character('^')),
            ("$", character('$')),
            ("-", character('-')),
        ];
        for (source, expected) in cases {
            assert_eq!(read(source), expected, "{source}");
        }
    }

    #[test]
    fn escapes_and_the_wildcard_hold_the_characters_appendix_f_gives_them() {
        assert_classes(&[
            // The wildcard.
            (".", "a\té\u{10000}", "\n\r\u{1}\u{FFFE}"),
            // Single character escapes.
            (r"\n", "\n", "n"),
            (r"\r", "\r", "r"),
            (r"\t", "\t", "t"),
            (r"\\", "\\", ""),
            (r"\^", "^", ""),
            (r"\-", "-", ""),
            (r"\{", "{", ""),
            (r"\]", "]", ""),
            // Multi-character escapes.
            (r"\s", " \t\n\r", "\u{A0}a"),
            (r"\S", "a\u{A0}", " \n"),
            (r"\i", "a_:\u{3007}", "1-.\u{1C5}\u{B7}"),
            (r"\I", "1-", "a_"),
            (r"\c", "a1-._:\u{300}\u{B7}", " !\u{1C5}"),
            (r"\C", " !", "a1"),
            (r"\d", "1\u{660}", "a\u{B2}"),
            (r"\D", "a\u{B2}", "1\u{660}"),
            (r"\w", "a1é$+", " -!_\u{2028}"),
            (r"\W", " -_", "a$"),
            // Category escapes.
            (r"\p{Lu}", "A\u{C9}", "a1"),
            (r"\p{L}", "aA\u{3B1}", "1 "),
            (r"\P{Lu}", "a1", "A"),
            (r"\p{Nd}", "1\u{660}", "\u{B2}"),
            (r"\p{Sc}", "$\u{20AC}", "a"),
            (r"\p{Zs}", " \u{A0}", "\t"),
            (r"\p{Zl}", "\u{2028}", " "),
            (r"\p{Co}", "\u{E000}", "a"),
            // Block escapes.
            (r"\p{IsBasicLatin}", "a~", "\u{80}é"),
            (r"\P{IsBasicLatin}", "é", "a"),
            (r"\p{IsGreek}", "\u{3B1}", "a"),
            (r"\p{IsLatin-1Supplement}", "é", "a"),
            (r"\p{IsSpecials}", "\u{FEFF}\u{FFFD}", "\u{FFEF}"),
            // A complement holds XML characters only.
            (r"\P{L}", "1", "\u{1}"),
        ]);
    }

    #[test]
    fn character_class_expressions_hold_the_characters_of_their_groups() {
        assert_classes(&[
            ("[abc]", "ac", "d"),
            ("[a-c]", "abc", "d"),
            ("[^a-c]", "d\n", "ac"),
            ("[-a]", "-a", "b"),
            ("[a-]", "-a", "b"),
            ("[^-a]", "b", "-a"),
            ("[.?*+(){}|^$]", ".?*+(){}|^$", "a"),
            ("[a^]", "a^", "b"),
            ("[^^]", "a", "^"),
            (r"[\d\s]", "1 ", "a"),
            (r"[\p{Lu}\p{Nd}]", "A1", "a"),
            (r"[\--/]", "-./", ",0"),
            // A character range holds XML characters only.
            (r"[\n-\r]", "\n\r", "\u{B}\u{C}"),
            // Character class subtraction.
            ("[a-z-[aeiou]]", "bz", "aeA"),
            ("[a-z-[b-y-[c]]]", "acz", "bdy"),
            ("[^a-z-[0-9]]", "A-", "a5"),
            (r"[\i-[:]]", "a_", ":1"),
            // A dash that ends a positive group before a subtraction,
            // productions [16] and [22].
            ("[a--[b]]", "a-", "b"),
            ("[a-c--[b]]", "ac-", "b"),
            ("[^a--[b]]", "c", "a-b"),
            ("[--[a]]", "-", "a"),
            // A negative group holds XML characters only.
            ("[^a]", "b", "\u{1}"),
        ]);
    }

    #[test]
    fn a_class_spans_scalar_values_until_taken_within_xml() {
        let other = class("[^a]");
        assert_eq!(other.ranges().next(), Some(('\0', '`')));
        assert_eq!(other.ranges().last(), Some(('b', char::MAX)));
        let within: Vec<_> = other.within_xml().ranges().collect();
        assert_eq!(
            within,
            [
                ('\t', '\n'),
                ('\r', '\r'),
                (' ', '`'),
                ('b', '\u{D7FF}'),
                ('\u{E000}', '\u{FFFD}'),
                ('\u{10000}', char::MAX),
            ]
        );
    }

    #[test]
    fn a_construct_outside_appendix_f_is_rejected_at_its_offset() {
        let cases = [
            // Back references, word boundaries, and other escapes.
            (r"a\b", 2),
            (r"(a)\1", 4),
            (r"\x41", 1),
            (r"\u0041", 1),
            (r"\$", 1),
            (r"\/", 1),
            (r"\pL", 2),
            ("\\", 1),
            // Lazy quantifiers, group modifiers, and quantifiers of nothing.
            ("a*?", 2),
            ("(?:a)", 1),
            ("(?=a)", 1),
            ("(?i)a", 1),
            ("*a", 0),
            ("a**", 2),
            ("a{2}{3}", 4),
            // Counts.
            ("a{,3}", 2),
            ("a{3,2}", 1),
            ("{1}", 0),
            ("a}", 1),
            ("a{", 2),
            ("a{1", 3),
            ("a{1,2", 5),
            // Groups.
            ("]", 0),
            ("a)", 1),
            ("(a", 2),
            // Character class expressions.
            ("[]", 1),
            ("[^]", 2),
            ("[a", 2),
            ("[[a]]", 1),
            ("[a-b-c]", 4),
            ("[z-a]", 3),
            (r"[a-\d]", 3),
            ("[--a]", 2),
            ("[a--]", 3),
            ("[a--b]", 3),
            ("[a-[b]c]", 6),
            // Category and block names.
            (r"\p{Xx}", 3),
            (r"\p{Cs}", 3),
            (r"\p{IsKlingon}", 3),
            (r"\p{Lu", 5),
            // Characters that are not XML characters.
            ("a\u{1}", 1),
            ("[\u{1}]", 1),
        ];
        for (source, position) in cases {
            assert_eq!(
                failure(source),
                RegularExpressionError::Syntax { position },
                "{source}"
            );
        }
    }

    #[test]
    fn a_tree_beyond_a_bound_is_rejected() {
        let groups = |depth: usize| format!("{}a{}", "(".repeat(depth), ")".repeat(depth));
        read(&groups(MAX_NESTING));
        assert_eq!(
            failure(&groups(MAX_NESTING + 1)),
            RegularExpressionError::Nesting
        );
        let subtractions =
            |depth: usize| format!("{}[a]{}", "[b-".repeat(depth), "]".repeat(depth));
        read(&subtractions(MAX_NESTING));
        assert_eq!(
            failure(&subtractions(MAX_NESTING + 1)),
            RegularExpressionError::Nesting
        );
        read(&"é".repeat(MAX_CHARACTERS));
        assert_eq!(
            failure(&"é".repeat(MAX_CHARACTERS + 1)),
            RegularExpressionError::Length
        );
        assert_eq!(failure("a{4294967296}"), RegularExpressionError::Count);
        assert_eq!(failure("a{1,4294967296}"), RegularExpressionError::Count);
    }
}
