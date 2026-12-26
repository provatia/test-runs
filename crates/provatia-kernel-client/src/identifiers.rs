//! The identifiers that the API writes and reads.

use std::borrow::Borrow;
use std::fmt;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::messages::{ContentId, ItemId, SectionId, StimulusId, TestId};

/// Defines an identifier type: text the kernel or the client wrote, opaque
/// to the client.
macro_rules! identifier {
    ($(#[$attribute:meta])* $name:ident) => {
        $(#[$attribute])*
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(String);

        impl $name {
            /// The identifier as it was written.
            #[must_use]
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl From<String> for $name {
            fn from(identifier: String) -> Self {
                Self(identifier)
            }
        }

        impl Borrow<str> for $name {
            fn borrow(&self) -> &str {
                &self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }
    };
}

pub(crate) use identifier;

identifier!(
    /// A position in the event log, after which a later read starts.
    EventPosition
);
identifier!(
    /// A QTI identifier that a content object declares within itself, such as
    /// that of a variable or of a test part.
    QtiIdentifier
);
identifier!(
    /// A candidate's identifier, as the client gives it to the kernel.
    CandidateId
);
identifier!(
    /// The position of a page in a list, after which the next page starts.
    Cursor
);

/// The identifier of a content object: that of its kind, such as a
/// [`TestId`], or a [`ContentId`] of whichever kind it is.
pub trait ContentIdentifier: Borrow<str> + DeserializeOwned {}

impl ContentIdentifier for ItemId {}
impl ContentIdentifier for TestId {}
impl ContentIdentifier for SectionId {}
impl ContentIdentifier for StimulusId {}
impl ContentIdentifier for ContentId {}
