//! The regular expressions of XML Schema Part 2: Datatypes (Second
//! Edition), Appendix F (<https://www.w3.org/TR/xmlschema-2/#regexs>), in
//! which a schema's pattern facets, `qti-pattern-match`, and the
//! `pattern-mask` attribute are written.
//!
//! The grammar is read here, so that a construct of another dialect, such
//! as a lazy quantifier or `\b`, is rejected rather than given that
//! dialect's meaning, and `^` and `$` are normal characters, as production
//! \[10\] makes them, rather than anchors. `\p{..}` takes its general
//! categories from `regex_syntax`'s tables, of a later Unicode version than
//! the 3.1 that Appendix F cites, which Appendix F encourages implementors to
//! support, and `\i` and `\c` take the characters of names from the fifth
//! edition of XML 1.0, as identifiers do (interpretation INT-050).
//! `regex_syntax` has no block property, so a block escape takes the ranges
//! of Appendix F's own table.
//!
//! What is read is matched by `regex_automata`, whose engines "guarantee
//! worst case `O(m * n)` time complexity for all searches", `m` the size of
//! the regular expression and `n` the length of the text (its crate
//! documentation), so a match never backtracks.

mod block;
mod class;
mod parse;

use std::str::FromStr;

use regex_automata::meta::Regex;
use regex_syntax::hir::{Hir, Look};
use thiserror::Error;

pub(crate) use parse::check;
use parse::{MAX_CHARACTERS, MAX_NESTING};

/// A regular expression of Appendix F, which matches whole strings:
/// Appendix F anchors every one at both ends.
///
/// ```
/// use provatia_qti::RegularExpression;
///
/// let year: RegularExpression = "[0-9]{4}".parse()?;
/// assert_eq!((year.positions(), year.maximum_length()), (4, Some(4)));
/// let year = year.automaton(1 << 20).expect("the automaton takes less than 1 MiB");
/// assert!(year.matches("1969"));
/// assert!(!year.matches("19690"));
///
/// let error = "a**".parse::<RegularExpression>().expect_err("* quantifies nothing");
/// assert_eq!(error.to_string(), "the pattern breaks the syntax of XML Schema regular expressions at character offset 2");
/// # Ok::<(), provatia_qti::RegularExpressionError>(())
/// ```
#[derive(Debug, Clone)]
pub struct RegularExpression {
    hir: Hir,
    positions: usize,
}

impl RegularExpression {
    /// Its positions: the occurrences of characters and classes once each
    /// repetition is unrolled as Appendix F defines it, `S{n,m}` to `m`
    /// occurrences of `S` and `S{n,}`, which is `S{n}S*`, to `n + 1`. The
    /// work of a match grows with them.
    #[must_use]
    pub fn positions(&self) -> usize {
        self.positions
    }

    /// The bytes of the longest string it matches, or `None` when it
    /// matches strings of any length.
    #[must_use]
    pub fn maximum_length(&self) -> Option<usize> {
        self.hir.properties().maximum_len()
    }

    /// What matches it, or `None` when that takes more than `limit` bytes.
    #[must_use]
    pub fn automaton(&self, limit: usize) -> Option<Automaton> {
        let anchored = Hir::concat(vec![
            Hir::look(Look::Start),
            self.hir.clone(),
            Hir::look(Look::End),
        ]);
        // Only the PikeVM runs, whatever engines the features of another
        // crate of a build enable, so that a limit means the same in every
        // build.
        let config = Regex::config()
            .nfa_size_limit(Some(limit))
            .hybrid(false)
            .dfa(false)
            .onepass(false)
            .backtrack(false);
        Regex::builder()
            .configure(config)
            .build_from_hir(&anchored)
            // One expression without capturing groups or word boundaries
            // meets only the size limit of the NFA compiler's failures.
            .ok()
            .map(Automaton)
            .filter(|automaton| automaton.memory_usage() <= limit)
    }
}

impl FromStr for RegularExpression {
    type Err = RegularExpressionError;

    /// Reads `source`, failing at the first character that breaks Appendix
    /// F's grammar or a bound on the tree.
    fn from_str(source: &str) -> Result<Self, Self::Err> {
        parse::parse(source)
    }
}

/// What matches a [`RegularExpression`], in time that grows with its
/// positions times the length of the text.
#[derive(Debug, Clone)]
pub struct Automaton(Regex);

impl Automaton {
    /// Whether the whole of `text` matches.
    #[must_use]
    pub fn matches(&self, text: &str) -> bool {
        self.0.is_match(text)
    }

    /// The heap memory it takes, in bytes.
    #[must_use]
    pub fn memory_usage(&self) -> usize {
        self.0.memory_usage()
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
    /// A quantifier's count exceeds `u32::MAX`.
    #[error("a quantifier of the pattern counts beyond {}", u32::MAX)]
    Count,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(source: &str) -> RegularExpression {
        assert_eq!(check(source), Ok(()), "{source}");
        source.parse().expect("the pattern is read")
    }

    fn failure(source: &str) -> RegularExpressionError {
        match source.parse::<RegularExpression>() {
            Ok(_) => panic!("{source} is rejected"),
            Err(error) => {
                assert_eq!(check(source), Err(error), "{source}");
                error
            }
        }
    }

    /// Asserts that each pattern matches the first strings of its case and
    /// none of the second.
    fn assert_matches(cases: &[(&str, &[&str], &[&str])]) {
        for (source, matching, others) in cases {
            let automaton = read(source).automaton(1 << 20).expect("it is small");
            for text in *matching {
                assert!(automaton.matches(text), "{source} on {text:?}");
            }
            for text in *others {
                assert!(!automaton.matches(text), "{source} on {text:?}");
            }
        }
    }

    /// Asserts that each pattern, a class, matches each character of the
    /// first string of its case and none of the second.
    fn assert_classes(cases: &[(&str, &str, &str)]) {
        fn characters(text: &str) -> Vec<&str> {
            text.split("")
                .filter(|character| !character.is_empty())
                .collect()
        }
        for (source, members, others) in cases {
            assert_matches(&[(source, &characters(members), &characters(others))]);
        }
    }

    #[test]
    fn branches_pieces_and_groups_match_whole_strings() {
        assert_matches(&[
            // Branches, an empty branch, and the empty regular expression.
            ("Mars|Venus", &["Mars", "Venus"], &["MarsVenus", "Mar", ""]),
            ("Mars|", &["Mars", ""], &["M"]),
            ("", &[""], &["a"]),
            // Quantifiers.
            ("ab?c", &["ac", "abc"], &["abbc"]),
            ("ab*c", &["ac", "abc", "abbbc"], &["adc"]),
            ("ab+c", &["abc", "abbc"], &["ac"]),
            ("a{2}", &["aa"], &["a", "aaa"]),
            ("a{2,}", &["aa", "aaaaa"], &["a"]),
            ("a{1,3}", &["a", "aaa"], &["", "aaaa"]),
            ("a{0,0}", &[""], &["a"]),
            ("a{0}b", &["b"], &["ab"]),
            // Groups.
            ("(ab)+", &["ab", "abab"], &["", "aba"]),
            ("(a|bc)d", &["ad", "bcd"], &["abcd", "d"]),
            ("()", &[""], &["a"]),
            ("(){3}", &[""], &["a"]),
            // Anchoring at both ends, with the examples of Appendix F. A
            // line end is no end, though the `^` and `$` of other dialects
            // match beside one.
            ("A.*Z", &["AZ", "A to Z"], &["xAZ", "AZx", "A\nZ"]),
            (".*AAA.*", &["AAA", "xxAAAyy"], &["AAxA"]),
            (
                "Mars",
                &["Mars"],
                &["Mars\n", "Mars\r", "\nMars", "Mars\nMars"],
            ),
            (
                "Mars|Venus\\n",
                &["Venus\n"],
                &["Mars\nVenus", "Venus", "Venus\n\n"],
            ),
            // `^`, `$`, and `-` are normal characters.
            ("^a$|-", &["^a$", "-"], &["a"]),
        ]);
    }

    #[test]
    fn positions_count_each_repetition_unrolled() {
        for (source, positions) in [
            ("", 0),
            ("a[bc]|.", 3),
            ("a{1000}", 1_000),
            ("(ab){0,500}", 1_000),
            ("(a{10}){100}", 1_000),
            // `S{n,}` is `S{n}S*`.
            ("(ab){499,}", 1_000),
            ("a*b?", 2),
            ("(a|){0}", 0),
            ("((a{4294967295}){4294967295}){2}", usize::MAX),
        ] {
            assert_eq!(read(source).positions(), positions, "{source}");
        }
    }

    #[test]
    fn an_automaton_takes_no_more_than_its_limit() {
        let letters = read(r"\p{L}{1,20}");
        let automaton = letters.automaton(1 << 20).expect("it takes some 310 kB");
        assert!(letters.automaton(automaton.memory_usage() - 1).is_none());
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
            (r"\i", "a_:\u{3007}ꦗ", "1-.\u{B7}×"),
            (r"\I", "1-×", "a_ꦗ"),
            // A word in the Javanese script, which Unicode 5.2 added.
            (r"\c", "a1-._:\u{300}\u{B7}ꦗꦮ", " !×"),
            (r"\C", " !×", "a1ꦗ"),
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
            ("[a-cx-x]", "abcx", "dy"),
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
            (r"[\n-\r]", "\n\r", "\u{B}\u{C} "),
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
            // The two characters beside the surrogates, whose sets
            // `regex_syntax` negates as if they lay between.
            (r"[^\i\C]", "-1", "\u{D7FF}\u{E000}"),
        ]);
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
            ("[!--b]", 3),
            ("[a-[b]c]", 6),
            ("[-[a]]", 2),
            // Category and block names.
            (r"\p{Xx}", 3),
            (r"\p{Cs}", 3),
            (r"\p{IsKlingon}", 3),
            (r"\p{Lu", 5),
            // A character that is not an XML character.
            ("a\u{1}", 1),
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
        // What has closed nests no more, and what holds it still does.
        read(&"(a)[a-[b]]".repeat(MAX_NESTING + 1));
        assert_eq!(
            failure(&format!("((a){})", groups(MAX_NESTING))),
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
