//! The key of an item of a test session, and its text.

use std::fmt;
use std::num::NonZeroU32;
use std::str::FromStr;

use provatia_qti::Identifier;
use thiserror::Error;

/// An item of a test session: the item reference that names it and, inside
/// a section that selects with replacement, which instance of the reference
/// it is, counted from 1 in the order presented (QTI 3.0.1 information
/// model, section 5.98). Written as the reference's identifier, followed by
/// the number in brackets when there is one, such as `I1[2]`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ItemKey {
    /// The identifier of the item reference.
    pub reference: Identifier,
    /// The number of the instance, or `None` outside a section that selects
    /// with replacement.
    pub occurrence: Option<NonZeroU32>,
}

impl fmt::Display for ItemKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.occurrence {
            Some(occurrence) => write!(f, "{}[{occurrence}]", self.reference),
            None => write!(f, "{}", self.reference),
        }
    }
}

impl FromStr for ItemKey {
    type Err = ItemKeyError;

    /// The key `text` writes, as [`ItemKey`]'s `Display` writes it: the
    /// identifier of an item reference, followed by the number of its
    /// instance, from 1, in brackets where there is one.
    ///
    /// ```
    /// # use provatia_qti_runtime::{ItemKey, ItemKeyError};
    /// let key: ItemKey = "I1[2]".parse()?;
    /// assert_eq!((key.reference.as_str(), key.occurrence.map(|number| number.get())), ("I1", Some(2)));
    /// assert_eq!(key.to_string(), "I1[2]");
    /// assert_eq!("I1".parse::<ItemKey>()?.occurrence, None);
    /// assert_eq!("I1[0]".parse::<ItemKey>(), Err(ItemKeyError));
    /// assert_eq!("I1[02]".parse::<ItemKey>(), Err(ItemKeyError));
    /// # Ok::<(), ItemKeyError>(())
    /// ```
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let (reference, occurrence) = match text.strip_suffix(']') {
            Some(numbered) => {
                let (reference, number) = numbered.split_once('[').ok_or(ItemKeyError)?;
                // A number is written without leading zeros or sign, as
                // `Display` writes it, so that one key has one text.
                if !number.starts_with(|digit: char| matches!(digit, '1'..='9'))
                    || !number.bytes().all(|digit| digit.is_ascii_digit())
                {
                    return Err(ItemKeyError);
                }
                (reference, Some(number.parse().map_err(|_| ItemKeyError)?))
            }
            None => (text, None),
        };
        Ok(Self {
            reference: reference.parse().map_err(|_| ItemKeyError)?,
            occurrence,
        })
    }
}

impl From<Identifier> for ItemKey {
    fn from(reference: Identifier) -> Self {
        Self {
            reference,
            occurrence: None,
        }
    }
}

/// A key that names no item of a test session: its text is not the
/// identifier of an item reference, followed by the number of an instance
/// in brackets, as [`ItemKey`] writes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("not the key of an item of a test session")]
pub struct ItemKeyError;
