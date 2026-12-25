//! How the expressions of a test name a variable of one of its items.

use std::num::NonZeroU32;

use crate::simple_types::Identifier;

/// A variable of an item as a test names it: the identifier of the item's
/// reference, the number of its instance where a section selects the
/// reference with replacement, and the variable's identifier, separated by
/// periods, as `Q01.SCORE` and `Q01.2.SCORE` (QTI 3.0.1 information model,
/// section 2.11.1.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ItemVariableName<'i> {
    /// The identifier of the item reference.
    pub reference: &'i str,
    /// The number of the instance, from 1.
    pub instance: Option<NonZeroU32>,
    /// The identifier of the item's variable.
    pub variable: &'i str,
}

impl<'i> ItemVariableName<'i> {
    /// The item variable `identifier` names in a test whose item references
    /// `is_reference` accepts, or `None` when it names none. An identifier
    /// may hold periods, so of two references that begin it, the longer is
    /// the one named (interpretation INT-093).
    ///
    /// ```
    /// use provatia_qti::{Identifier, ItemVariableName};
    ///
    /// let of = |identifier: &'static str| {
    ///     let identifier = Identifier::from_static(identifier);
    ///     ItemVariableName::of(&identifier, |reference| ["Q01", "Q01.B"].contains(&reference))
    ///         .map(|named| {
    ///             let instance = named.instance.map(|number| number.get());
    ///             (named.reference.to_owned(), instance, named.variable.to_owned())
    ///         })
    /// };
    /// assert_eq!(of("Q01.SCORE"), Some(("Q01".to_owned(), None, "SCORE".to_owned())));
    /// assert_eq!(of("Q01.2.SCORE"), Some(("Q01".to_owned(), Some(2), "SCORE".to_owned())));
    /// assert_eq!(of("Q01.B.SCORE"), Some(("Q01.B".to_owned(), None, "SCORE".to_owned())));
    /// assert_eq!(of("Q02.SCORE"), None);
    /// ```
    pub fn of(identifier: &'i Identifier, is_reference: impl Fn(&str) -> bool) -> Option<Self> {
        let (reference, rest) = identifier
            .as_str()
            .rmatch_indices('.')
            .map(|(at, _)| (&identifier.as_str()[..at], &identifier.as_str()[at + 1..]))
            .find(|(reference, _)| is_reference(reference))?;
        let numbered = rest
            .split_once('.')
            .and_then(|(number, variable)| Some((number.parse().ok()?, variable)));
        Some(match numbered {
            Some((instance, variable)) => Self {
                reference,
                instance: Some(instance),
                variable,
            },
            None => Self {
                reference,
                instance: None,
                variable: rest,
            },
        })
    }
}
