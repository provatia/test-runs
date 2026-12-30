//! The string operators, with QTI's NULL semantics.

use provatia_qti::expression::StringMatch;
use provatia_qti::{Single, VariableValue, as_seen, case_folded};

use super::boolean;

/// How two strings are compared: whether case counts, and whether the
/// first need only hold the second.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct StringComparison {
    pub(crate) case_sensitive: bool,
    pub(crate) containing: bool,
}

impl StringComparison {
    /// The comparison of `qti-string-match` `string_match`, containing
    /// when its `substring` is true.
    pub(crate) fn of(string_match: &StringMatch) -> Self {
        Self {
            case_sensitive: *string_match.case_sensitive.value(),
            containing: string_match
                .substring
                .as_ref()
                .is_some_and(|value| *value.value()),
        }
    }

    /// `qti-string-match` (QTI 3.0.1 information model, sections 2.11.3.45
    /// and 5.138): whether `first` matches `second` entirely, or holds it
    /// when the comparison is containing, or NULL when either is NULL or not
    /// a single string.
    pub(crate) fn apply(self, first: &VariableValue, second: &VariableValue) -> VariableValue {
        let (
            VariableValue::Single(Single::String(whole)),
            VariableValue::Single(Single::String(part)),
        ) = (first, second)
        else {
            return VariableValue::Null;
        };
        if first.is_null() || second.is_null() {
            return VariableValue::Null;
        }
        let compared = if self.case_sensitive {
            as_seen
        } else {
            case_folded
        };
        let whole = compared(whole);
        if !self.containing {
            return boolean(whole == compared(part));
        }
        let part = compared(&format!("|{part}|"));
        let part = &part[1..part.len() - 1];
        // White space at an end of a word that is looked for bounds the word,
        // as either end of the text does.
        let bounds = if part.trim().is_empty() { "" } else { " " };
        boolean(!part.is_empty() && format!("{bounds}{whole}{bounds}").contains(part))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(text: &str) -> VariableValue {
        VariableValue::Single(Single::String(text.to_owned()))
    }

    /// qti/item-processing#Answer in capital letters
    #[test]
    fn strings_match_entirely_or_by_containing_with_or_without_case() {
        let comparison = |case_sensitive, containing| StringComparison {
            case_sensitive,
            containing,
        };
        let cases = [
            (comparison(true, false), s("Mars"), s("Mars"), boolean(true)),
            (
                comparison(true, false),
                s("Mars"),
                s("mars"),
                boolean(false),
            ),
            (
                comparison(false, false),
                s("Mars"),
                s("mars"),
                boolean(true),
            ),
            (
                comparison(true, true),
                s("Planet Mars"),
                s("Mars"),
                boolean(true),
            ),
            (
                comparison(true, false),
                s("Planet Mars"),
                s("Mars"),
                boolean(false),
            ),
            (
                comparison(true, false),
                VariableValue::Null,
                s("Mars"),
                VariableValue::Null,
            ),
            (
                comparison(false, true),
                s("Planet MARS"),
                s("Mars"),
                boolean(true),
            ),
            (
                comparison(true, false),
                s("Mars"),
                s(""),
                VariableValue::Null,
            ),
            // A sigma that ends a word.
            (
                comparison(false, false),
                s("ΟΔΟΣ"),
                s("οδος"),
                boolean(true),
            ),
            (
                comparison(false, true),
                s("Café"),
                s("cafe"),
                boolean(false),
            ),
            (
                comparison(false, false),
                s("STRASSE"),
                s("Straße"),
                boolean(true),
            ),
            // An iota subscript, a mark that folds to a letter, typed before
            // the accent and after it.
            (
                comparison(false, false),
                s("α\u{345}\u{301}"),
                s("ΆΙ"),
                boolean(true),
            ),
            // The dotless i of Turkish is a letter of its own.
            (
                comparison(false, false),
                s("ISPARTA"),
                s("ısparta"),
                boolean(false),
            ),
        ];
        for (comparison, first, second, result) in cases {
            assert_eq!(
                comparison.apply(&first, &second),
                result,
                "{comparison:?} {first:?} {second:?}"
            );
        }
    }

    /// qti/item-processing#Word looked for in an answer
    #[test]
    fn white_space_at_an_end_of_what_is_looked_for_bounds_a_word() {
        for (text, part, is_held) in [
            ("Modern art", "\n art ", true),
            ("modern\nart", " ART", true),
            ("A party", " art ", false),
            ("Olympus Mons", "\u{A0}", true),
            ("Mars ", " ", false),
            ("Mars", "\u{200B}", false),
        ] {
            let comparison = StringComparison {
                case_sensitive: false,
                containing: true,
            };
            let held = comparison.apply(&s(text), &s(part));
            assert_eq!(held, boolean(is_held), "{text:?} {part:?}");
        }
    }
}
