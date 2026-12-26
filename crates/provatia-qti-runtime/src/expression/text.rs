//! The string operators, with QTI's NULL semantics.

use provatia_qti::expression::StringMatch;
use provatia_qti::{Single, VariableValue, case_folded, composed};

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
        let compare = |whole: &str, part: &str| {
            if self.containing {
                whole.contains(part)
            } else {
                whole == part
            }
        };
        boolean(if self.case_sensitive {
            compare(&composed(whole), &composed(part))
        } else {
            compare(&case_folded(whole), &case_folded(part))
        })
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
}
